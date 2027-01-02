// LLVM IR as text, written from NIR (docs/LLVM.md), and the clang call that
// makes it a program
pub mod link;
// The runtime's function for a "native" whose answer is a Bool
fn answered(name: &str) -> Option<&'static str> {
    Some(match name {
        "File.write" => "write_file",
        "File.append" => "append_file",
        "File.writeBytes" => "write_bytes",
        "File.exists" => "file_exists",
        "File.delete" => "delete_file",
        "Directory.create" => "dir_create",
        "Directory.delete" => "dir_delete",
        "Directory.exists" => "dir_exists",
        "Memory.same" => "memory_same",
        _ => return None,
    })
}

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
declare void @nawa_rt_stack(ptr, ptr, ptr, ptr, ptr)
declare ptr @llvm.stacksave.p0()
declare void @nawa_rt_print_error(ptr)
declare ptr @nawa_rt_dir_list(ptr)
declare ptr @nawa_rt_env_get(ptr)
declare void @nawa_rt_env_exit(i64, i64)
declare i64 @nawa_rt_time_now()
declare void @nawa_rt_time_sleep(i64, i64)
declare void @nawa_rt_tasks(ptr, ptr, ptr, i64)
declare void @nawa_rt_tasks_finish()
declare void @nawa_rt_task_start(ptr, i64)
declare i64 @nawa_rt_task_number()
declare void @nawa_rt_task_park(i64, i64)
declare void @nawa_rt_task_wake(i64)
declare void @nawa_rt_task_pause(i64)
declare zeroext i8 @nawa_rt_dir_create(ptr)
declare zeroext i8 @nawa_rt_dir_delete(ptr)
declare zeroext i8 @nawa_rt_dir_exists(ptr)
declare i64 @nawa_rt_memory_used()
declare void @nawa_rt_memory_limit(i64, i64)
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
declare zeroext i8 @nawa_rt_is_alphanumeric(i32)
declare zeroext i8 @nawa_rt_is_whitespace(i32)
declare ptr @nawa_rt_to_fixed(double, i64, i64)
declare double @nawa_rt_sqrt(double, i64)
declare double @nawa_rt_trig(i64, double, double, i64)
declare zeroext i8 @nawa_rt_float_is(i64, double)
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
declare void @nawa_rt_class(i32, ptr, i64, i32)
declare void @nawa_rt_field(i32, ptr, i64, i32, i32)
declare ptr @nawa_rt_new(i32)
declare ptr @nawa_rt_array(i32)
declare ptr @nawa_rt_map(i32, i32)
declare ptr @nawa_rt_tuple()
declare void @nawa_rt_tuple_add(ptr, i32, i64, i32)
declare void @nawa_rt_push(ptr, i64, i32)
declare i64 @nawa_rt_len(ptr)
declare void @nawa_rt_get(ptr, i64, i64, ptr)
declare void @nawa_rt_set(ptr, i64, i64, i32, i64)
declare void @nawa_rt_remove_at(ptr, i64, i64, ptr)
declare zeroext i8 @nawa_rt_contains(ptr, i64, i32)
declare void @nawa_rt_sort(ptr)
declare ptr @nawa_rt_copy(ptr)
declare ptr @nawa_rt_part(ptr, i64, i64, i32, i64)
declare ptr @nawa_rt_join(ptr, ptr, i64)
declare ptr @nawa_rt_split(ptr, ptr, i64)
declare void @nawa_rt_map_get(ptr, i64, ptr)
declare void @nawa_rt_map_set(ptr, i64, i64, i32)
declare i64 @nawa_rt_float_key(double, i64)
declare zeroext i8 @nawa_rt_map_has(ptr, i64)
declare zeroext i8 @nawa_rt_map_remove(ptr, i64)
declare ptr @nawa_rt_map_items(ptr, i32)
declare ptr @nawa_rt_box(i32, i64)
declare void @nawa_rt_throw(i64)
declare void @nawa_rt_uncaught(ptr) noreturn cold
declare void @nawa_rt_hold_trace()
declare void @nawa_rt_restore_trace()
declare void @nawa_rt_collect()
declare i64 @nawa_rt_type(ptr)
declare i64 @nawa_rt_unbox(ptr)
declare ptr @nawa_rt_list()
declare i64 @nawa_rt_word(ptr, i64)
declare ptr @nawa_rt_args()
declare ptr @nawa_rt_read_line(i64)
declare ptr @nawa_rt_read_file(ptr)
declare zeroext i8 @nawa_rt_write_file(ptr, ptr)
declare zeroext i8 @nawa_rt_append_file(ptr, ptr)
declare zeroext i8 @nawa_rt_file_exists(ptr)
declare zeroext i8 @nawa_rt_delete_file(ptr)
declare ptr @nawa_rt_read_bytes(ptr)
declare zeroext i8 @nawa_rt_write_bytes(ptr, ptr)
declare ptr @nawa_rt_run(ptr, ptr, i64)
declare void @nawa_rt_decimal_constant(ptr, ptr, i64)
declare ptr @nawa_rt_decimal(i32, ptr, ptr, i64)
declare i32 @nawa_rt_decimal_compare(ptr, ptr)
declare ptr @nawa_rt_decimal_sign(i32, ptr, i64)
declare ptr @nawa_rt_decimal_round(ptr, i64, i64)
declare ptr @nawa_rt_decimal_from_int(i64)
declare ptr @nawa_rt_decimal_parse(ptr)
declare i64 @nawa_rt_decimal_to_int(ptr, i64)
declare double @nawa_rt_decimal_to_float(ptr)
declare zeroext i8 @nawa_rt_memory_same(ptr, ptr)
declare zeroext i8 @nawa_rt_equals(ptr, ptr)
declare ptr @nawa_rt_show(ptr)
declare i64 @nawa_rt_index_of(ptr, ptr)
declare i64 @nawa_rt_char_from(i64)
declare zeroext i8 @nawa_rt_parse(i32, ptr, ptr)
declare i64 @nawa_rt_pow_int(i64, i64, i64)
declare double @nawa_rt_pow_float(double, double)
declare void @nawa_rt_bad_shift(i64, i64) noreturn cold
declare i64 @nawa_rt_to_int(double, i64)
declare void @nawa_rt_negative_unsigned(i64, i64) noreturn cold
declare void @nawa_rt_no_fit(i64, ptr, i64, i64, i64, i64) noreturn cold
declare double @nawa_rt_float32(double, i64)
declare void @nawa_rt_not_equal(i32, i64, i32, i64, i64) noreturn cold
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

// Each different text written in the program becomes one global, made once
// The constant texts of the program
#[derive(Default)]
struct Texts {
    defined: String,
    names: HashMap<String, String>,
    // The String and Decimal values written in the program: the global that holds each
    objects: Vec<(String, String, usize, &'static str)>,
    object_names: HashMap<String, String>,
}

impl Texts {
    // The global that holds the object of a String written in the program
    fn object(&mut self, text: &str) -> String {
        self.made_once(text, "nawa_rt_constant")
    }

    // The same for a Decimal written in the program
    fn decimal(&mut self, text: &str) -> String {
        self.made_once(text, "nawa_rt_decimal_constant")
    }

