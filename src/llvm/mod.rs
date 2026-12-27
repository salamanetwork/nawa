// LLVM IR as text, written from NIR (docs/LLVM.md), and the clang call that
// makes it a program
pub mod link;
#[cfg(test)]
mod tests;

use crate::nir::{BinOp, BlockId, Callee, Check, CmpOp, Const, Function, Module, Op, Reg};
use crate::nir::{Terminator, Type, UnOp};
use crate::limits::Limit;
use crate::numbers::Unsigned;
use crate::sources::SourceFile;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

// What the runtime and LLVM give
const DECLARATIONS: &str = "\
declare void @nawa_rt_start()
declare void @nawa_rt_stack(ptr, ptr, ptr)
declare void @nawa_rt_function(i32, ptr, i64)
declare void @nawa_rt_finish()
declare void @nawa_rt_source(ptr, i64, ptr, i64)
declare void @nawa_rt_fail(ptr, i64, i64) noreturn cold
declare void @nawa_rt_print_i64(i64, i64)
declare void @nawa_rt_print_u64(i64, i64)
declare void @nawa_rt_print_f64(double, i64)
declare void @nawa_rt_print_bool(i8 zeroext, i64)
declare void @nawa_rt_roots(ptr)
declare void @nawa_rt_print_char(i32, i64)
declare ptr @nawa_rt_text_char(i32)
declare i64 @nawa_rt_length(ptr)
declare i32 @nawa_rt_char_at(ptr, i64, i64)
declare ptr @nawa_rt_slice(ptr, i64, i64, i32, i64)
declare zeroext i8 @nawa_rt_test(i32, ptr, ptr)
declare ptr @nawa_rt_change(i32, ptr)
declare ptr @nawa_rt_replace(ptr, ptr, ptr, i64)
declare ptr @nawa_rt_repeat(ptr, i64, i64)
declare ptr @nawa_rt_pad(ptr, i64, i32, i32, i64)
declare zeroext i8 @nawa_rt_is_letter(i32)
declare ptr @nawa_rt_to_fixed(double, i64, i64)
declare double @nawa_rt_sqrt(double, i64)
declare i64 @nawa_rt_abs_int(i64, i64)
declare double @nawa_rt_abs_float(double)
declare i64 @nawa_rt_min_int(i64, i64)
declare i64 @nawa_rt_max_int(i64, i64)
declare double @nawa_rt_min_float(double, double)
declare double @nawa_rt_max_float(double, double)
declare zeroext i8 @nawa_rt_approx_equal(double, double)
declare i32 @nawa_rt_fit_char(i32, i32, i64)
declare void @nawa_rt_fit_string(i32, ptr, i64)
declare void @nawa_rt_constant(ptr, ptr, i64)
declare ptr @nawa_rt_concat(ptr, i64)
declare ptr @nawa_rt_text_i64(i64)
declare ptr @nawa_rt_text_u64(i64)
declare ptr @nawa_rt_text_f64(double)
declare ptr @nawa_rt_text_bool(i8 zeroext)
declare i32 @nawa_rt_compare(ptr, ptr)
declare void @nawa_rt_print_text(ptr, i64)
declare void @nawa_rt_text_not_equal(ptr, ptr, i64) noreturn cold
declare i64 @nawa_rt_pow_int(i64, i64, i64)
declare double @nawa_rt_pow_float(double, double)
declare void @nawa_rt_bad_shift(i64, i64) noreturn cold
declare i64 @nawa_rt_to_int(double, i64)
declare void @nawa_rt_negative_unsigned(i64, i64) noreturn cold
declare void @nawa_rt_no_fit(i64, ptr, i64, i64, i64, i64) noreturn cold
declare double @nawa_rt_float32(double, i64)
declare void @nawa_rt_not_equal(i32, i64, i64, i64) noreturn cold
declare i64 @nawa_rt_unsigned(i32, i64, i32, i64, i32, i64)
declare {i64, i1} @llvm.sadd.with.overflow.i64(i64, i64)
declare {i64, i1} @llvm.ssub.with.overflow.i64(i64, i64)
declare {i64, i1} @llvm.smul.with.overflow.i64(i64, i64)
";

// The calls that are running, for error reports: which function each one is,
// and the line it is calling from. The first is the script. As in the VM, there
// is room for 10000
const DEPTH: usize = 10_000;

// Line and message, as diagnostics.rs reads them
type Built<T> = Result<T, String>;

fn unsupported(line: usize, what: &str) -> String {
    format!("line {line}: not supported by 'nawa build' yet: {what}")
}

// The constant texts of the program
#[derive(Default)]
struct Texts {
    defined: String,
    names: HashMap<String, String>,
    // The String values written in the program: the global that holds each
    objects: Vec<(String, String, usize)>,
    object_names: HashMap<String, String>,
}

impl Texts {
    // The global that holds the object of a String written in the program
    fn object(&mut self, text: &str) -> String {
        if let Some(global) = self.object_names.get(text) {
            return global.clone();
        }
        let (bytes, length) = self.add(text);
        let global = format!("@c{}", self.objects.len());
        let _ = writeln!(self.defined, "{global} = internal global ptr null");
        self.objects.push((global.clone(), bytes, length));
        self.object_names.insert(text.into(), global.clone());
        global
    }

