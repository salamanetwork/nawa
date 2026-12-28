// EXPERIMENTAL (proof of concept): a "NIR module" is a whole program as NIR,
// written by the compiler in Nawa (selfhost/module.nw) and run here by the VM.
// It is the seam between a front end in Nawa and the backends in Rust.
//
// The text is one item per line, fields separated by tabs. The first line holds
// the version. Three steps, each with a type of its own, so none can be left out:
//
//   read      text -> Unchecked   the form is right and within the limits
//   check     Unchecked -> Checked   types, registers, calls, natives
//   bytecode  Checked -> what the VM runs
//
// A checked module is well formed, NOT harmless: it can do all that a program
// can do (files, processes), and may loop or use memory without end. Run only
// modules you would run as a .nw program.
//
// Only a part of NIR is carried: functions, locals, plain values. There are no
// classes, statics, tests or "try" yet.
use crate::bytecode::{Bytecode, FunctionCode};
use crate::limits::Limit;
use crate::nir::*;
use crate::sources::SourceFile;
use std::collections::HashMap;

const VERSION: &str = "1";

// Limits far above any real program, so a wrong file cannot ask for huge
// amounts of memory or time before it is refused
const MAX_BYTES: usize = 64 << 20;
const MAX_FILES: usize = 10_000;
const MAX_FUNCTIONS: usize = 50_000;
const MAX_REGISTERS: usize = 100_000; // Of one function; locals too
const MAX_BLOCKS: usize = 50_000;     // Of one function
const MAX_INSTRUCTIONS: usize = 2_000_000; // Of the whole module
const MAX_STATE: usize = 200_000_000; // Blocks times registers and locals
const MAX_PARTS: usize = 256;         // Of one tuple, or parameters
const MAX_SOURCE: u64 = 16 << 20;     // Of a file quoted in an error report

/// A module that was read and has the right form. Its types are not checked yet
pub struct Unchecked {
    module: Module,
    entry: usize,
    files: Vec<String>, // In the order that line numbers count them
}

/// A module that passed "check"
pub struct Checked(Unchecked);

impl Checked {
    /// The source files, as line numbers count them
    pub fn files(&self) -> &[String] {
        &self.0.files
    }
}

// A function as read: calls still hold names, as a function may come later
struct Draft {
    function: Function,
    calls: Vec<(usize, usize, String)>, // Block, instruction and the name called
}

