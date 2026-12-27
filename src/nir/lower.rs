// From the checked tree to NIR. A function that uses something not handled
// here yet stays "external", and the old compiler's code runs for it.
use super::*;
use crate::ast::{self, AssignOp, BinaryOp, Expr, Stmt, StmtKind, UnaryOp};
use crate::checker::{order_args, Narrows, Owners};
use std::collections::HashMap;

// "Not handled yet"
type Lowered<T> = Option<T>;

struct Context<'a> {
    program: &'a ast::Program,
    owners: &'a Owners,
    narrows: &'a Narrows,
    signatures: Vec<Lowered<(Vec<Type>, Type)>>, // Same order as the functions
}

// The type a name stands for, if it is handled. "bound" gives "T", "K", "V"
fn resolve(program: &ast::Program, t: &ast::Type, bound: &[(&str, Type)]) -> Lowered<Type> {
    let each = |t: &ast::Type| resolve(program, t, bound);
    let base = if let Some(of) = &t.of {
        match t.name.as_str() {
            "Array" => Type::Array(Box::new(each(of)?)),
            _ => return None,
        }
    } else if t.name == "Map" {
        let [key, value] = t.items.as_slice() else {
            return None;
        };
        Type::Map(Box::new(each(key)?), Box::new(each(value)?))
    } else if t.name == "Tuple" && !t.items.is_empty() {
        Type::Tuple(t.items.iter().map(each).collect::<Lowered<_>>()?)
    } else if !t.items.is_empty() {
        return None;
    } else if let Some((_, ty)) = bound.iter().find(|(n, _)| *n == t.name) {
        ty.clone()
    } else {
        // A program may have its own type with a built-in name
        let own = program.classes.iter().map(|c| &c.name)
            .chain(program.interfaces.iter().map(|i| &i.name))
            .chain(program.enums.iter().map(|e| &e.name))
            .any(|n| *n == t.name);
        if own {
            return None;
        }
        match t.name.as_str() {
            "Int" => Type::I64,
            "Float" => Type::F64,
            "Bool" => Type::Bool,
            "Char" => Type::Char,
            "String" => Type::Str,
            "Decimal" => Type::Dec,
            "Void" => Type::Void,
            "Any" => Type::Any,
            "List" => Type::List,
            name => match crate::types::limit(name)? {
                Limit::Float32 => Type::F64,
                Limit::AnsiChar | Limit::WideChar => Type::Char,
                Limit::ShortString | Limit::AnsiString => Type::Str,
                Limit::UInt64 => Type::U64,
                _ => Type::I64,
            },
        }
    };
    Some(if t.nullable { Type::Opt(Box::new(base)) } else { base })
}

fn simple(program: &ast::Program, t: &ast::Type) -> Lowered<Type> {
    resolve(program, t, &[])
}

// What "?" has been taken off
fn plain(t: &Type) -> &Type {
    match t {
        Type::Opt(inner) => inner,
        other => other,
    }
}

fn signature(program: &ast::Program, f: &ast::Function) -> Lowered<(Vec<Type>, Type)> {
    if !f.generics.is_empty() || f.native {
        return None;
    }
    let params = f.params.iter().map(|p| simple(program, &p.ty)).collect::<Lowered<_>>()?;
    Some((params, simple(program, &f.returns)?))
}

/// One NIR function for each of the program's, in the same order
pub fn program(program: &ast::Program, owners: &Owners, narrows: &Narrows) -> Module {
    let signatures = program.functions.iter().map(|f| signature(program, f)).collect();
    let context = Context { program, owners, narrows, signatures };
    let functions = program.functions.iter().zip(&context.signatures)
        .map(|(f, s)| {
            s.as_ref()
                .and_then(|(params, returns)| Builder::function(&context, f, params, returns))
                .unwrap_or_else(|| {
                    let (params, returns) = s.clone().unwrap_or((Vec::new(), Type::Void));
                    let mut stub = Function::new(&f.name, &params, returns);
                    stub.external = true;
                    stub
                })
        })
        .collect();
    Module { functions, ..Module::default() }
}

struct Loop {
    out: BlockId,
    again: BlockId,
}

struct Builder<'a> {
    context: &'a Context<'a>,
    f: Function,
    at: BlockId,                   // Where instructions go now
    scope: Vec<(String, usize)>,   // Names seen here, and their locals
    loops: Vec<Loop>,
    line: usize,
    // With "ensures": every "return" goes through the checks here
    exit: Option<(BlockId, Option<usize>)>, // Block and the local of the result
    result: Option<usize>,                  // What "result" reads in "ensures"
    olds: Vec<(Expr, usize)>,               // old(...) values saved on entry
}