    // The global that "maker" fills from "text" before the program runs
    fn made_once(&mut self, text: &str, maker: &'static str) -> String {
        let key = format!("{maker} {text}");
        if let Some(global) = self.object_names.get(&key) {
            return global.clone();
        }
        let (bytes, length) = self.add(text);
        let global = format!("@c{}", self.objects.len());
        let _ = writeln!(self.defined, "{global} = internal global ptr null");
        self.objects.push((global.clone(), bytes, length, maker));
        self.object_names.insert(key, global.clone());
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

// Writes the whole module. Only what can be reached from the script is written:
// a method is added when some class that is actually created may be asked for it,
// so this repeats until no new function turns up. Tables for virtual calls last
/// The whole program: what the script at "entry" reaches, and "main".
/// "files" are embedded for error reports
pub fn emit(module: &Module, entry: usize, files: &[SourceFile]) -> Built<String> {
    let mut out = String::from(DECLARATIONS);
    let mut texts = Texts::default();
    let mut written = vec![false; module.functions.len()];
    let mut found = Found::default();
    let mut waiting = vec![entry];
    let throwing = may_throw(module);
    while !waiting.is_empty() {
        while let Some(index) = waiting.pop() {
            if !std::mem::replace(&mut written[index], true) {
                let f = &module.functions[index];
                function(module, &throwing, &mut found, &mut out, f, index, &mut waiting, &mut texts)?;
            }
        }
        // The methods that the classes made so far may be asked for
        for call in &found.calls {
            waiting.extend(
                found.classes.iter()
                    .filter_map(|c| target(module, call, *c))
                    .filter(|f| !written[*f]),
            );
        }
    }
    for (index, captures) in &found.closures {
        thunk(module, &mut out, &module.functions[*index], *index, *captures)?;
    }
    let count = module.classes.len();
    for (number, call) in found.calls.iter().enumerate() {
        let targets: Vec<Option<usize>> = (0..count)
            .map(|c| found.classes.contains(&c).then(|| target(module, call, c)).flatten())
            .collect();
        let functions: Vec<String> = targets.iter()
            .map(|t| t.map_or("ptr null".into(), |f| format!("ptr @nawa_f{f}")))
            .collect();
        let ids: Vec<String> = targets.iter().map(|t| format!("i32 {}", t.unwrap_or(0))).collect();
        let _ = writeln!(
            out,
            "@nawa_t{number} = internal constant [{count} x ptr] [{}]\n\
             @nawa_i{number} = internal constant [{count} x i32] [{}]",
            functions.join(", "),
            ids.join(", "),
        );
    }
    let _ = write!(
        out,
        "\n@nawa_at = internal global i64 0\n\
         @nawa_depth = internal global i64 1\n\
         @nawa_floor = internal global i64 0\n\
         @nawa_ids = internal global [{DEPTH} x i32] zeroinitializer\n\
         @nawa_lines = internal global [{DEPTH} x i64] zeroinitializer\n\
         @nawa_selves = internal global [{DEPTH} x ptr] zeroinitializer\n\
         @nawa_error = internal global ptr null\n",
    );
    // The statics. Those that are references are the oldest frame of roots
    let references = module.statics.iter().filter(|(_, ty)| is_reference(ty)).count();
    let oldest = if references > 0 {
        let _ = writeln!(
            out,
            "@nawa_statics = internal global {{ ptr, i64, [{references} x ptr] }} \
             {{ ptr null, i64 {references}, [{references} x ptr] zeroinitializer }}",
        );
        "@nawa_statics"
    } else {
        "null"
    };
    let _ = writeln!(out, "@nawa_roots = internal global ptr {oldest}");
    for (place, (_, ty)) in module.statics.iter().enumerate() {
        // A type that is not built is refused where the static is used
        if let Ok(ty) = llvm_type(ty, 0).map(str::to_string) {
            if !is_reference(&module.statics[place].1) {
                let _ = writeln!(out, "@nawa_static{place} = internal global {ty} zeroinitializer");
            }
        }
    }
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
        "  call void @nawa_rt_stack(ptr @nawa_depth, ptr @nawa_ids, ptr @nawa_lines, ptr @nawa_at, ptr @nawa_floor)\n",
    );
    out.push_str("  call void @nawa_rt_roots(ptr @nawa_roots)\n");
    let _ = writeln!(
        out,
        "  call void @nawa_rt_tasks(ptr @nawa_selves, ptr @nawa_error, ptr @nawa_roots, \
         i64 ptrtoint (ptr {oldest} to i64))",
    );
    found.classes.sort_unstable();
    found.classes.dedup();
    for number in &found.classes {
        let class = &module.classes[*number];
        let (name, length) = texts.add(&class.name);
        let record = u8::from(class.record);
        let _ = writeln!(
            out,
            "  call void @nawa_rt_class(i32 {number}, ptr {name}, i64 {length}, i32 {record})",
        );
        for ((field, ty), late) in class.fields.iter().zip(late_fields(module, *number)) {
            if late {
                // The slot that says whether the field has a value
                let (name, length) = texts.add("");
                let _ = writeln!(
                    out,
                    "  call void @nawa_rt_field(i32 {number}, ptr {name}, i64 {length}, i32 0, i32 0)",
                );
            }
            let (name, length) = texts.add(field);
            let (kind, optional) = (kind(ty), u8::from(matches!(ty, Type::Opt(_))));
            let _ = writeln!(
                out,
                "  call void @nawa_rt_field(i32 {number}, ptr {name}, i64 {length}, i32 {kind}, \
                 i32 {optional})",
            );
        }
    }
    for (global, bytes, length, maker) in &texts.objects {
        let _ = writeln!(out, "  call void @{maker}(ptr {global}, ptr {bytes}, i64 {length})");
    }
    for (index, f) in module.functions.iter().enumerate().filter(|(i, _)| written[*i]) {
        let (name, length) = texts.add(&f.name);
        let _ = writeln!(out, "  call void @nawa_rt_function(i32 {index}, ptr {name}, i64 {length})");
    }
    let _ = writeln!(out, "  store i32 {entry}, ptr @nawa_ids");
    let _ = write!(
        out,
        "  call void @nawa_f{entry}()\n  %error = load ptr, ptr @nawa_error\n  \
         %failed = icmp ne ptr %error, null\n  br i1 %failed, label %thrown, label %done\n\
         thrown:\n  call void @nawa_rt_uncaught(ptr %error)\n  unreachable\n\
         done:\n  call void @nawa_rt_tasks_finish()\n  call void @nawa_rt_finish()\n  ret i32 0\n}}\n\n{}",
        texts.defined,
    );
    Ok(out)
}

// The LLVM type of a register; every reference is just "ptr"
// The LLVM type of the values built so far
fn llvm_type(ty: &Type, line: usize) -> Built<&'static str> {
    match ty {
        Type::I64 | Type::U64 => Ok("i64"),
        Type::F64 => Ok("double"),
        Type::Bool => Ok("i1"),
        Type::Str => Ok("ptr"),
        Type::Obj(_) => Ok("ptr"),
        Type::Iface(_) => Ok("ptr"),
        Type::Array(_) | Type::Map(..) | Type::Tuple(_) | Type::Any | Type::Dec => Ok("ptr"),
        Type::List | Type::Fn(..) => Ok("ptr"),
        // A reference is null itself; a number gets a flag beside it
        Type::Opt(inner) => match llvm_type(inner, line)? {
            "ptr" => Ok("ptr"),
            "i64" => Ok("{ i1, i64 }"),
            "double" => Ok("{ i1, double }"),
            "i1" => Ok("{ i1, i1 }"),
            "i32" => Ok("{ i1, i32 }"),
            _ => Err(unsupported(line, "this type")),
        },
        Type::Char => Ok("i32"), // The code point
        _ => Err(unsupported(line, "this type")),
    }
}

// A call whose function depends on the class of the object
#[derive(Debug, Clone, PartialEq)]
enum Dispatch {
    Slot(usize, usize), // The topmost parent of the hierarchy, and the method's slot
    Named(String),      // A method of an interface
    Invariant,
}

// What the whole program has to know, found while its functions are written
#[derive(Default)]
struct Found {
    classes: Vec<usize>, // Those that are made
    calls: Vec<Dispatch>, // Each has a table with a place for every class
    // Functions used as values, with how many variables each one captures
    closures: Vec<(usize, usize)>,
}

fn root(module: &Module, mut class: usize) -> usize {
    while let Some(parent) = module.classes[class].parent {
        class = parent;
    }
    class
}

// Whether "class" is "of" or inherits from it
fn inherits(module: &Module, mut class: usize, of: usize) -> bool {
    loop {
        match module.classes[class].parent {
            _ if class == of => return true,
            Some(parent) => class = parent,
            None => return false,
        }
    }
}

// The function that checks the invariants of "class"
fn invariant_of(module: &Module, class: usize) -> Option<usize> {
    let own = Type::Obj(class);
    let name = &module.classes[class].name;
    module.functions.iter().position(|f| {
        f.name == *name && f.returns == Type::Void && f.params.len() == 1 && f.regs[0] == own
    })
}

// What an object of "class" runs for this call
fn target(module: &Module, call: &Dispatch, class: usize) -> Option<usize> {
    let made = &module.classes[class];
    match call {
        Dispatch::Slot(top, slot) if root(module, class) == *top => made.methods.get(*slot).copied(),
        Dispatch::Slot(..) => None,
        Dispatch::Named(name) => made.methods.iter().copied()
            .find(|m| module.functions[*m].name.rsplit('.').next() == Some(name)),
        Dispatch::Invariant if made.invariants => invariant_of(module, class),
        Dispatch::Invariant => None,
    }
}

// Whether "function" runs on an object, as the VM sees it
fn is_method(module: &Module, function: usize) -> bool {
    let f = &module.functions[function];
    let Some(Type::Obj(class)) = f.params.first().map(|p| &f.regs[p.0]) else {
        return false;
    };
    let made = &module.classes[*class];
    made.methods.contains(&function) || f.name == made.name
}

// The values the collector must know about
// Whether a value of this type is in the collector's hands
fn is_reference(ty: &Type) -> bool {
    match ty {
        Type::Str | Type::Obj(_) | Type::Iface(_) | Type::Any | Type::Dec => true,
        Type::Array(_) | Type::Map(..) | Type::Tuple(_) | Type::List | Type::Fn(..) => true,
        Type::Opt(inner) => is_reference(inner),
        _ => false,
    }
}

// heap::Kind in the runtime
fn kind(ty: &Type) -> u32 {
    match ty {
        Type::I64 => 0,
        Type::U64 => 1,
        Type::F64 => 2,
        Type::Bool => 3,
        Type::Char => 4,
        Type::Opt(inner) => kind(inner),
        _ => 5,
    }
}

// How many slots a field takes
fn slots(ty: &Type) -> usize {
    match ty {
        Type::Opt(inner) if !is_reference(inner) => 2,
        _ => 1,
    }
}

// Writes one function: NIR instructions become lines of LLVM text
// One function being written
struct Writer<'a> {
    module: &'a Module,
    throwing: &'a [bool], // By function: whether an error can come out of it
    found: &'a mut Found,
    out: &'a mut String,
    texts: &'a mut Texts,
    f: &'a Function,
    constants: HashMap<Reg, String>,
    // UnsignedInteger64 registers that still hold an Int, sign and all
    ints: HashSet<Reg>,
    names: usize, // For the values and labels that are not NIR registers
    at: usize,    // The line of the instruction being written
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        // The runtime reports "memory limit exceeded" at this line
        if self.at > 0 && text.contains("@nawa_rt_") {
            let _ = writeln!(self.out, "  store i64 {}, ptr @nawa_at", self.at);
        }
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

    // A run-time check: a branch to a block that calls the runtime's error and never returns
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

