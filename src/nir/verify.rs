// Checks that NIR is well formed, so a wrong lowering is found where it is
// made and not as strange behaviour later
use super::*;
use std::collections::BTreeSet;

// Checks: every block ends, registers are made before use on every path, types agree
pub fn module(m: &Module) -> Result<(), String> {
    for f in m.functions.iter().filter(|f| !f.external) {
        function(m, f).map_err(|e| format!("in '{}': {e}", f.name))?;
    }
    Ok(())
}

fn targets(end: &Terminator) -> Vec<BlockId> {
    match end {
        Terminator::Jump(b) => vec![*b],
        Terminator::Branch(_, a, b) => vec![*a, *b],
        Terminator::Return(_) | Terminator::MissingReturn => Vec::new(),
        Terminator::Throw(_, to) | Terminator::Rethrow(_, to) => to.iter().copied().collect(),
        Terminator::Invoke { ok, error, .. } => vec![*ok, *error],
    }
}

// At a join only what is known on all the ways in stays known
// What is surely there at some point: registers made and locals stored
#[derive(Clone, PartialEq)]
struct Known {
    regs: Bits,
    locals: Bits,
}

impl Known {
    fn meet(&mut self, other: &Known) {
        self.regs.meet(&other.regs);
        self.locals.meet(&other.locals);
    }
}

// A set of small numbers, one bit for each. Every block keeps one, so a long
// function needs it to be this small (a tree of numbers took gigabytes)
#[derive(Clone, PartialEq)]
struct Bits(Vec<u64>);

impl Bits {
    fn empty(size: usize) -> Bits {
        Bits(vec![0; size.div_ceil(64)])
    }

    fn insert(&mut self, n: usize) {
        if let Some(word) = self.0.get_mut(n / 64) {
            *word |= 1 << (n % 64);
        }
    }

    fn contains(&self, n: usize) -> bool {
        self.0.get(n / 64).is_some_and(|word| word & (1 << (n % 64)) != 0)
    }

    // Keeps only what is in both
    fn meet(&mut self, other: &Bits) {
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a &= b);
    }
}

fn function(m: &Module, f: &Function) -> Result<(), String> {
    if f.blocks.is_empty() {
        return Err("no blocks".into());
    }
    let mut made = BTreeSet::new();
    for r in &f.params {
        made.insert(*r);
    }
    for (number, block) in f.blocks.iter().enumerate() {
        let end = block.end.as_ref().ok_or_else(|| format!("b{number} has no end"))?;
        if let Some(to) = targets(end).iter().find(|t| t.0 >= f.blocks.len()) {
            return Err(format!("b{number} jumps to b{}, which is not there", to.0));
        }
        let invoked = match end {
            Terminator::Invoke { result, .. } => *result,
            _ => None,
        };
        for r in block.code.iter().filter_map(|i| i.result).chain(invoked) {
            if r.0 >= f.regs.len() {
                return Err(format!("%{} has no type", r.0));
            }
            if !made.insert(r) {
                return Err(format!("%{} is made twice", r.0));
            }
        }
    }
    let entry = flow(f);
    for (number, block) in f.blocks.iter().enumerate() {
        // A block nothing reaches is not run, and has nothing to check against
        let Some(mut known) = entry[number].clone() else {
            continue;
        };
        for inst in &block.code {
            check_inst(m, f, &known, inst)
                .map_err(|e| format!("b{number}, line {}: {e}", inst.line))?;
            if let Some(made) = inst.result {
                known.regs.insert(made.0);
            }
            if let Op::Store(local, _) | Op::Clear(local) = inst.op {
                known.locals.insert(local);
            }
        }
        if let Some(end) = &block.end {
            check_end(m, f, &known, end).map_err(|e| format!("b{number}: {e}"))?;
        }
    }
    Ok(())
}

