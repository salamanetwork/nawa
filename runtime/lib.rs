// The part of Nawa that goes inside every program "nawa build" makes. No
// outside crates: build.rs compiles it with rustc into a static library.
use std::io::Write;

/// Called before anything the program does
#[no_mangle]
pub extern "C" fn nawa_rt_start() {}

/// Called when the program ends well: what was printed must be out
#[no_mangle]
pub extern "C" fn nawa_rt_finish() {
    let _ = std::io::stdout().flush();
}
