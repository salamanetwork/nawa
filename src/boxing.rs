// A function value may change a variable of the function around it. Such a
// variable is kept in an array of one item, which both then share:
// "var n = 0;" is "var n = [0];" and each "n" is "n[0]".
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::HashSet;

// What a piece of code declares and gives new values to
#[derive(Default)]
struct Found {
    variables: HashSet<String>, // Declared by "var" with a value
    others: HashSet<String>,    // Declared in another way
    assigned: HashSet<String>,
    shared: HashSet<String>,    // Given a value by a function value inside
}

// First walk: who declares what, and which names a function value assigns
impl Visit for Found {
    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Var { name, value: Some(_), .. } => {
                self.variables.insert(name.clone());
            }
            StmtKind::Var { name, value: None, .. } | StmtKind::Const { name, .. } => {
                self.others.insert(name.clone());
            }
            StmtKind::Unpack { names, .. } => self.others.extend(names.iter().cloned()),
            StmtKind::For { name, .. } | StmtKind::ForEach { name, .. } => {
                self.others.insert(name.clone());
            }
            StmtKind::Try { catches, .. } => {
                self.others.extend(catches.iter().map(|c| c.name.clone()));
            }
            StmtKind::Match { arms, .. } => {
                for (arm, _) in arms {
                    self.patterns(&arm.patterns);
                }
            }
            StmtKind::Assign { target: Expr::Name(name), .. } => {
                self.assigned.insert(name.clone());
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match e {
            Expr::Match { arms, .. } => {
                for arm in arms {
                    self.patterns(&arm.patterns);
                }
            }
            Expr::Lambda(lambda) => {
                let mut inside = Found::default();
                visit::block(&mut inside, &mut lambda.body.clone());
                let own: HashSet<&String> = lambda.params.iter().map(|p| &p.name)
                    .chain(&inside.variables)
                    .chain(&inside.others)
                    .collect();
                self.shared.extend(inside.assigned.iter().filter(|n| !own.contains(n)).cloned());
                self.shared.extend(inside.shared.iter().filter(|n| !own.contains(n)).cloned());
                self.others.extend(lambda.params.iter().map(|p| p.name.clone()));
            }
            _ => {}
        }
    }
}

impl Found {
    // "case Shape.Circle(r)" declares "r"
    fn patterns(&mut self, patterns: &[Pattern]) {
        for pattern in patterns {
            if let Pattern::Value(Expr::Call(_, args)) = pattern {
                for arg in args {
                    if let Expr::Name(name) = &arg.value {
                        self.others.insert(name.clone());
                    }
                }
            }
        }
    }
}

struct Share {
    variables: HashSet<String>,
    params: HashSet<String>,
}

fn first(name: String) -> Expr {
    Expr::Index(Box::new(Expr::Name(name)), Box::new(Expr::Int(0)))
}

// The box of a parameter, which keeps its own name for the callers
fn boxed(name: &str) -> String {
    format!("{name}#")
}

// Second walk: every use of a shared variable goes through its box
impl Visit for Share {
    fn expr(&mut self, e: &mut Expr) {
        let Expr::Name(name) = e else { return };
        if self.variables.contains(name) {
            *e = first(name.clone());
        } else if self.params.contains(name) {
            *e = first(boxed(name));
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        let StmtKind::Var { name, ty, value: Some(value) } = &mut s.kind else { return };
        if !self.variables.contains(name) {
            return;
        }
        if let Some(ty) = ty {
            let item = Box::new(ty.clone());
            *ty = Type { name: "Array".into(), of: Some(item), nullable: false, items: Vec::new() };
        }
        let held = std::mem::replace(value, Expr::Null);
        *value = Expr::Array(vec![held]);
    }
}

// A name declared in several ways is left alone: boxing it could change another variable
pub fn function(f: &mut Function) {
    let mut found = Found::default();
    visit::block(&mut found, &mut f.body);
    if found.shared.is_empty() {
        return;
    }
    let own: HashSet<&String> = f.params.iter().map(|p| &p.name).collect();
    let variables: HashSet<String> = found.shared.iter()
        .filter(|n| found.variables.contains(*n) && !found.others.contains(*n) && !own.contains(n))
        .cloned()
        .collect();
    let params: HashSet<String> = found.shared.iter()
        .filter(|n| own.contains(n) && !found.others.contains(*n) && !found.variables.contains(*n))
        .cloned()
        .collect();
    let mut share = Share { variables, params };
    visit::block(&mut share, &mut f.body);
    for p in f.params.iter().filter(|p| share.params.contains(&p.name)) {
        let value = Expr::Array(vec![Expr::Name(p.name.clone())]);
        let kind = StmtKind::Var { name: boxed(&p.name), ty: None, value: Some(value) };
        f.body.insert(0, Stmt { line: f.line, kind });
    }
}
