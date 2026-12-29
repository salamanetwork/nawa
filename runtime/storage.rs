// storage.rs: how the items of an array are laid out in memory
// (docs/ar/ARRAYS.md, "compact storage").
//
// "Words" keeps two 8-byte words for each item: its bits, and whether it is
// there (not null). It can hold anything, references too, and it is the only
// kind the collector looks into.
//
// The packed kinds keep only the low 1, 2, 4 or 8 bytes of an item. They are
// for numbers, Bool and Char that cannot be null, so the collector never reads
// them as references.
//
// A packed array never cuts a value: one that would not come back the same from
// the narrow form (or a null) turns the whole array into "Words" first. The
// checker does not let that happen; if it ever did, only memory is lost

/// How the bytes of a packed item become 8 bytes again
#[derive(Clone, Copy)]
pub enum Widening {
    Zeros,   // Byte, Word, UnsignedInteger32, Bool, Char
    Sign,    // Int8, Short, Int32
    Float32, // The bits of an f32, read as an f64
}

impl Widening {
    fn of(code: u32) -> Widening {
        match code {
            1 => Widening::Sign,
            2 => Widening::Float32,
            _ => Widening::Zeros,
        }
    }

    /// The 8 bytes of an item that has "width" bytes in "low"
    fn widened(self, low: u64, width: u32) -> u64 {
        match self {
            Widening::Zeros => low,
            Widening::Sign => {
                let above = 64 - 8 * width;
                (((low << above) as i64) >> above) as u64
            }
            Widening::Float32 => f64::from(f32::from_bits(low as u32)).to_bits(),
        }
    }

    /// The narrow form of "bits", if nothing is lost in it
    fn narrowed(self, bits: u64, width: u32) -> Option<u64> {
        let low = match self {
            Widening::Float32 => u64::from((f64::from_bits(bits) as f32).to_bits()),
            _ => bits & (u64::MAX >> (64 - 8 * width)),
        };
        (self.widened(low, width) == bits).then_some(low)
    }
}

pub enum Storage {
    Words(Vec<u64>),            // Two for each item
    Bytes(Vec<u8>, Widening),   // Bool, Byte, Int8
    Shorts(Vec<u16>, Widening), // Short, Word
    Halves(Vec<u32>, Widening), // Char, Int32, UnsignedInteger32, Float32
    Full(Vec<u64>),             // Int, UnsignedInteger64 and Float
}

use Storage::*;

impl Storage {
    /// Packed, with "width" bytes an item; "Words" when width is 0
    pub fn of_layout(width: u32, widening: u32) -> Storage {
        let widening = Widening::of(widening);
        match width {
            1 => Bytes(Vec::new(), widening),
            2 => Shorts(Vec::new(), widening),
            4 => Halves(Vec::new(), widening),
            8 => Full(Vec::new()),
            _ => Words(Vec::new()),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Words(all) => all.len() / 2,
            Bytes(all, _) => all.len(),
            Shorts(all, _) => all.len(),
            Halves(all, _) => all.len(),
            Full(all) => all.len(),
        }
    }

    /// How many bytes one item takes
    pub fn width(&self) -> usize {
        match self {
            Words(_) => 16,
            Bytes(..) => 1,
            Shorts(..) => 2,
            Halves(..) => 4,
            Full(_) => 8,
        }
    }

    pub fn size(&self) -> usize {
        self.len() * self.width()
    }

    /// The bits of an item and whether it is there
    pub fn get(&self, at: usize) -> (u64, bool) {
        match self {
            Words(all) => (all[at * 2], all[at * 2 + 1] != 0),
            Bytes(all, how) => (how.widened(u64::from(all[at]), 1), true),
            Shorts(all, how) => (how.widened(u64::from(all[at]), 2), true),
            Halves(all, how) => (how.widened(u64::from(all[at]), 4), true),
            Full(all) => (all[at], true),
        }
    }

    // Whether a value can be kept as the items are laid out now
    fn holds(&self, bits: u64, present: bool) -> bool {
        match self {
            Words(_) => true,
            Bytes(_, how) => present && how.narrowed(bits, 1).is_some(),
            Shorts(_, how) => present && how.narrowed(bits, 2).is_some(),
            Halves(_, how) => present && how.narrowed(bits, 4).is_some(),
            Full(_) => present,
        }
    }

    pub fn set(&mut self, at: usize, bits: u64, present: bool) {
        if !self.holds(bits, present) {
            self.widen();
        }
        match self {
            Words(all) => {
                all[at * 2] = bits;
                all[at * 2 + 1] = u64::from(present);
            }
            Bytes(all, how) => all[at] = how.narrowed(bits, 1).unwrap_or(0) as u8,
            Shorts(all, how) => all[at] = how.narrowed(bits, 2).unwrap_or(0) as u16,
            Halves(all, how) => all[at] = how.narrowed(bits, 4).unwrap_or(0) as u32,
            Full(all) => all[at] = bits,
        }
    }

    pub fn push(&mut self, bits: u64, present: bool) {
        if !self.holds(bits, present) {
            self.widen();
        }
        match self {
            Words(all) => all.extend([bits, u64::from(present)]),
            Bytes(all, how) => all.push(how.narrowed(bits, 1).unwrap_or(0) as u8),
            Shorts(all, how) => all.push(how.narrowed(bits, 2).unwrap_or(0) as u16),
            Halves(all, how) => all.push(how.narrowed(bits, 4).unwrap_or(0) as u32),
            Full(all) => all.push(bits),
        }
    }

    pub fn remove(&mut self, at: usize) {
        match self {
            Words(all) => {
                all.drain(at * 2..at * 2 + 2);
            }
            Bytes(all, _) => {
                all.remove(at);
            }
            Shorts(all, _) => {
                all.remove(at);
            }
            Halves(all, _) => {
                all.remove(at);
            }
            Full(all) => {
                all.remove(at);
            }
        }
    }

    /// The items from "start" up to "end", laid out the same way
    pub fn part(&self, start: usize, end: usize) -> Storage {
        match self {
            Words(all) => Words(all[start * 2..end * 2].to_vec()),
            Bytes(all, how) => Bytes(all[start..end].to_vec(), *how),
            Shorts(all, how) => Shorts(all[start..end].to_vec(), *how),
            Halves(all, how) => Halves(all[start..end].to_vec(), *how),
            Full(all) => Full(all[start..end].to_vec()),
        }
    }

    fn widen(&mut self) {
        if let Words(_) = self {
            return;
        }
        let mut words = Vec::with_capacity(self.len() * 2);
        for at in 0..self.len() {
            words.extend([self.get(at).0, 1]);
        }
        *self = Words(words);
    }

    /// The pairs of "Words", which is what a map and a tuple always are
    pub fn words(&self) -> &Vec<u64> {
        match self {
            Words(all) => all,
            _ => crate::heap::broken(),
        }
    }

    pub fn words_mut(&mut self) -> &mut Vec<u64> {
        match self {
            Words(all) => all,
            _ => crate::heap::broken(),
        }
    }
}
