// Exact decimal numbers: value = units / 10^scale.
// Every step is checked, so a result is either right or an error.
use std::cmp::Ordering;
use std::fmt;

pub const MAX_SCALE: u32 = 28;
const DIVISION_PLACES: u32 = 16;
const OVERFLOW: &str = "Decimal overflow";

#[derive(Debug, Clone, Copy)]
pub struct Decimal {
    units: i128,
    scale: u32, // Digits after the point; kept, so "19.90" stays "19.90"
}

type Answer = Result<Decimal, String>;

// Every operation returns an error instead of wrapping around: money must not be silently wrong
fn ten(power: u32) -> Result<i128, String> {
    10i128.checked_pow(power).ok_or_else(|| OVERFLOW.to_string())
}

fn checked(value: Option<i128>) -> Result<i128, String> {
    value.ok_or_else(|| OVERFLOW.to_string())
}

// Integer division cuts toward zero; comparing the rest with what is left of the divisor tells which way is nearer
// "units / divisor", halves going to the even neighbour or away from zero
fn rounded(units: i128, divisor: i128, to_even: bool) -> i128 {
    let (quotient, rest) = (units / divisor, (units % divisor).unsigned_abs());
    let other = divisor.unsigned_abs() - rest;
    let up = match rest.cmp(&other) {
        Ordering::Greater => true,
        Ordering::Equal => !to_even || quotient % 2 != 0,
        Ordering::Less => false,
    };
    if up && rest != 0 {
        quotient + units.signum() * divisor.signum()
    } else {
        quotient
    }
}

impl Decimal {
    pub fn from_int(value: i64) -> Decimal {
        Decimal { units: value.into(), scale: 0 }
    }

