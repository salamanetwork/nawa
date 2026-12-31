//! The memory behind "OwnedBuffer of T" (docs/ar/OWNERSHIP.md). It is not
//! memory of the collector: it is given back when its owner says so.
//!
//! The VM and built programs both use this block, so they check the same
//! things and say the same words. No "unsafe" is needed: the items are bytes.

use std::sync::atomic::{AtomicI64, Ordering};

/// How an item is read back: its width in bytes, plus these
pub const SIGNED: i64 = 16;
/// A width of 4 holding a "Float32"
pub const SINGLE: i64 = 32;

/// The blocks not yet given back, for "Memory.owned()"
static LIVE: AtomicI64 = AtomicI64::new(0);

pub fn live() -> i64 {
    LIVE.load(Ordering::Relaxed)
}

pub struct Block {
    count: usize,
    width: usize,
    signed: bool,
    single: bool,
    // The items, one after the other from the first byte. Held as words so
    // that the address C is given is right for every type of item
    words: Vec<u64>,
    // Borrows, counted only under "--check-memory"
    readers: u32,
    writer: bool,
}

pub const GONE: &str = "this buffer was moved or released";

impl Block {
    /// "count" items of zero
    pub fn new(count: i64, format: i64) -> Result<Block, String> {
        let width = (format & (SIGNED - 1)) as usize;
        if !matches!(width, 1 | 2 | 4 | 8) {
            return Err("internal error: not a width".into());
        }
        let items = usize::try_from(count).map_err(|_| format!("a buffer cannot have {count} items"))?;
        let size = items
            .checked_mul(width)
            .filter(|&size| size <= isize::MAX as usize)
            .ok_or_else(|| format!("a buffer of {count} items is too large"))?;
        let mut words = Vec::new();
        words
            .try_reserve_exact(size.div_ceil(8))
            .map_err(|_| format!("out of memory: a buffer of {size} bytes"))?;
        words.resize(size.div_ceil(8), 0u64);
        crate::meter::took(size);
        LIVE.fetch_add(1, Ordering::Relaxed);
        let (signed, single) = (format & SIGNED != 0, format & SINGLE != 0);
        Ok(Block { count: items, width, signed, single, words, readers: 0, writer: false })
    }

    /// Where the storage is and all of it that belongs to this buffer: the
    /// items and the padding up to a whole word. "Memory.used" counts the items
    /// alone, the same on the VM and in a built program
    #[allow(dead_code)] // For a built program
    pub fn storage(&self) -> (usize, usize) {
        (self.words.as_ptr() as usize, self.words.capacity() * 8)
    }

    /// A borrow begins. The compiler has proved that it may; this is the check
    /// of the compiler, under "--check-memory"
    pub fn lend(&mut self, mutable: bool) -> Result<(), String> {
        if self.writer || (mutable && self.readers > 0) {
            return Err("conflicting borrows of this buffer".into());
        }
        if mutable {
            self.writer = true;
        } else {
            self.readers += 1;
        }
        Ok(())
    }

    /// A borrow ends
    pub fn back(&mut self, mutable: bool) -> Result<(), String> {
        let lent = if mutable { self.writer } else { self.readers > 0 };
        if !lent {
            return Err("a borrow of this buffer ends that never began".into());
        }
        if mutable {
            self.writer = false;
        } else {
            self.readers -= 1;
        }
        Ok(())
    }

    /// The buffer is about to go to another holder. The compiler has proved
    /// that nothing borrows it; under "--check-memory" this checks the proof
    pub fn moving(&self) -> Result<(), String> {
        if self.writer || self.readers > 0 {
            return Err("this buffer is moved while it is borrowed".into());
        }
        Ok(())
    }

    // Where item "index" is, when there is one
    fn place(&self, index: i64) -> Result<usize, String> {
        match usize::try_from(index) {
            Ok(at) if at < self.count => Ok(at * self.width),
            _ => Err(format!("index {index} is outside the buffer of length {}", self.count)),
        }
    }