pub fn read(text: &str) -> Result<Unchecked, String> {
    if text.len() > MAX_BYTES {
        return Err("the module is too large".into());
    }
    let mut instructions = 0;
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
            "file" if files.len() < MAX_FILES => {
                files.push(field(&fields, 1).map_err(at)?.to_string())
            }
            "function" if drafts.len() < MAX_FUNCTIONS => {
                drafts.push(function(&fields).map_err(at)?)
            }
            "file" | "function" => return Err(at("too many files or functions".into())),
            "end-module" => {
                let said = number_of(&fields, 1).map_err(at)?;
                if said != drafts.len() {
                    return Err(at(format!("{said} functions were written, {} read", drafts.len())));
                }
                ended = true;
            }
            _ => {
                let draft = drafts.last_mut().ok_or_else(|| at("no function yet".into()))?;
                instructions += usize::from(fields[0] == "i");
                if instructions > MAX_INSTRUCTIONS {
                    return Err(at("too many instructions".into()));
                }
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
fn link(drafts: Vec<Draft>, files: Vec<String>) -> Result<Unchecked, String> {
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
    Ok(Unchecked { module, entry, files })
}

/// Checks all that the VM counts on: registers made before use, types that
/// agree, calls that match the function or the runtime method they name
pub fn check(unchecked: Unchecked) -> Result<Checked, String> {
    let invalid = |e: String| format!("the module is not valid: {e}");
    let mut state = 0usize;
    for f in &unchecked.module.functions {
        let size = f.blocks.len().saturating_mul(f.regs.len() + f.locals.len() + 1);
        state = state.saturating_add(size);
    }
    if state > MAX_STATE {
        return Err(invalid("too large to check".into()));
    }
    let entry = &unchecked.module.functions[unchecked.entry];
    if !entry.params.is_empty() || entry.returns != Type::Void {
        return Err(invalid("'script' takes nothing and gives nothing".into()));
    }
    verify::module(&unchecked.module).map_err(invalid)?;
    for f in &unchecked.module.functions {
        natives_match(f).map_err(|e| invalid(format!("in '{}': {e}", f.name)))?;
    }
    Ok(Checked(unchecked))
}

// The verifier does not know the runtime library: each call of it is checked
// against the table in natives.rs
fn natives_match(f: &Function) -> Result<(), String> {
    for inst in f.blocks.iter().flat_map(|b| &b.code) {
        let Op::Native(name, args) = &inst.op else {
            continue;
        };
        let wrong = |why: &str| format!("line {}: '{name}': {why}", inst.line);
        let builtin = crate::natives::named(name).ok_or_else(|| wrong("no such method"))?;
        let types: Vec<&Type> = args.iter().map(|r| &f.regs[r.0]).collect();
        let gives = crate::natives::check(builtin, &types).map_err(wrong)?;
        let result = inst.result.map(|r| &f.regs[r.0]);
        match result {
            None if gives == Type::Void => {}
            Some(wanted) if *wanted == gives => {}
            _ => return Err(wrong("the result does not have its type")),
        }
    }
    Ok(())
}

/// The bytecode of a checked module
pub fn bytecode(checked: &Checked) -> Result<Bytecode, String> {
    let loaded = &checked.0;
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

/// The files that error reports quote. The module only names them, so only
/// Nawa source files are read: another file's text must not be printed
pub fn sources(checked: &Checked) -> Vec<SourceFile> {
    checked.files().iter()
        .map(|path| {
            let small = std::fs::metadata(path)
                .is_ok_and(|m| m.is_file() && m.len() <= MAX_SOURCE);
            let source = match small && path.ends_with(".nw") {
                true => std::fs::read_to_string(path).unwrap_or_default(),
                false => String::new(),
            };
            SourceFile { path: path.clone(), source }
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
    // Captured variables of a lambda are parameters too, hence the larger limit
    let count = number_of(fields, 2)?;
    if count > 4 * MAX_PARTS {
        return Err("too many parameters".into());
    }
    function.params = (0..count).map(Reg).collect();
    function.blocks.clear();
    Ok(Draft { function, calls: Vec::new() })
}

// A line that belongs to the function being read
fn inside(draft: &mut Draft, fields: &[&str]) -> Result<(), String> {
    let f = &mut draft.function;
    match fields[0] {
        "regs" => {
            for text in &fields[1..] {
                if f.regs.len() >= MAX_REGISTERS {
                    return Err("too many registers".into());
                }
                f.regs.push(kind(text)?);
            }
            if f.params.len() > f.regs.len() {
                return Err("more parameters than registers".into());
            }
        }
        "local" if f.locals.len() < MAX_REGISTERS => {
            f.locals.push((field(fields, 1)?.to_string(), kind(field(fields, 2)?)?))
        }
        "block" if f.blocks.len() < MAX_BLOCKS => f.blocks.push(Block::default()),
        "local" | "block" => return Err("too many locals or blocks".into()),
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
        "newtuple" => {
            let items = regs(a, 1)?;
            if items.len() > MAX_PARTS {
                return Err("too many places in a tuple".into());
            }
            Op::NewTuple(items)
        }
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
    // Types are copied while they are checked, so each one is kept small
    let mut parts = 0;
    let found = one_kind(&mut rest, 0, &mut parts)?;
    match rest.is_empty() {
        true => Ok(found),
        false => Err(format!("unknown type '{text}'")),
    }
}

// Reads one type off the front of "rest"
// "(A, B)": the types of a tuple or the parameters of a function value
fn kinds(rest: &mut &str, depth: usize, parts: &mut usize) -> Result<Vec<Type>, String> {
    let bad = || "a wrong list of types".to_string();
    *rest = rest.strip_prefix(" (").ok_or_else(bad)?;
    let mut found = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(')') {
            *rest = after;
            return Ok(found);
        }
        if !found.is_empty() {
            *rest = rest.strip_prefix(", ").ok_or_else(bad)?;
        }
        found.push(one_kind(rest, depth + 1, parts)?);
    }
}

fn one_kind(rest: &mut &str, depth: usize, parts: &mut usize) -> Result<Type, String> {
    let all = *rest;
    let unknown = || format!("unknown type '{all}'");
    *parts += 1;
    if depth > 64 || *parts > MAX_PARTS {
        return Err(unknown());
    }
    let end = rest.find([' ', ',', ')']).unwrap_or(rest.len());
    let word = &rest[..end];
    *rest = &rest[end..];
    let mut next = |rest: &mut &str, parts: &mut usize| {
        *rest = rest.strip_prefix(' ').ok_or_else(unknown)?;
        one_kind(rest, depth + 1, parts)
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
        "array" => Type::Array(Box::new(next(rest, parts)?)),
        "opt" => Type::Opt(Box::new(next(rest, parts)?)),
        "map" => {
            let key = next(rest, parts)?;
            Type::Map(Box::new(key), Box::new(next(rest, parts)?))
        }
        "tuple" => Type::Tuple(kinds(rest, depth, parts)?),
        "fn" => {
            let params = kinds(rest, depth, parts)?;
            *rest = rest.strip_prefix(" ->").ok_or_else(unknown)?;
            Type::Fn(params, Box::new(next(rest, parts)?))
        }
        // Objects are not carried yet
        _ => return Err(unknown()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "nawa-module\t1\nfunction\tscript\t0\tvoid\nblock\nend\t1\tret\t-\nend-module\t1\n";

    #[test]
    fn a_small_module_is_read() {
        let checked = check(read(SMALL).unwrap()).unwrap();
        assert!(bytecode(&checked).is_ok());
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
            let refused = read(&text).and_then(check);
            assert!(refused.is_err(), "{wrong}");
        }
    }

    // The script of a module with these registers and one instruction
    fn one(regs: &str, inst: &str) -> Result<Checked, String> {
        let body = format!("regs{regs}\nblock\n{inst}\nend\t1\tret\t-");
        read(&SMALL.replace("block\nend\t1\tret\t-", &body)).and_then(check)
    }

    #[test]
    fn a_call_of_the_runtime_must_match_what_it_takes() {
        let text = "i\t1\t0\tconst\tstr\t\"a\"\n";
        assert!(one("\tstr", &format!("{text}i\t1\t-\tnative\tConsole.writeLine\t0")).is_ok());
        for (call, said) in [
            ("-\tnative\tConsole.writeLine", "wrong arguments"),
            ("-\tnative\tMath.sqrt\t0", "wrong arguments"),
            ("-\tnative\tArray.add\t0\t0", "wrong arguments"),
            ("-\tnative\tString.trim\t0", "result"),
            ("-\tnative\tNo.such", "no such method"),
        ] {
            let error = one("\tstr", &format!("{text}i\t1\t{call}")).err().unwrap();
            assert!(error.contains(said), "{call}: {error}");
        }
    }

    #[test]
    fn types_of_tuples_and_functions_are_read() {
        assert_eq!(kind("tuple (i64, str)"), Ok(Type::Tuple(vec![Type::I64, Type::Str])));
        assert_eq!(kind("fn () -> void"), Ok(Type::Fn(vec![], Box::new(Type::Void))));
        assert!(kind("array fn (i64, opt tuple (str, str)) -> bool").is_ok());
        for wrong in ["tuple", "tuple (", "tuple (i64,str)", "fn (i64)", "tuple (i64, )"] {
            assert!(kind(wrong).is_err(), "{wrong}");
        }
        let huge = format!("tuple ({}i64)", "i64, ".repeat(MAX_PARTS));
        assert!(kind(&huge).is_err());
    }

    #[test]
    fn what_is_too_large_is_refused() {
        let regs = "\ti64".repeat(MAX_REGISTERS + 1);
        assert!(one(&regs, "").err().unwrap().contains("too many registers"));
        let many = "block\n".repeat(MAX_BLOCKS + 1);
        let text = SMALL.replace("block\n", &many);
        assert!(read(&text).err().unwrap().contains("too many locals or blocks"));
    }

    #[test]
    fn only_nawa_files_are_quoted() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let checked = check(read(&SMALL.replace("function", &format!("file\t{path}\nfunction"))).unwrap());
        assert!(sources(&checked.unwrap())[0].source.is_empty());
    }
}
