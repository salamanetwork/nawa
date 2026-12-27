// The objects of a built program, and the collector: precise mark-and-sweep,
// and nothing moves (docs/M4.md). One thread.
//
// The roots are the "shadow stack": every function with references keeps them
// in a frame on its own stack, and links it to the caller's.
use crate::text::Text;
use std::alloc::{alloc_zeroed, dealloc, Layout};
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
const OBJECT: u8 = 2; // Of a class or a record
const HEAP: u8 = 0;
const PERMANENT: u8 = 1; // A text written in the program

#[repr(C)]
struct TextObject {
    header: Header,
    text: Text,
}

/// Its "slots" of 8 bytes each follow it, all zero at first
#[repr(C)]
pub struct ObjectHeader {
    header: Header,
    pub class: u32,
}

/// What a slot of an object, or a side of "assert a == b", holds
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Int,
    Unsigned,
    Float,
    Bool,
    Char,
    Reference, // A text or an object, or null
    Null,
}

impl Kind {
    pub fn of(code: u32) -> Kind {
        use Kind::*;
        [Int, Unsigned, Float, Bool, Char, Reference, Null].get(code as usize).copied().unwrap_or(Null)
    }
}

pub struct Field {
    pub name: String,
    pub kind: Kind,
    pub optional: bool, // A value that may be null, in two slots: a flag first
}

impl Field {
    pub fn slots(&self) -> usize {
        if self.optional && self.kind != Kind::Reference { 2 } else { 1 }
    }
}

#[derive(Default)]
pub struct Class {
    pub name: String,
    pub record: bool,
    pub fields: Vec<Field>,
}

impl Class {
    fn slots(&self) -> usize {
        self.fields.iter().map(Field::slots).sum()
    }

    // Where the references are
    fn references(&self) -> impl Iterator<Item = usize> + '_ {
        let mut at = 0;
        self.fields.iter().filter_map(move |f| {
            let here = at;
            at += f.slots();
            (f.kind == Kind::Reference).then_some(here)
        })
    }
}

fn layout(slots: usize) -> Layout {
    Layout::from_size_align(std::mem::size_of::<ObjectHeader>() + slots * 8, 8)
        .unwrap_or_else(|_| broken())
}

fn broken() -> ! {
    eprintln!("internal error: dead object");
    std::process::exit(70);
}

/// The slots of an object
///
/// # Safety
/// "object" is one of a class
pub unsafe fn slots(object: *const Header) -> *mut u64 {
    object.cast::<ObjectHeader>().add(1).cast::<u64>().cast_mut()
}

#[repr(C)]
pub struct Frame {
    previous: *const Frame,
    count: u64,
    // "count" references follow, each null or an object
}

struct Heap {
    roots: *const *const Frame, // The program's pointer to the newest frame
    classes: Vec<Class>,        // By the compiler's numbers
    objects: Vec<*mut Header>,
    used: usize,      // Bytes
    threshold: usize, // Collect when "used" passes it
    stress: bool,     // Collect at every allocation, and keep what is freed
    collections: u64,
}

