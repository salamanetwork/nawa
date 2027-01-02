// What each method of the runtime library takes and gives, as NIR types. The
// checker knows this from the source; code that arrives as NIR (a module from
// a file) is checked against this table. The "match" names every method, so a
// new one cannot be added without saying what it takes.
use crate::builtins::Builtin;
use crate::nir::Type;

// A value, when the parts that vary are given their names
fn optional(t: Type) -> Type {
    Type::Opt(Box::new(t))
}

fn array(t: Type) -> Type {
    Type::Array(Box::new(t))
}

// The element of an array or of a "List"
fn element(t: &Type) -> Option<Type> {
    match t {
        Type::Array(item) => Some((**item).clone()),
        Type::List => Some(optional(Type::Any)),
        _ => None,
    }
}

/// The type the call gives, or what is wrong with what it was given
pub fn check(builtin: Builtin, args: &[&Type]) -> Result<Type, &'static str> {
    use Builtin::*;
    use Type::{Bool, Char, Dec, Str, Void, F64, I64, U64};
    // Methods whose types are fixed
    let fixed = |wanted: &[Type], gives: Type| {
        match args.len() == wanted.len() && args.iter().zip(wanted).all(|(a, w)| *a == w) {
            true => Ok(gives),
            false => Err("wrong arguments"),
        }
    };
    let wrong = || Err("wrong arguments");
    match builtin {
        Contains | StartsWith | EndsWith => fixed(&[Str, Str], Bool),
        Split => fixed(&[Str, Str], array(Str)),
        Trim | ToUpper | ToLower => fixed(&[Str], Str),
        IndexOf => fixed(&[Str, Str], optional(I64)),
        Replace => fixed(&[Str, Str, Str], Str),
        Repeat => fixed(&[Str, I64], Str),
        PadLeft | PadRight => fixed(&[Str, I64, Char], Str),
        Join => match args {
            [list, Str] if element(list).is_some() => Ok(Str),
            _ => wrong(),
        },
        IsDigit | IsLetter | IsAlphanumeric | IsWhitespace => fixed(&[Char], Bool),
        Code => fixed(&[Char], I64),
        CharFrom => fixed(&[I64], optional(Char)),
        ToFixed => fixed(&[F64, I64], Str),
        Round => fixed(&[Dec, I64], Dec),
        DecimalFixed => fixed(&[Dec, I64], Str),
        DecimalAbs => fixed(&[Dec], Dec),
        Add => match args {
            [list, value] if element(list).as_ref() == Some(*value) => Ok(Void),
            _ => wrong(),
        },
        Has => match args {
            [list, value] if element(list).as_ref() == Some(*value) => Ok(Bool),
            _ => wrong(),
        },
        RemoveAt => match args {
            [list, at] if **at == I64 => element(list).ok_or("wrong arguments"),
            _ => wrong(),
        },
        RequireInside => match args {
            [list, a, b] if element(list) == Some(I64) && **a == I64 && **b == I64 => Ok(Void),
            _ => wrong(),
        },
        Sort => match args {
            [list] if element(list).is_some() => Ok(Void),
            _ => wrong(),
        },
        Abs => match args {
            [a @ (I64 | F64)] => Ok((*a).clone()),
            _ => wrong(),
        },
        Min | Max => match args {
            [a @ (I64 | F64), b] if a == b => Ok((*a).clone()),
            _ => wrong(),
        },
        Sqrt => fixed(&[F64], F64),
        Trig(6) => fixed(&[F64, F64], F64),
        Trig(_) => fixed(&[F64], F64),
        FloatIs(_) => fixed(&[F64], Bool),
        ApproxEqual => fixed(&[F64, F64], Bool),
        ReadLine => fixed(&[], optional(Str)),
        // It can write any value
        WriteLine => match args {
            [_] => Ok(Void),
            _ => wrong(),
        },
        ConsoleError => fixed(&[Str], Void),
        Read => fixed(&[Str], optional(Str)),
        Write | Append => fixed(&[Str, Str], Bool),
        ReadBytes => fixed(&[Str], optional(array(I64))),
        WriteBytes => fixed(&[Str, array(I64)], Bool),
        Exists | Delete | DirCreate | DirDelete | DirExists => fixed(&[Str], Bool),
        DirList => fixed(&[Str], optional(array(Str))),
        Run => fixed(&[Str, array(Str), I64], optional(array(Str))),
        MapHas | MapRemove => match args {
            [Type::Map(key, _), wanted] if **key == **wanted => Ok(Bool),
            _ => wrong(),
        },
        MapKeys => match args {
            [Type::Map(key, _)] => Ok(array((**key).clone())),
            _ => wrong(),
        },
        MapValues => match args {
            [Type::Map(_, value)] => Ok(array((**value).clone())),
            _ => wrong(),
        },
        // What "for x in ..." walks over
        Copy => match args {
            [Str] => Ok(array(Char)),
            [list] if element(list).is_some() => Ok((*list).clone()),
            _ => wrong(),
        },
        Collect => fixed(&[], Void),
        MemoryOwned => fixed(&[], I64),
        MemorySame => fixed(&[optional(Type::Any), optional(Type::Any)], Bool),
        OwnedMake => fixed(&[I64, I64], I64),
        OwnedFree => fixed(&[I64], Void),
        OwnedLend => fixed(&[I64, Bool], Void),
        OwnedBack => fixed(&[I64, Bool], Void),
        OwnedMoving => fixed(&[I64], Void),
        OwnedLoadInt => fixed(&[I64, I64], I64),
        OwnedLoadLong => fixed(&[I64, I64], U64),
        OwnedLoadFloat => fixed(&[I64, I64], F64),
        OwnedLoadBool => fixed(&[I64, I64], Bool),
        OwnedLoadChar => fixed(&[I64, I64], Char),
        OwnedStoreInt => fixed(&[I64, I64, I64], Void),
        OwnedStoreLong => fixed(&[I64, I64, U64], Void),
        OwnedStoreFloat => fixed(&[I64, I64, F64], Void),
        OwnedStoreBool => fixed(&[I64, I64, Bool], Void),
        OwnedStoreChar => fixed(&[I64, I64, Char], Void),
        MemoryUsed => fixed(&[], I64),
        MemoryLimit => fixed(&[I64], Void),
        EnvGet => fixed(&[Str], optional(Str)),
        EnvExit => fixed(&[I64], Void),
        TimeNow => fixed(&[], I64),
        TimeSleep => fixed(&[I64], Void),
        TaskStart => match args {
            [Type::Fn(params, returns)] if params.is_empty() && **returns == Void => Ok(Void),
            _ => wrong(),
        },
        TaskNumber => fixed(&[], I64),
        TaskPark | TaskWake => fixed(&[I64], Void),
        TaskPause => fixed(&[], Void),
    }
}

/// The method NIR calls "Owner.name", or one of the two the translator adds
pub fn named(name: &str) -> Option<Builtin> {
    match name {
        "copy" => Some(Builtin::Copy),
        "charfrom" => Some(Builtin::CharFrom),
        _ => name.split_once('.').and_then(|(owner, name)| Builtin::find(owner, name)),
    }
}