    // The program keeps its own call stack (numbers and lines) for error reports and "stack overflow"
    // Puts the call on the stack of calls around "text", which makes it
    fn call(&mut self, to: &str, object: Option<&str>, text: &str, line: usize) {
        let depth = self.temporary("load i64, ptr @nawa_depth");
        // Too many calls, or too little of the stack left for one more
        let deep = self.temporary(&format!("icmp sge i64 {depth}, {DEPTH}"));
        let top = self.temporary("call ptr @llvm.stacksave.p0()");
        let here = self.temporary(&format!("ptrtoint ptr {top} to i64"));
        let floor = self.temporary("load i64, ptr @nawa_floor");
        let low = self.temporary(&format!("icmp ult i64 {here}, {floor}"));
        let full = self.temporary(&format!("or i1 {deep}, {low}"));
        self.fail_if(&full, "stack overflow", line);
        let caller = self.temporary(&format!("sub i64 {depth}, 1"));
        let at = self.temporary(&format!("getelementptr i64, ptr @nawa_lines, i64 {caller}"));
        self.line(&format!("store i64 {line}, ptr {at}"));
        let id = self.temporary(&format!("getelementptr i32, ptr @nawa_ids, i64 {depth}"));
        self.line(&format!("store i32 {to}, ptr {id}"));
        // Whose method it is: invariants are not checked on calls from inside
        if self.module.classes.iter().any(|c| c.invariants) {
            let at = self.temporary(&format!("getelementptr ptr, ptr @nawa_selves, i64 {depth}"));
            let object = object.unwrap_or("null");
            self.line(&format!("store ptr {object}, ptr {at}"));
        }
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
            ("Char.isAlphanumeric", [Type::Char]) => {
                boolean(self, format!("nawa_rt_is_alphanumeric(i32 {})", v[0]));
                return Ok(());
            }
            ("Char.isWhitespace", [Type::Char]) => {
                boolean(self, format!("nawa_rt_is_whitespace(i32 {})", v[0]));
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
            ("Math.sin", [Type::F64]) => format!("double @nawa_rt_trig(i64 0, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.cos", [Type::F64]) => format!("double @nawa_rt_trig(i64 1, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.tan", [Type::F64]) => format!("double @nawa_rt_trig(i64 2, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.asin", [Type::F64]) => format!("double @nawa_rt_trig(i64 3, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.acos", [Type::F64]) => format!("double @nawa_rt_trig(i64 4, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.atan", [Type::F64]) => format!("double @nawa_rt_trig(i64 5, double {}, double 0.0, i64 {line})", v[0]),
            ("Math.atan2", [Type::F64, Type::F64]) => format!("double @nawa_rt_trig(i64 6, double {}, double {}, i64 {line})", v[0], v[1]),
            ("Math.isNaN", [Type::F64]) => {
                boolean(self, format!("nawa_rt_float_is(i64 0, double {})", v[0]));
                return Ok(());
            }
            ("Math.isInfinite", [Type::F64]) => {
                boolean(self, format!("nawa_rt_float_is(i64 1, double {})", v[0]));
                return Ok(());
            }
            ("Math.isFinite", [Type::F64]) => {
                boolean(self, format!("nawa_rt_float_is(i64 2, double {})", v[0]));
                return Ok(());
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
            // These give -1 for null
            ("String.indexOf", [Type::Str, Type::Str]) | ("charfrom", [Type::I64]) => {
                let (inner, call) = if name == "charfrom" {
                    ("i32", format!("nawa_rt_char_from(i64 {})", v[0]))
                } else {
                    ("i64", format!("nawa_rt_index_of(ptr {}, ptr {})", v[0], v[1]))
                };
                let found = self.temporary(&format!("call i64 @{call}"));
                let flag = self.temporary(&format!("icmp sge i64 {found}, 0"));
                let value = self.temporary(&format!("select i1 {flag}, i64 {found}, i64 0"));
                let value = if inner == "i32" {
                    self.temporary(&format!("trunc i64 {value} to i32"))
                } else {
                    value
                };
                let half = self.temporary(&format!(
                    "insertvalue {{ i1, {inner} }} zeroinitializer, i1 {flag}, 0"
                ));
                self.line(&format!("{r} = insertvalue {{ i1, {inner} }} {half}, {inner} {value}, 1"));
                return Ok(());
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
            ref other if is_reference(other) => format!("nawa_rt_show(ptr {x})"),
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
            Type::Dec => {
                let code = match op {
                    BinOp::Add => 0,
                    BinOp::Sub => 1,
                    BinOp::Mul => 2,
                    BinOp::Div => 3,
                    BinOp::Rem => 4,
                    _ => return Err(unsupported(line, "this operator on these values")),
                };
                self.line(&format!(
                    "{r} = call ptr @nawa_rt_decimal(i32 {code}, ptr {x}, ptr {y}, i64 {line})"
                ));
                return Ok(());
            }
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
        self.comparison(&format!("%r{}", result.0), op, a, b, line)
    }

    fn comparison(&mut self, r: &str, op: CmpOp, a: Reg, b: Reg, line: usize) -> Built<()> {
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
            (Type::Dec, Type::Dec) => {
                let (x, y) = (self.value(a), self.value(b));
                let order = self.temporary(&format!(
                    "call i32 @nawa_rt_decimal_compare(ptr {x}, ptr {y})"
                ));
                format!("icmp {signed} i32 {order}, 0")
            }
            _ if matches!(op, CmpOp::Eq | CmpOp::Ne) && is_reference(&left) && is_reference(&right) => {
                let (x, y) = (self.value(a), self.value(b));
                let same = self.temporary(&format!("call zeroext i8 @nawa_rt_equals(ptr {x}, ptr {y})"));
                format!("icmp {signed} i8 {same}, 1")
            }
            (Type::Opt(inner), Type::Opt(_)) if matches!(op, CmpOp::Eq | CmpOp::Ne) => {
                // Null holds zero, so both parts can be compared
                let inner = llvm_type(inner, line)?;
                let ty = llvm_type(&left, line)?;
                let (x, y) = (self.value(a), self.value(b));
                let part = |w: &mut Self, v: &str, i: u32| {
                    w.temporary(&format!("extractvalue {ty} {v}, {i}"))
                };
                let (p, q) = (part(self, &x, 0), part(self, &y, 0));
                let flags = self.temporary(&format!("icmp eq i1 {p}, {q}"));
                let (p, q) = (part(self, &x, 1), part(self, &y, 1));
                let test = if inner == "double" { "fcmp oeq" } else { "icmp eq" };
                let values = self.temporary(&format!("{test} {inner} {p}, {q}"));
                let same = self.temporary(&format!("and i1 {flags}, {values}"));
                format!("icmp {signed} i1 {same}, true")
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
            (Type::I64, Type::Dec) => {
                self.line(&format!("{r} = call ptr @nawa_rt_decimal_from_int(i64 {x})"));
            }
            (Type::Dec, Type::Dec) => self.line(&format!("{r} = select i1 true, ptr {x}, ptr null")),
            (Type::Dec, Type::I64) => {
                self.line(&format!("{r} = call i64 @nawa_rt_decimal_to_int(ptr {x}, i64 {line})"));
            }
            (Type::Dec, Type::F64) => {
                self.line(&format!("{r} = call double @nawa_rt_decimal_to_float(ptr {x})"));
            }
            (Type::Str, Type::Opt(to)) if *to == Type::Dec => {
                self.line(&format!("{r} = call ptr @nawa_rt_decimal_parse(ptr {x})"));
            }
            // "Int?" next to a "Decimal?": null stays null
            (Type::Opt(from), Type::Opt(to)) if *from == Type::I64 && *to == Type::Dec => {
                let there = self.temporary(&format!("extractvalue {{ i1, i64 }} {x}, 0"));
                let number = self.temporary(&format!("extractvalue {{ i1, i64 }} {x}, 1"));
                let made = self.temporary(&format!("call ptr @nawa_rt_decimal_from_int(i64 {number})"));
                self.line(&format!("{r} = select i1 {there}, ptr {made}, ptr null"));
            }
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
            (Type::Str, Type::Opt(to)) if matches!(*to, Type::I64 | Type::U64 | Type::F64) => {
                let which = match *to {
                    Type::I64 => 0,
                    Type::U64 => 1,
                    _ => 2,
                };
                let ty = llvm_type(&to, line)?;
                let found = self.temporary(&format!(
                    "call zeroext i8 @nawa_rt_parse(i32 {which}, ptr {x}, ptr %parsed)"
                ));
                let found = self.temporary(&format!("icmp ne i8 {found}, 0"));
                let number = self.temporary(&format!("load {ty}, ptr %parsed"));
                let both = self.temporary(&format!("insertvalue {{ i1, {ty} }} zeroinitializer, i1 {found}, 0"));
                self.line(&format!("{r} = insertvalue {{ i1, {ty} }} {both}, {ty} {number}, 1"));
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
            // Text that is a number in the range, or null
            (Limit::UInt64, Type::Str, Type::Opt(to)) if *to == Type::U64 => {
                self.parsed(&r, &x, "nawa_rt_parse(i32 1, ", "i64");
            }
            (Limit::Float32, Type::Str, Type::Opt(to)) if *to == Type::F64 => {
                self.parsed(&r, &x, "nawa_rt_parse(i32 3, ", "double");
            }
            (_, Type::Str, Type::Opt(to)) if *to == Type::I64 => {
                let Some((low, high)) = limit.range() else {
                    return Err(unsupported(line, "this conversion"));
                };
                self.parsed(&format!("%any{}", result.0), &x, "nawa_rt_parse(i32 4, ", "i64");
                let any = format!("%any{}", result.0);
                let found = self.temporary(&format!("extractvalue {{ i1, i64 }} {any}, 0"));
                let number = self.temporary(&format!("extractvalue {{ i1, i64 }} {any}, 1"));
                let above = self.temporary(&format!("icmp sge i64 {number}, {low}"));
                let below = self.temporary(&format!("icmp sle i64 {number}, {high}"));
                let inside = self.temporary(&format!("and i1 {above}, {below}"));
                let good = self.temporary(&format!("and i1 {found}, {inside}"));
                let kept = self.temporary(&format!("select i1 {good}, i64 {number}, i64 0"));
                let half = self.temporary(&format!("insertvalue {{ i1, i64 }} zeroinitializer, i1 {good}, 0"));
                self.line(&format!("{r} = insertvalue {{ i1, i64 }} {half}, i64 {kept}, 1"));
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

    // "r" = the number that "call" reads from the text "x", or null
    fn parsed(&mut self, r: &str, x: &str, call: &str, ty: &str) {
        let found = self.temporary(&format!("call zeroext i8 @{call}ptr {x}, ptr %parsed)"));
        let found = self.temporary(&format!("icmp ne i8 {found}, 0"));
        let number = self.temporary(&format!("load {ty}, ptr %parsed"));
        // Null holds zero
        let zero = if ty == "double" { "0.0" } else { "0" };
        let number = self.temporary(&format!("select i1 {found}, {ty} {number}, {ty} {zero}"));
        let both = self.temporary(&format!("insertvalue {{ i1, {ty} }} zeroinitializer, i1 {found}, 0"));
        self.line(&format!("{r} = insertvalue {{ i1, {ty} }} {both}, {ty} {number}, 1"));
    }

    // What the runtime shows a value as: its kind and its bits
    fn shown(&mut self, r: Reg, line: usize) -> Built<(String, String)> {
        let ty = self.ty(r).clone();
        let whole = llvm_type(&ty, line)?;
        let value = self.value(r);
        let (inner, bare, flag) = match &ty {
            Type::Opt(inner) if !is_reference(inner) => {
                let flag = self.temporary(&format!("extractvalue {whole} {value}, 0"));
                let bare = self.temporary(&format!("extractvalue {whole} {value}, 1"));
                (llvm_type(inner, line)?, bare, Some(flag))
            }
            _ => (whole, value, None),
        };
        let bits = match inner {
            "double" => self.temporary(&format!("bitcast double {bare} to i64")),
            "ptr" => self.temporary(&format!("ptrtoint ptr {bare} to i64")),
            "i64" => bare,
            narrow => self.temporary(&format!("zext {narrow} {bare} to i64")),
        };
        let kind = match flag {
            Some(flag) => self.temporary(&format!("select i1 {flag}, i32 {}, i32 6", kind(&ty))),
            None => kind(&ty).to_string(),
        };
        Ok((kind, bits))
    }

    // "assert a == b": a failure shows both values
    fn equal(&mut self, a: Reg, b: Reg, line: usize) -> Built<()> {
        self.plain(a, line)?;
        self.plain(b, line)?;
        let name = format!("%same{}", self.fresh());
        self.comparison(&name, CmpOp::Eq, a, b, line)?;
        let different = self.temporary(&format!("xor i1 {name}, true"));
        let n = self.fresh();
        self.line(&format!("br i1 {different}, label %bad{n}, label %good{n}"));
        let _ = writeln!(self.out, "bad{n}:");
        let (left_kind, left) = self.shown(a, line)?;
        let (right_kind, right) = self.shown(b, line)?;
        self.line(&format!(
            "call void @nawa_rt_not_equal(i32 {left_kind}, i64 {left}, i32 {right_kind}, \
             i64 {right}, i64 {line})"
        ));
        self.line("unreachable");
        let _ = writeln!(self.out, "good{n}:");
        Ok(())
    }

    // The number of the class of an object, after its header
    fn class_of(&mut self, object: &str) -> String {
        let at = self.temporary(&format!("getelementptr i8, ptr {object}, i64 4"));
        self.temporary(&format!("load i32, ptr {at}"))
    }

    // The function and its number, from the table of "call"
    fn look_up(&mut self, call: Dispatch, object: Reg) -> (String, String) {
        let number = match self.found.calls.iter().position(|c| *c == call) {
            Some(number) => number,
            None => {
                self.found.calls.push(call);
                self.found.calls.len() - 1
            }
        };
        let object = self.value(object);
        let class = self.class_of(&object);
        let at = self.temporary(&format!("getelementptr ptr, ptr @nawa_t{number}, i32 {class}"));
        let function = self.temporary(&format!("load ptr, ptr {at}"));
        let at = self.temporary(&format!("getelementptr i32, ptr @nawa_i{number}, i32 {class}"));
        let id = self.temporary(&format!("load i32, ptr {at}"));
        (function, id)
    }

    // "value is T"; null is nothing
    fn is(&mut self, result: Reg, value: Reg, of: &Type, line: usize) -> Built<()> {
        let module = self.module;
        let r = format!("%r{}", result.0);
        let ty = llvm_type(self.ty(value), line)?;
        let x = self.value(value);
        if ty != "ptr" {
            // A number says what it is; "Int?" says it unless it is null
            match self.ty(value).clone() {
                Type::Opt(inner) if *inner == *of => {
                    self.line(&format!("{r} = extractvalue {ty} {x}, 0"));
                }
                other => {
                    let same = other == *of;
                    self.line(&format!("{r} = select i1 true, i1 {same}, i1 false"));
                }
            }
            return Ok(());
        }
        let wanted: Vec<i64> = match of {
            Type::Obj(of) => (0..module.classes.len())
                .filter(|c| inherits(module, *c, *of))
                .map(|c| c as i64)
                .collect(),
            Type::Iface(name) => (0..module.classes.len())
                .filter(|c| module.classes[*c].interfaces.contains(name))
                .map(|c| c as i64)
                .collect(),
            Type::Str => vec![-10],
            Type::Dec => vec![-11],
            Type::List => vec![-12],
            Type::I64 | Type::U64 | Type::F64 | Type::Bool | Type::Char => {
                vec![-(20 + i64::from(kind(of)))]
            }
            _ => return Err(unsupported(line, "'is' with this type")),
        };
        let found = self.temporary(&format!("call i64 @nawa_rt_type(ptr {x})"));
        let mut any = "false".to_string();
        for number in wanted {
            let same = self.temporary(&format!("icmp eq i64 {found}, {number}"));
            any = self.temporary(&format!("or i1 {any}, {same}"));
        }
        self.line(&format!("{r} = select i1 true, i1 {any}, i1 false"));
        Ok(())
    }

    fn check_invariant(&mut self, line: usize) {
        if !self.module.classes.iter().any(|c| c.invariants) {
            return;
        }
        let n = self.fresh();
        let object = self.temporary("load ptr, ptr %l0");
        let depth = self.temporary("load i64, ptr @nawa_depth");
        let caller = self.temporary(&format!("sub i64 {depth}, 2"));
        let at = self.temporary(&format!("getelementptr ptr, ptr @nawa_selves, i64 {caller}"));
        let caller = self.temporary(&format!("load ptr, ptr {at}"));
        let inside = self.temporary(&format!("icmp eq ptr {caller}, {object}"));
        self.line(&format!("br i1 {inside}, label %done{n}, label %check{n}"));
        let _ = writeln!(self.out, "check{n}:");
        let (function, id) = self.look_up(Dispatch::Invariant, self.f.params[0]);
        let has = self.temporary(&format!("icmp eq ptr {function}, null"));
        self.line(&format!("br i1 {has}, label %done{n}, label %run{n}"));
        let _ = writeln!(self.out, "run{n}:");
        let call = format!("call void {function}(ptr {object})");
        self.call(&id, Some(&object), &call, line);
        self.line(&format!("br label %done{n}"));
        let _ = writeln!(self.out, "done{n}:");
    }

    fn new_object(&mut self, result: Reg, class: usize, line: usize) -> Built<()> {
        let module = self.module;
        let made = &module.classes[class];
        for (_, ty) in &made.fields {
            llvm_type(ty, line)?;
        }
        self.found.classes.push(class);
        self.line(&format!("%r{} = call ptr @nawa_rt_new(i32 {class})", result.0));
        Ok(())
    }

    // The address of slot "slot" of an object: its header takes the first one
    fn slot(&mut self, object: &str, slot: usize) -> String {
        self.temporary(&format!("getelementptr i64, ptr {object}, i64 {}", slot + 1))
    }

    // The slot of a field, its type, and the slot that says whether it has a
    // value, for one that may be read before it gets one
    fn place_of(&mut self, object: Reg, field: usize, line: usize) -> Built<(usize, Type, Option<usize>)> {
        let Type::Obj(class) = *self.ty(object) else {
            return Err(unsupported(line, "fields of this value"));
        };
        let fields = &self.module.classes[class].fields;
        let late = late_fields(self.module, class);
        let at: usize = fields[..field].iter().zip(&late)
            .map(|((_, ty), late)| slots(ty) + usize::from(*late))
            .sum();
        let (flag, at) = if late[field] { (Some(at), at + 1) } else { (None, at) };
        Ok((at, fields[field].1.clone(), flag))
    }

    fn get_field(&mut self, result: Reg, object: Reg, field: usize, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let (at, ty, written) = self.place_of(object, field, line)?;
        let whole = llvm_type(&ty, line)?;
        let object = self.value(object);
        if let Some(flag) = written {
            let flag = self.slot(&object, flag);
            let flag = self.temporary(&format!("load i64, ptr {flag}"));
            let missing = self.temporary(&format!("icmp eq i64 {flag}, 0"));
            self.fail_if(&missing, "field has no value yet", line);
        }
        match &ty {
            Type::Opt(inner) if !is_reference(inner) => {
                let inner = llvm_type(inner, line)?;
                let flag = self.slot(&object, at);
                let flag = self.temporary(&format!("load i1, ptr {flag}"));
                let value = self.slot(&object, at + 1);
                let value = self.temporary(&format!("load {inner}, ptr {value}"));
                let half = self.temporary(&format!("insertvalue {whole} zeroinitializer, i1 {flag}, 0"));
                self.line(&format!("{r} = insertvalue {whole} {half}, {inner} {value}, 1"));
            }
            _ => {
                let from = self.slot(&object, at);
                self.line(&format!("{r} = load {whole}, ptr {from}"));
            }
        }
        Ok(())
    }

    fn set_field(&mut self, object: Reg, field: usize, value: Reg, line: usize) -> Built<()> {
        let (at, ty, written) = self.place_of(object, field, line)?;
        let whole = llvm_type(&ty, line)?;
        self.plain(value, line)?;
        let (object, x) = (self.value(object), self.value(value));
        if let Some(flag) = written {
            let flag = self.slot(&object, flag);
            self.line(&format!("store i64 1, ptr {flag}"));
        }
        match &ty {
            Type::Opt(inner) if !is_reference(inner) => {
                let inner = llvm_type(inner, line)?;
                let flag = self.temporary(&format!("extractvalue {whole} {x}, 0"));
                let bare = self.temporary(&format!("extractvalue {whole} {x}, 1"));
                let to = self.slot(&object, at);
                self.line(&format!("store i1 {flag}, ptr {to}"));
                let to = self.slot(&object, at + 1);
                self.line(&format!("store {inner} {bare}, ptr {to}"));
            }
            _ => {
                let to = self.slot(&object, at);
                self.line(&format!("store {whole} {x}, ptr {to}"));
            }
        }
        Ok(())
    }

    // A value as the runtime takes it into a collection: its bits and whether
    // it is there
    // A Map key as the runtime takes it
    fn map_key(&mut self, r: Reg, line: usize) -> Built<String> {
        if self.f.regs[r.0] == Type::F64 {
            let value = self.value(r);
            return Ok(self.temporary(&format!("call i64 @nawa_rt_float_key(double {value}, i64 {line})")));
        }
        Ok(self.pass(r, line)?.0)
    }

    fn pass(&mut self, r: Reg, line: usize) -> Built<(String, String)> {
        self.plain(r, line)?;
        let (code, bits) = self.shown(r, line)?;
        let present = if code.starts_with('%') {
            let there = self.temporary(&format!("icmp ne i32 {code}, 6"));
            self.temporary(&format!("zext i1 {there} to i32"))
        } else {
            "1".into()
        };
        Ok((bits, present))
    }

    // Makes "result" from what the runtime put in %out
    fn take(&mut self, result: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let ty = self.ty(result).clone();
        let whole = llvm_type(&ty, line)?;
        let bits = self.temporary("load i64, ptr %out");
        let bare = |w: &mut Self, inner: &str, to: &str| match inner {
            "ptr" => w.line(&format!("{to} = inttoptr i64 {bits} to ptr")),
            "double" => w.line(&format!("{to} = bitcast i64 {bits} to double")),
            "i64" => w.line(&format!("{to} = add i64 {bits}, 0")),
            narrow => w.line(&format!("{to} = trunc i64 {bits} to {narrow}")),
        };
        match &ty {
            Type::Opt(inner) if !is_reference(inner) => {
                let inner = llvm_type(inner, line)?;
                let there = self.temporary("getelementptr i64, ptr %out, i64 1");
                let there = self.temporary(&format!("load i64, ptr {there}"));
                let flag = self.temporary(&format!("icmp ne i64 {there}, 0"));
                let value = format!("%t{}", self.fresh());
                bare(self, inner, &value);
                // Null holds zero, so two nulls compare as equal
                let zero = if inner == "double" { "0.0" } else { "0" };
                let value = self.temporary(&format!(
                    "select i1 {flag}, {inner} {value}, {inner} {zero}"
                ));
                let half = self.temporary(&format!(
                    "insertvalue {whole} zeroinitializer, i1 {flag}, 0"
                ));
                self.line(&format!(
                    "{r} = insertvalue {whole} {half}, {inner} {value}, 1"
                ));
            }
            // A missing reference has no bits: it is null already
            _ => bare(self, whole, &r),
        }
        Ok(())
    }

    // What the runtime calls the type of the elements
    fn code(&self, ty: &Type, line: usize) -> Built<u32> {
        llvm_type(ty, line)?;
        Ok(kind(ty))
    }

    // A collection that items are about to be put in is kept from now: an item
    // that is made an object for it must not collect the collection
    fn hold(&mut self, made: Reg) {
        let r = made.0;
        self.line(&format!("store ptr %r{r}, ptr %s{r}"));
    }

    fn new_array(&mut self, result: Reg, items: &[Reg], line: usize) -> Built<()> {
        let Type::Array(of) = self.ty(result).clone() else {
            return Err(unsupported(line, "this collection"));
        };
        let code = self.code(&of, line)?;
        let r = format!("%r{}", result.0);
        self.line(&format!("{r} = call ptr @nawa_rt_array(i32 {code})"));
        self.hold(result);
        for item in items {
            let (bits, present) = self.pass(*item, line)?;
            self.line(&format!(
                "call void @nawa_rt_push(ptr {r}, i64 {bits}, i32 {present})"
            ));
        }
        Ok(())
    }

    fn new_map(&mut self, result: Reg, pairs: &[(Reg, Reg)], line: usize) -> Built<()> {
        let Type::Map(key, value) = self.ty(result).clone() else {
            return Err(unsupported(line, "this collection"));
        };
        let (key, value) = (self.code(&key, line)?, self.code(&value, line)?);
        let r = format!("%r{}", result.0);
        self.line(&format!(
            "{r} = call ptr @nawa_rt_map(i32 {key}, i32 {value})"
        ));
        self.hold(result);
        for (key, value) in pairs {
            let key = self.map_key(*key, line)?;
            let (bits, present) = self.pass(*value, line)?;
            self.line(&format!(
                "call void @nawa_rt_map_set(ptr {r}, i64 {key}, i64 {bits}, i32 {present})"
            ));
        }
        Ok(())
    }

    fn new_tuple(&mut self, result: Reg, items: &[Reg], line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        self.line(&format!("{r} = call ptr @nawa_rt_tuple()"));
        self.hold(result);
        for item in items {
            let ty = self.ty(*item).clone();
            let code = self.code(&ty, line)?;
            let (bits, present) = self.pass(*item, line)?;
            self.line(&format!(
                "call void @nawa_rt_tuple_add(ptr {r}, i32 {code}, i64 {bits}, i32 {present})"
            ));
        }
        Ok(())
    }

    fn new_list(&mut self, result: Reg, items: &[Reg], line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        self.line(&format!("{r} = call ptr @nawa_rt_list()"));
        self.hold(result);
        for item in items {
            let (bits, present) = self.pass(*item, line)?;
            self.line(&format!("call void @nawa_rt_push(ptr {r}, i64 {bits}, i32 {present})"));
        }
        Ok(())
    }

    // A function value is a tuple: its code, its number, what it captured
    fn closure(&mut self, result: Reg, function: usize, captured: &[Reg], line: usize) -> Built<()> {
        let value = (function, captured.len());
        if !self.found.closures.contains(&value) {
            self.found.closures.push(value);
        }
        let r = format!("%r{}", result.0);
        self.line(&format!("{r} = call ptr @nawa_rt_tuple()"));
        self.hold(result);
        let code = self.temporary(&format!("ptrtoint ptr @nawa_c{function} to i64"));
        for word in [code, function.to_string()] {
            self.line(&format!("call void @nawa_rt_tuple_add(ptr {r}, i32 0, i64 {word}, i32 1)"));
        }
        for item in captured {
            let ty = self.ty(*item).clone();
            let code = self.code(&ty, line)?;
            let (bits, present) = self.pass(*item, line)?;
            self.line(&format!(
                "call void @nawa_rt_tuple_add(ptr {r}, i32 {code}, i64 {bits}, i32 {present})"
            ));
        }
        Ok(())
    }

    // Whether an error is on its way
    fn pending(&mut self) -> String {
        let error = self.temporary("load ptr, ptr @nawa_error");
        self.temporary(&format!("icmp ne ptr {error}, null"))
    }

    // Leaves the function: the caller will find the error
    fn give_up(&mut self, slots: usize, returns: &str) {
        self.leave(slots);
        match returns {
            "void" => self.line("ret void"),
            ty => self.line(&format!("ret {ty} zeroinitializer")),
        }
    }

    // Direct call when the target is known, through a table by the object's class otherwise
    // A call of any kind. True if an error can come back from it
    fn invoke(
        &mut self,
        result: Option<Reg>,
        callee: &Callee,
        args: &[Reg],
        waiting: &mut Vec<usize>,
        at: usize,
    ) -> Built<bool> {
        let (module, f) = (self.module, self.f);
        let mut given = Vec::new();
        for arg in args {
            let ty = llvm_type(&f.regs[arg.0], at)?;
            self.plain(*arg, at)?;
            given.push(format!("{ty} {}", self.value(*arg)));
        }
        let may = can_throw(module, self.throwing, callee);
        // The function, and its number for the stack of calls
        let (to, id, method) = match callee {
            Callee::Function(to) => {
                waiting.push(*to);
                (format!("@nawa_f{to}"), to.to_string(), is_method(module, *to))
            }
            // With no inheritance, the method is known here
            Callee::Virtual(class, slot) if !in_a_family(module, *class) => {
                let to = module.classes[*class].methods[*slot];
                waiting.push(to);
                (format!("@nawa_f{to}"), to.to_string(), true)
            }
            Callee::Virtual(class, slot) => {
                let call = Dispatch::Slot(root(module, *class), *slot);
                let (to, id) = self.look_up(call, args[0]);
                (to, id, true)
            }
            Callee::Interface(name) => {
                let (to, id) = self.look_up(Dispatch::Named(name.clone()), args[0]);
                (to, id, true)
            }
            Callee::Value(function) => {
                let x = self.value(*function);
                let code = self.temporary(&format!("call i64 @nawa_rt_word(ptr {x}, i64 0)"));
                let to = self.temporary(&format!("inttoptr i64 {code} to ptr"));
                let number = self.temporary(&format!("call i64 @nawa_rt_word(ptr {x}, i64 1)"));
                let id = self.temporary(&format!("trunc i64 {number} to i32"));
                given.insert(0, format!("ptr {x}"));
                (to, id, false)
            }
        };
        let given = given.join(", ");
        let call = match result {
            Some(to_register) => {
                let ty = llvm_type(&f.regs[to_register.0], at)?;
                format!("%r{} = call {ty} {to}({given})", to_register.0)
            }
            None => format!("call void {to}({given})"),
        };
        let object = method.then(|| self.value(args[0]));
        self.call(&id, object.as_deref(), &call, at);
        Ok(may)
    }

    fn set_index(&mut self, value: Reg, index: Reg, item: Reg, line: usize) -> Built<()> {
        let x = self.value(value);
        match self.ty(value).clone() {
            Type::Array(_) | Type::List => {
                let i = self.value(index);
                let (bits, present) = self.pass(item, line)?;
                self.line(&format!(
                    "call void @nawa_rt_set(ptr {x}, i64 {i}, i64 {bits}, i32 {present}, i64 {line})"
                ));
            }
            Type::Map(..) => {
                let key = self.map_key(index, line)?;
                let (bits, present) = self.pass(item, line)?;
                self.line(&format!(
                    "call void @nawa_rt_map_set(ptr {x}, i64 {key}, i64 {bits}, i32 {present})"
                ));
            }
            _ => return Err(unsupported(line, "this collection")),
        }
        Ok(())
    }

    // A method of an array or a map, "for" copying one, and "split"
    fn collection(
        &mut self,
        result: Option<Reg>,
        name: &str,
        args: &[Reg],
        line: usize,
    ) -> Built<()> {
        let r = result.map_or(String::new(), |r| format!("%r{}", r.0));
        let first = self.value(args[0]);
        match name {
            "Array.add" | "List.add" => {
                let (bits, present) = self.pass(args[1], line)?;
                self.line(&format!(
                    "call void @nawa_rt_push(ptr {first}, i64 {bits}, i32 {present})"
                ));
            }
            "Array.contains" | "List.contains" => {
                let (bits, present) = self.pass(args[1], line)?;
                let found = self.temporary(&format!(
                    "call zeroext i8 @nawa_rt_contains(ptr {first}, i64 {bits}, i32 {present})"
                ));
                self.line(&format!("{r} = icmp ne i8 {found}, 0"));
            }
            "Array.removeAt" | "List.removeAt" => {
                let i = self.value(args[1]);
                self.line(&format!(
                    "call void @nawa_rt_remove_at(ptr {first}, i64 {i}, i64 {line}, ptr %out)"
                ));
                if let Some(result) = result {
                    self.take(result, line)?;
                }
            }
            "Array.sort" => self.line(&format!("call void @nawa_rt_sort(ptr {first})")),
            "Array.joinText" => {
                let by = self.value(args[1]);
                self.line(&format!(
                    "{r} = call ptr @nawa_rt_join(ptr {first}, ptr {by}, i64 {line})"
                ));
            }
            "String.split" => {
                let by = self.value(args[1]);
                self.line(&format!(
                    "{r} = call ptr @nawa_rt_split(ptr {first}, ptr {by}, i64 {line})"
                ));
            }
            "copy" => self.line(&format!("{r} = call ptr @nawa_rt_copy(ptr {first})")),
            "Map.has" | "Map.remove" => {
                let key = self.map_key(args[1], line)?;
                let what = &name[4..];
                let found = self.temporary(&format!(
                    "call zeroext i8 @nawa_rt_map_{what}(ptr {first}, i64 {key})"
                ));
                if result.is_some() {
                    self.line(&format!("{r} = icmp ne i8 {found}, 0"));
                }
            }
            "Map.keys" | "Map.values" => {
                let which = u8::from(name == "Map.values");
                self.line(&format!(
                    "{r} = call ptr @nawa_rt_map_items(ptr {first}, i32 {which})"
                ));
            }
            _ => return Err(unsupported(line, &format!("'{name}'"))),
        }
        Ok(())
    }

    // Into "T?" and out of it
    fn wrap(&mut self, result: Reg, from: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let ty = llvm_type(self.ty(result), line)?;
        self.plain(from, line)?;
        let x = self.value(from);
        let inner = llvm_type(self.ty(from), line)?;
        if ty == "ptr" {
            if inner == "ptr" {
                self.line(&format!("{r} = select i1 true, ptr {x}, ptr null"));
            } else {
                // Into "Any": a number is put in a box
                let (code, bits) = self.shown(from, line)?;
                self.line(&format!(
                    "{r} = call ptr @nawa_rt_box(i32 {code}, i64 {bits})"
                ));
            }
            return Ok(());
        }
        let half = self.temporary(&format!("insertvalue {ty} zeroinitializer, i1 true, 0"));
        self.line(&format!("{r} = insertvalue {ty} {half}, {inner} {x}, 1"));
        Ok(())
    }

    fn unwrap(&mut self, result: Reg, from: Reg, line: usize) -> Built<()> {
        let r = format!("%r{}", result.0);
        let ty = llvm_type(self.ty(from), line)?;
        let x = self.value(from);
        if ty == "ptr" {
            let wanted = llvm_type(self.ty(result), line)?;
            if wanted == "ptr" {
                self.line(&format!("{r} = select i1 true, ptr {x}, ptr null"));
                return Ok(());
            }
            // A number comes out of its box
            let bits = self.temporary(&format!("call i64 @nawa_rt_unbox(ptr {x})"));
            match wanted {
                "double" => self.line(&format!("{r} = bitcast i64 {bits} to double")),
                "i64" => self.line(&format!("{r} = add i64 {bits}, 0")),
                "i1" | "i32" => self.line(&format!("{r} = trunc i64 {bits} to {wanted}")),
                _ => return Err(unsupported(line, "taking this value out of 'Any'")),
            }
        } else {
            self.line(&format!("{r} = extractvalue {ty} {x}, 1"));
        }
        Ok(())
    }

    fn print(&mut self, value: Reg, line: usize) -> Built<()> {
        let x = self.value(value);
        let (kind, argument) = match self.ty(value) {
            Type::Str => ("text", format!("ptr {x}")),
            other if is_reference(other) => {
                let shown = self.temporary(&format!("call ptr @nawa_rt_show(ptr {x})"));
                ("text", format!("ptr {shown}"))
            }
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

// Where static "place" is kept: references sit in a frame the collector walks
fn static_name(module: &Module, place: usize) -> String {
    let references: Vec<usize> = (0..module.statics.len())
        .filter(|i| is_reference(&module.statics[*i].1))
        .collect();
    match references.iter().position(|i| *i == place) {
        Some(slot) => format!(
            "getelementptr ({{ ptr, i64, [{} x ptr] }}, ptr @nawa_statics, i64 0, i32 2, i64 {slot})",
            references.len(),
        ),
        None => format!("@nawa_static{place}"),
    }
}

// One NIR function. References are kept in a frame on the machine stack that
// the collector walks (the "shadow stack"), because LLVM may hold them in registers
#[allow(clippy::too_many_arguments)]
fn function(
    module: &Module,
    throwing: &[bool],
    found: &mut Found,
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
        at: 0,
        module,
        throwing,
        found,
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
                Const::Dec(_) => {} // Loaded where it is made
                Const::Null(of) => {
                    let null = if is_reference(of) { "null" } else { "zeroinitializer" };
                    w.constants.insert(result, null.into());
                }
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
    let rooted_locals: Vec<usize> = (0..f.locals.len()).filter(|n| is_reference(&f.locals[*n].1)).collect();
    let rooted: Vec<usize> = (0..f.regs.len())
        .filter(|r| is_reference(&f.regs[*r]) && !constant.contains(r))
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
        for param in f.params.iter().filter(|p| is_reference(&f.regs[p.0])) {
            w.line(&format!("store ptr %r{0}, ptr %s{0}", param.0));
        }
        w.line("store ptr %frame, ptr @nawa_roots");
    }
    // Where the runtime gives back a value of a collection
    w.line("%out = alloca [2 x i64]");
    // Where "Int(s)" and the like write their number
    if f.blocks.iter().flat_map(|b| &b.code)
        .any(|i| matches!(i.op, Op::Convert(r) | Op::Fit(_, r) if f.regs[r.0] == Type::Str))
    {
        w.line("%parsed = alloca i64");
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
        let rooted = is_reference(ty);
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
            w.at = at;
            let result = inst.result;
            let r = result.map_or(String::new(), |r| format!("%r{}", r.0));
            match (&inst.op, result) {
                (Op::Const(Const::Str(text)), Some(_)) => {
                    let global = w.texts.object(text);
                    w.line(&format!("{r} = load ptr, ptr {global}"));
                }
                (Op::Const(Const::Dec(text)), Some(_)) => {
                    let global = w.texts.decimal(text);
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
                        (UnOp::Neg, Type::Dec) => w.line(&format!(
                            "{r} = call ptr @nawa_rt_decimal_sign(i32 0, ptr {x}, i64 {at})"
                        )),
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
                        Check::Step => "the step of a range cannot be 0".into(),
                        Check::Invariant => format!("'invariant' failed in '{}'", f.name),
                    };
                    let x = w.value(*condition);
                    let failed = w.temporary(&format!("xor i1 {x}, true"));
                    w.fail_if(&failed, &message, at);
                }
                (Op::CheckEqual(a, b), _) => w.equal(*a, *b, at)?,
                (Op::Native(name, args), _) if name == "Console.writeLine" && args.len() == 1 => {
                    w.print(args[0], at)?;
                }
                (Op::New(class), Some(to)) => w.new_object(to, *class, at)?,
                (Op::GetField(object, field), Some(to)) => w.get_field(to, *object, *field, at)?,
                (Op::SetField(object, field, value), _) => w.set_field(*object, *field, *value, at)?,
                (Op::CheckInvariant, _) => w.check_invariant(at),
                (Op::LoadStatic(place), Some(_)) => {
                    let ty = llvm_type(&module.statics[*place].1, at)?;
                    let from = static_name(module, *place);
                    w.line(&format!("{r} = load {ty}, ptr {from}"));
                }
                (Op::StoreStatic(place, value), _) => {
                    let ty = llvm_type(&module.statics[*place].1, at)?;
                    w.plain(*value, at)?;
                    let x = w.value(*value);
                    let to = static_name(module, *place);
                    w.line(&format!("store {ty} {x}, ptr {to}"));
                }
                (Op::Wrap(value), Some(to)) => w.wrap(to, *value, at)?,
                (Op::Unwrap(value), Some(to)) => w.unwrap(to, *value, at)?,
                (Op::NewArray(items), Some(to)) => w.new_array(to, items, at)?,
                (Op::NewMap(pairs), Some(to)) => w.new_map(to, pairs, at)?,
                (Op::NewTuple(items), Some(to)) => w.new_tuple(to, items, at)?,
                (Op::TupleGet(tuple, position), Some(to)) => {
                    let x = w.value(*tuple);
                    w.line(&format!(
                        "call void @nawa_rt_get(ptr {x}, i64 {position}, i64 {at}, ptr %out)"
                    ));
                    w.take(to, at)?;
                }
                (Op::Index(value, index), Some(to))
                    if matches!(f.regs[value.0], Type::Array(_) | Type::List) =>
                {
                    let (x, i) = (w.value(*value), w.value(*index));
                    w.line(&format!(
                        "call void @nawa_rt_get(ptr {x}, i64 {i}, i64 {at}, ptr %out)"
                    ));
                    w.take(to, at)?;
                }
                (Op::Index(value, key), Some(to)) if matches!(f.regs[value.0], Type::Map(..)) => {
                    let x = w.value(*value);
                    let key = w.map_key(*key, at)?;
                    w.line(&format!(
                        "call void @nawa_rt_map_get(ptr {x}, i64 {key}, ptr %out)"
                    ));
                    w.take(to, at)?;
                }
                (Op::SetIndex(value, index, item), _) => w.set_index(*value, *index, *item, at)?,
                (Op::Len(value), Some(_))
                    if matches!(f.regs[value.0], Type::Array(_) | Type::Map(..) | Type::List) =>
                {
                    let x = w.value(*value);
                    w.line(&format!("{r} = call i64 @nawa_rt_len(ptr {x})"));
                }
                (Op::Slice(value, from, to, inclusive), Some(_))
                    if matches!(f.regs[value.0], Type::Array(_) | Type::List) =>
                {
                    let (x, from, to) = (w.value(*value), w.value(*from), w.value(*to));
                    let inclusive = u8::from(*inclusive);
                    w.line(&format!(
                        "{r} = call ptr @nawa_rt_part(ptr {x}, i64 {from}, i64 {to}, \
                         i32 {inclusive}, i64 {at})"
                    ));
                }
                (Op::Native(name, args), Some(_)) if name.starts_with("Decimal.") => {
                    let x = w.value(args[0]);
                    match name.as_str() {
                        "Decimal.abs" => w.line(&format!(
                            "{r} = call ptr @nawa_rt_decimal_sign(i32 1, ptr {x}, i64 {at})"
                        )),
                        "Decimal.round" | "Decimal.toFixed" => {
                            let places = w.value(args[1]);
                            let rounded = if name == "Decimal.round" {
                                r.clone()
                            } else {
                                format!("%t{}", w.fresh())
                            };
                            w.line(&format!(
                                "{rounded} = call ptr @nawa_rt_decimal_round(ptr {x}, i64 {places}, i64 {at})"
                            ));
                            if name == "Decimal.toFixed" {
                                w.line(&format!("{r} = call ptr @nawa_rt_show(ptr {rounded})"));
                            }
                        }
                        _ => return Err(unsupported(at, &format!("'{name}'"))),
                    }
                }
                (Op::Native(name, args), result)
                    if name.starts_with("Array.")
                        || name.starts_with("List.")
                        || name.starts_with("Map.")
                        || name == "copy"
                        || name == "String.split" =>
                {
                    w.collection(result, name, args, at)?;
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
                (Op::Call(callee, args), result) => {
                    let may = w.invoke(result, callee, args, waiting, at)?;
                    if may {
                        // Not caught here: it leaves this function
                        let n = w.fresh();
                        let failed = w.pending();
                        w.line(&format!("br i1 {failed}, label %up{n}, label %on{n}"));
                        let _ = writeln!(w.out, "up{n}:");
                        w.give_up(slots, returns);
                        let _ = writeln!(w.out, "on{n}:");
                    }
                }
                (Op::Caught, Some(_)) => {
                    w.line(&format!("{r} = load ptr, ptr @nawa_error"));
                    w.line("store ptr null, ptr @nawa_error");
                }
                (Op::HoldTrace, _) => w.line("call void @nawa_rt_hold_trace()"),
                (Op::RestoreTrace, _) => w.line("call void @nawa_rt_restore_trace()"),
                (Op::Native(name, _), _) if name == "Memory.collect" => {
                    w.line("call void @nawa_rt_collect()");
                }
                (Op::Native(name, args), _) if name == "Console.error" => {
                    let text = w.value(args[0]);
                    w.line(&format!("call void @nawa_rt_print_error(ptr {text})"));
                }
                (Op::Native(name, args), Some(_))
                    if matches!(name.as_str(), "Directory.list" | "Env.get") =>
                {
                    let function = if name == "Env.get" { "env_get" } else { "dir_list" };
                    let given = w.value(args[0]);
                    w.line(&format!("{r} = call ptr @nawa_rt_{function}(ptr {given})"));
                }
                (Op::Native(name, args), _) if name.starts_with("Scheduler.") => {
                    let given: Vec<String> = args.iter().map(|a| w.value(*a)).collect();
                    match (name.as_str(), given.as_slice()) {
                        ("Scheduler.start", [work]) => {
                            w.line(&format!("call void @nawa_rt_task_start(ptr {work}, i64 {at})"));
                        }
                        ("Scheduler.newNumber", []) => {
                            w.line(&format!("{r} = call i64 @nawa_rt_task_number()"));
                        }
                        ("Scheduler.park", [number]) => {
                            w.line(&format!("call void @nawa_rt_task_park(i64 {number}, i64 {at})"));
                        }
                        ("Scheduler.wake", [number]) => {
                            w.line(&format!("call void @nawa_rt_task_wake(i64 {number})"));
                        }
                        ("Scheduler.pause", []) => {
                            w.line(&format!("call void @nawa_rt_task_pause(i64 {at})"));
                        }
                        _ => return Err(unsupported(at, name)),
                    }
                }
                (Op::Native(name, args), _)
                    if matches!(name.as_str(), "Env.exit" | "Time.sleep") =>
                {
                    let function = if name == "Env.exit" { "env_exit" } else { "time_sleep" };
                    let given = w.value(args[0]);
                    w.line(&format!("call void @nawa_rt_{function}(i64 {given}, i64 {at})"));
                }
                (Op::Native(name, _), Some(_)) if name == "Time.now" => {
                    w.line(&format!("{r} = call i64 @nawa_rt_time_now()"));
                }
                (Op::Native(name, _), Some(_)) if name == "Memory.used" => {
                    w.line(&format!("{r} = call i64 @nawa_rt_memory_used()"));
                }
                (Op::Native(name, args), _) if name == "Memory.limit" => {
                    let bytes = w.value(args[0]);
                    w.line(&format!("call void @nawa_rt_memory_limit(i64 {bytes}, i64 {at})"));
                }
                (Op::NewList(items), Some(to)) => w.new_list(to, items, at)?,
                (Op::Closure(function, captures), Some(to)) => {
                    waiting.push(*function);
                    w.closure(to, *function, captures, at)?;
                }
                (Op::Args, Some(_)) => w.line(&format!("{r} = call ptr @nawa_rt_args()")),
                (Op::Native(name, args), _) if name == "Console.readLine" && args.is_empty() => {
                    w.line(&format!("{r} = call ptr @nawa_rt_read_line(i64 {at})"));
                }
                (Op::Native(name, args), Some(_)) if name == "File.read" => {
                    let path = w.value(args[0]);
                    w.line(&format!("{r} = call ptr @nawa_rt_read_file(ptr {path})"));
                }
                (Op::Native(name, args), Some(_))
                    if matches!(name.as_str(), "File.readBytes" | "Process.start") =>
                {
                    let function = if name == "Process.start" { "run" } else { "read_bytes" };
                    let given: Vec<String> = args.iter().enumerate()
                        // The third one of "Process.start" is the time
                        .map(|(i, a)| format!("{} {}", if i == 2 { "i64" } else { "ptr" }, w.value(*a)))
                        .collect();
                    w.line(&format!("{r} = call ptr @nawa_rt_{function}({})", given.join(", ")));
                }
                // These say whether they worked
                (Op::Native(name, args), _) if answered(name).is_some() => {
                    let function = answered(name).unwrap_or_default();
                    let given: Vec<String> =
                        args.iter().map(|a| format!("ptr {}", w.value(*a))).collect();
                    let done = w.temporary(&format!(
                        "call zeroext i8 @nawa_rt_{function}({})", given.join(", ")
                    ));
                    if result.is_some() {
                        w.line(&format!("{r} = icmp ne i8 {done}, 0"));
                    }
                }
                (Op::Native(name, args), Some(to)) => w.native(to, name, args, at)?,
                (Op::Is(value, of), Some(to)) => w.is(to, *value, of, at)?,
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
            Some(Terminator::Throw(error, to) | Terminator::Rethrow(error, to)) => {
                // "Rethrow" keeps the place of the first "throw"
                if matches!(block.end, Some(Terminator::Throw(..))) {
                    w.line(&format!("call void @nawa_rt_throw(i64 {})", block.line));
                }
                let x = w.value(*error);
                w.line(&format!("store ptr {x}, ptr @nawa_error"));
                match to {
                    Some(BlockId(to)) => w.line(&format!("br label %b{to}")),
                    None => w.give_up(slots, returns),
                }
            }
            Some(Terminator::Invoke { result, callee, args, ok, error }) => {
                let may = w.invoke(*result, callee, args, waiting, block.line)?;
                if let Some(made) = result.filter(|r| rooted.contains(&r.0)) {
                    w.line(&format!("store ptr %r{0}, ptr %s{0}", made.0));
                }
                if may {
                    let failed = w.pending();
                    w.line(&format!("br i1 {failed}, label %b{}, label %b{}", error.0, ok.0));
                } else {
                    w.line(&format!("br label %b{}", ok.0));
                }
            }
            None => return Err(unsupported(block.line, "this statement")),
        }
    }
    w.out.push_str("}\n");
    Ok(())
}

// The functions that a call can reach
fn targets(module: &Module, callee: &Callee) -> Vec<usize> {
    match callee {
        Callee::Function(to) => vec![*to],
        Callee::Virtual(_, slot) => {
            module.classes.iter().filter_map(|c| c.methods.get(*slot).copied()).collect()
        }
        Callee::Interface(name) => {
            let ending = format!(".{name}");
            (0..module.functions.len())
                .filter(|f| module.functions[*f].name.ends_with(&ending))
                .collect()
        }
        // Any function that is used as a value
        Callee::Value(_) => module.functions.iter()
            .flat_map(|f| f.blocks.iter().flat_map(|b| &b.code))
            .filter_map(|i| match i.op {
                Op::Closure(function, _) => Some(function),
                _ => None,
            })
            .collect(),
    }
}

fn can_throw(module: &Module, throwing: &[bool], callee: &Callee) -> bool {
    targets(module, callee).iter().any(|f| throwing[*f])
}

// Which functions can end with an error; the others need no check after the call
// For each function, whether a "throw" can leave it
fn may_throw(module: &Module) -> Vec<bool> {
    let thrown_out = |end: &Option<Terminator>| {
        matches!(end, Some(Terminator::Throw(_, None) | Terminator::Rethrow(_, None)))
    };
    let mut throwing: Vec<bool> = module.functions.iter()
        .map(|f| f.blocks.iter().any(|b| thrown_out(&b.end)))
        .collect();
    loop {
        let mut changed = false;
        for (index, f) in module.functions.iter().enumerate() {
            // What is called outside "try" passes its errors on
            let passes = !throwing[index]
                && f.blocks.iter().flat_map(|b| &b.code).any(|i| match &i.op {
                    Op::Call(callee, _) => can_throw(module, &throwing, callee),
                    _ => false,
                });
            if passes {
                throwing[index] = true;
                changed = true;
            }
        }
        if !changed {
            return throwing;
        }
    }
}

// A function value is called as f(value, args); this unpacks what was captured
// What a function value of "f" points to: it takes what was captured out of
// the value and calls "f"
fn thunk(
    module: &Module,
    out: &mut String,
    f: &Function,
    index: usize,
    captures: usize,
) -> Built<()> {
    let line = f.blocks.first().map_or(0, |b| b.line);
    let returns = match f.returns {
        Type::Void => "void",
        ref other => llvm_type(other, line)?,
    };
    let typed = |r: &Reg| Ok(format!("{} %r{}", llvm_type(&f.regs[r.0], line)?, r.0));
    let all = f.params.iter().map(typed).collect::<Built<Vec<_>>>()?;
    let mut own = vec!["ptr %closure".to_string()];
    own.extend(all[captures..].iter().cloned());
    let _ = writeln!(out, "\ndefine internal {returns} @nawa_c{index}({}) {{\nstart:", own.join(", "));
    let (mut found, mut texts) = (Found::default(), Texts::default());
    let mut w = Writer {
        at: 0,
        module,
        throwing: &[],
        found: &mut found,
        out,
        texts: &mut texts,
        f,
        constants: HashMap::new(),
        ints: HashSet::new(),
        names: 0,
    };
    w.line("%out = alloca [2 x i64]");
    for i in 0..captures {
        let at = i + 2;
        w.line(&format!("call void @nawa_rt_get(ptr %closure, i64 {at}, i64 {line}, ptr %out)"));
        w.take(f.params[i], line)?;
    }
    let all = all.join(", ");
    if returns == "void" {
        w.line(&format!("call void @nawa_f{index}({all})"));
        w.line("ret void");
    } else {
        w.line(&format!("%result = call {returns} @nawa_f{index}({all})"));
        w.line(&format!("ret {returns} %result"));
    }
    w.out.push_str("}\n");
    Ok(())
}

// Whether some class inherits "class", or it inherits one
fn in_a_family(module: &Module, class: usize) -> bool {
    module.classes[class].parent.is_some()
        || module.classes.iter().any(|c| c.parent == Some(class))
}

// The constructor of "class"
fn constructor_of(module: &Module, class: usize) -> Option<&Function> {
    let own = Type::Obj(class);
    let name = &module.classes[class].name;
    module.functions.iter().find(|f| {
        f.name == *name && f.returns == own && f.params.first().map(|p| &f.regs[p.0]) == Some(&own)
    })
}

// The registers that hold "self" of this constructor, as itself or as a parent
fn holding_self(constructor: &Function) -> HashSet<Reg> {
    let mut holding = HashSet::new();
    for inst in constructor.blocks.iter().flat_map(|b| &b.code) {
        let holds = match &inst.op {
            Op::Load(0) => true,
            Op::Wrap(r) | Op::Unwrap(r) => holding.contains(r),
            _ => false,
        };
        if holds {
            holding.extend(inst.result);
        }
    }
    holding
}

// Whether a constructor, or a parent's, gives the object to anything else
fn shows_self(module: &Module, class: usize) -> bool {
    let Some(constructor) = constructor_of(module, class) else {
        return true;
    };
    let parent = module.classes[class].parent;
    let holding = holding_self(constructor);
    let calls = constructor.blocks.iter().flat_map(|b| &b.code).any(|inst| match &inst.op {
        Op::Call(Callee::Function(to), args) if parent.and_then(|p| constructor_of(module, p))
            .map_or(false, |p| std::ptr::eq(p, &module.functions[*to])) => {
            args.iter().skip(1).any(|a| holding.contains(a))
        }
        Op::Call(_, args) | Op::Native(_, args) => args.iter().any(|a| holding.contains(a)),
        _ => false,
    });
    calls || parent.map_or(false, |p| shows_self(module, p))
}

// A field given a value before anyone can read it needs no "has a value" flag
// The fields of "class" that have a value before anything can read them
fn set_at_once(module: &Module, class: usize) -> Vec<bool> {
    let mut set = vec![false; module.classes[class].fields.len()];
    let Some(constructor) = constructor_of(module, class) else {
        return set;
    };
    let holding = holding_self(constructor);
    let parent = module.classes[class].parent;
    for inst in constructor.blocks.first().iter().flat_map(|b| &b.code) {
        match &inst.op {
            Op::SetField(object, field, _) if holding.contains(object) => set[*field] = true,
            // The parent's constructor sets the parent's fields
            Op::Call(Callee::Function(to), args) if args.first().map_or(false, |a| holding.contains(a)) => {
                let own = parent.and_then(|p| Some((p, constructor_of(module, p)?)));
                match own {
                    Some((p, f)) if std::ptr::eq(f, &module.functions[*to]) => {
                        // A method the parent calls may be one that reads ours
                        if shows_self(module, p) {
                            break;
                        }
                        for (at, has) in set_at_once(module, p).into_iter().enumerate() {
                            set[at] |= has;
                        }
                    }
                    _ => break,
                }
            }
            // Anything else done with the object may read it
            Op::GetField(object, field) if holding.contains(object) && !set[*field] => break,
            Op::Call(_, args) if args.iter().any(|a| holding.contains(a)) => break,
            _ => {}
        }
    }
    set
}

// For each field of "class", whether it can be read before it has a value:
// in its own class or in any that inherits the field, so all agree on where
// it is
fn late_fields(module: &Module, class: usize) -> Vec<bool> {
    (0..module.classes[class].fields.len())
        .map(|field| {
            let mut first = class;
            while let Some(parent) = module.classes[first].parent {
                if field >= module.classes[parent].fields.len() {
                    break;
                }
                first = parent;
            }
            (0..module.classes.len())
                .filter(|c| inherits(module, *c, first))
                .any(|c| !set_at_once(module, c)[field])
        })
        .collect()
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
            Some(Terminator::Throw(_, Some(to)) | Terminator::Rethrow(_, Some(to))) => {
                waiting.push(to.0);
            }
            Some(Terminator::Invoke { ok, error, .. }) => waiting.extend([ok.0, error.0]),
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

/// Builds "source", runs it and compares it with what the VM did
#[cfg(test)]
pub fn compare_with_vm(
    source: &str,
    typed: &str,
    printed: &[u8],
    failure: Option<&String>,
) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tree = crate::parser::Parser::new(
        crate::lexer::Lexer::new(source).tokenize().map_err(|e| e.message)?,
    )
    .parse_program()
    .map_err(|e| e.message)?;
    let (module, entry) = crate::compiler::nir_program(&tree)?;
    let files = [SourceFile { path: "t.nw".into(), source: source.into() }];
    let text = emit(&module, entry, &files)?;
    let ending = if cfg!(windows) { ".exe" } else { "" };
    let name = format!("nawa-same-{}-{number}{ending}", std::process::id());
    let program = std::env::temp_dir().join(name);
    link::program(&text, &program)?;
    let mut child = Command::new(&program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let _ = child.stdin.take().unwrap().write_all(typed.as_bytes());
    let ran = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&program);
    let report = String::from_utf8_lossy(&ran.stderr);
    if ran.stdout != printed {
        let own = String::from_utf8_lossy(&ran.stdout);
        let vm = String::from_utf8_lossy(printed);
        return Err(format!("printed {own:?} not {vm:?} ({report})"));
    }
    match failure {
        None if report.is_empty() => Ok(()),
        Some(message) if report == crate::diagnostics::render("t.nw", &files, message) => Ok(()),
        _ => Err(format!("failed with {report:?} not {failure:?}")),
    }
}
