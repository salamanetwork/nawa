// "implements Serializable": writes "toJson" and "fromJson" for a class or a
// record, as Nawa code over the fields and properties others can see.
use crate::ast::*;
use crate::lexer::Lexer;
use crate::parser::Parser;
use std::collections::{HashMap, HashSet};

type Failed = (usize, String);

struct Names {
    serial: HashSet<String>,  // The classes that are Serializable
    enums: HashMap<String, String>, // With the type of their values
}

// A field or property that goes into the JSON
struct Member {
    name: String,
    ty: Type,
    default: Option<Expr>,
    set: bool, // A method of the class may give it a value
}

// Instead of reading fields while running, the methods are generated as Nawa
// source text and parsed, so checker and both backends need nothing special
struct Writer<'a> {
    names: &'a Names,
    code: String,
    next: usize,
}

fn written(t: &Type) -> String {
    let mark = if t.nullable { "?" } else { "" };
    match &t.of {
        Some(of) => format!("{}{mark} of {}", t.name, written(of)),
        None if !t.items.is_empty() => {
            let items: Vec<String> = t.items.iter().map(written).collect();
            format!("{}{mark} of ({})", t.name, items.join(", "))
        }
        None => format!("{}{mark}", t.name),
    }
}

impl Writer<'_> {
    fn fresh(&mut self) -> String {
        self.next += 1;
        format!("j{}", self.next)
    }

    fn line(&mut self, text: String) {
        self.code.push_str(&text);
        self.code.push('\n');
    }

    // Code that leaves a Json made of "value" in the name it gives back
    fn to(&mut self, value: &str, ty: &Type) -> Option<String> {
        let out = self.fresh();
        if ty.nullable {
            let held = self.fresh();
            self.line(format!("var {out} = Json.nothing();"));
            self.line(format!("var {held} = {value};"));
            self.line(format!("if {held} != null then"));
            let inner = self.to(&held, &Type { nullable: false, ..ty.clone() })?;
            self.line(format!("{out} = {inner};"));
            self.line("end".into());
            return Some(out);
        }
        match (ty.name.as_str(), &ty.of) {
            ("Int", None) => self.line(format!("var {out} = Json.ofInt({value});")),
            ("Float", None) => self.line(format!("var {out} = Json.ofFloat({value});")),
            ("Bool", None) => self.line(format!("var {out} = Json.ofBool({value});")),
            ("String", None) => self.line(format!("var {out} = Json.ofText({value});")),
            ("Json", None) => self.line(format!("var {out} = {value};")),
            ("Array", Some(of)) => {
                let (list, item) = (self.fresh(), self.fresh());
                self.line(format!("var {list} as Array of Json = [];"));
                self.line(format!("for {item} in {value} do"));
                let inner = self.to(&item, of)?;
                self.line(format!("{list}.add({inner});"));
                self.line("end".into());
                self.line(format!("var {out} = Json.ofList({list});"));
            }
            ("Map", None) if ty.items.len() == 2 && ty.items[0].name == "String" => {
                let (map, key, item) = (self.fresh(), self.fresh(), self.fresh());
                self.line(format!("var {map} as Map of (String, Json) = [:];"));
                self.line(format!("for {key}, {item} in {value} do"));
                let inner = self.to(&item, &ty.items[1])?;
                self.line(format!("{map}[{key}] = {inner};"));
                self.line("end".into());
                self.line(format!("var {out} = Json.ofObject({map});"));
            }
            (name, None) if self.names.serial.contains(name) => {
                self.line(format!("var {out} = {value}.toJson();"));
            }
            (name, None) if self.names.enums.get(name).map_or(false, |b| b == "String") => {
                self.line(format!("var {out} = Json.ofText(\"${{{value}}}\");"));
            }
            (name, None) if self.names.enums.get(name).map_or(false, |b| b == "Int") => {
                self.line(format!("var {out} = Json.ofInt(Int(\"${{{value}}}\") ?? 0);"));
            }
            _ => return None,
        }
        Some(out)
    }

    // Code that leaves what the Json "value" holds in the name it gives back
    fn from(&mut self, value: &str, ty: &Type) -> Option<String> {
        let out = self.fresh();
        if ty.nullable {
            self.line(format!("var {out} as {} = null;", written(ty)));
            self.line(format!("if not {value}.isNull() then"));
            let inner = self.from(value, &Type { nullable: false, ..ty.clone() })?;
            self.line(format!("{out} = {inner};"));
            self.line("end".into());
            return Some(out);
        }
        match (ty.name.as_str(), &ty.of) {
            ("Int", None) => self.line(format!("var {out} = {value}.asInt();")),
            ("Float", None) => self.line(format!("var {out} = {value}.asFloat();")),
            ("Bool", None) => self.line(format!("var {out} = {value}.asBool();")),
            ("String", None) => self.line(format!("var {out} = {value}.asText();")),
            ("Json", None) => self.line(format!("var {out} = {value};")),
            ("Array", Some(of)) => {
                let item = self.fresh();
                self.line(format!("var {out} as {} = [];", written(ty)));
                self.line(format!("for {item} in {value}.list() do"));
                let inner = self.from(&item, of)?;
                self.line(format!("{out}.add({inner});"));
                self.line("end".into());
            }
            ("Map", None) if ty.items.len() == 2 && ty.items[0].name == "String" => {
                let (key, item) = (self.fresh(), self.fresh());
                self.line(format!("var {out} as {} = [:];", written(ty)));
                self.line(format!("for {key} in {value}.names() do"));
                self.line(format!("var {item} = {value}.need({key});"));
                let inner = self.from(&item, &ty.items[1])?;
                self.line(format!("{out}[{key}] = {inner};"));
                self.line("end".into());
            }
            (name, None) if self.names.serial.contains(name) => {
                self.line(format!("var {out} = {name}.fromJson({value});"));
            }
            (name, None) if self.names.enums.contains_key(name) => {
                let ask = match self.names.enums[name].as_str() {
                    "String" => "asText",
                    "Int" => "asInt",
                    _ => return None,
                };
                let (held, raw) = (self.fresh(), self.fresh());
                self.line(format!("var {raw} = {value}.{ask}();"));
                self.line(format!("var {held} = {name}.from({raw});"));
                self.line(format!("if {held} == null then"));
                self.line(format!("throw new JsonError(\"there is no '${{{raw}}}' in {name}\");"));
                self.line("end".into());
                self.line(format!("var {out} as {name} = {held};"));
            }
            _ => return None,
        }
        Some(out)
    }
}

