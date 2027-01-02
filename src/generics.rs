// Generic classes: every "Box of Int" that the program names becomes a real
// class, a copy of "Box of T" with Int in place of T. It is checked like any
// other class, so nothing later needs to know about generics.
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

const LIMIT: usize = 1000; // "Box of Box of T" inside "Box of T" never ends

// The state while every "Name of Types" is turned into a real class or function:
//   templates  the generic classes, never checked themselves
//   done       names already made, so each is made once
//   queue/made copies that still have to be walked, as they may ask for more
struct Instances {
    templates: HashMap<String, Class>,
    done: HashSet<String>,
    queue: Vec<Class>,
    functions: HashMap<String, Function>, // The generic ones
    typed: HashSet<String>,               // Those that only work with their types written
    locals: HashSet<String>, // Of the function being walked: they are not those
    made: Vec<Function>,
    open: Vec<String>, // Generic names of the function being walked
    line: usize,
    error: Option<(usize, String)>,
}

// Walks the whole program; each use of a generic class makes a copy. The loop at
// the end walks the copies until nothing new is asked
pub fn expand(program: &mut Program) -> Result<(), (usize, String)> {
    let (templates, classes): (Vec<Class>, Vec<Class>) = std::mem::take(&mut program.classes)
        .into_iter()
        .partition(|c| !c.generics.is_empty());
    program.classes = classes;
    // Which tasks "spawn" makes is only known once the program is checked
    program.task = templates.iter()
        .find(|c| c.name == "Task" && crate::loader::library_name(c.line) == Some("Nawa.Tasks"))
        .map(|c| Box::new(c.clone()));
    let mut found = Instances {
        templates: HashMap::new(),
        done: HashSet::new(),
        queue: Vec::new(),
        locals: HashSet::new(),
        functions: HashMap::new(),
        typed: HashSet::new(),
        made: Vec::new(),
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

    // A generic function that makes "Box of T" cannot share its code: each
    // "f of Int" is a copy, and the function as written goes away
    for f in program.functions.iter().filter(|f| !f.generics.is_empty() && !f.native) {
        if needs_types(&found.templates, f) {
            found.typed.insert(f.name.clone());
        }
        found.functions.insert(f.name.clone(), f.clone());
    }
    let typed = &found.typed;
    program.functions.retain(|f| !typed.contains(&f.name));

    program.classes.iter_mut().for_each(|c| found.class(c));
    for f in &mut program.functions {
        found.open = f.generics.clone();
        visit::function(&mut found, f);
    }
    found.open.clear();
    for i in &mut program.interfaces {
        i.methods.iter_mut().for_each(|f| visit::function(&mut found, f));
    }
    // Outside a function there are no local names
    found.locals.clear();
    program.consts.iter_mut().for_each(|c| visit::field(&mut found, c));
    visit::block(&mut found, &mut program.statements);
    program.tests.iter_mut().for_each(|f| visit::function(&mut found, f));
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            visit::function(&mut found, &mut m.function);
        }
    }
    // A copy can name further copies, so this goes on until both lists are empty
    loop {
        if let Some(mut class) = found.queue.pop() {
            found.class(&mut class);
            program.classes.push(class);
        } else if let Some(mut f) = found.made.pop() {
            found.open.clear();
            visit::function(&mut found, &mut f);
            program.functions.push(f);
        } else {
            break;
        }
        if found.done.len() > LIMIT {
            return Err((found.line, "a generic class or function keeps making new types".into()));
        }
    }
    found.error.map_or(Ok(()), Err)
}

// Used after checking, when "spawn" turns out to need "Task of T" for some T
/// Adds "Template of T" after the rest was expanded, unless it is there
pub fn add(
    there: &mut HashSet<String>, made: &mut Vec<Class>, template: &Class, of: Type,
) -> String {
    let mut found = Instances {
        templates: HashMap::from([(template.name.clone(), template.clone())]),
        done: std::mem::take(there),
        queue: Vec::new(),
        locals: HashSet::new(),
        functions: HashMap::new(),
        typed: HashSet::new(),
        made: Vec::new(),
        open: Vec::new(),
        line: template.line,
        error: None,
    };
    let name = found.instance(&template.name.clone(), vec![of]);
    while let Some(mut class) = found.queue.pop() {
        found.class(&mut class);
        made.push(class);
    }
    *there = found.done;
    name
}

