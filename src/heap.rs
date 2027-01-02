// Objects live here and are referred to by handles. Mark-and-sweep GC.
use crate::bytecode::Value;

// Arrays live in the same heap as objects, so the GC handles both
pub const ARRAY: usize = usize::MAX;
pub const LIST: usize = usize::MAX - 1;
pub const CLOSURE: usize = usize::MAX - 3; // Function index, then captures
pub const TUPLE: usize = usize::MAX - 4;
pub const MAP: usize = usize::MAX - 2; // Holds key, value, key, value, ...

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Int(i64),
    Float(u64), // The bits, -0.0 written as 0.0; a NaN is never a key
    Str(crate::text::Text),
    Char(char),
    Bool(bool),
}

fn key_of(value: &Value) -> Result<Key, String> {
    match value {
        Value::Int(v) => Ok(Key::Int(*v)),
        Value::Float(v) if v.is_nan() => Err("NaN cannot be a Map key".into()),
        Value::Float(v) => Ok(Key::Float(if *v == 0.0 { 0 } else { v.to_bits() })),
        Value::Str(v) => Ok(Key::Str(v.clone())),
        Value::Char(v) => Ok(Key::Char(*v)),
        Value::Bool(v) => Ok(Key::Bool(*v)),
        _ => Err("internal error: not a Map key".into()),
    }
}

// What a class looks like when it is printed or compared
#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub name: String,
    pub fields: Vec<String>,
    pub record: bool,
}

impl Shape {
    // "==" looks into it: records, "Set of T" and rectangular arrays, which
    // are classes of the library
    fn by_value(&self) -> bool {
        self.record || self.name.starts_with("Set of ") || self.name.starts_with("Array with rank ")
    }
}

// An object is a number (handle) into "objects". Freed places are reused. The
// threshold doubles with what survives, so collecting stays a small part of the
// time. Counting objects is not enough: a few big arrays are few objects and much
// work to mark, so a collection also waits until enough new memory was taken
pub struct Heap {
    pub shapes: Vec<Shape>, // One per class
    // For every map: where each key's pair is
    maps: std::collections::HashMap<usize, std::collections::HashMap<Key, usize>>,
    // Maps with removed pairs still in place, and how many
    holes: std::collections::HashMap<usize, usize>,
    objects: Vec<Option<(usize, Vec<Value>)>>, // Class index and fields
    free: Vec<usize>,                 // Empty places that can be reused
    threshold: usize,                 // Collect when this many are alive
    scanned: usize,                   // Values the last collection looked at
    resume: u64,                      // ... and not before this many bytes are held
}

impl Default for Heap {
    fn default() -> Self {
        Heap::new()
    }
}

impl Heap {
    pub fn new() -> Self {
        Heap { maps: Default::default(), holes: Default::default(), shapes: Vec::new(), objects: Vec::new(), free: Vec::new(), threshold: 64, scanned: 0, resume: 0 }
    }

    pub fn live(&self) -> usize {
        self.objects.len() - self.free.len()
    }

    pub fn is_full(&self) -> bool {
        // Enough new objects, and enough new memory to be worth marking all
        // that is kept again. The last part bounds the objects left as garbage
        self.live() >= self.threshold
            && (crate::meter::used() >= self.resume || self.live() >= self.threshold + self.scanned / 4)
    }

    pub fn allocate(&mut self, class: usize, field_count: usize) -> usize {
        let object = Some((class, vec![Value::Nothing; field_count]));
        match self.free.pop() {
            Some(handle) => {
                self.objects[handle] = object;
                handle
            }
            None => {
                self.objects.push(object);
                self.objects.len() - 1
            }
        }
    }

    pub fn fields(&mut self, handle: usize) -> Result<&mut Vec<Value>, String> {
        if !self.holes.is_empty() {
            self.close_holes(handle)?;
        }
        self.slots(handle)
    }

    // The fields as they are, holes and all
    fn slots(&mut self, handle: usize) -> Result<&mut Vec<Value>, String> {
        self.objects
            .get_mut(handle)
            .and_then(|o| o.as_mut())
            .map(|o| &mut o.1)
            .ok_or_else(|| "internal error: dead object".to_string())
    }

    // A removed map pair leaves a hole, so removing is fast; this packs the pairs again
    fn close_holes(&mut self, map: usize) -> Result<(), String> {
        if self.holes.remove(&map).is_none() {
            return Ok(());
        }
        let fields = std::mem::take(self.slots(map)?);
        let mut kept = Vec::with_capacity(fields.len());
        let mut index = std::collections::HashMap::new();
        let mut fields = fields.into_iter();
        while let (Some(key), Some(value)) = (fields.next(), fields.next()) {
            if key != Value::Nothing {
                index.insert(key_of(&key)?, kept.len() / 2);
                kept.extend([key, value]);
            }
        }
        *self.slots(map)? = kept;
        self.maps.insert(map, index);
        Ok(())
    }

