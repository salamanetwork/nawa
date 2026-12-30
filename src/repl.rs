// "nawa" with no file: statements and declarations typed one at a time.
// Every input is checked together with the ones before it; then only the new
// statements run, on the values the earlier ones left behind.
use crate::compiler::compile;
use crate::lexer::Lexer;
use crate::loader::{self, SourceFile};
use crate::parser::{ParseError, Parser};
use crate::vm::Session;
use crate::{diagnostics, loader::LIBRARY};
use std::io::{BufRead, Write};

const HELP: &str = "Type a statement, an expression or a declaration (class, function ...).
A block stays open until its 'end'; an empty line gives it up.
:reset forgets everything, :quit leaves.
";

/// What a front end does for the REPL
pub trait Inputs {
    /// Does the text stop in the middle of something?
    fn unfinished(&mut self, text: &str) -> bool;
    /// Checks the input with all that came before and runs what is new
    fn evaluate(
        &mut self,
        entry: &str,
        input: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> std::io::Result<()>;
    /// Forgets everything
    fn reset(&mut self);
}

/// The REPL with the front end in Rust
pub fn run(input: &mut dyn BufRead, out: &mut impl Write) -> std::io::Result<()> {
    run_with(&mut Here::default(), input, out)
}

#[derive(Default)]
struct Here {
    accepted: Vec<String>,
    session: Session,
}

impl Inputs for Here {
    fn unfinished(&mut self, text: &str) -> bool {
        is_unfinished(text)
    }

    fn evaluate(
        &mut self,
        entry: &str,
        input: &mut dyn BufRead,
        mut out: &mut dyn Write,
    ) -> std::io::Result<()> {
        if self.accepted.len() + 100 >= LIBRARY {
            return writeln!(out, "{TOO_LONG}");
        }
        evaluate(entry, &mut self.accepted, &mut self.session, input, &mut out)
    }

    fn reset(&mut self) {
        *self = Here::default();
    }
}

pub const TOO_LONG: &str = "this session is too long; type :reset";

// Read, give to the front end, repeat
pub fn run_with(
    front: &mut dyn Inputs,
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let mut typed = String::new();
    writeln!(out, "Nawa. :help for help, :quit to leave.")?;
    loop {
        write!(out, "{}", if typed.is_empty() { "> " } else { "... " })?;
        out.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return writeln!(out);
        }
        let line = line.trim_end();
        if typed.is_empty() {
            match line.trim() {
                "" => continue,
                ":quit" | ":exit" => return Ok(()),
                ":help" => {
                    write!(out, "{HELP}")?;
                    continue;
                }
                ":reset" => {
                    front.reset();
                    continue;
                }
                _ => {}
            }
        }
        // An empty line ends an unfinished input
        let given_up = line.is_empty();
        typed.push_str(line);
        typed.push('\n');
        if !given_up && front.unfinished(&typed) {
            continue;
        }
        let entry = std::mem::take(&mut typed);
        front.evaluate(&entry, input, out)?;
    }
}

fn parse(text: &str) -> Result<(), ParseError> {
    let tokens = Lexer::new(text).tokenize().map_err(|e| {
        // A block comment or a """ string that is not closed yet goes on
        let at_end = e.message == "unterminated block comment"
            || e.message == "unterminated multi-line string";
        ParseError { message: e.message.to_string(), line: e.line, column: e.column, at_end }
    })?;
    Parser::new(tokens).parse_file().map(|_| ())
}

// The text stops in the middle of something
fn is_unfinished(text: &str) -> bool {
    matches!(parse(text), Err(e) if e.at_end) && parse(&format!("{text};")).is_err()
}

// Without ";" the input may be an expression (show its value) or a statement
// The forms an input may stand for, the preferred one first
fn readings(entry: &str) -> Vec<String> {
    let text = entry.trim();
    if text.ends_with(';') || text.ends_with("end") {
        return vec![text.to_string()];
    }
    vec![
        // An expression: show its value
        format!("if true then var it as Any? = {text}\n; Console.writeLine(it); end"),
        format!("{text}\n;"),
    ]
}

// An input that does not compile is taken out again, so the session stays valid
fn evaluate(
    entry: &str,
    accepted: &mut Vec<String>,
    session: &mut Session,
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let mut problem = String::new();
    for reading in readings(entry) {
        accepted.push(reading);
        let mut files = Vec::new();
        let read = |name: &str| {
            let source = std::fs::read_to_string(name).map_err(|e| format!("{name}: {e}"))?;
            Ok(SourceFile { path: name.into(), source })
        };
        match loader::load_session(accepted, &read, &mut files).and_then(|p| compile(&p)) {
            Ok(code) => {
                // A failure while running keeps what already happened
                if let Err(message) = session.resume(code, input, out) {
                    write!(out, "{}", diagnostics::render("input", &files, &message))?;
                }
                return Ok(());
            }
            Err(message) => {
                problem = diagnostics::render("input", &files, &message);
                accepted.pop();
            }
        }
    }
    write!(out, "{problem}")
}

#[cfg(test)]
mod tests {
    fn session(typed: &str) -> String {
        let mut out = Vec::new();
        super::run(&mut typed.as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap().replace("> ", "").replace("... ", "")
            .lines().skip(1).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn keeps_values_between_inputs() {
        let typed = "var x = 2\nx + 3\nfunction f(a as Int) as Int\n return a * x2();\nend\n\
            function x2() as Int return 10; end\nf(x)\necho! \"once\";\n\
            var items = [1, 2];\nitems.add(x);\nitems\n";
        // "f" uses "x2" before it exists, so it is refused
        let out = session(typed);
        assert!(out.contains("5") && out.contains("unknown function"), "{out}");
        assert_eq!(out.matches("once").count(), 1, "{out}");
        assert!(out.contains("[1, 2, 2]"), "{out}");
    }

    #[test]
    fn objects_survive_new_declarations() {
        let typed = "class A public var n as Int = 1; static var made as Int = 7; end end\n\
            var a = new A();\nvar f = function(v as Int) => v + 1\n\
            record P(x as Int);\nvar p = new P(4)\n\
            class B public static var other as Int = 9; end end\n\
            function g() as Int return 100; end\n\
            a.n\nf(41)\np\nA.made + B.other + g()\n";
        let out = session(typed);
        assert!(out.ends_with("1\n42\nP(x: 4)\n116\n"), "{out}");
    }

    // What one input made is still right after later ones add code around it
    #[test]
    fn goes_on_after_a_throw_and_new_copies() {
        let typed = "class N public static var made as Int = 3; end end\n\
            function id of T(x as T) as T return x; end\n\
            var a = id(1)\nvar f = function(x as Int) => x + a\n\
            throw new Error(\"boom\");\n\
            var b = id(\"s\")\nvar g = function(x as Int) => x * 2\n\
            var u as Any = 4\n\
            if u is Int then u += 1; end\n\
            f(10) + g(10) + N.made\nb\nu == 5\n";
        let out = session(typed);
        assert!(out.contains("boom") && out.ends_with("34\ns\ntrue\n"), "{out}");
    }

    #[test]
    fn goes_on_after_errors() {
        let out = session("var y = 1\ny = \"a\"\n1 / 0\nif y == 1 then\necho! \"still here\";\nend\n:quit\n");
        assert!(out.contains("division by zero") && out.contains("still here"), "{out}");
    }
}
