// storage.rs: how the items of an array are laid out in memory
// (docs/ar/ARRAYS.md, "compact storage").
//
// "Words" keeps two 8-byte words for each item: its bits, and whether it is
// there (not null). It can hold anything, references too, and it is the only
// kind the collector looks into.
//
// The packed kinds keep only the bits, 1, 4 or 8 bytes an item. They are for
// numbers, Bool and Char that cannot be null, so the collector never reads
// them as references. A null written into one (which the checker does not
// allow today) turns it into "Words" first: nothing is ever lost.

pub enum Storage {
    Words(Vec<u64>), // Two for each item
    Bytes(Vec<u8>),  // Bool
    Halves(Vec<u32>), // Char
    Full(Vec<u64>),  // Int, UnsignedInteger64 and Float
}

use Storage::*;

impl Storage {
    /// Packed, with "width" bytes an item; "Words" when width is 0
    pub fn of_width(width: usize) -> Storage {
        match width {
            1 => Bytes(Vec::new()),
            4 => Halves(Vec::new()),
            8 => Full(Vec::new()),
            _ => Words(Vec::new()),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Words(all) => all.len() / 2,
            Bytes(all) => all.len(),
            Halves(all) => all.len(),
            Full(all) => all.len(),
        }
    }

    /// How many bytes one item takes
    pub fn width(&self) -> usize {
        match self {
            Words(_) => 16,
            Bytes(_) => 1,
            Halves(_) => 4,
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
            Bytes(all) => (u64::from(all[at]), true),
            Halves(all) => (u64::from(all[at]), true),
            Full(all) => (all[at], true),
        }
    }

    pub fn set(&mut self, at: usize, bits: u64, present: bool) {
        if !present {
            self.widen();
        }
        match self {
            Words(all) => {
                all[at * 2] = bits;
                all[at * 2 + 1] = u64::from(present);
            }
            // Only the low bytes of a Bool and a Char are written
            Bytes(all) => all[at] = bits as u8,
            Halves(all) => all[at] = bits as u32,
            Full(all) => all[at] = bits,
        }
    }

    pub fn push(&mut self, bits: u64, present: bool) {
        if !present {
            self.widen();
        }
        match self {
            Words(all) => all.extend([bits, u64::from(present)]),
            Bytes(all) => all.push(bits as u8),
            Halves(all) => all.push(bits as u32),
            Full(all) => all.push(bits),
        }
    }

    pub fn remove(&mut self, at: usize) {
        match self {
            Words(all) => {
                all.drain(at * 2..at * 2 + 2);
            }
            Bytes(all) => {
                all.remove(at);
            }
            Halves(all) => {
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
            Bytes(all) => Bytes(all[start..end].to_vec()),
            Halves(all) => Halves(all[start..end].to_vec()),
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