    // The global's name and its length in bytes
    fn add(&mut self, text: &str) -> (String, usize) {
        let count = self.names.len();
        let name = match self.names.get(text) {
            Some(name) => name.clone(),
            None => {
                let name = format!("@s{count}");
                let mut escaped = String::new();
                for byte in text.bytes() {
                    match byte {
                        b' '..=b'~' if byte != b'"' && byte != b'\\' => escaped.push(byte.into()),
                        _ => {
                            let _ = write!(escaped, "\\{byte:02X}");
                        }
                    }
                }
                let _ = writeln!(
                    self.defined,
                    "{name} = private unnamed_addr constant [{} x i8] c\"{escaped}\"",
                    text.len(),
                );
                self.names.insert(text.into(), name.clone());
                name
            }
        };
        (name, text.len())
    }
}

/// The whole program: what the script at "entry" reaches, and "main".
/// "files" are embedded for error reports
pub fn emit(module: &Module, entry: usize, files: &[SourceFile]) -> Built<String> {
    let mut out = String::from(DECLARATIONS);
    let mut texts = Texts::default();
    let mut written = vec![false; module.functions.len()];
    let mut waiting = vec![entry];
    while let Some(index) = waiting.pop() {
        if !std::mem::replace(&mut written[index], true) {
            let f = &module.functions[index];
            function(&mut out, f, index, &mut waiting, &mut texts)?;
        }
    }
    let _ = write!(
        out,
        "\n@nawa_depth = internal global i64 1\n\
         @nawa_ids = internal global [{DEPTH} x i32] zeroinitializer\n\
         @nawa_lines = internal global [{DEPTH} x i64] zeroinitializer\n\
         @nawa_roots = internal global ptr null\n",
    );
    out.push_str("\ndefine i32 @main() {\n  call void @nawa_rt_start()\n");
    for file in files {
        let (path, path_length) = texts.add(&file.path);
        let (source, length) = texts.add(&file.source);
        let _ = writeln!(
            out,
            "  call void @nawa_rt_source(ptr {path}, i64 {path_length}, ptr {source}, i64 {length})",
        );
    }
    out.push_str(
        "  call void @nawa_rt_stack(ptr @nawa_depth, ptr @nawa_ids, ptr @nawa_lines)\n",
    );
    out.push_str("  call void @nawa_rt_roots(ptr @nawa_roots)\n");
    for (global, bytes, length) in &texts.objects {
        let _ = writeln!(out, "  call void @nawa_rt_constant(ptr {global}, ptr {bytes}, i64 {length})");
    }
    for (index, f) in module.functions.iter().enumerate().filter(|(i, _)| written[*i]) {
        let (name, length) = texts.add(&f.name);
        let _ = writeln!(out, "  call void @nawa_rt_function(i32 {index}, ptr {name}, i64 {length})");
    }
    let _ = writeln!(out, "  store i32 {entry}, ptr @nawa_ids");
    let _ = write!(
        out,
        "  call void @nawa_f{entry}()\n  call void @nawa_rt_finish()\n  ret i32 0\n}}\n\n{}",
        texts.defined,
    );
    Ok(out)
}

// The LLVM type of the values built so far
fn llvm_type(ty: &Type, line: usize) -> Built<&'static str> {
    match ty {
        Type::I64 | Type::U64 => Ok("i64"),
        Type::F64 => Ok("double"),
        Type::Bool => Ok("i1"),
        Type::Str => Ok("ptr"),
        Type::Dec => Err(unsupported(line, "Decimal")),
        Type::Obj(_) | Type::Iface(_) => Err(unsupported(line, "classes and interfaces")),
        Type::Array(_) | Type::Map(..) | Type::Tuple(_) | Type::List => {
            Err(unsupported(line, "collections"))
        }
        Type::Opt(_) => Err(unsupported(line, "values that may be null")),
        Type::Char => Ok("i32"), // The code point
        _ => Err(unsupported(line, "this type")),
    }
}