// Repeats until nothing changes, because loops feed back into their own start
// What is known on entry to each block that can be reached
fn flow(f: &Function) -> Vec<Option<Known>> {
    let mut entry: Vec<Option<Known>> = vec![None; f.blocks.len()];
    // As many bits as the largest number a local has
    let locals = f.blocks.iter().flat_map(|b| &b.code).filter_map(|i| match i.op {
        Op::Store(local, _) | Op::Clear(local) => Some(local + 1),
        _ => None,
    });
    let mut first = Known { regs: Bits::empty(f.regs.len()), locals: Bits::empty(locals.max().unwrap_or(0)) };
    f.params.iter().for_each(|r| first.regs.insert(r.0));
    entry[0] = Some(first);
    let mut work = vec![0];
    while let Some(number) = work.pop() {
        let Some(mut out) = entry[number].clone() else {
            continue;
        };
        let block = &f.blocks[number];
        for inst in &block.code {
            if let Some(made) = inst.result {
                out.regs.insert(made.0);
            }
            if let Op::Store(local, _) | Op::Clear(local) = inst.op {
                out.locals.insert(local);
            }
        }
        let Some(end) = &block.end else {
            continue;
        };
        for to in targets(end) {
            let mut arriving = out.clone();
            if let Terminator::Invoke { result, ok, .. } = end {
                if *ok == to {
                    if let Some(made) = result {
                        arriving.regs.insert(made.0);
                    }
                }
            }
            let next = match &entry[to.0] {
                Some(old) => {
                    let mut both = old.clone();
                    both.meet(&arriving);
                    both
                }
                None => arriving,
            };
            if entry[to.0].as_ref() != Some(&next) {
                entry[to.0] = Some(next);
                work.push(to.0);
            }
        }
    }
    entry
}

struct Types<'a> {
    m: &'a Module,
    f: &'a Function,
    known: &'a Known,
}

impl Types<'_> {
    fn of(&self, r: Reg) -> Result<&Type, String> {
        if !self.known.regs.contains(r.0) {
            return Err(format!("%{} is used before it is made", r.0));
        }
        self.f.regs.get(r.0).ok_or_else(|| format!("%{} has no type", r.0))
    }

    fn want(&self, r: Reg, wanted: &Type) -> Result<(), String> {
        let found = self.of(r)?;
        if found == wanted {
            return Ok(());
        }
        Err(format!("%{} is {}, not {}", r.0, self.show(found), self.show(wanted)))
    }

    fn show(&self, t: &Type) -> String {
        super::print::ty(self.m, t)
    }

    fn class(&self, index: usize) -> Result<&Class, String> {
        self.m.classes.get(index).ok_or_else(|| "no such class".to_string())
    }

    fn field(&self, object: Reg, index: usize) -> Result<&Type, String> {
        let Type::Obj(class) = self.of(object)? else {
            return Err(format!("%{} is not an object", object.0));
        };
        self.class(*class)?.fields.get(index).map(|(_, t)| t)
            .ok_or_else(|| "no such field".to_string())
    }

    // What "where[key]" takes and holds
    fn element(&self, whole: Reg, key: Reg) -> Result<Type, String> {
        match self.of(whole)?.clone() {
            Type::Array(item) => {
                self.want(key, &Type::I64)?;
                Ok(*item)
            }
            Type::Str => {
                self.want(key, &Type::I64)?;
                Ok(Type::Char)
            }
            Type::List => {
                self.want(key, &Type::I64)?;
                Ok(Type::Opt(Box::new(Type::Any)))
            }
            Type::Map(k, v) => {
                self.want(key, &k)?;
                // A value that may be null stays so: there is no "opt opt"
                Ok(if matches!(*v, Type::Opt(_)) { *v } else { Type::Opt(v) })
            }
            other => Err(format!("{} cannot be indexed", self.show(&other))),
        }
    }

    // The parameters and result of what is called
    fn call(&self, callee: &Callee, args: &[Reg]) -> Result<Type, String> {
        let (params, returns): (Vec<Type>, Type) = match callee {
            Callee::Function(index) => signature(self.m, *index)?,
            Callee::Virtual(class, slot) => {
                let index = *self.class(*class)?.methods.get(*slot).ok_or("no such method")?;
                let (mut params, returns) = signature(self.m, index)?;
                // An object of a subclass may be passed as "self"
                if let (Some(first), Some(&given)) = (params.first_mut(), args.first()) {
                    *first = self.of(given)?.clone();
                }
                (params, returns)
            }
            Callee::Value(r) => match self.of(*r)? {
                Type::Fn(params, returns) => (params.clone(), (**returns).clone()),
                other => return Err(format!("{} cannot be called", self.show(other))),
            },
            // Which class answers is only known when it runs
            Callee::Interface(_) => {
                for &a in args {
                    self.of(a)?;
                }
                return Ok(Type::Any);
            }
        };
        if params.len() != args.len() {
            return Err(format!("{} arguments for {}", args.len(), params.len()));
        }
        for (&given, wanted) in args.iter().zip(&params) {
            self.want(given, wanted)?;
        }
        Ok(returns)
    }
}

