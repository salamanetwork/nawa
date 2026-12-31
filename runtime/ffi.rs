// What Nawa.FFI cannot write itself: moving the bytes of a String to and from
// native memory, checked. Whether a range may be read is native.rs's business
use crate::{fail, heap, native};

// An address and a number of bytes that NAWA code gave: never 0, never negative
fn range(address: i64, bytes: i64, line: i64) -> (usize, usize) {
    let (Ok(start), Ok(bytes)) = (usize::try_from(address), usize::try_from(bytes)) else {
        fail(line, "not an address or not a length");
    };
    native::readable(start, bytes, line);
    (start, bytes)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_utf8_length(text: *const heap::Header) -> i64 {
    heap::read(text).len() as i64
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_utf16_length(text: *const heap::Header) -> i64 {
    heap::read(text).encode_utf16().count() as i64
}

// The caller allocated room for exactly these bytes
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_write_utf8(text: *const heap::Header, address: i64) {
    let text = heap::read(text);
    std::ptr::copy_nonoverlapping(text.as_ptr(), address as usize as *mut u8, text.len());
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_write_utf16(text: *const heap::Header, address: i64) {
    let mut to = address as usize as *mut u16;
    for unit in heap::read(text).encode_utf16() {
        to.write_unaligned(unit);
        to = to.add(1);
    }
}

/// Null when the bytes are not UTF-8
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_read_utf8(address: i64, length: i64, line: i64) -> *mut heap::Header {
    let (start, length) = range(address, length, line);
    if length == 0 {
        return heap::text(String::new().into());
    }
    let bytes = std::slice::from_raw_parts(start as *const u8, length);
    match std::str::from_utf8(bytes) {
        Ok(found) => heap::text(found.to_string().into()),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Null when a surrogate stands alone
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_read_utf16(address: i64, units: i64, line: i64) -> *mut heap::Header {
    let Some(bytes) = units.checked_mul(2) else {
        fail(line, "this text is too long");
    };
    let (start, _) = range(address, bytes, line);
    // C need not align them
    let all = (0..units as usize).map(|i| (start as *const u16).add(i).read_unaligned());
    let mut found = String::new();
    for one in char::decode_utf16(all) {
        let Ok(c) = one else { return std::ptr::null_mut() };
        found.push(c);
    }
    heap::text(found.into())
}

// Looks for a unit of zeros among the first "limit" ones, never past the end
// of memory NAWA knows. -1 when there is none within the limit
unsafe fn find_zero(address: i64, limit: i64, width: usize, line: i64) -> i64 {
    let (Ok(start), Ok(limit)) = (usize::try_from(address), usize::try_from(limit)) else {
        fail(line, "not an address or not a length");
    };
    // How many units may be looked at before memory NAWA knows ends or begins
    let room = match native::known(start) {
        native::Known::Live(at, size) => (at + size - start) / width,
        // Refused, with the words of "readable"
        native::Known::Owned(..) | native::Known::Freed(_) => {
            native::readable(start, width, line);
            0
        }
        native::Known::Unknown => (native::next_known(start) - start) / width,
    };
    for i in 0..limit.min(room) {
        let at = start + i * width;
        let zero = match width {
            1 => (at as *const u8).read() == 0,
            _ => (at as *const u16).read_unaligned() == 0,
        };
        if zero {
            return i as i64;
        }
    }
    if room < limit {
        fail(line, "a C string without a terminator runs past the end of its memory");
    }
    -1
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_find_zero8(address: i64, limit: i64, line: i64) -> i64 {
    find_zero(address, limit, 1, line)
}

#[no_mangle]
pub unsafe extern "C" fn nawa_rt_ffi_find_zero16(address: i64, limit: i64, line: i64) -> i64 {
    find_zero(address, limit, 2, line)
}
