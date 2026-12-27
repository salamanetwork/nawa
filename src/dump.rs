// dump.rs: writes the tree of an expression as one line of text.
//
// Why: the parser is being written again in Nawa (selfhost/Parser.nw). To know
// that it builds the same tree as parser.rs, both write their tree in this
// same form, and tests/selfhost.rs compares the two lines.
//
// The form is "(kind child child ...)". For example  1 + 2 * x  is
//     (Add (int 1) (Mul (int 2) (name x)))
use crate::ast::*;
use crate::token::one_line;

// Several items, each with a space before it
fn all<T>(items: &[T], one: fn(&T) -> String) -> String {
    items.iter().map(|i| format!(" {}", one(i))).collect()
}

pub fn kind(t: &Type) -> String {
    let mut made = format!("(type {}", t.name);
    if t.nullable {
        made.push('?');
    }
    if let Some(of) = &t.of {
        made += &format!(" of {}", kind(of));
    }
    made + &all(&t.items, kind) + ")"
}

fn arg(a: &Arg) -> String {
    match &a.name {
        Some(name) => format!("{name}={}", expr(&a.value)),
        None => expr(&a.value),
    }
}

fn pattern(p: &Pattern) -> String {
    match p {
        Pattern::Value(v) => format!("(is {})", expr(v)),
        Pattern::Range(a, b) => format!("(from {} {})", expr(a), expr(b)),
        Pattern::Test(q) => format!("(test {})", expr(q)),
    }
}

fn arm(a: &Arm) -> String {
    let guard = a.guard.as_ref().map_or(String::new(), |g| format!(" (when {})", expr(g)));
    format!("(arm{}{guard} {})", all(&a.patterns, pattern), expr(&a.value))
}

fn param(p: &Param) -> String {
    match p.ty.name.is_empty() {
        true => p.name.clone(),
        false => format!("{}:{}", p.name, kind(&p.ty)),
    }
}

pub fn expr(e: &Expr) -> String {
    match e {
        Expr::Int(v) => format!("(int {v})"),
        Expr::Float(v) => format!("(float {v:?})"),
        Expr::Decimal(v) => format!("(decimal {v})"),
        Expr::Str(v) => format!("(str {})", one_line(v)),
        Expr::Interpolation(parts) => format!("(interpolation{})", all(parts, expr)),
        Expr::Char(c) => format!("(char {})", one_line(&c.to_string())),
        Expr::Bool(v) => format!("{v}"),
        Expr::Null => "null".into(),
        Expr::Name(n) => format!("(name {n})"),
        Expr::SelfRef => "self".into(),
        Expr::Super => "super".into(),
        Expr::ResultValue => "result".into(),
        Expr::It => "it".into(),
        Expr::Old(x) => format!("(old {})", expr(x)),
        Expr::Try(x) => format!("(try {})", expr(x)),
        Expr::Generic(name, of) => format!("(generic {name}{})", all(of, kind)),
        Expr::Array(items) => format!("(array{})", all(items, expr)),
        Expr::Tuple(items) => format!("(tuple{})", all(items, expr)),
        Expr::Map(pairs) => {
            let written: String = pairs.iter()
                .map(|(k, v)| format!(" ({} {})", expr(k), expr(v)))
                .collect();
            format!("(map{written})")
        }
        Expr::Match { subject, arms, otherwise } => {
            let rest = otherwise.as_ref().map_or(String::new(), |v| format!(" (else {})", expr(v)));
            format!("(match {}{}{rest})", expr(subject), all(arms, arm))
        }
        Expr::New { class, args, of } => {
            format!("(new {class}{}{})", all(of, kind), all(args, arg))
        }
        Expr::Unary(op, x) => format!("({op:?} {})", expr(x)),
        Expr::Binary(a, op, b) => format!("({op:?} {} {})", expr(a), expr(b)),
        Expr::Coalesce(a, b) => format!("(?? {} {})", expr(a), expr(b)),
        Expr::Safe(a, body) => format!("(safe {} {})", expr(a), expr(body)),
        Expr::Lambda(l) => {
            let returns = l.returns.as_ref().map_or(String::new(), |t| format!(" {}", kind(t)));
            let body = l.arrow.as_ref().map_or_else(|| block(&l.body), expr);
            let own = l.name.as_ref().map_or(String::new(), |n| format!(" as {n}"));
            format!("(lambda ({}){returns} {body}{own})", l.params.iter().map(param).collect::<Vec<_>>().join(" "))
        }
        // The task holds "function() => call"; the call is what matters
        Expr::Spawn(work) => match &**work {
            Expr::Lambda(l) => format!("(spawn {})", l.arrow.as_ref().map_or(String::new(), expr)),
            other => format!("(spawn {})", expr(other)),
        },
        Expr::Is(x, t) => format!("(is {} {})", expr(x), kind(t)),
        Expr::Field(x, name) => format!("(field {} {name})", expr(x)),
        Expr::Call(f, args) => format!("(call {}{})", expr(f), all(args, arg)),
        Expr::Index(a, i) => format!("(index {} {})", expr(a), expr(i)),
        Expr::Slice(a, from, to, inclusive) => {
            format!("(slice {} {} {} {inclusive})", expr(a), expr(from), expr(to))
        }
        Expr::Range(from, to, step, inclusive) => {
            let step = step.as_ref().map_or(String::new(), |s| format!(" (step {})", expr(s)));
            format!("(range {} {}{step} {inclusive})", expr(from), expr(to))
        }
    }
}

