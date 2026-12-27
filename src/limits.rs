// Types that are a built-in type with a narrower range: a value is checked
// when it is stored in one. "UnsignedInteger64" is a type of its own.
use crate::bytecode::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Bit,
    Byte,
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

const ALL: [(&str, Limit); 12] = [
    ("Bit", Bit),
    ("Byte", Byte),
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

    /// The lowest and highest Int it holds; None for the types that are not Ints
    pub fn range(self) -> Option<(i64, i64)> {
        Some(match self {
            Bit => (0, 1),
            Byte => (0, 255),
            Short => (i16::MIN.into(), i16::MAX.into()),
            Word => (0, u16::MAX.into()),
            Int32 => (i32::MIN.into(), i32::MAX.into()),
            UInt32 => (0, u32::MAX.into()),
            _ => return None,
        })
    }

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
            (UInt64, Value::Str(s)) => Ok(s.trim().parse().map_or(Value::Null, Value::ULong)),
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
                let last = if self == AnsiChar { 0xFF } else { 0xFFFF };
                if u32::from(c) > last {
                    return no(format!("'{c}'"), &format!("codes 0 to {last}"));
                }
                Ok(Value::Char(c))
            }
            (ShortString, Value::Str(s)) => {
                if s.chars().count() > 255 {
                    return no("this text".into(), "at most 255 characters");
                }
                Ok(Value::Str(s))
            }
            (AnsiString, Value::Str(s)) => match s.chars().find(|c| u32::from(*c) > 0xFF) {
                Some(c) => no(format!("'{c}'"), "codes 0 to 255"),
                None => Ok(Value::Str(s)),
            },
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
