// What a line number means: used by the loader, by error reports, and by the
// runtime of built programs

/// A line number holds the file too: file * STRIDE + line in that file
pub const STRIDE: usize = 1_000_000;

/// The modules of the standard library, in the order the loader has them
pub const MODULES: [&str; 21] = [
    "Nawa.Core", "Nawa.IO", "Nawa.Math", "Nawa.File", "Nawa.Text", "Nawa.Decimal", "Nawa.Set",
    "Nawa.Types", "Nawa.Memory", "Nawa.Result", "Nawa.Process", "Nawa.Path", "Nawa.Directory",
    "Nawa.Env", "Nawa.Time", "Nawa.Random",
    "Nawa.Json",
    "Nawa.Event", "Nawa.Tasks", "Nawa.Statistics", "Nawa.LinearAlgebra",
];

// One file that was read; "path" is what error messages show
#[derive(Debug)]
pub struct SourceFile {
    pub path: String,
    pub source: String,
}
