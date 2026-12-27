// The text of a String. Characters are counted once, so "length" and "s[i]"
// do not walk the whole text each time.
use std::cell::OnceCell;
use std::ops::Deref;
use std::rc::Rc;

// Strings never change, so the positions are computed at most once
#[derive(Debug)]
struct Inner {
    bytes: Box<str>,
    // Where each character starts; empty when every character is one byte
    starts: OnceCell<Box<[usize]>>,
}

#[derive(Debug, Clone)]
pub struct Text(Rc<Inner>);

impl Text {
    fn starts(&self) -> &[usize] {
        self.0.starts.get_or_init(|| {
            if self.0.bytes.is_ascii() {
                Box::default()
            } else {
                self.0.bytes.char_indices().map(|(at, _)| at).collect()
            }
        })
    }

    /// The number of characters
    pub fn count(&self) -> usize {
        match self.starts().len() {
            0 => self.0.bytes.len(),
            many => many,
        }
    }

    // The byte where character "index" starts, or the end of the text
    fn byte_of(&self, index: usize) -> usize {
        let starts = self.starts();
        if starts.is_empty() {
            index.min(self.0.bytes.len())
        } else {
            starts.get(index).copied().unwrap_or(self.0.bytes.len())
        }
    }

    pub fn char_at(&self, index: usize) -> Option<char> {
        self.0.bytes[self.byte_of(index)..].chars().next()
    }

    /// The characters from "start" up to, not including, "end"
    pub fn part(&self, start: usize, end: usize) -> Text {
        Text::from(&self.0.bytes[self.byte_of(start)..self.byte_of(end)])
    }
}

impl From<String> for Text {
    fn from(text: String) -> Text {
        Text(Rc::new(Inner { bytes: text.into(), starts: OnceCell::new() }))
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text::from(text.to_string())
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0.bytes
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        self.0.bytes == other.0.bytes
    }
}

impl Eq for Text {}

impl std::hash::Hash for Text {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.bytes.hash(state);
    }
}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Text) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    fn cmp(&self, other: &Text) -> std::cmp::Ordering {
        self.0.bytes.cmp(&other.0.bytes)
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_cuts_by_characters() {
        for source in ["", "Nawa", "نوى lang ✓", "a😀b"] {
            let text = Text::from(source);
            let characters: Vec<char> = source.chars().collect();
            assert_eq!(text.count(), characters.len(), "{source}");
            for i in 0..=characters.len() {
                assert_eq!(text.char_at(i), characters.get(i).copied(), "{source} {i}");
                for j in i..=characters.len() {
                    let expected: String = characters[i..j].iter().collect();
                    assert_eq!(&*text.part(i, j), expected, "{source} {i}..{j}");
                }
            }
        }
    }
}