    /// The number of pairs
    pub fn map_len(&self, map: usize) -> usize {
        self.maps.get(&map).map_or(0, |index| index.len())
    }

    pub fn class_of(&self, handle: usize) -> Result<usize, String> {
        self.objects
            .get(handle)
            .and_then(|o| o.as_ref())
            .map(|o| o.0)
            .ok_or_else(|| "internal error: dead object".to_string())
    }

    pub fn map_get(&mut self, map: usize, key: &Value) -> Result<Option<Value>, String> {
        let wanted = key_of(key)?;
        let place = self.maps.get(&map).and_then(|m| m.get(&wanted)).copied();
        Ok(match place {
            Some(place) => Some(self.slots(map)?[place * 2 + 1].clone()),
            None => None,
        })
    }

    pub fn map_set(&mut self, map: usize, key: Value, value: Value) -> Result<(), String> {
        let wanted = key_of(&key)?;
        // "-0.0" and "0.0" are one key, and it is kept as "0.0"
        let key = match key {
            Value::Float(v) if v == 0.0 => Value::Float(0.0),
            other => other,
        };
        let next = self.slots(map)?.len() / 2;
        let place = *self.maps.entry(map).or_default().entry(wanted).or_insert(next);
        let fields = self.slots(map)?;
        if place == next {
            fields.extend([key, value]);
        } else {
            fields[place * 2 + 1] = value;
        }
        Ok(())
    }

    /// Keeps the other keys in the order they were added
    pub fn map_remove(&mut self, map: usize, key: &Value) -> Result<bool, String> {
        let wanted = key_of(key)?;
        let Some(index) = self.maps.get_mut(&map) else {
            return Ok(false);
        };
        let Some(place) = index.remove(&wanted) else {
            return Ok(false);
        };
        let left = index.len();
        let fields = self.slots(map)?;
        fields[place * 2] = Value::Nothing;
        fields[place * 2 + 1] = Value::Nothing;
        let holes = self.holes.entry(map).or_default();
        *holes += 1;
        // Not more holes than pairs
        if *holes > left {
            self.close_holes(map)?;
        }
        Ok(true)
    }

    // For the REPL
    /// The classes of the objects, and the functions of the function values,
    /// that are still there
    pub fn in_use(&self) -> (std::collections::BTreeSet<usize>, std::collections::BTreeSet<usize>) {
        let (mut classes, mut functions) = (Default::default(), Default::default());
        let note = |set: &mut std::collections::BTreeSet<usize>, number| set.insert(number);
        for (tag, fields) in self.objects.iter().flatten() {
            if *tag == CLOSURE {
                if let Some(Value::Int(index)) = fields.first() {
                    note(&mut functions, *index as usize);
                }
            } else if *tag < TUPLE {
                note(&mut classes, *tag);
            }
        }
        (classes, functions)
    }

    /// After the program is compiled again, classes and functions may have
    /// new numbers
    pub fn renumber(&mut self, class: impl Fn(usize) -> usize, function: impl Fn(usize) -> usize) {
        for (tag, fields) in self.objects.iter_mut().flatten() {
            if *tag == CLOSURE {
                if let Some(Value::Int(index)) = fields.first_mut() {
                    *index = function(*index as usize) as i64;
                }
            } else if *tag < TUPLE {
                *tag = class(*tag);
            }
        }
    }

    fn object(&self, handle: usize) -> Option<&(usize, Vec<Value>)> {
        self.objects.get(handle).and_then(|o| o.as_ref())
    }

    /// The text of a value, as "echo!" and "${...}" show it
    pub fn show(&self, value: &Value) -> String {
        let mut text = String::new();
        self.write(value, 0, &mut text);
        text
    }

    fn write(&self, value: &Value, depth: usize, text: &mut String) {
        let Value::Object(handle) = value else {
            text.push_str(&value.to_string());
            return;
        };
        // A list may hold itself, so the depth is limited
        if depth >= 8 {
            text.push_str("...");
            return;
        }
        let Some((class, fields)) = self.object(*handle) else {
            return text.push_str("<object>");
        };
        if *class == CLOSURE {
            return text.push_str("<function>");
        }
        if *class == MAP {
            text.push('[');
            let pairs = fields.chunks(2).filter(|pair| pair[0] != Value::Nothing);
            for (i, pair) in pairs.enumerate() {
                if i > 0 {
                    text.push_str(", ");
                }
                self.write(&pair[0], depth + 1, text);
                text.push_str(": ");
                self.write(&pair[1], depth + 1, text);
            }
            if self.map_len(*handle) == 0 {
                text.push(':');
            }
            return text.push(']');
        }
        let (open, close) = match *class {
            ARRAY | LIST => ("[".to_string(), "]"),
            TUPLE => ("(".to_string(), ")"),
            class => match self.shapes.get(class) {
                Some(shape) if shape.record => (format!("{}(", shape.name), ")"),
                _ => return text.push_str("<object>"),
            },
        };
        text.push_str(&open);
        for (i, field) in fields.iter().enumerate() {
            if i > 0 {
                text.push_str(", ");
            }
            if let Some(shape) = self.shapes.get(*class) {
                text.push_str(&shape.fields[i]);
                text.push_str(": ");
            }
            self.write(field, depth + 1, text);
        }
        text.push_str(close);
    }

