// The part of Nawa that goes inside every program "nawa build" makes. No
// outside crates: build.rs compiles it with rustc into a static library.
// What must behave as in the VM is the VM's own code.
#[allow(dead_code)]
#[allow(dead_code)]
#[path = "../src/decimal.rs"]
mod decimal;
#[path = "../src/diagnostics.rs"]
mod diagnostics;
#[allow(dead_code)]
#[path = "../src/meter.rs"]
mod meter;
#[path = "../src/system.rs"]
mod system;
#[global_allocator]
static METER: meter::Meter = meter::Meter;
#[path = "../src/owned.rs"]
mod owned;
#[path = "../src/numbers.rs"]
mod numbers;
#[allow(dead_code)]
#[path = "../src/sources.rs"]
mod sources;
#[allow(dead_code)]
#[path = "../src/text.rs"]
mod text;
#[allow(dead_code)]
#[path = "../src/text_ops.rs"]
mod text_ops;
mod heap;
mod storage;
#[allow(dead_code)]
#[path = "../src/tasks.rs"]
mod tasks;
mod context;
mod green;
mod callback;
mod native;
mod ffi;
mod library;

// A library made by "nawa build" names this, and so links only with the runtime
// it was made for. build.rs works the name out from the runtime's sources
#[export_name = concat!("nawa_rt_abi_", env!("NAWA_RT_ABI"))]
pub static ABI: u8 = 1;

// What diagnostics.rs expects to find
mod loader {
    pub use crate::sources::{SourceFile, STRIDE};

    pub const LIBRARY: usize = 4_000; // As the loader has it

    pub fn users(line: usize) -> bool {
        line / STRIDE < LIBRARY
    }

    pub fn library_name(line: usize) -> Option<&'static str> {
        (line / STRIDE).checked_sub(LIBRARY).and_then(|n| crate::sources::MODULES.get(n)).copied()
    }
}

use sources::SourceFile;
use std::fmt::Display;
use std::io::Write;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Mutex;

// The sources, so a built program shows errors the same way as "nawa"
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
        if name.is_empty() {
            continue; // A function value of the library's own
        }
        let at = if i == depth - 1 { line } else { unsafe { *lines.add(i) } };
        text.push_str(&format!("\n\u{1}{name}\u{1}{at}"));
    }
    text
}

// The line of the program itself that led to "line": not one of the code the
// compiler writes for pointers
fn users_line(line: i64) -> i64 {
    calls(line).split("\n\u{1}")
        .filter_map(|call| call.rsplit_once('\u{1}'))
        .filter_map(|(_, at)| at.parse::<i64>().ok())
        .find(|&at| (at as usize) < loader::LIBRARY * sources::STRIDE)
        .unwrap_or(line)
}

// "file:line" of a line number
fn place(line: i64) -> String {
    let files = lock(&FILES);
    let line = line as usize;
    files.get(line / sources::STRIDE)
        .map_or("the standard library".into(), |f| format!("{}:{}", f.path, line % sources::STRIDE))
}

// The compiler passes text as a place and a length, always valid UTF-8
unsafe fn text<'a>(at: *const u8, length: usize) -> &'a str {
    std::str::from_utf8_unchecked(std::slice::from_raw_parts(at, length))
}

fn lock<T>(shared: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(|broken| broken.into_inner())
}

// Reports the error as "nawa file.nw" does, and ends the program
fn fail(line: i64, message: &str) -> ! {
    fail_at(line, line, message)
}

// The same, when the innermost call is at another line than the one shown
fn fail_at(line: i64, inner: i64, message: &str) -> ! {
    native::stop_checking();
    let _ = std::io::stdout().flush();
    let files = FILES.lock().unwrap_or_else(|broken| broken.into_inner());
    let path = files.first().map_or("", |f| &f.path);
    let report = format!("line {line}: {message}{}", calls(inner));
    eprint!("{}", diagnostics::render(path, &files, &report));
    std::process::exit(1);
}

// Turns the shared code's Result into the program's error exit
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
pub extern "C" fn nawa_rt_start() {
    meter::start();
    grow_stack();
}

