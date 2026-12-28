// EXPERIMENTAL (proof of concept): a "NIR module" is a whole program as NIR,
// written by the compiler in Nawa (selfhost/module.nw) and run here by the VM.
// It is the seam between a front end in Nawa and the backends in Rust.
//
// The text is one item per line, fields separated by tabs. The first line holds
// the version. Nothing in the file is trusted: every number is looked up, and
// the whole module is verified before bytecode is made of it.
//
// Only a part of NIR is carried: functions, locals, plain values. There are no
// classes, statics, tests or "try" yet.
use crate::bytecode::{Bytecode, FunctionCode};
use crate::limits::Limit;
use crate::nir::*;
use crate::sources::SourceFile;
use std::collections::HashMap;

const VERSION: &str = "1";

/// A module that was read: the functions, where to start, and the source files
pub struct Loaded {
    pub module: Module,
    pub entry: usize,
    pub files: Vec<String>, // In the order that line numbers count them
}

// A function as read: calls still hold names, as a function may come later
struct Draft {
    function: Function,
    calls: Vec<(usize, usize, String)>, // Block, instruction and the name called
}

pub fn read(text: &str) -> Result<Loaded, String> {
    let mut lines = text.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    match first[..] {
        ["nawa-module", VERSION] => {}
        ["nawa-module", other] => {
            return Err(format!("module version {other} is not supported (only {VERSION})"))
        }
        _ => return Err("not a Nawa module".into()),
    }
    let mut files = Vec::new();
    let mut drafts: Vec<Draft> = Vec::new();
    let mut ended = false;
    for (number, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let at = |e: String| format!("module line {}: {e}", number + 2);
        if ended {
            return Err(at("text after the end".into()));
        }
        match fields[0] {
            "file" => files.push(field(&fields, 1).map_err(at)?.to_string()),
            "function" => drafts.push(function(&fields).map_err(at)?),
            "end-module" => {
                let said = number_of(&fields, 1).map_err(at)?;
                if said != drafts.len() {
                    return Err(at(format!("{said} functions were written, {} read", drafts.len())));
                }
                ended = true;
            }
            _ => {
                let draft = drafts.last_mut().ok_or_else(|| at("no function yet".into()))?;
                inside(draft, &fields).map_err(at)?;
            }
        }
    }
    if !ended {
        return Err("the module is cut short".into());
    }
    link(drafts, files)
}

// Turns the names called into numbers, and finds where to start
fn link(drafts: Vec<Draft>, files: Vec<String>) -> Result<Loaded, String> {
    let mut places: HashMap<String, usize> = HashMap::new();
    for (place, draft) in drafts.iter().enumerate() {
        if places.insert(draft.function.name.clone(), place).is_some() {
            return Err(format!("'{}' is written twice", draft.function.name));
        }
    }
    let entry = *places.get("script").ok_or("the module has no 'script' to start")?;
    let mut functions = Vec::new();
    for draft in drafts {
        let mut function = draft.function;
        for (block, inst, name) in draft.calls {
            let place = *places.get(&name).ok_or_else(|| format!("'{name}' is not in the module"))?;
            match &mut function.blocks[block].code[inst].op {
                Op::Call(callee, _) => *callee = Callee::Function(place),
                Op::Closure(target, _) => *target = place,
                _ => return Err("internal error: not a call".into()),
            }
        }
        functions.push(function);
    }
    let module = Module { classes: Vec::new(), statics: Vec::new(), functions };
    Ok(Loaded { module, entry, files })
}

/// Checks the module and makes the bytecode that the VM runs
pub fn bytecode(loaded: &Loaded) -> Result<Bytecode, String> {
    verify::module(&loaded.module).map_err(|e| format!("the module is not valid: {e}"))?;
    let tables = bytegen::Tables { classes: &[], set: &|_| 0, method: &|_| None };
    let mut functions = Vec::new();
    for f in &loaded.module.functions {
        let (chunk, _) = bytegen::chunk(f, &tables)?;
        functions.push(FunctionCode {
            name: f.name.clone(),
            arity: f.params.len(),
            is_method: false,
            chunk,
        });
    }
    Ok(Bytecode {
        functions,
        field_counts: Vec::new(),
        vtables: Vec::new(),
        named: Vec::new(),
        invariants: Vec::new(),
        entry: loaded.entry,
        tests: Vec::new(),
        statements: Vec::new(),
        statics: Vec::new(),
        callables: Vec::new(),
        shapes: Vec::new(),
        class_sets: Vec::new(),
    })
}

