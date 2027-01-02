// The objects of a built program, and the collector: precise mark-and-sweep,
// and nothing moves (docs/M4.md). One thread.
//
// The roots are the "shadow stack": every function with references keeps them
// in a frame on its own stack, and links it to the caller's.
use crate::storage::Storage;
use crate::text::Text;
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::cell::RefCell;
use std::collections::HashMap;
use crate::decimal::Decimal;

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
const DECIMAL: u8 = 7;
pub const LIST: u8 = 8; // Items like an array's, each one "Any"

// The kinds that are an "ItemsObject"
fn holds(kind: u8) -> bool {
    (ARRAY..=BOXED).contains(&kind) || kind == LIST
}

#[repr(C)]
struct DecimalObject {
    header: Header,
    value: Decimal,
}

pub const ARRAY: u8 = 3;
pub const MAP: u8 = 4;
pub const TUPLE: u8 = 5;
const BOXED: u8 = 6; // A number, Bool or Char where "Any" goes
const HEAP: u8 = 0;
const PERMANENT: u8 = 1; // A text written in the program

#[repr(C)]
struct TextObject {
    header: Header,
    text: Text,
}

/// Arrays, maps, tuples and boxed values. How the values are laid out is up to
/// "Storage": two words each, or packed in an array of numbers
#[repr(C)]
struct ItemsObject {
    header: Header,
    codes: Vec<Kind>, // Array: the element's. Map: key, value. Tuple: each one's
    data: Storage,
    index: HashMap<Key, usize>, // Map: the place of each key's pair
}

#[derive(PartialEq, Eq, Hash)]
pub enum Key {
    Bits(u64),
    Text(String),
}