// The program stops itself at 10000 calls inside each other. A call with many
// locals takes much of the stack, above all without optimisation, and the 8 MB
// that Linux usually gives would end first: a crash in place of the message.
// Linux lets a running program raise its own limit. Windows is told when the
// program is linked (llvm/link.rs)
#[cfg(target_os = "linux")]
fn grow_stack() {
    #[repr(C)]
    struct Limit {
        current: u64,
        most: u64,
    }
    extern "C" {
        fn getrlimit(what: i32, limit: *mut Limit) -> i32;
        fn setrlimit(what: i32, limit: *const Limit) -> i32;
    }
    const STACK: i32 = 3; // RLIMIT_STACK
    const ROOM: u64 = 64 << 20;
    let mut limit = Limit { current: 0, most: 0 };
    unsafe {
        if getrlimit(STACK, &mut limit) == 0 && limit.current < ROOM {
            limit.current = ROOM.min(limit.most);
            setrlimit(STACK, &limit);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn grow_stack() {}

// Counting calls is not enough: a call with many locals is large, so the stack
// can end long before 10000 calls, above all the 16 MB stack of a task. The
// program also keeps the lowest address a call may be made from, and this file
// writes it: here for the script, and green.rs for each task.
static FLOOR: AtomicPtr<usize> = AtomicPtr::new(std::ptr::null_mut());

// Room left below the floor, for the last frame and for the runtime itself
const SPARE: usize = 1 << 20;

// The lowest address for calls on a stack of "room" bytes that is in use from
// its top down to about here
fn floor_of(room: usize, spare: usize) -> usize {
    let mark = 0u8;
    let here = std::hint::black_box(&mark) as *const u8 as usize;
    here.saturating_sub(room.saturating_sub(spare))
}

// The size of the stack the script runs on
#[cfg(target_os = "linux")]
fn script_stack() -> usize {
    #[repr(C)]
    struct Limit {
        current: u64,
        most: u64,
    }
    extern "C" {
        fn getrlimit(what: i32, limit: *mut Limit) -> i32;
    }
    let mut limit = Limit { current: 0, most: 0 };
    if unsafe { getrlimit(3, &mut limit) } != 0 {
        return 8 << 20;
    }
    limit.current.min(64 << 20) as usize // "unlimited" is a very large number
}

#[cfg(windows)]
fn script_stack() -> usize {
    64 << 20 // Given to the linker (llvm/link.rs)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn script_stack() -> usize {
    8 << 20
}

// The line of the program that is in the runtime now
static AT: AtomicPtr<i64> = AtomicPtr::new(std::ptr::null_mut());

/// Ends the program when it holds too much even after a collection
pub fn check_memory() {
    if let Some(message) = meter::still_over() {
        let at = AT.load(Ordering::Relaxed);
        let line = if at.is_null() { 0 } else { unsafe { *at } };
        fail(line, &message);
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_stack(
    depth: *mut i64, ids: *mut i32, lines: *mut i64, at: *mut i64, floor: *mut usize,
) {
    // A library runs on a thread of the host, whose stack it asked about
    unsafe {
        *floor = if library::is_library() { library::floor() } else { floor_of(script_stack(), SPARE) };
    }
    FLOOR.store(floor, Ordering::Relaxed);
    AT.store(at, Ordering::Relaxed);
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
    native::report_leaks();
    if std::env::var_os("NAWA_GC_STATS").is_some() {
        let (collections, objects, peak) = heap::statistics();
        eprintln!("gc: {collections} collections, {objects} objects left, peak {peak} KB");
        // NAWA_GC_STATS=2 says also how many objects were made in all
        if std::env::var_os("NAWA_GC_STATS").is_some_and(|v| v == "2") {
            eprintln!("gc: {} objects made", heap::allocations());
        }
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

/// A side is its kind (heap::Kind) and its bits
#[no_mangle]
pub extern "C" fn nawa_rt_not_equal(
    left_kind: u32,
    left: u64,
    right_kind: u32,
    right: u64,
    line: i64,
) -> ! {
    let left = heap::show(heap::Kind::of(left_kind), left);
    let right = heap::show(heap::Kind::of(right_kind), right);
    fail(line, &format!("assert failed: left is {left}, right is {right}"))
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

// --- Char, and the methods of String, Float and Math ---

fn char_of(code: u32) -> char {
    char::from_u32(code).unwrap_or('\u{FFFD}')
}

fn owned(text: impl Into<text::Text>) -> *mut heap::Header {
    heap::text(text.into())
}

#[no_mangle]
pub extern "C" fn nawa_rt_print_char(value: u32, line: i64) {
    print(char_of(value), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_text_char(value: u32) -> *mut heap::Header {
    new_text(char_of(value))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_length(value: *const heap::Header) -> i64 {
    heap::read(value).count() as i64
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_char_at(value: *const heap::Header, index: i64, line: i64) -> u32 {
    or_fail(text_ops::char_at(heap::read(value), index), line).into()
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_slice(
    value: *const heap::Header,
    from: i64,
    to: i64,
    inclusive: u32,
    line: i64,
) -> *mut heap::Header {
    let part = or_fail(text_ops::slice(heap::read(value), from, to, inclusive != 0), line);
    heap::text(part)
}

/// "which": 0 contains, 1 startsWith, 2 endsWith
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_test(
    which: u32,
    value: *const heap::Header,
    part: *const heap::Header,
) -> u8 {
    let (value, part) = (heap::read(value), &**heap::read(part));
    u8::from(match which {
        0 => value.contains(part),
        1 => value.starts_with(part),
        _ => value.ends_with(part),
    })
}

/// "which": 0 trim, 1 toUpper, 2 toLower
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_change(which: u32, value: *const heap::Header) -> *mut heap::Header {
    let value = heap::read(value);
    let changed = match which {
        0 => value.trim().to_string(),
        1 => value.to_uppercase(),
        _ => value.to_lowercase(),
    };
    owned(changed)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_replace(
    value: *const heap::Header,
    old: *const heap::Header,
    new: *const heap::Header,
    line: i64,
) -> *mut heap::Header {
    let made = text_ops::replace(heap::read(value), heap::read(old), heap::read(new));
    owned(or_fail(made, line))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_repeat(
    value: *const heap::Header,
    count: i64,
    line: i64,
) -> *mut heap::Header {
    let made = text_ops::repeat(heap::read(value), count);
    owned(or_fail(made, line))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_pad(
    value: *const heap::Header,
    width: i64,
    fill: u32,
    left: u32,
    line: i64,
) -> *mut heap::Header {
    let made = text_ops::pad(heap::read(value), width, char_of(fill), left != 0);
    owned(or_fail(made, line))
}

#[no_mangle]
pub extern "C" fn nawa_rt_is_letter(value: u32) -> u8 {
    u8::from(char_of(value).is_alphabetic())
}

#[no_mangle]
pub extern "C" fn nawa_rt_is_alphanumeric(value: u32) -> u8 {
    u8::from(char_of(value).is_alphanumeric())
}

#[no_mangle]
pub extern "C" fn nawa_rt_is_whitespace(value: u32) -> u8 {
    u8::from(char_of(value).is_whitespace())
}

#[no_mangle]
pub extern "C" fn nawa_rt_to_fixed(value: f64, digits: i64, line: i64) -> *mut heap::Header {
    owned(or_fail(text_ops::to_fixed(value, digits), line))
}

#[no_mangle]
pub extern "C" fn nawa_rt_trig(code: i64, a: f64, b: f64, line: i64) -> f64 {
    or_fail(text_ops::trig(code, a, b), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_float_is(code: i64, value: f64) -> u8 {
    text_ops::float_is(code, value) as u8
}

#[no_mangle]
pub extern "C" fn nawa_rt_sqrt(value: f64, line: i64) -> f64 {
    or_fail(text_ops::sqrt(value), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_abs_int(value: i64, line: i64) -> i64 {
    value.checked_abs().unwrap_or_else(|| fail(line, "integer overflow"))
}

#[no_mangle]
pub extern "C" fn nawa_rt_abs_float(value: f64) -> f64 {
    value.abs()
}

#[no_mangle]
pub extern "C" fn nawa_rt_min_int(a: i64, b: i64) -> i64 {
    a.min(b)
}

#[no_mangle]
pub extern "C" fn nawa_rt_max_int(a: i64, b: i64) -> i64 {
    a.max(b)
}

#[no_mangle]
pub extern "C" fn nawa_rt_min_float(a: f64, b: f64) -> f64 {
    a.min(b)
}

#[no_mangle]
pub extern "C" fn nawa_rt_max_float(a: f64, b: f64) -> f64 {
    a.max(b)
}

#[no_mangle]
pub extern "C" fn nawa_rt_approx_equal(a: f64, b: f64) -> u8 {
    u8::from(text_ops::approx_equal(a, b))
}

#[no_mangle]
pub extern "C" fn nawa_rt_fit_char(value: u32, last: u32, line: i64) -> u32 {
    let name = if last == 0xFF { "AnsiCharacter" } else { "WideCharacter" };
    or_fail(text_ops::fit_char(char_of(value), name, last), line).into()
}

/// "which": 0 ShortString, 1 AnsiString
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_fit_string(which: u32, value: *const heap::Header, line: i64) {
    let value = heap::read(value);
    let checked = if which == 0 {
        text_ops::fit_short_string(value)
    } else {
        text_ops::fit_ansi_string(value)
    };
    or_fail(checked, line)
}

// --- Classes and records, and values that may be null ---

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_class(number: u32, name: *const u8, length: usize, record: u32) {
    heap::class(number as usize, text(name, length).into(), record != 0)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_field(
    number: u32,
    name: *const u8,
    length: usize,
    kind: u32,
    optional: u32,
) {
    let name = text(name, length).into();
    let kind = heap::Kind::of(kind);
    heap::field(number as usize, heap::Field { name, kind, optional: optional != 0 })
}

#[no_mangle]
pub extern "C" fn nawa_rt_new(class: u32) -> *mut heap::Header {
    heap::object(class as usize)
}

#[no_mangle]
pub extern "C" fn nawa_rt_equals(a: *const heap::Header, b: *const heap::Header) -> u8 {
    u8::from(heap::equals(a, b))
}

/// The text of a text, an object or null
#[no_mangle]
pub extern "C" fn nawa_rt_show(value: *const heap::Header) -> *mut heap::Header {
    // A text is its own writing, and never changes: no copy is made
    if heap::type_of(value) == -10 {
        return value as *mut heap::Header;
    }
    // "value" is a root of the built program (selfhost/Llvm.nw), so it lives
    // through this call. Reading ends before the text is allocated as well
    let written: String = heap::show(heap::Kind::Reference, value as u64);
    owned(written)
}

/// -1 when "part" is not there
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_index_of(
    value: *const heap::Header,
    part: *const heap::Header,
) -> i64 {
    text_ops::index_of(heap::read(value), heap::read(part)).unwrap_or(-1)
}

/// -1 when there is no such character
#[no_mangle]
pub extern "C" fn nawa_rt_char_from(code: i64) -> i64 {
    u32::try_from(code).ok().and_then(char::from_u32).map_or(-1, |c| u32::from(c).into())
}

/// "which": 0 Int, 1 UnsignedInteger64, 2 Float. Writes the bits of the number
/// and says whether the text is one
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_parse(which: u32, value: *const heap::Header, to: *mut u64) -> u8 {
    let value = heap::read(value);
    let bits = match which {
        0 => text_ops::parse_int(value).map(|v| v as u64),
        1 => text_ops::parse_unsigned(value),
        2 => text_ops::parse_float(value).map(f64::to_bits),
        // As "Float32(text)" and "Byte(text)" read it (limits.rs)
        3 => value.trim().parse::<f32>().ok()
            .filter(|v| v.is_finite())
            .map(|v| f64::from(v).to_bits()),
        _ => value.trim().parse::<i64>().ok().map(|v| v as u64),
    };
    *to = bits.unwrap_or(0);
    u8::from(bits.is_some())
}

// --- Arrays, maps, tuples and boxed values ---

// A value comes as its bits and whether it is there, and goes back the same
// way into two words of the program's
fn value(bits: u64, present: u32) -> heap::Value {
    heap::Value { bits, present: present != 0 }
}

unsafe fn give(to: *mut u64, value: heap::Value) {
    *to = value.bits;
    *to.add(1) = u64::from(value.present);
}

#[no_mangle]
pub extern "C" fn nawa_rt_array(code: u32) -> *mut heap::Header {
    // The low byte is the kind of the items; above it, the bytes one item
    // takes in a packed array (or 0), and then how it is widened again
    heap::new_array(heap::Kind::of(code & 0xFF), (code >> 8) & 0xFF, code >> 16)
}

#[no_mangle]
pub extern "C" fn nawa_rt_map(key: u32, value: u32) -> *mut heap::Header {
    heap::new_items(heap::MAP, vec![heap::Kind::of(key), heap::Kind::of(value)])
}

#[no_mangle]
pub extern "C" fn nawa_rt_tuple() -> *mut heap::Header {
    heap::new_items(heap::TUPLE, Vec::new())
}

#[no_mangle]
pub extern "C" fn nawa_rt_tuple_add(tuple: *mut heap::Header, code: u32, bits: u64, present: u32) {
    heap::extend_tuple(tuple, heap::Kind::of(code), value(bits, present))
}

#[no_mangle]
pub extern "C" fn nawa_rt_push(array: *mut heap::Header, bits: u64, present: u32) {
    heap::push(array, value(bits, present))
}

#[no_mangle]
pub extern "C" fn nawa_rt_len(object: *const heap::Header) -> i64 {
    heap::length(object) as i64
}

// The place of an element, or the VM's error
fn position(array: *const heap::Header, index: i64, line: i64) -> usize {
    or_fail(text_ops::position(index, heap::length(array)), line)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_get(
    array: *const heap::Header,
    index: i64,
    line: i64,
    to: *mut u64,
) {
    give(to, heap::get(array, position(array, index, line)))
}

#[no_mangle]
pub extern "C" fn nawa_rt_set(
    array: *mut heap::Header,
    index: i64,
    bits: u64,
    present: u32,
    line: i64,
) {
    heap::set(array, position(array, index, line), value(bits, present))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_remove_at(
    array: *mut heap::Header,
    index: i64,
    line: i64,
    to: *mut u64,
) {
    give(to, heap::remove_at(array, position(array, index, line)))
}

#[no_mangle]
pub extern "C" fn nawa_rt_contains(array: *const heap::Header, bits: u64, present: u32) -> u8 {
    u8::from(heap::contains(array, value(bits, present)))
}

#[no_mangle]
pub extern "C" fn nawa_rt_require_inside(shape: *mut heap::Header, index: i64, axis: i64, line: i64) {
    // "reshape": "index" items were asked for, the shape holds others
    if axis == -2 {
        let held: i64 = (0..heap::length(shape)).map(|i| heap::get(shape, i).bits as i64).product();
        fail(line, &format!("reshape: the new sizes hold {index} items, the array holds {held}"));
    }
    // A negative axis asks only that the size of a dimension is one
    if axis < 0 {
        if index < 0 {
            fail(line, &format!("a dimension cannot be {index}"));
        }
        return;
    }
    let size = heap::get(shape, axis as usize).bits as i64;
    if index < 0 || index >= size {
        fail(line, &format!("index {index} is outside dimension {axis} of size {size}"));
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_sort(array: *mut heap::Header) {
    heap::sort(array)
}

#[no_mangle]
pub extern "C" fn nawa_rt_copy(array: *const heap::Header) -> *mut heap::Header {
    heap::part(array, 0, heap::length(array))
}

#[no_mangle]
pub extern "C" fn nawa_rt_part(
    array: *const heap::Header,
    from: i64,
    to: i64,
    inclusive: u32,
    line: i64,
) -> *mut heap::Header {
    let range = text_ops::slice_range(from, to, inclusive != 0, heap::length(array));
    let (start, end) = or_fail(range, line);
    heap::part(array, start, end)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_join(
    array: *const heap::Header,
    separator: *const heap::Header,
    line: i64,
) -> *mut heap::Header {
    let separator = heap::read(separator);
    let mut whole = String::new();
    for i in 0..heap::length(array) {
        if i > 0 {
            whole.push_str(separator);
        }
        whole.push_str(heap::read(heap::get(array, i).bits as *const heap::Header));
        or_fail(text_ops::room(whole.len()), line);
    }
    owned(whole)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_split(
    whole: *const heap::Header,
    separator: *const heap::Header,
    line: i64,
) -> *mut heap::Header {
    let separator = heap::read(separator);
    if separator.is_empty() {
        fail(line, "'split' needs a separator");
    }
    let whole = heap::read(whole);
    let array = heap::new_items(heap::ARRAY, vec![heap::Kind::Reference]);
    // Each part may start a collection: the array has to stay
    heap::pinned(array, || {
        for part in whole.split(&**separator) {
            let part = owned(part);
            heap::push(array, value(part as u64, 1));
        }
    });
    array
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_map_get(map: *const heap::Header, key: u64, to: *mut u64) {
    give(to, heap::map_get(map, key))
}

/// A Float that is to be a Map key: "-0.0" is "0.0", and a NaN is a mistake.
/// Gives the bits the map keeps
#[no_mangle]
pub extern "C" fn nawa_rt_float_key(key: f64, line: i64) -> u64 {
    if key.is_nan() {
        fail(line, "NaN cannot be a Map key");
    }
    if key == 0.0 { 0 } else { key.to_bits() }
}

#[no_mangle]
pub extern "C" fn nawa_rt_map_set(map: *mut heap::Header, key: u64, bits: u64, present: u32) {
    heap::map_set(map, key, value(bits, present))
}

#[no_mangle]
pub extern "C" fn nawa_rt_map_has(map: *const heap::Header, key: u64) -> u8 {
    u8::from(heap::map_has(map, key))
}

#[no_mangle]
pub extern "C" fn nawa_rt_map_remove(map: *mut heap::Header, key: u64) -> u8 {
    u8::from(heap::map_remove(map, key))
}

#[no_mangle]
pub extern "C" fn nawa_rt_map_items(map: *const heap::Header, which: u32) -> *mut heap::Header {
    heap::map_items(map, which as usize)
}

/// A value going into "Any": null stays null
#[no_mangle]
pub extern "C" fn nawa_rt_box(code: u32, bits: u64) -> *mut heap::Header {
    match heap::Kind::of(code) {
        heap::Kind::Null => std::ptr::null_mut(),
        code => heap::boxed(code, bits),
    }
}

// --- Decimal: boxed values that never change, made by the VM's own code ---

use decimal::Decimal;

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_decimal_constant(
    to: *mut *mut heap::Header,
    at: *const u8,
    length: usize,
) {
    // The checker has read the literal already
    *to = match Decimal::parse(&text(at, length)) {
        Some(value) => heap::constant_decimal(value),
        None => std::process::abort(),
    };
}

fn made(value: Result<Decimal, String>, line: i64) -> *mut heap::Header {
    heap::new_decimal(or_fail(value, line))
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal(
    operation: u32,
    a: *const heap::Header,
    b: *const heap::Header,
    line: i64,
) -> *mut heap::Header {
    let (x, y) = (heap::decimal(a), heap::decimal(b));
    let value = match operation {
        0 => x.add(y),
        1 => x.sub(y),
        2 => x.mul(y),
        3 => x.div(y),
        _ => x.rem(y),
    };
    made(value, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal_compare(a: *const heap::Header, b: *const heap::Header) -> i32 {
    heap::decimal(a).cmp(&heap::decimal(b)) as i32
}

/// "-x" (0) and "x.abs()" (1)
#[no_mangle]
pub extern "C" fn nawa_rt_decimal_sign(
    which: u32,
    a: *const heap::Header,
    line: i64,
) -> *mut heap::Header {
    let x = heap::decimal(a);
    made(if which == 0 { x.negate() } else { x.abs() }, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal_round(
    a: *const heap::Header,
    places: i64,
    line: i64,
) -> *mut heap::Header {
    if !(0..=28).contains(&places) {
        fail(line, &format!("a Decimal has 0 to 28 places, not {places}"));
    }
    made(heap::decimal(a).round(places as u32), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal_from_int(value: i64) -> *mut heap::Header {
    heap::new_decimal(Decimal::from_int(value))
}

/// Null for a text that is not a number
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_decimal_parse(from: *const heap::Header) -> *mut heap::Header {
    Decimal::parse(heap::read(from).trim()).map_or(std::ptr::null_mut(), heap::new_decimal)
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal_to_int(a: *const heap::Header, line: i64) -> i64 {
    or_fail(heap::decimal(a).to_int().ok_or_else(|| "integer overflow".to_string()), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_decimal_to_float(a: *const heap::Header) -> f64 {
    // Its digits are always a number
    heap::decimal(a).to_string().parse().unwrap_or(f64::NAN)
}

// --- Errors that the program throws ---

// Where the last "throw" was, and the calls that led to it
static THROWN: Mutex<(i64, String)> = Mutex::new((0, String::new()));

#[no_mangle]
pub extern "C" fn nawa_rt_throw(line: i64) {
    let trace = calls(line);
    *THROWN.lock().unwrap_or_else(|broken| broken.into_inner()) = (line, trace);
}

// The traces kept while deferred code runs
static HELD: Mutex<Vec<(i64, String)>> = Mutex::new(Vec::new());

#[no_mangle]
pub extern "C" fn nawa_rt_hold_trace() {
    let thrown = THROWN.lock().unwrap_or_else(|broken| broken.into_inner()).clone();
    HELD.lock().unwrap_or_else(|broken| broken.into_inner()).push(thrown);
}

#[no_mangle]
pub extern "C" fn nawa_rt_restore_trace() {
    if let Some(held) = HELD.lock().unwrap_or_else(|broken| broken.into_inner()).pop() {
        *THROWN.lock().unwrap_or_else(|broken| broken.into_inner()) = held;
    }
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_print_error(text: *const heap::Header) {
    let _ = std::io::stdout().flush();
    eprintln!("{}", heap::read(text));
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_dir_list(path: *const heap::Header) -> *mut heap::Header {
    let Some(names) = system::list(&path_of(path)) else {
        return std::ptr::null_mut();
    };
    texts(names)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_dir_create(path: *const heap::Header) -> u8 {
    u8::from(std::fs::create_dir_all(path_of(path)).is_ok())
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_dir_delete(path: *const heap::Header) -> u8 {
    u8::from(std::fs::remove_dir(path_of(path)).is_ok())
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_dir_exists(path: *const heap::Header) -> u8 {
    u8::from(std::path::Path::new(&path_of(path)).is_dir())
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_env_get(name: *const heap::Header) -> *mut heap::Header {
    std::env::var(path_of(name)).map_or(std::ptr::null_mut(), |v| owned(&*v))
}

#[no_mangle]
pub extern "C" fn nawa_rt_env_exit(code: i64, line: i64) -> ! {
    let _ = std::io::stdout().flush();
    let code = i32::try_from(code).map_err(|_| "not an exit code".to_string());
    std::process::exit(or_fail(code, line))
}

#[no_mangle]
pub extern "C" fn nawa_rt_time_now() -> i64 {
    system::now()
}

#[no_mangle]
pub extern "C" fn nawa_rt_time_sleep(time: i64, line: i64) {
    let _ = std::io::stdout().flush();
    if time >= 0 && green::sleep(time, line) {
        return;
    }
    or_fail(system::sleep(time), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_memory_used() -> i64 {
    i64::try_from(meter::used()).unwrap_or(i64::MAX)
}

#[no_mangle]
pub extern "C" fn nawa_rt_memory_owned() -> i64 {
    owned::live()
}

// The memory of "OwnedBuffer of T". A built program is made by the compiler
// only, so a handle is the address of its block; 0 after a move or a release
fn block<'a>(handle: i64, line: i64) -> &'a mut owned::Block {
    if handle == 0 {
        fail(line, owned::GONE);
    }
    unsafe { &mut *(handle as usize as *mut owned::Block) }
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_make(count: i64, format: i64, line: i64) -> i64 {
    let made = or_fail(owned::Block::new(count, format), line);
    if meter::over() {
        heap::collect_now();
        check_memory();
    }
    let (start, bytes) = made.storage();
    native::owned_made(start, bytes);
    Box::into_raw(Box::new(made)) as usize as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_free(handle: i64) {
    if handle != 0 {
        let block = unsafe { Box::from_raw(handle as usize as *mut owned::Block) };
        native::owned_gone(block.storage().0);
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_lend(handle: i64, mutable: i64, line: i64) {
    or_fail(block(handle, line).lend(mutable != 0), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_back(handle: i64, mutable: i64, line: i64) {
    or_fail(block(handle, line).back(mutable != 0), line)
}

// Where the items are, for a call of C (the compiler allows no other use)
#[no_mangle]
pub extern "C" fn nawa_rt_owned_address(handle: i64, line: i64) -> i64 {
    block(handle, line).storage().0 as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_address(handle: i64, line: i64) -> i64 {
    checked(handle, line, |b| Ok(b.storage().0)) as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_moving(handle: i64, line: i64) {
    or_fail(block(handle, line).moving(), line)
}

// Under "--check-memory" a handle is not an address: it is looked up in the
// table of "owned.rs", so that an old one is reported, never followed
static OWNED: std::sync::Mutex<owned::Table> = std::sync::Mutex::new(owned::Table::new());

fn table() -> std::sync::MutexGuard<'static, owned::Table> {
    OWNED.lock().unwrap_or_else(|broken| broken.into_inner())
}

// Runs "work" on the block of "handle", or stops with what is wrong with it.
// The table is let go before anything fails
fn checked<T>(handle: i64, line: i64, work: impl FnOnce(&mut owned::Block) -> Result<T, String>) -> T {
    let done = {
        let mut held = table();
        match held.block(handle) {
            Ok(block) => work(block),
            Err(gone) => Err(match held.freed_at(handle) {
                Some(at) => format!("use after release: this buffer was released at {}", place(at)),
                None => gone,
            }),
        }
    };
    or_fail(done, line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_make(count: i64, format: i64, line: i64) -> i64 {
    let made = or_fail(owned::Block::new(count, format), line);
    if meter::over() {
        heap::collect_now();
        check_memory();
    }
    let (start, bytes) = made.storage();
    native::owned_made(start, bytes);
    table().add(made)
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_free(handle: i64, line: i64) {
    let site = users_line(line);
    let done = table().release(handle, site);
    let storage = or_fail(done, line);
    native::owned_gone(storage.as_ptr() as usize);
    native::owned_hold(storage, site);
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_load(handle: i64, index: i64, line: i64) -> i64 {
    checked(handle, line, |b| b.load(index)) as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_load_float(handle: i64, index: i64, line: i64) -> f64 {
    checked(handle, line, |b| b.load_float(index))
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_store(handle: i64, index: i64, bits: i64, line: i64) {
    checked(handle, line, |b| b.store(index, bits as u64))
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_store_float(handle: i64, index: i64, value: f64, line: i64) {
    checked(handle, line, |b| b.store_float(index, value))
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_lend(handle: i64, mutable: i64, line: i64) {
    checked(handle, line, |b| b.lend(mutable != 0))
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_back(handle: i64, mutable: i64, line: i64) {
    checked(handle, line, |b| b.back(mutable != 0))
}

#[no_mangle]
pub extern "C" fn nawa_rt_checked_owned_moving(handle: i64, line: i64) {
    checked(handle, line, |b| b.moving())
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_load(handle: i64, index: i64, line: i64) -> i64 {
    or_fail(block(handle, line).load(index), line) as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_load_float(handle: i64, index: i64, line: i64) -> f64 {
    or_fail(block(handle, line).load_float(index), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_store(handle: i64, index: i64, bits: i64, line: i64) {
    or_fail(block(handle, line).store(index, bits as u64), line)
}

#[no_mangle]
pub extern "C" fn nawa_rt_owned_store_float(handle: i64, index: i64, value: f64, line: i64) {
    or_fail(block(handle, line).store_float(index, value), line)
}

/// "Memory.same": the very same object; boxed numbers and texts by value
#[no_mangle]
pub extern "C" fn nawa_rt_memory_same(a: *const heap::Header, b: *const heap::Header) -> u8 {
    u8::from(heap::same(a, b))
}

#[no_mangle]
pub extern "C" fn nawa_rt_memory_limit(bytes: i64, line: i64) {
    let bytes = u64::try_from(bytes).map_err(|_| "a memory limit cannot be negative".to_string());
    meter::set_limit(or_fail(bytes, line));
    if meter::over() {
        heap::collect_now();
        check_memory();
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_collect() {
    heap::collect_now()
}

/// Nothing caught it
#[no_mangle]
pub extern "C" fn nawa_rt_uncaught(error: *const heap::Header) -> ! {
    let _ = std::io::stdout().flush();
    let (name, message) = heap::message(error);
    let thrown = THROWN.lock().unwrap_or_else(|broken| broken.into_inner());
    let files = FILES.lock().unwrap_or_else(|broken| broken.into_inner());
    let path = files.first().map_or("", |f| &f.path);
    let report = format!("line {}: uncaught {name}: {message}{}", thrown.0, thrown.1);
    eprint!("{}", diagnostics::render(path, &files, &report));
    std::process::exit(1);
}

// --- Any, List and function values ---

#[no_mangle]
pub extern "C" fn nawa_rt_type(object: *const heap::Header) -> i64 {
    heap::type_of(object)
}

#[no_mangle]
pub extern "C" fn nawa_rt_unbox(object: *const heap::Header) -> u64 {
    heap::unbox(object)
}

#[no_mangle]
pub extern "C" fn nawa_rt_list() -> *mut heap::Header {
    heap::new_items(heap::LIST, vec![heap::Kind::Reference])
}

/// The bits of an item of a function value: its code, number or capture
#[no_mangle]
pub extern "C" fn nawa_rt_word(function: *const heap::Header, at: i64) -> u64 {
    heap::get(function, at as usize).bits
}

// --- The world outside ---

/// What "main" is given
#[no_mangle]
pub extern "C" fn nawa_rt_args() -> *mut heap::Header {
    let array = heap::new_items(heap::ARRAY, vec![heap::Kind::Reference]);
    // The words of the command are the host's, not a library's
    let words = if library::is_library() { usize::MAX } else { 1 };
    heap::pinned(array, || {
        for argument in std::env::args_os().skip(words) {
            let argument = owned(&*argument.to_string_lossy());
            heap::push(array, value(argument as u64, 1));
        }
    });
    array
}

/// Null when the input has ended
#[no_mangle]
pub extern "C" fn nawa_rt_read_line(line: i64) -> *mut heap::Header {
    // A question printed before this must be seen
    let _ = std::io::stdout().flush();
    let mut typed = String::new();
    let read = std::io::stdin().read_line(&mut typed);
    match or_fail(read.map_err(|e| format!("cannot read the input: {e}")), line) {
        0 => std::ptr::null_mut(),
        _ => {
            let typed = typed.strip_suffix('\n').unwrap_or(&typed);
            owned(typed.strip_suffix('\r').unwrap_or(typed))
        }
    }
}

/// Null when the file cannot be read
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_read_file(path: *const heap::Header) -> *mut heap::Header {
    let path = heap::read(path).to_string();
    system::read_text(&path).map_or(std::ptr::null_mut(), |text| owned(&*text))
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_write_file(
    path: *const heap::Header,
    text: *const heap::Header,
) -> u8 {
    let written = std::fs::write(&*heap::read(path).to_string(), heap::read(text).as_bytes());
    u8::from(written.is_ok())
}

unsafe fn path_of(path: *const heap::Header) -> String {
    heap::read(path).to_string()
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_append_file(
    path: *const heap::Header,
    text: *const heap::Header,
) -> u8 {
    let added = std::fs::OpenOptions::new().append(true).create(true).open(path_of(path))
        .and_then(|mut file| file.write_all(heap::read(text).as_bytes()));
    u8::from(added.is_ok())
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_file_exists(path: *const heap::Header) -> u8 {
    u8::from(std::path::Path::new(&path_of(path)).exists())
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_delete_file(path: *const heap::Header) -> u8 {
    u8::from(std::fs::remove_file(path_of(path)).is_ok())
}

/// Each byte as an Int; null when the file cannot be read
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_read_bytes(path: *const heap::Header) -> *mut heap::Header {
    let Some(bytes) = system::read_file(&path_of(path)) else {
        return std::ptr::null_mut();
    };
    let array = heap::new_items(heap::ARRAY, vec![heap::Kind::Int]);
    heap::pinned(array, || {
        for byte in bytes {
            heap::push(array, value(u64::from(byte), 1));
        }
    });
    array
}

/// False, with nothing written, when a value is not a byte
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_write_bytes(
    path: *const heap::Header,
    array: *const heap::Header,
) -> u8 {
    let mut bytes = Vec::new();
    for at in 0..heap::length(array) {
        let Ok(byte) = u8::try_from(heap::get(array, at).bits as i64) else {
            return 0;
        };
        bytes.push(byte);
    }
    u8::from(std::fs::write(path_of(path), bytes).is_ok())
}

/// [code, output, errors] of a program that has run; null when it cannot start
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_run(
    program: *const heap::Header,
    args: *const heap::Header,
    timeout: i64,
) -> *mut heap::Header {
    let args: Vec<String> = (0..heap::length(args))
        .map(|at| heap::read(heap::get(args, at).bits as *const heap::Header).to_string())
        .collect();
    // What was printed before this must come first
    let _ = std::io::stdout().flush();
    let Some((code, output, errors)) = system::run(&path_of(program), &args, timeout) else {
        return std::ptr::null_mut();
    };
    texts(vec![code.to_string(), output, errors])
}

fn texts(parts: Vec<String>) -> *mut heap::Header {
    let array = heap::new_items(heap::ARRAY, vec![heap::Kind::Reference]);
    heap::pinned(array, || {
        for part in parts {
            let part = owned(&*part);
            heap::push(array, value(part as u64, 1));
        }
    });
    array
}
