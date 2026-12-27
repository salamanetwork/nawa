// From NIR to the stack code of the VM. A value used once, right where the
// stack has it, stays there; any other one gets a slot of its own.
use super::*;
use crate::builtins::Builtin;
use crate::bytecode::{Chunk, Op as Code, TypeTest, Value};
use crate::decimal::Decimal;
use std::collections::HashMap;

// The values an instruction takes, in the order the VM wants them pushed
fn operands(op: &Op) -> Result<Vec<Reg>, String> {
    Ok(match op {
        Op::Caught | Op::HoldTrace | Op::RestoreTrace | Op::Args | Op::CheckInvariant => Vec::new(),
        Op::Closure(_, list) => list.clone(),
        Op::Call(Callee::Value(f), list) => [vec![*f], list.clone()].concat(),
        Op::Const(_) | Op::Load(_) | Op::Clear(_) | Op::LoadStatic(_) | Op::New(_) => Vec::new(),
        Op::StoreStatic(_, r) | Op::GetField(r, _) => vec![*r],
        Op::SetField(o, _, v) => vec![*o, *v],
        Op::Call(Callee::Virtual(..) | Callee::Interface(_), list) => list.clone(),
        Op::Store(_, r) | Op::Unary(_, r) | Op::Fit(_, r) | Op::Convert(r) | Op::ToString(r) => {
            vec![*r]
        }
        Op::Binary(_, a, b) | Op::Compare(_, a, b) => vec![*a, *b],
        Op::Is(r, _) => vec![*r],
        Op::Wrap(r) | Op::Unwrap(r) | Op::Len(r) | Op::TupleGet(r, _) => vec![*r],
        Op::NewArray(list) | Op::NewList(list) | Op::NewTuple(list) => list.clone(),
        Op::NewMap(pairs) => pairs.iter().flat_map(|(k, v)| [*k, *v]).collect(),
        Op::Index(a, b) => vec![*a, *b],
        Op::SetIndex(a, b, c) | Op::Slice(a, b, c, _) => vec![*a, *b, *c],
        Op::Check(_, r) => vec![*r],
        Op::CheckEqual(a, b) => vec![*a, *b],
        Op::Concat(list) | Op::Call(Callee::Function(_), list) | Op::Native(_, list) => list.clone(),
        other => return Err(format!("internal error: no code yet for {other:?}")),
    })
}

fn taken(end: &Terminator) -> Vec<Reg> {
    match end {
        Terminator::Branch(r, _, _) | Terminator::Return(Some(r)) => vec![*r],
        Terminator::Throw(r, _) | Terminator::Rethrow(r, _) => vec![*r],
        Terminator::Invoke { callee, args, .. } => {
            let mut all = match callee {
                Callee::Value(f) => vec![*f],
                _ => Vec::new(),
            };
            all.extend(args);
            all
        }
        _ => Vec::new(),
    }
}

// How many of "wanted" are on top of the stack already. The ones that stay
// there must be the first ones; anything else is moved to a slot.
fn match_stack(stack: &[Reg], kept: &mut [bool], wanted: &[Reg]) -> Result<usize, ()> {
    let on = wanted.iter().take_while(|r| kept[r.0]).count();
    let mut good = true;
    for r in &wanted[on..] {
        if kept[r.0] {
            kept[r.0] = false;
            good = false;
        }
    }
    if on > stack.len() || stack[stack.len() - on..] != wanted[..on] {
        for r in &wanted[..on] {
            kept[r.0] = false;
        }
        good = false;
    }
    if good { Ok(on) } else { Err(()) }
}

// NIR has registers, the VM has a stack. A register used once, in stack order,
// needs no store and load
// Which registers can stay on the stack
fn on_stack(f: &Function) -> Result<(Vec<bool>, Vec<usize>), String> {
    let mut uses = vec![0; f.regs.len()];
    for block in &f.blocks {
        for inst in &block.code {
            for r in operands(&inst.op)? {
                uses[r.0] += 1;
            }
        }
        for r in block.end.iter().flat_map(taken) {
            uses[r.0] += 1;
        }
    }
    let mut kept = vec![false; f.regs.len()];
    for block in &f.blocks {
        let made: Vec<Reg> = block.code.iter().filter_map(|i| i.result).collect();
        for r in &made {
            kept[r.0] = uses[r.0] == 1;
        }
        // Again until nothing has to move
        'again: loop {
            let mut stack: Vec<Reg> = Vec::new();
            for inst in &block.code {
                let wanted = operands(&inst.op)?;
                let Ok(on) = match_stack(&stack, &mut kept, &wanted) else {
                    continue 'again;
                };
                stack.truncate(stack.len() - on);
                stack.extend(inst.result.filter(|r| kept[r.0]));
            }
            let wanted = block.end.as_ref().map_or(Vec::new(), taken);
            // A catching block starts from an empty stack
            if matches!(block.end, Some(Terminator::Invoke { .. })) {
                let mut moved = false;
                for r in &wanted {
                    moved |= std::mem::replace(&mut kept[r.0], false);
                }
                if moved {
                    continue 'again;
                }
            }
            let Ok(on) = match_stack(&stack, &mut kept, &wanted) else {
                continue 'again;
            };
            // Used only in another block
            if stack.len() > on {
                for r in &stack[..stack.len() - on] {
                    kept[r.0] = false;
                }
                continue 'again;
            }
            break;
        }
    }
    Ok((kept, uses))
}