// ---------------------------------------------------------------- statements
// A block is "[statement statement]", and each statement starts with its line.
// "_" stands for a part that was left out

pub fn block(body: &[Stmt]) -> String {
    format!("[{}]", body.iter().map(stmt).collect::<Vec<_>>().join(" "))
}

fn stmt(s: &Stmt) -> String {
    let maybe_type = |t: &Option<Type>| t.as_ref().map_or("_".into(), kind);
    let maybe = |e: &Option<Expr>| e.as_ref().map_or("_".into(), expr);
    let made = match &s.kind {
        StmtKind::Var { name, ty, value } => {
            format!("var {name} {} {}", maybe_type(ty), maybe(value))
        }
        StmtKind::Const { name, ty, value } => {
            format!("const {name} {} {}", maybe_type(ty), expr(value))
        }
        StmtKind::If { branches, otherwise } => {
            let chain: String = branches.iter()
                .map(|(c, b)| format!(" {} {}", expr(c), block(b)))
                .collect();
            format!("if{chain} else {}", block(otherwise))
        }
        StmtKind::While { condition, body } => format!("while {} {}", expr(condition), block(body)),
        StmtKind::For { name, from, to, step, inclusive, body } => format!(
            "for {name} {} {} {} {inclusive} {}",
            expr(from), expr(to), maybe(step), block(body)
        ),
        StmtKind::ForEach { name, items, body } => {
            format!("each {name} {} {}", expr(items), block(body))
        }
        StmtKind::Throw(v) => format!("throw {}", expr(v)),
        StmtKind::Assert(v) => format!("assert {}", expr(v)),
        StmtKind::Try { body, catches } => {
            let caught: String = catches.iter()
                .map(|c| format!(" ({} catch {} {} {})", c.line, c.name, kind(&c.ty), block(&c.body)))
                .collect();
            format!("try {}{caught}", block(body))
        }
        StmtKind::Unpack { names, value } => format!("unpack {} {}", names.join(","), expr(value)),
        StmtKind::Return(v) => format!("return {}", maybe(v)),
        StmtKind::Break => "break".into(),
        StmtKind::Continue => "continue".into(),
        StmtKind::MacroCall { name, args } => format!("macro {name}{}", all(args, arg)),
        StmtKind::Assign { target, op, value } => {
            format!("assign {} {op:?} {}", expr(target), expr(value))
        }
        StmtKind::GroupAssign { fields, values } => {
            format!("group {}{}", fields.join(","), all(values, expr))
        }
        StmtKind::Expr(v) => format!("do {}", expr(v)),
        StmtKind::Match { subject, arms, otherwise } => {
            let cases: String = arms.iter()
                .map(|(a, b)| {
                    let guard = a.guard.as_ref().map_or(String::new(), |g| format!(" (when {})", expr(g)));
                    format!(" (case{}{guard} {})", all(&a.patterns, pattern), block(b))
                })
                .collect();
            let rest = otherwise.as_ref().map_or("_".into(), |b| block(b));
            format!("match {}{cases} {rest}", expr(subject))
        }
        StmtKind::Block(body) => format!("block {}", block(body)),
        StmtKind::Defer(later) => format!("defer {}", stmt(later)),
    };
    format!("({} {made})", s.line)
}

