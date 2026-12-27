// "function add(a, b)" and "function biggest of T as Comparable(...)": the
// checker finds the types of a call, and a copy of the function is made for
// them. The call is renamed to the copy and everything is checked again, so
// what comes after sees plain functions only.
use crate::ast::*;
use crate::checker::{check_all, Narrows, Owners, Request};
use crate::visit::{self, Visit};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const LIMIT: usize = 500; // Copies of all the functions together

// What a request asks for when it is not a copy of a function
pub const SPAWN: &str = "spawn";
pub const CHANNEL_LOOP: &str = "for in channel";

// The checker points at a node (by its address) and says what should be there
// instead
/// What is written in the place of a node the checker pointed at
enum Change {
    Name(String),                          // Call this copy
    Task { class: String, nothing: bool }, // "spawn": this task, of a call giving "nothing"
    ChannelLoop,                           // The loop whose items these are
}

// Raw pointers are used only as keys: they are compared, never followed. They
// stay valid because the tree is not changed between checking and rewriting,
// except inside the nodes being replaced
struct Rewrite<'a> {
    changes: &'a HashMap<*const Expr, Change>,
    loops: usize,
}

fn call(on: Expr, args: Vec<Expr>) -> Expr {
    let args = args.into_iter().map(|value| Arg { name: None, value }).collect();
    Expr::Call(Box::new(on), args)
}

impl Visit for Rewrite<'_> {
    fn expr(&mut self, e: &mut Expr) {
        match self.changes.get(&(e as *const Expr)) {
            Some(Change::Name(to)) => *e = Expr::Name(to.clone()),
            // "spawn f(x)" becomes "new Task of R().run(function() => f(x))"
            Some(Change::Task { class, nothing }) => {
                let Expr::Spawn(work) = std::mem::replace(e, Expr::Null) else { return };
                let mut work = *work;
                *e = if *nothing {
                    // "function() => f(x)" as a block, which gives nothing back
                    if let Expr::Lambda(lambda) = &mut work {
                        if let Some(made) = lambda.arrow.take() {
                            lambda.body = vec![Stmt { line: lambda.line, kind: StmtKind::Expr(made) }];
                        }
                        lambda.returns = Some(Type {
                            name: "Void".into(), of: None, nullable: false, items: Vec::new(),
                        });
                    }
                    call(Expr::Name("startJob".into()), vec![work])
                } else {
                    let task = Expr::New { class: class.clone(), args: Vec::new(), of: Vec::new() };
                    call(Expr::Field(Box::new(task), "run".into()), vec![work])
                };
            }
            _ => {}
        }
    }

    // Written with ordinary statements. The names hold "#" and a number, so nested
    // loops do not share variables
    // for x in channel  =>  while true: got = channel.receive(), until null
    fn stmt(&mut self, s: &mut Stmt) {
        let StmtKind::ForEach { items, .. } = &s.kind else { return };
        if !matches!(self.changes.get(&(items as *const Expr)), Some(Change::ChannelLoop)) {
            return;
        }
        let line = s.line;
        let StmtKind::ForEach { name, items, body } =
            std::mem::replace(&mut s.kind, StmtKind::Break) else { return };
        self.loops += 1;
        let channel = format!("channel#{line}.{}", self.loops);
        let got = format!("got#{line}.{}", self.loops);
        let at = |kind| Stmt { line, kind };
        let var = |name: &str, value| at(StmtKind::Var { name: name.into(), ty: None, value: Some(value) });
        let receive = call(Expr::Field(Box::new(Expr::Name(channel.clone())), "receive".into()), vec![]);
        let there = Expr::Binary(
            Box::new(Expr::Name(got.clone())), BinaryOp::NotEq, Box::new(Expr::Null),
        );
        let mut round = vec![var(&name, Expr::Name(got.clone()))];
        round.extend(body);
        let inside = vec![
            var(&got, receive),
            at(StmtKind::If { branches: vec![(there, round)], otherwise: vec![at(StmtKind::Break)] }),
        ];
        s.kind = StmtKind::Block(vec![
            var(&channel, items),
            at(StmtKind::While { condition: Expr::Bool(true), body: inside }),
        ]);
    }
}

// The same walk as in the other passes, over every place code can be
fn rewrite(program: &mut Program, changes: &HashMap<*const Expr, Change>, loops: usize) -> usize {
    let mut v = Rewrite { changes, loops };
    program.classes.iter_mut().for_each(|c| visit::class(&mut v, c));
    program.functions.iter_mut().chain(&mut program.tests)
        .for_each(|f| visit::function(&mut v, f));
    for i in &mut program.interfaces {
        i.methods.iter_mut().for_each(|f| visit::function(&mut v, f));
    }
    program.consts.iter_mut().for_each(|c| visit::field(&mut v, c));
    visit::block(&mut v, &mut program.statements);
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            visit::function(&mut v, &mut m.function);
        }
    }
    v.loops
}

