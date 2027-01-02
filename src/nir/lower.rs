// From the checked tree to NIR. A function that uses something not handled
// here yet stays "external", and the old compiler's code runs for it.
use super::{print, *};
use crate::ast::{self, AssignOp, BinaryOp, Expr, Stmt, StmtKind, UnaryOp};
use crate::checker::{order_args, Narrows, Owners};
use crate::classes::{self, Classes};
use std::cell::RefCell;
use std::collections::HashMap;

/// Code the VM keeps at "index", besides the program's functions
pub enum Root {
    Script,       // Static values, top-level statements, then "main"
    Test(usize),  // The body of a test
    Start(usize), // Static values, then a call of the test body at this index
}

/// A function the VM does not have: a function value, or a copy of a generic
pub struct Extra {
    pub name: String,            // As the VM names it
    pub key: String,             // Tells function values apart in a REPL
    pub lambda: bool,            // A function value, not a copy
}

// "Not handled yet"
type Lowered<T> = Option<T>;

type Signature = (Vec<Type>, Type);

// What all functions share while being lowered. The RefCells collect what is found on the way
struct Context<'a> {
    program: &'a ast::Program,
    classes: Classes<'a>,
    owners: &'a Owners,
    narrows: &'a Narrows,
    signatures: Vec<Lowered<Signature>>,  // By function index, as the VM has them
    constructors: Vec<usize>,             // By class
    invariants: Vec<Option<usize>>,       // By class
    vtables: Vec<Vec<usize>>,             // By class
    statics: Vec<(&'a str, &'a ast::Field)>, // By place
    static_methods: HashMap<(&'a str, &'a str), usize>,
    added: usize, // The index of the first method that "extend" adds
    base: usize,  // The index of the first function made here
    extras: RefCell<Vec<(Extra, Function)>>,
    copies: RefCell<HashMap<String, usize>>, // What has been copied already
    waiting: RefCell<Vec<Waiting<'a>>>,      // Copies whose body is still to do
}

// A generic copy whose number is given but whose body is not lowered yet
struct Waiting<'a> {
    index: usize,
    class: Option<(usize, bool)>, // A generic method: its class, and is it public
    f: &'a ast::Function,
    bound: Vec<(String, Type)>,
}

// More than this is a generic function that keeps making new types
const COPIES: usize = 200;

