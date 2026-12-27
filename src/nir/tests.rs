use super::*;
use super::{print, verify};

// total(prices): the example of docs/NIR.md
fn total() -> Module {
    let mut f = Function::new("total", &[Type::Array(Box::new(Type::I64))], Type::I64);
    let prices = f.params[0];
    let sum = f.local("sum", Type::I64);
    let i = f.local("i", Type::I64);
    let (start, head, body, done) = (BlockId(0), f.block(), f.block(), f.block());

    let length = f.value(start, Type::I64, Op::Len(prices), 2);
    let zero = f.value(start, Type::I64, Op::Const(Const::Int(0)), 2);
    let some = f.value(start, Type::Bool, Op::Compare(CmpOp::Gt, length, zero), 2);
    f.effect(start, Op::Check(Check::Require, some), 2);
    f.effect(start, Op::Store(sum, zero), 3);
    f.effect(start, Op::Store(i, zero), 4);
    f.end(start, Terminator::Jump(head));

    let at = f.value(head, Type::I64, Op::Load(i), 4);
    let count = f.value(head, Type::I64, Op::Len(prices), 4);
    let more = f.value(head, Type::Bool, Op::Compare(CmpOp::Lt, at, count), 4);
    f.end(head, Terminator::Branch(more, body, done));

    let price = f.value(body, Type::I64, Op::Index(prices, at), 4);
    let so_far = f.value(body, Type::I64, Op::Load(sum), 5);
    let next = f.value(body, Type::I64, Op::Binary(BinOp::Add, so_far, price), 5);
    f.effect(body, Op::Store(sum, next), 5);
    let one = f.value(body, Type::I64, Op::Const(Const::Int(1)), 4);
    let after = f.value(body, Type::I64, Op::Binary(BinOp::Add, at, one), 4);
    f.effect(body, Op::Store(i, after), 4);
    f.end(body, Terminator::Jump(head));

    let result = f.value(done, Type::I64, Op::Load(sum), 7);
    f.end(done, Terminator::Return(Some(result)));
    Module { functions: vec![f], ..Module::default() }
}

#[test]
fn a_good_function_passes_and_prints() {
    let m = total();
    verify::module(&m).unwrap();
    let text = print::module(&m);
    for line in [
        "fn total(%0: array i64) -> i64",
        "  locals $sum: i64, $i: i64",
        "  %3 = gt.i64 %1, %2",
        "  require %3",
        "  branch %6 ? b2 : b3",
        "  %7 = index %0, %4",
        "  %9 = add.i64 %8, %7",
        "  store $sum, %9",
        "  ret %12",
    ] {
        assert!(text.lines().any(|l| l == line), "missing '{line}' in:\n{text}");
    }
}

// Each change breaks one rule
#[test]
fn a_wrong_function_is_refused() {
    let cases: [(&str, fn(&mut Function)); 9] = [
        ("has no end", |f| f.blocks[1].end = None),
        ("which is not there", |f| f.blocks[0].end = Some(Terminator::Jump(BlockId(9)))),
        ("is made twice", |f| {
            let again = f.blocks[1].code[0].clone();
            f.blocks[2].code.push(again);
        }),
        ("used before it is made", |f| f.blocks[0].end = Some(Terminator::Return(Some(Reg(7))))),
        ("$sum is read before", |f| { f.blocks[0].code.remove(4); }),
        ("but the result is f64", |f| f.regs[2] = Type::F64),
        ("is i64, not bool", |f| {
            f.blocks[1].end = Some(Terminator::Branch(Reg(4), BlockId(2), BlockId(3)));
        }),
        ("ret does not match", |f| f.returns = Type::Void),
        ("has no length", |f| f.regs[0] = Type::I64),
    ];
    for (message, damage) in cases {
        let mut m = total();
        damage(&mut m.functions[0]);
        let error = verify::module(&m).expect_err(message);
        assert!(error.contains(message), "{message}: {error}");
    }
}

// Objects, calls, optional values and errors
#[test]
fn calls_fields_and_errors_are_checked() {
    let mut m = Module::default();
    m.classes.push(Class {
        name: "Problem".into(),
        fields: vec![("message".into(), Type::Str)],
        methods: Vec::new(),
    });
    let mut risky = Function::new("risky", &[], Type::I64);
    let value = risky.value(BlockId(0), Type::I64, Op::Const(Const::Int(1)), 1);
    risky.end(BlockId(0), Terminator::Return(Some(value)));

    let mut f = Function::new("main", &[], Type::Opt(Box::new(Type::Str)));
    let (ok, failed) = (f.block(), f.block());
    let got = f.register(Type::I64);
    f.end(BlockId(0), Terminator::Invoke {
        result: Some(got), callee: Callee::Function(0), args: Vec::new(), ok, error: failed,
    });
    let empty = f.value(ok, Type::Opt(Box::new(Type::Str)), Op::Const(Const::Null(Type::Str)), 2);
    f.end(ok, Terminator::Return(Some(empty)));
    let error = f.value(failed, Type::Obj(0), Op::Caught, 3);
    let message = f.value(failed, Type::Str, Op::GetField(error, 0), 3);
    let wrapped = f.value(failed, Type::Opt(Box::new(Type::Str)), Op::Wrap(message), 3);
    f.end(failed, Terminator::Return(Some(wrapped)));
    m.functions = vec![risky, f];
    verify::module(&m).unwrap();
    assert!(print::module(&m).contains("%0 = invoke risky() -> ok b1, error b2"));

    // The result of a call that threw is not there
    let lost = m.functions[1].value(failed, Type::Str, Op::ToString(got), 4);
    let _ = lost;
    let error = verify::module(&m).unwrap_err();
    assert!(error.contains("used before it is made"), "{error}");
}