// One concrete function for one set of types
// The copy of a template for these types
fn copy(template: &Function, name: &str, types: &[(String, Type)]) -> Function {
    let mut made = template.clone();
    made.name = name.to_string();
    // What has no type takes the one found for the parameter of its name
    for param in &mut made.params {
        if param.ty.name.is_empty() {
            if let Some((_, ty)) = types.iter().find(|(n, _)| *n == param.name) {
                param.ty = ty.clone();
            }
        }
    }
    if !made.generics.is_empty() {
        let map: HashMap<&str, &Type> = types.iter().map(|(n, t)| (n.as_str(), t)).collect();
        visit::function(&mut crate::generics::Substitute { types: &map }, &mut made);
        made.generics.clear();
        made.bounds.clear();
    }
    made
}

// check, make the copies asked for, rewrite the calls, check again; repeated
// until the checker asks for nothing. Cow ("copy on write") lets the usual
// program, with nothing to copy, be returned without cloning it
/// Checks the program, making the copies it asks for. The program given back
/// is the one to translate.
pub fn prepare(program: &Program) -> Result<(Cow<'_, Program>, Owners, Narrows), String> {
    if program.templates.is_empty() {
        let found = check_all(program);
        // "spawn" and loops over channels are written out below
        if found.requests.is_empty() {
            let (owners, narrows) = found.result?;
            return Ok((Cow::Borrowed(program), owners, narrows));
        }
    }
    let mut program = program.clone();
    let mut made: HashMap<String, String> = HashMap::new(); // Types asked, and the copy
    let mut loops = 0;
    loop {
        let found = check_all(&program);
        if found.requests.is_empty() {
            let (owners, narrows) = found.result?;
            for f in &mut program.functions {
                if let Some(returns) = found.inferred.get(&f.name) {
                    f.returns = returns.clone();
                }
            }
            return Ok((Cow::Owned(program), owners, narrows));
        }
        let mut changes = HashMap::new();
        let mut tasks: Vec<(*const Expr, Type, usize)> = Vec::new();
        for Request { node, template, types, line } in found.requests {
            if template == CHANNEL_LOOP {
                changes.insert(node, Change::ChannelLoop);
                continue;
            }
            if template == SPAWN {
                tasks.extend(types.into_iter().map(|(_, ty)| (node, ty, line)));
                continue;
            }
            let written: Vec<String> = types.iter().map(|(n, t)| format!("{n}:{t:?}")).collect();
            // The same template with the same types is copied only once
            let key = format!("{template} {}", written.join(" "));
            let name = match made.get(&key) {
                Some(name) => name.clone(),
                None => {
                    if made.len() >= LIMIT {
                        return Err(format!("line {line}: '{template}' keeps making new types"));
                    }
                    let name = format!("{template}#{}", made.len());
                    let source = program.templates.iter().find(|f| f.name == template)
                        .ok_or("no such template")?;
                    let copy = copy(source, &name, &types);
                    let shown: Vec<String> = copy.params.iter()
                        .map(|p| format!("{} is {}", p.name, shown(&p.ty)))
                        .collect();
                    let note = format!(
                        " (in '{template}' where {}, called at line {})",
                        shown.join(" and "),
                        line % crate::loader::STRIDE,
                    );
                    // An error inside a copy says which types and which call made it
                    program.notes.insert(name.clone(), note);
                    program.functions.push(copy);
                    made.insert(key, name.clone());
                    name
                }
            };
            changes.insert(node, Change::Name(name));
        }
        // The class of each kind of task. Adding one may move the classes, but
        // not what is inside their methods
        let mut there: HashSet<String> = program.classes.iter().map(|c| c.name.clone()).collect();
        let mut classes = Vec::new();
        for (node, ty, line) in tasks {
            let nothing = ty.name == "Void";
            let template = program.task.as_deref()
                .ok_or_else(|| format!("line {line}: 'spawn' needs Nawa's 'Task'; the program has its own"))?;
            let class = match nothing {
                true => String::new(),
                false => crate::generics::add(&mut there, &mut classes, template, ty),
            };
            changes.insert(node, Change::Task { class, nothing });
        }
        // The copies added above may have moved the list of functions, but not
        // what is inside each one, which is what "node" points at
        loops = rewrite(&mut program, &changes, loops);
        program.classes.append(&mut classes);
    }
}

fn shown(t: &Type) -> String {
    let mark = if t.nullable { "?" } else { "" };
    match &t.of {
        Some(of) if t.name != "function" => format!("{}{mark} of {}", t.name, shown(of)),
        _ => format!("{}{mark}", t.name),
    }
}
