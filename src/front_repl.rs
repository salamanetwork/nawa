//! EXPERIMENTAL: "nawa --new-front" with no file: the REPL on the front end
//! written in Nawa (docs/ar/REPL-DESIGN.md).
//!
//! What runs stays alive here, in one VM session. Every input is compiled by
//! "nawa-front" together with the ones before it, as a new process each time,
//! and only the new statements run. So compiling is repeated, running is not.
//!
//! The front end reads files, so the accepted inputs ("input-0.nw" and on) and
//! a copy of each imported file as it was first read ("snap-a.b.nw") are
//! written to a private folder for one compilation, and removed with it. What is
//! kept is in memory: nothing stays behind, however the program ends.

use crate::repl::{Inputs, Open, TOO_LONG};
use crate::loader::LIBRARY;
use crate::sources::SourceFile;
use crate::vm::Session;
use crate::{diagnostics, front, module};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// The front end says these with "more": the text stops in the middle, of code
// or of a multi-line string or comment
const UNFINISHED: i32 = 3;
const OPEN_TEXT: i32 = 4;

pub struct Native {
    front: PathBuf,
    library: PathBuf,
    imported: BTreeMap<String, String>, // "snap-a.b.nw" and its text
    accepted: Vec<String>, // Each input in the form that compiled
    session: Session,
}

impl Native {
    pub fn new() -> Result<Native, String> {
        let (front, library) = front::installed()?;
        Ok(Native {
            front,
            library,
            imported: BTreeMap::new(),
            accepted: Vec::new(),
            session: Session::default(),
        })
    }

    // The texts of the module's files, to show a line of code in a report
    fn sources(&self, names: &[String], newest: &str) -> Vec<SourceFile> {
        let mut inputs = self.accepted.iter().map(String::as_str).chain([newest]);
        names.iter()
            .map(|name| {
                let source = match name.strip_suffix(".nw") {
                    // An imported file, as it was when first read
                    Some(module) => {
                        let module = module.replace(['/', '\\'], ".");
                        let copy = self.imported.get(&format!("snap-{module}.nw"));
                        copy.cloned().unwrap_or_default()
                    }
                    None => inputs.next().unwrap_or("").to_string(),
                };
                SourceFile { path: name.clone(), source }
            })
            .collect()
    }

    // Writes the session out, and has the front end compile it with the new
    // input. Gives the module and the form of the input that compiled
    fn compile(&mut self, entry: &str) -> Result<(String, String), String> {
        let folder = front::private_folder().map_err(|e| format!("{e}\n"))?;
        let made = self.compile_in(&folder, entry);
        let _ = fs::remove_dir_all(&folder);
        made
    }

    fn compile_in(&mut self, folder: &Path, entry: &str) -> Result<(String, String), String> {
        let write = |name: String, text: &str| {
            fs::write(folder.join(&name), text).map_err(|e| format!("cannot write {name}: {e}\n"))
        };
        for (number, text) in self.accepted.iter().enumerate() {
            write(format!("input-{number}.nw"), text)?;
        }
        for (name, text) in &self.imported {
            write(name.clone(), text)?;
        }
        write(format!("input-{}.nw", self.accepted.len()), entry)?;
        let done = Command::new(&self.front)
            .arg("session")
            .arg(&self.library)
            .arg(folder)
            .arg((self.accepted.len() + 1).to_string())
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("cannot run {}: {e}\n", self.front.display()))?;
        if !done.status.success() {
            let mut said = String::from_utf8_lossy(&done.stdout).into_owned();
            said.push_str(&String::from_utf8_lossy(&done.stderr));
            if done.status.code().is_none() {
                said.push_str("the new front end stopped unexpectedly\n");
            }
            return Err(said);
        }
        let read = |name: &str| {
            fs::read_to_string(folder.join(name))
                .map_err(|e| format!("the new front end wrote no {name}: {e}\n"))
        };
        let made = (read("out.nwm")?, read("taken")?);
        // The files first imported by this input
        let listed = fs::read_dir(folder).map_err(|e| format!("cannot list the session: {e}\n"))?;
        for file in listed.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if name.starts_with("snap-") && !self.imported.contains_key(&name) {
                let text = read(&name)?;
                self.imported.insert(name, text);
            }
        }
        Ok(made)
    }
}

impl Inputs for Native {
    fn unfinished(&mut self, text: &str) -> Open {
        let Ok(folder) = front::private_folder() else {
            return Open::No;
        };
        let at = folder.join("typed.nw");
        let done = fs::write(&at, text).ok().and_then(|()| {
            Command::new(&self.front).arg("more").arg(&at).stdin(Stdio::null()).output().ok()
        });
        let _ = fs::remove_dir_all(&folder);
        match done.and_then(|d| d.status.code()) {
            Some(UNFINISHED) => Open::Code,
            Some(OPEN_TEXT) => Open::Text,
            _ => Open::No,
        }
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
        let (text, taken) = match self.compile(entry) {
            Ok(made) => made,
            Err(said) => return write!(out, "{said}"),
        };
        let loaded = module::read(&text)
            .and_then(module::check)
            .and_then(|checked| Ok((module::bytecode(&checked)?, checked)));
        let (code, checked) = match loaded {
            Ok(loaded) => loaded,
            Err(message) => return writeln!(out, "input: {message}"),
        };
        let shapes = module::shapes(&checked);
        if let Err(message) = self.session.accepts(&shapes) {
            return writeln!(out, "input: error: {message}");
        }
        let files = self.sources(checked.files(), &taken);
        self.accepted.push(taken);
        self.session.remember(shapes);
        // A failure while running keeps what already happened
        if let Err(message) = self.session.resume(code, input, &mut out) {
            write!(out, "{}", diagnostics::render("input", &files, &message))?;
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.accepted.clear();
        // Imported files are read anew
        self.imported.clear();
        self.session = Session::default();
    }
}