    /// "-12", "0.5": digits with an optional sign and point
    pub fn parse(text: &str) -> Option<Decimal> {
        let (sign, digits) = match text.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, text.strip_prefix('+').unwrap_or(text)),
        };
        let (whole, part) = match digits.split_once('.') {
            Some((w, p)) if !p.is_empty() => (w, p),
            Some(_) => return None,
            None => (digits, ""),
        };
        let digit = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty() || !digit(whole) || !digit(part) || part.len() > MAX_SCALE as usize {
            return None;
        }
        let units: i128 = format!("{whole}{part}").parse().ok()?;
        Some(Decimal { units: sign * units, scale: part.len() as u32 })
    }

    // 1.5 at scale 2 is units 150; two numbers must have one scale before adding
    // The same value with more digits after the point
    fn at(self, scale: u32) -> Result<i128, String> {
        checked(self.units.checked_mul(ten(scale - self.scale)?))
    }

    pub fn add(self, other: Decimal) -> Answer {
        let scale = self.scale.max(other.scale);
        let units = checked(self.at(scale)?.checked_add(other.at(scale)?))?;
        Ok(Decimal { units, scale })
    }

    pub fn sub(self, other: Decimal) -> Answer {
        self.add(other.negate()?)
    }

    pub fn negate(self) -> Answer {
        Ok(Decimal { units: checked(self.units.checked_neg())?, scale: self.scale })
    }

    pub fn abs(self) -> Answer {
        Ok(Decimal { units: checked(self.units.checked_abs())?, scale: self.scale })
    }

    pub fn mul(self, other: Decimal) -> Answer {
        let units = checked(self.units.checked_mul(other.units))?;
        let scale = self.scale + other.scale;
        if scale <= MAX_SCALE {
            return Ok(Decimal { units, scale });
        }
        Ok(Decimal { units: rounded(units, ten(scale - MAX_SCALE)?, true), scale: MAX_SCALE })
    }

    /// Up to 16 places (or as many as the operands have), halves to even;
    /// zeros at the end beyond the operands' places are dropped
    pub fn div(self, other: Decimal) -> Answer {
        if other.units == 0 {
            return Err("division by zero".into());
        }
        let keep = self.scale.max(other.scale);
        let scale = keep.max(DIVISION_PLACES);
        // Long division, one digit at a time, so big numbers do not overflow early
        let divisor = checked(other.units.checked_abs())?;
        let dividend = checked(self.units.checked_abs())?;
        let (mut quotient, mut rest) = (dividend / divisor, dividend % divisor);
        for _ in 0..(scale + other.scale - self.scale) {
            rest = checked(rest.checked_mul(10))?;
            quotient = checked(quotient.checked_mul(10).and_then(|q| q.checked_add(rest / divisor)))?;
            rest %= divisor;
        }
        match rest.cmp(&(divisor - rest)) {
            Ordering::Greater => quotient += 1,
            Ordering::Equal => quotient += quotient % 2,
            Ordering::Less => {}
        }
        let mut scale = scale;
        while scale > keep && quotient % 10 == 0 {
            quotient /= 10;
            scale -= 1;
        }
        let negative = (self.units < 0) != (other.units < 0);
        Ok(Decimal { units: if negative { -quotient } else { quotient }, scale })
    }

    pub fn rem(self, other: Decimal) -> Answer {
        if other.units == 0 {
            return Err("division by zero".into());
        }
        let scale = self.scale.max(other.scale);
        let units = checked(self.at(scale)?.checked_rem(other.at(scale)?))?;
        Ok(Decimal { units, scale })
    }

    /// Exactly "places" digits; halves go away from zero, as in shops
    pub fn round(self, places: u32) -> Answer {
        if places >= self.scale {
            return Ok(Decimal { units: self.at(places)?, scale: places });
        }
        Ok(Decimal { units: rounded(self.units, ten(self.scale - places)?, false), scale: places })
    }

    /// The whole part, or None if it does not fit an Int
    pub fn to_int(self) -> Option<i64> {
        i64::try_from(self.units / 10i128.pow(self.scale)).ok()
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Decimal) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Decimal {}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    // Whole parts first, then the fractions: this cannot overflow
    fn cmp(&self, other: &Decimal) -> Ordering {
        let split = |d: &Decimal| {
            let unit = 10i128.pow(d.scale);
            let fraction = (d.units % unit) * 10i128.pow(MAX_SCALE - d.scale);
            (d.units / unit, fraction)
        };
        split(self).cmp(&split(other))
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut digits = self.units.unsigned_abs().to_string();
        let scale = self.scale as usize;
        if scale > 0 {
            if digits.len() <= scale {
                digits = "0".repeat(scale + 1 - digits.len()) + &digits;
            }
            digits.insert(digits.len() - scale, '.');
        }
        let sign = if self.units < 0 { "-" } else { "" };
        write!(f, "{sign}{digits}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    #[test]
    fn exact_arithmetic() {
        assert_eq!(d("0.1").add(d("0.2")).unwrap().to_string(), "0.3");
        assert_eq!(d("19.99").mul(d("3")).unwrap().to_string(), "59.97");
        assert_eq!(d("10.00").div(d("4")).unwrap().to_string(), "2.50");
        assert_eq!(d("1").div(d("3")).unwrap().to_string(), "0.3333333333333333");
        assert_eq!(d("-2").div(d("3")).unwrap().to_string(), "-0.6666666666666667");
        assert_eq!(d("7.5").rem(d("2")).unwrap().to_string(), "1.5");
        assert_eq!(d("-0.05").to_string(), "-0.05");
        assert!(d("1.50") == d("1.5") && d("-1.5") < d("-1.4") && d("2") > d("1.999"));
    }

    #[test]
    fn rounding() {
        for (from, places, to) in [("2.675", 2, "2.68"), ("-2.5", 0, "-3"), ("2.5", 0, "3"),
                                   ("1.2", 3, "1.200"), ("0.004", 2, "0.00")] {
            assert_eq!(d(from).round(places).unwrap().to_string(), to, "{from}");
        }
    }

    #[test]
    fn limits() {
        let big = d("99999999999999999999999999999999999999");
        assert!(big.add(big).is_err() && big.mul(big).is_err() && big.div(d("0.1")).is_err());
        assert!(d("1").div(d("0")).is_err());
        for bad in ["", ".5", "1.", "1.2.3", "abc", "1e3", "0.00000000000000000000000000001"] {
            assert!(Decimal::parse(bad).is_none(), "{bad}");
        }
    }
}
