// parser.rs: turns the list of tokens into the tree of ast.rs.
//
// "Recursive descent": there is one function for each rule of the grammar, and a
// rule that contains another calls its function. Each function starts at the
// first token of its thing and leaves "pos" just after the last one.
//
// selfhost/Parser.nw is the same parser written in Nawa; tests/selfhost.rs checks
// that both give the same trees and the same errors. A change here has to be made
// there too.
//
// Reading order: parse_file (declarations), statement (statements), expression
// and the functions under it (operators, from weakest to strongest).

// Recursive descent parser: one function per EBNF rule.
use crate::ast::*;
use crate::lexer::Lexer;
use crate::token::{Keyword as K, Token, TokenKind as T};
use crate::visit::{self, Visit};

#[derive(Debug)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub column: usize,
    // The REPL reads "stopped too early" as: ask for one more line
    pub at_end: bool, // The text stopped too early
}

type Parsed<V> = Result<V, ParseError>;

// Later passes walk the tree by recursion. Without a limit a silly input would
// crash the program instead of giving a message
/// How deep the tree of a program may be
const DEEPEST: usize = 6_000;

// "field" inside "get" and "set" is the value the property keeps
struct FieldWord<'a> {
    own: &'a Expr,
    used: bool,
}

// Run over the body of a "get" or "set" after it was parsed
impl Visit for FieldWord<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if matches!(e, Expr::Name(n) if n == "field") {
            *e = self.own.clone();
            self.used = true;
        }
    }
}

// Run over a constructor: "self.x" of a simple property becomes the kept value "x#"
struct Stored<'a> {
    names: &'a [String],
}

impl Visit for Stored<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Expr::Field(object, name) = e {
            if **object == Expr::SelfRef && self.names.contains(name) {
                name.push('#');
            }
        }
    }
}

/// What "..a" is until the array or call around it takes it apart
const SPREAD: &str = "#spread";

// Reading it twice does nothing twice
fn plain(e: &Expr) -> bool {
    match e {
        Expr::Name(_) | Expr::SelfRef => true,
        Expr::Field(object, _) => plain(object),
        _ => false,
    }
}

// Spread and ranges are not forms of their own for later passes: they become
// calls of copy() and concat()
// "[a, ..b, c]" is "[a].concat(b).concat([c])"; without ".." just the array
pub fn joined(items: Vec<Expr>) -> Expr {
    let spread = |e: &Expr| matches!(e, Expr::Call(f, _) if matches!(&**f, Expr::Name(n) if n == SPREAD));
    // "[1..5]" alone is the range itself
    if let [Expr::Call(f, args)] = items.as_slice() {
        if matches!(&**f, Expr::Name(n) if n == SPREAD) && matches!(args[0].value, Expr::Range(..)) {
            return args[0].value.clone();
        }
    }
    if !items.iter().any(spread) {
        return Expr::Array(items);
    }
    let call = |whole: Expr, method: &str, args: Vec<Expr>| {
        let args = args.into_iter().map(|value| Arg { name: None, value }).collect();
        Expr::Call(Box::new(Expr::Field(Box::new(whole), method.into())), args)
    };
    let mut whole: Option<Expr> = None;
    let mut run = Vec::new();
    for item in items {
        if spread(&item) {
            let Expr::Call(_, mut args) = item else { continue };
            let all = args.remove(0).value;
            if !run.is_empty() {
                let next = Expr::Array(std::mem::take(&mut run));
                whole = Some(match whole {
                    Some(whole) => call(whole, "concat", vec![next]),
                    None => next,
                });
            }
            whole = Some(match whole {
                Some(whole) => call(whole, "concat", vec![all]),
                None => call(all, "copy", Vec::new()),
            });
        } else {
            run.push(item);
        }
    }
    let whole = whole.unwrap_or(Expr::Array(Vec::new()));
    match run.is_empty() {
        true => whole,
        false => call(whole, "concat", vec![Expr::Array(run)]),
    }
}

