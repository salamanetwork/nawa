// "function add(a, b)" and "function biggest of T as Comparable(...)": the
// checker finds the types of a call, and a copy of the function is made for
// them. The call is renamed to the copy and everything is checked again, so
// what comes after sees plain functions only.
use crate::ast::*;
use crate::checker::{check_all, Narrows, Owners, Request};
use crate::visit::{self, Visit};
use std::borrow::Cow;
use std::collections::HashMap;

const LIMIT: usize = 500; // Copies of all the functions together

struct Rename<'a> {
    calls: &'a HashMap<*const Expr, String>,
}

impl Visit for Rename<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Some(to) = self.calls.get(&(e as *const Expr)) {
            *e = Expr::Name(to.clone());
        }
    }
}

fn rename(program: &mut Program, calls: &HashMap<*const Expr, String>) {
    let mut v = Rename { calls };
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
}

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

/// Checks the program, making the copies it asks for. The program given back
/// is the one to translate.
pub fn prepare(program: &Program) -> Result<(Cow<'_, Program>, Owners, Narrows), String> {
    if program.templates.is_empty() {
        let found = check_all(program);
        let (owners, narrows) = found.result?;
        return Ok((Cow::Borrowed(program), owners, narrows));
    }
    let mut program = program.clone();
    let mut made: HashMap<String, String> = HashMap::new(); // Types asked, and the copy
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
        let mut calls = HashMap::new();
        for Request { node, template, types, line } in found.requests {
            let written: Vec<String> = types.iter().map(|(n, t)| format!("{n}:{t:?}")).collect();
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
                    program.notes.insert(name.clone(), note);
                    program.functions.push(copy);
                    made.insert(key, name.clone());
                    name
                }
            };
            calls.insert(node, name);
        }
        // The copies added above may have moved the list of functions, but not
        // what is inside each one, which is what "node" points at
        rename(&mut program, &calls);
    }
}

fn shown(t: &Type) -> String {
    let mark = if t.nullable { "?" } else { "" };
    match &t.of {
        Some(of) if t.name != "function" => format!("{}{mark} of {}", t.name, shown(of)),
        _ => format!("{}{mark}", t.name),
    }
}
