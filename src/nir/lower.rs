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

// The type a name stands for, if it is one of the simple ones
fn simple(program: &ast::Program, t: &ast::Type) -> Lowered<Type> {
    if t.nullable || !t.items.is_empty() {
        return None;
    }
    // "main" takes an array, so arrays can at least be passed along
    if let Some(of) = &t.of {
        return (t.name == "Array")
            .then(|| simple(program, of))
            .flatten()
            .map(|item| Type::Array(Box::new(item)));
    }
    // A program may have its own type with a built-in name
    let own = program.classes.iter().map(|c| &c.name)
        .chain(program.interfaces.iter().map(|i| &i.name))
        .chain(program.enums.iter().map(|e| &e.name))
        .any(|n| *n == t.name);
    if own {
        return None;
    }
    Some(match t.name.as_str() {
        "Int" => Type::I64,
        "Float" => Type::F64,
        "Bool" => Type::Bool,
        "Char" => Type::Char,
        "String" => Type::Str,
        "Decimal" => Type::Dec,
        "Void" => Type::Void,
        name => match crate::types::limit(name)? {
            Limit::Float32 => Type::F64,
            Limit::AnsiChar | Limit::WideChar => Type::Char,
            Limit::ShortString | Limit::AnsiString => Type::Str,
            Limit::UInt64 => Type::U64,
            _ => Type::I64,
        },
    })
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

    // The value as "wanted": only an Int widens, into a Decimal
    fn coerce(&mut self, r: Reg, wanted: &Type) -> Lowered<Reg> {
        match (self.type_of(r), wanted) {
            (found, wanted) if found == *wanted => Some(r),
            (Type::I64, Type::Dec) => Some(self.value(Type::Dec, Op::Convert(r))),
            _ => None,
        }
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
            StmtKind::Assign { target: Expr::Name(name), op, value } => {
                let local = self.resolve(name)?;
                let ty = self.f.locals[local].1.clone();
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
                    None => {
                        let new = self.expression(value)?;
                        self.coerce(new, &ty)?
                    }
                    Some(op) => {
                        let old = self.load(local);
                        let new = self.expression(value)?;
                        let new = self.coerce(new, &ty)?;
                        let result = self.value(ty, Op::Binary(op, old, new));
                        self.fit(target_of(statement)?, result)
                    }
                };
                self.effect(Op::Store(local, result));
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
                let start = self.expression(from)?;
                let limit = self.expression(to)?;
                if self.type_of(start) != Type::I64 || self.type_of(limit) != Type::I64 {
                    return None;
                }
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
                        let found = self.expression(v)?;
                        let wanted = self.f.returns.clone();
                        Some(self.coerce(found, &wanted)?)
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
        let mut result = self.expression(value)?;
        if let Some(wanted) = wanted {
            result = self.coerce(result, &wanted)?;
        }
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
        let r = self.expression(e)?;
        (self.type_of(r) == Type::Bool).then_some(r)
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
                let mut a = self.expression(left)?;
                let mut b = self.expression(right)?;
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
                // Reading text as a number may give null: not yet
                let from = self.type_of(value);
                let number = matches!(from, Type::I64 | Type::U64 | Type::F64 | Type::Dec);
                Some(Some(match name.as_str() {
                    "Int" if number => self.value(Type::I64, Op::Convert(value)),
                    "Float" if number => self.value(Type::F64, Op::Convert(value)),
                    "Decimal" if number => self.value(Type::Dec, Op::Convert(value)),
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
            // "Console.writeLine(x)": a function of the runtime library
            Expr::Field(_, name) => {
                let (_, class) = self.mark(callee)?.split_once(':')?;
                let def = program.classes.iter().find(|c| c.name == class)?;
                let f = &def.static_methods.iter().find(|m| m.function.name == *name)?.function;
                crate::builtins::Builtin::find(class, name).filter(|_| f.native)?;
                if class != "Console" || name != "writeLine" {
                    return None;
                }
                let value = self.expression(&args.first()?.value)?;
                self.effect(Op::Native(format!("{class}.{name}"), vec![value]));
                Some(None)
            }
            _ => None,
        }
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

// The node an assignment writes to, where the checker leaves its mark
fn target_of(s: &Stmt) -> Lowered<&Expr> {
    match &s.kind {
        StmtKind::Assign { target, .. } => Some(target),
        _ => None,
    }
}