pub struct Parser {
    // The "T as X" pairs
    bounds: Vec<(String, String)>, // Of the function being read
    depth: usize,
    anonymous: Vec<Class>, // Classes written inside expressions
    tokens: Vec<Token>, // Always ends with Eof
    pos: usize,
    // Line of an "if" written on the line after "else". It starts its own block,
    // with its own "end"; a missing "end" gets a note that says so
    split_else_if: Option<usize>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0, split_else_if: None, depth: 0, anonymous: Vec::new(), bounds: Vec::new() }
    }

    /// Parses a list of statements (declarations come in the next step).
    pub fn parse_statements(mut self) -> Parsed<Vec<Stmt>> {
        let body = self.block()?;
        if *self.peek(0) != T::Eof {
            return Err(self.error("unexpected 'end' or 'else'"));
        }
        Ok(body)
    }

    /// Used for "${...}" inside strings.
    pub fn parse_single_expression(mut self) -> Parsed<Expr> {
        let expr = self.expression()?;
        if *self.peek(0) != T::Eof {
            return Err(self.error("unexpected text after expression"));
        }
        Ok(expr)
    }

    /// One file that imports no other files (the tests use this)
    #[cfg(test)]
    pub fn parse_program(self) -> Parsed<Program> {
        let mut program = self.parse_file()?;
        crate::loader::link(&mut program)
            .map_err(|(line, message)| ParseError { message, line, column: 1, at_end: false })?;
        Ok(program)
    }

    // First all "import"/"package" lines, then declarations in any order
    /// The declarations of one file, before macros are expanded
    pub fn parse_file(mut self) -> Parsed<Program> {
        let mut program = Program::default();
        loop {
            // "package" is accepted and ignored
            let import = if self.keyword(K::Import) {
                true
            } else if self.keyword(K::Package) {
                false
            } else {
                break;
            };
            let mut path = vec![self.name()?];
            while self.eat(T::Dot) {
                // "import Nawa.Types.*;"
                if import && self.eat(T::Star) {
                    break;
                }
                path.push(self.name()?);
            }
            let mut module = path.join(".");
            // "import shop.Order as o;" is kept as "shop.Order=o"
            if import && self.keyword(K::As) {
                if module.starts_with("Nawa.") {
                    return Err(self.error("a standard module has no 'as'"));
                }
                module = format!("{module}={}", self.name()?);
            }
            self.semicolon()?;
            if import {
                program.imports.push(module);
            }
        }
        // One declaration per turn. Words such as "abstract", "type" and "extend" are
        // ordinary names elsewhere, so the token after them is looked at too
        while *self.peek(0) != T::Eof {
            // This front end does not check who may name what, so it refuses the
            // word rather than take it and let every file in
            if *self.peek(0) == T::Keyword(K::Private) {
                return Err(self.error("a 'private' declaration needs the front end written in NAWA (this is the legacy one)"));
            }
            if *self.peek(0) == T::Keyword(K::Const) {
                program.consts.push(self.constant_declaration(true)?);
            } else if *self.peek(0) == T::Keyword(K::Macro) {
                program.macros.push(self.macro_definition()?);
            } else if *self.peek(0) == T::Keyword(K::Enum) {
                self.enumeration(&mut program)?;
            } else if *self.peek(0) == T::Keyword(K::Interface) {
                program.interfaces.push(self.interface()?);
            } else if *self.peek(0) == T::Keyword(K::Record) {
                program.classes.push(self.record()?);
            } else if *self.peek(0) == T::Keyword(K::Struct) {
                let mut made = self.record()?;
                made.struct_ = true;
                program.classes.push(made);
            } else if matches!(self.peek(0), T::Keyword(K::Class) | T::Keyword(K::Open))
                || *self.peek(0) == T::Keyword(K::Static) && *self.peek(1) == T::Keyword(K::Class)
                || self.word("abstract")
                    && matches!(self.peek(1), T::Keyword(K::Class) | T::Keyword(K::Open))
            {
                program.classes.push(self.class()?);
            } else if *self.peek(0) == T::Keyword(K::Test) {
                program.tests.push(self.test_block()?);
            } else if self.word("type")
                && matches!(self.peek(1), T::Ident(_))
                && *self.peek(2) == T::Assign
            {
                let line = self.line();
                self.advance();
                let name = self.name()?;
                self.advance(); // =
                let ty = self.type_name()?;
                self.semicolon()?;
                program.aliases.push((name, ty, line));
            } else if self.word("extend") && matches!(self.peek(1), T::Ident(_)) {
                program.extensions.push(self.extension()?);
            } else if *self.peek(0) == T::Keyword(K::Function) {
                program.functions.push(self.function()?);
            } else if matches!(self.peek(0), T::Keyword(K::End) | T::Keyword(K::Else)) {
                return Err(self.error("unexpected 'end' or 'else'"));
            } else {
                // Anything else is a statement of a script (loader.rs wraps them in "main")
                program.statements.push(self.statement()?);
            }
        }
        program.classes.append(&mut self.anonymous);
        Ok(program)
    }

    // A method ending in ";" has no body of its own; "bodies" records which have one
    fn interface(&mut self) -> Parsed<Interface> {
        let line = self.line();
        self.advance(); // interface
        let name = self.name()?;
        let mut parents = Vec::new();
        if self.keyword(K::Inherits) {
            parents.push(self.qualified()?);
            while self.eat(T::Comma) {
                parents.push(self.qualified()?);
            }
        }
        let mut methods = Vec::new();
        let mut bodies = Vec::new();
        while !self.keyword(K::End) {
            if *self.peek(0) != T::Keyword(K::Function) {
                return Err(self.error("expected 'function' or 'end'"));
            }
            let mut function = self.signature()?;
            if function.params.iter().any(|p| p.default.is_some()) {
                return Err(self.error("an interface method cannot have default values"));
            }
            self.contracts(&mut function, false)?;
            let body = !self.eat(T::Semicolon);
            if body {
                function.body = self.block()?;
                self.end()?;
            }
            methods.push(function);
            bodies.push(body);
        }
        Ok(Interface { name, parents, methods, bodies, line })
    }

    // The parameters are written "as Expr": a macro receives code, not values
    fn macro_definition(&mut self) -> Parsed<Macro> {
        let line = self.line();
        self.advance(); // macro
        let T::MacroName(name) = self.advance() else {
            return Err(self.error("a macro name ends with '!'"));
        };
        self.expect(T::LParen, "'('")?;
        let mut params = Vec::new();
        if !self.eat(T::RParen) {
            loop {
                params.push(self.name()?);
                self.expect(T::Keyword(K::As), "'as'")?;
                if self.name()? != "Expr" {
                    return Err(self.error("macro parameters are 'as Expr'"));
                }
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect(T::RParen, "')'")?;
        }
        let body = self.block()?;
        self.end()?;
        Ok(Macro { name, params, body, line })
    }

    // "extend", "mutating" and "native" are words only where they are expected
    fn word(&self, expected: &str) -> bool {
        matches!(self.peek(0), T::Ident(word) if word == expected)
    }

    // Methods added to an existing type
    fn extension(&mut self) -> Parsed<Extension> {
        let line = self.line();
        self.advance(); // extend
        let target = self.type_name()?;
        let mut methods = Vec::new();
        while !self.keyword(K::End) {
            let mutating = self.word("mutating");
            if mutating {
                self.advance();
            }
            let function = if self.word("native") {
                self.advance();
                self.native_function()?
            } else if *self.peek(0) == T::Keyword(K::Function) {
                self.function()?
            } else {
                return Err(self.error("expected 'function' or 'end'"));
            };
            methods.push(ExtensionMethod { function, mutating });
        }
        Ok(Extension { target, methods, line })
    }

    // Without "as", only a literal tells the type; anything else must write it
    // const NAME [as Type] = value;
    fn constant_declaration(&mut self, public: bool) -> Parsed<Field> {
        self.advance(); // const
        let name = self.name()?;
        let declared = self.optional_type()?;
        self.expect(T::Assign, "'='")?;
        let value = self.expression()?;
        // The type read from the literal ("-5" is looked through)
        let ty = match declared {
            Some(t) => t,
            None => {
                let literal = match &value {
                    Expr::Unary(UnaryOp::Neg | UnaryOp::Plus, inner) => &**inner,
                    other => other,
                };
                let name = match literal {
                    Expr::Int(_) => "Int",
                    Expr::Float(_) => "Float",
                    Expr::Decimal(_) => "Decimal",
                    Expr::Str(_) => "String",
                    Expr::Char(_) => "Char",
                    Expr::Bool(_) => "Bool",
                    _ => return Err(self.error("write the type of this constant")),
                };
                Type { name: name.into(), of: None, nullable: false, items: Vec::new() }
            }
        };
        self.semicolon()?;
        Ok(Field { name, ty, default: Some(value), public, constant: true })
    }

    // Two kinds share the word "enum"; "as" tells them apart
    // "enum Name as Type" lists values; "enum Name" lists cases that carry data
    fn enumeration(&mut self, program: &mut Program) -> Parsed<()> {
        let line = self.line();
        self.advance(); // enum
        let name = self.name()?;
        let generics = self.generic_names()?;
        if !self.keyword(K::As) {
            return self.data_enumeration(program, name, generics, line);
        }
        if !generics.is_empty() {
            return Err(self.error("only an enum whose cases carry data takes 'of'"));
        }
        let base = self.type_name()?;
        let mut members = Vec::new();
        while !self.keyword(K::End) {
            self.expect(T::Keyword(K::Define), "'define' or 'end'")?;
            let member = self.name()?;
            self.expect(T::Keyword(K::As), "'as'")?;
            let value = self.expression()?;
            self.semicolon()?;
            members.push((member, value));
        }
        program.enums.push(Enum { name, base, members, line });
        Ok(())
    }

    // It is an abstract class with a record for each case
    fn data_enumeration(
        &mut self,
        program: &mut Program,
        name: String,
        generics: Vec<String>,
        line: usize,
    ) -> Parsed<()> {
        // No new concept is needed: "define Circle(r as Float)" is a record class named
        // "Shape.Circle" that inherits an abstract class "Shape"
        let mut base = Class {
            generics: generics.clone(), record: true, struct_: false, protected: Vec::new(), open: true, abstract_: true, parent: None,
            cases: Vec::new(), implements: Vec::new(), invariants: Vec::new(), statics: Vec::new(),
            static_methods: Vec::new(), name: name.clone(), fields: Vec::new(), methods: Vec::new(),
            line,
        };
        let mut cases = Vec::new();
        while !self.keyword(K::End) {
            if *self.peek(0) == T::Keyword(K::Function) {
                let function = self.function()?;
                base.methods.push(Method {
                    function, public: true, open: false, overrides: false, abstract_: false,
                });
                continue;
            }
            let line = self.line();
            self.expect(T::Keyword(K::Define), "'define', 'function' or 'end'")?;
            let case = format!("{name}.{}", self.name()?);
            let mut params = Vec::new();
            if self.eat(T::LParen) {
                loop {
                    let name = self.name()?;
                    self.expect(T::Keyword(K::As), "'as'")?;
                    let ty = self.type_name()?;
                    params.push(Param { name, ty, default: None, rest: false });
                    if !self.eat(T::Comma) {
                        break;
                    }
                }
                self.expect(T::RParen, "')'")?;
            }
            self.semicolon()?;
            if base.cases.contains(&case) {
                return Err(self.error("this case is written twice"));
            }
            base.cases.push(case.clone());
            let mut class = record_class(case, params, line);
            class.generics = generics.clone();
            class.parent = Some(name.clone());
            cases.push(class);
        }
        if cases.is_empty() {
            return Err(self.error("an enum needs at least one case"));
        }
        program.classes.push(base);
        program.classes.append(&mut cases);
        Ok(())
    }

    // Reads the words before the name, then class_rest reads the body
    fn class(&mut self) -> Parsed<Class> {
        let line = self.line();
        // "abstract" is a name everywhere else
        let abstract_ = self.word("abstract");
        if abstract_ {
            self.advance();
        }
        // "static class": nothing but statics, and none is ever made
        let static_ = self.keyword(K::Static);
        let open = !static_ && (self.keyword(K::Open) || abstract_);
        self.expect(T::Keyword(K::Class), "'class'")?;
        let name = self.name()?;
        let generics = self.generic_names()?;
        // "class Point(x as Int)": the fields and the constructor in one
        let primary = if *self.peek(0) == T::LParen { Some(self.field_list()?) } else { None };
        let mut class = self.class_rest(name, line)?;
        class.generics = generics;
        class.open = open;
        class.abstract_ = abstract_ || static_;
        if let Some(params) = primary {
            let made = record_class(class.name.clone(), params, line);
            // The parts of "class Point(x as Int)" come before what the body declares
            class.fields.splice(0..0, made.fields);
            class.methods.splice(0..0, made.methods);
        }
        if static_ && (!class.fields.is_empty() || !class.methods.is_empty()
            || class.parent.is_some() || !class.implements.is_empty())
        {
            return Err(self.error("a 'static class' has only static members"));
        }
        Ok(class)
    }

    // The same list is used by primary constructors and anonymous classes
    // "(x as Int, y as Int = 0)"
    fn field_list(&mut self) -> Parsed<Vec<Param>> {
        self.expect(T::LParen, "'('")?;
        let mut params = Vec::new();
        if self.eat(T::RParen) {
            return Ok(params);
        }
        loop {
            let name = self.name()?;
            self.expect(T::Keyword(K::As), "'as'")?;
            let ty = self.type_name()?;
            let default = if self.eat(T::Assign) { Some(self.expression()?) } else { None };
            if default.is_none() && params.iter().any(|p: &Param| p.default.is_some()) {
                return Err(self.error("parameters with defaults must come last"));
            }
            params.push(Param { name, ty, default, rest: false });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RParen, "')'")?;
        Ok(params)
    }

    // The class gets a name with "#", which no program can write; "pos" keeps two on a line apart
    // "new class(n as Int = count) implements Shape ... end": a class written
    // where its one object is made. The values are worked out right there
    fn anonymous(&mut self) -> Parsed<Expr> {
        let line = self.line();
        let name = format!("#anonymous{line}_{}", self.pos);
        self.advance(); // class
        let mut params = if *self.peek(0) == T::LParen { self.field_list()? } else { Vec::new() };
        let mut args = Vec::new();
        for p in &mut params {
            let value = p.default.take()
                .ok_or_else(|| self.error("write the value: (name as Type = value)"))?;
            args.push(Arg { name: None, value });
        }
        let mut class = self.class_rest(name.clone(), line)?;
        if !params.is_empty() {
            let made = record_class(name.clone(), params, line);
            class.fields.splice(0..0, made.fields);
            class.methods.splice(0..0, made.methods);
        }
        self.anonymous.push(class);
        Ok(Expr::New { class: name, args, of: Vec::new() })
    }

    // Shared by named and anonymous classes
    // What follows the name of a class
    fn class_rest(&mut self, name: String, line: usize) -> Parsed<Class> {
        let parent = if self.keyword(K::Inherits) { Some(self.qualified()?) } else { None };
        let mut implements = Vec::new();
        if self.keyword(K::Implements) {
            implements.push(self.qualified()?);
            while self.eat(T::Comma) {
                implements.push(self.qualified()?);
            }
        }
        let mut invariants = Vec::new();
        loop {
            let line = self.line();
            if !self.keyword(K::Invariant) {
                break;
            }
            invariants.push(Contract { requires: false, condition: self.expression()?, line });
        }
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut statics = Vec::new();
        let mut static_methods = Vec::new();
        let mut protected = Vec::new();
        let mut stored = Vec::new(); // Properties that the constructor writes directly
        loop {
            // "protected" members are private ones whose names are also listed
            let mut guarded = false;
            let public = if self.keyword(K::Public) {
                true
            } else if self.keyword(K::Private) {
                false
            } else if self.word("protected") {
                self.advance();
                guarded = true;
                false
            } else {
                break;
            };
            while !self.keyword(K::End) {
                let before = (fields.len(), methods.len(), statics.len(), static_methods.len());
                let found = self.member(
                    public, &mut fields, &mut methods, &mut statics, &mut static_methods,
                    &mut stored, &mut protected,
                )?;
                if guarded && found {
                    let names = fields[before.0..].iter().chain(&statics[before.2..])
                        .map(|f: &Field| f.name.clone());
                    let methods = methods[before.1..].iter().chain(&static_methods[before.3..])
                        .map(|m: &Method| m.function.name.clone());
                    let names: Vec<String> = names.chain(methods).collect();
                    protected.extend(names);
                }
            }
        }
        self.end()?;
        // In the constructor "self.x" is the value itself, not the property
        for method in methods.iter_mut().filter(|m| m.function.name == name) {
            visit::block(&mut Stored { names: &stored }, &mut method.function.body);
        }
        Ok(Class {
            generics: Vec::new(),
            record: false,
            struct_: false,
            protected,
            open: false, abstract_: false, parent, cases: Vec::new(), implements, invariants, statics,
            static_methods, name, fields, methods, line,
        })
    }

    // One line of a "public" / "private" / "protected" part
    // One member of a "public", "private" or "protected" part
    #[allow(clippy::too_many_arguments)]
    fn member(
        &mut self,
        public: bool,
        fields: &mut Vec<Field>,
        methods: &mut Vec<Method>,
        statics: &mut Vec<Field>,
        static_methods: &mut Vec<Method>,
        stored: &mut Vec<String>,
        protected: &mut Vec<String>,
    ) -> Parsed<bool> {
                let shared = self.keyword(K::Static);
                // "unsafe function": this front end has no native memory to guard
                if self.word("unsafe") && *self.peek(1) == T::Keyword(K::Function) {
                    self.advance();
                }
                if *self.peek(0) == T::Keyword(K::Const) {
                    statics.push(self.constant_declaration(public)?);
                    return Ok(true);
                }
                if shared {
                    // "static native function f(...) as T;" has no body
                    if self.word("native") {
                        self.advance();
                        let function = self.native_function()?;
                        static_methods
                            .push(Method { function, public, open: false, overrides: false, abstract_: false });
                        return Ok(true);
                    }
                    if *self.peek(0) == T::Keyword(K::Function) {
                        let function = self.function()?;
                        static_methods
                            .push(Method { function, public, open: false, overrides: false, abstract_: false });
                    } else {
                        self.expect(T::Keyword(K::Var), "'var' or 'function'")?;
                        let name = self.name()?;
                        self.expect(T::Keyword(K::As), "'as'")?;
                        let ty = self.type_name()?;
                        self.expect(T::Assign, "'=' (a static needs a value)")?;
                        let default = Some(self.expression()?);
                        self.semicolon()?;
                        statics.push(Field { name, ty, default, public, constant: false });
                    }
                    return Ok(true);
                }
                if self.word("abstract") && *self.peek(1) == T::Keyword(K::Function) {
                    self.advance();
                    let mut function = self.signature()?;
                    self.contracts(&mut function, false)?;
                    self.semicolon()?;
                    methods.push(Method {
                        function, public, open: true, overrides: false, abstract_: true,
                    });
                    return Ok(true);
                }
                // "open" allows a child to override; "override" says this one does
                let open = self.keyword(K::Open);
                let overrides = !open && self.keyword(K::Override);
                if self.word("property") && matches!(self.peek(1), T::Ident(_)) {
                    self.property(public, open, overrides, fields, methods, stored, protected)?;
                    return Ok(true);
                }
                if *self.peek(0) == T::Keyword(K::Function) {
                    let function = self.function()?;
                    methods.push(Method { function, public, open, overrides, abstract_: false });
                } else if open || overrides {
                    return Err(self.error("expected 'function'"));
                } else if self.keyword(K::Var) {
                    let name = self.name()?;
                    self.expect(T::Keyword(K::As), "'as'")?;
                    let ty = self.type_name()?;
                    let default =
                        if self.eat(T::Assign) { Some(self.expression()?) } else { None };
                    self.semicolon()?;
                    fields.push(Field { name, ty, default, public, constant: false });
                } else {
                    return Err(self.error("expected 'var', 'function' or 'end'"));
                }
        Ok(true)
    }

    // A property is only syntax: methods "get#name" and "set#name", and a hidden
    // field "name#" when a value has to be kept
    // property area as Float  get ... end  set ... end  end
    // property name as String = "" [private set | protected set | init];
    // Outside it looks like a field; it is the methods "get#area" and "set#area"
    #[allow(clippy::too_many_arguments)]
    fn property(
        &mut self,
        public: bool,
        open: bool,
        overrides: bool,
        fields: &mut Vec<Field>,
        methods: &mut Vec<Method>,
        stored: &mut Vec<String>,
        protected: &mut Vec<String>,
    ) -> Parsed<()> {
        self.advance(); // property
        let line = self.line();
        let name = self.name()?;
        self.expect(T::Keyword(K::As), "'as'")?;
        let ty = self.type_name()?;
        let default = if self.eat(T::Assign) { Some(self.expression()?) } else { None };
        let hidden = format!("{name}#");
        let own = Expr::Field(Box::new(Expr::SelfRef), hidden.clone());
        let void = Type { name: "Void".into(), of: None, nullable: false, items: Vec::new() };
        // Builds the empty function for "get" or "set"
        let accessor = |kind: &str, body: Vec<Stmt>, contracts: Vec<Contract>| {
            let params = match kind {
                "set" => vec![Param { name: "value".into(), ty: ty.clone(), default: None, rest: false }],
                _ => Vec::new(),
            };
            let returns = if kind == "set" { void.clone() } else { ty.clone() };
            Function {
                name: format!("{kind}#{name}"), params, returns, contracts, body, line,
                native: false, generics: Vec::new(), throws: false, errors: Vec::new(), bounds: Vec::new(),
            }
        };
        let method = |function, public| Method {
            function, public, open, overrides, abstract_: false,
        };
        let get = vec![Stmt { line, kind: StmtKind::Return(Some(own.clone())) }];
        let set = vec![Stmt { line, kind: StmtKind::Assign {
            target: own.clone(), op: AssignOp::Set, value: Expr::Name("value".into()),
        } }];
        // "init": only the constructor gives it its value
        let init = self.word("init") && *self.peek(1) == T::Semicolon;
        let narrowed = if *self.peek(0) == T::Keyword(K::Private) {
            Some(false)
        } else if self.word("protected") {
            Some(true)
        } else {
            None
        };
        if init || narrowed.is_some() || *self.peek(0) == T::Semicolon {
            if init {
                self.advance();
            }
            if narrowed.is_some() {
                self.advance();
                if !self.word("set") {
                    return Err(self.error("expected 'set'"));
                }
                self.advance();
            }
            self.semicolon()?;
            methods.push(method(accessor("get", get, Vec::new()), public));
            if !init {
                let mut setter = method(accessor("set", set, Vec::new()), public && narrowed.is_none());
                if narrowed.is_some() {
                    setter.open = false;
                }
                if narrowed == Some(true) {
                    protected.push(setter.function.name.clone());
                }
                methods.push(setter);
            }
            fields.push(Field { name: hidden, ty, default, public: false, constant: false });
            stored.push(name);
            return Ok(());
        }
        // With written bodies, a value is kept only if "field" is used or there is an initial one
        let mut uses_field = false;
        let mut written = 0;
        while !self.keyword(K::End) {
            let kind = match self.peek(0) {
                T::Ident(word) if word == "get" || word == "set" => word.clone(),
                _ => return Err(self.error("expected 'get', 'set' or 'end'")),
            };
            self.advance();
            let mut function = accessor(&kind, Vec::new(), Vec::new());
            self.contracts(&mut function, true)?;
            function.body = self.block()?;
            self.end()?;
            let mut field = FieldWord { own: &own, used: false };
            visit::block(&mut field, &mut function.body);
            uses_field |= field.used;
            methods.push(method(function, public));
            written += 1;
        }
        if written == 0 {
            return Err(self.error("a property needs 'get' or 'set'"));
        }
        if uses_field || default.is_some() {
            fields.push(Field { name: hidden, ty, default, public: false, constant: false });
        }
        Ok(())
    }

    // Bounds are put aside in self.bounds; only "signature" picks them up
    // "record Point(x as Int, y as Int);", or with invariants and methods
    // before an "end". It is a class whose fields are set only when it is made.
    // The names after "of" in "class Box of T" or "function f of (K, V)"
    fn generic_names(&mut self) -> Parsed<Vec<String>> {
        let mut names = Vec::new();
        if self.keyword(K::Of) {
            if self.eat(T::LParen) {
                names.push(self.bounded_name()?);
                while self.eat(T::Comma) {
                    names.push(self.bounded_name()?);
                }
                self.expect(T::RParen, "')'")?;
            } else {
                names.push(self.bounded_name()?);
            }
        }
        Ok(names)
    }

    // "T" or "T as Comparable"
    fn bounded_name(&mut self) -> Parsed<String> {
        let name = self.name()?;
        if self.eat(T::Keyword(K::As)) {
            let bound = self.qualified()?;
            self.bounds.push((name.clone(), bound));
        }
        Ok(name)
    }

    // record_class (at the end of the file) makes the fields and the constructor
    fn record(&mut self) -> Parsed<Class> {
        let line = self.line();
        self.advance(); // record
        let name = self.name()?;
        let generics = self.generic_names()?;
        self.expect(T::LParen, "'('")?;
        let mut params = Vec::new();
        loop {
            let name = self.name()?;
            self.expect(T::Keyword(K::As), "'as'")?;
            let ty = self.type_name()?;
            let default = if self.eat(T::Assign) { Some(self.expression()?) } else { None };
            if default.is_none() && params.iter().any(|p: &Param| p.default.is_some()) {
                return Err(self.error("parameters with defaults must come last"));
            }
            params.push(Param { name, ty, default, rest: false });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RParen, "')'")?;
        let mut implements = Vec::new();
        if self.keyword(K::Implements) {
            implements.push(self.qualified()?);
            while self.eat(T::Comma) {
                implements.push(self.qualified()?);
            }
        }
        let Class { fields, mut methods, .. } = record_class(name.clone(), params, line);
        let mut invariants = Vec::new();
        if !self.eat(T::Semicolon) {
            loop {
                let line = self.line();
                if !self.keyword(K::Invariant) {
                    break;
                }
                invariants.push(Contract { requires: false, condition: self.expression()?, line });
            }
            while !self.keyword(K::End) {
                if *self.peek(0) != T::Keyword(K::Function) {
                    return Err(self.error("expected 'function' or 'end'"));
                }
                let function = self.function()?;
                methods.push(Method { function, public: true, open: false, overrides: false, abstract_: false });
            }
        }
        Ok(Class {
            generics, record: true, struct_: false, protected: Vec::new(), open: false, abstract_: false, parent: None, cases: Vec::new(), implements, invariants,
            statics: Vec::new(), static_methods: Vec::new(), name, fields, methods, line,
        })
    }

    // A test is a function that may throw; its name is the text
    // test "adding works" ... end
    fn test_block(&mut self) -> Parsed<Function> {
        let line = self.line();
        self.advance(); // test
        let T::Str(name) = self.peek(0).clone() else {
            return Err(self.error("expected the test's name in quotes"));
        };
        self.advance();
        let body = self.block()?;
        self.end()?;
        let returns = Type { name: "Void".into(), of: None, nullable: false, items: Vec::new() };
        Ok(Function {
            name, params: Vec::new(), returns, contracts: Vec::new(), body, line, native: false,
            generics: Vec::new(), throws: true, errors: Vec::new(), bounds: Vec::new(),
        })
    }

    fn native_function(&mut self) -> Parsed<Function> {
        if *self.peek(0) != T::Keyword(K::Function) {
            return Err(self.error("expected 'function'"));
        }
        let mut function = self.signature()?;
        function.native = true;
        self.semicolon()?;
        Ok(function)
    }

    fn function(&mut self) -> Parsed<Function> {
        let mut function = self.signature()?;
        self.contracts(&mut function, true)?;
        function.body = self.block()?;
        self.end()?;
        Ok(function)
    }

    fn contracts(&mut self, function: &mut Function, has_body: bool) -> Parsed<()> {
        loop {
            let line = self.line();
            let requires = if self.keyword(K::Requires) {
                true
            } else if self.keyword(K::Ensures) {
                false
            } else {
                return Ok(());
            };
            function.contracts.push(Contract { requires, condition: self.expression()?, line });
            // A clause may end with ";". Where there is no body, the last
            // ";" is the one that ends the signature
            let more = matches!(self.peek(1), T::Keyword(K::Requires | K::Ensures));
            if has_body || more {
                self.eat(T::Semicolon);
            }
        }
    }

    // The one place where the end of a line matters
    // "throws" or "throws A, B". A newline means nothing elsewhere, but here the
    // names must be on the line of "throws": the body may start with a name too.
    fn throws_clause(&mut self) -> Parsed<(bool, Vec<String>)> {
        let line = self.line();
        let mut errors = Vec::new();
        if !self.keyword(K::Throws) {
            return Ok((false, errors));
        }
        // "throws total += 1;" starts the body; "throws StockError" names an error
        let starts_body = matches!(
            self.peek(1),
            T::Dot | T::QuestionDot | T::LParen | T::LBracket | T::Assign | T::PlusAssign
                | T::MinusAssign | T::StarAssign | T::SlashAssign | T::PercentAssign
                | T::PipeAssign | T::CaretAssign | T::AmpAssign | T::ShlAssign | T::ShrAssign
                | T::PowerAssign
        );
        if matches!(self.peek(0), T::Ident(_)) && self.line() == line && !starts_body {
            errors.push(self.qualified()?);
            while self.eat(T::Comma) {
                errors.push(self.qualified()?);
            }
        }
        Ok((true, errors))
    }

    // Everything up to the body; used by functions, methods, interfaces and local functions
    // "function name(a as T, ...) as R"
    fn signature(&mut self) -> Parsed<Function> {
        let line = self.line();
        self.advance(); // function
        let name = self.name()?;
        self.bounds.clear();
        let generics = self.generic_names()?;
        let bounds = std::mem::take(&mut self.bounds);
        self.expect(T::LParen, "'('")?;
        let mut params: Vec<Param> = Vec::new();
        if !self.eat(T::RParen) {
            loop {
                // "params x as Array of Int", for the last parameter
                let rest = matches!(self.peek(0), T::Ident(word) if word == "params")
                    && matches!(self.peek(1), T::Ident(_));
                if rest {
                    self.advance();
                }
                if params.iter().any(|p| p.rest) {
                    return Err(self.error("'params' is the last parameter"));
                }
                let name = self.name()?;
                // Without "as" the type is what each call gives
                let ty = match self.eat(T::Keyword(K::As)) {
                    true => self.type_name()?,
                    false => Type { name: String::new(), of: None, nullable: false, items: Vec::new() },
                };
                let default = if self.eat(T::Assign) { Some(self.expression()?) } else { None };
                if ty.name.is_empty() && (default.is_some() || rest) {
                    return Err(self.error("a parameter with no type takes no default and is not 'params'"));
                }
                // So that a call can leave out the last ones only
                if default.is_none() && params.iter().any(|p| p.default.is_some()) {
                    return Err(self.error("parameters with defaults must come last"));
                }
                if rest && (ty.name != "Array" || default.is_some()) {
                    return Err(self.error("'params' is for an 'Array of ...', with no default"));
                }
                params.push(Param { name, ty, default, rest });
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect(T::RParen, "')'")?;
        }
        // Without "as" it gives nothing back
        let returns = match self.optional_type()? {
            Some(returns) => returns,
            // With parameters of no type, what it returns is found too
            None if params.iter().any(|p| p.ty.name.is_empty()) => {
                Type { name: String::new(), of: None, nullable: false, items: Vec::new() }
            }
            None => Type { name: "Void".into(), of: None, nullable: false, items: Vec::new() },
        };
        let (throws, errors) = self.throws_clause()?;
        Ok(Function {
            name, params, returns, contracts: Vec::new(), body: Vec::new(), line, native: false, generics, throws, errors, bounds,
        })
    }

    // ---------- helpers ----------
    fn line(&self) -> usize {
        self.tokens[self.pos].line
    }

    // Past the end it keeps giving Eof, so no caller checks the length
    fn peek(&self, offset: usize) -> &T {
        let index = (self.pos + offset).min(self.tokens.len() - 1);
        &self.tokens[index].kind
    }

    fn advance(&mut self) -> T {
        let kind = self.peek(0).clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        kind
    }

    // Errors point at the next token, the one that did not fit
    fn error(&self, message: impl Into<String>) -> ParseError {
        let token = &self.tokens[self.pos];
        let at_end = token.kind == T::Eof;
        let mut message = message.into();
        if let (Some(line), true) = (self.split_else_if, message.contains("'end'")) {
            message.push_str(&format!(
                " (note: the 'if' on line {}, after 'else', has its own 'end'; for one chain write 'else if' on one line)",
                line % crate::loader::STRIDE
            ));
        }
        ParseError { message, line: token.line, column: token.column, at_end }
    }

    fn eat(&mut self, kind: T) -> bool {
        let found = *self.peek(0) == kind;
        if found {
            self.advance();
        }
        found
    }

    fn keyword(&mut self, k: K) -> bool {
        self.eat(T::Keyword(k))
    }

    fn expect(&mut self, kind: T, what: &str) -> Parsed<()> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.error(format!("expected {what}")))
        }
    }

    // A reserved word gets its own message: "expected a name" would not say why
    fn name(&mut self) -> Parsed<String> {
        match self.peek(0).clone() {
            T::Ident(text) => {
                self.advance();
                Ok(text)
            }
            word @ T::Keyword(_) => {
                let word = word.describe().replace("Keyword ", "");
                Err(self.error(&format!("'{word}' is a reserved word: choose another name")))
            }
            _ => Err(self.error("expected a name")),
        }
    }

    // Stops at a closing word and leaves it for the caller, who knows which to expect
    // ---------- statements ----------
    fn block(&mut self) -> Parsed<Vec<Stmt>> {
        let mut body = Vec::new();
        while !matches!(
            self.peek(0),
            T::Eof | T::Keyword(K::End) | T::Keyword(K::Else) | T::Keyword(K::Catch)
                | T::Keyword(K::Case)
        ) {
            body.push(self.statement()?);
        }
        Ok(body)
    }

    fn end(&mut self) -> Parsed<()> {
        self.expect(T::Keyword(K::End), "'end'")
    }

    fn semicolon(&mut self) -> Parsed<()> {
        self.expect(T::Semicolon, "';'")
    }

    // Later passes walk the tree by recursion, so its depth has a limit
    fn deeper(&mut self) -> Parsed<()> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(self.error("this is nested too deeply; split it into smaller parts"));
        }
        Ok(())
    }

    // Adds the line number and counts the depth
    fn statement(&mut self) -> Parsed<Stmt> {
        let line = self.line();
        let before = self.depth;
        self.deeper()?;
        let kind = self.statement_kind()?;
        self.depth = before;
        Ok(Stmt { line, kind })
    }

    // "own name" is stored only if it calls itself, so other closures stay cheap
    // A function inside a function is a variable that holds it
    fn local_function(&mut self) -> Parsed<StmtKind> {
        let line = self.line();
        let start = self.pos;
        let mut f = self.signature()?;
        self.contracts(&mut f, true)?;
        if !f.generics.is_empty() || !f.contracts.is_empty() || f.throws
            || f.params.iter().any(|p| p.default.is_some() || p.rest)
        {
            return Err(self.error(
                "a local function takes no 'of', 'requires', 'throws', default or 'params'",
            ));
        }
        let body = self.block()?;
        self.end()?;
        // Does the name come up again after "function name"?
        let calls_itself = self.tokens[start + 2..self.pos].iter()
            .any(|t| matches!(&t.kind, T::Ident(word) if *word == f.name));
        let name = f.name.clone();
        let lambda = Lambda {
            params: f.params, returns: Some(f.returns), arrow: None, body, line,
            name: calls_itself.then(|| name.clone()),
        };
        Ok(StmtKind::Var { name, ty: None, value: Some(Expr::Lambda(Box::new(lambda))) })
    }

    // The first token chooses; whatever starts with no special word is an assignment or a call
    fn statement_kind(&mut self) -> Parsed<StmtKind> {
        match self.peek(0).clone() {
            T::Keyword(K::Function) if matches!(self.peek(1), T::Ident(_)) => self.local_function(),
            T::Keyword(K::Var) => self.var_statement(),
            T::Keyword(K::Const) => self.const_statement(),
            T::Keyword(K::If) => self.if_statement(),
            T::Keyword(K::While) => self.while_statement(),
            T::Keyword(K::For) => self.for_statement(),
            T::Keyword(K::Try) => self.try_statement(),
            T::Keyword(K::Match) if self.match_has_blocks() => self.match_statement(),
            T::Keyword(K::Assert) => {
                self.advance();
                let value = self.expression()?;
                self.semicolon()?;
                Ok(StmtKind::Assert(value))
            }
            T::Keyword(K::Throw) => {
                self.advance();
                let value = self.expression()?;
                self.semicolon()?;
                Ok(StmtKind::Throw(value))
            }
            T::Keyword(K::Return) => {
                self.advance();
                let value = if *self.peek(0) == T::Semicolon {
                    None
                } else {
                    Some(self.expression()?)
                };
                self.semicolon()?;
                Ok(StmtKind::Return(value))
            }
            T::Keyword(K::Break) => {
                self.advance();
                self.semicolon()?;
                Ok(StmtKind::Break)
            }
            T::Keyword(K::Continue) => {
                self.advance();
                self.semicolon()?;
                Ok(StmtKind::Continue)
            }
            // "echo! x;": a macro call needs no brackets and ends at ";"
            T::MacroName(name) => {
                self.advance();
                let args = self.arguments(T::Semicolon)?;
                Ok(StmtKind::MacroCall { name, args })
            }
            // self.(a, b) = (x, y);
            T::Keyword(K::SelfKw) if *self.peek(1) == T::Dot && *self.peek(2) == T::LParen => {
                self.group_assign()
            }
            // "defer" is a name everywhere else, so what follows decides
            T::Ident(name) if name == "defer" && matches!(
                self.peek(1),
                T::Ident(_) | T::MacroName(_) | T::Keyword(K::SelfKw | K::Super)
            ) => {
                self.advance();
                let deferred = self.statement()?;
                if !matches!(
                    deferred.kind,
                    StmtKind::Assign { .. } | StmtKind::Expr(_) | StmtKind::MacroCall { .. }
                        | StmtKind::GroupAssign { .. }
                ) {
                    return Err(self.error("'defer' takes a call or an assignment"));
                }
                Ok(StmtKind::Defer(Box::new(deferred)))
            }
            _ => self.assign_or_expression(),
        }
    }

    // The result type is kept in "of" and the parameters in "items"
    // "function(Int, String) as Bool", the type of a function value
    fn function_type(&mut self) -> Parsed<Type> {
        self.advance(); // function
        let nullable = self.eat(T::Question);
        self.expect(T::LParen, "'('")?;
        let mut items = Vec::new();
        if !self.eat(T::RParen) {
            items.push(self.type_name()?);
            while self.eat(T::Comma) {
                items.push(self.type_name()?);
            }
            self.expect(T::RParen, "')'")?;
        }
        self.expect(T::Keyword(K::As), "'as'")?;
        let of = Some(Box::new(self.type_name()?));
        Ok(Type { name: "function".into(), of, nullable, items })
    }

    // "=> expr" or statements and "end"
    fn lambda(&mut self) -> Parsed<Expr> {
        let line = self.line();
        self.advance(); // function
        self.expect(T::LParen, "'('")?;
        let mut params = Vec::new();
        if !self.eat(T::RParen) {
            loop {
                let name = self.name()?;
                // Without "as", the type is what the place that takes it says
                let ty = match self.eat(T::Keyword(K::As)) {
                    true => self.type_name()?,
                    false => Type { name: String::new(), of: None, nullable: false, items: Vec::new() },
                };
                params.push(Param { name, ty, default: None, rest: false });
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect(T::RParen, "')'")?;
        }
        let mut returns = self.optional_type()?;
        let (arrow, body) = if self.eat(T::FatArrow) {
            (Some(self.expression()?), Vec::new())
        } else {
            // A body with no "as" gives nothing back
            returns.get_or_insert_with(|| Type { name: "Void".into(), of: None, nullable: false, items: Vec::new() });
            let body = self.block()?;
            self.end()?;
            (None, body)
        };
        Ok(Expr::Lambda(Box::new(Lambda { params, returns, arrow, body, line, name: None })))
    }

    // The call is wrapped in a lambda so it runs later, inside the task
    // "spawn f(x)" or "spawn object.method(x)": the call, to run as a task
    fn spawn(&mut self) -> Parsed<Expr> {
        let line = self.line();
        self.advance(); // spawn
        let call = self.expression()?;
        if !matches!(call, Expr::Call(..)) {
            return Err(self.error("'spawn' starts a call: spawn work(x)"));
        }
        let lambda = Lambda {
            params: Vec::new(), returns: None, arrow: Some(call), body: Vec::new(), line, name: None,
        };
        Ok(Expr::Spawn(Box::new(Expr::Lambda(Box::new(lambda)))))
    }

    // "Item", or "o.Item" from "import shop.Order as o;"
    fn qualified(&mut self) -> Parsed<String> {
        let mut name = self.name()?;
        while self.eat(T::Dot) {
            name = format!("{name}.{}", self.name()?);
        }
        Ok(name)
    }

    // "of Int" or "of (String, Int)", if it is there
    fn type_arguments(&mut self) -> Parsed<Vec<Type>> {
        let mut of = Vec::new();
        if self.keyword(K::Of) {
            if self.eat(T::LParen) {
                of.push(self.type_name()?);
                while self.eat(T::Comma) {
                    of.push(self.type_name()?);
                }
                self.expect(T::RParen, "')'")?;
            } else {
                of.push(self.type_name()?);
            }
        }
        Ok(of)
    }

    pub fn type_name(&mut self) -> Parsed<Type> {
        let before = self.depth;
        self.deeper()?;
        let found = self.type_written()?;
        self.depth = before;
        Ok(found)
    }

    fn type_written(&mut self) -> Parsed<Type> {
        if *self.peek(0) == T::Keyword(K::Function) {
            return self.function_type();
        }
        let name = self.qualified()?;
        // "Array? of Int" may be null itself, "Array of Int?" holds nulls
        let nullable = self.eat(T::Question);
        let mut items = Vec::new();
        let of = if !self.keyword(K::Of) {
            None
        } else if self.eat(T::LParen) {
            items.push(self.type_name()?);
            while self.eat(T::Comma) {
                items.push(self.type_name()?);
            }
            self.expect(T::RParen, "')'")?;
            None
        } else {
            Some(Box::new(self.type_name()?))
        };
        Ok(Type { name, of, nullable, items })
    }

    fn optional_type(&mut self) -> Parsed<Option<Type>> {
        if self.keyword(K::As) {
            Ok(Some(self.type_name()?))
        } else {
            Ok(None)
        }
    }

    // "var x as T = v;", "var x = v;", "var x as T;" and "var (a, b) = t;"
    fn var_statement(&mut self) -> Parsed<StmtKind> {
        self.advance();
        if self.eat(T::LParen) {
            return self.unpack();
        }
        let name = self.name()?;
        let ty = self.optional_type()?;
        let value = match &ty {
            _ if !self.eat(T::Assign) => None,
            // "var p as Point = new(1, 2);": the class is written once
            Some(ty) if *self.peek(0) == T::Keyword(K::New) && *self.peek(1) == T::LParen => {
                self.advance();
                self.advance();
                let args = self.arguments(T::RParen)?;
                let of = ty.of.iter().map(|t| (**t).clone()).chain(ty.items.clone()).collect();
                Some(Expr::New { class: ty.name.clone(), args, of })
            }
            _ => Some(self.expression()?),
        };
        self.semicolon()?;
        Ok(StmtKind::Var { name, ty, value })
    }

    // At least one "catch"; they are tried in the written order
    // try ... catch e as Error ... end
    fn try_statement(&mut self) -> Parsed<StmtKind> {
        self.advance(); // try
        let body = self.block()?;
        let mut catches = Vec::new();
        loop {
            let line = self.line();
            if !self.keyword(K::Catch) {
                break;
            }
            let name = self.name()?;
            self.expect(T::Keyword(K::As), "'as'")?;
            let ty = self.type_name()?;
            catches.push(Catch { name, ty, body: self.block()?, line });
        }
        if catches.is_empty() {
            return Err(self.error("'try' needs a 'catch'"));
        }
        self.end()?;
        Ok(StmtKind::Try { body, catches })
    }

    // var (name, age) = person;
    fn unpack(&mut self) -> Parsed<StmtKind> {
        let mut names = vec![self.name()?];
        while self.eat(T::Comma) {
            names.push(self.name()?);
        }
        self.expect(T::RParen, "')'")?;
        self.expect(T::Assign, "'='")?;
        let value = self.expression()?;
        self.semicolon()?;
        Ok(StmtKind::Unpack { names, value })
    }

    fn const_statement(&mut self) -> Parsed<StmtKind> {
        self.advance();
        let name = self.name()?;
        let ty = self.optional_type()?;
        self.expect(T::Assign, "'='")?;
        let value = self.expression()?;
        self.semicolon()?;
        Ok(StmtKind::Const { name, ty, value })
    }

    // An "else if" chain is one statement with a list of branches
    fn if_statement(&mut self) -> Parsed<StmtKind> {
        self.advance();
        let mut branches = Vec::new();
        let mut otherwise = Vec::new();
        loop {
            let condition = self.expression()?;
            self.expect(T::Keyword(K::Then), "'then'")?;
            branches.push((condition, self.block()?));
            if !self.keyword(K::Else) {
                break;
            }
            // "else if" on ONE line continues the chain and shares one "end".
            // An "if" on a line of its own is an ordinary "if" inside the
            // "else" block, and has its own "end". The layout says which
            let else_line = self.tokens[self.pos - 1].line;
            let same_line = self.line() == else_line;
            if *self.peek(0) == T::Keyword(K::If) && !same_line {
                self.split_else_if = Some(self.line());
            }
            if !(same_line && self.keyword(K::If)) {
                otherwise = self.block()?;
                break;
            }
        }
        self.end()?;
        Ok(StmtKind::If { branches, otherwise })
    }

    fn while_statement(&mut self) -> Parsed<StmtKind> {
        self.advance();
        let condition = self.expression()?;
        self.expect(T::Keyword(K::Do), "'do'")?;
        let body = self.block()?;
        self.end()?;
        Ok(StmtKind::While { condition, body })
    }

    // Three loops share "for": over a range, over items, and over the pairs of a map
    fn for_statement(&mut self) -> Parsed<StmtKind> {
        self.advance();
        let name = self.name()?;
        let value = if self.eat(T::Comma) { Some(self.name()?) } else { None };
        self.expect(T::Keyword(K::In), "'in'")?;
        let from = self.expression()?;
        if let Some(value) = value {
            return self.for_pairs(name, value, from);
        }
        // Without ".." it is a loop over the elements of an array
        if self.keyword(K::Do) {
            let body = self.block()?;
            self.end()?;
            return Ok(StmtKind::ForEach { name, items: from, body });
        }
        let inclusive = if self.eat(T::DotDot) {
            true
        } else if self.eat(T::DotDotLess) {
            false
        } else {
            return Err(self.error("expected '..', '..<' or 'do'"));
        };
        let to = self.expression()?;
        let step = self.step()?;
        self.expect(T::Keyword(K::Do), "'do'")?;
        let body = self.block()?;
        self.end()?;
        Ok(StmtKind::For { name, from, to, step, inclusive, body })
    }

    // "step n" after a range; "step" is a word only here
    fn step(&mut self) -> Parsed<Option<Expr>> {
        if !self.word("step") {
            return Ok(None);
        }
        self.advance();
        Ok(Some(self.expression()?))
    }

    // An item of "[...]": a value, "..a", or a range "1..5" that puts in all of its items
    fn element(&mut self) -> Parsed<Expr> {
        let spread = *self.peek(0) == T::DotDot;
        let item = self.item()?;
        let inclusive = *self.peek(0) == T::DotDot;
        if spread || !(self.eat(T::DotDot) || self.eat(T::DotDotLess)) {
            return Ok(item);
        }
        let to = self.expression()?;
        let step = self.step()?.map(Box::new);
        let range = Expr::Range(Box::new(item), Box::new(to), step, inclusive);
        Ok(Expr::Call(Box::new(Expr::Name(SPREAD.into())), vec![Arg { name: None, value: range }]))
    }

    // "for key, value in map": the pairs as they are when the loop starts. It is
    // written with the statements the language has; no program can write "#"
    fn for_pairs(&mut self, key: String, value: String, map: Expr) -> Parsed<StmtKind> {
        let line = self.line();
        self.expect(T::Keyword(K::Do), "'do'")?;
        let mut body = self.block()?;
        self.end()?;
        // Names with the line and token position, so nested loops differ
        let hidden = |what: &str| format!("#{what}{line}_{}", self.pos);
        let (held, keys, values, place) =
            (hidden("map"), hidden("keys"), hidden("values"), hidden("at"));
        let var = |name: &str, value: Expr| Stmt {
            line,
            kind: StmtKind::Var { name: name.into(), ty: None, value: Some(value) },
        };
        let named = |name: &str| Box::new(Expr::Name(name.into()));
        let items = |method: &str| {
            Expr::Call(Box::new(Expr::Field(named(&held), method.into())), Vec::new())
        };
        let at = |list: &str| Expr::Index(named(list), named(&place));
        body.splice(0..0, [var(&key, at(&keys)), var(&value, at(&values))]);
        let count = Expr::Field(named(&keys), "length".into());
        let turns = StmtKind::For {
            name: place.clone(), from: Expr::Int(0), to: count, step: None, inclusive: false, body,
        };
        let all = vec![
            var(&held, map),
            var(&keys, items("keys")),
            var(&values, items("values")),
            Stmt { line, kind: turns },
        ];
        Ok(StmtKind::If { branches: vec![(Expr::Bool(true), all)], otherwise: Vec::new() })
    }

    // self.(a, b) = (x, y);
    fn group_assign(&mut self) -> Parsed<StmtKind> {
        self.advance(); // self
        self.advance(); // .
        self.advance(); // (
        let mut fields = vec![self.name()?];
        while self.eat(T::Comma) {
            fields.push(self.name()?);
        }
        self.expect(T::RParen, "')'")?;
        self.expect(T::Assign, "'='")?;
        self.expect(T::LParen, "'('")?;
        let mut values = vec![self.expression()?];
        while self.eat(T::Comma) {
            values.push(self.expression()?);
        }
        self.expect(T::RParen, "')'")?;
        if fields.len() != values.len() {
            return Err(self.error("group assignment: the two sides differ in count"));
        }
        self.semicolon()?;
        Ok(StmtKind::GroupAssign { fields, values })
    }

    // Which of the two it is shows only after reading the first expression: an "="
    // may follow it
    fn assign_or_expression(&mut self) -> Parsed<StmtKind> {
        let target = self.expression()?;
        let op = match self.peek(0) {
            T::Assign => AssignOp::Set,
            T::PlusAssign => AssignOp::Add,
            T::MinusAssign => AssignOp::Sub,
            T::StarAssign => AssignOp::Mul,
            T::SlashAssign => AssignOp::Div,
            T::PercentAssign => AssignOp::Rem,
            T::PipeAssign => AssignOp::BitOr,
            T::CaretAssign => AssignOp::BitXor,
            T::AmpAssign => AssignOp::BitAnd,
            T::ShlAssign => AssignOp::Shl,
            T::ShrAssign => AssignOp::Shr,
            T::PowerAssign => AssignOp::Pow,
            _ => {
                self.semicolon()?;
                return Ok(StmtKind::Expr(target));
            }
        };
        // Rewritten as "if a != null then a.x = v; end"
        // "a?.x = v": only when "a" is there
        if let Expr::Safe(object, body) = &target {
            if let (Expr::Name(_), Expr::Field(it, name)) = (&**object, &**body) {
                if **it == Expr::It {
                    let line = self.line();
                    let target = Expr::Field(object.clone(), name.clone());
                    let there = binary((**object).clone(), BinaryOp::NotEq, Expr::Null);
                    self.advance();
                    let value = self.expression()?;
                    self.semicolon()?;
                    let kind = StmtKind::Assign { target, op, value };
                    let branches = vec![(there, vec![Stmt { line, kind }])];
                    return Ok(StmtKind::If { branches, otherwise: Vec::new() });
                }
            }
            return Err(self.error("'?.' on the left needs a variable: variable?.field = value"));
        }
        if !matches!(target, Expr::Name(_) | Expr::Field(..) | Expr::Index(..)) {
            return Err(self.error("cannot assign to this expression"));
        }
        self.advance();
        let value = self.expression()?;
        self.semicolon()?;
        Ok(StmtKind::Assign { target, op, value })
    }

    // The weakest operator is read first and calls the next stronger one for each
    // side, so stronger operators end up lower in the tree (they are done first)
    // ---------- expressions, lowest precedence first ----------
    pub fn expression(&mut self) -> Parsed<Expr> {
        let before = self.depth;
        self.deeper()?;
        let mut left = self.one_of()?;
        // "a |> f(b)" is "f(a, b)", and "a |> f" is "f(a)"
        while self.eat(T::PipeTo) {
            self.deeper()?;
            let value = Arg { name: None, value: left };
            left = match self.one_of()? {
                Expr::Call(callee, mut args) => {
                    args.insert(0, value);
                    Expr::Call(callee, args)
                }
                target @ (Expr::Name(_) | Expr::Field(..) | Expr::Lambda(_)) => {
                    Expr::Call(Box::new(target), vec![value])
                }
                _ => return Err(self.error("after '|>' comes a function: x |> name, or x |> name(more)")),
            };
        }
        self.depth = before;
        Ok(left)
    }

    // The pattern of every left-to-right level: one side, then "while our operator follows"
    fn one_of(&mut self) -> Parsed<Expr> {
        let before = self.depth;
        self.deeper()?;
        let mut left = self.and_expression()?;
        while self.keyword(K::Or) {
            self.deeper()?;
            left = binary(left, BinaryOp::Or, self.and_expression()?);
        }
        self.depth = before;
        Ok(left)
    }

    fn and_expression(&mut self) -> Parsed<Expr> {
        let mut left = self.not_expression()?;
        while self.keyword(K::And) {
            self.deeper()?;
            left = binary(left, BinaryOp::And, self.not_expression()?);
        }
        Ok(left)
    }

    fn not_expression(&mut self) -> Parsed<Expr> {
        if self.keyword(K::Not) {
            Ok(Expr::Unary(UnaryOp::Not, Box::new(self.comparison()?)))
        } else {
            self.comparison()
        }
    }

    fn comparison(&mut self) -> Parsed<Expr> {
        let left = self.coalesce()?;
        if self.keyword(K::Is) {
            return Ok(Expr::Is(Box::new(left), self.type_name()?));
        }
        let op = match self.peek(0) {
            T::Eq => BinaryOp::Eq,
            T::NotEq => BinaryOp::NotEq,
            T::Less => BinaryOp::Less,
            T::LessEq => BinaryOp::LessEq,
            T::Greater => BinaryOp::Greater,
            T::GreaterEq => BinaryOp::GreaterEq,
            _ => return Ok(left),
        };
        self.advance();
        Ok(binary(left, op, self.coalesce()?)) // No chaining: a < b < c is an error
    }

    // "a ?? b ?? c" reads from the right: a ?? (b ?? c)
    fn coalesce(&mut self) -> Parsed<Expr> {
        let left = self.bit_or()?;
        if self.eat(T::Coalesce) {
            self.deeper()?;
            return Ok(Expr::Coalesce(Box::new(left), Box::new(self.coalesce()?)));
        }
        Ok(left)
    }

    // Bit operators bind tighter than comparisons: "x & 1 == 0" means "(x & 1) == 0"
    fn bit_or(&mut self) -> Parsed<Expr> {
        let mut left = self.bit_xor()?;
        while self.eat(T::Pipe) {
            self.deeper()?;
            left = binary(left, BinaryOp::BitOr, self.bit_xor()?);
        }
        Ok(left)
    }

    fn bit_xor(&mut self) -> Parsed<Expr> {
        let mut left = self.bit_and()?;
        while self.eat(T::Caret) {
            self.deeper()?;
            left = binary(left, BinaryOp::BitXor, self.bit_and()?);
        }
        Ok(left)
    }

    fn bit_and(&mut self) -> Parsed<Expr> {
        let mut left = self.shift()?;
        while self.eat(T::Amp) {
            self.deeper()?;
            left = binary(left, BinaryOp::BitAnd, self.shift()?);
        }
        Ok(left)
    }

    fn shift(&mut self) -> Parsed<Expr> {
        let mut left = self.sum()?;
        loop {
            let op = match self.peek(0) {
                T::Shl => BinaryOp::Shl,
                T::Shr => BinaryOp::Shr,
                _ => return Ok(left),
            };
            self.advance();
            self.deeper()?;
            left = binary(left, op, self.sum()?);
        }
    }

    fn sum(&mut self) -> Parsed<Expr> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek(0) {
                T::Plus => BinaryOp::Add,
                T::Minus => BinaryOp::Sub,
                _ => return Ok(left),
            };
            self.advance();
            self.deeper()?;
            left = binary(left, op, self.term()?);
        }
    }

    fn term(&mut self) -> Parsed<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek(0) {
                T::Star => BinaryOp::Mul,
                T::Slash => BinaryOp::Div,
                T::Percent => BinaryOp::Rem,
                _ => return Ok(left),
            };
            self.advance();
            self.deeper()?;
            left = binary(left, op, self.unary()?);
        }
    }

    // Every operand passes here; the count goes down where the expression ends
    fn unary(&mut self) -> Parsed<Expr> {
        let chained = matches!(self.peek(0), T::Minus | T::Plus | T::Tilde | T::Keyword(K::Try));
        if chained {
            self.deeper()?;
        }
        if self.eat(T::Minus) {
            // The smallest Int: its digits alone are too large for an Int
            if *self.peek(0) == T::Big(1 << 62, 0) {
                self.advance();
                return Ok(Expr::Int(i64::MIN));
            }
            Ok(Expr::Unary(UnaryOp::Neg, Box::new(self.unary()?)))
        } else if self.eat(T::Plus) {
            // "+x" is x itself, for numbers only
            Ok(Expr::Unary(UnaryOp::Plus, Box::new(self.unary()?)))
        } else if self.eat(T::Tilde) {
            Ok(Expr::Unary(UnaryOp::BitNot, Box::new(self.unary()?)))
        } else if self.keyword(K::Try) {
            Ok(Expr::Try(Box::new(self.unary()?)))
        } else {
            self.power()
        }
    }

    // "**" binds tighter than "-" before it and groups from the right
    fn power(&mut self) -> Parsed<Expr> {
        let base = self.postfix()?;
        if self.eat(T::Power) {
            return Ok(binary(base, BinaryOp::Pow, self.unary()?));
        }
        Ok(base)
    }

    // Any number of .name, ?.name, (args), [index], applied from left to right
    fn postfix(&mut self) -> Parsed<Expr> {
        let mut expr = self.primary()?;
        loop {
            if matches!(self.peek(0), T::Dot | T::QuestionDot | T::LParen | T::LBracket) {
                self.deeper()?;
            }
            if self.eat(T::Dot) {
                let name = self.name()?;
                // "o.make of Int(1)": a generic function of an imported module
                expr = match &expr {
                    Expr::Name(alias) if *self.peek(0) == T::Keyword(K::Of) => {
                        Expr::Generic(format!("{alias}.{name}"), self.type_arguments()?)
                    }
                    _ => Expr::Field(Box::new(expr), name),
                };
            } else if self.eat(T::QuestionDot) {
                let mut body = Expr::Field(Box::new(Expr::It), self.name()?);
                if self.eat(T::LParen) {
                    body = Expr::Call(Box::new(body), self.arguments(T::RParen)?);
                }
                expr = Expr::Safe(Box::new(expr), Box::new(body));
            } else if self.eat(T::LParen) {
                let args = self.arguments(T::RParen)?;
                expr = Expr::Call(Box::new(expr), args);
            } else if self.eat(T::LBracket) {
                let index = self.place(&expr)?;
                let inclusive = *self.peek(0) == T::DotDot;
                if self.eat(T::DotDot) || self.eat(T::DotDotLess) {
                    let end = self.place(&expr)?;
                    self.expect(T::RBracket, "']'")?;
                    expr = Expr::Slice(Box::new(expr), Box::new(index), Box::new(end), inclusive);
                } else {
                    self.expect(T::RBracket, "']'")?;
                    expr = Expr::Index(Box::new(expr), Box::new(index));
                }
            } else {
                return Ok(expr);
            }
        }
    }

    // An item of an array or a call; "..a" puts in all the items of "a"
    fn item(&mut self) -> Parsed<Expr> {
        if !self.eat(T::DotDot) {
            return self.expression();
        }
        // A marker call that joined() (or the call) takes apart
        let all = self.expression()?;
        Ok(Expr::Call(Box::new(Expr::Name(SPREAD.into())), vec![Arg { name: None, value: all }]))
    }

    // "a[^1]" is "a[a.length - 1]"
    fn place(&mut self, whole: &Expr) -> Parsed<Expr> {
        if !self.eat(T::Caret) {
            return self.expression();
        }
        if !plain(whole) {
            return Err(self.error("'^' counts from the end of a variable or field: put it in one"));
        }
        let length = Expr::Field(Box::new(whole.clone()), "length".into());
        Ok(binary(length, BinaryOp::Sub, self.sum()?))
    }

    // "close" is ")" for calls and ";" for macro calls
    /// Reads arguments up to and including `close`.
    fn arguments(&mut self, close: T) -> Parsed<Vec<Arg>> {
        let mut args: Vec<Arg> = Vec::new();
        if self.eat(close.clone()) {
            return Ok(args);
        }
        loop {
            let named = matches!(self.peek(0), T::Ident(_)) && *self.peek(1) == T::Assign;
            let name = if named {
                let n = self.name()?;
                self.advance(); // =
                Some(n)
            } else {
                None
            };
            if name.is_none() && args.iter().any(|a| a.name.is_some()) {
                return Err(self.error("positional argument after a named one"));
            }
            let value = if name.is_none() { self.item()? } else { self.expression()? };
            args.push(Arg { name, value });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(close, "')' or ';'")?;
        Ok(args)
    }

    // The code inside "${...}" is lexed and parsed by a new parser
    // "Total: ${total}" is split into text and expressions
    fn string(&self, text: &str) -> Parsed<Expr> {
        if !text.contains("${") {
            return Ok(Expr::Str(text.to_string()));
        }
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            parts.push(Expr::Str(rest[..start].to_string()));
            let after = &rest[start + 2..];
            let length = crate::lexer::closing_brace(after).ok_or_else(|| self.error("missing '}' in string"))?;
            let tokens = Lexer::new(&after[..length]).tokenize()
                .map_err(|e| self.error(e.message))?;
            let mut parser = Parser::new(tokens);
            parser.depth = self.depth;
            let inner = parser.parse_single_expression()
                .map_err(|e| self.error(e.message))?;
            parts.push(inner);
            rest = &after[length + 1..];
        }
        parts.push(Expr::Str(rest.to_string()));
        Ok(Expr::Interpolation(parts))
    }

    // What follows "case": patterns with "," between them, then an optional "when"
    // match x  case 1 => a;  case 2..5 => b;  else => c;  end
    // What follows "case", up to "=>" or "then"
    fn case_head(&mut self) -> Parsed<(Vec<Pattern>, Option<Expr>)> {
        let mut patterns = Vec::new();
        loop {
            if self.asks() {
                let subject = Expr::Name("#subject".into());
                patterns.push(Pattern::Test(self.question(&subject)?));
                if !self.eat(T::Comma) {
                    break;
                }
                continue;
            }
            let first = self.expression()?;
            patterns.push(if self.eat(T::DotDot) {
                Pattern::Range(first, self.expression()?)
            } else {
                Pattern::Value(first)
            });
            if !self.eat(T::Comma) {
                break;
            }
        }
        let guard = if self.keyword(K::When) { Some(self.expression()?) } else { None };
        Ok((patterns, guard))
    }

    // Does the pattern start like a question ("> 5", "not", "{", "[") rather than a value?
    // Does a pattern that asks a question start here?
    fn asks(&self) -> bool {
        matches!(
            self.peek(0),
            T::Less | T::LessEq | T::Greater | T::GreaterEq | T::NotEq | T::LBrace | T::LBracket
                | T::Keyword(K::Not)
        )
    }

    // Questions become ordinary Bool expressions about the value, so later passes learn nothing new
    // "> 0 and < 10", "not 3", "{x: 0, y: > 1}", "[1, _, ..]"
    fn question(&mut self, of: &Expr) -> Parsed<Expr> {
        let before = self.depth;
        self.deeper()?;
        let mut whole = self.one_and(of)?;
        while self.keyword(K::Or) {
            self.deeper()?;
            whole = binary(whole, BinaryOp::Or, self.one_and(of)?);
        }
        self.depth = before;
        Ok(whole)
    }

    fn one_and(&mut self, of: &Expr) -> Parsed<Expr> {
        let mut whole = self.one_question(of)?;
        while self.keyword(K::And) {
            self.deeper()?;
            whole = binary(whole, BinaryOp::And, self.one_question(of)?);
        }
        Ok(whole)
    }

    // Comparisons, {field: question}, [list, pattern], a range or a plain value
    fn one_question(&mut self, of: &Expr) -> Parsed<Expr> {
        if self.keyword(K::Not) {
            self.deeper()?;
            return Ok(Expr::Unary(UnaryOp::Not, Box::new(self.one_question(of)?)));
        }
        let compare = match self.peek(0) {
            T::Less => Some(BinaryOp::Less),
            T::LessEq => Some(BinaryOp::LessEq),
            T::Greater => Some(BinaryOp::Greater),
            T::GreaterEq => Some(BinaryOp::GreaterEq),
            T::NotEq => Some(BinaryOp::NotEq),
            _ => None,
        };
        if let Some(op) = compare {
            self.advance();
            return Ok(binary(of.clone(), op, self.coalesce()?));
        }
        let all = |questions: Vec<Expr>| {
            questions.into_iter()
                .reduce(|a, b| binary(a, BinaryOp::And, b))
                .unwrap_or(Expr::Bool(true))
        };
        if self.eat(T::LBrace) {
            // The fields that matter, each with its own question
            let mut questions = Vec::new();
            while !self.eat(T::RBrace) {
                let mut field = Expr::Field(Box::new(of.clone()), self.name()?);
                while self.eat(T::Dot) {
                    field = Expr::Field(Box::new(field), self.name()?);
                }
                self.expect(T::Colon, "':'")?;
                questions.push(self.question(&field)?);
                if !self.eat(T::Comma) {
                    self.expect(T::RBrace, "'}'")?;
                    break;
                }
            }
            return Ok(all(questions));
        }
        if self.eat(T::LBracket) {
            // "_" takes any item, ".." any number of them
            let mut items = Vec::new();
            while !self.eat(T::RBracket) {
                if self.eat(T::DotDot) {
                    items.push(None);
                } else {
                    let start = self.pos;
                    items.push(Some(start));
                    let place = Expr::Name("#item".into());
                    self.question(&place)?;
                }
                if !self.eat(T::Comma) {
                    self.expect(T::RBracket, "']'")?;
                    break;
                }
            }
            let after = self.pos;
            let gaps = items.iter().filter(|i| i.is_none()).count();
            if gaps > 1 {
                return Err(self.error("a list pattern has one '..' at most"));
            }
            let gap = items.iter().position(Option::is_none);
            let length = Expr::Field(Box::new(of.clone()), "length".into());
            let wanted = Expr::Int((items.len() - gaps) as i64);
            let op = if gap.is_some() { BinaryOp::GreaterEq } else { BinaryOp::Eq };
            let mut questions = vec![binary(length.clone(), op, wanted)];
            for (number, item) in items.iter().enumerate() {
                let Some(start) = item else { continue };
                // After ".." the place is counted from the end
                let place = match gap {
                    Some(gap) if number > gap => binary(
                        length.clone(), BinaryOp::Sub, Expr::Int((items.len() - number) as i64),
                    ),
                    _ => Expr::Int(number as i64),
                };
                self.pos = *start;
                if matches!(self.peek(0), T::Ident(word) if word == "_") {
                    continue;
                }
                let at = Expr::Index(Box::new(of.clone()), Box::new(place));
                questions.push(self.question(&at)?);
            }
            self.pos = after;
            return Ok(all(questions));
        }
        // A plain value, or a range
        let value = self.coalesce()?;
        if self.eat(T::DotDot) {
            let low = binary(of.clone(), BinaryOp::GreaterEq, value);
            let high = binary(of.clone(), BinaryOp::LessEq, self.coalesce()?);
            return Ok(binary(low, BinaryOp::And, high));
        }
        Ok(binary(of.clone(), BinaryOp::Eq, value))
    }

    // "match" is a statement with "then" and a value with "=>": read ahead, then go back
    // "case x then ..." makes "match" a statement; "case x => ..." a value
    fn match_has_blocks(&mut self) -> bool {
        let start = self.pos;
        self.advance(); // match
        let blocks = self.expression().is_ok()
            && self.keyword(K::Case)
            && self.case_head().is_ok()
            && *self.peek(0) == T::Keyword(K::Then);
        self.pos = start;
        blocks
    }

    fn match_statement(&mut self) -> Parsed<StmtKind> {
        self.advance(); // match
        let subject = self.expression()?;
        let mut arms = Vec::new();
        loop {
            if !self.keyword(K::Case) {
                break;
            }
            let (patterns, guard) = self.case_head()?;
            self.expect(T::Keyword(K::Then), "'then'")?;
            arms.push((Arm { patterns, guard, value: Expr::Null }, self.block()?));
        }
        let otherwise = if self.keyword(K::Else) { Some(self.block()?) } else { None };
        self.end()?;
        Ok(StmtKind::Match { subject, arms, otherwise })
    }

    // Each case ends with ";"
    fn match_expression(&mut self) -> Parsed<Expr> {
        self.advance(); // match
        let subject = Box::new(self.expression()?);
        let mut arms = Vec::new();
        while self.keyword(K::Case) {
            let (patterns, guard) = self.case_head()?;
            self.expect(T::FatArrow, "'=>'")?;
            arms.push(Arm { patterns, guard, value: self.expression()? });
            self.semicolon()?;
        }
        if arms.is_empty() {
            return Err(self.error("'match' needs at least one 'case'"));
        }
        let otherwise = if self.keyword(K::Else) {
            self.expect(T::FatArrow, "'=>'")?;
            let value = self.expression()?;
            self.semicolon()?;
            Some(Box::new(value))
        } else {
            None
        };
        self.end()?;
        Ok(Expr::Match { subject, arms, otherwise })
    }

    // The smallest things: literals, names, brackets, and the words that start a value
    fn primary(&mut self) -> Parsed<Expr> {
        let expr = match self.peek(0).clone() {
            T::Int(v) => Expr::Int(v),
            // UnsignedInteger64 literals are in the front end written in Nawa
            T::Big(..) => return Err(self.error("integer is too large")),
            T::Float(v) => Expr::Float(v),
            T::Decimal(v) => Expr::Decimal(v),
            T::Str(v) => self.string(&v)?,
            T::RawStr(v) => Expr::Str(v),
            // "nameof(user.name)" is "name", and follows a renaming
            T::Ident(word) if word == "nameof" && *self.peek(1) == T::LParen => {
                self.advance();
                self.advance();
                let mut name = self.name()?;
                while self.eat(T::Dot) {
                    name = self.name()?;
                }
                if *self.peek(0) != T::RParen {
                    return Err(self.error("'nameof' takes a name: nameof(a.b)"));
                }
                Expr::Str(name)
            }
            T::Char(v) => Expr::Char(v),
            T::Ident(v) if *self.peek(1) == T::Keyword(K::Of) => {
                self.advance();
                return Ok(Expr::Generic(v, self.type_arguments()?));
            }
            // "spawn" is a word only before a call
            T::Ident(v) if v == "spawn" && matches!(self.peek(1), T::Ident(_) | T::Keyword(K::SelfKw)) => {
                return self.spawn();
            }
            T::Ident(v) => Expr::Name(v),
            T::Keyword(K::True) => Expr::Bool(true),
            T::Keyword(K::False) => Expr::Bool(false),
            T::Keyword(K::Null) => Expr::Null,
            T::Keyword(K::SelfKw) => Expr::SelfRef,
            T::Keyword(K::Super) => Expr::Super,
            T::Keyword(K::Result) => Expr::ResultValue,
            T::Keyword(K::Old) => {
                self.advance();
                self.expect(T::LParen, "'('")?;
                let inner = self.expression()?;
                self.expect(T::RParen, "')'")?;
                return Ok(Expr::Old(Box::new(inner)));
            }
            T::Keyword(K::Match) => return self.match_expression(),
            T::Keyword(K::Function) => return self.lambda(),
            T::Keyword(K::New) => {
                self.advance();
                if *self.peek(0) == T::Keyword(K::Class) {
                    return self.anonymous();
                }
                let class = self.qualified()?;
                let of = self.type_arguments()?;
                self.expect(T::LParen, "'('")?;
                let args = self.arguments(T::RParen)?;
                return Ok(Expr::New { class, args, of });
            }
            T::LBracket => {
                self.advance();
                if self.eat(T::Colon) {
                    self.expect(T::RBracket, "']'")?;
                    return Ok(Expr::Map(Vec::new()));
                }
                let mut items = Vec::new();
                if !self.eat(T::RBracket) {
                    items.push(self.element()?);
                    if self.eat(T::Colon) {
                        let first = (items.remove(0), self.expression()?);
                        let mut pairs = vec![first];
                        while self.eat(T::Comma) {
                            let key = self.expression()?;
                            self.expect(T::Colon, "':'")?;
                            pairs.push((key, self.expression()?));
                        }
                        self.expect(T::RBracket, "']'")?;
                        return Ok(Expr::Map(pairs));
                    }
                    while self.eat(T::Comma) {
                        items.push(self.element()?);
                    }
                    self.expect(T::RBracket, "']'")?;
                }
                return Ok(joined(items));
            }
            T::LParen => {
                self.advance();
                let mut inner = self.expression()?;
                // A comma makes it a tuple: ("Ahmed", 40)
                if self.eat(T::Comma) {
                    let mut items = vec![inner, self.expression()?];
                    while self.eat(T::Comma) {
                        items.push(self.expression()?);
                    }
                    inner = Expr::Tuple(items);
                }
                self.expect(T::RParen, "')'")?;
                return Ok(inner);
            }
            _ => return Err(self.error("expected an expression")),
        };
        self.advance();
        Ok(expr)
    }
}

