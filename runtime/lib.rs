// The part of Nawa that goes inside every program "nawa build" makes. No
// outside crates: build.rs compiles it with rustc into a static library.
// What must behave as in the VM is the VM's own code.
#[allow(dead_code)]
#[path = "../src/diagnostics.rs"]
mod diagnostics;
#[allow(dead_code)]
#[path = "../src/numbers.rs"]
mod numbers;
#[allow(dead_code)]
#[path = "../src/sources.rs"]
mod sources;
#[allow(dead_code)]
#[path = "../src/text.rs"]
mod text;
mod heap;

// What diagnostics.rs expects to find
mod loader {
    pub use crate::sources::{SourceFile, STRIDE};

    // The standard library is not built yet
    pub fn library_name(_line: usize) -> Option<&'static str> {
        None
    }
}

use sources::SourceFile;
use std::fmt::Display;
use std::io::Write;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Mutex;

// The program's files, the main one first
static FILES: Mutex<Vec<SourceFile>> = Mutex::new(Vec::new());

// The calls that are running, kept by the program itself: how many, which
// function each is, and the line each one calls from
static DEPTH: AtomicPtr<i64> = AtomicPtr::new(std::ptr::null_mut());
static IDS: AtomicPtr<i32> = AtomicPtr::new(std::ptr::null_mut());
static LINES: AtomicPtr<i64> = AtomicPtr::new(std::ptr::null_mut());
static FUNCTIONS: Mutex<Vec<(i32, String)>> = Mutex::new(Vec::new());

// The calls that led to "line", the innermost first, as diagnostics.rs reads
// them. The first one, the script, is not the user's
fn calls(line: i64) -> String {
    let (depth, ids, lines) = (
        DEPTH.load(Ordering::Relaxed),
        IDS.load(Ordering::Relaxed),
        LINES.load(Ordering::Relaxed),
    );
    let mut text = String::new();
    if depth.is_null() {
        return text;
    }
    let functions = FUNCTIONS.lock().unwrap_or_else(|broken| broken.into_inner());
    let depth = unsafe { *depth } as usize;
    for i in (1..depth).rev() {
        let id = unsafe { *ids.add(i) };
        let name = functions.iter().find(|(n, _)| *n == id).map_or("?", |(_, name)| name);
        let at = if i == depth - 1 { line } else { unsafe { *lines.add(i) } };
        text.push_str(&format!("\n\u{1}{name}\u{1}{at}"));
    }
    text
}

// The compiler passes text as a place and a length, always valid UTF-8
unsafe fn text<'a>(at: *const u8, length: usize) -> &'a str {
    std::str::from_utf8_unchecked(std::slice::from_raw_parts(at, length))
}

// Reports the error as "nawa file.nw" does, and ends the program
fn fail(line: i64, message: &str) -> ! {
    let _ = std::io::stdout().flush();
    let files = FILES.lock().unwrap_or_else(|broken| broken.into_inner());
    let path = files.first().map_or("", |f| &f.path);
    let report = format!("line {line}: {message}{}", calls(line));
    eprint!("{}", diagnostics::render(path, &files, &report));
    std::process::exit(1);
}

fn or_fail<T>(result: Result<T, String>, line: i64) -> T {
    result.unwrap_or_else(|message| fail(line, &message))
}

fn print(value: impl Display, line: i64) {
    if let Err(e) = writeln!(std::io::stdout(), "{value}") {
        fail(line, &e.to_string());
    }
}

/// Called before anything the program does
#[no_mangle]
pub extern "C" fn nawa_rt_start() {}

