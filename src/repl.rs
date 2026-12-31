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
A block stays open until its 'end'; an empty line gives it up. Inside an open
\"\"\" string or /* comment an empty line is part of the text.
:cancel (alone on a line) drops an unfinished input; inside a string or comment
write ::cancel for a line that reads :cancel,
:reset forgets everything, :quit leaves.
";

/// How an input that is not finished stops
#[derive(Clone, Copy, PartialEq)]
pub enum Open {
    No,
    /// In the middle of a block, a bracket or a statement
    Code,
    /// Inside a multi-line string or a block comment: every line belongs to it
    Text,
}

/// What a front end does for the REPL
pub trait Inputs {
    /// Does the text stop in the middle of something?
    fn unfinished(&mut self, text: &str) -> Open;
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
    fn unfinished(&mut self, text: &str) -> Open {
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
    let mut open = Open::No;
    writeln!(out, "Nawa. :help for help, :quit to leave.")?;
    loop {
        write!(out, "{}", if typed.is_empty() { "> " } else { "... " })?;
        out.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            writeln!(out)?;
            // The input ended in the middle: say what is missing
            if !typed.is_empty() {
                front.evaluate(&typed, input, out)?;
            }
            return Ok(());
        }
        // Only the line ending goes: spaces at the end may be inside a string
        let line = line.strip_suffix('\n').unwrap_or(&line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        if !typed.is_empty() && line.trim_end() == ":cancel" {
            typed.clear();
            open = Open::No;
            continue;
        }
        // Inside a text "::cancel" is how to write ":cancel": one colon goes,
        // so any number of them can be written
        let word = line.trim_end();
        let line = match word.strip_suffix("cancel") {
            Some(colons) if open == Open::Text && colons.len() > 1 && colons.bytes().all(|b| b == b':') => &line[1..],
            _ => line,
        };
        if typed.is_empty() {
            match line.trim() {
                "" | ":cancel" => continue,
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
        // An empty line ends an unfinished input, unless it is part of a text
        let given_up = open != Open::Text && line.trim().is_empty();
        typed.push_str(line);
        typed.push('\n');
        if !given_up {
            open = front.unfinished(&typed);
            if open != Open::No {
                continue;
            }
        }
        open = Open::No;
        let entry = std::mem::take(&mut typed);
        // Nothing but comments: nothing to run
        if !only_comments(&entry) {
            front.evaluate(&entry, input, out)?;
        }
    }
}

// The lexer's words for a text that is still open
fn still_open(message: &str) -> bool {
    message == "unterminated block comment" || message == "unterminated multi-line string"
}

fn parse(text: &str) -> Result<(), ParseError> {
    let tokens = Lexer::new(text).tokenize().map_err(|e| {
        // A block comment or a """ string that is not closed yet goes on
        let at_end = still_open(&e.message);
        ParseError { message: e.message.to_string(), line: e.line, column: e.column, at_end }
    })?;
    Parser::new(tokens).parse_file().map(|_| ())
}

fn only_comments(text: &str) -> bool {
    matches!(Lexer::new(text).tokenize(), Ok(tokens) if tokens.len() == 1)
}

// The text stops in the middle of something
fn is_unfinished(text: &str) -> Open {
    match parse(text) {
        Err(e) if e.at_end && still_open(&e.message) => Open::Text,
        Err(e) if e.at_end && parse(&format!("{text};")).is_err() => Open::Code,
        _ => Open::No,
    }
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

    // Spaces and empty lines inside a multi-line string are its text
    #[test]
    fn keeps_a_text_as_it_was_typed() {
        let typed = "var s = \"\"\"\n    a  \n\n    b\n    \"\"\"\ns.length\n/* open\n\nshut */\n1 + 1\n";
        assert_eq!(session(typed).trim(), "6\n2");
    }

    #[test]
    fn cancel_drops_the_input_and_the_end_reports_it() {
        let out = session("var w = \"\"\"\n lost\n:cancel\n2 + 3\n");
        assert_eq!(out.trim(), "5");
        let out = session("var z = \"\"\"\n never closed\n");
        assert!(out.contains("unterminated multi-line string"), "{out}");
    }

    #[test]
    fn cancel_can_be_written_as_text() {
        let typed = "var kept = 7\nvar s = \"\"\"\n::cancel\n:::cancel  \n\"\"\"\ns\nkept\n";
        assert_eq!(session(typed).trim(), ":cancel\n::cancel  \n7");
        // Cancelling inside an open text keeps what the session holds
        let out = session("var kept = 7\nvar s = \"\"\"\nx\n:cancel\nkept\n");
        assert_eq!(out.trim(), "7");
    }

    #[test]
    fn goes_on_after_errors() {
        let out = session("var y = 1\ny = \"a\"\n1 / 0\nif y == 1 then\necho! \"still here\";\nend\n:quit\n");
        assert!(out.contains("division by zero") && out.contains("still here"), "{out}");
    }
}
