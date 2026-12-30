// Turns "line N: message" or "N:C: message" into a report that shows the code.

use crate::loader::{SourceFile, STRIDE};

// All errors are plain text up to here; this adds the file name, the source line and "^"
pub fn render(path: &str, files: &[SourceFile], error: &str) -> String {
    let (error, calls) = error.split_once("\n\u{1}").unwrap_or((error, ""));
    let (error, calls) = at_the_caller(error, calls);
    let (error, calls) = (error.as_str(), calls.as_str());
    readable(render_error(path, files, error) + &render_calls(files, calls))
}

// The file the compiler writes for pointers and slices (selfhost/Pointers.nw)
const WRITTEN_FOR_POINTERS: usize = crate::loader::LIBRARY + 100;
// And the one for rectangular arrays (selfhost/Grids.nw)
const WRITTEN_FOR_GRIDS: usize = crate::loader::LIBRARY + 101;
// And for "owned Buffer" (selfhost/Owned.nw)
const WRITTEN_FOR_OWNED: usize = crate::loader::LIBRARY + 102;

// An error inside that code is shown at the line of the program that called it,
// and its functions are left out of the list of calls
fn at_the_caller(error: &str, calls: &str) -> (String, String) {
    let same = || (error.to_string(), calls.to_string());
    let Some((line, _, message)) = locate(error) else {
        return same();
    };
    let written = |file: usize| file == WRITTEN_FOR_POINTERS || file == WRITTEN_FOR_GRIDS
        || file == WRITTEN_FOR_OWNED;
    if !written(line / STRIDE) {
        return same();
    }
    let kept: Vec<&str> = calls.split("\n\u{1}")
        .filter(|call| call.rsplit_once('\u{1}')
            .and_then(|(_, at)| at.parse::<usize>().ok())
            .map_or(false, |at| !written(at / STRIDE)))
        .collect();
    let Some(at) = kept.first().and_then(|call| call.rsplit_once('\u{1}')).map(|c| c.1) else {
        return same();
    };
    (format!("line {at}: {message}"), kept.join("\n\u{1}"))
}

// Names the compiler made up, in words. No program can write "#"
fn readable(mut text: String) -> String {
    text = text.replace("get#", "get ").replace("set#", "set ");
    while let Some(start) = text.find("#anonymous") {
        let digits = text[start + "#anonymous".len()..]
            .find(|c: char| !c.is_ascii_digit() && c != '_')
            .map_or(text.len(), |n| start + "#anonymous".len() + n);
        text.replace_range(start..digits, "new class");
    }
    // "add#0" is a copy of "add", and "n#" the box of a parameter "n"
    let mut from = 0;
    while let Some(start) = text[from..].find('#').map(|p| p + from) {
        let named = text[..start].chars().last().map_or(false, |c| c.is_alphanumeric() || c == '_');
        if !named {
            from = start + 1;
            continue;
        }
        let end = text[start + 1..].find(|c: char| !c.is_ascii_digit())
            .map_or(text.len(), |n| start + 1 + n);
        text.replace_range(start..end, "");
        from = start;
    }
    text
}

// "at name (file:line)", shown when more than one function was running
fn render_calls(files: &[SourceFile], calls: &str) -> String {
    let calls: Vec<(&str, usize)> = calls.split("\n\u{1}")
        .filter_map(|c| c.split_once('\u{1}'))
        .filter_map(|(name, line)| Some((name, line.parse().ok()?)))
        .collect();
    if calls.len() < 2 {
        return String::new();
    }
    let mut text = String::new();
    for (name, line) in calls.iter().take(10) {
        // Lines in the standard library are not the user's to read
        let place = files.get(line / STRIDE)
            .map_or("standard library".into(), |f| format!("{}:{}", f.path, line % STRIDE));
        text.push_str(&format!("  at {name} ({place})\n"));
    }
    if calls.len() > 10 {
        text.push_str(&format!("  ... and {} more\n", calls.len() - 10));
    }
    text
}