impl<'a> Builder<'a> {
    fn function(
        context: &'a Context<'a>,
        f: &ast::Function,
        params: &[Type],
        returns: &Type,
    ) -> Lowered<Function> {
        // Errors come in a later step
        if f.throws {
            return None;
        }
        let mut b = Builder {
            context,
            f: Function::new(&f.name, params, returns.clone()),
            at: BlockId(0),
            scope: Vec::new(),
            loops: Vec::new(),
            line: f.line,
            exit: None,
            result: None,
            olds: Vec::new(),
        };
        for (number, (p, ty)) in f.params.iter().zip(params).enumerate() {
            let local = b.declare(&p.name, ty.clone());
            b.effect(Op::Store(local, Reg(number)));
        }
        for c in f.contracts.iter().filter(|c| c.requires) {
            b.line = c.line;
            let holds = b.boolean(&c.condition)?;
            b.effect(Op::Check(Check::Require, holds));
        }
        let ensures: Vec<&ast::Contract> = f.contracts.iter().filter(|c| !c.requires).collect();
        if !ensures.is_empty() {
            for c in &ensures {
                b.line = c.line;
                let mut found = Vec::new();
                crate::compiler::collect_old(&c.condition, &mut found);
                for inner in found {
                    let value = b.expression(inner)?;
                    let local = b.f.local("old", b.type_of(value));
                    b.effect(Op::Store(local, value));
                    b.olds.push((inner.clone(), local));
                }
            }
            let result = (*returns != Type::Void).then(|| b.f.local("result", returns.clone()));
            b.exit = Some((b.f.block(), result));
        }
        b.block(&f.body)?;
        if *returns != Type::Void {
            b.end(Terminator::MissingReturn);
        } else if let Some((exit, _)) = b.exit {
            b.end(Terminator::Jump(exit));
        } else {
            b.end(Terminator::Return(None));
        }
        if let Some((exit, result)) = b.exit {
            b.at = exit;
            b.scope.clear();
            for (number, p) in f.params.iter().enumerate() {
                // The parameters are what "ensures" sees, not later locals
                b.scope.push((p.name.clone(), number));
            }
            b.result = result;
            for c in &ensures {
                b.line = c.line;
                let holds = b.boolean(&c.condition)?;
                b.effect(Op::Check(Check::Ensure, holds));
            }
            let value = result.map(|local| b.load(local));
            b.end(Terminator::Return(value));
        }
        prune(&mut b.f);
        Some(b.f)
    }

    fn value(&mut self, ty: Type, op: Op) -> Reg {
        self.f.value(self.at, ty, op, self.line)
    }

    fn effect(&mut self, op: Op) {
        self.f.effect(self.at, op, self.line);
    }

    fn end(&mut self, terminator: Terminator) {
        self.f.end(self.at, terminator);
        self.f.blocks[self.at.0].line = self.line;
    }

    // Ends the current block and goes on in "next"
    fn leave(&mut self, terminator: Terminator, next: BlockId) {
        self.end(terminator);
        self.at = next;
    }

    fn type_of(&self, r: Reg) -> Type {
        self.f.regs[r.0].clone()
    }

    fn declare(&mut self, name: &str, ty: Type) -> usize {
        let local = self.f.local(name, ty);
        self.scope.push((name.to_string(), local));
        local
    }

    fn resolve(&self, name: &str) -> Lowered<usize> {
        self.scope.iter().rev().find(|(n, _)| n == name).map(|(_, l)| *l)
    }

    fn load(&mut self, local: usize) -> Reg {
        let ty = self.f.locals[local].1.clone();
        self.value(ty, Op::Load(local))
    }

    fn constant(&mut self, c: Const) -> Reg {
        let ty = match &c {
            Const::Int(_) => Type::I64,
            Const::UInt(_) => Type::U64,
            Const::Float(_) => Type::F64,
            Const::Bool(_) => Type::Bool,
            Const::Char(_) => Type::Char,
            Const::Str(_) => Type::Str,
            Const::Dec(_) => Type::Dec,
            Const::Null(inner) => Type::Opt(Box::new(inner.clone())),
        };
        self.value(ty, Op::Const(c))
    }

    // The value as "wanted". The checker has already accepted the program, so
    // an "opt T" where a T is needed is one that was checked against null
    fn coerce(&mut self, r: Reg, wanted: &Type) -> Lowered<Reg> {
        let found = self.type_of(r);
        if found == *wanted {
            return Some(r);
        }
        Some(match (&found, wanted) {
            (Type::I64, Type::Dec) => self.value(Type::Dec, Op::Convert(r)),
            (Type::Opt(inner), Type::Opt(to)) if **to == Type::Any => {
                let inside = self.value((**inner).clone(), Op::Unwrap(r));
                self.coerce(inside, wanted)?
            }
            (Type::Opt(inner), _) => {
                let inside = self.value((**inner).clone(), Op::Unwrap(r));
                self.coerce(inside, wanted)?
            }
            (_, Type::Opt(inner)) => {
                let inside = self.coerce(r, inner)?;
                self.value(wanted.clone(), Op::Wrap(inside))
            }
            (_, Type::Any) if found != Type::Void => self.value(Type::Any, Op::Wrap(r)),
            _ => return None,
        })
    }

    // A value that is surely not null
    fn sure(&mut self, r: Reg) -> Reg {
        match self.type_of(r) {
            Type::Opt(inner) => self.value(*inner, Op::Unwrap(r)),
            _ => r,
        }
    }

