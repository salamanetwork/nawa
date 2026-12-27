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
use std::sync::Mutex;

// The program's files, the main one first
static FILES: Mutex<Vec<SourceFile>> = Mutex::new(Vec::new());

// The compiler passes text as a place and a length, always valid UTF-8
unsafe fn text<'a>(at: *const u8, length: usize) -> &'a str {
    std::str::from_utf8_unchecked(std::slice::from_raw_parts(at, length))
}

// Reports the error as "nawa file.nw" does, and ends the program
fn fail(line: i64, message: &str) -> ! {
    let _ = std::io::stdout().flush();
    let files = FILES.lock().unwrap_or_else(|broken| broken.into_inner());
    let path = files.first().map_or("", |f| &f.path);
    eprint!("{}", diagnostics::render(path, &files, &format!("line {line}: {message}")));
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

/// Called when the program ends well: what was printed must be out
#[no_mangle]
pub extern "C" fn nawa_rt_finish() {
    let _ = std::io::stdout().flush();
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
pub unsafe extern "C" fn nawa_rt_print_str(at: *const u8, length: usize, line: i64) {
    print(text(at, length), line)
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