/// What the old compiler numbers by name
pub struct Tables<'a> {
    pub classes: &'a [super::Class],
    pub set: &'a dyn Fn(&str) -> usize,    // The classes that count as a type
    pub method: &'a dyn Fn(&str) -> Option<usize>, // A method of some interface
}

struct Writer<'a> {
    tables: &'a Tables<'a>,
    chunk: Chunk,
    kept: Vec<bool>,
    slots: HashMap<Reg, usize>,
    locals: Vec<usize>, // The slot of each local
    next: usize,
    f: &'a Function,
}

impl Writer<'_> {
    fn emit(&mut self, op: Code, line: usize) -> usize {
        self.chunk.code.push(op);
        self.chunk.lines.push(line);
        self.chunk.code.len() - 1
    }

    fn constant(&mut self, value: Value, line: usize) {
        self.chunk.constants.push(value);
        self.emit(Code::Constant(self.chunk.constants.len() - 1), line);
    }

    fn slot(&mut self, r: Reg) -> usize {
        // Parameters are where the VM puts them
        if r.0 < self.f.params.len() {
            return r.0;
        }
        let next = &mut self.next;
        *self.slots.entry(r).or_insert_with(|| {
            *next += 1;
            *next - 1
        })
    }

    fn push(&mut self, wanted: &[Reg], line: usize) {
        for &r in wanted {
            if !self.kept[r.0] {
                let slot = self.slot(r);
                self.emit(Code::Load(slot), line);
            }
        }
    }

    fn call(&mut self, callee: &Callee, count: usize, line: usize) -> Result<(), String> {
        let code = match callee {
            Callee::Function(index) => Code::Call(*index),
            Callee::Virtual(_, slot) => Code::Invoke(*slot, count),
            Callee::Interface(name) => {
                let id = (self.tables.method)(name).ok_or("internal error: unknown method")?;
                Code::InvokeNamed(id, count)
            }
            Callee::Value(_) => Code::CallValue(count),
        };
        self.emit(code, line);
        Ok(())
    }

    fn inst(&mut self, inst: &Inst) -> Result<(), String> {
        let line = inst.line;
        self.push(&operands(&inst.op)?, line);
        let mut gives = true; // Whether the VM leaves a value
        match &inst.op {
            Op::Const(c) => {
                let value = match c {
                    Const::Int(v) => Value::Int(*v),
                    Const::UInt(v) => Value::ULong(*v),
                    Const::Float(v) => Value::Float(*v),
                    Const::Bool(v) => Value::Bool(*v),
                    Const::Char(v) => Value::Char(*v),
                    Const::Str(v) => Value::Str(v.clone().into()),
                    Const::Dec(text) => {
                        let value = Decimal::parse(text).ok_or("internal error: bad Decimal")?;
                        Value::Decimal(value.into())
                    }
                    Const::Null(_) => Value::Null,
                };
                self.constant(value, line);
            }
            Op::Load(local) => {
                self.emit(Code::Load(self.locals[*local]), line);
            }
            Op::Clear(local) => {
                self.constant(Value::Nothing, line);
                self.emit(Code::Store(self.locals[*local]), line);
                gives = false;
            }
            Op::Store(local, _) => {
                self.emit(Code::Store(self.locals[*local]), line);
                gives = false;
            }
            Op::Binary(op, _, _) => {
                let code = match op {
                    BinOp::Add => Code::Add,
                    BinOp::Sub => Code::Sub,
                    BinOp::Mul => Code::Mul,
                    BinOp::Div => Code::Div,
                    BinOp::Rem => Code::Rem,
                    BinOp::Pow => Code::Pow,
                    BinOp::BitAnd => Code::BitAnd,
                    BinOp::BitOr => Code::BitOr,
                    BinOp::BitXor => Code::BitXor,
                    BinOp::Shl => Code::Shl,
                    BinOp::Shr => Code::Shr,
                };
                self.emit(code, line);
            }
            Op::Compare(op, _, _) => {
                let code = match op {
                    CmpOp::Eq => Code::Eq,
                    CmpOp::Ne => Code::NotEq,
                    CmpOp::Lt => Code::Less,
                    CmpOp::Le => Code::LessEq,
                    CmpOp::Gt => Code::Greater,
                    CmpOp::Ge => Code::GreaterEq,
                };
                self.emit(code, line);
            }
            Op::Unary(op, _) => {
                let code = match op {
                    UnOp::Neg => Code::Neg,
                    UnOp::Not => Code::Not,
                    UnOp::BitNot => Code::BitNot,
                };
                self.emit(code, line);
            }
            Op::Fit(limit, _) => {
                self.emit(Code::Fit(*limit), line);
            }
            Op::Convert(_) => {
                let to = inst.result.map(|r| match &self.f.regs[r.0] {
                    Type::Opt(inner) => &**inner,
                    other => other,
                });
                let code = match to {
                    Some(Type::I64) => Some(Code::ToInt),
                    Some(Type::F64) => Some(Code::ToFloat),
                    Some(Type::Dec) => Some(Code::ToDecimal),
                    // The VM takes an Int beside an UnsignedInteger64 as it is
                    Some(Type::U64) => None,
                    _ => return Err("internal error: no such conversion".into()),
                };
                if let Some(code) = code {
                    self.emit(code, line);
                }
            }
            Op::ToString(_) => {
                self.emit(Code::ToString, line);
            }
            Op::Concat(list) => {
                self.emit(Code::Concat(list.len()), line);
            }
            Op::Call(callee, args) => self.call(callee, args.len(), line)?,
            Op::Closure(index, captures) => {
                self.emit(Code::MakeClosure(*index, captures.len()), line);
            }
            // The VM leaves the error where this can take it
            Op::Caught => {}
            Op::HoldTrace => {
                self.emit(Code::HoldTrace, line);
                gives = false;
            }
            Op::RestoreTrace => {
                self.emit(Code::RestoreTrace, line);
                gives = false;
            }
            Op::Args => {
                self.emit(Code::Args, line);
            }
            Op::CheckInvariant => {
                self.emit(Code::CheckInvariant, line);
            }
            Op::Is(_, ty) => {
                let test = match ty {
                    Type::I64 => TypeTest::Int,
                    Type::F64 => TypeTest::Float,
                    Type::Dec => TypeTest::Decimal,
                    Type::U64 => TypeTest::ULong,
                    Type::Bool => TypeTest::Bool,
                    Type::Char => TypeTest::Char,
                    Type::Str => TypeTest::Str,
                    Type::List => TypeTest::List,
                    Type::Iface(name) => TypeTest::Classes((self.tables.set)(name)),
                    Type::Obj(class) => {
                        let name = &self.tables.classes[*class].name;
                        TypeTest::Classes((self.tables.set)(name))
                    }
                    _ => return Err("internal error: no such type test".into()),
                };
                self.emit(Code::Is(test), line);
            }
            Op::LoadStatic(place) => {
                self.emit(Code::LoadStatic(*place), line);
            }
            Op::StoreStatic(place, _) => {
                self.emit(Code::StoreStatic(*place), line);
                gives = false;
            }
            Op::New(class) => {
                self.emit(Code::New(*class), line);
            }
            Op::GetField(_, index) => {
                self.emit(Code::GetField(*index), line);
            }
            Op::SetField(_, index, _) => {
                self.emit(Code::SetField(*index), line);
                gives = false;
            }
            // Only the type changes
            Op::Wrap(_) | Op::Unwrap(_) => {}
            Op::NewArray(list) => {
                self.emit(Code::NewArray(list.len()), line);
            }
            Op::NewTuple(list) => {
                self.emit(Code::NewTuple(list.len()), line);
            }
            Op::NewList(list) => {
                self.emit(Code::NewList(list.len()), line);
            }
            Op::NewMap(pairs) => {
                self.emit(Code::NewMap(pairs.len()), line);
            }
            Op::TupleGet(_, place) => {
                self.constant(Value::Int(*place as i64), line);
                self.emit(Code::GetIndex, line);
            }
            Op::Index(..) => {
                self.emit(Code::GetIndex, line);
            }
            Op::SetIndex(..) => {
                self.emit(Code::SetIndex, line);
                gives = false;
            }
            Op::Slice(.., inclusive) => {
                self.emit(Code::Slice(*inclusive), line);
            }
            Op::Len(_) => {
                self.emit(Code::Length, line);
            }
            Op::Native(name, _) => {
                let builtin = if name == "copy" {
                    Some(Builtin::Copy)
                } else if name == "charfrom" {
                    Some(Builtin::CharFrom)
                } else {
                    name.split_once('.').and_then(|(class, name)| Builtin::find(class, name))
                };
                let builtin = builtin.ok_or_else(|| format!("internal error: no native {name}"))?;
                self.emit(Code::Builtin(builtin), line);
            }
            Op::Check(kind, _) => {
                let code = match kind {
                    Check::Require => Code::Require,
                    Check::Ensure => Code::Ensure,
                    Check::Invariant => Code::Invariant,
                    Check::Assert => Code::Assert,
                    Check::Step => Code::Step,
                };
                self.emit(code, line);
                gives = false;
            }
            Op::CheckEqual(..) => {
                self.emit(Code::AssertEq, line);
                gives = false;
            }
            other => return Err(format!("internal error: no code yet for {other:?}")),
        }
        match inst.result {
            Some(r) if !self.kept[r.0] => {
                let slot = self.slot(r);
                self.emit(Code::Store(slot), line);
            }
            Some(_) => {}
            // The VM's calls always leave something
            None if gives => {
                self.emit(Code::Pop, line);
            }
            None => {}
        }
        Ok(())
    }
}

