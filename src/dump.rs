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

fn kind(t: &Type) -> String {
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
            let body = l.arrow.as_ref().map_or("(block)".into(), expr);
            format!("(lambda ({}){returns} {body})", l.params.iter().map(param).collect::<Vec<_>>().join(" "))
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
