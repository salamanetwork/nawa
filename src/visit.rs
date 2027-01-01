// Walks the whole tree and lets a visitor change types and expressions.
use crate::ast::*;

// A pass implements only what it cares about; the walking below is written once
pub trait Visit {
    // Called before the parts of a function are walked
    fn enter(&mut self, _f: &Function) {}

    // For a pass that needs to know which declaration a name means: a block
    // opens a scope; "bind" declares a name that no "var" statement declares
    // (loop variable, "catch" name, "case" name). A "var" is seen by "stmt".
    fn open(&mut self) {}
    fn close(&mut self) {}
    fn bind(&mut self, _name: &str) {}
    fn lambda_open(&mut self, _lambda: &Lambda) {}
    fn lambda_close(&mut self) {}

    fn line(&mut self, _line: usize) {}
    fn ty(&mut self, _ty: &mut Type) {}
    fn expr(&mut self, _e: &mut Expr) {}
    fn stmt(&mut self, _s: &mut Stmt) {} // After what is inside it
}

pub fn ty(v: &mut dyn Visit, t: &mut Type) {
    if let Some(of) = &mut t.of {
        ty(v, of);
    }
    t.items.iter_mut().for_each(|item| ty(v, item));
    v.ty(t);
}

pub fn class(v: &mut dyn Visit, class: &mut Class) {
    v.line(class.line);
    class.invariants.iter_mut().for_each(|c| expr(v, &mut c.condition));
    class.fields.iter_mut().chain(class.statics.iter_mut()).for_each(|f| field(v, f));
    for m in class.methods.iter_mut().chain(class.static_methods.iter_mut()) {
        function(v, &mut m.function);
    }
}

pub fn field(v: &mut dyn Visit, f: &mut Field) {
    ty(v, &mut f.ty);
    if let Some(value) = &mut f.default {
        expr(v, value);
    }
}

pub fn function(v: &mut dyn Visit, f: &mut Function) {
    v.enter(f);
    v.line(f.line);
    for p in &mut f.params {
        ty(v, &mut p.ty);
        if let Some(value) = &mut p.default {
            expr(v, value);
        }
    }
    ty(v, &mut f.returns);
    for c in &mut f.contracts {
        v.line(c.line);
        expr(v, &mut c.condition);
    }
    block(v, &mut f.body);
}

pub fn block(v: &mut dyn Visit, body: &mut [Stmt]) {
    v.open();
    for s in body {
        v.line(s.line);
        match &mut s.kind {
            StmtKind::Var { ty: t, value, .. } => {
                if let Some(t) = t {
                    ty(v, t);
                }
                if let Some(value) = value {
                    expr(v, value);
                }
            }
            StmtKind::Const { ty: t, value, .. } => {
                if let Some(t) = t {
                    ty(v, t);
                }
                expr(v, value);
            }
            StmtKind::If { branches, otherwise } => {
                for (condition, body) in branches {
                    expr(v, condition);
                    block(v, body);
                }
                block(v, otherwise);
            }
            StmtKind::While { condition, body } => {
                expr(v, condition);
                block(v, body);
            }
            StmtKind::For { name, from, to, step, body, .. } => {
                expr(v, from);
                expr(v, to);
                if let Some(step) = step {
                    expr(v, step);
                }
                v.open();
                v.bind(name);
                block(v, body);
                v.close();
            }
            StmtKind::ForEach { name, items, body, .. } => {
                expr(v, items);
                v.open();
                v.bind(name);
                block(v, body);
                v.close();
            }
            StmtKind::Unpack { value, .. } => expr(v, value),
            StmtKind::Throw(value) | StmtKind::Assert(value) => expr(v, value),
            StmtKind::Try { body, catches } => {
                block(v, body);
                for c in catches {
                    v.line(c.line);
                    ty(v, &mut c.ty);
                    v.open();
                    v.bind(&c.name);
                    block(v, &mut c.body);
                    v.close();
                }
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    expr(v, value);
                }
            }
            StmtKind::MacroCall { args, .. } => {
                args.iter_mut().for_each(|a| expr(v, &mut a.value));
            }
            StmtKind::Assign { target, value, .. } => {
                expr(v, target);
                expr(v, value);
            }
            StmtKind::GroupAssign { values, .. } => values.iter_mut().for_each(|e| expr(v, e)),
            StmtKind::Expr(e) => expr(v, e),
            StmtKind::Block(body) => block(v, body),
            StmtKind::Match { subject, arms, otherwise } => {
                expr(v, subject);
                for (arm, body) in arms {
                    v.open();
                    bind_patterns(v, &arm.patterns);
                    for pattern in &mut arm.patterns {
                        match pattern {
                            Pattern::Value(value) | Pattern::Test(value) => expr(v, value),
                            Pattern::Range(a, b) => {
                                expr(v, a);
                                expr(v, b);
                            }
                        }
                    }
                    if let Some(guard) = &mut arm.guard {
                        expr(v, guard);
                    }
                    block(v, body);
                    v.close();
                }
                if let Some(body) = otherwise {
                    block(v, body);
                }
            }
            StmtKind::Defer(deferred) => block(v, std::slice::from_mut(&mut **deferred)),
            StmtKind::Break | StmtKind::Continue => {}
        }
        v.stmt(s);
    }
    v.close();
}