/// The files that error reports quote. One that cannot be read has no text
pub fn sources(loaded: &Loaded) -> Vec<SourceFile> {
    loaded.files.iter()
        .map(|path| SourceFile {
            path: path.clone(),
            source: std::fs::read_to_string(path).unwrap_or_default(),
        })
        .collect()
}

fn field<'a>(fields: &[&'a str], place: usize) -> Result<&'a str, String> {
    fields.get(place).copied().ok_or_else(|| "a field is missing".to_string())
}

fn number_of(fields: &[&str], place: usize) -> Result<usize, String> {
    let text = field(fields, place)?;
    text.parse().map_err(|_| format!("'{text}' is not a number"))
}

fn reg(fields: &[&str], place: usize) -> Result<Reg, String> {
    number_of(fields, place).map(Reg)
}

fn regs(fields: &[&str], from: usize) -> Result<Vec<Reg>, String> {
    (from..fields.len()).map(|i| reg(fields, i)).collect()
}

// "function name params returns"
fn function(fields: &[&str]) -> Result<Draft, String> {
    let mut function = Function::new(field(fields, 1)?, &[], kind(field(fields, 3)?)?);
    // The types come in the "regs" line; the parameters are the first of them
    function.params = (0..number_of(fields, 2)?.min(1 << 16)).map(Reg).collect();
    function.blocks.clear();
    Ok(Draft { function, calls: Vec::new() })
}

// A line that belongs to the function being read
fn inside(draft: &mut Draft, fields: &[&str]) -> Result<(), String> {
    let f = &mut draft.function;
    match fields[0] {
        "regs" => {
            for text in &fields[1..] {
                f.regs.push(kind(text)?);
            }
            if f.params.len() > f.regs.len() {
                return Err("more parameters than registers".into());
            }
        }
        "local" => f.locals.push((field(fields, 1)?.to_string(), kind(field(fields, 2)?)?)),
        "block" => f.blocks.push(Block::default()),
        "i" => {
            // "i line target operation arguments..."
            let line = number_of(fields, 1)?;
            let result = match field(fields, 2)? {
                "-" => None,
                _ => Some(reg(fields, 2)?),
            };
            let block = f.blocks.len().checked_sub(1).ok_or("no block yet")?;
            let target = result.and_then(|r| f.regs.get(r.0).cloned());
            let (op, called) = operation(&fields[3..], target)?;
            if let Op::Load(l) | Op::Store(l, _) | Op::Clear(l) = op {
                if l >= f.locals.len() {
                    return Err(format!("there is no local {l}"));
                }
            }
            if let Some(name) = called {
                draft.calls.push((block, f.blocks[block].code.len(), name));
            }
            f.blocks[block].code.push(Inst { result, op, line });
        }
        "end" => {
            // "end line kind arguments..."
            let block = f.blocks.last_mut().ok_or("no block yet")?;
            block.line = number_of(fields, 1)?;
            block.end = Some(match field(fields, 2)? {
                "jump" => Terminator::Jump(BlockId(number_of(fields, 3)?)),
                "branch" => Terminator::Branch(
                    reg(fields, 3)?,
                    BlockId(number_of(fields, 4)?),
                    BlockId(number_of(fields, 5)?),
                ),
                "ret" => Terminator::Return(match field(fields, 3)? {
                    "-" => None,
                    _ => Some(reg(fields, 3)?),
                }),
                "missingreturn" => Terminator::MissingReturn,
                other => return Err(format!("unknown ending '{other}'")),
            });
        }
        other => return Err(format!("unknown line '{other}'")),
    }
    Ok(())
}