// One function being written
struct Writer<'a> {
    out: &'a mut String,
    texts: &'a mut Texts,
    f: &'a Function,
    constants: HashMap<Reg, String>,
    // UnsignedInteger64 registers that still hold an Int, sign and all
    ints: HashSet<Reg>,
    names: usize, // For the values and labels that are not NIR registers
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        self.out.push_str("  ");
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn fresh(&mut self) -> usize {
        self.names += 1;
        self.names
    }

    fn value(&self, r: Reg) -> String {
        self.constants.get(&r).cloned().unwrap_or_else(|| format!("%r{}", r.0))
    }

    fn ty(&self, r: Reg) -> &Type {
        &self.f.regs[r.0]
    }

    // A new name for the result of "text"
    fn temporary(&mut self, text: &str) -> String {
        let name = format!("%t{}", self.fresh());
        self.line(&format!("{name} = {text}"));
        name
    }

    // Goes on only if "condition" is false; "call" ends the program
    fn check(&mut self, condition: &str, call: &str) {
        let n = self.fresh();
        self.line(&format!("br i1 {condition}, label %bad{n}, label %good{n}"));
        let _ = writeln!(self.out, "bad{n}:");
        self.line(call);
        self.line("unreachable");
        let _ = writeln!(self.out, "good{n}:");
    }

    fn fail_if(&mut self, condition: &str, message: &str, line: usize) {
        let (name, length) = self.texts.add(message);
        let call = format!("call void @nawa_rt_fail(ptr {name}, i64 {length}, i64 {line})");
        self.check(condition, &call);
    }

    // Fails when an Int is negative: it is about to become unsigned
    fn not_negative(&mut self, value: &str, line: usize) {
        let negative = self.temporary(&format!("icmp slt i64 {value}, 0"));
        let call = format!("call void @nawa_rt_negative_unsigned(i64 {value}, i64 {line})");
        self.check(&negative, &call);
    }

    // For comparing: an i128 holds every Int and every UnsignedInteger64
    fn wide(&mut self, r: Reg) -> String {
        let signed = self.ints.contains(&r) || *self.ty(r) == Type::I64;
        let extend = if signed { "sext" } else { "zext" };
        let value = self.value(r);
        self.temporary(&format!("{extend} i64 {value} to i128"))
    }

    // Puts the call on the stack of calls around "text", which makes it
    fn call(&mut self, to: usize, text: &str, line: usize) {
        let depth = self.temporary("load i64, ptr @nawa_depth");
        let full = self.temporary(&format!("icmp sge i64 {depth}, {DEPTH}"));
        self.fail_if(&full, "stack overflow", line);
        let caller = self.temporary(&format!("sub i64 {depth}, 1"));
        let at = self.temporary(&format!("getelementptr i64, ptr @nawa_lines, i64 {caller}"));
        self.line(&format!("store i64 {line}, ptr {at}"));
        let id = self.temporary(&format!("getelementptr i32, ptr @nawa_ids, i64 {depth}"));
        self.line(&format!("store i32 {to}, ptr {id}"));
        let inside = self.temporary(&format!("add i64 {depth}, 1"));
        self.line(&format!("store i64 {inside}, ptr @nawa_depth"));
        self.line(text);
        self.line(&format!("store i64 {depth}, ptr @nawa_depth"));
    }

    // An Int where an UnsignedInteger64 goes keeps its sign only in arithmetic
    fn plain(&self, r: Reg, line: usize) -> Built<()> {
        if self.ints.contains(&r) {
            return Err(unsupported(line, "an Int used as an UnsignedInteger64"));
        }
        Ok(())
    }

    // Takes this function's frame off the shadow stack
    fn leave(&mut self, slots: usize) {
        if slots > 0 {
            self.line("store ptr %previous, ptr @nawa_roots");
        }
    }

    // A method of String, Char, Float or Math
    fn native(&mut self, result: Reg, name: &str, args: &[Reg], line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let v: Vec<String> = args.iter().map(|a| self.value(*a)).collect();
        let types: Vec<Type> = args.iter().map(|a| self.ty(*a).clone()).collect();
        // A runtime function that gives a Bool as a byte
        let boolean = |w: &mut Self, call: String| {
            let byte = w.temporary(&format!("call zeroext i8 @{call}"));
            w.line(&format!("{r} = icmp ne i8 {byte}, 0"));
        };
        let call = match (name, types.as_slice()) {
            ("String.contains" | "String.startsWith" | "String.endsWith", [Type::Str, Type::Str]) => {
                let which = match name {
                    "String.contains" => 0,
                    "String.startsWith" => 1,
                    _ => 2,
                };
                boolean(self, format!("nawa_rt_test(i32 {which}, ptr {}, ptr {})", v[0], v[1]));
                return Ok(());
            }
            ("Char.isLetter", [Type::Char]) => {
                boolean(self, format!("nawa_rt_is_letter(i32 {})", v[0]));
                return Ok(());
            }
            ("Math.approxEqual", [Type::F64, Type::F64]) => {
                boolean(self, format!("nawa_rt_approx_equal(double {}, double {})", v[0], v[1]));
                return Ok(());
            }
            ("Char.isDigit", [Type::Char]) => {
                let from_zero = self.temporary(&format!("sub i32 {}, 48", v[0]));
                self.line(&format!("{r} = icmp ult i32 {from_zero}, 10"));
                return Ok(());
            }
            ("Char.code", [Type::Char]) => {
                self.line(&format!("{r} = zext i32 {} to i64", v[0]));
                return Ok(());
            }
            ("String.trim" | "String.toUpper" | "String.toLower", [Type::Str]) => {
                let which = match name {
                    "String.trim" => 0,
                    "String.toUpper" => 1,
                    _ => 2,
                };
                format!("ptr @nawa_rt_change(i32 {which}, ptr {})", v[0])
            }
            ("String.replace", [Type::Str, Type::Str, Type::Str]) => format!(
                "ptr @nawa_rt_replace(ptr {}, ptr {}, ptr {}, i64 {line})", v[0], v[1], v[2]
            ),
            ("String.repeat", [Type::Str, Type::I64]) => {
                format!("ptr @nawa_rt_repeat(ptr {}, i64 {}, i64 {line})", v[0], v[1])
            }
            ("String.padLeft" | "String.padRight", [Type::Str, Type::I64, Type::Char]) => {
                let left = u8::from(name == "String.padLeft");
                format!(
                    "ptr @nawa_rt_pad(ptr {}, i64 {}, i32 {}, i32 {left}, i64 {line})",
                    v[0], v[1], v[2]
                )
            }
            ("Float.toFixed", [Type::F64, Type::I64]) => {
                format!("ptr @nawa_rt_to_fixed(double {}, i64 {}, i64 {line})", v[0], v[1])
            }
            ("Math.sqrt", [Type::F64]) => format!("double @nawa_rt_sqrt(double {}, i64 {line})", v[0]),
            ("Math.abs", [Type::I64]) => format!("i64 @nawa_rt_abs_int(i64 {}, i64 {line})", v[0]),
            ("Math.abs", [Type::F64]) => format!("double @nawa_rt_abs_float(double {})", v[0]),
            ("Math.min" | "Math.max", [Type::I64, Type::I64]) => {
                let which = &name[5..];
                format!("i64 @nawa_rt_{which}_int(i64 {}, i64 {})", v[0], v[1])
            }
            ("Math.min" | "Math.max", [Type::F64, Type::F64]) => {
                let which = &name[5..];
                format!("double @nawa_rt_{which}_float(double {}, double {})", v[0], v[1])
            }
            _ => return Err(unsupported(line, &format!("'{name}'"))),
        };
        self.line(&format!("{r} = call {call}"));
        Ok(())
    }

    fn concat(&mut self, result: Reg, parts: &[Reg]) {
        for (i, part) in parts.iter().enumerate() {
            let at = self.temporary(&format!("getelementptr ptr, ptr %parts, i64 {i}"));
            let x = self.value(*part);
            self.line(&format!("store ptr {x}, ptr {at}"));
        }
        // With no parts there is no room either
        let from = if parts.is_empty() { "null" } else { "%parts" };
        let count = parts.len();
        self.line(&format!("%r{} = call ptr @nawa_rt_concat(ptr {from}, i64 {count})", result.0));
    }

    fn to_text(&mut self, result: Reg, from: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let x = self.value(from);
        let call = match self.ty(from).clone() {
            Type::I64 => format!("nawa_rt_text_i64(i64 {x})"),
            Type::Str => {
                self.line(&format!("{r} = select i1 true, ptr {x}, ptr null"));
                return Ok(());
            }
            Type::Char => format!("nawa_rt_text_char(i32 {x})"),
            Type::U64 if self.ints.contains(&from) => format!("nawa_rt_text_i64(i64 {x})"),
            Type::U64 => format!("nawa_rt_text_u64(i64 {x})"),
            Type::F64 => format!("nawa_rt_text_f64(double {x})"),
            Type::Bool => {
                let byte = self.temporary(&format!("zext i1 {x} to i8"));
                format!("nawa_rt_text_bool(i8 zeroext {byte})")
            }
            other => {
                llvm_type(&other, line)?;
                return Err(unsupported(line, "making text of this value"));
            }
        };
        self.line(&format!("{r} = call ptr @{call}"));
        Ok(())
    }

    fn binary(&mut self, result: Reg, op: BinOp, a: Reg, b: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let (x, y) = (self.value(a), self.value(b));
        match self.ty(result) {
            Type::I64 => {}
            Type::Str if op == BinOp::Add => {
                self.concat(result, &[a, b]);
                return Ok(());
            }
            Type::U64 => {
                let code = match op {
                    BinOp::Add => Unsigned::Add,
                    BinOp::Sub => Unsigned::Sub,
                    BinOp::Mul => Unsigned::Mul,
                    BinOp::Div => Unsigned::Div,
                    BinOp::Rem => Unsigned::Rem,
                    BinOp::BitAnd => Unsigned::BitAnd,
                    BinOp::BitOr => Unsigned::BitOr,
                    BinOp::BitXor => Unsigned::BitXor,
                    BinOp::Shl => Unsigned::Shl,
                    BinOp::Shr => Unsigned::Shr,
                    BinOp::Pow => Unsigned::Pow,
                };
                let is_int = |w: &Self, r: Reg| {
                    u8::from(w.ints.contains(&r) || *w.ty(r) == Type::I64)
                };
                let (left, right) = (is_int(self, a), is_int(self, b));
                self.line(&format!(
                    "{r} = call i64 @nawa_rt_unsigned(i32 {}, i64 {x}, i32 {left}, i64 {y}, \
                     i32 {right}, i64 {line})",
                    code as u32,
                ));
                return Ok(());
            }
            Type::F64 => {
                let name = match op {
                    BinOp::Add => "fadd",
                    BinOp::Sub => "fsub",
                    BinOp::Mul => "fmul",
                    BinOp::Div => "fdiv",
                    BinOp::Rem => "frem",
                    BinOp::Pow => {
                        self.line(&format!(
                            "{r} = call double @nawa_rt_pow_float(double {x}, double {y})"
                        ));
                        return Ok(());
                    }
                    _ => return Err(unsupported(line, "this operator")),
                };
                self.line(&format!("{r} = {name} double {x}, {y}"));
                return Ok(());
            }
            _ => return Err(unsupported(line, "this operator on these values")),
        }
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                let name = match op {
                    BinOp::Add => "sadd",
                    BinOp::Sub => "ssub",
                    _ => "smul",
                };
                let both = self.temporary(&format!(
                    "call {{i64, i1}} @llvm.{name}.with.overflow.i64(i64 {x}, i64 {y})"
                ));
                let over = self.temporary(&format!("extractvalue {{i64, i1}} {both}, 1"));
                self.fail_if(&over, "integer overflow", line);
                self.line(&format!("{r} = extractvalue {{i64, i1}} {both}, 0"));
            }
            BinOp::Div | BinOp::Rem => {
                let zero = self.temporary(&format!("icmp eq i64 {y}, 0"));
                self.fail_if(&zero, "division by zero", line);
                let lowest = self.temporary(&format!("icmp eq i64 {x}, {}", i64::MIN));
                let minus = self.temporary(&format!("icmp eq i64 {y}, -1"));
                let over = self.temporary(&format!("and i1 {lowest}, {minus}"));
                self.fail_if(&over, "integer overflow", line);
                let name = if op == BinOp::Div { "sdiv" } else { "srem" };
                self.line(&format!("{r} = {name} i64 {x}, {y}"));
            }
            BinOp::Shl | BinOp::Shr => {
                let outside = self.temporary(&format!("icmp ugt i64 {y}, 63"));
                let call = format!("call void @nawa_rt_bad_shift(i64 {y}, i64 {line})");
                self.check(&outside, &call);
                let name = if op == BinOp::Shl { "shl" } else { "ashr" };
                self.line(&format!("{r} = {name} i64 {x}, {y}"));
            }
            BinOp::Pow => {
                self.line(&format!("{r} = call i64 @nawa_rt_pow_int(i64 {x}, i64 {y}, i64 {line})"));
            }
            BinOp::BitAnd => self.line(&format!("{r} = and i64 {x}, {y}")),
            BinOp::BitOr => self.line(&format!("{r} = or i64 {x}, {y}")),
            BinOp::BitXor => self.line(&format!("{r} = xor i64 {x}, {y}")),
        }
        Ok(())
    }

    fn compare(&mut self, result: Reg, op: CmpOp, a: Reg, b: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let (left, right) = (self.ty(a).clone(), self.ty(b).clone());
        let (signed, ordered) = match op {
            CmpOp::Eq => ("eq", "oeq"),
            CmpOp::Ne => ("ne", "une"),
            CmpOp::Lt => ("slt", "olt"),
            CmpOp::Le => ("sle", "ole"),
            CmpOp::Gt => ("sgt", "ogt"),
            CmpOp::Ge => ("sge", "oge"),
        };
        let text = match (&left, &right) {
            (Type::F64, Type::F64) => {
                format!("fcmp {ordered} double {}, {}", self.value(a), self.value(b))
            }
            (Type::I64, Type::I64) => {
                format!("icmp {signed} i64 {}, {}", self.value(a), self.value(b))
            }
            (Type::Bool, Type::Bool) if matches!(op, CmpOp::Eq | CmpOp::Ne) => {
                format!("icmp {signed} i1 {}, {}", self.value(a), self.value(b))
            }
            (Type::Char, Type::Char) => {
                format!("icmp {signed} i32 {}, {}", self.value(a), self.value(b))
            }
            (Type::Str, Type::Str) => {
                let (x, y) = (self.value(a), self.value(b));
                let order = self.temporary(&format!("call i32 @nawa_rt_compare(ptr {x}, ptr {y})"));
                format!("icmp {signed} i32 {order}, 0")
            }
            (Type::U64 | Type::I64, Type::U64 | Type::I64) => {
                let (x, y) = (self.wide(a), self.wide(b));
                format!("icmp {signed} i128 {x}, {y}")
            }
            _ => return Err(unsupported(line, "comparing these values")),
        };
        self.line(&format!("{r} = {text}"));
        Ok(())
    }

    fn convert(&mut self, result: Reg, from: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let x = self.value(from);
        let int = self.ints.contains(&from);
        match (self.ty(from).clone(), self.ty(result).clone()) {
            (Type::I64, Type::F64) => self.line(&format!("{r} = sitofp i64 {x} to double")),
            (Type::U64, Type::F64) => {
                let name = if int { "sitofp" } else { "uitofp" };
                self.line(&format!("{r} = {name} i64 {x} to double"));
            }
            (Type::F64, Type::I64) => {
                self.line(&format!("{r} = call i64 @nawa_rt_to_int(double {x}, i64 {line})"));
            }
            (Type::U64, Type::I64) => {
                if !int {
                    let over = self.temporary(&format!("icmp slt i64 {x}, 0"));
                    self.fail_if(&over, "integer overflow", line);
                }
                self.line(&format!("{r} = select i1 true, i64 {x}, i64 0"));
            }
            // "ints" has the result of the first one: the sign stays
            (Type::I64 | Type::U64, Type::U64) | (Type::I64, Type::I64) => {
                self.line(&format!("{r} = select i1 true, i64 {x}, i64 0"));
            }
            (Type::F64, Type::F64) => {
                self.line(&format!("{r} = select i1 true, double {x}, double 0.0"));
            }
            // A narrow text type to String, or back after its check
            (Type::Str, Type::Str) => self.line(&format!("{r} = select i1 true, ptr {x}, ptr null")),
            (Type::Char, Type::Char) => self.line(&format!("{r} = select i1 true, i32 {x}, i32 0")),
            _ => return Err(unsupported(line, "this conversion")),
        }
        Ok(())
    }

    // A value on its way into a type with a narrower range
    fn fit(&mut self, result: Reg, limit: Limit, from: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let x = self.value(from);
        let source = self.ty(from).clone();
        match (limit, source, self.ty(result).clone()) {
            (Limit::UInt64, Type::I64 | Type::U64, Type::U64) => {
                if *self.ty(from) == Type::I64 || self.ints.contains(&from) {
                    self.not_negative(&x, line);
                }
                self.line(&format!("{r} = select i1 true, i64 {x}, i64 0"));
            }
            (Limit::AnsiChar | Limit::WideChar, Type::Char, Type::Char) => {
                let last = limit.last_code();
                self.line(&format!(
                    "{r} = call i32 @nawa_rt_fit_char(i32 {x}, i32 {last}, i64 {line})"
                ));
            }
            (Limit::ShortString | Limit::AnsiString, Type::Str, Type::Str) => {
                let which = u8::from(limit == Limit::AnsiString);
                self.line(&format!("call void @nawa_rt_fit_string(i32 {which}, ptr {x}, i64 {line})"));
                self.line(&format!("{r} = select i1 true, ptr {x}, ptr null"));
            }
            (Limit::Float32, Type::F64, Type::F64) => {
                self.line(&format!("{r} = call double @nawa_rt_float32(double {x}, i64 {line})"));
            }
            (_, Type::I64, Type::I64) => {
                let Some((low, high)) = limit.range() else {
                    return Err(unsupported(line, "this conversion"));
                };
                let below = self.temporary(&format!("icmp slt i64 {x}, {low}"));
                let above = self.temporary(&format!("icmp sgt i64 {x}, {high}"));
                let outside = self.temporary(&format!("or i1 {below}, {above}"));
                let (name, length) = self.texts.add(limit.name());
                let call = format!(
                    "call void @nawa_rt_no_fit(i64 {x}, ptr {name}, i64 {length}, i64 {low}, \
                     i64 {high}, i64 {line})"
                );
                self.check(&outside, &call);
                self.line(&format!("{r} = select i1 true, i64 {x}, i64 0"));
            }
            (_, from_type, to_type) => {
                llvm_type(&from_type, line)?;
                llvm_type(&to_type, line)?;
                return Err(unsupported(line, "this conversion"));
            }
        }
        Ok(())
    }

    // "assert a == b": a failure shows both values
    fn equal(&mut self, a: Reg, b: Reg, line: usize) -> Built<()> {
        self.plain(a, line)?;
        self.plain(b, line)?;
        let ty = self.ty(a).clone();
        llvm_type(&ty, line)?;
        if ty != *self.ty(b) {
            return Err(unsupported(line, "comparing these values"));
        }
        let (x, y) = (self.value(a), self.value(b));
        if ty == Type::Str {
            let order = self.temporary(&format!("call i32 @nawa_rt_compare(ptr {x}, ptr {y})"));
            let different = self.temporary(&format!("icmp ne i32 {order}, 0"));
            let call = format!("call void @nawa_rt_text_not_equal(ptr {x}, ptr {y}, i64 {line})");
            self.check(&different, &call);
            return Ok(());
        }
        let (kind, different) = match ty {
            Type::F64 => (2, format!("fcmp une double {x}, {y}")),
            Type::Char => (4, format!("icmp ne i32 {x}, {y}")),
            Type::Bool => (3, format!("icmp ne i1 {x}, {y}")),
            ref other => (u32::from(*other == Type::U64), format!("icmp ne i64 {x}, {y}")),
        };
        let different = self.temporary(&different);
        let n = self.fresh();
        self.line(&format!("br i1 {different}, label %bad{n}, label %good{n}"));
        let _ = writeln!(self.out, "bad{n}:");
        // The runtime takes both as the bits of an i64
        let bits = |w: &mut Self, v: &str| match ty {
            Type::F64 => w.temporary(&format!("bitcast double {v} to i64")),
            Type::Bool => w.temporary(&format!("zext i1 {v} to i64")),
            Type::Char => w.temporary(&format!("zext i32 {v} to i64")),
            _ => v.to_string(),
        };
        let (left, right) = (bits(self, &x), bits(self, &y));
        self.line(&format!(
            "call void @nawa_rt_not_equal(i32 {kind}, i64 {left}, i64 {right}, i64 {line})"
        ));
        self.line("unreachable");
        let _ = writeln!(self.out, "good{n}:");
        Ok(())
    }

    fn print(&mut self, value: Reg, line: usize) -> Built<()> {
        let x = self.value(value);
        let (kind, argument) = match self.ty(value) {
            Type::Str => ("text", format!("ptr {x}")),
            Type::Char => ("char", format!("i32 {x}")),
            Type::I64 => ("i64", format!("i64 {x}")),
            Type::U64 if self.ints.contains(&value) => ("i64", format!("i64 {x}")),
            Type::U64 => ("u64", format!("i64 {x}")),
            Type::F64 => ("f64", format!("double {x}")),
            Type::Bool => {
                let byte = self.temporary(&format!("zext i1 {x} to i8"));
                ("bool", format!("i8 zeroext {byte}"))
            }
            other => {
                llvm_type(other, line)?;
                return Err(unsupported(line, "echo! of this value"));
            }
        };
        self.line(&format!("call void @nawa_rt_print_{kind}({argument}, i64 {line})"));
        Ok(())
    }
}