fn render_error(path: &str, files: &[SourceFile], error: &str) -> String {
    let plain = || format!("{path}: error: {error}\n");
    let Some((line, column, message)) = locate(error) else {
        return plain();
    };
    if let Some(module) = crate::loader::library_name(line) {
        return format!("{module}:{}: error: {message}\n", line % STRIDE);
    }
    // The line number says which file it is in
    let Some(file) = files.get(line / STRIDE) else {
        return plain();
    };
    let (path, source, line) = (&file.path, &file.source, line % STRIDE);
    // A program built with --no-source can still say where
    if source.is_empty() {
        return format!("{path}:{line}: error: {message}\n");
    }
    let Some(text) = line.checked_sub(1).and_then(|i| source.lines().nth(i)) else {
        return plain();
    };

    // Without an exact column, underline the whole statement
    let first = text.chars().take_while(|c| c.is_whitespace()).count() + 1;
    let start = column.unwrap_or(first);
    let mark = match column {
        Some(_) => "^".to_string(),
        None => "~".repeat(text.trim().chars().count().max(1)),
    };
    // Tabs are kept, so the mark stays under the right character
    let padding: String = text.chars()
        .take(start.saturating_sub(1))
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let gutter = " ".repeat(line.to_string().len());

    format!(
        "{path}:{line}:{start}: error: {message}\n\
         {gutter} |\n\
         {line} | {text}\n\
         {gutter} | {padding}{mark}\n"
    )
}

// Takes the line and column back out of the message
// (line, exact column if known, message)
fn locate(error: &str) -> Option<(usize, Option<usize>, &str)> {
    if let Some(rest) = error.strip_prefix("line ") {
        let (line, message) = rest.split_once(": ")?;
        return Some((line.parse().ok()?, None, message));
    }
    let mut parts = error.splitn(3, ':');
    let line = parts.next()?.parse().ok()?;
    let column = parts.next()?.parse().ok()?;
    Some((line, Some(column), parts.next()?.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(source: &str) -> Vec<SourceFile> {
        vec![SourceFile { path: "a.nw".into(), source: source.into() }]
    }

    #[test]
    fn underlines_the_statement() {
        let report = render("a.nw", &one("x\n    var y = 1;"), "line 2: boom");
        assert_eq!(
            report,
            "a.nw:2:5: error: boom\n  |\n2 |     var y = 1;\n  |     ~~~~~~~~~~\n"
        );
    }

    #[test]
    fn points_at_the_exact_column() {
        let report = render("a.nw", &one("abc;"), "1:2: bad");
        assert_eq!(report, "a.nw:1:2: error: bad\n  |\n1 | abc;\n  |  ^\n");
    }

    #[test]
    fn lists_the_calls() {
        let error = "line 2: boom\n\u{1}f\u{1}2\n\u{1}main\u{1}1";
        let report = render("a.nw", &one("a\nb"), error);
        assert!(report.ends_with("  at f (a.nw:2)\n  at main (a.nw:1)\n"), "{report}");
    }

    #[test]
    fn names_the_library_file() {
        let line = crate::loader::LIBRARY * STRIDE + 13;
        let report = render("a.nw", &one(""), &format!("line {line}: boom"));
        assert_eq!(report, "Nawa.Core:13: error: boom\n");
    }

    #[test]
    fn shows_the_caller_of_the_code_for_pointers() {
        let made = WRITTEN_FOR_POINTERS * STRIDE + 7;
        let error = format!("line {made}: boom\n\u{1}get\u{1}{made}\n\u{1}main\u{1}2");
        let report = render("a.nw", &one("a\nb"), &error);
        assert_eq!(report, "a.nw:2:1: error: boom\n  |\n2 | b\n  | ~\n");
    }

    #[test]
    fn keeps_errors_without_a_location() {
        let report = render("a.nw", &one(""), "there is no 'main' function");
        assert_eq!(report, "a.nw: error: there is no 'main' function\n");
    }
}