// Most generic functions work for any type with one piece of code (values are
// boxed). One that says "new Box of T" needs a real "Box of Int", so it is
// copied per type instead
// Does the function write a generic class, or a call, with its own "T"?
fn needs_types(templates: &HashMap<String, Class>, f: &Function) -> bool {
    struct Find<'a> {
        templates: &'a HashMap<String, Class>,
        names: &'a [String],
        found: bool,
    }
    impl Find<'_> {
        fn mentions(&self, t: &Type) -> bool {
            self.names.contains(&t.name)
                || t.of.as_ref().map_or(false, |of| self.mentions(of))
                || t.items.iter().any(|i| self.mentions(i))
        }
    }
    impl Visit for Find<'_> {
        fn ty(&mut self, t: &mut Type) {
            if self.templates.contains_key(&t.name) && self.mentions(t) {
                self.found = true;
            }
        }
        fn expr(&mut self, e: &mut Expr) {
            match e {
                Expr::New { class, of, .. } if self.templates.contains_key(class.as_str()) => {
                    self.found |= of.iter().any(|t| self.mentions(t));
                }
                Expr::Generic(_, of) => self.found |= of.iter().any(|t| self.mentions(t)),
                _ => {}
            }
        }
    }
    let mut find = Find { templates, names: &f.generics, found: false };
    visit::function(&mut find, &mut f.clone());
    find.found
}

// Replaces "T" by the given type inside one copy
// Puts the given types in place of the generic names
pub struct Substitute<'a> {
    pub types: &'a HashMap<&'a str, &'a Type>,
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

// The type as text; it becomes part of the copy's name ("Box of Int")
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
    // While a class is walked, its methods' own generic names are "open" (not real types)
    // A class, knowing the generic names that its methods add
    fn class(&mut self, class: &mut Class) {
        self.open = class.methods.iter().chain(&class.static_methods)
            .flat_map(|m| m.function.generics.iter().cloned())
            .collect();
        visit::class(self, class);
        self.open.clear();
    }

    fn fail(&mut self, message: String) {
        self.error.get_or_insert((self.line, message));
    }

    // The copy is named "f of Int", which no user can declare
    // The name of the function for "name of types", made if it is new
    fn function(&mut self, name: &str, types: Vec<Type>) -> String {
        let shown: Vec<String> = types.iter().map(written).collect();
        let full = match shown.as_slice() {
            [one] => format!("{name} of {one}"),
            many => format!("{name} of ({})", many.join(", ")),
        };
        let Some(template) = self.functions.get(name) else {
            self.fail(format!("'{name}' is not a generic function"));
            return full;
        };
        if template.generics.len() != types.len() {
            let message = format!("'{name}' takes {} type(s)", template.generics.len());
            self.fail(message);
            return full;
        }
        if self.done.len() <= LIMIT && self.done.insert(format!("function {full}")) {
            let mut copy = template.clone();
            let names = std::mem::take(&mut copy.generics);
            let map = names.iter().map(String::as_str).zip(&types).collect();
            visit::function(&mut Substitute { types: &map }, &mut copy);
            copy.name = full.clone();
            self.made.push(copy);
        }
        full
    }

    // The name is returned even on error, so the walk can go on and report once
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
            let again = copy.methods.iter().chain(&copy.static_methods)
                .flat_map(|m| &m.function.generics)
                .find(|g| names.contains(g));
            if let Some(again) = again {
                let message = format!("'{again}' is already a generic name of '{template}'");
                self.fail(message);
            }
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
            // "Option of Int" also needs "Option.Some of Int" and the other cases
            for case in &mut copy.cases {
                *case = self.instance(case, types.clone());
            }
            self.queue.push(copy);
        }
        name
    }
}

impl Visit for Instances {
    fn enter(&mut self, f: &Function) {
        self.locals = crate::namespaces::locals(f);
    }

    fn line(&mut self, line: usize) {
        self.line = line;
    }

    // "Box of Int" in a type position becomes the single name of the copy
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
        if let Expr::Generic(name, types) = e {
            let name = name.clone();
            let types = std::mem::take(types);
            if types.iter().map(written).any(|s| {
                s.split([' ', '?', '(', ')', ',']).any(|w| self.open.iter().any(|o| o == w))
            }) {
                return self.fail(format!("a generic function cannot use '{name} of ...'"));
            }
            *e = Expr::Name(self.function(&name, types));
            return;
        }
        if let Expr::Call(callee, _) = e {
            if let Expr::Name(name) = &**callee {
                if self.typed.contains(name) && !self.locals.contains(name) {
                    let message = format!("write the types: {name} of ...(...)");
                    return self.fail(message);
                }
            }
        }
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