// "case Shape.Circle(r)" declares "r" for that arm
fn bind_patterns(v: &mut dyn Visit, patterns: &[Pattern]) {
    for pattern in patterns {
        if let Pattern::Value(Expr::Call(_, args)) = pattern {
            for arg in args {
                if let Expr::Name(name) = &arg.value {
                    v.bind(name);
                }
            }
        }
    }
}

pub fn expr(v: &mut dyn Visit, e: &mut Expr) {
    match e {
        Expr::Interpolation(items) | Expr::Array(items) | Expr::Tuple(items) => {
            items.iter_mut().for_each(|i| expr(v, i));
        }
        Expr::Map(pairs) => {
            for (key, value) in pairs {
                expr(v, key);
                expr(v, value);
            }
        }
        Expr::Match { subject, arms, otherwise } => {
            expr(v, subject);
            for arm in arms {
                v.open();
                bind_patterns(v, &arm.patterns);
                for pattern in &mut arm.patterns {
                    match pattern {
                        Pattern::Value(a) | Pattern::Test(a) => expr(v, a),
                        Pattern::Range(a, b) => {
                            expr(v, a);
                            expr(v, b);
                        }
                    }
                }
                if let Some(guard) = &mut arm.guard {
                    expr(v, guard);
                }
                expr(v, &mut arm.value);
                v.close();
            }
            if let Some(value) = otherwise {
                expr(v, value);
            }
        }
        Expr::New { args, of, .. } => {
            of.iter_mut().for_each(|t| ty(v, t));
            args.iter_mut().for_each(|a| expr(v, &mut a.value));
        }
        Expr::Generic(_, of) => of.iter_mut().for_each(|t| ty(v, t)),
        Expr::Lambda(lambda) => {
            v.line(lambda.line);
            v.lambda_open(lambda);
            lambda.params.iter_mut().for_each(|p| ty(v, &mut p.ty));
            if let Some(returns) = &mut lambda.returns {
                ty(v, returns);
            }
            if let Some(arrow) = &mut lambda.arrow {
                expr(v, arrow);
            }
            block(v, &mut lambda.body);
            v.lambda_close();
        }
        Expr::Old(a) | Expr::Spawn(a) | Expr::Try(a) | Expr::Unary(_, a) | Expr::Field(a, _) => expr(v, a),
        Expr::Is(a, t) => {
            expr(v, a);
            ty(v, t);
        }
        Expr::Range(a, b, step, _) => {
            expr(v, a);
            expr(v, b);
            if let Some(step) = step {
                expr(v, step);
            }
        }
        Expr::Slice(a, b, c, _) => {
            expr(v, a);
            expr(v, b);
            expr(v, c);
        }
        Expr::Binary(a, _, b) | Expr::Index(a, b) | Expr::Coalesce(a, b) | Expr::Safe(a, b) => {
            expr(v, a);
            expr(v, b);
        }
        Expr::Call(callee, args) => {
            expr(v, callee);
            args.iter_mut().for_each(|a| expr(v, &mut a.value));
        }
        _ => {}
    }
    v.expr(e);
}