    /// The item as 64 bits, with its sign carried up if it has one
    pub fn load(&self, index: i64) -> Result<u64, String> {
        let at = self.place(index)?;
        // An item starts at a multiple of its width, so it is inside one word.
        // The first byte of a word is its lowest one (little-endian machines,
        // as every machine NAWA builds for)
        let spare = 64 - 8 * self.width as u32;
        let found = (self.words[at / 8] >> (8 * (at % 8))) & (u64::MAX >> spare);
        Ok(if self.signed { (((found << spare) as i64) >> spare) as u64 } else { found })
    }

    /// A "Float" or "Float32" item
    pub fn load_float(&self, index: i64) -> Result<f64, String> {
        let bits = self.load(index)?;
        Ok(if self.single { f64::from(f32::from_bits(bits as u32)) } else { f64::from_bits(bits) })
    }

    pub fn store_float(&mut self, index: i64, value: f64) -> Result<(), String> {
        let bits = if self.single { u64::from((value as f32).to_bits()) } else { value.to_bits() };
        self.store(index, bits)
    }

    /// Keeps the low "width" bytes of "bits"
    pub fn store(&mut self, index: i64, bits: u64) -> Result<(), String> {
        let at = self.place(index)?;
        let width = self.width;
        let shift = 8 * (at % 8);
        let mask = (u64::MAX >> (64 - 8 * width)) << shift;
        let word = &mut self.words[at / 8];
        *word = (*word & !mask) | ((bits << shift) & mask);
        Ok(())
    }
}

struct Slot {
    round: u32,          // How often this place has been used
    block: Option<Block>,
    born: u64,           // Which buffer it holds
    freed_at: i64,       // Where the last one was released, or 0
}

/// Buffers reached by a number that is checked: the place in the table and how
/// often that place has been used. An old number stops working when its buffer
/// is released, even after the place holds another one. The VM always works
/// this way; a built program does under "--check-memory"
#[derive(Default)]
pub struct Table {
    slots: Vec<Slot>,
    free: Vec<usize>,
    made: u64,
}

impl Table {
    #[allow(dead_code)] // For the runtime of built programs
    pub const fn new() -> Table {
        Table { slots: Vec::new(), free: Vec::new(), made: 0 }
    }