    /// "==": collections and records are equal when what is in them is; other
    /// objects when they are the same one.
    ///
    /// The pairs still to compare are a list, not recursion, so nesting costs
    /// no stack. A value may hold itself: once many pairs were looked at, each
    /// is remembered and not looked at again. Everything must be equal for the
    /// answer to be true, so taking a pair that is already on the way as equal
    /// is sound. There is no "same object, so equal" shortcut for what may
    /// hold a NaN
    pub fn equals(&self, a: &Value, b: &Value) -> bool {
        // Only two objects need to be looked into. For the rest no list of
        // pairs is made, which would ask for memory on every "=="
        if !matches!((a, b), (Value::Object(_), Value::Object(_))) {
            return a == b;
        }
        let mut pending = vec![(a, b)];
        let mut looked_at = 0usize;
        let mut seen = std::collections::HashSet::new();
        while let Some((a, b)) = pending.pop() {
            let (Value::Object(x), Value::Object(y)) = (a, b) else {
                if a == b {
                    continue;
                }
                return false;
            };
            looked_at += 1;
            if looked_at > 64 && !seen.insert((*x, *y)) {
                continue;
            }
            let (Some((class, left)), Some((other, right))) = (self.object(*x), self.object(*y)) else {
                return false;
            };
            if class != other {
                return false;
            }
            match *class {
                ARRAY | LIST | TUPLE => {
                    if left.len() != right.len() {
                        return false;
                    }
                    pending.extend(left.iter().zip(right));
                }
                // By the keys, in any order. A removed pair has no key
                MAP => {
                    if self.map_len(*x) != self.map_len(*y) {
                        return false;
                    }
                    for pair in left.chunks(2).filter(|pair| pair[0] != Value::Nothing) {
                        let place = self.maps.get(y).and_then(|m| m.get(&key_of(&pair[0]).ok()?));
                        let Some(&place) = place else { return false };
                        pending.push((&pair[1], &right[place * 2 + 1]));
                    }
                }
                number => {
                    if self.shapes.get(number).map_or(false, Shape::by_value) {
                        pending.extend(left.iter().zip(right));
                    } else if x != y {
                        return false;
                    }
                }
            }
        }
        true
    }

    // Mark everything reachable from the roots, then free the rest. Cycles need nothing special
    pub fn collect<'a>(&mut self, roots: impl Iterator<Item = &'a Value>) {
        // Mark: everything reachable from the roots (cycles are fine)
        let mut marked = vec![false; self.objects.len()];
        let mut pending: Vec<usize> = roots.filter_map(handle_of).collect();
        let mut scanned = pending.len();
        while let Some(handle) = pending.pop() {
            if marked[handle] {
                continue;
            }
            marked[handle] = true;
            if let Some((_, fields)) = &self.objects[handle] {
                scanned += fields.len();
                pending.extend(fields.iter().filter_map(handle_of));
            }
        }
        // Sweep: free the rest
        for (handle, object) in self.objects.iter_mut().enumerate() {
            if !marked[handle] && object.is_some() {
                *object = None;
                self.maps.remove(&handle);
                self.holes.remove(&handle);
                self.free.push(handle);
            }
        }
        self.threshold = (self.live() * 2).max(64);
        // Half as many bytes as were just looked at (a value is 16 bytes or more)
        self.scanned = scanned;
        self.resume = crate::meter::used() + scanned as u64 * 8;
    }
}

fn handle_of(value: &Value) -> Option<usize> {
    match value {
        Value::Object(handle) => Some(*handle),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The next collection waits for new memory after a big one, but not for ever:
    // enough new objects start it whatever their size
    #[test]
    fn a_big_array_does_not_stop_collecting() {
        let mut heap = Heap::new();
        let big = heap.allocate(ARRAY, 100_000);
        let root = Value::Object(big);
        heap.collect(std::iter::once(&root));
        let mut made = 0;
        while !heap.is_full() {
            heap.allocate(ARRAY, 0);
            made += 1;
            assert!(made <= 64 + 100_000 / 4 + 1, "never full");
        }
    }

    #[test]
    fn frees_unreachable_objects_even_in_a_cycle() {
        let mut heap = Heap::new();
        let kept = heap.allocate(0, 1);
        let a = heap.allocate(0, 1);
        let b = heap.allocate(0, 1);
        heap.fields(a).unwrap()[0] = Value::Object(b);
        heap.fields(b).unwrap()[0] = Value::Object(a);
        let roots = [Value::Object(kept)];
        heap.collect(roots.iter());
        assert_eq!(heap.live(), 1);
    }
}
