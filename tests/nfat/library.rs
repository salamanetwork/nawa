//! A Rust library behind `extern "C"`: `repr(C)` types and an opaque handle.
//! A panic never crosses: it is caught and reported as a status.
use std::panic::{catch_unwind, AssertUnwindSafe};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

const _: () = assert!(std::mem::size_of::<Point>() == 8 && std::mem::align_of::<Point>() == 4);

pub struct Names(Vec<String>);

#[no_mangle]
pub extern "C" fn nfat_rs_point_add(a: Point, b: Point) -> Point {
    Point { x: a.x.wrapping_add(b.x), y: a.y.wrapping_add(b.y) }
}

#[no_mangle]
pub extern "C" fn nfat_rs_names_new() -> *mut Names {
    Box::into_raw(Box::new(Names(Vec::new())))
}

/// 0 when done, 1 when the bytes are not UTF-8 or something failed
///
/// # Safety
/// `names` comes from `nfat_rs_names_new`; `data` holds `length` bytes
#[no_mangle]
pub unsafe extern "C" fn nfat_rs_names_add(names: *mut Names, data: *const u8, length: usize) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = std::slice::from_raw_parts(data, length);
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                (*names).0.push(text.to_string());
                0
            }
            Err(_) => 1,
        }
    }))
    .unwrap_or(1)
}

/// # Safety
/// `names` comes from `nfat_rs_names_new`
#[no_mangle]
pub unsafe extern "C" fn nfat_rs_names_count(names: *const Names) -> usize {
    (*names).0.len()
}

/// # Safety
/// `names` comes from `nfat_rs_names_new` and is not used again
#[no_mangle]
pub unsafe extern "C" fn nfat_rs_names_free(names: *mut Names) {
    if !names.is_null() {
        drop(Box::from_raw(names));
    }
}