// The operation and its arguments; a call also gives the name it calls
fn operation(a: &[&str], target: Option<Type>) -> Result<(Op, Option<String>), String> {
    let nowhere = Reg(0);
    let op = match field(a, 0)? {
        "const" => Op::Const(constant(field(a, 1)?, field(a, 2)?)?),
        "load" => Op::Load(number_of(a, 1)?),
        "store" => Op::Store(number_of(a, 1)?, reg(a, 2)?),
        "clear" => Op::Clear(number_of(a, 1)?),
        "binary" => binary(field(a, 1)?, reg(a, 2)?, reg(a, 3)?)?,
        "unary" => {
            let which = match field(a, 1)? {
                "neg" => UnOp::Neg,
                "not" => UnOp::Not,
                "bitnot" => UnOp::BitNot,
                other => return Err(format!("unknown operation '{other}'")),
            };
            Op::Unary(which, reg(a, 2)?)
        }
        "convert" => Op::Convert(reg(a, 1)?),
        "astext" => Op::ToString(reg(a, 1)?),
        "newlist" => Op::NewList(regs(a, 1)?),
        "newarray" => Op::NewArray(regs(a, 1)?),
        "newtuple" => Op::NewTuple(regs(a, 1)?),
        "newmap" => {
            let all = regs(a, 1)?;
            Op::NewMap(all.chunks_exact(2).map(|p| (p[0], p[1])).collect())
        }
        "fit" => {
            let name = field(a, 1)?;
            let limit = Limit::named(name).ok_or_else(|| format!("unknown limit '{name}'"))?;
            Op::Fit(limit, reg(a, 2)?)
        }
        "concat" => Op::Concat(regs(a, 1)?),
        "call" => {
            let op = Op::Call(Callee::Function(0), regs(a, 2)?);
            return Ok((op, Some(field(a, 1)?.to_string())));
        }
        "closure" => {
            let op = Op::Closure(0, regs(a, 2)?);
            return Ok((op, Some(field(a, 1)?.to_string())));
        }
        "callvalue" => Op::Call(Callee::Value(reg(a, 1)?), regs(a, 2)?),
        // What "main" is given is a native in the compiler in Nawa
        "native" if field(a, 1)? == "args" => Op::Args,
        "native" => Op::Native(field(a, 1)?.to_string(), regs(a, 2)?),
        "index" => Op::Index(reg(a, 1)?, reg(a, 2)?),
        "setindex" => Op::SetIndex(reg(a, 1)?, reg(a, 2)?, reg(a, 3)?),
        "slice" => Op::Slice(reg(a, 1)?, reg(a, 2)?, reg(a, 3)?, field(a, 4)? == "true"),
        "length" => Op::Len(reg(a, 1)?),
        "wrap" => Op::Wrap(reg(a, 1)?),
        "unwrap" => Op::Unwrap(reg(a, 1)?),
        "nothing" => {
            // "null" of "T?": the constant holds the T
            match kind(field(a, 1)?)? {
                Type::Opt(inner) => Op::Const(Const::Null(*inner)),
                _ => match target {
                    Some(Type::Opt(inner)) => Op::Const(Const::Null(*inner)),
                    _ => return Err("'null' of a type that is not optional".into()),
                },
            }
        }
        "tupleget" => Op::TupleGet(reg(a, 1)?, number_of(a, 2)?),
        "check" => {
            let which = match field(a, 1)? {
                "require" => Check::Require,
                "ensure" => Check::Ensure,
                "invariant" => Check::Invariant,
                "assert" => Check::Assert,
                "step" => Check::Step,
                other => return Err(format!("unknown check '{other}'")),
            };
            Op::Check(which, reg(a, 2).unwrap_or(nowhere))
        }
        "checkequal" => Op::CheckEqual(reg(a, 1)?, reg(a, 2)?),
        other => return Err(format!("unknown operation '{other}'")),
    };
    Ok((op, None))
}

fn binary(name: &str, a: Reg, b: Reg) -> Result<Op, String> {
    use BinOp::*;
    let compare = |which| Ok(Op::Compare(which, a, b));
    let which = match name {
        "eq" => return compare(CmpOp::Eq),
        "ne" => return compare(CmpOp::Ne),
        "lt" => return compare(CmpOp::Lt),
        "le" => return compare(CmpOp::Le),
        "gt" => return compare(CmpOp::Gt),
        "ge" => return compare(CmpOp::Ge),
        "add" => Add,
        "sub" => Sub,
        "mul" => Mul,
        "div" => Div,
        "rem" => Rem,
        "pow" => Pow,
        "bitand" => BitAnd,
        "bitor" => BitOr,
        "bitxor" => BitXor,
        "shl" => Shl,
        "shr" => Shr,
        other => return Err(format!("unknown operation '{other}'")),
    };
    Ok(Op::Binary(which, a, b))
}