fn signature(m: &Module, index: usize) -> Result<(Vec<Type>, Type), String> {
    let f = m.functions.get(index).ok_or("no such function")?;
    let params = f.params.iter()
        .map(|r| f.regs.get(r.0).cloned().ok_or_else(|| "parameter without a type".to_string()))
        .collect::<Result<_, _>>()?;
    Ok((params, f.returns.clone()))
}

fn descends(m: &Module, class: usize, from: usize) -> bool {
    let mut current = m.classes.get(class);
    let mut at = class;
    while let Some(c) = current {
        if at == from {
            return true;
        }
        let Some(parent) = c.parent else {
            return false;
        };
        at = parent;
        current = m.classes.get(parent);
    }
    false
}

fn number(t: &Type) -> bool {
    matches!(t, Type::I64 | Type::U64 | Type::F64 | Type::Dec)
}

fn check_inst(m: &Module, f: &Function, known: &Known, inst: &Inst) -> Result<(), String> {
    let t = Types { m, f, known };
    let result = inst.result.and_then(|r| f.regs.get(r.0));
    // What the instruction gives; None: it gives nothing
    let gives: Option<Type> = match &inst.op {
        Op::Const(c) => Some(match c {
            Const::Int(_) => Type::I64,
            Const::UInt(_) => Type::U64,
            Const::Float(_) => match result {
                Some(Type::F32) => Type::F32,
                _ => Type::F64,
            },
            Const::Bool(_) => Type::Bool,
            Const::Char(_) => Type::Char,
            Const::Str(_) => Type::Str,
            Const::Dec(_) => Type::Dec,
            Const::Null(inner) => Type::Opt(Box::new(inner.clone())),
        }),
        Op::Load(l) => {
            let (name, ty) = f.locals.get(*l).ok_or("no such local")?;
            if !known.locals.contains(*l) {
                return Err(format!("${name} is read before it is stored"));
            }
            Some(ty.clone())
        }
        Op::Clear(l) => {
            f.locals.get(*l).ok_or("no such local")?;
            None
        }
        Op::Store(l, r) => {
            let (_, ty) = f.locals.get(*l).ok_or("no such local")?;
            t.want(*r, ty)?;
            None
        }
        Op::LoadStatic(s) => Some(m.statics.get(*s).ok_or("no such static")?.1.clone()),
        Op::StoreStatic(s, r) => {
            t.want(*r, &m.statics.get(*s).ok_or("no such static")?.1)?;
            None
        }
        Op::Binary(op, a, b) => {
            let ty = t.of(*a)?.clone();
            t.want(*b, &ty)?;
            let fits = match op {
                BinOp::Add => number(&ty) || ty == Type::Str,
                BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => number(&ty),
                BinOp::Pow => matches!(ty, Type::I64 | Type::U64 | Type::F64),
                _ => matches!(ty, Type::I64 | Type::U64),
            };
            if !fits {
                return Err(format!("{op:?} does not work on {}", t.show(&ty)));
            }
            Some(ty)
        }
        Op::Compare(op, a, b) => {
            let ty = t.of(*a)?.clone();
            t.want(*b, &ty)?;
            if !matches!(op, CmpOp::Eq | CmpOp::Ne)
                && !(number(&ty) || matches!(ty, Type::Char | Type::Str))
            {
                return Err(format!("{} has no order", t.show(&ty)));
            }
            Some(Type::Bool)
        }
        Op::Unary(op, r) => {
            let ty = t.of(*r)?.clone();
            let fits = match op {
                UnOp::Not => ty == Type::Bool,
                UnOp::Neg => matches!(ty, Type::I64 | Type::F64 | Type::Dec),
                UnOp::BitNot => matches!(ty, Type::I64 | Type::U64),
            };
            if !fits {
                return Err(format!("{op:?} does not work on {}", t.show(&ty)));
            }
            Some(ty)
        }
        Op::Fit(limit, r) => {
            let found = t.of(*r)?;
            let out = crate::nir::lower::fitted(*limit, found);
            let base = match &out {
                Type::Opt(inner) => &**inner,
                other => other,
            };
            let from = match found {
                Type::Opt(inner) => &**inner,
                other => other,
            };
            // Besides its own type: text, and an Int where it is widened
            let widened = matches!(limit, Limit::UInt64 | Limit::Float32) && *from == Type::I64;
            if from != base && *from != Type::Str && !widened {
                return Err(format!("{} cannot fit {}", t.show(from), limit.name()));
            }
            Some(out)
        }
        Op::Convert(r) => {
            t.of(*r)?;
            Some(result.ok_or("a conversion needs a result")?.clone())
        }
        Op::ToString(r) => {
            t.of(*r)?;
            Some(Type::Str)
        }
        Op::Concat(list) => {
            for r in list {
                t.want(*r, &Type::Str)?;
            }
            Some(Type::Str)
        }
        Op::Wrap(r) => {
            let inner = t.of(*r)?;
            match result {
                Some(Type::Any) => Some(Type::Any),
                Some(Type::Opt(wanted)) if **wanted == *inner => result.cloned(),
                // A map that holds "opt V" is not lowered, so this is exact
                Some(Type::Opt(wanted)) if **wanted == Type::Any => result.cloned(),
                Some(Type::Obj(parent)) if matches!(inner, Type::Obj(c) if descends(m, *c, *parent)) => {
                    result.cloned()
                }
                // Which classes implement an interface is not in the module
                Some(Type::Iface(_)) if matches!(inner, Type::Obj(_) | Type::Iface(_)) => result.cloned(),
                Some(wanted) if erases(inner, wanted) => result.cloned(),
                _ => return Err(format!("cannot wrap {}", t.show(inner))),
            }
        }
        Op::Unwrap(r) => match (t.of(*r)?, result) {
            (Type::Any, Some(ty)) => Some(ty.clone()),
            // "is" has shown which class it is
            (Type::Obj(_) | Type::Iface(_), Some(ty @ (Type::Obj(_) | Type::Iface(_)))) => {
                Some(ty.clone())
            }
            (Type::Opt(inner), Some(ty)) if **inner == *ty => Some(ty.clone()),
            (other, Some(ty)) if erases(ty, other) => Some(ty.clone()),
            (other, _) => return Err(format!("cannot unwrap {}", t.show(other))),
        },
        Op::IsNull(r) => match t.of(*r)? {
            Type::Opt(_) => Some(Type::Bool),
            other => return Err(format!("{} is never null", t.show(other))),
        },
        Op::Is(r, _) => {
            t.of(*r)?;
            Some(Type::Bool)
        }
        Op::New(class) => {
            t.class(*class)?;
            Some(Type::Obj(*class))
        }
        Op::GetField(o, i) => Some(t.field(*o, *i)?.clone()),
        Op::SetField(o, i, v) => {
            t.want(*v, t.field(*o, *i)?)?;
            None
        }
        Op::NewArray(list) => {
            let Some(Type::Array(item)) = result else {
                return Err("newarray gives an array".into());
            };
            for r in list {
                t.want(*r, item)?;
            }
            result.cloned()
        }
        Op::NewList(list) => {
            for r in list {
                t.want(*r, &Type::Opt(Box::new(Type::Any)))?;
            }
            Some(Type::List)
        }
        Op::NewMap(pairs) => {
            let Some(Type::Map(key, value)) = result else {
                return Err("newmap gives a map".into());
            };
            for (k, v) in pairs {
                t.want(*k, key)?;
                t.want(*v, value)?;
            }
            result.cloned()
        }
        Op::NewTuple(list) => {
            let types = list.iter().map(|r| t.of(*r).cloned()).collect::<Result<_, _>>()?;
            Some(Type::Tuple(types))
        }
        Op::TupleGet(r, i) => match t.of(*r)? {
            Type::Tuple(items) => Some(items.get(*i).ok_or("no such place")?.clone()),
            other => return Err(format!("{} is not a tuple", t.show(other))),
        },
        Op::Index(w, k) => Some(t.element(*w, *k)?),
        Op::SetIndex(w, k, v) => {
            let element = t.element(*w, *k)?;
            let held = match t.of(*w)? {
                // A map holds "V", though reading it may give "opt V"
                Type::Map(_, value) => (**value).clone(),
                Type::Str => return Err("a str cannot be changed".into()),
                _ => element,
            };
            t.want(*v, &held)?;
            None
        }
        Op::Slice(w, a, b, _) => {
            t.want(*a, &Type::I64)?;
            t.want(*b, &Type::I64)?;
            match t.of(*w)? {
                ty @ (Type::Str | Type::Array(_) | Type::List) => Some(ty.clone()),
                other => return Err(format!("{} cannot be sliced", t.show(other))),
            }
        }
        Op::Len(r) => match t.of(*r)? {
            Type::Str | Type::Array(_) | Type::List | Type::Map(..) => Some(Type::I64),
            other => return Err(format!("{} has no length", t.show(other))),
        },
        Op::Closure(index, captures) => {
            let (params, returns) = signature(m, *index)?;
            if captures.len() > params.len() {
                return Err("more captures than parameters".into());
            }
            for (r, wanted) in captures.iter().zip(&params) {
                t.want(*r, wanted)?;
            }
            Some(Type::Fn(params[captures.len()..].to_vec(), Box::new(returns)))
        }
        Op::Call(callee, args) => match t.call(callee, args)? {
            Type::Void => None,
            _ if matches!(callee, Callee::Interface(_)) => result.cloned(),
            returns => Some(returns),
        },
        // The runtime library's own signatures are not repeated here
        Op::Native(_, args) => {
            for r in args {
                t.of(*r)?;
            }
            result.cloned()
        }
        Op::Check(_, r) => {
            t.want(*r, &Type::Bool)?;
            None
        }
        Op::CheckEqual(a, b) => {
            let ty = t.of(*a)?.clone();
            t.want(*b, &ty)?;
            None
        }
        Op::CheckInvariant | Op::HoldTrace | Op::RestoreTrace => None,
        Op::Args => Some(Type::Array(Box::new(Type::Str))),
        Op::Caught => match result {
            Some(Type::Obj(_)) => result.cloned(),
            _ => return Err("an error is an object".into()),
        },
    };
    match (gives, result) {
        (None, None) => Ok(()),
        (Some(given), Some(wanted)) if given == *wanted => Ok(()),
        (Some(given), Some(wanted)) => {
            Err(format!("gives {}, but the result is {}", t.show(&given), t.show(wanted)))
        }
        (Some(_), None) => Err("the value has no register".into()),
        (None, Some(_)) => Err("this gives no value".into()),
    }
}

fn check_end(m: &Module, f: &Function, known: &Known, end: &Terminator) -> Result<(), String> {
    let t = Types { m, f, known };
    match end {
        Terminator::Jump(_) | Terminator::MissingReturn => Ok(()),
        Terminator::Branch(r, _, _) => t.want(*r, &Type::Bool),
        Terminator::Return(None) if f.returns == Type::Void => Ok(()),
        Terminator::Return(Some(r)) if f.returns != Type::Void => t.want(*r, &f.returns),
        Terminator::Return(_) => Err(format!("ret does not match {}", t.show(&f.returns))),
        Terminator::Throw(r, _) | Terminator::Rethrow(r, _) => match t.of(*r)? {
            Type::Obj(_) => Ok(()),
            other => Err(format!("cannot throw {}", t.show(other))),
        },
        Terminator::Invoke { result, callee, args, .. } => {
            let returns = t.call(callee, args)?;
            let wanted = result.and_then(|r| f.regs.get(r.0));
            match (returns, wanted) {
                (Type::Void, None) => Ok(()),
                (given, Some(wanted)) if given == *wanted => Ok(()),
                _ if matches!(callee, Callee::Interface(_)) => Ok(()),
                _ => Err("the result of invoke does not match".into()),
            }
        }
    }
}