#[no_mangle]
pub extern "C" fn nawa_rt_stack(depth: *mut i64, ids: *mut i32, lines: *mut i64) {
    DEPTH.store(depth, Ordering::Relaxed);
    IDS.store(ids, Ordering::Relaxed);
    LINES.store(lines, Ordering::Relaxed);
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_function(id: i32, name: *const u8, length: usize) {
    let name = text(name, length).to_string();
    FUNCTIONS.lock().unwrap_or_else(|broken| broken.into_inner()).push((id, name));
}

/// Called when the program ends well: what was printed must be out
#[no_mangle]
pub extern "C" fn nawa_rt_finish() {
    let _ = std::io::stdout().flush();
    if std::env::var_os("NAWA_GC_STATS").is_some() {
        let (collections, objects) = heap::statistics();
        eprintln!("gc: {collections} collections, {objects} objects left");
    }
}

/// A source file, for error reports. The source is empty with --no-source
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_source(
    path: *const u8,
    path_length: usize,
    source: *const u8,
    source_length: usize,
) {
    let file = SourceFile {
        path: text(path, path_length).into(),
        source: text(source, source_length).into(),
    };
    FILES.lock().unwrap_or_else(|broken| broken.into_inner()).push(file);
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_fail(message: *const u8, length: usize, line: i64) -> ! {
    fail(line, text(message, length))
}

#[no_mangle]
pub extern "C" fn nawa_rt_print_i64(value: i64, line: i64) {
    print(value, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_print_u64(value: u64, line: i64) {
    print(value, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_print_f64(value: f64, line: i64) {
    print(format_args!("{value:?}"), line) // Keeps "2.0"
}

#[no_mangle]
pub extern "C" fn nawa_rt_print_bool(value: u8, line: i64) {
    print(value != 0, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_pow_int(a: i64, b: i64, line: i64) -> i64 {
    if b < 0 {
        fail(line, "an Int cannot take a negative power");
    }
    numbers::power(a, b).unwrap_or_else(|| fail(line, "integer overflow"))
}

#[no_mangle]
pub extern "C" fn nawa_rt_pow_float(a: f64, b: f64) -> f64 {
    a.powf(b)
}

#[no_mangle]
pub extern "C" fn nawa_rt_bad_shift(by: i64, line: i64) -> ! {
    fail(line, &format!("cannot shift by {by}: use 0 to 63"))
}

#[no_mangle]
pub extern "C" fn nawa_rt_to_int(value: f64, line: i64) -> i64 {
    or_fail(numbers::truncate(value), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_negative_unsigned(value: i64, line: i64) -> ! {
    fail(line, &format!("{value} does not fit in UnsignedInteger64 (0 or more)"))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_no_fit(
    value: i64,
    name: *const u8,
    length: usize,
    low: i64,
    high: i64,
    line: i64,
) -> ! {
    let name = text(name, length);
    fail(line, &format!("{value} does not fit in {name} ({low} to {high})"))
}

#[no_mangle]
pub extern "C" fn nawa_rt_float32(value: f64, line: i64) -> f64 {
    let narrow = value as f32;
    if value.is_finite() && !narrow.is_finite() {
        fail(line, &format!("{value:?} does not fit in Float32 (too large)"));
    }
    narrow.into()
}

/// "kind": 0 Int, 1 UnsignedInteger64, 2 Float, 3 Bool
#[no_mangle]
pub extern "C" fn nawa_rt_not_equal(kind: u32, left: u64, right: u64, line: i64) -> ! {
    let show = |bits: u64| match kind {
        0 => (bits as i64).to_string(),
        1 => bits.to_string(),
        2 => format!("{:?}", f64::from_bits(bits)),
        _ => (bits != 0).to_string(),
    };
    fail(line, &format!("assert failed: left is {}, right is {}", show(left), show(right)))
}

/// "a_is_int": that side is an Int, so its bits are read with a sign
#[no_mangle]
pub extern "C" fn nawa_rt_unsigned(
    op: u32,
    a: u64,
    a_is_int: u32,
    b: u64,
    b_is_int: u32,
    line: i64,
) -> u64 {
    let wide = |bits: u64, is_int: u32| {
        if is_int != 0 { i128::from(bits as i64) } else { i128::from(bits) }
    };
    let op = numbers::Unsigned::ALL[op as usize];
    or_fail(numbers::unsigned(op, wide(a, a_is_int), wide(b, b_is_int)), line)
}

/// Where the program keeps its newest frame of references
#[no_mangle]
pub extern "C" fn nawa_rt_roots(roots: *const *const heap::Frame) {
    heap::set_roots(roots)
}

/// Makes a text written in the program, once, before it runs
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_constant(to: *mut *mut heap::Header, at: *const u8, length: usize) {
    *to = heap::constant(text(at, length).into());
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_concat(
    parts: *const *const heap::Header,
    count: usize,
) -> *mut heap::Header {
    let parts = std::slice::from_raw_parts(parts, count);
    // Copied out before the new text is made, which may collect
    let whole: String = parts.iter().map(|&part| &**heap::read(part)).collect();
    heap::text(whole.into())
}

fn new_text(value: impl Display) -> *mut heap::Header {
    heap::text(value.to_string().into())
}

#[no_mangle]
pub extern "C" fn nawa_rt_text_i64(value: i64) -> *mut heap::Header {
    new_text(value)
}

#[no_mangle]
pub extern "C" fn nawa_rt_text_u64(value: u64) -> *mut heap::Header {
    new_text(value)
}

#[no_mangle]
pub extern "C" fn nawa_rt_text_f64(value: f64) -> *mut heap::Header {
    new_text(format_args!("{value:?}"))
}

#[no_mangle]
pub extern "C" fn nawa_rt_text_bool(value: u8) -> *mut heap::Header {
    new_text(value != 0)
}

/// -1, 0 or 1
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_compare(a: *const heap::Header, b: *const heap::Header) -> i32 {
    heap::read(a).cmp(heap::read(b)) as i32
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_print_text(value: *const heap::Header, line: i64) {
    print(heap::read(value), line)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_text_not_equal(
    left: *const heap::Header,
    right: *const heap::Header,
    line: i64,
) -> ! {
    let (left, right) = (heap::read(left), heap::read(right));
    fail(line, &format!("assert failed: left is {left}, right is {right}"))
}