// A constant, written as NIR writes it
fn constant(kind: &str, written: &str) -> Result<Const, String> {
    let bad = || format!("'{written}' is not a {kind}");
    Ok(match kind {
        "i64" => Const::Int(written.parse().map_err(|_| bad())?),
        "u64" => Const::UInt(written.parse().map_err(|_| bad())?),
        "f64" | "f32" => Const::Float(written.parse().map_err(|_| bad())?),
        "bool" => Const::Bool(written == "true"),
        "str" => Const::Str(unquoted(written).ok_or_else(bad)?),
        "char" => Const::Char(unquoted(written).and_then(|s| s.chars().next()).ok_or_else(bad)?),
        "dec" => Const::Dec(written.to_string()),
        _ => return Err(bad()),
    })
}

// Takes back the quotes and escapes of a text ("quoted" in selfhost/Lower.nw)
fn unquoted(written: &str) -> Option<String> {
    let mut chars = written.get(1..written.len().checked_sub(1)?)?.chars();
    let mut made = String::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            made.push(c);
            continue;
        }
        made.push(match chars.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            'u' => {
                if chars.next()? != '{' {
                    return None;
                }
                let digits: String = chars.by_ref().take_while(|c| *c != '}').collect();
                char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
            }
            other => other,
        });
    }
    Some(made)
}

// A type, written as NIR writes it: "array str", "map str i64", "opt i64"
fn kind(text: &str) -> Result<Type, String> {
    let mut rest = text;
    let found = one_kind(&mut rest, 0)?;
    match rest.is_empty() {
        true => Ok(found),
        false => Err(format!("unknown type '{text}'")),
    }
}

// Reads one type off the front of "rest"
fn one_kind(rest: &mut &str, depth: usize) -> Result<Type, String> {
    let all = *rest;
    let unknown = || format!("unknown type '{all}'");
    if depth > 64 {
        return Err(unknown());
    }
    let end = rest.find([' ', ',', ')']).unwrap_or(rest.len());
    let word = &rest[..end];
    *rest = &rest[end..];
    let next = |rest: &mut &str| {
        *rest = rest.strip_prefix(' ').ok_or_else(unknown)?;
        one_kind(rest, depth + 1)
    };
    Ok(match word {
        "void" => Type::Void,
        "i64" => Type::I64,
        "u64" => Type::U64,
        "f64" => Type::F64,
        "f32" => Type::F32,
        "bool" => Type::Bool,
        "char" => Type::Char,
        "dec" => Type::Dec,
        "str" => Type::Str,
        "list" => Type::List,
        "any" => Type::Any,
        "array" => Type::Array(Box::new(next(rest)?)),
        "opt" => Type::Opt(Box::new(next(rest)?)),
        "map" => {
            let key = next(rest)?;
            Type::Map(Box::new(key), Box::new(next(rest)?))
        }
        // Tuples, function values and objects are not carried yet
        _ => return Err(unknown()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "nawa-module\t1\nfunction\tscript\t0\tvoid\nblock\nend\t1\tret\t-\nend-module\t1\n";

    #[test]
    fn a_small_module_is_read() {
        let loaded = read(SMALL).unwrap();
        assert!(bytecode(&loaded).is_ok());
    }

    #[test]
    fn a_wrong_module_is_refused_and_never_panics() {
        for (text, said) in [
            ("hello", "not a Nawa module"),
            ("nawa-module\t2\n", "version 2 is not supported"),
            ("nawa-module\t1\n", "cut short"),
            ("nawa-module\t1\nend-module\t0\n", "no 'script'"),
        ] {
            let error = read(text).err().unwrap();
            assert!(error.contains(said), "{text:?}: {error}");
        }
        // Numbers that point nowhere are caught before the bytecode is made
        for wrong in [
            "end\t1\tjump\t7",
            "end\t1\tret\t3",
            "i\t1\t-\tload\t4\nend\t1\tret\t-",
            "i\t1\t-\tcall\tmissing\nend\t1\tret\t-",
            "i\t1\t0\tconst\ti64\t1\nend\t1\tret\t-",
        ] {
            let text = SMALL.replace("end\t1\tret\t-", wrong);
            let refused = read(&text).and_then(|loaded| bytecode(&loaded).map(|_| ()));
            assert!(refused.is_err(), "{wrong}");
        }
    }
}
