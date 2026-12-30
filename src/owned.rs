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
    bytes: Vec<u8>,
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
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .map_err(|_| format!("out of memory: a buffer of {size} bytes"))?;
        bytes.resize(size, 0);
        crate::meter::took(size);
        LIVE.fetch_add(1, Ordering::Relaxed);
        Ok(Block { count: items, width, signed: format & SIGNED != 0, single: format & SINGLE != 0, bytes })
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
        let mut word = [0u8; 8];
        word[..self.width].copy_from_slice(&self.bytes[at..at + self.width]);
        let found = u64::from_le_bytes(word);
        let spare = 64 - 8 * self.width as u32;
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
        self.bytes[at..at + width].copy_from_slice(&bits.to_le_bytes()[..width]);
        Ok(())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        crate::meter::gave_back(self.bytes.len());
        LIVE.fetch_sub(1, Ordering::Relaxed);
    }
}
