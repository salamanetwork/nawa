// What a line number means: used by the loader, by error reports, and by the
// runtime of built programs

/// A line number holds the file too: file * STRIDE + line in that file
pub const STRIDE: usize = 1_000_000;

#[derive(Debug)]
pub struct SourceFile {
    pub path: String,
    pub source: String,
}