// One function: its blocks one after another, then the jump targets filled in
/// The code, and where each of the function's marks ended up in it
pub fn chunk(f: &Function, tables: &Tables) -> Result<(Chunk, Vec<usize>), String> {
    let (mut kept, uses) = on_stack(f)?;
    // A local that starts as a parameter simply is its slot
    let mut locals: Vec<Option<usize>> = vec![None; f.locals.len()];
    let mut aliases = 0;
    for inst in f.blocks.first().map_or(&[][..], |b| &b.code) {
        match inst.op {
            Op::Store(local, r) if r.0 < f.params.len() && uses[r.0] == 1 => {
                locals[local] = Some(r.0);
                aliases += 1;
            }
            _ => break,
        }
    }
    let mut next = f.params.len();
    let locals = locals.into_iter()
        .map(|slot| {
            slot.unwrap_or_else(|| {
                next += 1;
                next - 1
            })
        })
        .collect();
    // An unused value is popped, not stored
    for (r, n) in uses.iter().enumerate() {
        if *n == 0 {
            kept[r] = false;
        }
    }
    let mut w = Writer { tables, chunk: Chunk::default(), kept, slots: HashMap::new(), locals, next, f };
    let mut starts = Vec::new();
    let mut jumps: Vec<(usize, BlockId)> = Vec::new();
    for (number, block) in f.blocks.iter().enumerate() {
        starts.push(w.chunk.code.len());
        let skip = if number == 0 { aliases } else { 0 };
        for inst in &block.code[skip..] {
            w.inst(inst)?;
        }
        let end = block.end.as_ref().ok_or("internal error: open block")?;
        let line = block.line;
        let next = BlockId(number + 1);
        // A call inside "try" pushes its values after the "Try"
        if !matches!(end, Terminator::Invoke { .. }) {
            w.push(&taken(end), line);
        }
        match end {
            Terminator::Jump(to) => {
                if *to != next {
                    jumps.push((w.emit(Code::Jump(0), line), *to));
                }
            }
            Terminator::Branch(_, then, other) => {
                jumps.push((w.emit(Code::JumpIfFalse(0), line), *other));
                if *then != next {
                    jumps.push((w.emit(Code::Jump(0), line), *then));
                }
            }
            Terminator::Return(value) => {
                if value.is_none() {
                    w.constant(Value::Nothing, line);
                }
                w.emit(Code::Return, line);
            }
            Terminator::MissingReturn => {
                w.emit(Code::MissingReturn, line);
            }
            Terminator::Throw(_, to) | Terminator::Rethrow(_, to) => {
                // "Throw" takes its value before the stack is cut back
                if let Some(to) = to {
                    jumps.push((w.emit(Code::Try(0), line), *to));
                }
                let again = matches!(end, Terminator::Rethrow(..));
                w.emit(if again { Code::Rethrow } else { Code::Throw }, line);
            }
            Terminator::Invoke { result, callee, args, ok, error } => {
                jumps.push((w.emit(Code::Try(0), line), *error));
                w.push(&taken(end), line);
                let count = args.len();
                w.call(callee, count, line)?;
                w.emit(Code::EndTry, line);
                match result {
                    Some(r) if uses[r.0] > 0 => {
                        let slot = w.slot(*r);
                        w.emit(Code::Store(slot), line);
                    }
                    _ => {
                        w.emit(Code::Pop, line);
                    }
                }
                if *ok != next {
                    jumps.push((w.emit(Code::Jump(0), line), *ok));
                }
            }
        }
    }
    for (at, to) in jumps {
        w.chunk.code[at] = match w.chunk.code[at] {
            Code::JumpIfFalse(_) => Code::JumpIfFalse(starts[to.0]),
            Code::Try(_) => Code::Try(starts[to.0]),
            _ => Code::Jump(starts[to.0]),
        };
    }
    let marks = f.marks.iter().map(|b| starts[b.0]).collect();
    Ok((w.chunk, marks))
}
