// A function value may change a variable of the function around it. Such a
// variable is kept in an array of one item, which both then share:
// "var n = 0;" is "var n = [0];" and each "n" is "n[0]".
//
// The decision is made for each DECLARATION, not for each name: the same name
// may be a loop variable in one place and a shared "var" in another.
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

// Which declaration each name means, by the same block rules as the checker.
// Both walks go over the tree in the same order, so the numbers they give to
// declarations are the same.
#[derive(Default)]
struct Scopes {
    names: Vec<HashMap<String, usize>>, // One table for each open block
    lambdas: Vec<usize>,                // Blocks that were open where each lambda began
    count: usize,                       // Declarations so far
}

impl Scopes {
    fn declare(&mut self, name: &str) -> usize {
        self.count += 1;
        if let Some(block) = self.names.last_mut() {
            block.insert(name.to_string(), self.count);
        }
        self.count
    }

    // The declaration a name means, and the block it is in
    fn find(&self, name: &str) -> Option<(usize, usize)> {
        let mut blocks = self.names.iter().enumerate().rev();
        blocks.find_map(|(depth, block)| block.get(name).map(|id| (*id, depth)))
    }

    fn enter_lambda(&mut self, lambda: &Lambda) {
        self.lambdas.push(self.names.len());
        self.names.push(HashMap::new());
        // A local function sees its own name
        if let Some(name) = &lambda.name {
            self.declare(name);
        }
        for p in &lambda.params {
            self.declare(&p.name);
        }
    }

    fn leave_lambda(&mut self) {
        self.lambdas.pop();
        self.names.pop();
    }
}

// What may be put in a box: a "var" with a value, or a parameter of the function
#[derive(Default)]
struct Found {
    scopes: Scopes,
    variables: HashSet<usize>,
    params: HashSet<usize>,
    shared: HashSet<usize>, // Given a value by a function value inside
}

// First walk: which declarations a function value assigns
impl Visit for Found {
    fn open(&mut self) {
        self.scopes.names.push(HashMap::new());
    }

    fn close(&mut self) {
        self.scopes.names.pop();
    }

    fn bind(&mut self, name: &str) {
        self.scopes.declare(name);
    }

    fn lambda_open(&mut self, lambda: &Lambda) {
        self.scopes.enter_lambda(lambda);
    }

    fn lambda_close(&mut self) {
        self.scopes.leave_lambda();
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Var { name, value, .. } => {
                let id = self.scopes.declare(name);
                if value.is_some() {
                    self.variables.insert(id);
                }
            }
            StmtKind::Const { name, .. } => {
                self.scopes.declare(name);
            }
            StmtKind::Unpack { names, .. } => {
                for name in names {
                    self.scopes.declare(name);
                }
            }
            StmtKind::Assign { target: Expr::Name(name), .. } => {
                // Assigned inside a lambda, but declared outside of it
                if let (Some((id, depth)), Some(&start)) = (self.scopes.find(name), self.scopes.lambdas.last()) {
                    if depth < start {
                        self.shared.insert(id);
                    }
                }
            }
            _ => {}
        }
    }
}

struct Share {
    scopes: Scopes,
    variables: HashSet<usize>,
    params: HashSet<usize>,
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
    fn open(&mut self) {
        self.scopes.names.push(HashMap::new());
    }

    fn close(&mut self) {
        self.scopes.names.pop();
    }

    fn bind(&mut self, name: &str) {
        self.scopes.declare(name);
    }

    fn lambda_open(&mut self, lambda: &Lambda) {
        self.scopes.enter_lambda(lambda);
    }

    fn lambda_close(&mut self) {
        self.scopes.leave_lambda();
    }

    fn expr(&mut self, e: &mut Expr) {
        let Expr::Name(name) = e else { return };
        let Some((id, _)) = self.scopes.find(name) else { return };
        if self.variables.contains(&id) {
            *e = first(name.clone());
        } else if self.params.contains(&id) {
            *e = first(boxed(name));
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Var { name, ty, value } => {
                let id = self.scopes.declare(name);
                if !self.variables.contains(&id) {
                    return;
                }
                if let Some(ty) = ty {
                    let item = Box::new(ty.clone());
                    *ty = Type { name: "Array".into(), of: Some(item), nullable: false, items: Vec::new() };
                }
                if let Some(value) = value {
                    let held = std::mem::replace(value, Expr::Null);
                    *value = Expr::Array(vec![held]);
                }
            }
            StmtKind::Const { name, .. } => {
                self.scopes.declare(name);
            }
            StmtKind::Unpack { names, .. } => {
                for name in names {
                    self.scopes.declare(name);
                }
            }
            _ => {}
        }
    }
}

// The parameters are declared first, in a block of their own around the body
fn parameters(scopes: &mut Scopes, f: &Function) -> Vec<usize> {
    scopes.names.push(HashMap::new());
    f.params.iter().map(|p| scopes.declare(&p.name)).collect()
}

pub fn function(f: &mut Function) {
    let mut found = Found::default();
    let ids = parameters(&mut found.scopes, f);
    found.params.extend(ids.iter().copied());
    visit::block(&mut found, &mut f.body);
    if found.shared.is_empty() {
        return;
    }
    let variables = found.shared.intersection(&found.variables).copied().collect();
    let params = found.shared.intersection(&found.params).copied().collect();
    let mut share = Share { scopes: Scopes::default(), variables, params };
    let ids = parameters(&mut share.scopes, f);
    visit::block(&mut share, &mut f.body);
    for (p, id) in f.params.iter().zip(&ids).rev() {
        if share.params.contains(id) {
            let value = Expr::Array(vec![Expr::Name(p.name.clone())]);
            let kind = StmtKind::Var { name: boxed(&p.name), ty: None, value: Some(value) };
            f.body.insert(0, Stmt { line: f.line, kind });
        }
    }
}
