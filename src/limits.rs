// Types that are a built-in type with a narrower range: a value is checked
// when it is stored in one. "UnsignedInteger64" is a type of its own.
use crate::bytecode::Value;
use crate::text_ops;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Bit,
    Byte,
    Int8,
    Short,
    Word,
    Int32,
    UInt32,
    UInt64,
    Float32,
    AnsiChar,
    WideChar,
    ShortString,
    AnsiString,
}

use Limit::*;

// One table for both directions: name to type, and type to name
const ALL: [(&str, Limit); 13] = [
    ("Bit", Bit),
    ("Byte", Byte),
    ("Int8", Int8),
    ("Short", Short),
    ("Word", Word),
    ("Int32", Int32),
    ("UnsignedInteger32", UInt32),
    ("UnsignedInteger64", UInt64),
    ("Float32", Float32),
    ("AnsiCharacter", AnsiChar),
    ("WideCharacter", WideChar),
    ("ShortString", ShortString),
    ("AnsiString", AnsiString),
];

impl Limit {
    pub fn named(name: &str) -> Option<Limit> {
        ALL.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
    }

    pub fn name(self) -> &'static str {
        ALL.iter().find(|(_, l)| *l == self).map_or("?", |(n, _)| n)
    }

    /// The highest code of the two Char types
    pub fn last_code(self) -> u32 {
        if self == AnsiChar { 0xFF } else { 0xFFFF }
    }

    /// The lowest and highest Int it holds; None for the types that are not Ints
    pub fn range(self) -> Option<(i64, i64)> {
        Some(match self {
            Bit => (0, 1),
            Byte => (0, 255),
            Int8 => (i8::MIN.into(), i8::MAX.into()),
            Short => (i16::MIN.into(), i16::MAX.into()),
            Word => (0, u16::MAX.into()),
            Int32 => (i32::MIN.into(), i32::MAX.into()),
            UInt32 => (0, u32::MAX.into()),
            _ => return None,
        })
    }

    // The only place that knows each type's rules, used by the VM and by built
    // programs. Text that does not parse is null; a value out of range is an error
    /// The value as this type holds it. Text that is not such a number gives
    /// null; any other value that does not fit is an error.
    pub fn fit(self, value: Value) -> Result<Value, String> {
        let no = |shown: String, what: &str| {
            Err(format!("{shown} does not fit in {} ({what})", self.name()))
        };
        match (self, value) {
            (_, Value::Null) => Ok(Value::Null),
            (UInt64, Value::ULong(v)) => Ok(Value::ULong(v)),
            (UInt64, Value::Int(v)) => u64::try_from(v)
                .map(Value::ULong)
                .or_else(|_| no(v.to_string(), "0 or more")),
            (UInt64, Value::Str(s)) => Ok(text_ops::parse_unsigned(&s).map_or(Value::Null, Value::ULong)),
            (Float32, Value::Int(v)) => Float32.fit(Value::Float(v as f64)),
            (Float32, Value::Float(v)) => {
                let narrow = v as f32;
                if v.is_finite() && !narrow.is_finite() {
                    return no(format!("{v:?}"), "too large");
                }
                Ok(Value::Float(narrow.into()))
            }
            (Float32, Value::Str(s)) => Ok(s.trim().parse::<f32>().ok()
                .filter(|v| v.is_finite())
                .map_or(Value::Null, |v| Value::Float(v.into()))),
            (AnsiChar | WideChar, Value::Char(c)) => {
                text_ops::fit_char(c, self.name(), self.last_code()).map(Value::Char)
            }
            (ShortString, Value::Str(s)) => text_ops::fit_short_string(&s).map(|_| Value::Str(s)),
            (AnsiString, Value::Str(s)) => text_ops::fit_ansi_string(&s).map(|_| Value::Str(s)),
            (_, Value::Int(v)) => {
                let (low, high) = self.range().unwrap_or((i64::MIN, i64::MAX));
                if v < low || v > high {
                    return no(v.to_string(), &format!("{low} to {high}"));
                }
                Ok(Value::Int(v))
            }
            (_, Value::Str(s)) => {
                let (low, high) = self.range().unwrap_or((i64::MIN, i64::MAX));
                Ok(s.trim().parse().ok()
                    .filter(|v| (low..=high).contains(v))
                    .map_or(Value::Null, Value::Int))
            }
            _ => Err(format!("internal error: not a value for {}", self.name())),
        }
    }
}
