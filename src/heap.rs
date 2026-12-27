// Objects live here and are referred to by handles. Mark-and-sweep GC.
use crate::bytecode::Value;

// Arrays live in the same heap as objects, so the GC handles both
pub const ARRAY: usize = usize::MAX;
pub const LIST: usize = usize::MAX - 1;

pub struct Heap {
    objects: Vec<Option<(usize, Vec<Value>)>>, // Class index and fields
    free: Vec<usize>,                 // Empty places that can be reused
    threshold: usize,                 // Collect when this many are alive
}

impl Heap {
    pub fn new() -> Self {
        Heap { objects: Vec::new(), free: Vec::new(), threshold: 64 }
    }

    pub fn live(&self) -> usize {
        self.objects.len() - self.free.len()
    }

    pub fn is_full(&self) -> bool {
        self.live() >= self.threshold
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
        self.objects
            .get_mut(handle)
            .and_then(|o| o.as_mut())
            .map(|o| &mut o.1)
            .ok_or_else(|| "internal error: dead object".to_string())
    }

    pub fn class_of(&self, handle: usize) -> Result<usize, String> {
        self.objects
            .get(handle)
            .and_then(|o| o.as_ref())
            .map(|o| o.0)
            .ok_or_else(|| "internal error: dead object".to_string())
    }

    pub fn collect<'a>(&mut self, roots: impl Iterator<Item = &'a Value>) {
        // Mark: everything reachable from the roots (cycles are fine)
        let mut marked = vec![false; self.objects.len()];
        let mut pending: Vec<usize> = roots.filter_map(handle_of).collect();
        while let Some(handle) = pending.pop() {
            if marked[handle] {
                continue;
            }
            marked[handle] = true;
            if let Some((_, fields)) = &self.objects[handle] {
                pending.extend(fields.iter().filter_map(handle_of));
            }
        }
        // Sweep: free the rest
        for (handle, object) in self.objects.iter_mut().enumerate() {
            if !marked[handle] && object.is_some() {
                *object = None;
                self.free.push(handle);
            }
        }
        self.threshold = (self.live() * 2).max(64);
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