thread_local! {
    static THE_HEAP: RefCell<Heap> = RefCell::new(Heap {
        roots: std::ptr::null(),
        classes: Vec::new(),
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
    fn bytes(&self, object: *const Header) -> usize {
        unsafe {
            if (*object).kind == TEXT {
                size(&(*object.cast::<TextObject>()).text)
            } else {
                let class = (*object.cast::<ObjectHeader>()).class as usize;
                16 + self.classes[class].slots() * 8
            }
        }
    }

    fn collect(&mut self) {
        self.collections += 1;
        let mut pending: Vec<*mut Header> = Vec::new();
        let mut frame = if self.roots.is_null() { std::ptr::null() } else { unsafe { *self.roots } };
        while !frame.is_null() {
            unsafe {
                let slots = frame.add(1).cast::<*mut Header>();
                for i in 0..(*frame).count as usize {
                    pending.push(*slots.add(i));
                }
                frame = (*frame).previous;
            }
        }
        // Mark: everything reachable from the roots (cycles are fine)
        while let Some(object) = pending.pop() {
            if object.is_null() {
                continue;
            }
            unsafe {
                if (*object).dead != 0 {
                    broken(); // A root was missing at an earlier collection
                }
                if (*object).space == PERMANENT || std::mem::replace(&mut (*object).marked, 1) != 0 {
                    continue;
                }
                if (*object).kind == OBJECT {
                    let class = (*object.cast::<ObjectHeader>()).class as usize;
                    let slots = slots(object);
                    pending.extend(self.classes[class].references().map(|i| *slots.add(i) as *mut Header));
                }
            }
        }
        // Sweep: free the rest
        let (mut used, stress) = (0, self.stress);
        let mut objects = std::mem::take(&mut self.objects);
        objects.retain(|&object| unsafe {
            if std::mem::replace(&mut (*object).marked, 0) != 0 {
                used += self.bytes(object);
                return true;
            }
            self.free(object, stress);
            false
        });
        self.objects = objects;
        self.used = used;
        self.threshold = (used * 2).max(1 << 20);
    }

    unsafe fn free(&self, object: *mut Header, stress: bool) {
        let kind = (*object).kind;
        if stress {
            // Using it from now on is reported or plainly wrong, not left to luck
            (*object).dead = 1;
            if kind == OBJECT {
                let class = (*object.cast::<ObjectHeader>()).class as usize;
                std::ptr::write_bytes(slots(object), 0xAB, self.classes[class].slots());
            }
        } else if kind == TEXT {
            drop(Box::from_raw(object.cast::<TextObject>()));
        } else {
            let class = (*object.cast::<ObjectHeader>()).class as usize;
            dealloc(object.cast(), layout(self.classes[class].slots()));
        }
    }

    // Before the new object exists, so it cannot be taken
    fn make_room(&mut self) {
        if self.stress || self.used >= self.threshold {
            self.collect();
        }
    }

    fn new_text(&mut self, text: Text, space: u8) -> *mut Header {
        if space == HEAP {
            self.make_room();
            self.used += size(&text);
        }
        let header = Header { kind: TEXT, marked: 0, space, dead: 0 };
        let object = Box::into_raw(Box::new(TextObject { header, text })).cast::<Header>();
        if space == HEAP {
            self.objects.push(object);
        }
        object
    }

    fn new_object(&mut self, class: usize) -> *mut Header {
        self.make_room();
        let count = self.classes[class].slots();
        self.used += 16 + count * 8;
        let object = unsafe { alloc_zeroed(layout(count)) }.cast::<ObjectHeader>();
        if object.is_null() {
            eprintln!("out of memory");
            std::process::exit(70);
        }
        unsafe {
            (*object).header = Header { kind: OBJECT, marked: 0, space: HEAP, dead: 0 };
            (*object).class = class as u32;
        }
        self.objects.push(object.cast());
        object.cast()
    }

    /// The text of a value, as the VM's "show" writes it
    fn write(&self, object: *const Header, depth: usize, text: &mut String) {
        if object.is_null() {
            return text.push_str("null");
        }
        unsafe {
            if (*object).kind == TEXT {
                return text.push_str(read(object));
            }
            // A value may hold itself, so the depth is limited
            if depth >= 8 {
                return text.push_str("...");
            }
            let class = &self.classes[class_of(object)];
            if !class.record {
                return text.push_str("<object>");
            }
            text.push_str(&class.name);
            text.push('(');
            let slots = slots(object);
            let mut at = 0;
            for (i, field) in class.fields.iter().enumerate() {
                if i > 0 {
                    text.push_str(", ");
                }
                text.push_str(&field.name);
                text.push_str(": ");
                let (mut kind, mut value) = (field.kind, at);
                if field.slots() == 2 {
                    value += 1;
                    if *slots.add(at) as u8 == 0 {
                        kind = Kind::Null;
                    }
                }
                self.write_value(kind, *slots.add(value), depth + 1, text);
                at += field.slots();
            }
            text.push(')');
        }
    }

    fn write_value(&self, kind: Kind, bits: u64, depth: usize, text: &mut String) {
        use std::fmt::Write;
        let _ = match kind {
            Kind::Int => write!(text, "{}", bits as i64),
            Kind::Unsigned => write!(text, "{bits}"),
            Kind::Float => write!(text, "{:?}", f64::from_bits(bits)),
            Kind::Bool => write!(text, "{}", bits as u8 != 0),
            Kind::Char => write!(text, "{}", char::from_u32(bits as u32).unwrap_or('\u{FFFD}')),
            Kind::Reference => {
                self.write(bits as *const Header, depth, text);
                Ok(())
            }
            Kind::Null => write!(text, "null"),
        };
    }

    /// "==": texts and records are equal when what is in them is, other
    /// objects when they are the same one
    fn equals(&self, a: *const Header, b: *const Header) -> bool {
        let mut pending = vec![(a, b)];
        while let Some((a, b)) = pending.pop() {
            if a == b {
                continue;
            }
            if a.is_null() || b.is_null() {
                return false;
            }
            unsafe {
                if (*a).kind == TEXT {
                    if read(a) != read(b) {
                        return false;
                    }
                    continue;
                }
                let number = class_of(a);
                let class = &self.classes[number];
                if number != class_of(b) || !class.record {
                    return false;
                }
                let (left, right) = (slots(a), slots(b));
                let mut at = 0;
                for field in &class.fields {
                    let mut value = at;
                    if field.slots() == 2 {
                        let (x, y) = (*left.add(at) as u8, *right.add(at) as u8);
                        if x != y {
                            return false;
                        }
                        value += 1;
                    }
                    let (x, y) = (*left.add(value), *right.add(value));
                    let same = match field.kind {
                        Kind::Reference => {
                            pending.push((x as *const Header, y as *const Header));
                            true
                        }
                        Kind::Float => f64::from_bits(x) == f64::from_bits(y),
                        // Only the low bytes of a slot are written for these
                        Kind::Bool => x as u8 == y as u8,
                        Kind::Char => x as u32 == y as u32,
                        _ => x == y,
                    };
                    if !same {
                        return false;
                    }
                    at += field.slots();
                }
            }
        }
        true
    }
}

unsafe fn class_of(object: *const Header) -> usize {
    if (*object).kind != OBJECT || (*object).dead != 0 {
        broken();
    }
    (*object.cast::<ObjectHeader>()).class as usize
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
        broken();
    }
    &(*object.cast::<TextObject>()).text
}

/// Describes class "number", before the program runs
pub fn class(number: usize, name: String, record: bool) {
    THE_HEAP.with(|heap| {
        let classes = &mut heap.borrow_mut().classes;
        if classes.len() <= number {
            classes.resize_with(number + 1, Class::default);
        }
        classes[number] = Class { name, record, fields: Vec::new() };
    })
}

/// Adds the next field of class "number"
pub fn field(number: usize, field: Field) {
    THE_HEAP.with(|heap| heap.borrow_mut().classes[number].fields.push(field))
}

/// A new object of class "number", all zero
pub fn object(number: usize) -> *mut Header {
    THE_HEAP.with(|heap| heap.borrow_mut().new_object(number))
}

/// The text of a value of this kind, "bits" being what a slot would hold
pub fn show(kind: Kind, bits: u64) -> String {
    THE_HEAP.with(|heap| {
        let mut text = String::new();
        heap.borrow().write_value(kind, bits, 0, &mut text);
        text
    })
}

pub fn equals(a: *const Header, b: *const Header) -> bool {
    THE_HEAP.with(|heap| heap.borrow().equals(a, b))
}

/// For NAWA_GC_STATS: collections done, and objects not yet freed
pub fn statistics() -> (u64, usize) {
    THE_HEAP.with(|heap| {
        let heap = heap.borrow();
        (heap.collections, heap.objects.len())
    })
}
