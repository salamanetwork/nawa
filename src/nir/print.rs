// The text of NIR, for "nawa ir" and for tests
use super::*;
use std::fmt::Write;

pub fn module(m: &Module) -> String {
    m.functions.iter()
        .filter(|f| !f.external && !f.library)
        .map(|f| function(m, f))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn ty(m: &Module, t: &Type) -> String {
    let each = |list: &[Type]| list.iter().map(|t| ty(m, t)).collect::<Vec<_>>().join(", ");
    match t {
        Type::Void => "void".into(),
        Type::I64 => "i64".into(),
        Type::U64 => "u64".into(),
        Type::F64 => "f64".into(),
        Type::F32 => "f32".into(),
        Type::Bool => "bool".into(),
        Type::Char => "char".into(),
        Type::Dec => "dec".into(),
        Type::Str => "str".into(),
        Type::Obj(class) => format!("obj {}", m.classes.get(*class).map_or("?", |c| &c.name)),
        Type::Iface(name) => format!("iface {name}"),
        Type::Array(inner) => format!("array {}", ty(m, inner)),
        Type::Map(key, value) => format!("map {} {}", ty(m, key), ty(m, value)),
        Type::Tuple(items) => format!("tuple ({})", each(items)),
        Type::List => "list".into(),
        Type::Fn(params, returns) => format!("fn ({}) -> {}", each(params), ty(m, returns)),
        Type::Opt(inner) => format!("opt {}", ty(m, inner)),
        Type::Any => "any".into(),
    }
}

fn regs(list: &[Reg]) -> String {
    list.iter().map(|r| format!("%{}", r.0)).collect::<Vec<_>>().join(", ")
}

fn callee(m: &Module, c: &Callee) -> String {
    match c {
        Callee::Function(i) => m.functions.get(*i).map_or("?".into(), |f| f.name.clone()),
        Callee::Virtual(class, slot) => {
            format!("virtual {} #{slot}", m.classes.get(*class).map_or("?", |c| &c.name))
        }
        Callee::Interface(name) => format!("interface {name}"),
        Callee::Value(r) => format!("value %{}", r.0),
    }
}

fn operation(m: &Module, f: &Function, result: Option<Reg>, op: &Op) -> String {
    // Operations name the type they work on: "add.i64", "lt.str"
    let of = |r: &Reg| f.regs.get(r.0).map_or("?".into(), |t| ty(m, t).replace(' ', "."));
    let out = result.map_or(String::new(), |r| of(&r));
    let local = |i: &usize| f.locals.get(*i).map_or("?", |(n, _)| n.as_str()).to_string();
    let one = |name: &str, r: &Reg| format!("{name} %{}", r.0);
    match op {
        Op::Const(c) => match c {
            Const::Int(v) => format!("const.i64 {v}"),
            Const::UInt(v) => format!("const.u64 {v}"),
            Const::Float(v) => format!("const.{out} {v:?}"),
            Const::Bool(v) => format!("const.bool {v}"),
            Const::Char(v) => format!("const.char {v:?}"),
            Const::Str(v) => format!("const.str {v:?}"),
            Const::Dec(v) => format!("const.dec {v}"),
            Const::Null(t) => format!("null.{}", ty(m, t).replace(' ', ".")),
        },
        Op::Load(l) => format!("load ${}", local(l)),
        Op::Store(l, r) => format!("store ${}, %{}", local(l), r.0),
        Op::Clear(l) => format!("clear ${}", local(l)),
        Op::LoadStatic(s) => format!("loadstatic {}", m.statics.get(*s).map_or("?", |x| &x.0)),
        Op::StoreStatic(s, r) => {
            format!("storestatic {}, %{}", m.statics.get(*s).map_or("?", |x| &x.0), r.0)
        }
        Op::Binary(o, a, b) => {
            format!("{}.{} %{}, %{}", format!("{o:?}").to_lowercase(), of(a), a.0, b.0)
        }
        Op::Compare(o, a, b) => {
            format!("{}.{} %{}, %{}", format!("{o:?}").to_lowercase(), of(a), a.0, b.0)
        }
        Op::Unary(o, r) => format!("{}.{} %{}", format!("{o:?}").to_lowercase(), of(r), r.0),
        Op::Fit(limit, r) => format!("fit {}, %{}", limit.name(), r.0),
        Op::Convert(r) => format!("convert.{out} %{}", r.0),
        Op::ToString(r) => one("tostring", r),
        Op::Concat(list) => format!("concat {}", regs(list)),
        Op::Wrap(r) => format!("wrap.{out} %{}", r.0),
        Op::Unwrap(r) => format!("unwrap.{out} %{}", r.0),
        Op::IsNull(r) => one("isnull", r),
        Op::Is(r, t) => format!("is %{}, {}", r.0, ty(m, t)),
        Op::New(class) => format!("new {}", m.classes.get(*class).map_or("?", |c| &c.name)),
        Op::GetField(o, i) => format!("getfield %{}, #{i}", o.0),
        Op::SetField(o, i, v) => format!("setfield %{}, #{i}, %{}", o.0, v.0),
        Op::NewArray(list) => format!("newarray [{}]", regs(list)),
        Op::NewList(list) => format!("newlist [{}]", regs(list)),
        Op::NewMap(pairs) => {
            let text: Vec<String> = pairs.iter()
                .map(|(k, v)| format!("%{}: %{}", k.0, v.0))
                .collect();
            format!("newmap [{}]", text.join(", "))
        }
        Op::NewTuple(list) => format!("newtuple ({})", regs(list)),
        Op::TupleGet(t, i) => format!("tupleget %{}, #{i}", t.0),
        Op::Index(w, k) => format!("index %{}, %{}", w.0, k.0),
        Op::SetIndex(w, k, v) => format!("setindex %{}, %{}, %{}", w.0, k.0, v.0),
        Op::Slice(w, a, b, inclusive) => {
            let dots = if *inclusive { ".." } else { "..<" };
            format!("slice %{}, %{}{dots}%{}", w.0, a.0, b.0)
        }
        Op::Len(r) => one("len", r),
        Op::Closure(i, list) => {
            format!("closure {} [{}]", callee(m, &Callee::Function(*i)), regs(list))
        }
        Op::Call(target, args) => format!("call {}({})", callee(m, target), regs(args)),
        Op::Native(name, args) => format!("native {name}({})", regs(args)),
        Op::Check(kind, r) => one(&format!("{kind:?}").to_lowercase(), r),
        Op::CheckEqual(a, b) => format!("asserteq %{}, %{}", a.0, b.0),
        Op::Caught => "caught".into(),
        Op::HoldTrace => "hold trace".into(),
        Op::RestoreTrace => "restore trace".into(),
        Op::Args => "args".into(),
        Op::CheckInvariant => "checkinvariant".into(),
    }
}

pub fn function(m: &Module, f: &Function) -> String {
    let mut text = String::new();
    let params: Vec<String> = f.params.iter()
        .map(|r| format!("%{}: {}", r.0, f.regs.get(r.0).map_or("?".into(), |t| ty(m, t))))
        .collect();
    let _ = writeln!(text, "fn {}({}) -> {}", f.name, params.join(", "), ty(m, &f.returns));
    if !f.locals.is_empty() {
        let locals: Vec<String> = f.locals.iter()
            .map(|(n, t)| format!("${n}: {}", ty(m, t)))
            .collect();
        let _ = writeln!(text, "  locals {}", locals.join(", "));
    }
    for (number, block) in f.blocks.iter().enumerate() {
        let _ = writeln!(text, "b{number}:");
        for inst in &block.code {
            let result = inst.result.map_or(String::new(), |r| format!("%{} = ", r.0));
            let _ = writeln!(text, "  {result}{}", operation(m, f, inst.result, &inst.op));
        }
        let end = match &block.end {
            None => "<open>".to_string(),
            Some(Terminator::Jump(b)) => format!("jump b{}", b.0),
            Some(Terminator::Branch(r, a, b)) => format!("branch %{} ? b{} : b{}", r.0, a.0, b.0),
            Some(Terminator::Return(None)) => "ret".into(),
            Some(Terminator::Return(Some(r))) => format!("ret %{}", r.0),
            Some(Terminator::Throw(r, to)) | Some(Terminator::Rethrow(r, to)) => {
                let word = match &block.end {
                    Some(Terminator::Throw(..)) => "throw",
                    _ => "rethrow",
                };
                let to = to.map_or(String::new(), |b| format!(" -> b{}", b.0));
                format!("{word} %{}{to}", r.0)
            }
            Some(Terminator::MissingReturn) => "missingreturn".into(),
            Some(Terminator::Invoke { result, callee: target, args, ok, error }) => {
                let out = result.map_or(String::new(), |r| format!("%{} = ", r.0));
                format!("{out}invoke {}({}) -> ok b{}, error b{}",
                    callee(m, target), regs(args), ok.0, error.0)
            }
        };
        let _ = writeln!(text, "  {end}");
    }
    text
}