// ---------------------------------------------------------------- declarations
// One line for each declaration of a file, in the order of the fields of
// Program (ast.rs). "[...]" is a list

fn words(items: &[String]) -> String {
    format!("[{}]", items.join(" "))
}

fn list<T>(items: &[T], one: fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(one).collect::<Vec<_>>().join(" "))
}

fn value(e: &Option<Expr>) -> String {
    e.as_ref().map_or("_".into(), expr)
}

fn field(f: &Field) -> String {
    format!(
        "(field {} {} {} public={} const={})",
        f.name, kind(&f.ty), value(&f.default), f.public, f.constant
    )
}

fn full_param(p: &Param) -> String {
    format!("({} {} {} rest={})", p.name, kind(&p.ty), value(&p.default), p.rest)
}

fn contract(c: &Contract) -> String {
    format!("({} {} {})", c.line, if c.requires { "requires" } else { "ensures" }, expr(&c.condition))
}

fn function(f: &Function) -> String {
    let bounds: Vec<String> = f.bounds.iter().map(|(n, b)| format!("{n}:{b}")).collect();
    format!(
        "({} function {} of={} where={} {} {} {} {} native={} throws={} {})",
        f.line, f.name, words(&f.generics), words(&bounds), list(&f.params, full_param),
        kind(&f.returns), list(&f.contracts, contract), block(&f.body), f.native, f.throws,
        words(&f.errors)
    )
}

fn method(m: &Method) -> String {
    format!(
        "(method public={} open={} override={} abstract={} {})",
        m.public, m.open, m.overrides, m.abstract_, function(&m.function)
    )
}

fn class(c: &Class) -> String {
    format!(
        "({} class {} of={} record={} struct={} protected={} open={} abstract={} parent={} \
         cases={} implements={} {} {} {} {} {})",
        c.line, c.name, words(&c.generics), c.record, c.struct_, words(&c.protected), c.open,
        c.abstract_, c.parent.as_deref().unwrap_or("_"), words(&c.cases), words(&c.implements),
        list(&c.invariants, contract), list(&c.fields, field), list(&c.statics, field),
        list(&c.methods, method), list(&c.static_methods, method)
    )
}

fn interface(i: &Interface) -> String {
    let methods: Vec<String> = i.methods.iter().zip(&i.bodies)
        .map(|(f, body)| format!("(body={body} {})", function(f)))
        .collect();
    format!("({} interface {} {} {})", i.line, i.name, words(&i.parents), words(&methods))
}

pub fn program(p: &Program) -> String {
    let mut lines: Vec<String> = p.imports.iter().map(|m| format!("(import {m})")).collect();
    lines.extend(p.consts.iter().map(field));
    lines.extend(p.macros.iter().map(|m| {
        format!("({} macro {} {} {})", m.line, m.name, words(&m.params), block(&m.body))
    }));
    lines.extend(p.enums.iter().map(|e| {
        let members: Vec<String> = e.members.iter()
            .map(|(n, v)| format!("({n} {})", expr(v)))
            .collect();
        format!("({} enum {} {} {})", e.line, e.name, kind(&e.base), words(&members))
    }));
    lines.extend(p.interfaces.iter().map(interface));
    lines.extend(p.classes.iter().map(class));
    lines.extend(p.aliases.iter().map(|(n, t, line)| format!("({line} alias {n} {})", kind(t))));
    lines.extend(p.extensions.iter().map(|e| {
        let methods: Vec<String> = e.methods.iter()
            .map(|m| format!("(mutating={} {})", m.mutating, function(&m.function)))
            .collect();
        format!("({} extend {} {})", e.line, kind(&e.target), words(&methods))
    }));
    lines.extend(p.functions.iter().map(function));
    lines.extend(p.statements.iter().map(stmt));
    lines.extend(p.tests.iter().map(function));
    lines.extend(p.templates.iter().map(function));
    lines.join("\n")
}