    pub fn add(&mut self, block: Block) -> i64 {
        let at = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot { round: 0, block: None, born: 0, freed_at: 0 });
            self.slots.len() - 1
        });
        self.slots[at].block = Some(block);
        self.slots[at].born = self.made;
        self.made += 1;
        (i64::from(self.slots[at].round) << 32) | (at as i64 + 1)
    }

    fn place(&self, handle: i64) -> Option<usize> {
        let at = ((handle & 0xFFFF_FFFF) as usize).checked_sub(1)?;
        let slot = self.slots.get(at)?;
        (slot.block.is_some() && i64::from(slot.round) == handle >> 32).then_some(at)
    }

    pub fn block(&mut self, handle: i64) -> Result<&mut Block, String> {
        let at = self.place(handle).ok_or(GONE)?;
        self.slots[at].block.as_mut().ok_or_else(|| GONE.into())
    }

    /// The line that released the buffer of an old handle, when still known
    #[allow(dead_code)]
    pub fn freed_at(&self, handle: i64) -> Option<i64> {
        let at = ((handle & 0xFFFF_FFFF) as usize).checked_sub(1)?;
        let slot = self.slots.get(at)?;
        let just_before = i64::from(slot.round) == (handle >> 32) + 1;
        (just_before && slot.freed_at != 0).then_some(slot.freed_at)
    }

    /// Releases the buffer of "handle"; 0 is a holder that was moved away
    /// Gives back the storage of the items: a built program may hold it a while
    pub fn release(&mut self, handle: i64, line: i64) -> Result<Vec<u64>, String> {
        if handle == 0 {
            return Ok(Vec::new());
        }
        let at = self.place(handle).ok_or("this buffer was released already")?;
        if self.slots[at].block.as_ref().is_some_and(|b| b.writer || b.readers > 0) {
            return Err("this buffer is released while it is borrowed".into());
        }
        Ok(self.remove(at, line))
    }

    fn remove(&mut self, at: usize, line: i64) -> Vec<u64> {
        let slot = &mut self.slots[at];
        let storage = slot.block.take().map_or_else(Vec::new, |mut b| std::mem::take(&mut b.words));
        slot.freed_at = line;
        slot.round = slot.round.wrapping_add(1) & 0x7FFF_FFFF;
        self.free.push(at);
        storage
    }

    #[allow(dead_code)] // For the VM
    /// Buffers made so far: the mark that "release_since" goes back to
    pub fn made(&self) -> u64 {
        self.made
    }

    #[allow(dead_code)]
    /// Destroys the buffers made since "mark" that are still here
    pub fn release_since(&mut self, mark: u64) {
        for at in 0..self.slots.len() {
            if self.slots[at].block.is_some() && self.slots[at].born >= mark {
                self.remove(at, 0);
            }
        }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // Not "words.len()": the storage may have been taken before
        crate::meter::gave_back(self.count * self.width);
        LIVE.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod diagnostics_tests {
    use super::{Block, Table, GONE};

    fn block() -> Block {
        Block::new(2, 8).unwrap()
    }

    #[test]
    fn an_old_handle_does_not_reach_the_next_buffer() {
        let mut table = Table::new();
        let first = table.add(block());
        table.release(first, 7).unwrap();
        let second = table.add(block());
        assert_ne!(first, second);
        assert_eq!(table.block(first).err().as_deref(), Some(GONE));
        assert_eq!(table.freed_at(first), Some(7));
        assert!(table.block(second).is_ok());
    }

    #[test]
    fn a_second_release_is_an_error() {
        let mut table = Table::new();
        let handle = table.add(block());
        table.release(handle, 1).unwrap();
        assert!(table.release(handle, 2).unwrap_err().contains("released already"));
        // 0 is a holder that was moved away
        assert!(table.release(0, 3).is_ok());
    }

    #[test]
    fn a_borrowed_buffer_is_not_released() {
        let mut table = Table::new();
        let handle = table.add(block());
        table.block(handle).unwrap().lend(false).unwrap();
        assert!(table.release(handle, 1).unwrap_err().contains("while it is borrowed"));
        table.block(handle).unwrap().back(false).unwrap();
        assert!(table.release(handle, 2).is_ok());
    }

    #[test]
    fn borrows_that_conflict_are_errors() {
        let mut one = block();
        one.lend(false).unwrap();
        one.lend(false).unwrap();
        assert!(one.lend(true).is_err());
        one.back(false).unwrap();
        one.back(false).unwrap();
        assert!(one.back(false).is_err());
        one.lend(true).unwrap();
        assert!(one.lend(false).is_err());
        assert!(one.lend(true).is_err());
        one.back(true).unwrap();
        assert!(one.back(true).is_err());
    }

    #[test]
    fn a_borrowed_buffer_is_not_moved() {
        let mut one = block();
        assert!(one.moving().is_ok());
        one.lend(false).unwrap();
        assert!(one.moving().unwrap_err().contains("moved while it is borrowed"));
        one.back(false).unwrap();
        one.lend(true).unwrap();
        assert!(one.moving().is_err());
        one.back(true).unwrap();
        assert!(one.moving().is_ok());
    }

    // A module could be written to ask for any handle: none but a live one
    #[test]
    fn a_failed_run_gives_back_only_its_own_buffers() {
        let mut table = Table::new();
        let old = table.add(Block::new(1, 8).unwrap());
        for _ in 0..100 {
            let mark = table.made();
            let new = table.add(Block::new(4, 8).unwrap());
            table.release_since(mark);
            assert!(table.block(new).is_err());
        }
        assert!(table.block(old).is_ok());
        assert!(table.slots.len() == 2, "a freed place is used again");
    }

    #[test]
    fn a_handle_that_is_not_a_live_buffer_is_refused() {
        let mut table = Table::new();
        for handle in [0, 1, -1, 99, i64::MAX] {
            assert!(table.block(handle).is_err(), "{handle}");
        }
        let first = table.add(Block::new(2, 4).unwrap());
        assert!(table.block(first).is_ok());
        let at = table.place(first).unwrap();
        table.remove(at, 0);
        assert!(table.block(first).is_err());
        // The place is used again, and the old handle still is not good
        let second = table.add(Block::new(1, 8).unwrap());
        assert!(table.block(second).is_ok());
        assert!(table.block(first).is_err());
    }
}