    // An expression whose type is known from where it goes: literals take it
    fn expression_as(&mut self, e: &Expr, wanted: &Type) -> Lowered<Reg> {
        if self.context.narrows.contains_key(&(e as *const Expr)) {
            let value = self.expression(e)?;
            return self.coerce(value, wanted);
        }
        let value = match (e, plain(wanted)) {
            (Expr::Null, _) => {
                let Type::Opt(inner) = wanted else {
                    return None;
                };
                return Some(self.constant(Const::Null((**inner).clone())));
            }
            (Expr::Array(items), ty @ Type::Array(item)) => {
                let items = items.iter()
                    .map(|i| self.expression_as(i, item))
                    .collect::<Lowered<Vec<_>>>()?;
                self.value(ty.clone(), Op::NewArray(items))
            }
            (Expr::Array(items), Type::List | Type::Any) => {
                let any = Type::Opt(Box::new(Type::Any));
                let items = items.iter()
                    .map(|i| self.expression_as(i, &any))
                    .collect::<Lowered<Vec<_>>>()?;
                self.value(Type::List, Op::NewList(items))
            }
            (Expr::Tuple(items), Type::Tuple(types)) if items.len() == types.len() => {
                let items = items.iter().zip(types)
                    .map(|(i, t)| self.expression_as(i, t))
                    .collect::<Lowered<Vec<_>>>()?;
                self.value(plain(wanted).clone(), Op::NewTuple(items))
            }
            (Expr::Map(pairs), ty @ Type::Map(key, value)) => {
                let mut made = Vec::new();
                for (k, v) in pairs {
                    let k = self.expression_as(k, key)?;
                    made.push((k, self.expression_as(v, value)?));
                }
                self.value(ty.clone(), Op::NewMap(made))
            }
            _ => self.expression(e)?,
        };
        self.coerce(value, wanted)
    }

    fn block(&mut self, statements: &[Stmt]) -> Lowered<()> {
        let outer = self.scope.len();
        for s in statements {
            self.statement(s)?;
        }
        self.scope.truncate(outer);
        Some(())
    }