fn binary(left: Expr, op: BinaryOp, right: Expr) -> Expr {
    Expr::Binary(Box::new(left), op, Box::new(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Parsed<Vec<Stmt>> {
        Parser::new(Lexer::new(source).tokenize().unwrap()).parse_statements()
    }

    #[test]
    fn multiplication_binds_tighter() {
        let expected = binary(
            Expr::Int(1),
            BinaryOp::Add,
            binary(Expr::Int(2), BinaryOp::Mul, Expr::Int(3)),
        );
        assert_eq!(parse("1 + 2 * 3;").unwrap(), vec![Stmt { line: 1, kind: StmtKind::Expr(expected) }]);
    }

    #[test]
    fn if_chain_shares_one_end() {
        let body = parse("if a then else if b then else end").unwrap();
        assert!(matches!(&body[0].kind, StmtKind::If { branches, .. } if branches.len() == 2));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("while x end").is_err()); // missing 'do'
        assert!(parse("f(a = 1, 2);").is_err());
        assert!(parse("1 = 2;").is_err());
    }
}

// What "record P(a as T)" means: public fields and a constructor that stores each
// A class whose fields are its constructor's parameters, set only there
fn record_class(name: String, params: Vec<Param>, line: usize) -> Class {
    let fields = params.iter()
        .map(|p| Field {
            constant: false, name: p.name.clone(), ty: p.ty.clone(),
            default: None, public: true,
        })
        .collect();
    let body = params.iter()
        .map(|p| Stmt {
            line,
            kind: StmtKind::Assign {
                target: Expr::Field(Box::new(Expr::SelfRef), p.name.clone()),
                op: AssignOp::Set,
                value: Expr::Name(p.name.clone()),
            },
        })
        .collect();
    let returns = Type { name: "Self".into(), of: None, nullable: false, items: Vec::new() };
    let constructor = Function {
        name: name.clone(), params, returns, contracts: Vec::new(), body, line, native: false,
        generics: Vec::new(), throws: false, errors: Vec::new(), bounds: Vec::new(),
    };
    let methods =
        vec![Method { function: constructor, public: true, open: false, overrides: false, abstract_: false }];
Class {
        generics: Vec::new(), record: true, struct_: false, protected: Vec::new(), open: false, abstract_: false, parent: None,
        cases: Vec::new(), implements: Vec::new(), invariants: Vec::new(), statics: Vec::new(),
        static_methods: Vec::new(), name, fields, methods, line,
    }
}
