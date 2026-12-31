// Shared by the tests that compare the front end in Nawa with the legacy one.
// The new one points at the expression, the legacy one at the statement: they
// must say the same mistake at the same line, not the same columns

// The two front ends say the same mistake at the same line. How closely they
// point is their own: the one written in Nawa gives the column and underlines
// the expression, so columns, quoted lines and notes are left out here
pub fn what_is_said(said: &str) -> String {
    let mut out = String::new();
    // Quoted lines are left out only under a report: a line of anything else
    // that looks like one is kept
    let mut quoting = false;
    for line in said.lines() {
        let after = line.trim_start().trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
        if quoting && after.starts_with('|') {
            continue;
        }
        if quoting && line.contains(": note: ") {
            continue;
        }
        quoting = line.contains(": error: ") || line.contains(": warning: ");
        // "path:line:column: error: ..." without the column
        let without = line.split_once(": error: ").and_then(|(place, what)| {
            let (before, column) = place.rsplit_once(':')?;
            column.parse::<usize>().ok()?;
            before.rsplit_once(':')?.1.parse::<usize>().ok()?;
            Some(format!("{before}: error: {what}"))
        });
        out.push_str(without.as_deref().unwrap_or(line));
        out.push('\n');
    }
    out
}
