// What the methods of String, Char, Float and Math do, and the checks of the
// narrower text types. The VM and the runtime of built programs both use this,
// so the two cannot differ.
use crate::text::Text;

/// Text built in one step has a limit, so a wrong number is an error, not a crash
pub fn room(bytes: usize) -> Result<(), String> {
    if bytes > 100_000_000 {
        return Err("the text would be longer than 100 million bytes".into());
    }
    Ok(())
}

pub fn position(index: i64, length: usize) -> Result<usize, String> {
    usize::try_from(index).ok()
        .filter(|i| *i < length)
        .ok_or_else(|| format!("index {index} is out of range (length {length})"))
}

/// The places a slice covers, the end not included
pub fn slice_range(from: i64, to: i64, inclusive: bool, length: usize) -> Result<(usize, usize), String> {
    let end = if inclusive { to.checked_add(1) } else { Some(to) };
    let start = usize::try_from(from).ok().filter(|s| *s <= length);
    let end = end.and_then(|e| usize::try_from(e).ok()).filter(|e| *e <= length);
    match (start, end) {
        (Some(start), Some(end)) if start <= end => Ok((start, end)),
        _ => {
            let dots = if inclusive { ".." } else { "..<" };
            Err(format!("slice {from}{dots}{to} is out of range (length {length})"))
        }
    }
}

pub fn char_at(text: &Text, index: i64) -> Result<char, String> {
    usize::try_from(index).ok()
        .and_then(|i| text.char_at(i))
        .ok_or_else(|| format!("index {index} is out of range (length {})", text.count()))
}

pub fn slice(text: &Text, from: i64, to: i64, inclusive: bool) -> Result<Text, String> {
    let (start, end) = slice_range(from, to, inclusive, text.count())?;
    Ok(text.part(start, end))
}

pub fn replace(text: &str, old: &str, new: &str) -> Result<String, String> {
    if old.is_empty() {
        return Err("'replace' needs some text to look for".into());
    }
    let times = text.matches(old).count();
    room(text.len().saturating_add(times.saturating_mul(new.len())))?;
    Ok(text.replace(old, new))
}

pub fn repeat(text: &str, count: i64) -> Result<String, String> {
    let count = usize::try_from(count).map_err(|_| format!("'repeat' takes 0 or more, not {count}"))?;
    room(text.len().saturating_mul(count))?;
    Ok(text.repeat(count))
}

pub fn pad(text: &str, width: i64, fill: char, left: bool) -> Result<String, String> {
    let width = usize::try_from(width).unwrap_or(0);
    let missing = width.saturating_sub(text.chars().count());
    room(missing.saturating_mul(fill.len_utf8()).saturating_add(text.len()))?;
    let padding: String = std::iter::repeat(fill).take(missing).collect();
    Ok(if left { format!("{padding}{text}") } else { format!("{text}{padding}") })
}

pub fn to_fixed(value: f64, digits: i64) -> Result<String, String> {
    match digits {
        0..=17 => Ok(format!("{value:.0$}", digits as usize)),
        _ => Err(format!("'toFixed' takes 0 to 17, not {digits}")),
    }
}

// The trigonometric functions of Math, by number: sin, cos, tan, asin, acos,
// atan, atan2(a, b). Angles are in radians. "asin" and "acos" refuse a value
// outside -1 to 1, as "sqrt" refuses a negative one; NaN stays NaN
pub fn trig(code: i64, a: f64, b: f64) -> Result<f64, String> {
    if (code == 3 || code == 4) && (a < -1.0 || a > 1.0) {
        let name = if code == 3 { "asin" } else { "acos" };
        return Err(format!("'{name}' needs a number from -1 to 1: {a:?}"));
    }
    Ok(match code {
        0 => a.sin(),
        1 => a.cos(),
        2 => a.tan(),
        3 => a.asin(),
        4 => a.acos(),
        5 => a.atan(),
        _ => a.atan2(b),
    })
}

// What kind of Float: 0 asks "is it NaN", 1 "infinite", 2 "finite"
pub fn float_is(code: i64, value: f64) -> bool {
    match code {
        0 => value.is_nan(),
        1 => value.is_infinite(),
        _ => value.is_finite(),
    }
}

pub fn sqrt(value: f64) -> Result<f64, String> {
    if value >= 0.0 {
        Ok(value.sqrt())
    } else {
        Err(format!("'sqrt' of a negative number: {value:?}"))
    }
}

// Close enough, relative to the size of the numbers
pub fn approx_equal(a: f64, b: f64) -> bool {
    const ABSOLUTE: f64 = 1e-12; // For values near zero
    const RELATIVE: f64 = 1e-9;
    if a == b {
        return true; // Also covers equal infinities
    }
    let difference = (a - b).abs();
    difference.is_finite() && difference <= ABSOLUTE.max(RELATIVE * a.abs().max(b.abs()))
}

fn does_not_fit(shown: &str, name: &str, what: &str) -> String {
    format!("{shown} does not fit in {name} ({what})")
}

/// For AnsiCharacter and WideCharacter: "last" is the highest code
pub fn fit_char(c: char, name: &str, last: u32) -> Result<char, String> {
    if u32::from(c) > last {
        return Err(does_not_fit(&format!("'{c}'"), name, &format!("codes 0 to {last}")));
    }
    Ok(c)
}

pub fn fit_short_string(text: &str) -> Result<(), String> {
    if text.chars().count() > 255 {
        return Err(does_not_fit("this text", "ShortString", "at most 255 characters"));
    }
    Ok(())
}

pub fn fit_ansi_string(text: &str) -> Result<(), String> {
    match text.chars().find(|c| u32::from(*c) > 0xFF) {
        Some(c) => Err(does_not_fit(&format!("'{c}'"), "AnsiString", "codes 0 to 255")),
        None => Ok(()),
    }
}

// "Int(s)" and the like give null for text that is not such a number
pub fn parse_int(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

pub fn parse_unsigned(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

// "Float(s)" reads back everything that a Float is printed as, so that a Float
// survives being written as text. Of the values that are not numbers, only the
// three printed spellings are accepted
pub fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim();
    match text {
        "inf" => return Some(f64::INFINITY),
        "-inf" => return Some(f64::NEG_INFINITY),
        "NaN" => return Some(f64::NAN),
        _ => {}
    }
    let value: f64 = text.parse().ok().filter(|v: &f64| v.is_finite())?;
    // As with a literal: too small to be told from 0 is not 0
    let digits = text.split(['e', 'E']).next().unwrap_or("");
    if value == 0.0 && digits.chars().any(|c| matches!(c, '1'..='9')) {
        return None;
    }
    Some(value)
}

/// The character where "part" starts
pub fn index_of(text: &str, part: &str) -> Option<i64> {
    text.find(part).map(|at| text[..at].chars().count() as i64)
}