// Written type to NIR type; None: not a type this step handles
// The type a name stands for, if it is handled. "bound" gives "T", "K", "V"
fn resolve(program: &ast::Program, t: &ast::Type, bound: &[(&str, Type)]) -> Lowered<Type> {
    let each = |t: &ast::Type| resolve(program, t, bound);
    let base = if t.name == "function" {
        let params = t.items.iter().map(each).collect::<Lowered<_>>()?;
        Type::Fn(params, Box::new(each(t.of.as_ref()?)?))
    } else if let Some(of) = &t.of {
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
        // A program's own type wins over a built-in one with its name
        let class = program.classes.iter().position(|c| c.name == t.name);
        let listed = program.enums.iter().find(|e| e.name == t.name);
        let interface = program.interfaces.iter().any(|i| i.name == t.name);
        match t.name.as_str() {
            _ if interface => Type::Iface(t.name.clone()),
            _ if class.is_some() => Type::Obj(class?),
            // A value of an enum is a value of its base type
            _ if listed.is_some() => resolve(program, &listed?.base, &[])?,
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

// Does the written type speak of "T"?
fn mentions(t: &ast::Type, generics: &[String]) -> bool {
    generics.contains(&t.name)
        || t.of.as_ref().map_or(false, |of| mentions(of, generics))
        || t.items.iter().any(|i| mentions(i, generics))
}

// Finds what "T" is by holding the written type against a value's type
fn unify(t: &ast::Type, found: &Type, generics: &[String], bound: &mut Vec<(String, Type)>) {
    let found = if t.nullable { plain(found) } else { found };
    if generics.contains(&t.name) {
        if !bound.iter().any(|(n, _)| *n == t.name) {
            bound.push((t.name.clone(), found.clone()));
        }
        return;
    }
    match (found, &t.of) {
        (Type::Array(item), Some(of)) => unify(of, item, generics, bound),
        (Type::Map(k, v), _) if t.name == "Map" && t.items.len() == 2 => {
            unify(&t.items[0], k, generics, bound);
            unify(&t.items[1], v, generics, bound);
        }
        (Type::Tuple(items), _) => {
            for (t, item) in t.items.iter().zip(items) {
                unify(t, item, generics, bound);
            }
        }
        (Type::Fn(params, returns), Some(of)) => {
            for (t, param) in t.items.iter().zip(params) {
                unify(t, param, generics, bound);
            }
            unify(of, returns, generics, bound);
        }
        _ => {}
    }
}

/// What a value of type "found" is once it fits a sized type
pub fn fitted(limit: Limit, found: &Type) -> Type {
    let base = match limit {
        Limit::UInt64 => Type::U64,
        Limit::Float32 => Type::F64,
        Limit::AnsiChar | Limit::WideChar => Type::Char,
        Limit::ShortString | Limit::AnsiString => Type::Str,
        _ => Type::I64,
    };
    // Text that is not such a number gives null
    let from_text = *plain(found) == Type::Str && base != Type::Str;
    if from_text || matches!(found, Type::Opt(_)) {
        Type::Opt(Box::new(base))
    } else {
        base
    }
}

fn views(bound: &[(String, Type)]) -> Vec<(&str, Type)> {
    bound.iter().map(|(n, t)| (n.as_str(), t.clone())).collect()
}

fn signature(program: &ast::Program, f: &ast::Function) -> Lowered<Signature> {
    if !f.generics.is_empty() || f.native {
        return None;
    }
    let params = f.params.iter().map(|p| simple(program, &p.ty)).collect::<Lowered<_>>()?;
    Some((params, simple(program, &f.returns)?))
}

// The kind of thing behind each function number
// What the code of one function index is made from
enum Unit<'a> {
    Free(&'a ast::Function),
    Constructor(usize, &'a ast::Function),
    Method(usize, &'a ast::Function, &'a [ast::Contract], bool), // true: public
    Invariant(usize),
    Later, // Not lowered yet
}

// The entry point
/// One NIR function for each that the VM has, in the same order
pub fn program(
    program: &ast::Program,
    owners: &Owners,
    narrows: &Narrows,
    base: usize, // Where new functions go in the VM; 0: right after the others
    roots: &[(usize, Root)],
) -> Result<(Module, Vec<Extra>), String> {
    let classes = classes::build(program)?;
    let empty = Box::leak(Box::new(ast::Function {
        name: String::new(),
        params: Vec::new(),
        returns: ast::Type { name: "Void".into(), of: None, nullable: false, items: Vec::new() },
        contracts: Vec::new(),
        body: Vec::new(),
        line: 0,
        native: false,
        generics: Vec::new(),
        throws: false,
        errors: Vec::new(), bounds: Vec::new(),
    }));
    let mut units: Vec<(String, Lowered<Signature>, Unit)> = program.functions.iter()
        .map(|f| (f.name.clone(), signature(program, f), Unit::Free(f)))
        .collect();
    let mut constructors = Vec::new();
    let mut invariants = Vec::new();
    let mut methods: HashMap<(&str, &str), usize> = HashMap::new();
    for (class, def) in program.classes.iter().enumerate() {
        let info = &classes[def.name.as_str()];
        let f: &ast::Function = info.constructor().map_or(empty, |m| &m.function);
        let own = Type::Obj(class);
        let params = f.params.iter().map(|p| simple(program, &p.ty)).collect::<Lowered<Vec<_>>>();
        let sig = params.map(|p| ([vec![own.clone()], p].concat(), own.clone()));
        constructors.push(units.len());
        units.push((def.name.clone(), sig, Unit::Constructor(class, f)));
        for m in def.methods.iter().filter(|m| m.function.name != def.name) {
            let sig = signature(program, &m.function)
                .map(|(p, r)| ([vec![own.clone()], p].concat(), r));
            // An override runs with the contracts of the first declaration
            let (_, slot) = info.slot(&m.function.name).ok_or("internal error: no slot")?;
            // Even without invariants of its own: a child class may add some
            let unit = Unit::Method(class, &m.function, &slot.root.function.contracts, m.public);
            methods.insert((def.name.as_str(), m.function.name.as_str()), units.len());
            units.push((format!("{}.{}", def.name, m.function.name), sig, unit));
        }
        let has = !info.invariants.is_empty();
        invariants.push(has.then_some(units.len()));
        if has {
            let name = format!("{}.invariant", def.name);
            units.push((name, Some((vec![own], Type::Void)), Unit::Invariant(class)));
        }
    }
    let mut static_methods = HashMap::new();
    for def in &program.classes {
        for m in &def.static_methods {
            let key = (def.name.as_str(), m.function.name.as_str());
            static_methods.insert(key, units.len());
            let name = format!("{}.{}", def.name, m.function.name);
            units.push((name, signature(program, &m.function), Unit::Free(&m.function)));
        }
    }
    let vtables: Vec<Vec<usize>> = program.classes.iter()
        .map(|def| {
            classes[def.name.as_str()].vtable.iter()
                .map(|s| methods[&(s.owner.name.as_str(), s.method.function.name.as_str())])
                .collect()
        })
        .collect();
    let statics: Vec<(&str, &ast::Field)> = program.classes.iter()
        .flat_map(|def| def.statics.iter().map(move |f| (def.name.as_str(), f)))
        .collect();
    let (units, signatures): (Vec<_>, Vec<_>) = units.into_iter()
        .map(|(name, sig, unit)| ((name, unit), sig))
        .unzip();
    let added = signatures.len();
    // The extension methods have their indexes next, then the rest of the VM's
    let extended: usize = program.extensions.iter().map(|x| x.methods.len()).sum();
    let base = base.max(added + extended);
    let context = Context {
        program, classes, owners, narrows, signatures, constructors, invariants, vtables,
        statics, static_methods, added, base,
        extras: Default::default(), copies: Default::default(), waiting: Default::default(),
    };

    let mut module = Module::default();
    for (class, def) in program.classes.iter().enumerate() {
        let info = &context.classes[def.name.as_str()];
        module.classes.push(Class {
            name: def.name.clone(),
            fields: info.fields.iter()
                .map(|(f, _)| (f.name.clone(), simple(program, &f.ty).unwrap_or(Type::Void)))
                .collect(),
            methods: context.vtables[class].clone(),
            parent: def.parent.as_ref()
                .and_then(|p| program.classes.iter().position(|c| c.name == *p)),
            record: def.record,
            invariants: !info.invariants.is_empty(),
            interfaces: info.interfaces.iter().map(|i| i.to_string()).collect(),
        });
    }
    for (class, field) in &context.statics {
        let ty = simple(program, &field.ty).unwrap_or(Type::Void);
        module.statics.push((format!("{class}.{}", field.name), ty));
    }
    for ((name, unit), sig) in units.into_iter().zip(&context.signatures) {
        let built = sig.as_ref().and_then(|(params, returns)| {
            let (class, f, contracts, constructor, public) = match unit {
                Unit::Free(f) => (None, f, &f.contracts[..], false, false),
                Unit::Constructor(c, f) => (Some(c), f, &f.contracts[..], true, false),
                Unit::Method(c, f, contracts, public) => (Some(c), f, contracts, false, public),
                Unit::Invariant(c) => return Builder::invariant(&context, &name, c),
                Unit::Later => return None,
            };
            let library = match class {
                Some(c) => program.classes[c].line,
                None => f.line,
            } / crate::loader::STRIDE >= crate::loader::LIBRARY;
            let mut made =
                Builder::function(
                    &context, &name, f, class, constructor, public, contracts, params, returns,
                    Vec::new(),
                )?;
            made.library = library;
            Some(made)
        });
        module.functions.push(built.unwrap_or_else(|| {
            let (params, returns) = sig.clone().unwrap_or((Vec::new(), Type::Void));
            let mut stub = Function::new(&name, &params, returns);
            stub.external = true;
            stub
        }));
    }
    for (index, root) in roots {
        while module.functions.len() < context.base {
            module.functions.push(Function::stub("?"));
        }
        let made = match root {
            Root::Script => Builder::script(&context),
            Root::Test(number) => {
                let test = &program.tests[*number];
                let b = Builder::new(&context, Function::new("test", &[], Type::Void), test.line);
                b.body(test, &Type::Void)
            }
            Root::Start(body) => Builder::start(&context, *body),
        };
        module.functions[*index] = made.unwrap_or_else(|| Function::stub(&format!("root {index}")));
    }
    loop {
        // The oldest first: one function that keeps asking for copies of
        // itself does not take them all before the others are done
        let next = {
            let mut waiting = context.waiting.borrow_mut();
            (!waiting.is_empty()).then(|| waiting.remove(0))
        };
        match next {
            Some(waiting) => Builder::copy_body(&context, waiting),
            None => break,
        }
    }
    let made = context.extras.take();
    let mut extras = Vec::new();
    if !made.is_empty() {
        while module.functions.len() < context.base {
            module.functions.push(Function::stub("?"));
        }
        for (extra, f) in made {
            extras.push(extra);
            module.functions.push(f);
        }
    }
    Ok((module, extras))
}

// What an assignment writes to
#[derive(Clone, Copy)]
enum Place<'a> {
    Local(usize),
    Static(usize),
    Field(Reg, usize),
    Index(Reg, Reg),
    Property(Reg, &'a str, &'a str), // The object, its class and the name
}

// A range being counted through: the locals that hold it
struct Counting {
    counter: usize, // For characters, their codes
    end: usize,
    step: usize,
    inclusive: bool,
    chars: bool,
}

struct Round {
    head: BlockId,
    again: BlockId, // Where "continue" goes
    out: BlockId,   // Where "break" goes
}

struct Loop {
    out: BlockId,
    again: BlockId,
    defers: usize, // How many were waiting when the loop was entered
}

// A statement that "defer" put off, and what was around it there
struct Deferred {
    // Borrowed: it is in the block being lowered for as long as this is kept.
    // A copy would not do, as what the checker found is kept by address
    statement: *const Stmt,
    scope: Vec<(String, usize)>,
    handler: Option<BlockId>,
}

struct Builder<'a> {
    context: &'a Context<'a>,
    f: Function,
    at: BlockId,                   // Where instructions go now
    scope: Vec<(String, usize)>,   // Names seen here, and their locals
    loops: Vec<Loop>,
    defers: Vec<Deferred>,
    line: usize,
    // With "ensures": every "return" goes through the checks here
    exit: Option<(BlockId, Option<usize>)>, // Block and the local of the result
    result: Option<usize>,                  // What "result" reads in "ensures"
    olds: Vec<(Expr, usize)>,               // old(...) values saved on entry
    class: Option<usize>,                   // Of a method or constructor
    it: Option<usize>,                      // What "?." stands for
    handler: Option<BlockId>,               // Catches what is thrown here
    bound: Vec<(String, Type)>,             // What "T" is in this copy
}

impl Context<'_> {
    // Enough of a module to write a type by name
    fn class_names(&self) -> Module {
        let classes = self.program.classes.iter()
            .map(|c| Class {
                name: c.name.clone(), fields: Vec::new(), methods: Vec::new(), parent: None,
                record: c.record, invariants: false, interfaces: Vec::new(),
            })
            .collect();
        Module { classes, ..Module::default() }
    }
}

impl<'a> Builder<'a> {
    #[allow(clippy::too_many_arguments)]
    fn function(
        context: &'a Context<'a>,
        name: &str,
        f: &ast::Function,
        class: Option<usize>,
        constructor: bool,
        public: bool, // A public method checks the invariants
        contracts: &[ast::Contract],
        params: &[Type],
        returns: &Type,
        bound: Vec<(String, Type)>, // What "T" is in a copy
    ) -> Lowered<Function> {
        // A constructor's code returns nothing until the object is given back
        let gives = !constructor && *returns != Type::Void;
        let mut b = Builder::new(context, Function::new(name, params, returns.clone()), f.line);
        b.class = class;
        b.bound = bound;
        // "self" comes first, then the parameters
        let names: Vec<&str> = (params.len() > f.params.len()).then_some("self").into_iter()
            .chain(f.params.iter().map(|p| p.name.as_str()))
            .collect();
        for (number, (name, ty)) in names.iter().zip(params).enumerate() {
            let local = b.declare(name, ty.clone());
            b.effect(Op::Store(local, Reg(number)));
        }
        if public {
            b.effect(Op::CheckInvariant);
        }
        for c in contracts.iter().filter(|c| c.requires) {
            b.line = c.line;
            let holds = b.boolean(&c.condition)?;
            b.effect(Op::Check(Check::Require, holds));
        }
        let ensures: Vec<&ast::Contract> = contracts.iter().filter(|c| !c.requires).collect();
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
        }
        if !ensures.is_empty() || constructor || public {
            let result = gives.then(|| b.f.local("result", returns.clone()));
            b.exit = Some((b.f.block(), result));
        }
        // An error that leaves a public method must not leave a broken object:
        // the invariants are checked on that way out too
        let cleanup = public.then(|| b.f.block());
        b.handler = cleanup;
        let mut skip = 0;
        if let Some(class) = class.filter(|_| constructor) {
            skip = b.set_up(class, f)?;
        }
        b.block(&f.body[skip..])?;
        if gives {
            b.end(Terminator::MissingReturn);
        } else if let Some((exit, _)) = b.exit {
            b.end(Terminator::Jump(exit));
        } else {
            b.end(Terminator::Return(None));
        }
        b.handler = None;
        if let Some(cleanup) = cleanup {
            b.at = cleanup;
            let error = b.value(b.error_type()?, Op::Caught);
            b.effect(Op::CheckInvariant);
            b.end(Terminator::Rethrow(error, None));
        }
        if let Some((exit, result)) = b.exit {
            b.at = exit;
            // "ensures" sees "self" and the parameters, not later locals
            b.scope = names.iter().enumerate().map(|(n, name)| (name.to_string(), n)).collect();
            b.result = result;
            for c in &ensures {
                b.line = c.line;
                let holds = b.boolean(&c.condition)?;
                b.effect(Op::Check(Check::Ensure, holds));
            }
            if public {
                b.effect(Op::CheckInvariant);
            }
            let value = if constructor {
                Some(b.load(0)) // "new" gives back the object
            } else {
                result.map(|local| b.load(local))
            };
            b.end(Terminator::Return(value));
        }
        prune(&mut b.f);
        Some(b.f)
    }

    // The function that checks the invariants of a class
    fn invariant(context: &'a Context<'a>, name: &str, class: usize) -> Lowered<Function> {
        let def = &context.program.classes[class];
        let info = &context.classes[def.name.as_str()];
        let own = Type::Obj(class);
        let mut b = Builder::new(context, Function::new(name, &[own.clone()], Type::Void), def.line);
        b.class = Some(class);
        let local = b.declare("self", own);
        b.effect(Op::Store(local, Reg(0)));
        for invariant in &info.invariants {
            b.line = invariant.line;
            let holds = b.boolean(&invariant.condition)?;
            b.effect(Op::Check(Check::Invariant, holds));
        }
        b.end(Terminator::Return(None));
        prune(&mut b.f);
        b.f.library = def.line / crate::loader::STRIDE >= crate::loader::LIBRARY;
        Some(b.f)
    }

    fn new(context: &'a Context<'a>, f: Function, line: usize) -> Builder<'a> {
        Builder {
            context,
            f,
            at: BlockId(0),
            scope: Vec::new(),
            loops: Vec::new(),
            defers: Vec::new(),
            line,
            exit: None,
            result: None,
            olds: Vec::new(),
            class: None,
            it: None,
            handler: None,
            bound: Vec::new(),
        }
    }

    // The type written here, in this copy
    fn written(&self, t: &ast::Type) -> Lowered<Type> {
        resolve(self.context.program, t, &views(&self.bound))
    }

    // The signature of a function, whether it is one the VM has or a new one
    fn signature_of(&self, index: usize) -> Lowered<Signature> {
        match index.checked_sub(self.context.base) {
            Some(place) => {
                let extras = self.context.extras.borrow();
                let f = &extras.get(place)?.1;
                let params = f.params.iter().map(|r| f.regs[r.0].clone()).collect();
                Some((params, f.returns.clone()))
            }
            None => self.context.signatures.get(index)?.clone(),
        }
    }

    // Makes (or reuses) the copy of a generic function for one set of types
    // A copy of a generic function or extension method for the types "bound"
    // says. "own" is the type of "self". Gives its index
    fn copy(
        &mut self,
        f: &'a ast::Function,
        name: String,
        fallback: usize,
        own: Option<Type>,
        bound: Vec<(String, Type)>,
        class: Option<(usize, bool)>,
    ) -> Lowered<usize> {
        let context = self.context;
        let key = format!("{fallback} {own:?} {bound:?}");
        if let Some(&index) = context.copies.borrow().get(&key) {
            return Some(index);
        }
        // Too many: the one copy that takes anything serves all the others
        if context.extras.borrow().len() >= COPIES && bound.iter().any(|(_, t)| *t != Type::Any) {
            let own = own.map(|t| match t {
                Type::Array(_) => Type::Array(Box::new(Type::Any)),
                Type::Map(..) => Type::Map(Box::new(Type::Any), Box::new(Type::Any)),
                other => other,
            });
            let bound = bound.into_iter().map(|(n, _)| (n, Type::Any)).collect();
            return self.copy(f, name, fallback, own, bound, class);
        }
        let view = views(&bound);
        let mut params: Vec<Type> = own.iter().cloned().collect();
        for p in &f.params {
            params.push(resolve(context.program, &p.ty, &view)?);
        }
        let returns = resolve(context.program, &f.returns, &view)?;
        let types: Vec<String> = bound.iter()
            .map(|(_, t)| print::ty(&self.context.class_names(), t))
            .collect();
        let shown = match types.join(", ") {
            t if t.is_empty() => name.clone(),
            t => format!("{name}<{t}>"),
        };
        let mut stub = Function::new(&shown, &params, returns.clone());
        stub.external = true;
        stub.library = f.line / crate::loader::STRIDE >= crate::loader::LIBRARY;
        let index = context.base + context.extras.borrow().len();
        let extra = Extra { name, key: shown.clone(), lambda: false };
        context.extras.borrow_mut().push((extra, stub));
        // The body is lowered later: a copy may ask for the next one, and so on
        context.copies.borrow_mut().insert(key, index);
        context.waiting.borrow_mut().push(Waiting { index, class, f, bound });
        Some(index)
    }

    fn copy_body(context: &'a Context<'a>, waiting: Waiting<'a>) {
        let Waiting { index, class, f, bound } = waiting;
        let (params, shown, returns, library) = {
            let stub = &context.extras.borrow()[index - context.base].1;
            let params: Vec<Type> = stub.params.iter().map(|r| stub.regs[r.0].clone()).collect();
            (params, stub.name.clone(), stub.returns.clone(), stub.library)
        };
        let made = Builder::function(
            context, &shown, f, class.map(|(c, _)| c), false, class.map_or(false, |(_, public)| public),
            &f.contracts, &params, &returns, bound,
        );
        if let Some(mut made) = made {
            made.library = library;
            context.extras.borrow_mut()[index - context.base].1 = made;
        }
    }

    // Each static value and each top-level statement starts at a mark, and
    // the last mark is where "main" is called: a REPL runs a part of this
    fn script(context: &'a Context<'a>) -> Lowered<Function> {
        let program = context.program;
        let f = Function::new("script", &[], Type::Void);
        let mut b = Builder::new(context, f, 0);
        b.statics()?;
        for s in &program.statements {
            b.mark_here();
            b.statement(s)?;
        }
        b.mark_here();
        if let Some(index) = program.functions.iter().position(|f| f.name == "main") {
            let main = &program.functions[index];
            b.line = main.line;
            let (params, returns) = b.signature_of(index)?;
            let mut args = Vec::new();
            for param in &params {
                let given = b.value(Type::Array(Box::new(Type::Str)), Op::Args);
                args.push(b.coerce(given, param)?);
            }
            b.give(returns, Op::Call(Callee::Function(index), args));
        }
        b.end(Terminator::Return(None));
        prune(&mut b.f);
        Some(b.f)
    }

    fn start(context: &'a Context<'a>, body: usize) -> Lowered<Function> {
        let f = Function::new("script", &[], Type::Void);
        let mut b = Builder::new(context, f, 0);
        b.statics()?;
        b.effect(Op::Call(Callee::Function(body), Vec::new()));
        b.end(Terminator::Return(None));
        prune(&mut b.f);
        Some(b.f)
    }

    fn mark_here(&mut self) {
        let next = self.f.block();
        self.leave(Terminator::Jump(next), next);
        self.f.marks.push(next);
    }

    fn statics(&mut self) -> Lowered<()> {
        let program = self.context.program;
        for def in &program.classes {
            for field in &def.statics {
                if let Some(value) = &field.default {
                    self.line = def.line;
                    self.mark_here();
                    let (place, ty) = self.static_place(&def.name, &field.name)?;
                    let value = self.expression_as(value, &ty)?;
                    self.effect(Op::StoreStatic(place, value));
                }
            }
        }
        Some(())
    }

    // The statements of a function without contracts
    fn body(mut self, f: &ast::Function, returns: &Type) -> Lowered<Function> {
        if !f.contracts.is_empty() {
            return None;
        }
        self.block(&f.body)?;
        self.end(match returns {
            Type::Void => Terminator::Return(None),
            _ => Terminator::MissingReturn,
        });
        prune(&mut self.f);
        Some(self.f)
    }

    // "f(x)" where "f of T": the arguments say what "T" is
    fn generic_call(
        &mut self,
        index: usize,
        f: &'a ast::Function,
        args: &[ast::Arg],
        receiver: Option<(Reg, usize, bool)>, // "self", its class, is it public
    ) -> Lowered<Option<Reg>> {
        let ordered = order_args(f, args).ok()?;
        let mut bound = Vec::new();
        let mut given: HashMap<usize, Reg> = HashMap::new();
        for arg in args {
            let place = ordered.iter()
                .position(|o| o.map_or(false, |value| std::ptr::eq(value, &arg.value)))?;
            let written = &f.params[place].ty;
            let value = if mentions(written, &f.generics) {
                let value = self.expression(&arg.value)?;
                unify(written, &self.type_of(value), &f.generics, &mut bound);
                value
            } else {
                let wanted = self.written(written)?;
                self.expression_as(&arg.value, &wanted)?
            };
            given.insert(place, value);
        }
        // In the order "of" names them
        bound.sort_by_key(|(n, _)| f.generics.iter().position(|g| g == n));
        if bound.len() != f.generics.len() {
            return None;
        }
        let own = receiver.map(|(_, class, _)| Type::Obj(class));
        let name = match receiver {
            Some((_, class, _)) => {
                format!("{}.{}", self.context.program.classes[class].name, f.name)
            }
            None => f.name.clone(),
        };
        let class = receiver.map(|(_, class, public)| (class, public));
        let copy = self.copy(f, name, index, own.clone(), bound.clone(), class)?;
        let (mut params, returns) = self.signature_of(copy)?;
        let mut values = Vec::new();
        if let Some((object, _, _)) = receiver {
            let own = params.remove(0);
            values.push(self.coerce(object, &own)?);
        }
        for (place, param) in f.params.iter().enumerate() {
            let value = match given.get(&place) {
                Some(&value) => self.coerce(value, &params[place])?,
                None => {
                    let hidden = std::mem::take(&mut self.scope);
                    let value = self.expression_as(param.default.as_ref()?, &params[place]);
                    self.scope = hidden;
                    value?
                }
            };
            values.push(value);
        }
        let real = resolve(self.context.program, &f.returns, &views(&bound))?;
        self.typed_call(returns, real, copy, values, f.throws)
    }

    // A call of a copy; shared code gives back less than the caller knows
    fn typed_call(
        &mut self,
        returns: Type,
        real: Type,
        copy: usize,
        values: Vec<Reg>,
        throws: bool,
    ) -> Lowered<Option<Reg>> {
        Some(match self.call_on(returns, Callee::Function(copy), values, throws) {
            Some(result) => Some(self.coerce(result, &real)?),
            None => None,
        })
    }

    // A function value becomes an ordinary function whose first parameters are the captured values
    // "function(x as Int) => x * factor": the code takes what it captures first
    fn lambda(&mut self, node: &Expr, lambda: &ast::Lambda) -> Lowered<Reg> {
        let context = self.context;
        let (used, found) = self.mark(node)?.strip_prefix("captures:")?.split_once('|')?;
        let mut found = found.split(';').map(|written| {
            // A class of a generic one has its whole text for a name
            if context.classes.contains_key(written) {
                return Some(ast::Type { name: written.into(), of: None, nullable: false, items: Vec::new() });
            }
            let tokens = crate::lexer::Lexer::new(written).tokenize().ok()?;
            crate::parser::Parser::new(tokens).type_name().ok()
        });
        let mut names: Vec<&str> = used.split(',').filter(|n| !n.is_empty()).collect();
        if self.class.is_some() && self.resolve("self").is_some() {
            names.retain(|n| *n != "self");
            names.insert(0, "self");
        }
        let mut captured = Vec::new();
        for name in &names {
            let local = self.resolve(name)?;
            captured.push(self.load(local));
        }
        let mut params: Vec<Type> = captured.iter().map(|r| self.type_of(*r)).collect();
        for p in &lambda.params {
            let ty = match p.ty.name.is_empty() {
                true => self.written(&found.next()??)?,
                false => self.written(&p.ty)?,
            };
            params.push(ty);
        }
        names.extend(lambda.params.iter().map(|p| p.name.as_str()));
        let declared = match &lambda.returns {
            Some(t) => Some(self.written(t)?),
            None => None,
        };
        // The library's own are left out of the calls an error shows
        let shown = match lambda.line / crate::loader::STRIDE >= crate::loader::LIBRARY {
            true => String::new(),
            false => format!("function value at line {}", lambda.line % crate::loader::STRIDE),
        };
        let start = declared.clone().unwrap_or(Type::Void);
        let mut b = Builder::new(context, Function::new(&shown, &params, start), lambda.line);
        b.class = self.class;
        b.bound = self.bound.clone();
        for (number, (name, ty)) in names.iter().zip(&params).enumerate() {
            let local = b.declare(name, ty.clone());
            b.effect(Op::Store(local, Reg(number)));
        }
        // A local function calls itself through a value made from the same
        // captures; its number is taken before its body is lowered
        let mut taken = None;
        if let Some(name) = &lambda.name {
            let number = context.extras.borrow().len();
            let empty = Extra { name: String::new(), key: String::new(), lambda: true };
            context.extras.borrow_mut().push((empty, Function::new("", &[], Type::Void)));
            let kind = Type::Fn(params[captured.len()..].to_vec(), Box::new(start_of_self(&declared)));
            let own = b.value(kind.clone(), Op::Closure(context.base + number, (0..captured.len()).map(Reg).collect()));
            let local = b.declare(name, kind);
            b.effect(Op::Store(local, own));
            taken = Some(number);
        }
        if let Some(value) = &lambda.arrow {
            let result = match &declared {
                Some(Type::Void) => {
                    b.any(value)?;
                    None
                }
                Some(wanted) => Some(b.expression_as(value, wanted)?),
                // A call that gives nothing back makes a function that gives nothing
                None => b.any(value)?,
            };
            if declared.is_none() {
                b.f.returns = result.map_or(Type::Void, |r| b.type_of(r));
            }
            b.end(Terminator::Return(result));
        } else {
            b.block(&lambda.body)?;
            b.end(match declared? {
                Type::Void => Terminator::Return(None),
                _ => Terminator::MissingReturn,
            });
        }
        prune(&mut b.f);
        b.f.library = lambda.line / crate::loader::STRIDE >= crate::loader::LIBRARY;
        let returns = b.f.returns.clone();
        let key = format!("{shown} in {}", self.f.name);
        let made = (Extra { name: shown, key, lambda: true }, b.f);
        let index = context.base + taken.unwrap_or_else(|| context.extras.borrow().len());
        match taken {
            Some(number) => context.extras.borrow_mut()[number] = made,
            None => context.extras.borrow_mut().push(made),
        }
        let ty = Type::Fn(params[captured.len()..].to_vec(), Box::new(returns));
        Some(self.value(ty, Op::Closure(index, captured)))
    }

    // The type every error has
    fn error_type(&self) -> Lowered<Type> {
        self.context.classes.get("Error").map(|i| Type::Obj(i.index))
    }

    // A call of code that may throw: inside "try" it has two ways on
    fn call_on(&mut self, returns: Type, callee: Callee, args: Vec<Reg>, throws: bool) -> Option<Reg> {
        match self.handler.filter(|_| throws) {
            Some(error) => {
                let result = (returns != Type::Void).then(|| self.f.register(returns));
                let ok = self.f.block();
                self.leave(Terminator::Invoke { result, callee, args, ok, error }, ok);
                result
            }
            None => self.give(returns, Op::Call(callee, args)),
        }
    }

    // A constructor starts with the parent's one, then the field defaults.
    // Gives how many statements of the body that used up
    fn set_up(&mut self, class: usize, f: &ast::Function) -> Lowered<usize> {
        let context = self.context;
        let def = &context.program.classes[class];
        let info = &context.classes[def.name.as_str()];
        let mut skip = 0;
        if let Some(parent) = &def.parent {
            let base = &context.classes[parent.as_str()];
            let mut args: &[ast::Arg] = &[];
            if let Some(StmtKind::Expr(Expr::Call(callee, given))) = f.body.first().map(|s| &s.kind)
            {
                if **callee == Expr::Super {
                    args = given;
                    skip = 1;
                }
            }
            let index = context.constructors[base.index];
            let (params, _) = context.signatures[index].clone()?;
            let object = self.load(0);
            let object = self.coerce(object, &Type::Obj(base.index))?;
            let mut values = vec![object];
            match base.constructor() {
                Some(m) => values.extend(self.arguments(&m.function, &params[1..], args)?),
                None if args.is_empty() => {}
                None => return None,
            }
            let throws = base.constructor().map_or(false, |m| m.function.throws);
            self.call_on(Type::Obj(base.index), Callee::Function(index), values, throws)?;
        }
        for field in &def.fields {
            if let Some(default) = &field.default {
                let (place, _, _) = info.field(&field.name)?;
                let ty = simple(context.program, &field.ty)?;
                let object = self.load(0);
                // A default sees no local names
                let hidden = std::mem::take(&mut self.scope);
                let value = self.expression_as(default, &ty);
                self.scope = hidden;
                self.effect(Op::SetField(object, place, value?));
            }
        }
        Some(skip)
    }

    // "object.name" where "name" is a field: the object, its place and type
    fn field(&mut self, node: &Expr, object: &Expr, name: &str) -> Lowered<(Reg, usize, Type)> {
        let context = self.context;
        let info = context.classes.get(self.mark(node)?)?;
        let (place, field, _) = info.field(name)?;
        let ty = simple(context.program, &field.ty)?;
        let object = self.expression(object)?;
        let object = self.sure(object);
        let object = self.coerce(object, &Type::Obj(info.index))?;
        Some((object, place, ty))
    }

    // The class of "value.name" when "name" is a property
    fn property(&self, node: &Expr) -> Option<&'a str> {
        self.mark(node)?.strip_prefix("prop:")
    }

    // Calls "get#name" or "set#name" of an object
    fn accessor(
        &mut self,
        object: Reg,
        class: &str,
        method: &str,
        value: Option<Reg>,
    ) -> Lowered<Option<Reg>> {
        let context = self.context;
        let info = context.classes.get(class)?;
        let (number, _) = info.slot(method)?;
        let index = context.vtables[info.index][number];
        let (params, returns) = context.signatures[index].clone()?;
        let mut values = vec![self.coerce(object, &Type::Obj(info.index))?];
        if let Some(value) = value {
            values.push(self.coerce(value, params.get(1)?)?);
        }
        Some(self.call_on(returns, Callee::Virtual(info.index, number), values, false))
    }

    // For "Type.member": ("enum" or "static", the type's name)
    fn type_member(&self, node: &Expr) -> Option<(&'a str, &'a str)> {
        self.mark(node)?.split_once(':').filter(|(k, _)| matches!(*k, "enum" | "static"))
    }

    fn static_place(&self, class: &str, name: &str) -> Lowered<(usize, Type)> {
        let place = self.context.statics.iter()
            .position(|(c, f)| *c == class && f.name == name)?;
        let ty = simple(self.context.program, &self.context.statics[place].1.ty)?;
        Some((place, ty))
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

    // Adds the instructions that turn a value into the wanted type, such as Wrap into "T?"
    // The value as "wanted". The checker has already accepted the program, so
    // an "opt T" where a T is needed is one that was checked against null
    fn coerce(&mut self, r: Reg, wanted: &Type) -> Lowered<Reg> {
        let found = self.type_of(r);
        if found == *wanted {
            return Some(r);
        }
        Some(match (&found, wanted) {
            (Type::I64, Type::Dec | Type::U64) => self.value(wanted.clone(), Op::Convert(r)),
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
            (Type::Obj(child), Type::Obj(parent)) if self.descends(*child, *parent) => {
                self.value(wanted.clone(), Op::Wrap(r))
            }
            (Type::Obj(class), Type::Iface(name)) if self.implements(*class, name) => {
                self.value(wanted.clone(), Op::Wrap(r))
            }
            (Type::Iface(child), Type::Iface(parent)) if self.context.program.interfaces.iter()
                .any(|i| i.name == *child && i.parents.contains(parent)) =>
            {
                self.value(wanted.clone(), Op::Wrap(r))
            }
            _ if erases(&found, wanted) => self.value(wanted.clone(), Op::Wrap(r)),
            _ if erases(wanted, &found) => self.value(wanted.clone(), Op::Unwrap(r)),
            _ => return None,
        })
    }

    fn descends(&self, class: usize, from: usize) -> bool {
        let classes = &self.context.program.classes;
        let mut current = classes.get(class);
        while let Some(def) = current {
            if def.name == classes[from].name {
                return true;
            }
            current = def.parent.as_ref().and_then(|p| classes.iter().find(|c| c.name == *p));
        }
        false
    }

    fn implements(&self, class: usize, name: &str) -> bool {
        let def = &self.context.program.classes[class];
        self.context.classes[def.name.as_str()].interfaces.iter().any(|i| *i == name)
    }

    // After a check the value is unwrapped to the narrower type the checker saw
    // What "is" has shown a variable to be
    fn narrowed(&mut self, node: &Expr, value: Reg) -> Lowered<Reg> {
        let Some(name) = self.mark(node).and_then(|m| m.strip_prefix("narrowed:")) else {
            return Some(value);
        };
        let written = ast::Type { name: name.into(), of: None, nullable: false, items: Vec::new() };
        let ty = simple(self.context.program, &written)?;
        let value = self.sure(value);
        Some(match self.type_of(value) {
            found if found == ty => value,
            _ => self.value(ty, Op::Unwrap(value)),
        })
    }

    // Both sides of an operator must have one type
    // An Int next to a Decimal or an UnsignedInteger64 becomes one. A null
    // stays a null, so that "==" can still see it
    fn widened(&mut self, a: Reg, b: Reg) -> Lowered<(Reg, Reg)> {
        let (x, y) = (self.type_of(a), self.type_of(b));
        let wide = match (plain(&x), plain(&y)) {
            (t @ (Type::Dec | Type::U64), Type::I64) => t.clone(),
            (Type::I64, t @ (Type::Dec | Type::U64)) => t.clone(),
            _ => return Some((a, b)),
        };
        if !matches!(x, Type::Opt(_)) && !matches!(y, Type::Opt(_)) {
            return Some((self.coerce(a, &wide)?, self.coerce(b, &wide)?));
        }
        let both = Type::Opt(Box::new(wide));
        let mut made = [a, b];
        for r in &mut made {
            let found = self.type_of(*r);
            if matches!(found, Type::Opt(_)) && found != both {
                *r = self.value(both.clone(), Op::Convert(*r));
            } else if found != both {
                *r = self.coerce(*r, &both)?;
            }
        }
        Some((made[0], made[1]))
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
        if *e != Expr::Null && self.context.narrows.contains_key(&(e as *const Expr)) {
            let value = self.expression(e)?;
            return self.coerce(value, wanted);
        }
        let value = match (e, plain(wanted)) {
            (Expr::Match { subject, arms, otherwise }, _) => {
                return self.match_value(subject, arms, otherwise.as_deref(), Some(wanted));
            }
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
        for (number, s) in statements.iter().enumerate() {
            match &s.kind {
                // The rest of the block is inside it
                StmtKind::Defer(deferred) => {
                    self.deferred(deferred, &statements[number + 1..])?;
                    break;
                }
                _ => self.statement(s)?,
            }
        }
        self.scope.truncate(outer);
        Some(())
    }

    // "defer" code is lowered again at every way out of the block
    // "rest", then the deferred statement, also when an error leaves "rest"
    fn deferred(&mut self, statement: &Stmt, rest: &[Stmt]) -> Lowered<()> {
        let (cleanup, done) = (self.f.block(), self.f.block());
        let outer = self.handler.replace(cleanup);
        self.defers.push(Deferred { statement, scope: self.scope.clone(), handler: outer });
        self.block(rest)?;
        self.handler = outer;
        let at = self.defers.len() - 1;
        self.run_deferred(at)?;
        self.leave(Terminator::Jump(done), cleanup);
        let ty = self.error_type()?;
        let error = self.value(ty.clone(), Op::Caught);
        let local = self.declare("for error", ty);
        self.effect(Op::Store(local, error));
        self.effect(Op::HoldTrace);
        self.run_deferred(at)?;
        self.effect(Op::RestoreTrace);
        let error = self.load(local);
        self.leave(Terminator::Rethrow(error, outer), done);
        self.scope.pop();
        self.defers.pop();
        Some(())
    }

    fn run_deferred(&mut self, at: usize) -> Lowered<()> {
        let deferred = &self.defers[at];
        // SAFETY: "deferred" above keeps the statement borrowed until it has
        // taken this entry off the list
        let statement = unsafe { &*deferred.statement };
        let (there, handler) = (deferred.scope.clone(), deferred.handler);
        let scope = std::mem::replace(&mut self.scope, there);
        let inner = std::mem::replace(&mut self.handler, handler);
        let line = self.line;
        self.statement(statement)?;
        self.scope = scope;
        self.handler = inner;
        self.line = line;
        Some(())
    }

    // Before "return", "break" or a throw: run what was deferred, newest first
    // What a jump out runs on its way: those put off after "from", the last first
    fn unwind(&mut self, from: usize) -> Lowered<()> {
        for at in (from..self.defers.len()).rev() {
            self.run_deferred(at)?;
        }
        Some(())
    }

    // One case per statement; loops and branches become blocks and jumps
    fn statement(&mut self, statement: &Stmt) -> Lowered<()> {
        self.line = statement.line;
        match &statement.kind {
            StmtKind::Var { name, ty, value: Some(value) } => {
                self.define(name, ty.as_ref(), value)?;
            }
            StmtKind::Const { name, ty, value } => self.define(name, ty.as_ref(), value)?,
            // No value yet: reading it is an error, also the next time round a loop
            StmtKind::Var { name, ty: Some(ty), value: None } => {
                let ty = self.written(ty)?;
                let local = self.declare(name, ty);
                self.effect(Op::Clear(local));
            }
            StmtKind::Assign { target, op, value } => {
                // "p.x = v" on a struct: "p" gets a copy, and the copy is changed
                let mut copied = None;
                // Where it goes
                let (place, ty) = match target {
                    Expr::Name(name) => {
                        let local = self.resolve(name)?;
                        (Place::Local(local), self.f.locals[local].1.clone())
                    }
                    Expr::Field(_, name) if self.type_member(target).is_some() => {
                        let (_, class) = self.type_member(target)?;
                        let (place, ty) = self.static_place(class, name)?;
                        (Place::Static(place), ty)
                    }
                    Expr::Field(object, name) if self.struct_variable(object).is_some() => {
                        let Expr::Name(variable) = &**object else {
                            return None;
                        };
                        let context = self.context;
                        let class = self.struct_variable(object)?;
                        let class = context.program.classes[class].name.as_str();
                        let info = context.classes.get(class)?;
                        let local = self.resolve(variable)?;
                        let old = self.load(local);
                        let old = self.sure(old);
                        let old = self.coerce(old, &Type::Obj(info.index))?;
                        let copy = self.value(Type::Obj(info.index), Op::New(info.index));
                        let mut changed = None;
                        for (at, (field, _)) in info.fields.iter().enumerate() {
                            let ty = simple(context.program, &field.ty)?;
                            let value = self.value(ty.clone(), Op::GetField(old, at));
                            self.effect(Op::SetField(copy, at, value));
                            if field.name == *name {
                                changed = Some((at, ty));
                            }
                        }
                        copied = Some((local, copy, info.index));
                        let (at, ty) = changed?;
                        (Place::Field(copy, at), ty)
                    }
                    Expr::Field(object, name) if self.property(target).is_some() => {
                        let class = self.property(target)?;
                        let info = self.context.classes.get(class)?;
                        let (_, slot) = info.slot(&format!("set#{name}"))?;
                        let ty = simple(self.context.program, &slot.root.function.params[0].ty)?;
                        let object = self.expression(object)?;
                        let object = self.sure(object);
                        let name = slot.method.function.name.strip_prefix("set#")?;
                        (Place::Property(object, class, name), ty)
                    }
                    Expr::Field(object, name) => {
                        let (object, place, ty) = self.field(target, object, name)?;
                        (Place::Field(object, place), ty)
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
                        (Place::Index(whole, key), held)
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
                            Place::Local(local) => self.load(local),
                            Place::Static(at) => self.value(ty.clone(), Op::LoadStatic(at)),
                            Place::Field(object, at) => {
                                self.value(ty.clone(), Op::GetField(object, at))
                            }
                            Place::Index(whole, key) => self.index(whole, key)?,
                            Place::Property(object, class, name) => {
                                self.accessor(object, class, &format!("get#{name}"), None)??
                            }
                        };
                        let mut old = self.sure(old);
                        // What is "Any" was checked with "is"
                        let mut held = plain(&ty).clone();
                        if held == Type::Any {
                            old = self.narrowed(target, old)?;
                            held = self.type_of(old);
                        }
                        let new = self.expression_as(value, &held)?;
                        if self.type_of(old) != held || !matches!(held, Type::I64 | Type::U64 | Type::F64 | Type::Dec | Type::Str) {
                            return None;
                        }
                        let result = self.value(held, Op::Binary(op, old, new));
                        let result = self.fit(target, result);
                        self.coerce(result, &ty)?
                    }
                };
                if let Place::Property(object, class, name) = place {
                    self.accessor(object, class, &format!("set#{name}"), Some(result))?;
                    return Some(());
                }
                self.effect(match place {
                    Place::Property(..) => return None,
                    Place::Local(local) => Op::Store(local, result),
                    Place::Static(at) => Op::StoreStatic(at, result),
                    Place::Field(object, at) => Op::SetField(object, at, result),
                    Place::Index(whole, key) => Op::SetIndex(whole, key, result),
                });
                // The copy is checked like a new one, then takes the old one's place
                if let Some((local, copy, class)) = copied {
                    if let Some(check) = self.context.invariants[class] {
                        self.effect(Op::Call(Callee::Function(check), vec![copy]));
                    }
                    let ty = self.f.locals[local].1.clone();
                    let copy = self.coerce(copy, &ty)?;
                    self.effect(Op::Store(local, copy));
                }
            }
            // All the values are worked out before any field changes
            StmtKind::GroupAssign { fields, values } => {
                let context = self.context;
                let info = &context.classes[context.program.classes[self.class?].name.as_str()];
                let mut made = Vec::new();
                for (name, value) in fields.iter().zip(values) {
                    let (place, field, _) = info.field(name)?;
                    let ty = simple(context.program, &field.ty)?;
                    made.push((place, self.expression_as(value, &ty)?));
                }
                for (place, value) in made {
                    let own = self.resolve("self")?;
                    let object = self.load(own);
                    self.effect(Op::SetField(object, place, value));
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
                // A String cannot change, so it needs no copy
                let copy = match ty {
                    Type::Str => items,
                    _ => self.value(ty.clone(), Op::Native("copy".into(), vec![items])),
                };
                let held = ty;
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
                self.loops.push(Loop { out, again: step, defers: self.defers.len() });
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
                self.loops.push(Loop { out, again: head, defers: self.defers.len() });
                self.block(body)?;
                self.loops.pop();
                self.leave(Terminator::Jump(head), out);
            }
            StmtKind::For { name, from, to, step, inclusive, body } => {
                let outer = self.scope.len();
                let start = self.expression(from)?;
                let start = self.sure(start);
                // A step, or a range of characters, needs the longer loop
                if step.is_some() || self.type_of(start) == Type::Char {
                    let line = statement.line;
                    let range = self.range_start(start, to, step.as_ref(), *inclusive)?;
                    let kind = if range.chars { Type::Char } else { Type::I64 };
                    let item = self.declare(name, kind);
                    let round = self.range_head(&range, item);
                    self.loops.push(Loop {
                        out: round.out, again: round.again, defers: self.defers.len(),
                    });
                    self.block(body)?;
                    self.loops.pop();
                    self.line = line;
                    self.range_tail(&range, &round);
                    self.scope.truncate(outer);
                    return Some(());
                }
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
                self.loops.push(Loop { out, again: step, defers: self.defers.len() });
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
                let &Loop { out, defers, .. } = self.loops.last()?;
                self.unwind(defers)?;
                let dead = self.f.block();
                self.leave(Terminator::Jump(out), dead);
            }
            StmtKind::Continue => {
                let &Loop { again, defers, .. } = self.loops.last()?;
                self.unwind(defers)?;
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
                // The result is worked out before what was put off runs
                let result = match result {
                    Some(value) if !self.defers.is_empty() => {
                        let local = self.declare("for result", self.type_of(value));
                        self.effect(Op::Store(local, value));
                        self.unwind(0)?;
                        self.scope.pop();
                        Some(self.load(local))
                    }
                    _ => {
                        self.unwind(0)?;
                        result
                    }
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
            StmtKind::Match { subject, arms, otherwise } => {
                let subject = self.expression(subject)?;
                let subject = self.sure(subject);
                let ty = self.type_of(subject);
                let done = self.f.block();
                for (arm, body) in arms {
                    let mark = self.scope.len();
                    let next = self.arm_tests(subject, &ty, arm)?;
                    self.block(body)?;
                    self.scope.truncate(mark);
                    self.leave(Terminator::Jump(done), next);
                }
                if let Some(body) = otherwise {
                    self.block(body)?;
                }
                self.leave(Terminator::Jump(done), done);
            }
            StmtKind::Throw(value) => {
                let error = self.expression(value)?;
                let error = self.sure(error);
                let dead = self.f.block();
                self.leave(Terminator::Throw(error, self.handler), dead);
            }
            StmtKind::Try { body, catches } => {
                let (handler, done) = (self.f.block(), self.f.block());
                let outer = self.handler.replace(handler);
                self.block(body)?;
                self.handler = outer;
                self.leave(Terminator::Jump(done), handler);
                let ty = self.error_type()?;
                let error = self.value(ty, Op::Caught);
                for c in catches {
                    self.line = c.line;
                    let wanted = self.written(&c.ty)?;
                    let holds = self.value(Type::Bool, Op::Is(error, wanted.clone()));
                    let (inside, next) = (self.f.block(), self.f.block());
                    self.leave(Terminator::Branch(holds, inside, next), inside);
                    let mark = self.scope.len();
                    let caught = match self.type_of(error) {
                        found if found == wanted => error,
                        _ => self.value(wanted.clone(), Op::Unwrap(error)),
                    };
                    let local = self.declare(&c.name, wanted);
                    self.effect(Op::Store(local, caught));
                    self.block(&c.body)?;
                    self.scope.truncate(mark);
                    self.leave(Terminator::Jump(done), next);
                }
                self.leave(Terminator::Rethrow(error, self.handler), done);
            }
            StmtKind::Assert(Expr::Binary(left, BinaryOp::Eq, right)) => {
                let (a, b) = self.operands(left, &BinaryOp::Eq, right)?;
                if self.type_of(a) != self.type_of(b) {
                    return None;
                }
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
            Some(t) => Some(self.written(t)?),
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
                let ty = fitted(limit, &self.type_of(value));
                self.value(ty, Op::Fit(limit, value))
            }
            None => value,
        }
    }

    fn mark(&self, node: &Expr) -> Option<&'a str> {
        self.context.owners.get(&(node as *const Expr)).map(String::as_str)
    }

    // The ends and the step of a range that "range_head" counts through, worked
    // out once, before the first round. "start" is its first value, already made
    fn range_start(&mut self, start: Reg, to: &Expr, step: Option<&Expr>, inclusive: bool)
        -> Lowered<Counting>
    {
        let chars = self.type_of(start) == Type::Char;
        let code = |lower: &mut Self, value: Reg| match chars {
            true => lower.value(Type::I64, Op::Native("Char.code".into(), vec![value])),
            false => value,
        };
        let start = code(self, start);
        let counter = self.declare("for counter", Type::I64);
        self.effect(Op::Store(counter, start));
        let limit = self.expression(to)?;
        let limit = self.sure(limit);
        let limit = code(self, limit);
        let end = self.declare("for end", Type::I64);
        self.effect(Op::Store(end, limit));
        let by = match step {
            Some(step) => self.expression_as(step, &Type::I64)?,
            None => self.constant(Const::Int(1)),
        };
        let step = self.declare("for step", Type::I64);
        self.effect(Op::Store(step, by));
        let now = self.load(step);
        let zero = self.constant(Const::Int(0));
        let moves = self.value(Type::Bool, Op::Compare(CmpOp::Ne, now, zero));
        self.effect(Op::Check(Check::Step, moves));
        Some(Counting { counter, end, step, inclusive, chars })
    }

    // A "for" over numbers: the test at the top, the step at the bottom
    // The test of the next round, with one comparison for each direction;
    // "item" gets the value. What follows in the block is the body
    fn range_head(&mut self, range: &Counting, item: usize) -> Round {
        let (head, up, down) = (self.f.block(), self.f.block(), self.f.block());
        let (inside, again, out) = (self.f.block(), self.f.block(), self.f.block());
        self.leave(Terminator::Jump(head), head);
        let by = self.load(range.step);
        let zero = self.constant(Const::Int(0));
        let rising = self.value(Type::Bool, Op::Compare(CmpOp::Gt, by, zero));
        self.leave(Terminator::Branch(rising, up, down), up);
        let (below, above) = match range.inclusive {
            true => (CmpOp::Le, CmpOp::Ge),
            false => (CmpOp::Lt, CmpOp::Gt),
        };
        for (test, next) in [(below, down), (above, inside)] {
            let now = self.load(range.counter);
            let last = self.load(range.end);
            let more = self.value(Type::Bool, Op::Compare(test, now, last));
            self.leave(Terminator::Branch(more, inside, out), next);
        }
        let value = match range.chars {
            true => {
                // The codes D800 to DFFF are no characters: they are passed over
                let (low, high, real) = (self.f.block(), self.f.block(), self.f.block());
                let now = self.load(range.counter);
                let first = self.constant(Const::Int(0xD800));
                let at_least = self.value(Type::Bool, Op::Compare(CmpOp::Ge, now, first));
                self.leave(Terminator::Branch(at_least, low, real), low);
                let now = self.load(range.counter);
                let last = self.constant(Const::Int(0xDFFF));
                let at_most = self.value(Type::Bool, Op::Compare(CmpOp::Le, now, last));
                self.leave(Terminator::Branch(at_most, high, real), high);
                self.leave(Terminator::Jump(again), real);
                let now = self.load(range.counter);
                let ty = Type::Opt(Box::new(Type::Char));
                let found = self.value(ty, Op::Native("charfrom".into(), vec![now]));
                self.sure(found)
            }
            false => self.load(range.counter),
        };
        self.effect(Op::Store(item, value));
        Round { head, again, out }
    }

    // After the body: one step on, and back to the test
    fn range_tail(&mut self, range: &Counting, round: &Round) {
        self.leave(Terminator::Jump(round.again), round.again);
        let now = self.load(range.counter);
        let by = self.load(range.step);
        let next = self.value(Type::I64, Op::Binary(BinOp::Add, now, by));
        self.effect(Op::Store(range.counter, next));
        self.leave(Terminator::Jump(round.head), round.out);
    }

    fn boolean(&mut self, e: &Expr) -> Lowered<Reg> {
        self.expression_as(e, &Type::Bool)
    }

    // Each arm is tried in turn. The type of the result may only be known once
    // every arm's value is lowered, so the arms are closed at the end
    fn match_value(
        &mut self,
        subject: &Expr,
        arms: &[ast::Arm],
        otherwise: Option<&Expr>,
        wanted: Option<&Type>,
    ) -> Lowered<Reg> {
        let subject = self.expression(subject)?;
        let subject = self.sure(subject);
        let ty = self.type_of(subject);
        let done = self.f.block();
        let mut values: Vec<(BlockId, Reg)> = Vec::new();
        let mut nulls: Vec<BlockId> = Vec::new();
        for arm in arms {
            let mark = self.scope.len();
            let next = self.arm_tests(subject, &ty, arm)?;
            self.arm(&arm.value, wanted, &mut values, &mut nulls)?;
            self.scope.truncate(mark);
            self.at = next;
        }
        match otherwise {
            Some(value) => self.arm(value, wanted, &mut values, &mut nulls)?,
            // The checker proved that a case always matches
            None => self.end(Terminator::MissingReturn),
        }
        let result_type = match wanted {
            Some(wanted) => wanted.clone(),
            None => {
                let first = self.type_of(values.first()?.1);
                let nullable = !nulls.is_empty()
                    || values.iter().any(|(_, r)| matches!(self.f.regs[r.0], Type::Opt(_)));
                match first {
                    Type::Opt(_) => first,
                    other if nullable => Type::Opt(Box::new(other)),
                    other => other,
                }
            }
        };
        let result = self.f.local("match", result_type.clone());
        for (block, value) in values {
            self.at = block;
            let value = self.coerce(value, &result_type)?;
            self.effect(Op::Store(result, value));
            self.end(Terminator::Jump(done));
        }
        for block in nulls {
            self.at = block;
            let Type::Opt(inner) = &result_type else {
                return None;
            };
            let nothing = self.constant(Const::Null((**inner).clone()));
            self.effect(Op::Store(result, nothing));
            self.end(Terminator::Jump(done));
        }
        self.at = done;
        Some(self.load(result))
    }

    // The tests of one case; the block returned is where a failed test goes
    // Goes on where the arm's pattern and "when" hold, its names declared;
    // gives the block for when they do not
    fn arm_tests(&mut self, subject: Reg, ty: &Type, arm: &ast::Arm) -> Lowered<BlockId> {
        let (matched, next) = (self.f.block(), self.f.block());
        let mut binds = None;
        for pattern in &arm.patterns {
            let other = self.f.block();
            let case = match pattern {
                ast::Pattern::Value(v) => self.mark(v)
                    .and_then(|m| m.strip_prefix("case:"))
                    .map(|name| (v, name)),
                _ => None,
            };
            if let Some((value, name)) = case {
                let class = self.context.classes.get(name)?.index;
                let fits = self.value(Type::Bool, Op::Is(subject, Type::Obj(class)));
                self.leave(Terminator::Branch(fits, matched, other), other);
                binds = Some((value, name));
                continue;
            }
            if let ast::Pattern::Test(question) = pattern {
                let local = self.declare("#subject", ty.clone());
                self.effect(Op::Store(local, subject));
                let fits = self.boolean(question)?;
                self.leave(Terminator::Branch(fits, matched, other), other);
                continue;
            }
            let tests = match pattern {
                ast::Pattern::Test(_) => return None,
                ast::Pattern::Value(v) => vec![(v, CmpOp::Eq)],
                ast::Pattern::Range(a, b) => vec![(a, CmpOp::Ge), (b, CmpOp::Le)],
            };
            for (number, (bound, test)) in tests.iter().enumerate() {
                let bound = self.expression_as(bound, ty)?;
                let fits = self.value(Type::Bool, Op::Compare(*test, subject, bound));
                let yes = if number + 1 == tests.len() { matched } else { self.f.block() };
                self.leave(Terminator::Branch(fits, yes, other), yes);
            }
            self.at = other;
        }
        self.leave(Terminator::Jump(next), matched);
        if let Some((ast::Expr::Call(_, args), name)) = binds {
            let class = self.context.classes.get(name)?.index;
            let object = self.value(Type::Obj(class), Op::Unwrap(subject));
            let context = self.context;
            for (place, arg) in args.iter().enumerate() {
                let Expr::Name(bound) = &arg.value else {
                    return None;
                };
                if bound == "_" {
                    continue;
                }
                let (field, _) = context.classes[name].fields[place];
                let ty = simple(context.program, &field.ty)?;
                let found = self.value(ty.clone(), Op::GetField(object, place));
                let local = self.declare(bound, ty);
                self.effect(Op::Store(local, found));
            }
        }
        if let Some(guard) = &arm.guard {
            let holds = self.boolean(guard)?;
            let taken = self.f.block();
            self.leave(Terminator::Branch(holds, taken, next), taken);
        }
        Some(next)
    }

    fn arm(
        &mut self,
        value: &Expr,
        wanted: Option<&Type>,
        values: &mut Vec<(BlockId, Reg)>,
        nulls: &mut Vec<BlockId>,
    ) -> Lowered<()> {
        match wanted {
            Some(wanted) => {
                let r = self.expression_as(value, wanted)?;
                values.push((self.at, r));
            }
            None if *value == Expr::Null => nulls.push(self.at),
            None => {
                let r = self.expression(value)?;
                values.push((self.at, r));
            }
        }
        Some(())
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

    // The class of a variable that holds a struct
    fn struct_variable(&self, object: &Expr) -> Option<usize> {
        let Expr::Name(name) = object else {
            return None;
        };
        match self.f.locals[self.resolve(name)?].1 {
            Type::Obj(class) if self.context.program.classes[class].struct_ => Some(class),
            _ => None,
        }
    }

    // "new": the object, after its constructor and invariants
    fn make(&mut self, class: &str, args: &[ast::Arg]) -> Lowered<Reg> {
        let context = self.context;
        let info = context.classes.get(class)?;
        let index = context.constructors[info.index];
        let (params, _) = context.signatures[index].clone()?;
        let object = self.value(Type::Obj(info.index), Op::New(info.index));
        let mut values = vec![object];
        match info.constructor() {
            Some(m) => values.extend(self.arguments(&m.function, &params[1..], args)?),
            None if args.is_empty() => {}
            None => return None,
        }
        self.construct(class, values)
    }

    // Runs the constructor on the object that comes first in "values"
    fn construct(&mut self, class: &str, values: Vec<Reg>) -> Lowered<Reg> {
        let context = self.context;
        let info = context.classes.get(class)?;
        let index = context.constructors[info.index];
        let own = Type::Obj(info.index);
        let throws = info.constructor().map_or(false, |m| m.function.throws);
        let made = self.call_on(own, Callee::Function(index), values, throws)?;
        if let Some(check) = context.invariants[info.index] {
            self.effect(Op::Call(Callee::Function(check), vec![made]));
        }
        Some(made)
    }

    // "try f()": Result.Ok of what f gives, or Result.Err of what it throws
    fn attempt(&mut self, name: &str, inner: &Expr) -> Lowered<Reg> {
        let context = self.context;
        let base = context.classes.get(name)?;
        let own = Type::Obj(base.index);
        let (ok, err) = (base.def.cases[0].as_str(), base.def.cases[1].as_str());
        let (field, _) = context.classes.get(ok)?.fields[0];
        let ty = simple(context.program, &field.ty)?;
        let local = self.declare("for try", own.clone());
        let (handler, done) = (self.f.block(), self.f.block());
        let outer = self.handler.replace(handler);
        let value = self.expression_as(inner, &ty)?;
        self.handler = outer;
        self.case_of_value(ok, value, local, &own)?;
        self.leave(Terminator::Jump(done), handler);
        let ty = self.error_type()?;
        let error = self.value(ty, Op::Caught);
        self.case_of_value(err, error, local, &own)?;
        self.leave(Terminator::Jump(done), done);
        let made = self.load(local);
        self.scope.pop();
        Some(made)
    }

    // Stores in "local" the case "class" holding "value"
    fn case_of_value(&mut self, class: &str, value: Reg, local: usize, own: &Type) -> Lowered<()> {
        let info = self.context.classes.get(class)?;
        let object = self.value(Type::Obj(info.index), Op::New(info.index));
        let made = self.construct(class, vec![object, value])?;
        let made = self.coerce(made, own)?;
        self.effect(Op::Store(local, made));
        Some(())
    }

    // Lowers an expression to a register; None for a call that gives nothing
    fn value_of(&mut self, e: &Expr) -> Lowered<Option<Reg>> {
        if let Expr::Try(inner) = e {
            let name = self.mark(e)?.strip_prefix("try:")?;
            return Some(Some(self.attempt(name, inner)?));
        }
        // "Shape.Circle(r)": a new object of the case, seen as the enum
        if let Some(case) = self.mark(e).and_then(|m| m.strip_prefix("case:")) {
            let args: &[ast::Arg] = match e {
                Expr::Call(_, args) => args,
                _ => &[],
            };
            let made = self.make(case, args)?;
            let info = self.context.classes.get(case)?;
            let base = info.def.parent.as_deref()?;
            let base = self.context.classes.get(base)?.index;
            return Some(Some(self.coerce(made, &Type::Obj(base))?));
        }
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
            Expr::Lambda(lambda) => self.lambda(e, lambda)?,
            Expr::Name(name) => match (self.resolve(name), self.mark(e)) {
                // A top-level function used as a value
                (_, Some("fn")) => {
                    let index = self.context.program.functions.iter()
                        .position(|f| f.name == *name)?;
                    let (params, returns) = self.signature_of(index)?;
                    let ty = Type::Fn(params, Box::new(returns));
                    self.value(ty, Op::Closure(index, Vec::new()))
                }
                (Some(local), _) => {
                    let value = self.load(local);
                    self.narrowed(e, value)?
                }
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
                // "+x" does nothing when it runs
                if *op == UnaryOp::Plus {
                    return matches!(ty, Type::I64 | Type::U64 | Type::F64 | Type::Dec).then_some(Some(r));
                }
                let (op, fits) = match op {
                    UnaryOp::Plus => return None,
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
                let (a, b) = self.operands(left, op, right)?;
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
            // A call of a function value
            Expr::Call(callee, args) if self.mark(e) == Some("value") => {
                let function = self.expression(callee)?;
                let function = self.sure(function);
                let Type::Fn(params, returns) = self.type_of(function) else {
                    return None;
                };
                if params.len() != args.len() {
                    return None;
                }
                let mut values = Vec::new();
                for (arg, param) in args.iter().zip(&params) {
                    values.push(self.expression_as(&arg.value, param)?);
                }
                return Some(self.give(*returns, Op::Call(Callee::Value(function), values)));
            }
            // "Byte(x)": the value, checked to be in the range
            Expr::Call(callee, args) if self.mark(callee) == Some("limit") => {
                let value = self.expression(&args.first()?.value)?;
                let value = self.sure(value);
                self.fit(callee, value)
            }
            Expr::Call(callee, args) if self.mark(callee) == Some("charfrom") => {
                let code = self.expression_as(&args.first()?.value, &Type::I64)?;
                let ty = Type::Opt(Box::new(Type::Char));
                self.value(ty, Op::Native("charfrom".into(), vec![code]))
            }
            // "Color.from(value)": the value itself if a member has it, or null
            Expr::Call(callee, args) if self.mark(callee).map_or(false, |m| m.starts_with("from:")) => {
                let owner = self.mark(callee)?.strip_prefix("from:")?;
                let program = self.context.program;
                let listed = program.enums.iter().find(|x| x.name == owner)?;
                let base = simple(program, &listed.base)?;
                let value = self.expression_as(&args.first()?.value, &base)?;
                let ty = Type::Opt(Box::new(base.clone()));
                let result = self.f.local("from", ty.clone());
                let (found, done) = (self.f.block(), self.f.block());
                for (_, member) in &listed.members {
                    let member = self.expression_as(member, &base)?;
                    let same = self.value(Type::Bool, Op::Compare(CmpOp::Eq, value, member));
                    let next = self.f.block();
                    self.leave(Terminator::Branch(same, found, next), next);
                }
                let nothing = self.constant(Const::Null(base));
                self.effect(Op::Store(result, nothing));
                self.leave(Terminator::Jump(done), found);
                let kept = self.coerce(value, &ty)?;
                self.effect(Op::Store(result, kept));
                self.leave(Terminator::Jump(done), done);
                self.load(result)
            }
            Expr::Call(callee, args) => return self.call(callee, args),
            Expr::Range(from, to, step, inclusive) => {
                let outer = self.scope.len();
                let start = self.expression(from)?;
                let start = self.sure(start);
                let range = self.range_start(start, to, step.as_deref(), *inclusive)?;
                let kind = if range.chars { Type::Char } else { Type::I64 };
                let empty = self.value(Type::Array(Box::new(kind.clone())), Op::NewArray(Vec::new()));
                let made = self.declare("for range", self.type_of(empty));
                self.effect(Op::Store(made, empty));
                let item = self.declare("for item", kind);
                let round = self.range_head(&range, item);
                let whole = self.load(made);
                let value = self.load(item);
                self.effect(Op::Native("Array.add".into(), vec![whole, value]));
                self.range_tail(&range, &round);
                let whole = self.load(made);
                self.scope.truncate(outer);
                whole
            }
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
                // The checker noted when the right side may be null too
                let wanted = match self.mark(e) {
                    Some("nullable") => Type::Opt(inner.clone()),
                    _ => (*inner).clone(),
                };
                let second = self.expression_as(right, &wanted)?;
                let ty = self.type_of(second);
                self.f.locals[result].1 = ty.clone();
                self.effect(Op::Store(result, second));
                self.leave(Terminator::Jump(done), use_left);
                let kept = self.coerce(first, &ty)?;
                self.effect(Op::Store(result, kept));
                self.leave(Terminator::Jump(done), done);
                self.load(result)
            }
            Expr::Is(value, _) => {
                let value = self.expression(value)?;
                let name = self.mark(e)?.strip_prefix("is:")?;
                let written =
                    ast::Type { name: name.into(), of: None, nullable: false, items: Vec::new() };
                let ty = match name {
                    "UnsignedInteger64" if !self.context.classes.contains_key(name) => Type::U64,
                    _ => simple(self.context.program, &written)?,
                };
                self.value(Type::Bool, Op::Is(value, ty))
            }
            Expr::Match { subject, arms, otherwise } => {
                self.match_value(subject, arms, otherwise.as_deref(), None)?
            }
            Expr::ResultValue => self.load(self.result?),
            Expr::SelfRef => {
                let own = self.resolve("self")?;
                self.load(own)
            }
            Expr::It => self.load(self.it?),
            Expr::New { class, args, .. } => self.make(class, args)?,
            Expr::Field(_, name) if self.type_member(e).is_some() => {
                let (kind, owner) = self.type_member(e)?;
                if kind == "static" {
                    let (place, ty) = self.static_place(owner, name)?;
                    self.value(ty, Op::LoadStatic(place))
                } else {
                    let program = self.context.program;
                    let listed = program.enums.iter().find(|x| x.name == owner)?;
                    let (_, value) = listed.members.iter().find(|(m, _)| m == name)?;
                    self.expression(value)?
                }
            }
            Expr::Field(object, name) if self.property(e).is_some() => {
                let class = self.property(e)?;
                let object = self.expression(object)?;
                let object = self.sure(object);
                self.accessor(object, class, &format!("get#{name}"), None)??
            }
            Expr::Field(object, name) if self.mark(e) != Some("length") => {
                let (object, place, ty) = self.field(e, object, name)?;
                self.value(ty, Op::GetField(object, place))
            }
            // "a?.b": "b" runs only when "a" is not null
            Expr::Safe(object, body) => {
                let first = self.expression(object)?;
                let Type::Opt(inner) = self.type_of(first) else {
                    return None;
                };
                let empty = self.constant(Const::Null((*inner).clone()));
                let null = self.value(Type::Bool, Op::Compare(CmpOp::Eq, first, empty));
                let (skip, run) = (self.f.block(), self.f.block());
                let done = self.f.block();
                self.leave(Terminator::Branch(null, skip, run), run);
                let kept = self.coerce(first, &inner)?;
                let it = self.f.local("it", *inner);
                self.effect(Op::Store(it, kept));
                let outer = std::mem::replace(&mut self.it, Some(it));
                let found = self.any(body)?;
                self.it = outer;
                let Some(found) = found else {
                    self.leave(Terminator::Jump(done), skip);
                    self.leave(Terminator::Jump(done), done);
                    return Some(None);
                };
                let ty = match self.type_of(found) {
                    ty @ Type::Opt(_) => ty,
                    ty => Type::Opt(Box::new(ty)),
                };
                let result = self.f.local("?.", ty.clone());
                let found = self.coerce(found, &ty)?;
                self.effect(Op::Store(result, found));
                self.leave(Terminator::Jump(done), skip);
                let Type::Opt(held) = &ty else {
                    return None;
                };
                let nothing = self.constant(Const::Null((**held).clone()));
                self.effect(Op::Store(result, nothing));
                self.leave(Terminator::Jump(done), done);
                self.load(result)
            }
            Expr::Old(inner) => {
                let local = self.olds.iter().find(|(e, _)| e == &**inner)?.1;
                self.load(local)
            }
            _ => return None,
        }))
    }

    // Picks which kind of call this is, then lowers the arguments in parameter order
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
                if !f.generics.is_empty() {
                    return self.generic_call(index, f, args, None);
                }
                let (params, returns) = self.context.signatures[index].clone()?;
                let args = self.arguments(f, &params, args)?;
                Some(self.call_on(returns, Callee::Function(index), args, f.throws))
            }
            // "Console.writeLine(x)", "Math.max(a, b)": the runtime library
            Expr::Field(_, name) if self.type_member(callee).is_some() => {
                let (_, class) = self.type_member(callee)?;
                let def = program.classes.iter().find(|c| c.name == class)?;
                let f = &def.static_methods.iter().find(|m| m.function.name == *name)?.function;
                if f.native {
                    crate::builtins::Builtin::find(class, name)?;
                    return self.native(class, f, Vec::new(), args, &[]);
                }
                let index = *self.context.static_methods.get(&(class, name.as_str()))?;
                if !f.generics.is_empty() {
                    return self.generic_call(index, f, args, None);
                }
                let (params, returns) = self.context.signatures[index].clone()?;
                let args = self.arguments(f, &params, args)?;
                Some(self.call_on(returns, Callee::Function(index), args, f.throws))
            }
            // A method called through an interface
            Expr::Field(object, name)
                if self.mark(callee)
                    .map_or(false, |m| program.interfaces.iter().any(|i| i.name == m)) =>
            {
                let interface = self.mark(callee)?;
                let found = program.interfaces.iter().find(|i| i.name == interface)?;
                let f = found.methods.iter().find(|m| m.name == *name)?;
                let (params, returns) = signature(program, f)?;
                let receiver = self.expression(object)?;
                let receiver = self.sure(receiver);
                let receiver = self.coerce(receiver, &Type::Iface(interface.into()))?;
                let mut values = vec![receiver];
                values.extend(self.arguments(f, &params, args)?);
                Some(self.call_on(returns, Callee::Interface(name.clone()), values, f.throws))
            }
            // A method of a class
            Expr::Field(object, name)
                if self.mark(callee).map_or(false, |m| self.context.classes.contains_key(m)) =>
            {
                let context = self.context;
                let info = context.classes.get(self.mark(callee)?)?;
                let (number, slot) = info.slot(name)?;
                let index = context.vtables[info.index][number];
                if !slot.method.function.generics.is_empty() {
                    let value = if **object == Expr::Super {
                        let own = self.resolve("self")?;
                        self.load(own)
                    } else {
                        let value = self.expression(object)?;
                        self.sure(value)
                    };
                    let owner = context.classes.get(slot.owner.name.as_str())?.index;
                    let value = self.coerce(value, &Type::Obj(owner))?;
                    let receiver = Some((value, owner, slot.method.public));
                    return self.generic_call(index, &slot.method.function, args, receiver);
                }
                let (params, returns) = context.signatures[index].clone()?;
                let f = &slot.root.function;
                let parent_call = **object == Expr::Super;
                let receiver = if parent_call {
                    let own = self.resolve("self")?;
                    self.load(own)
                } else {
                    let value = self.expression(object)?;
                    self.sure(value)
                };
                // "self" is passed as the class the call is made on
                let receiver = self.coerce(receiver, &Type::Obj(info.index))?;
                let mut values = vec![receiver];
                values.extend(self.arguments(f, &params[1..], args)?);
                // "super.f()" always runs the parent's code
                let target = if parent_call {
                    let values_type = params[0].clone();
                    values[0] = self.coerce(values[0], &values_type)?;
                    Callee::Function(index)
                } else {
                    Callee::Virtual(info.index, number)
                };
                Some(self.call_on(returns, target, values, f.throws))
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
                let mut bound: Vec<(String, Type)> = match &ty {
                    Type::Array(item) => vec![("T".into(), (**item).clone())],
                    Type::Map(k, v) => vec![("K".into(), (**k).clone()), ("V".into(), (**v).clone())],
                    _ => Vec::new(),
                };
                let kind = match extension.target.name.as_str() {
                    kind @ ("String" | "List" | "Char" | "Float" | "Decimal" | "Map") => kind,
                    _ => "Array",
                };
                if f.native {
                    crate::builtins::Builtin::find(kind, name)?;
                    return self.native(kind, f, vec![receiver], args, &views(&bound));
                }
                // The method's own names: the arguments that speak of them say
                let mut given: HashMap<usize, Reg> = HashMap::new();
                if !f.generics.is_empty() {
                    let ordered = order_args(f, args).ok()?;
                    for arg in args {
                        let place = ordered.iter().position(|o| {
                            o.map_or(false, |value| std::ptr::eq(value, &arg.value))
                        })?;
                        let written = &f.params[place].ty;
                        if mentions(written, &f.generics) {
                            let value = self.expression(&arg.value)?;
                            unify(written, &self.type_of(value), &f.generics, &mut bound);
                            given.insert(place, value);
                        }
                    }
                }
                let real = resolve(program, &f.returns, &views(&bound))?;
                let index = self.context.added + number;
                let full = format!("{kind}.{name}");
                let copy = self.copy(f, full, index, Some(ty), bound, None)?;
                let (params, returns) = self.signature_of(copy)?;
                let mut values = vec![self.coerce(receiver, &params[0])?];
                if f.generics.is_empty() {
                    values.extend(self.arguments(f, &params[1..], args)?);
                } else {
                    let ordered = order_args(f, args).ok()?;
                    for (place, param) in f.params.iter().enumerate() {
                        let wanted = &params[place + 1];
                        let value = match (given.get(&place), ordered[place]) {
                            (Some(&value), _) => self.coerce(value, wanted)?,
                            (None, Some(value)) => self.expression_as(value, wanted)?,
                            (None, None) => {
                                let hidden = std::mem::take(&mut self.scope);
                                let value = self.expression_as(param.default.as_ref()?, wanted);
                                self.scope = hidden;
                                value?
                            }
                        };
                        values.push(value);
                    }
                }
                self.typed_call(returns, real, copy, values, f.throws)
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
            // A value that may be null is read as it is: there is no "T??"
            Type::Map(_, v) if matches!(*v, Type::Opt(_)) => *v,
            Type::Map(_, v) => Type::Opt(v),
            _ => return None,
        };
        Some(self.value(ty, Op::Index(whole, key)))
    }

    fn give(&mut self, returns: Type, op: Op) -> Option<Reg> {
        if returns == Type::Void {
            self.effect(op);
            None
        } else {
            Some(self.value(returns, op))
        }
    }

    // Both sides of a binary operator, brought to one kind. Also used by
    // "assert a == b", which must compare exactly as "==" does
    fn operands(&mut self, left: &Expr, op: &BinaryOp, right: &Expr) -> Lowered<(Reg, Reg)> {
        let equality = matches!(op, BinaryOp::Eq | BinaryOp::NotEq);
        let (mut a, mut b) = if equality && *right == Expr::Null {
            let a = self.expression(left)?;
            let ty = self.type_of(a);
            let ty = if matches!(ty, Type::Opt(_)) { ty } else { Type::Opt(Box::new(ty)) };
            let a = self.coerce(a, &ty)?;
            (a, self.expression_as(right, &ty)?)
        } else if equality && *left == Expr::Null {
            // "null == x" is "x == null"
            let b = self.expression(right)?;
            let ty = self.type_of(b);
            let ty = if matches!(ty, Type::Opt(_)) { ty } else { Type::Opt(Box::new(ty)) };
            let b = self.coerce(b, &ty)?;
            (b, self.expression_as(left, &ty)?)
        } else {
            let a = self.expression(left)?;
            let b = self.expression(right)?;
            let (a, b) = if equality { self.widened(a, b)? } else { (a, b) };
            match (self.type_of(a), self.type_of(b)) {
                // What could be anything may be compared with anything
                (x, y) if equality && x != y && *plain(&x) == Type::Any => {
                    (a, self.coerce(b, &x)?)
                }
                (x, y) if equality && x != y && *plain(&y) == Type::Any => {
                    (self.coerce(a, &y)?, b)
                }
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
                (Type::Obj(_) | Type::Iface(_), Type::Obj(_) | Type::Iface(_))
                    if equality =>
                {
                    (self.coerce(a, &Type::Any)?, self.coerce(b, &Type::Any)?)
                }
                _ => (self.sure(a), self.sure(b)),
            }
        };
        (a, b) = self.widened(a, b)?;
        // Handed back as written, so "assert" names left and right truly
        if equality && *left == Expr::Null && *right != Expr::Null {
            return Some((b, a));
        }
        Some((a, b))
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
            given.insert(place, self.expression_as(&arg.value, &params[place])?);
        }
        for (place, (param, value)) in f.params.iter().zip(&ordered).enumerate() {
            if value.is_none() {
                let hidden = std::mem::take(&mut self.scope);
                let value = self.expression_as(param.default.as_ref()?, &params[place]);
                self.scope = hidden;
                given.insert(place, value?);
            }
        }
        (0..params.len()).map(|place| given.get(&place).copied()).collect()
    }
}