    fn statement(&mut self, statement: &Stmt) -> Lowered<()> {
        self.line = statement.line;
        match &statement.kind {
            StmtKind::Var { name, ty, value: Some(value) } => {
                self.define(name, ty.as_ref(), value)?;
            }
            StmtKind::Const { name, ty, value } => self.define(name, ty.as_ref(), value)?,
            StmtKind::Assign { target: target @ (Expr::Name(_) | Expr::Index(..)), op, value } => {
                // Where it goes: a local, or a place in something
                let (place, ty) = match target {
                    Expr::Name(name) => {
                        let local = self.resolve(name)?;
                        (Err(local), self.f.locals[local].1.clone())
                    }
                    Expr::Index(whole, key) => {
                        let whole = self.expression(whole)?;
                        let whole = self.sure(whole);
                        let (key_type, held) = match self.type_of(whole) {
                            Type::Array(item) => (Type::I64, *item),
                            Type::List => (Type::I64, Type::Opt(Box::new(Type::Any))),
                            Type::Map(k, v) => (*k, *v),
                            _ => return None,
                        };
                        let key = self.expression_as(key, &key_type)?;
                        (Ok((whole, key)), held)
                    }
                    _ => return None,
                };
                let op = match op {
                    AssignOp::Set => None,
                    AssignOp::Add => Some(BinOp::Add),
                    AssignOp::Sub => Some(BinOp::Sub),
                    AssignOp::Mul => Some(BinOp::Mul),
                    AssignOp::Div => Some(BinOp::Div),
                    AssignOp::Rem => Some(BinOp::Rem),
                    AssignOp::BitOr => Some(BinOp::BitOr),
                    AssignOp::BitXor => Some(BinOp::BitXor),
                    AssignOp::BitAnd => Some(BinOp::BitAnd),
                    AssignOp::Shl => Some(BinOp::Shl),
                    AssignOp::Shr => Some(BinOp::Shr),
                    AssignOp::Pow => Some(BinOp::Pow),
                };
                let result = match op {
                    None => self.expression_as(value, &ty)?,
                    Some(op) => {
                        let old = match place {
                            Err(local) => self.load(local),
                            Ok((whole, key)) => self.index(whole, key)?,
                        };
                        let old = self.sure(old);
                        let held = plain(&ty).clone();
                        let new = self.expression_as(value, &held)?;
                        if self.type_of(old) != held || !matches!(held, Type::I64 | Type::U64 | Type::F64 | Type::Dec | Type::Str) {
                            return None;
                        }
                        let result = self.value(held, Op::Binary(op, old, new));
                        let result = self.fit(target, result);
                        self.coerce(result, &ty)?
                    }
                };
                match place {
                    Err(local) => self.effect(Op::Store(local, result)),
                    Ok((whole, key)) => self.effect(Op::SetIndex(whole, key, result)),
                }
            }
            StmtKind::Unpack { names, value } => {
                let tuple = self.expression(value)?;
                let Type::Tuple(types) = self.type_of(tuple) else {
                    return None;
                };
                for (position, (name, ty)) in names.iter().zip(types).enumerate() {
                    let item = self.value(ty.clone(), Op::TupleGet(tuple, position));
                    let local = self.declare(name, ty);
                    self.effect(Op::Store(local, item));
                }
            }
            StmtKind::ForEach { name, items, body } => {
                let outer = self.scope.len();
                // The loop visits the elements as they are now
                let items = self.expression(items)?;
                let items = self.sure(items);
                let ty = self.type_of(items);
                let item_type = match &ty {
                    Type::Array(item) => (**item).clone(),
                    Type::List => Type::Opt(Box::new(Type::Any)),
                    Type::Str => Type::Char,
                    _ => return None,
                };
                let held = match &ty {
                    Type::Str => Type::Array(Box::new(Type::Char)),
                    _ => ty,
                };
                let copy = self.value(held.clone(), Op::Native("copy".into(), vec![items]));
                let array = self.declare("for array", held);
                self.effect(Op::Store(array, copy));
                let now = self.load(array);
                let length = self.value(Type::I64, Op::Len(now));
                let end = self.declare("for end", Type::I64);
                self.effect(Op::Store(end, length));
                let index = self.declare("for index", Type::I64);
                let zero = self.constant(Const::Int(0));
                self.effect(Op::Store(index, zero));
                let item = self.declare(name, item_type.clone());

                let (head, inside) = (self.f.block(), self.f.block());
                let (step, out) = (self.f.block(), self.f.block());
                self.leave(Terminator::Jump(head), head);
                let at = self.load(index);
                let last = self.load(end);
                let more = self.value(Type::Bool, Op::Compare(CmpOp::Lt, at, last));
                self.leave(Terminator::Branch(more, inside, out), inside);
                let whole = self.load(array);
                let at = self.load(index);
                let found = self.value(item_type, Op::Index(whole, at));
                self.effect(Op::Store(item, found));
                self.loops.push(Loop { out, again: step });
                self.block(body)?;
                self.loops.pop();
                self.leave(Terminator::Jump(step), step);
                self.line = statement.line;
                let at = self.load(index);
                let one = self.constant(Const::Int(1));
                let next = self.value(Type::I64, Op::Binary(BinOp::Add, at, one));
                self.effect(Op::Store(index, next));
                self.leave(Terminator::Jump(head), out);
                self.scope.truncate(outer);
            }
            StmtKind::If { branches, otherwise } => {
                let done = self.f.block();
                for (condition, body) in branches {
                    let test = self.boolean(condition)?;
                    let (then, next) = (self.f.block(), self.f.block());
                    self.leave(Terminator::Branch(test, then, next), then);
                    self.block(body)?;
                    self.leave(Terminator::Jump(done), next);
                }
                self.block(otherwise)?;
                self.leave(Terminator::Jump(done), done);
            }
            StmtKind::While { condition, body } => {
                let (head, inside, out) = (self.f.block(), self.f.block(), self.f.block());
                self.leave(Terminator::Jump(head), head);
                let test = self.boolean(condition)?;
                self.leave(Terminator::Branch(test, inside, out), inside);
                self.loops.push(Loop { out, again: head });
                self.block(body)?;
                self.loops.pop();
                self.leave(Terminator::Jump(head), out);
            }
            StmtKind::For { name, from, to, inclusive, body } => {
                let outer = self.scope.len();
                let start = self.expression_as(from, &Type::I64)?;
                let limit = self.expression_as(to, &Type::I64)?;
                // A space in the name means user code can never reach it
                let end = self.declare("for end", Type::I64);
                let counter = self.declare(name, Type::I64);
                self.effect(Op::Store(end, limit));
                self.effect(Op::Store(counter, start));
                let (head, inside) = (self.f.block(), self.f.block());
                let (step, out) = (self.f.block(), self.f.block());
                self.leave(Terminator::Jump(head), head);
                let now = self.load(counter);
                let last = self.load(end);
                let test = if *inclusive { CmpOp::Le } else { CmpOp::Lt };
                let more = self.value(Type::Bool, Op::Compare(test, now, last));
                self.leave(Terminator::Branch(more, inside, out), inside);
                self.loops.push(Loop { out, again: step });
                self.block(body)?;
                self.loops.pop();
                self.leave(Terminator::Jump(step), step);
                self.line = statement.line;
                let now = self.load(counter);
                let one = self.constant(Const::Int(1));
                let next = self.value(Type::I64, Op::Binary(BinOp::Add, now, one));
                self.effect(Op::Store(counter, next));
                self.leave(Terminator::Jump(head), out);
                self.scope.truncate(outer);
            }
            // What follows a jump is never run, but still has to go somewhere
            StmtKind::Break => {
                let out = self.loops.last()?.out;
                let dead = self.f.block();
                self.leave(Terminator::Jump(out), dead);
            }
            StmtKind::Continue => {
                let again = self.loops.last()?.again;
                let dead = self.f.block();
                self.leave(Terminator::Jump(again), dead);
            }
            StmtKind::Return(value) => {
                let result = match value {
                    Some(v) => {
                        let wanted = self.f.returns.clone();
                        Some(self.expression_as(v, &wanted)?)
                    }
                    None => None,
                };
                let dead = self.f.block();
                match self.exit {
                    Some((exit, local)) => {
                        if let (Some(local), Some(value)) = (local, result) {
                            self.effect(Op::Store(local, value));
                        }
                        self.leave(Terminator::Jump(exit), dead);
                    }
                    None => self.leave(Terminator::Return(result), dead),
                }
            }
            StmtKind::Expr(e) => {
                self.any(e)?;
            }
            StmtKind::Block(body) => self.block(body)?,
            StmtKind::Assert(Expr::Binary(left, BinaryOp::Eq, right)) => {
                let a = self.expression(left)?;
                let b = self.expression(right)?;
                let b = self.coerce(b, &self.type_of(a))?;
                self.effect(Op::CheckEqual(a, b));
            }
            StmtKind::Assert(value) => {
                let holds = self.boolean(value)?;
                self.effect(Op::Check(Check::Assert, holds));
            }
            _ => return None,
        }
        Some(())
    }

