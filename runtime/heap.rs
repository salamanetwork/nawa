// The objects of a built program, and the collector: precise mark-and-sweep,
// and nothing moves (docs/M4.md). One thread.
//
// The roots are the "shadow stack": every function with references keeps them
// in a frame on its own stack, and links it to the caller's.
use crate::text::Text;
use std::cell::RefCell;

/// The start of every object
#[repr(C)]
pub struct Header {
    pub kind: u8,
    marked: u8,
    space: u8, // Where it lives; an arena will be one more
    dead: u8,  // Only with NAWA_GC_STRESS: it was freed
}

const TEXT: u8 = 1;
const HEAP: u8 = 0;
const PERMANENT: u8 = 1; // A text written in the program

#[repr(C)]
struct TextObject {
    header: Header,
    text: Text,
}

#[repr(C)]
pub struct Frame {
    previous: *const Frame,
    count: u64,
    // "count" references follow, each null or an object
}

struct Heap {
    roots: *const *const Frame, // The program's pointer to the newest frame
    objects: Vec<*mut Header>,
    used: usize,      // Bytes
    threshold: usize, // Collect when "used" passes it
    stress: bool,     // Collect at every allocation, and keep what is freed
    collections: u64,
}

thread_local! {
    static THE_HEAP: RefCell<Heap> = RefCell::new(Heap {
        roots: std::ptr::null(),
        objects: Vec::new(),
        used: 0,
        threshold: 1 << 20,
        stress: std::env::var_os("NAWA_GC_STRESS").is_some(),
        collections: 0,
    });
}

fn size(text: &str) -> usize {
    std::mem::size_of::<TextObject>() + 32 + text.len()
}

impl Heap {
    fn collect(&mut self) {
        self.collections += 1;
        let mut frame = if self.roots.is_null() { std::ptr::null() } else { unsafe { *self.roots } };
        while !frame.is_null() {
            unsafe {
                let slots = frame.add(1).cast::<*mut Header>();
                for i in 0..(*frame).count as usize {
                    let object = *slots.add(i);
                    if !object.is_null() {
                        (*object).marked = 1;
                    }
                }
                frame = (*frame).previous;
            }
        }
        let (mut used, stress) = (0, self.stress);
        self.objects.retain(|&object| unsafe {
            if std::mem::replace(&mut (*object).marked, 0) != 0 {
                used += size(&(*object.cast::<TextObject>()).text);
                return true;
            }
            if stress {
                // Using it from now on is reported, not left to luck
                (*object).dead = 1;
            } else {
                drop(Box::from_raw(object.cast::<TextObject>()));
            }
            false
        });
        self.used = used;
        self.threshold = (used * 2).max(1 << 20);
    }

    fn new_text(&mut self, text: Text, space: u8) -> *mut Header {
        if space == HEAP {
            // Before the new object exists, so it cannot be taken
            if self.stress || self.used >= self.threshold {
                self.collect();
            }
            self.used += size(&text);
        }
        let header = Header { kind: TEXT, marked: 0, space, dead: 0 };
        let object = Box::into_raw(Box::new(TextObject { header, text })).cast::<Header>();
        if space == HEAP {
            self.objects.push(object);
        }
        object
    }
}

pub fn set_roots(roots: *const *const Frame) {
    THE_HEAP.with(|heap| heap.borrow_mut().roots = roots);
}

/// A new text. What it is made of must be in the roots or be a Rust value
pub fn text(text: Text) -> *mut Header {
    THE_HEAP.with(|heap| heap.borrow_mut().new_text(text, HEAP))
}

/// A text that is never collected
pub fn constant(text: Text) -> *mut Header {
    THE_HEAP.with(|heap| heap.borrow_mut().new_text(text, PERMANENT))
}

/// The text inside an object
///
/// # Safety
/// "object" was made by "text" or "constant"
pub unsafe fn read<'a>(object: *const Header) -> &'a Text {
    if object.is_null() || (*object).kind != TEXT || (*object).dead != 0 {
        eprintln!("internal error: dead object");
        std::process::exit(70);
    }
    &(*object.cast::<TextObject>()).text
}

/// For NAWA_GC_STATS: collections done, and objects not yet freed
pub fn statistics() -> (u64, usize) {
    THE_HEAP.with(|heap| {
        let heap = heap.borrow();
        (heap.collections, heap.objects.len())
    })
}
