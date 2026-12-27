// Generic classes: every "Box of Int" that the program names becomes a real
// class, a copy of "Box of T" with Int in place of T. It is checked like any
// other class, so nothing later needs to know about generics.
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

const LIMIT: usize = 200; // "Box of Box of T" inside "Box of T" never ends

struct Instances {
    templates: HashMap<String, Class>,
    done: HashSet<String>,
    queue: Vec<Class>,
    open: Vec<String>, // Generic names of the function being walked
    line: usize,
    error: Option<(usize, String)>,
}

pub fn expand(program: &mut Program) -> Result<(), (usize, String)> {
    let (templates, classes): (Vec<Class>, Vec<Class>) = std::mem::take(&mut program.classes)
        .into_iter()
        .partition(|c| !c.generics.is_empty());
    program.classes = classes;
    let mut found = Instances {
        templates: HashMap::new(),
        done: HashSet::new(),
        queue: Vec::new(),
        open: Vec::new(),
        line: 1,
        error: None,
    };
    for t in templates {
        let (line, name) = (t.line, t.name.clone());
        if found.templates.insert(name.clone(), t).is_some() {
            return Err((line, format!("the name '{name}' is taken")));
        }
    }

    program.classes.iter_mut().for_each(|c| visit::class(&mut found, c));
    for f in &mut program.functions {
        found.open = f.generics.clone();
        visit::function(&mut found, f);
    }
    found.open.clear();
    for i in &mut program.interfaces {
        i.methods.iter_mut().for_each(|f| visit::function(&mut found, f));
    }
    program.consts.iter_mut().for_each(|c| visit::field(&mut found, c));
    visit::block(&mut found, &mut program.statements);
    program.tests.iter_mut().for_each(|f| visit::function(&mut found, f));
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            visit::function(&mut found, &mut m.function);
        }
    }
    while let Some(mut class) = found.queue.pop() {
        visit::class(&mut found, &mut class);
        program.classes.push(class);
        if found.done.len() > LIMIT {
            return Err((found.line, "a generic class keeps making new types".into()));
        }
    }
    found.error.map_or(Ok(()), Err)
}

// Puts the given types in place of the generic names
struct Substitute<'a> {
    types: &'a HashMap<&'a str, &'a Type>,
}

impl Visit for Substitute<'_> {
    fn ty(&mut self, t: &mut Type) {
        if t.of.is_none() && t.items.is_empty() {
            if let Some(given) = self.types.get(t.name.as_str()) {
                let nullable = t.nullable || given.nullable;
                *t = (*given).clone();
                t.nullable = nullable;
            }
        }
    }
}

// "Box of Int", "Pair of (String, Array? of Int)"
fn written(t: &Type) -> String {
    let mut text = t.name.clone();
    if t.nullable {
        text.push('?');
    }
    if let Some(of) = &t.of {
        text = format!("{text} of {}", written(of));
    }
    if !t.items.is_empty() {
        let items: Vec<String> = t.items.iter().map(written).collect();
        text = format!("{text} of ({})", items.join(", "));
    }
    text
}

impl Instances {
    fn fail(&mut self, message: String) {
        self.error.get_or_insert((self.line, message));
    }

    // The name of the class for "template of types", made if it is new
    fn instance(&mut self, template: &str, types: Vec<Type>) -> String {
        let shown: Vec<String> = types.iter().map(written).collect();
        let name = match shown.as_slice() {
            [one] => format!("{template} of {one}"),
            many => format!("{template} of ({})", many.join(", ")),
        };
        if shown.iter().any(|s| s.split([' ', '?', '(', ')', ',']).any(|w| {
            self.open.iter().any(|o| o == w)
        })) {
            self.fail(format!("a generic function cannot use '{name}'"));
            return name;
        }
        let class = &self.templates[template];
        if class.generics.len() != types.len() {
            let message = format!("'{template}' takes {} type(s)", class.generics.len());
            self.fail(message);
            return name;
        }
        if self.done.len() <= LIMIT && self.done.insert(name.clone()) {
            let mut copy = class.clone();
            let names = std::mem::take(&mut copy.generics);
            let map = names.iter().map(String::as_str).zip(&types).collect();
            visit::class(&mut Substitute { types: &map }, &mut copy);
            for m in &mut copy.methods {
                if m.function.name == template {
                    m.function.name = name.clone(); // The constructor
                }
            }
            copy.name = name.clone();
            // An enum's cases are made with it, each a child of this one
            let given = &name[template.len()..];
            if let Some(parent) = &mut copy.parent {
                if self.templates.get(parent).map_or(false, |p| !p.cases.is_empty()) {
                    parent.push_str(given);
                }
            }
            for case in &mut copy.cases {
                *case = self.instance(case, types.clone());
            }
            self.queue.push(copy);
        }
        name
    }
}

impl Visit for Instances {
    fn line(&mut self, line: usize) {
        self.line = line;
    }

    fn ty(&mut self, t: &mut Type) {
        if !self.templates.contains_key(&t.name) {
            return;
        }
        let types: Vec<Type> = match t.of.take() {
            Some(one) => vec![*one],
            None => std::mem::take(&mut t.items),
        };
        if types.is_empty() {
            return self.fail(format!("write the type: {} of ...", t.name));
        }
        t.name = self.instance(&t.name.clone(), types);
    }

    fn expr(&mut self, e: &mut Expr) {
        let Expr::New { class, of, .. } = e else {
            return;
        };
        if !self.templates.contains_key(class.as_str()) {
            if !of.is_empty() {
                let message = format!("'{class}' is not generic");
                self.fail(message);
            }
            return;
        }
        if of.is_empty() {
            let message = format!("write the type: new {class} of ...(...)");
            return self.fail(message);
        }
        let types = std::mem::take(of);
        *class = self.instance(&class.clone(), types);
    }
}