fn members(class: &Class) -> Vec<Member> {
    let constructed = class.methods.iter().any(|m| m.function.name == class.name);
    let mut found: Vec<Member> = class.fields.iter()
        .filter(|f| f.public && !f.name.ends_with('#'))
        .map(|f| Member {
            name: f.name.clone(), ty: f.ty.clone(), default: f.default.clone(),
            set: !class.record || class.struct_ || !constructed,
        })
        .collect();
    for method in &class.methods {
        let Some(name) = method.function.name.strip_prefix("get#") else { continue };
        if !method.public {
            continue;
        }
        let setter = format!("set#{name}");
        let hidden = format!("{name}#");
        found.push(Member {
            name: name.to_string(),
            ty: method.function.returns.clone(),
            default: class.fields.iter().find(|f| f.name == hidden).and_then(|f| f.default.clone()),
            set: class.methods.iter().any(|m| m.public && m.function.name == setter),
        });
    }
    found
}

// The methods for one class, as the text of a class of their own
fn code(class: &Class, names: &Names, defaults: &mut Vec<Expr>) -> Result<String, String> {
    let cannot = |m: &Member| {
        format!("'{}' cannot be Serializable: '{}' is {}", class.name, m.name, written(&m.ty))
    };
    let all = members(class);
    let own = |name: &str| {
        class.methods.iter().chain(&class.static_methods).any(|m| m.function.name == name)
    };
    let mut w = Writer { names, code: String::new(), next: 0 };
    w.line("class Generated".into());
    w.line("public".into());
    if !own("toJson") {
        w.line("function toJson() as Json".into());
        w.line("var all as Map of (String, Json) = [:];".into());
        for member in &all {
            let value = w.to(&format!("self.{}", member.name), &member.ty)
                .ok_or_else(|| cannot(member))?;
            w.line(format!("all[\"{}\"] = {value};", member.name));
        }
        w.line("return Json.ofObject(all);".into());
        w.line("end".into());
    }
    // What the constructor asks for must all be among the members
    let constructor = class.methods.iter().find(|m| m.function.name == class.name);
    let asked: &[Param] = constructor.map_or(&[], |m| &m.function.params);
    let known = asked.iter().all(|p| all.iter().any(|m| m.name == p.name));
    let later: Vec<&Member> = all.iter()
        .filter(|m| m.set && !asked.iter().any(|p| p.name == m.name))
        .collect();
    if known && !own("fromJson") {
        if !later.is_empty() {
            w.line("function fillFromJson(source as Json) as Void throws JsonError".into());
            for member in &later {
                let found = w.fresh();
                w.line(format!("var {found} = source.get(\"{}\");", member.name));
                // What is not there keeps the value it has
                let optional = member.default.is_some() || member.ty.nullable;
                if optional {
                    w.line(format!("if {found} != null then"));
                } else {
                    w.line(format!("if {found} == null then"));
                    w.line(format!("source.need(\"{}\");", member.name));
                    w.line("else".into());
                }
                let value = w.from(&found, &member.ty).ok_or_else(|| cannot(member))?;
                w.line(format!("self.{} = {value};", member.name));
                w.line("end".into());
            }
            w.line("end".into());
        }
        w.line(format!("static function fromJson(source as Json) as {} throws JsonError", class.name));
        w.line("source.mustBeObject();".into());
        let mut args = Vec::new();
        for param in asked {
            let held = w.fresh();
            let found = w.fresh();
            match &param.default {
                Some(default) => {
                    // The value is put in once the text has been read
                    w.line(format!("var {held} as {} = keep{};", written(&param.ty), defaults.len()));
                    defaults.push(default.clone());
                    w.line(format!("var {found} = source.get(\"{}\");", param.name));
                    w.line(format!("if {found} != null then"));
                }
                None if param.ty.nullable => {
                    w.line(format!("var {held} as {} = null;", written(&param.ty)));
                    w.line(format!("var {found} = source.get(\"{}\");", param.name));
                    w.line(format!("if {found} != null then"));
                }
                None => {
                    let value = w.fresh();
                    w.line(format!("var {value} = source.need(\"{}\");", param.name));
                    let member = all.iter().find(|m| m.name == param.name).ok_or("no member")?;
                    let read = w.from(&value, &param.ty).ok_or_else(|| cannot(member))?;
                    args.push(format!("{} = {read}", param.name));
                    continue;
                }
            }
            let member = all.iter().find(|m| m.name == param.name).ok_or("no member")?;
            let read = w.from(&found, &param.ty).ok_or_else(|| cannot(member))?;
            w.line(format!("{held} = {read};"));
            w.line("end".into());
            args.push(format!("{} = {held}", param.name));
        }
        w.line(format!("var made = new {}({});", class.name, args.join(", ")));
        if !later.is_empty() {
            w.line("made.fillFromJson(source);".into());
        }
        w.line("return made;".into());
        w.line("end".into());
    }
    w.line("end".into());
    w.line("end".into());
    Ok(w.code)
}

