// Arithmetic with rules of its own, shared by the VM and the runtime of built
// programs, so that both give the same result and the same message

/// Int(x) drops the fraction, and fails when the number does not fit
pub fn truncate(v: f64) -> Result<i64, String> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2 to the power 63
    if v >= -LIMIT && v < LIMIT {
        Ok(v as i64)
    } else {
        Err(format!("'{v:?}' does not fit in an Int"))
    }
}

// Halves the exponent each turn: about 60 multiplications at most
/// By squaring; None on overflow
pub fn power(mut base: i64, mut exponent: i64) -> Option<i64> {
    let mut result: i64 = 1;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result.checked_mul(base)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            base = base.checked_mul(base)?;
        }
    }
    Some(result)
}

#[derive(Debug, Clone, Copy)]
pub enum Unsigned { Add, Sub, Mul, Div, Rem, BitAnd, BitOr, BitXor, Shl, Shr, Pow }

impl Unsigned {
    /// The order of the numbers a built program passes
    #[allow(dead_code)] // Only the runtime reads it
    pub const ALL: [Unsigned; 11] = [
        Unsigned::Add, Unsigned::Sub, Unsigned::Mul, Unsigned::Div, Unsigned::Rem,
        Unsigned::BitAnd, Unsigned::BitOr, Unsigned::BitXor, Unsigned::Shl, Unsigned::Shr,
        Unsigned::Pow,
    ];
}

// i128 holds every u64 and i64, so the true result is computed and then range checked
/// UnsignedInteger64 arithmetic, worked out wide so that nothing wraps around.
/// One side may be an Int, which may be negative
pub fn unsigned(op: Unsigned, a: i128, b: i128) -> Result<u64, String> {
    use Unsigned::*;
    let shift = || u32::try_from(b).ok().filter(|n| *n < 64)
        .ok_or_else(|| format!("cannot shift by {b}: use 0 to 63"));
    let divisor = || Some(b).filter(|b| *b != 0).ok_or_else(|| "division by zero".to_string());
    let result = match op {
        Add => a.checked_add(b),
        Sub => a.checked_sub(b),
        Mul => a.checked_mul(b),
        Div => a.checked_div(divisor()?),
        Rem => a.checked_rem(divisor()?),
        BitAnd => Some(a & b),
        BitOr => Some(a | b),
        BitXor => Some(a ^ b),
        Shl => Some((a << shift()?) & u64::MAX as i128),
        Shr => Some(a >> shift()?),
        Pow => u32::try_from(b).ok().and_then(|p| a.checked_pow(p)),
    };
    result.and_then(|v| u64::try_from(v).ok())
        .ok_or_else(|| "UnsignedInteger64 overflow".to_string())
}