    fn define(&mut self, name: &str, ty: Option<&ast::Type>, value: &Expr) -> Lowered<()> {
        let wanted = match ty {
            Some(t) => Some(simple(self.context.program, t)?),
            None => None,
        };
        // The value is lowered first: the name is not in it yet
        let result = match wanted {
            Some(wanted) => self.expression_as(value, &wanted)?,
            None => self.expression(value)?,
        };
        let local = self.declare(name, self.type_of(result));
        self.effect(Op::Store(local, result));
        Some(())
    }

    // Checks a value on its way into a sized type, as the checker asked
    fn fit(&mut self, node: &Expr, value: Reg) -> Reg {
        match self.context.narrows.get(&(node as *const Expr)) {
            Some(&limit) => {
                let ty = self.type_of(value);
                self.value(ty, Op::Fit(limit, value))
            }
            None => value,
        }
    }

    fn mark(&self, node: &Expr) -> Option<&'a str> {
        self.context.owners.get(&(node as *const Expr)).map(String::as_str)
    }

    fn boolean(&mut self, e: &Expr) -> Lowered<Reg> {
        self.expression_as(e, &Type::Bool)
    }

    // An expression that must give a value
    fn expression(&mut self, e: &Expr) -> Lowered<Reg> {
        self.any(e)?
    }

    // None: not handled. Some(None): a call that gives nothing
    fn any(&mut self, e: &Expr) -> Lowered<Option<Reg>> {
        let value = match self.value_of(e)? {
            Some(value) => value,
            None => return Some(None),
        };
        Some(Some(self.fit(e, value)))
    }

    fn value_of(&mut self, e: &Expr) -> Lowered<Option<Reg>> {
        Some(Some(match e {
            Expr::Int(v) => self.constant(Const::Int(*v)),
            Expr::Float(v) => self.constant(Const::Float(*v)),
            Expr::Decimal(text) => self.constant(Const::Dec(text.clone())),
            Expr::Bool(v) => self.constant(Const::Bool(*v)),
            Expr::Char(v) => self.constant(Const::Char(*v)),
            Expr::Str(v) => self.constant(Const::Str(v.clone())),
            Expr::Interpolation(parts) => {
                let mut texts = Vec::new();
                for part in parts {
                    let r = self.expression(part)?;
                    let r = self.sure(r);
                    texts.push(if self.type_of(r) == Type::Str {
                        r
                    } else {
                        self.value(Type::Str, Op::ToString(r))
                    });
                }
                self.value(Type::Str, Op::Concat(texts))
            }
            Expr::Name(name) => match (self.resolve(name), self.mark(e)) {
                (_, Some("fn")) => return None,
                (Some(local), _) => self.load(local),
                (None, Some("const")) => {
                    let program = self.context.program;
                    let found = program.consts.iter().find(|c| c.name == *name)?;
                    // A constant sees no local names
                    let hidden = std::mem::take(&mut self.scope);
                    let value = self.expression(found.default.as_ref()?);
                    self.scope = hidden;
                    value?
                }
                _ => return None,
            },
            Expr::Unary(op, inner) => {
                let r = self.expression(inner)?;
                let r = self.sure(r);
                let ty = self.type_of(r);
                let (op, fits) = match op {
                    UnaryOp::Not => (UnOp::Not, ty == Type::Bool),
                    UnaryOp::Neg => (UnOp::Neg, matches!(ty, Type::I64 | Type::F64 | Type::Dec)),
                    UnaryOp::BitNot => (UnOp::BitNot, ty == Type::I64),
                };
                if !fits {
                    return None;
                }
                self.value(ty, Op::Unary(op, r))
            }
            Expr::Binary(left, op @ (BinaryOp::And | BinaryOp::Or), right) => {
                // The right side runs only when the left one does not decide
                let and = *op == BinaryOp::And;
                let first = self.boolean(left)?;
                let result = self.f.local("and/or", Type::Bool);
                let (more, decided, done) = (self.f.block(), self.f.block(), self.f.block());
                let (yes, no) = if and { (more, decided) } else { (decided, more) };
                self.leave(Terminator::Branch(first, yes, no), more);
                let second = self.boolean(right)?;
                self.effect(Op::Store(result, second));
                self.leave(Terminator::Jump(done), decided);
                let known = self.constant(Const::Bool(!and));
                self.effect(Op::Store(result, known));
                self.leave(Terminator::Jump(done), done);
                self.load(result)
            }
            Expr::Binary(left, op, right) => {
                let equality = matches!(op, BinaryOp::Eq | BinaryOp::NotEq);
                let (mut a, mut b) = if equality && **right == Expr::Null {
                    let a = self.expression(left)?;
                    let ty = self.type_of(a);
                    let ty = if matches!(ty, Type::Opt(_)) { ty } else { Type::Opt(Box::new(ty)) };
                    let a = self.coerce(a, &ty)?;
                    (a, self.expression_as(right, &ty)?)
                } else if equality && **left == Expr::Null {
                    // "null == x" is "x == null"
                    let b = self.expression(right)?;
                    let ty = self.type_of(b);
                    let ty = if matches!(ty, Type::Opt(_)) { ty } else { Type::Opt(Box::new(ty)) };
                    let b = self.coerce(b, &ty)?;
                    (b, self.expression_as(left, &ty)?)
                } else {
                    let a = self.expression(left)?;
                    let b = self.expression(right)?;
                    match (self.type_of(a), self.type_of(b)) {
                        // "==" may compare with what is null; nothing else may
                        (Type::Opt(x), y) if equality && *x == y => {
                            let ty = Type::Opt(x);
                            (a, self.coerce(b, &ty)?)
                        }
                        (x, Type::Opt(y)) if equality && x == *y => {
                            let ty = Type::Opt(y);
                            (self.coerce(a, &ty)?, b)
                        }
                        (x, y) if equality && x == y => (a, b),
                        _ => (self.sure(a), self.sure(b)),
                    }
                };
                // An Int next to a Decimal becomes one
                if self.type_of(a) == Type::Dec {
                    b = self.coerce(b, &Type::Dec)?;
                } else if self.type_of(b) == Type::Dec {
                    a = self.coerce(a, &Type::Dec)?;
                }
                let ty = self.type_of(a);
                if ty != self.type_of(b) {
                    return None;
                }
                let number = matches!(ty, Type::I64 | Type::U64 | Type::F64 | Type::Dec);
                let ordered = number || matches!(ty, Type::Char | Type::Str);
                let compare = match op {
                    BinaryOp::Eq => Some(CmpOp::Eq),
                    BinaryOp::NotEq => Some(CmpOp::Ne),
                    BinaryOp::Less => Some(CmpOp::Lt),
                    BinaryOp::LessEq => Some(CmpOp::Le),
                    BinaryOp::Greater => Some(CmpOp::Gt),
                    BinaryOp::GreaterEq => Some(CmpOp::Ge),
                    _ => None,
                };
                if let Some(compare) = compare {
                    if !matches!(compare, CmpOp::Eq | CmpOp::Ne) && !ordered {
                        return None;
                    }
                    self.value(Type::Bool, Op::Compare(compare, a, b))
                } else {
                    let whole = matches!(ty, Type::I64 | Type::U64);
                    let (op, fits) = match op {
                        BinaryOp::Add => (BinOp::Add, number || ty == Type::Str),
                        BinaryOp::Sub => (BinOp::Sub, number),
                        BinaryOp::Mul => (BinOp::Mul, number),
                        BinaryOp::Div => (BinOp::Div, number),
                        BinaryOp::Rem => (BinOp::Rem, number),
                        BinaryOp::Pow => (BinOp::Pow, whole || ty == Type::F64),
                        BinaryOp::BitOr => (BinOp::BitOr, whole),
                        BinaryOp::BitXor => (BinOp::BitXor, whole),
                        BinaryOp::BitAnd => (BinOp::BitAnd, whole),
                        BinaryOp::Shl => (BinOp::Shl, whole),
                        BinaryOp::Shr => (BinOp::Shr, whole),
                        _ => return None,
                    };
                    if !fits {
                        return None;
                    }
                    self.value(ty, Op::Binary(op, a, b))
                }
            }
            Expr::Call(callee, args) => return self.call(callee, args),
            Expr::Array(items) => {
                if self.mark(e) == Some("list") {
                    self.expression_as(e, &Type::List)?
                } else {
                    let first = self.expression(items.first()?)?;
                    let item = self.type_of(first);
                    let mut made = vec![first];
                    for other in &items[1..] {
                        made.push(self.expression_as(other, &item)?);
                    }
                    self.value(Type::Array(Box::new(item)), Op::NewArray(made))
                }
            }
            Expr::Tuple(items) => {
                let items = items.iter()
                    .map(|i| self.expression(i))
                    .collect::<Lowered<Vec<_>>>()?;
                let types = items.iter().map(|r| self.type_of(*r)).collect();
                self.value(Type::Tuple(types), Op::NewTuple(items))
            }
            Expr::Map(pairs) => {
                let (first_key, first_value) = pairs.first()?;
                let k = self.expression(first_key)?;
                let v = self.expression(first_value)?;
                let (key, value) = (self.type_of(k), self.type_of(v));
                let mut made = vec![(k, v)];
                for (k, v) in &pairs[1..] {
                    let k = self.expression_as(k, &key)?;
                    made.push((k, self.expression_as(v, &value)?));
                }
                let ty = Type::Map(Box::new(key), Box::new(value));
                self.value(ty, Op::NewMap(made))
            }
            Expr::Index(whole, key) => {
                let whole = self.expression(whole)?;
                let whole = self.sure(whole);
                let key = match self.type_of(whole) {
                    Type::Map(k, _) => self.expression_as(key, &k)?,
                    Type::Tuple(types) => {
                        let Expr::Int(place) = **key else {
                            return None;
                        };
                        let place = usize::try_from(place).ok()?;
                        let ty = types.get(place)?.clone();
                        return Some(Some(self.value(ty, Op::TupleGet(whole, place))));
                    }
                    _ => self.expression_as(key, &Type::I64)?,
                };
                self.index(whole, key)?
            }
            Expr::Slice(whole, from, to, inclusive) => {
                let whole = self.expression(whole)?;
                let whole = self.sure(whole);
                let from = self.expression_as(from, &Type::I64)?;
                let to = self.expression_as(to, &Type::I64)?;
                let ty = self.type_of(whole);
                if !matches!(ty, Type::Str | Type::Array(_) | Type::List) {
                    return None;
                }
                self.value(ty, Op::Slice(whole, from, to, *inclusive))
            }
            Expr::Field(object, _) if self.mark(e) == Some("length") => {
                let object = self.expression(object)?;
                let object = self.sure(object);
                if !matches!(self.type_of(object), Type::Str | Type::Array(_) | Type::List | Type::Map(..)) {
                    return None;
                }
                self.value(Type::I64, Op::Len(object))
            }
            // The right side runs only when the left one is null
            Expr::Coalesce(left, right) => {
                let first = self.expression(left)?;
                let Type::Opt(inner) = self.type_of(first) else {
                    return None;
                };
                let empty = self.constant(Const::Null((*inner).clone()));
                let null = self.value(Type::Bool, Op::Compare(CmpOp::Eq, first, empty));
                let (use_right, use_left) = (self.f.block(), self.f.block());
                let done = self.f.block();
                // The local's type is known once the right side is lowered
                let result = self.f.local("??", Type::Void);
                self.leave(Terminator::Branch(null, use_right, use_left), use_right);
                let second = self.expression_as(right, &self.null_or(&inner, right))?;
                let ty = self.type_of(second);
                self.f.locals[result].1 = ty.clone();
                self.effect(Op::Store(result, second));
                self.leave(Terminator::Jump(done), use_left);
                let kept = self.coerce(first, &ty)?;
                self.effect(Op::Store(result, kept));
                self.leave(Terminator::Jump(done), done);
                self.load(result)
            }
            Expr::ResultValue => self.load(self.result?),
            Expr::Old(inner) => {
                let local = self.olds.iter().find(|(e, _)| e == &**inner)?.1;
                self.load(local)
            }
            _ => return None,
        }))
    }

    fn call(&mut self, callee: &Expr, args: &[ast::Arg]) -> Lowered<Option<Reg>> {
        let program = self.context.program;
        match callee {
            Expr::Name(name)
                if matches!(name.as_str(), "Int" | "Float" | "String")
                    || (name == "Decimal" && self.mark(callee) == Some("decimal")) =>
            {
                let value = self.expression(&args.first()?.value)?;
                let value = self.sure(value);
                let from = self.type_of(value);
                let number = matches!(from, Type::I64 | Type::U64 | Type::F64 | Type::Dec);
                Some(Some(match name.as_str() {
                    "Int" if number => self.value(Type::I64, Op::Convert(value)),
                    "Float" if number => self.value(Type::F64, Op::Convert(value)),
                    "Decimal" if number => self.value(Type::Dec, Op::Convert(value)),
                    // Text that is not a number gives null
                    "Int" if from == Type::Str => {
                        self.value(Type::Opt(Box::new(Type::I64)), Op::Convert(value))
                    }
                    "Float" if from == Type::Str => {
                        self.value(Type::Opt(Box::new(Type::F64)), Op::Convert(value))
                    }
                    "Decimal" if from == Type::Str => {
                        self.value(Type::Opt(Box::new(Type::Dec)), Op::Convert(value))
                    }
                    "String" => self.value(Type::Str, Op::ToString(value)),
                    _ => return None,
                }))
            }
            Expr::Name(name) if self.mark(callee) != Some("limit") => {
                if self.resolve(name).is_some() {
                    return None; // A function value
                }
                let index = program.functions.iter().position(|f| f.name == *name)?;
                let f = &program.functions[index];
                let (params, returns) = self.context.signatures[index].clone()?;
                if f.throws {
                    return None;
                }
                let args = self.arguments(f, &params, args)?;
                let op = Op::Call(Callee::Function(index), args);
                Some(self.give(returns, op))
            }
            // "Console.writeLine(x)", "Math.max(a, b)": the runtime library
            Expr::Field(object, name) if self.mark(callee).map_or(false, |m| m.starts_with("static:")) => {
                let _ = object;
                let (_, class) = self.mark(callee)?.split_once(':')?;
                let def = program.classes.iter().find(|c| c.name == class)?;
                let f = &def.static_methods.iter().find(|m| m.function.name == *name)?.function;
                crate::builtins::Builtin::find(class, name).filter(|_| f.native)?;
                self.native(class, f, Vec::new(), args, &[])
            }
            // A method of the runtime library on a value
            Expr::Field(object, name) => {
                let number: usize = self.mark(callee)?.strip_prefix("added:")?.parse().ok()?;
                let (extension, method) = program.extensions.iter()
                    .flat_map(|x| x.methods.iter().map(move |m| (x, m)))
                    .nth(number)?;
                let f = &method.function;
                let receiver = self.expression(object)?;
                let receiver = self.sure(receiver);
                let ty = self.type_of(receiver);
                let bound: Vec<(&str, Type)> = match &ty {
                    Type::Array(item) => vec![("T", (**item).clone())],
                    Type::Map(k, v) => vec![("K", (**k).clone()), ("V", (**v).clone())],
                    _ => Vec::new(),
                };
                let kind = match extension.target.name.as_str() {
                    kind @ ("String" | "List" | "Char" | "Float" | "Decimal" | "Map") => kind,
                    _ => "Array",
                };
                crate::builtins::Builtin::find(kind, name).filter(|_| f.native)?;
                self.native(kind, f, vec![receiver], args, &bound)
            }
            _ => None,
        }
    }

    fn native(
        &mut self,
        kind: &str,
        f: &ast::Function,
        mut values: Vec<Reg>,
        args: &[ast::Arg],
        bound: &[(&str, Type)],
    ) -> Lowered<Option<Reg>> {
        let program = self.context.program;
        // "Printable" takes anything; "Number" takes an Int or a Float, and
        // then the other numbers and the result are of that type
        let mut number: Option<Type> = None;
        let ordered = order_args(f, args).ok()?;
        let mut given: HashMap<usize, Reg> = HashMap::new();
        let in_order = (0..args.len())
            .map(|i| ordered.iter().position(|o| {
                o.map_or(false, |value| std::ptr::eq(value, &args[i].value))
            }))
            .collect::<Lowered<Vec<_>>>()?;
        for (arg, place) in args.iter().zip(in_order) {
            let param = &f.params[place].ty;
            let value = match param.name.as_str() {
                "Printable" => {
                    let value = self.expression(&arg.value)?;
                    self.sure_or_any(value)
                }
                "Number" => match number.clone() {
                    Some(ty) => self.expression_as(&arg.value, &ty)?,
                    None => {
                        let value = self.expression(&arg.value)?;
                        let value = self.sure(value);
                        number = Some(self.type_of(value));
                        value
                    }
                },
                _ => {
                    let wanted = resolve(program, param, bound)?;
                    self.expression_as(&arg.value, &wanted)?
                }
            };
            given.insert(place, value);
        }
        for (place, (param, value)) in f.params.iter().zip(&ordered).enumerate() {
            if value.is_none() {
                let wanted = resolve(program, &param.ty, bound)?;
                let hidden = std::mem::take(&mut self.scope);
                let value = self.expression_as(param.default.as_ref()?, &wanted);
                self.scope = hidden;
                given.insert(place, value?);
            }
        }
        for place in 0..f.params.len() {
            values.push(*given.get(&place)?);
        }
        let returns = if f.returns.name == "Number" {
            number?
        } else {
            resolve(program, &f.returns, bound)?
        };
        let op = Op::Native(format!("{kind}.{}", f.name), values);
        Some(self.give(returns, op))
    }

    // What "Any?" holds is printed as it is; a checked "T?" is a T
    fn sure_or_any(&mut self, value: Reg) -> Reg {
        match self.type_of(value) {
            Type::Opt(inner) if *inner == Type::Any => value,
            _ => self.sure(value),
        }
    }

    // What is at "whole[key]"
    fn index(&mut self, whole: Reg, key: Reg) -> Lowered<Reg> {
        let ty = match self.type_of(whole) {
            Type::Array(item) => *item,
            Type::Str => Type::Char,
            Type::List => Type::Opt(Box::new(Type::Any)),
            Type::Map(_, v) if !matches!(*v, Type::Opt(_)) => Type::Opt(v),
            _ => return None,
        };
        Some(self.value(ty, Op::Index(whole, key)))
    }

    // The type the right side of "??" has: "T", or "T?" when it may be null too
    fn null_or(&self, inner: &Type, right: &Expr) -> Type {
        let may = match right {
            Expr::Null => true,
            Expr::Name(name) => self.resolve(name)
                .map_or(false, |l| matches!(self.f.locals[l].1, Type::Opt(_))),
            _ => false,
        };
        if may { Type::Opt(Box::new(inner.clone())) } else { inner.clone() }
    }

    fn give(&mut self, returns: Type, op: Op) -> Option<Reg> {
        if returns == Type::Void {
            self.effect(op);
            None
        } else {
            Some(self.value(returns, op))
        }
    }

    // In parameter order; evaluated as written, then any defaults
    fn arguments(
        &mut self,
        f: &ast::Function,
        params: &[Type],
        args: &[ast::Arg],
    ) -> Lowered<Vec<Reg>> {
        let ordered = order_args(f, args).ok()?;
        let mut given: HashMap<usize, Reg> = HashMap::new();
        for arg in args {
            let place = ordered.iter()
                .position(|o| o.map_or(false, |value| std::ptr::eq(value, &arg.value)))?;
            let value = self.expression(&arg.value)?;
            given.insert(place, self.coerce(value, &params[place])?);
        }
        for (place, (param, value)) in f.params.iter().zip(&ordered).enumerate() {
            if value.is_none() {
                let hidden = std::mem::take(&mut self.scope);
                let value = self.expression(param.default.as_ref()?);
                self.scope = hidden;
                given.insert(place, self.coerce(value?, &params[place])?);
            }
        }
        (0..params.len()).map(|place| given.get(&place).copied()).collect()
    }
}

// Drops the blocks nothing reaches, such as what follows a "return"
fn prune(f: &mut Function) {
    let mut seen = vec![false; f.blocks.len()];
    let mut work = vec![0];
    while let Some(number) = work.pop() {
        if std::mem::replace(&mut seen[number], true) {
            continue;
        }
        match &f.blocks[number].end {
            Some(Terminator::Jump(to)) => work.push(to.0),
            Some(Terminator::Branch(_, a, b)) => work.extend([b.0, a.0]),
            _ => {}
        }
    }
    let mut kept = 0;
    let numbers: Vec<usize> = seen.iter()
        .map(|&s| {
            kept += usize::from(s);
            kept.saturating_sub(1)
        })
        .collect();
    let blocks = std::mem::take(&mut f.blocks);
    f.blocks = blocks.into_iter().zip(&seen).filter(|(_, s)| **s).map(|(b, _)| b).collect();
    let to = |id: &mut BlockId| *id = BlockId(numbers[id.0]);
    for block in &mut f.blocks {
        match &mut block.end {
            Some(Terminator::Jump(target)) => to(target),
            Some(Terminator::Branch(_, a, b)) => {
                to(a);
                to(b);
            }
            _ => {}
        }
    }
}