// Puts the constructor's defaults where "keepN" stands
fn restore(body: &mut [Stmt], defaults: &[Expr]) {
    for statement in body {
        if let StmtKind::Var { value: Some(value), .. } = &mut statement.kind {
            let place = match value {
                Expr::Name(n) => n.strip_prefix("keep").and_then(|n| n.parse::<usize>().ok()),
                _ => None,
            };
            if let Some(found) = place.and_then(|p| defaults.get(p)) {
                *value = found.clone();
            }
        }
    }
}

pub fn write(program: &mut Program) -> Result<(), Failed> {
    if !program.interfaces.iter().any(|i| i.name == "Serializable") {
        return Ok(());
    }
    let wants = |c: &Class| c.implements.iter().any(|i| i == "Serializable");
    let names = Names {
        serial: program.classes.iter().filter(|c| wants(c)).map(|c| c.name.clone()).collect(),
        enums: program.enums.iter().map(|e| (e.name.clone(), e.base.name.clone())).collect(),
    };
    let parents: HashSet<String> = program.classes.iter().filter_map(|c| c.parent.clone()).collect();
    for class in program.classes.iter_mut().filter(|c| wants(c)) {
        let line = class.line;
        let fail = |message: String| (line, message);
        if class.parent.is_some() || parents.contains(&class.name) || !class.generics.is_empty() {
            return Err(fail(format!(
                "'{}': 'Serializable' is for a class or record with no parent, no children and no 'of'",
                class.name
            )));
        }
        let mut defaults = Vec::new();
        let text = code(class, &names, &mut defaults).map_err(fail)?;
        let mut tokens = Lexer::new(&text).tokenize().map_err(|e| (line, e.message))?;
        // A mistake in what is written here is reported at the class
        tokens.iter_mut().for_each(|t| t.line = line);
        let mut made = Parser::new(tokens).parse_file().map_err(|e| (line, e.message))?;
        let Some(mut made) = made.classes.pop() else { continue };
        for method in &mut made.static_methods {
            restore(&mut method.function.body, &defaults);
        }
        for mut method in made.methods {
            method.public = true;
            class.methods.push(method);
        }
        class.static_methods.append(&mut made.static_methods);
    }
    Ok(())
}