/// A value as the program hands it over
#[derive(Clone, Copy)]
pub struct Value {
    pub bits: u64,
    pub present: bool,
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
    // "==" looks into it: records, "Set of T" and rectangular arrays, which
    // are classes of the library
    fn by_value(&self) -> bool {
        self.record || self.name.starts_with("Set of ") || self.name.starts_with("Array with rank ")
    }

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

pub(crate) fn broken() -> ! {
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

/// What the frames from "frame" to the oldest keep
pub fn frames(mut frame: *const Frame, found: &mut Vec<*mut Header>) {
    while !frame.is_null() {
        unsafe {
            let slots = frame.add(1).cast::<*mut Header>();
            for i in 0..(*frame).count as usize {
                found.push(*slots.add(i));
            }
            frame = (*frame).previous;
        }
    }
}

// Below this nothing is collected. A compiler makes many short-lived objects
// while little stays alive; a lower limit made it collect again and again
const SMALLEST: usize = 8 << 20;

struct Heap {
    roots: *const *const Frame, // The program's pointer to the newest frame
    pinned: Vec<*mut Header>,   // Roots the runtime itself holds while working
    classes: Vec<Class>,        // By the compiler's numbers
    objects: Vec<*mut Header>,
    used: usize,      // Bytes
    threshold: usize, // Collect when "used" passes it
    allocations: u64, // Every object ever made in this heap
    stress: bool,     // Collect at every allocation, and keep what is freed
    collections: u64,
    peak: usize, // The most bytes in use when a collection started
}

thread_local! {
    static THE_HEAP: RefCell<Heap> = RefCell::new(Heap {
        roots: std::ptr::null(),
        pinned: Vec::new(),
        classes: Vec::new(),
        objects: Vec::new(),
        used: 0,
        threshold: SMALLEST,
        allocations: 0,
        stress: std::env::var_os("NAWA_GC_STRESS").is_some(),
        collections: 0,
        peak: 0,
    });
}

fn size(text: &str) -> usize {
    std::mem::size_of::<TextObject>() + 32 + text.len()
}

impl Heap {
    fn bytes(&self, object: *const Header) -> usize {
        unsafe {
            if (*object).kind == DECIMAL {
                std::mem::size_of::<DecimalObject>() + 16
            } else if (*object).kind == TEXT {
                size(&(*object.cast::<TextObject>()).text)
            } else if holds((*object).kind) {
                64 + (*object.cast::<ItemsObject>()).data.size()
            } else {
                let class = (*object.cast::<ObjectHeader>()).class as usize;
                16 + self.classes[class].slots() * 8
            }
        }
    }

    // Roots: what the runtime pinned, the frames of the shadow stack, and the
    // stacks of waiting tasks. Then mark from them and free what was not marked
    fn collect(&mut self) {
        self.collections += 1;
        self.peak = self.peak.max(self.used);
        let mut pending: Vec<*mut Header> = self.pinned.clone();
        let newest = if self.roots.is_null() { std::ptr::null() } else { unsafe { *self.roots } };
        frames(newest, &mut pending);
        crate::green::roots(&mut pending);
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
                } else if holds((*object).kind) {
                    let items = &*object.cast::<ItemsObject>();
                    // A packed array never holds references
                    if let Storage::Words(words) = &items.data {
                        for (i, pair) in words.chunks(2).enumerate() {
                            if items.code(i) == Kind::Reference && pair[1] != 0 {
                                pending.push(pair[0] as *mut Header);
                            }
                        }
                    }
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
        self.threshold = (used * 2).max(SMALLEST);
    }

    // With NAWA_GC_STRESS a freed object is only poisoned, so a later use shows
    unsafe fn free(&self, object: *mut Header, stress: bool) {
        let kind = (*object).kind;
        if stress {
            // Using it from now on is reported or plainly wrong, not left to luck
            (*object).dead = 1;
            if kind == OBJECT {
                let class = (*object.cast::<ObjectHeader>()).class as usize;
                std::ptr::write_bytes(slots(object), 0xAB, self.classes[class].slots());
            }
            if holds(kind) {
                let items = &mut *object.cast::<ItemsObject>();
                items.data = Storage::Words(Vec::new());
                items.index = HashMap::new();
            }
        } else if kind == DECIMAL {
            drop(Box::from_raw(object.cast::<DecimalObject>()));
        } else if kind == TEXT {
            drop(Box::from_raw(object.cast::<TextObject>()));
        } else if holds(kind) {
            drop(Box::from_raw(object.cast::<ItemsObject>()));
        } else {
            let class = (*object.cast::<ObjectHeader>()).class as usize;
            dealloc(object.cast(), layout(self.classes[class].slots()));
        }
    }

    // Called before an allocation, never after: the new object is not yet in any root
    // Before the new object exists, so it cannot be taken
    fn make_room(&mut self) {
        self.allocations += 1;
        if self.stress || self.used >= self.threshold || crate::meter::over() {
            self.collect();
            if crate::meter::over() {
                crate::check_memory();
            }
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

    fn new_items(&mut self, kind: u8, codes: Vec<Kind>) -> *mut Header {
        self.make_room();
        self.used += 64;
        let header = Header { kind, marked: 0, space: HEAP, dead: 0 };
        let object = ItemsObject { header, codes, data: Storage::Words(Vec::new()), index: HashMap::new() };
        let object = Box::into_raw(Box::new(object)).cast::<Header>();
        self.objects.push(object);
        object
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
            if (*object).kind == DECIMAL {
                return text.push_str(&decimal(object).to_string());
            }
            // A value may hold itself, so the depth is limited
            if depth >= 8 {
                return text.push_str("...");
            }
            if holds((*object).kind) {
                return self.write_items(items(object), depth, text);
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

    fn write_items(&self, items: &ItemsObject, depth: usize, text: &mut String) {
        let kind = items.header.kind;
        if kind == BOXED {
            return self.write_value(items.code(0), items.data.get(0).0, depth, text);
        }
        text.push(if kind == TUPLE { '(' } else { '[' });
        // A removed key of a map is marked as not there
        let removed = |i: usize| kind == MAP && !items.data.get(i - i % 2).1;
        let shown = (0..items.data.len()).filter(|i| !removed(*i));
        for (place, i) in shown.enumerate() {
            if place > 0 {
                // A map's values follow their keys
                text.push_str(if kind == MAP && i % 2 == 1 { ": " } else { ", " });
            }
            let (bits, present) = items.data.get(i);
            let code = if present { items.code(i) } else { Kind::Null };
            self.write_value(code, bits, depth + 1, text);
        }
        if kind == MAP && items.index.is_empty() {
            text.push(':');
        }
        text.push(if kind == TUPLE { ')' } else { ']' });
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

    /// "==": texts, decimals, collections and records are equal when what is
    /// in them is; other objects when they are the same one.
    ///
    /// The pairs still to compare are a list, not recursion, so nesting costs
    /// no stack. A value may hold itself: once many pairs were looked at, each
    /// is remembered and not looked at again. Everything must be equal for the
    /// answer to be true, so taking a pair that is already on the way as equal
    /// is sound. There is no "same object, so equal" shortcut for what may
    /// hold a NaN
    fn equals(&self, a: *const Header, b: *const Header) -> bool {
        // The common cases are answered at once: the list below is memory that
        // would be asked for and given back on every "==" of two texts
        if a.is_null() || b.is_null() {
            return a == b;
        }
        // SAFETY: both are objects of the heap, as below
        unsafe {
            if (*a).kind == TEXT {
                return a == b || (*b).kind == TEXT && read(a) == read(b);
            }
        }
        let mut pending = vec![(a, b)];
        let mut looked_at = 0usize;
        let mut seen = std::collections::HashSet::new();
        while let Some((a, b)) = pending.pop() {
            if a.is_null() || b.is_null() {
                if a == b {
                    continue;
                }
                return false;
            }
            looked_at += 1;
            if looked_at > UNREMEMBERED && !seen.insert((a, b)) {
                continue;
            }
            // SAFETY: both are objects of the heap
            unsafe {
                if (*a).kind != (*b).kind {
                    return false;
                }
                if (*a).kind == TEXT {
                    if a != b && read(a) != read(b) {
                        return false;
                    }
                } else if (*a).kind == DECIMAL {
                    if decimal(a) != decimal(b) {
                        return false;
                    }
                } else if holds((*a).kind) {
                    if !equal_items(items(a), items(b), &mut pending) {
                        return false;
                    }
                } else if (*a).kind != OBJECT {
                    if a != b {
                        return false;
                    }
                } else {
                    let number = class_of(a);
                    let class = &self.classes[number];
                    if number != class_of(b) || !class.by_value() {
                        if a != b {
                            return false;
                        }
                        continue;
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
                        if !equal_slot(
                            (field.kind, *left.add(value)),
                            (field.kind, *right.add(value)),
                            &mut pending,
                        ) {
                            return false;
                        }
                        at += field.slots();
                    }
                }
            }
        }
        true
    }
}

// Pairs looked at before each one is remembered: small values pay nothing
const UNREMEMBERED: usize = 64;

// One value against another. Two objects are compared later
fn equal_slot(
    (kind, x): (Kind, u64),
    (other, y): (Kind, u64),
    pending: &mut Vec<(*const Header, *const Header)>,
) -> bool {
    if kind == Kind::Reference && other == Kind::Reference {
        pending.push((x as *const Header, y as *const Header));
        return true;
    }
    kind == other && same_bits(kind, x, y)
}

// A value of a collection as its kind and bits: a boxed number is the number,
// and what is not there is null
unsafe fn plain(items: &ItemsObject, i: usize) -> (Kind, u64) {
    let (bits, present) = items.data.get(i);
    let kind = items.code(i);
    if !present || (kind == Kind::Reference && bits == 0) {
        return (Kind::Null, 0);
    }
    if kind == Kind::Reference && (*(bits as *const Header)).kind == BOXED {
        let inside = self::items(bits as *const Header);
        return (inside.code(0), inside.data.get(0).0);
    }
    (kind, bits)
}

// Arrays, lists and tuples item by item; maps by their keys, in any order
unsafe fn equal_items(
    x: &ItemsObject,
    y: &ItemsObject,
    pending: &mut Vec<(*const Header, *const Header)>,
) -> bool {
    if x.header.kind == MAP {
        return x.index.len() == y.index.len()
            && x.index.iter().all(|(key, &at)| {
                y.index.get(key).map_or(false, |&to| {
                    equal_slot(plain(x, 2 * at + 1), plain(y, 2 * to + 1), pending)
                })
            });
    }
    x.data.len() == y.data.len()
        && (0..x.data.len()).all(|i| equal_slot(plain(x, i), plain(y, i), pending))
}

// Only the low bytes of a slot are written for a Bool and a Char
fn same_bits(kind: Kind, x: u64, y: u64) -> bool {
    match kind {
        Kind::Float => f64::from_bits(x) == f64::from_bits(y),
        Kind::Bool => x as u8 == y as u8,
        Kind::Char => x as u32 == y as u32,
        _ => x == y,
    }
}

impl ItemsObject {
    fn code(&self, i: usize) -> Kind {
        match self.header.kind {
            MAP => self.codes[i % 2],
            TUPLE => self.codes[i],
            _ => self.codes[0],
        }
    }

    fn value(&self, i: usize) -> Value {
        let (bits, present) = self.data.get(i);
        Value { bits, present }
    }

    fn key(&self, value: Value) -> Key {
        if self.codes[0] == Kind::Reference {
            Key::Text(unsafe { read(value.bits as *const Header) }.to_string())
        } else {
            Key::Bits(value.bits)
        }
    }
}

unsafe fn items<'a>(object: *const Header) -> &'a ItemsObject {
    if object.is_null() || !holds((*object).kind) || (*object).dead != 0 {
        broken();
    }
    &*object.cast::<ItemsObject>()
}

// The same, to change it
unsafe fn items_mut<'a>(object: *mut Header) -> &'a mut ItemsObject {
    items(object);
    &mut *object.cast::<ItemsObject>()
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
pub fn collect_now() {
    THE_HEAP.with(|heap| heap.borrow_mut().collect())
}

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

/// Two objects are the same when they are one. A text, a decimal or a boxed
/// number has no identity of its own: it is compared by value, as the VM does
pub fn same(a: *const Header, b: *const Header) -> bool {
    if a.is_null() || b.is_null() {
        return a == b;
    }
    // SAFETY: both are objects of the heap
    let by_value = unsafe { matches!((*a).kind, TEXT | DECIMAL | BOXED) };
    if by_value { equals(a, b) } else { a == b }
}

pub fn equals(a: *const Header, b: *const Header) -> bool {
    THE_HEAP.with(|heap| heap.borrow().equals(a, b))
}

fn new_decimal_in(value: Decimal, space: u8) -> *mut Header {
    THE_HEAP.with(|heap| {
        let mut heap = heap.borrow_mut();
        if space == HEAP {
            heap.make_room();
            heap.used += std::mem::size_of::<DecimalObject>() + 16;
        }
        let header = Header { kind: DECIMAL, marked: 0, space, dead: 0 };
        let object = Box::into_raw(Box::new(DecimalObject { header, value })).cast::<Header>();
        if space == HEAP {
            heap.objects.push(object);
        }
        object
    })
}

pub fn new_decimal(value: Decimal) -> *mut Header {
    new_decimal_in(value, HEAP)
}

/// A Decimal written in the program
pub fn constant_decimal(value: Decimal) -> *mut Header {
    new_decimal_in(value, PERMANENT)
}

pub fn decimal(object: *const Header) -> Decimal {
    unsafe {
        if object.is_null() || (*object).kind != DECIMAL || (*object).dead != 0 {
            broken();
        }
        (*object.cast::<DecimalObject>()).value
    }
}

/// An empty array, map, tuple or boxed value
pub fn new_items(kind: u8, codes: Vec<Kind>) -> *mut Header {
    THE_HEAP.with(|heap| heap.borrow_mut().new_items(kind, codes))
}

/// An empty array; "width" is the bytes of a packed item, or 0
pub fn new_array(code: Kind, width: u32, widening: u32) -> *mut Header {
    let object = new_items(ARRAY, vec![code]);
    unsafe { items_mut(object).data = Storage::of_layout(width, widening) };
    object
}

pub fn boxed(code: Kind, bits: u64) -> *mut Header {
    let object = new_items(BOXED, vec![code]);
    unsafe { items_mut(object).data = Storage::Words(vec![bits, 1]) };
    object
}

/// Keeps "object" alive while the runtime makes other things
pub fn pinned<T>(object: *mut Header, work: impl FnOnce() -> T) -> T {
    THE_HEAP.with(|heap| heap.borrow_mut().pinned.push(object));
    let done = work();
    THE_HEAP.with(|heap| heap.borrow_mut().pinned.pop());
    done
}

// "object" just took "bytes" more. Past the limit this collects at once, and
// "object" may be a new one that no root holds yet: it is pinned meanwhile.
// Null: nothing to keep
fn grown(object: *mut Header, bytes: usize) {
    THE_HEAP.with(|heap| heap.borrow_mut().used += bytes);
    if crate::meter::over() {
        pinned(object, collect_now);
        crate::check_memory();
    }
}

// The functions below are safe to call with an array, map or tuple of the
// program: they check what they are given.

pub fn length(object: *const Header) -> usize {
    let items = unsafe { items(object) };
    if items.header.kind == MAP {
        return items.index.len();
    }
    items.data.len()
}

pub fn push(array: *mut Header, value: Value) {
    let items = unsafe { items_mut(array) };
    items.data.push(value.bits, value.present);
    let width = items.data.width();
    grown(array, width);
}

/// A tuple's next item, of its own type
pub fn extend_tuple(tuple: *mut Header, code: Kind, value: Value) {
    unsafe { items_mut(tuple) }.codes.push(code);
    push(tuple, value);
}

pub fn get(object: *const Header, at: usize) -> Value {
    unsafe { items(object) }.value(at)
}

pub fn set(object: *mut Header, at: usize, value: Value) {
    let items = unsafe { items_mut(object) };
    items.data.set(at, value.bits, value.present);
}

pub fn remove_at(array: *mut Header, at: usize) -> Value {
    let items = unsafe { items_mut(array) };
    let value = items.value(at);
    items.data.remove(at);
    value
}

pub fn contains(array: *const Header, wanted: Value) -> bool {
    let items = unsafe { items(array) };
    let code = items.codes.first().copied().unwrap_or(Kind::Null);
    (0..items.data.len()).any(|i| {
        let item = items.value(i);
        item.present == wanted.present
            && (!item.present
                || if code == Kind::Reference {
                    equals(item.bits as *const Header, wanted.bits as *const Header)
                } else {
                    same_bits(code, item.bits, wanted.bits)
                })
    })
}

pub fn sort(array: *mut Header) {
    let items = unsafe { items_mut(array) };
    let code = items.codes[0];
    let mut pairs: Vec<[u64; 2]> = (0..items.data.len())
        .map(|at| {
            let (bits, present) = items.data.get(at);
            [bits, u64::from(present)]
        })
        .collect();
    pairs.sort_by(|a, b| {
        let (x, y) = (a[0], b[0]);
        match code {
            Kind::Int => (x as i64).cmp(&(y as i64)),
            Kind::Float => f64::from_bits(x).total_cmp(&f64::from_bits(y)),
            Kind::Char => (x as u32).cmp(&(y as u32)),
            Kind::Reference => unsafe {
                // Texts or Decimals
                let (x, y) = (x as *const Header, y as *const Header);
                if (*x).kind == DECIMAL {
                    decimal(x).cmp(&decimal(y))
                } else {
                    read(x).cmp(read(y))
                }
            },
            _ => x.cmp(&y),
        }
    });
    for (at, pair) in pairs.into_iter().enumerate() {
        items.data.set(at, pair[0], pair[1] != 0);
    }
}

/// A new array or map with the same codes and these words
fn with_data(kind: u8, codes: Vec<Kind>, data: Storage) -> *mut Header {
    grown(std::ptr::null_mut(), data.size());
    let made = new_items(kind, codes);
    unsafe { items_mut(made).data = data };
    made
}

/// The elements from "start" up to "end". "array" must be in the roots
pub fn part(array: *const Header, start: usize, end: usize) -> *mut Header {
    let items = unsafe { items(array) };
    with_data(items.header.kind, items.codes.clone(), items.data.part(start, end))
}

/// The keys (0) or values (1) of a map, which must be in the roots
pub fn map_items(map: *const Header, which: usize) -> *mut Header {
    let items = unsafe { items(map) };
    let data = items.data.words().chunks(4)
        .filter(|p| p[1] != 0)
        .flat_map(|p| [p[which * 2], p[which * 2 + 1]])
        .collect();
    with_data(ARRAY, vec![items.codes[which]], Storage::Words(data))
}

fn place(map: *const Header, key: u64) -> Option<usize> {
    let items = unsafe { items(map) };
    items.index.get(&items.key(Value { bits: key, present: true })).copied()
}

pub fn map_get(map: *const Header, key: u64) -> Value {
    match place(map, key) {
        Some(at) => get(map, at * 2 + 1),
        None => Value { bits: 0, present: false },
    }
}

pub fn map_has(map: *const Header, key: u64) -> bool {
    place(map, key).is_some()
}

pub fn map_set(map: *mut Header, key: u64, value: Value) {
    match place(map, key) {
        Some(at) => set(map, at * 2 + 1, value),
        None => {
            let items = unsafe { items_mut(map) };
            let wanted = items.key(Value { bits: key, present: true });
            let next = items.data.words().len() / 4;
            items.index.insert(wanted, next);
            items.data.words_mut().extend([key, 1, value.bits, u64::from(value.present)]);
            grown(map, 64);
        }
    }
}

/// Keeps the other keys in the order they were added
pub fn map_remove(map: *mut Header, key: u64) -> bool {
    let items = unsafe { items_mut(map) };
    let wanted = items.key(Value { bits: key, present: true });
    let Some(at) = items.index.remove(&wanted) else {
        return false;
    };
    // A removed pair stays as a hole: its key is not "present"
    items.data.words_mut()[at * 4..at * 4 + 4].fill(0);
    // Not more holes than pairs
    if items.data.words().len() / 4 > 2 * items.index.len() {
        close_holes(items);
    }
    true
}

fn close_holes(items: &mut ItemsObject) {
    let data = std::mem::take(items.data.words_mut());
    let kept: Vec<u64> = data.chunks(4).filter(|p| p[1] != 0).flatten().copied().collect();
    *items.data.words_mut() = kept;
    let keys: Vec<Key> = (0..items.data.words().len() / 4)
        .map(|at| items.key(Value { bits: items.data.words()[at * 4], present: true }))
        .collect();
    items.index = keys.into_iter().enumerate().map(|(at, key)| (key, at)).collect();
}

/// For NAWA_GC_STATS: collections done, and objects not yet freed
pub fn allocations() -> u64 {
    THE_HEAP.with(|heap| heap.borrow().allocations)
}

pub fn statistics() -> (u64, usize, usize) {
    THE_HEAP.with(|heap| {
        let heap = heap.borrow();
        (heap.collections, heap.objects.len(), heap.peak.max(heap.used) / 1024)
    })
}

/// What "is" asks about: the class of an object, or one of the numbers below
pub fn type_of(object: *const Header) -> i64 {
    if object.is_null() {
        return -1;
    }
    unsafe {
        if (*object).dead != 0 {
            broken();
        }
        match (*object).kind {
            OBJECT => class_of(object) as i64,
            TEXT => -10,
            DECIMAL => -11,
            LIST => -12,
            BOXED => -(20 + items(object).codes[0] as i64),
            _ => -2,
        }
    }
}

/// The bits of a number, Bool or Char that was put into "Any"
pub fn unbox(object: *const Header) -> u64 {
    let items = unsafe { items(object) };
    if items.header.kind != BOXED {
        broken();
    }
    items.data.get(0).0
}

/// The first field of an Error
pub fn message(error: *const Header) -> (String, String) {
    THE_HEAP.with(|heap| {
        let heap = heap.borrow();
        unsafe {
            let class = &heap.classes[class_of(error)];
            let mut text = String::new();
            heap.write_value(Kind::Reference, *slots(error as *mut Header), 0, &mut text);
            (class.name.clone(), text)
        }
    })
}