fn function(
    out: &mut String,
    f: &Function,
    index: usize,
    waiting: &mut Vec<usize>,
    texts: &mut Texts,
) -> Built<()> {
    let line = f.blocks.first().map_or(0, |b| b.line);
    if f.external {
        return Err(unsupported(line, &f.name));
    }
    let line = f.blocks.iter().flat_map(|b| &b.code).next().map_or(line, |i| i.line);
    let returns = match f.returns {
        Type::Void => "void",
        ref other => llvm_type(other, line)?,
    };
    let params = f.params.iter()
        .map(|r| Ok(format!("{} %r{}", llvm_type(&f.regs[r.0], line)?, r.0)))
        .collect::<Built<Vec<_>>>()?
        .join(", ");
    let mut w = Writer {
        out,
        texts,
        f,
        constants: HashMap::new(),
        ints: HashSet::new(),
        names: 0,
    };
    // Constants and Ints passing as unsigned are needed wherever they are used
    let mut cleared = HashSet::new();
    for inst in f.blocks.iter().flat_map(|b| &b.code) {
        if let Op::Clear(local) = inst.op {
            cleared.insert(local);
        }
        let Some(result) = inst.result else {
            continue;
        };
        match &inst.op {
            Op::Const(constant) => match constant {
                Const::Int(v) => {
                    w.constants.insert(result, v.to_string());
                }
                Const::UInt(v) => {
                    w.constants.insert(result, v.to_string());
                }
                Const::Float(v) => {
                    w.constants.insert(result, format!("0x{:016X}", v.to_bits()));
                }
                Const::Bool(v) => {
                    w.constants.insert(result, v.to_string());
                }
                Const::Str(_) => {} // Loaded where it is made
                Const::Char(v) => {
                    w.constants.insert(result, u32::from(*v).to_string());
                }
                Const::Dec(_) => return Err(unsupported(inst.line, "Decimal")),
                Const::Null(_) => return Err(unsupported(inst.line, "null")),
            },
            Op::Convert(from) if f.regs[result.0] == Type::U64 && f.regs[from.0] == Type::I64 => {
                w.ints.insert(result);
            }
            _ => {}
        }
    }

    // LLVM's first block cannot be jumped to; NIR's can
    let _ = writeln!(w.out, "\ndefine internal {returns} @nawa_f{index}({params}) {{\nstart:");
    // The references of this function live in a frame the collector walks.
    // A String written in the program is never collected, so it needs no place
    let constant: HashSet<usize> = f.blocks.iter().flat_map(|b| &b.code)
        .filter(|i| matches!(i.op, Op::Const(_)))
        .filter_map(|i| i.result.map(|r| r.0))
        .collect();
    let rooted_locals: Vec<usize> = (0..f.locals.len()).filter(|n| f.locals[*n].1 == Type::Str).collect();
    let rooted: Vec<usize> = (0..f.regs.len())
        .filter(|r| f.regs[*r] == Type::Str && !constant.contains(r))
        .collect();
    let slots = rooted_locals.len() + rooted.len();
    if slots > 0 {
        let frame = format!("{{ ptr, i64, [{slots} x ptr] }}");
        w.line(&format!("%frame = alloca {frame}"));
        w.line(&format!("store {frame} zeroinitializer, ptr %frame"));
        let names = rooted_locals.iter().map(|n| format!("%l{n}"))
            .chain(rooted.iter().map(|r| format!("%s{r}")));
        for (slot, name) in names.enumerate() {
            w.line(&format!("{name} = getelementptr {frame}, ptr %frame, i64 0, i32 2, i64 {slot}"));
        }
        w.line("%previous = load ptr, ptr @nawa_roots");
        w.line("store ptr %previous, ptr %frame");
        let count = format!("getelementptr {frame}, ptr %frame, i64 0, i32 1");
        let count = w.temporary(&count);
        w.line(&format!("store i64 {slots}, ptr {count}"));
        for param in f.params.iter().filter(|p| f.regs[p.0] == Type::Str) {
            w.line(&format!("store ptr %r{0}, ptr %s{0}", param.0));
        }
        w.line("store ptr %frame, ptr @nawa_roots");
    }
    // Room for the parts of the longest text being joined
    let parts = f.blocks.iter().flat_map(|b| &b.code)
        .map(|i| match &i.op {
            Op::Concat(list) => list.len(),
            Op::Binary(BinOp::Add, a, _) if f.regs[a.0] == Type::Str => 2,
            _ => 0,
        })
        .max()
        .unwrap_or(0);
    if parts > 0 {
        w.line(&format!("%parts = alloca [{parts} x ptr]"));
    }
    let mut types = Vec::new();
    for (number, (_, ty)) in f.locals.iter().enumerate() {
        // A local whose type is not built yet is refused where it is used
        let rooted = *ty == Type::Str;
        let ty = llvm_type(ty, line).ok();
        if let Some(ty) = ty.filter(|_| !rooted) {
            w.line(&format!("%l{number} = alloca {ty}"));
        }
        types.push(ty);
    }
    // Whether a local declared without a value has one now
    for local in &cleared {
        w.line(&format!("%set{local} = alloca i1"));
    }
    w.line("br label %b0");
    let reached = reachable(f);
    for (number, block) in f.blocks.iter().enumerate() {
        let _ = writeln!(w.out, "b{number}:");
        // Nothing goes to this block: what is in it does not matter
        if !reached[number] {
            w.line("unreachable");
            continue;
        }
        for inst in &block.code {
            let at = inst.line;
            let result = inst.result;
            let r = result.map_or(String::new(), |r| format!("%r{}", r.0));
            match (&inst.op, result) {
                (Op::Const(Const::Str(text)), Some(_)) => {
                    let global = w.texts.object(text);
                    w.line(&format!("{r} = load ptr, ptr {global}"));
                }
                (Op::Const(_), _) => {} // Written where it is used
                (Op::ToString(from), Some(to)) => w.to_text(to, *from, at)?,
                (Op::Concat(parts), Some(to)) => w.concat(to, parts),
                (Op::Clear(local), _) => {
                    types[*local].ok_or_else(|| llvm_type(&f.locals[*local].1, at).unwrap_err())?;
                    w.line(&format!("store i1 false, ptr %set{local}"));
                }
                (Op::Load(local), Some(_)) => {
                    let ty = llvm_type(&f.locals[*local].1, at)?;
                    if cleared.contains(local) {
                        let set = w.temporary(&format!("load i1, ptr %set{local}"));
                        let unset = w.temporary(&format!("xor i1 {set}, true"));
                        w.fail_if(&unset, "variable has no value yet", at);
                    }
                    w.line(&format!("{r} = load {ty}, ptr %l{local}"));
                }
                (Op::Store(local, value), _) => {
                    let ty = llvm_type(&f.locals[*local].1, at)?;
                    w.plain(*value, at)?;
                    let x = w.value(*value);
                    w.line(&format!("store {ty} {x}, ptr %l{local}"));
                    if cleared.contains(local) {
                        w.line(&format!("store i1 true, ptr %set{local}"));
                    }
                }
                (Op::Binary(op, a, b), Some(to)) => w.binary(to, *op, *a, *b, at)?,
                (Op::Compare(op, a, b), Some(to)) => w.compare(to, *op, *a, *b, at)?,
                (Op::Convert(from), Some(to)) => w.convert(to, *from, at)?,
                (Op::Unary(op, a), Some(to)) => {
                    let x = w.value(*a);
                    match (op, &f.regs[to.0]) {
                        (UnOp::Neg, Type::I64) => {
                            let over = w.temporary(&format!("icmp eq i64 {x}, {}", i64::MIN));
                            w.fail_if(&over, "integer overflow", at);
                            w.line(&format!("{r} = sub i64 0, {x}"));
                        }
                        (UnOp::Neg, Type::F64) => w.line(&format!("{r} = fneg double {x}")),
                        (UnOp::Not, Type::Bool) => w.line(&format!("{r} = xor i1 {x}, true")),
                        (UnOp::BitNot, Type::I64) => w.line(&format!("{r} = xor i64 {x}, -1")),
                        _ => return Err(unsupported(at, "this operator on these values")),
                    }
                }
                (Op::Fit(limit, from), Some(to)) => w.fit(to, *limit, *from, at)?,
                (Op::Check(kind, condition), _) => {
                    let message = match kind {
                        Check::Require => format!("'requires' contract failed in '{}'", f.name),
                        Check::Ensure => format!("'ensures' contract failed in '{}'", f.name),
                        Check::Assert => "assert failed".into(),
                        Check::Invariant => return Err(unsupported(at, "class")),
                    };
                    let x = w.value(*condition);
                    let failed = w.temporary(&format!("xor i1 {x}, true"));
                    w.fail_if(&failed, &message, at);
                }
                (Op::CheckEqual(a, b), _) => w.equal(*a, *b, at)?,
                (Op::Native(name, args), _) if name == "Console.writeLine" && args.len() == 1 => {
                    w.print(args[0], at)?;
                }
                (Op::Len(value), Some(_)) if f.regs[value.0] == Type::Str => {
                    let x = w.value(*value);
                    w.line(&format!("{r} = call i64 @nawa_rt_length(ptr {x})"));
                }
                (Op::Index(value, index), Some(_)) if f.regs[value.0] == Type::Str => {
                    let (x, i) = (w.value(*value), w.value(*index));
                    w.line(&format!("{r} = call i32 @nawa_rt_char_at(ptr {x}, i64 {i}, i64 {at})"));
                }
                (Op::Slice(value, from, to, inclusive), Some(_)) if f.regs[value.0] == Type::Str => {
                    let (x, from, to) = (w.value(*value), w.value(*from), w.value(*to));
                    let inclusive = u8::from(*inclusive);
                    w.line(&format!(
                        "{r} = call ptr @nawa_rt_slice(ptr {x}, i64 {from}, i64 {to}, \
                         i32 {inclusive}, i64 {at})"
                    ));
                }
                (Op::Native(name, args), Some(to)) => w.native(to, name, args, at)?,
                (Op::Call(Callee::Function(to), args), result) => {
                    let mut given = Vec::new();
                    for arg in args {
                        let ty = llvm_type(&f.regs[arg.0], at)?;
                        w.plain(*arg, at)?;
                        given.push(format!("{ty} {}", w.value(*arg)));
                    }
                    let given = given.join(", ");
                    let call = match result {
                        Some(to_register) => {
                            let ty = llvm_type(&f.regs[to_register.0], at)?;
                            format!("{r} = call {ty} @nawa_f{to}({given})")
                        }
                        None => format!("call void @nawa_f{to}({given})"),
                    };
                    w.call(*to, &call, at);
                    waiting.push(*to);
                }
                (other, _) => return Err(unsupported(at, &what(other))),
            }
            // A reference just made goes to its place in the frame
            if let Some(made) = result.filter(|r| rooted.contains(&r.0)) {
                w.line(&format!("store ptr %r{0}, ptr %s{0}", made.0));
            }
        }
        match &block.end {
            Some(Terminator::Jump(BlockId(to))) => w.line(&format!("br label %b{to}")),
            Some(Terminator::Branch(on, BlockId(yes), BlockId(no))) => {
                let x = w.value(*on);
                w.line(&format!("br i1 {x}, label %b{yes}, label %b{no}"));
            }
            Some(Terminator::Return(None)) => {
                w.leave(slots);
                w.line("ret void");
            }
            Some(Terminator::Return(Some(value))) => {
                w.plain(*value, block.line)?;
                let x = w.value(*value);
                w.leave(slots);
                w.line(&format!("ret {returns} {x}"));
            }
            Some(Terminator::MissingReturn) => {
                let message = format!("'{}' ended without 'return'", f.name);
                w.fail_if("true", &message, block.line);
                w.line("unreachable");
            }
            _ => return Err(unsupported(block.line, "errors")),
        }
    }
    w.out.push_str("}\n");
    Ok(())
}

// The blocks that the first one leads to. What is not built yet counts too,
// so that it is refused where it is found
fn reachable(f: &Function) -> Vec<bool> {
    let mut reached = vec![false; f.blocks.len()];
    let mut waiting = vec![0];
    while let Some(number) = waiting.pop() {
        if std::mem::replace(&mut reached[number], true) {
            continue;
        }
        match &f.blocks[number].end {
            Some(Terminator::Jump(to)) => waiting.push(to.0),
            Some(Terminator::Branch(_, yes, no)) => waiting.extend([yes.0, no.0]),
            _ => {}
        }
    }
    reached
}

// What to call an instruction in the message
fn what(op: &Op) -> String {
    match op {
        Op::Native(name, _) => format!("'{name}'"),
        Op::New(_) => "class".into(),
        Op::Call(..) | Op::Closure(..) => "methods and function values".into(),
        Op::Args => "arguments of 'main'".into(),
        Op::ToString(_) | Op::Concat(_) => "making text".into(),
        _ => "this statement".into(),
    }
}