fn start_of_self(declared: &Option<Type>) -> Type {
    declared.clone().unwrap_or(Type::Void)
}

// Removes blocks that nothing jumps to
// Drops the blocks nothing reaches, such as what follows a "return"
fn prune(f: &mut Function) {
    let mut seen = vec![false; f.blocks.len()];
    // A marked block stays: a REPL jumps to it
    let mut work: Vec<usize> = std::iter::once(0).chain(f.marks.iter().map(|b| b.0)).collect();
    while let Some(number) = work.pop() {
        if std::mem::replace(&mut seen[number], true) {
            continue;
        }
        match &f.blocks[number].end {
            Some(Terminator::Jump(to)) => work.push(to.0),
            Some(Terminator::Branch(_, a, b)) => work.extend([b.0, a.0]),
            Some(Terminator::Invoke { ok, error, .. }) => work.extend([error.0, ok.0]),
            Some(Terminator::Throw(_, Some(to)) | Terminator::Rethrow(_, Some(to))) => {
                work.push(to.0)
            }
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
    for mark in &mut f.marks {
        to(mark);
    }
    for block in &mut f.blocks {
        match &mut block.end {
            Some(Terminator::Jump(target)) => to(target),
            Some(Terminator::Branch(_, a, b)) => {
                to(a);
                to(b);
            }
            Some(Terminator::Invoke { ok, error, .. }) => {
                to(ok);
                to(error);
            }
            Some(Terminator::Throw(_, Some(target)) | Terminator::Rethrow(_, Some(target))) => {
                to(target)
            }
            _ => {}
        }
    }
}

