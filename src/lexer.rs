// lexer.rs: turns the text of a program into a list of tokens (see token.rs).
//
// It is a "hand written" lexer: it looks at the next one, two or three
// characters, decides what kind of token starts there, and reads until that
// token ends. Then it starts again, until the text is finished.
//
// It does not know the grammar: "var var = = ;" is fine here. Finding that it
// makes no sense is the work of the parser.

use crate::token::{Keyword, Token, TokenKind};

// A mistake the lexer found, such as a string that is never closed.
#[derive(Debug, PartialEq)]
pub struct LexError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

// The state of the lexer. The source is kept as a list of characters, not as a
// String, because a Rust String is bytes (UTF-8): taking "the 5th character"
// of it would be slow, and an Arabic letter takes two bytes.
pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Lexer { chars: source.chars().collect(), pos: 0, line: 1, column: 1 }
    }

    // Every file of a program gets its own range of line numbers (file number *
    // STRIDE + line). So one number says both which file and which line.
    /// Starts the line numbers somewhere else (each file has its own range)
    pub fn at_line(mut self, line: usize) -> Self {
        self.line = line;
        self
    }

    // The main loop: skip what means nothing, then read one token. The first one
    // or two characters are enough to know which kind of token it is.
    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_trivia()?;
            let (line, column) = (self.line, self.column);
            // One more line would read as a line of the next file
            if line % crate::sources::STRIDE == 0 {
                return Err(self.error("a file may have at most 999999 lines"));
            }
            let kind = match self.peek(0) {
                None => TokenKind::Eof,
                // The order matters: r"..." must be tested before words, or "r" would be read
                // as a name.
                Some('r') if self.peek(1) == Some('"') => self.raw()?,
                Some(c) if c.is_alphabetic() || c == '_' => self.word(),
                Some(c) if c.is_ascii_digit() => self.number()?,
                Some('"') if self.peek(1) == Some('"') && self.peek(2) == Some('"') => {
                    self.text_block(false)?
                }
                Some('"') => self.string()?,
                Some('\'') => self.character()?,
                Some(_) => self.symbol()?,
            };
            let done = kind == TokenKind::Eof;
            tokens.push(Token { kind, line, column });
            if done {
                return Ok(tokens);
            }
        }
    }

    // Looks at a character without taking it. peek(0) is the next one, peek(1) the
    // one after it. "None" means we are past the end.
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    // Takes the next character, and keeps the line and column up to date. All
    // reading goes through here, so the position is always right.
    fn advance(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn error(&self, message: impl Into<String>) -> LexError {
        LexError { message: message.into(), line: self.line, column: self.column }
    }

    // "Trivia" is what the parser never needs to see: spaces, new lines,
    // // comments and /* comments */. It loops because several may follow
    // each other.
    // Whitespace and comments
    fn skip_trivia(&mut self) -> Result<(), LexError> {
        loop {
            match (self.peek(0), self.peek(1)) {
                // '\u{feff}' is the BOM that some Windows editors add
                (Some(c), _) if c.is_whitespace() || c == '\u{feff}' => {
                    self.advance();
                }
                (Some('/'), Some('/')) => {
                    while !matches!(self.peek(0), None | Some('\n')) {
                        self.advance();
                    }
                }
                (Some('/'), Some('*')) => {
                    // The error is made now, while the position is at the "/*", and only used if
                    // the end is never found. So the message points at where the comment opened.
                    let start = self.error("unterminated block comment");
                    self.advance();
                    self.advance();
                    while !(self.peek(0) == Some('*') && self.peek(1) == Some('/')) {
                        if self.advance().is_none() {
                            return Err(start);
                        }
                    }
                    self.advance();
                    self.advance();
                }
                _ => return Ok(()),
            }
        }
    }

    // A word starts with a letter or "_" and goes on with letters, digits or "_".
    // "Letter" is any Unicode letter, so Arabic names work too.
    // Identifiers, keywords and macro names
    fn word(&mut self) -> TokenKind {
        let mut text = String::new();
        while let Some(c) = self.peek(0) {
            if !(c.is_alphanumeric() || c == '_') {
                break;
            }
            text.push(c);
            self.advance();
        }
        // "echo!" is a macro name, but "a!=b" is a comparison
        if self.peek(0) == Some('!') && self.peek(1) != Some('=') {
            self.advance();
            text.push('!');
            return TokenKind::MacroName(text);
        }
        match Keyword::lookup(&text) {
            Some(k) => TokenKind::Keyword(k),
            None => TokenKind::Ident(text),
        }
    }

    // Reads digits of base 2, 10 or 16 into "text". "_" is allowed only between two
    // digits (1_000_000) and is not kept.
    // Digits of one base; "_" may stand between two of them
    fn digits(&mut self, text: &mut String, base: u32) -> Result<(), LexError> {
        let start = text.len();
        while let Some(c) = self.peek(0).filter(|c| c.is_digit(base) || *c == '_') {
            if c == '_' {
                let next_is_digit = self.peek(1).map_or(false, |n| n.is_digit(base));
                if text.len() == start || !next_is_digit {
                    return Err(self.error("'_' goes between two digits"));
                }
            } else {
                text.push(c);
            }
            self.advance();
        }
        if text.len() == start {
            return Err(self.error("a digit is missing"));
        }
        Ok(())
    }

    // Numbers: 42, 0xFF, 0b101, 2.5, 19.99d. First find the base, then the digits,
    // then see if there is a fraction or the Decimal "d".
    fn number(&mut self) -> Result<TokenKind, LexError> {
        let mut text = String::new();
        let base = match (self.peek(0), self.peek(1)) {
            (Some('0'), Some('x')) => 16,
            (Some('0'), Some('b')) => 2,
            _ => 10,
        };
        if base != 10 {
            self.advance();
            self.advance();
            self.digits(&mut text, base)?;
            if self.peek(0).map_or(false, |c| c.is_alphanumeric()) {
                return Err(self.error("this is not a digit of the number"));
            }
            return i64::from_str_radix(&text, base)
                .map(TokenKind::Int)
                .map_err(|_| self.error("integer is too large"));
        }
        self.digits(&mut text, 10)?;
        // "1..3" is a range: the first "." must not be eaten as part of the number.
        // That is why the character after the dot must be a digit.
        // A dot starts a fraction only if a digit follows, so "1..3" still works
        let is_float = self.peek(0) == Some('.')
            && self.peek(1).map_or(false, |c| c.is_ascii_digit());
        if is_float {
            self.advance();
            text.push('.');
            self.digits(&mut text, 10)?;
        }
        // An exponent: "e" or "E", an optional sign, and digits. Without a digit
        // the "e" is not part of the number
        let mut is_float = is_float;
        if matches!(self.peek(0), Some('e' | 'E')) {
            let signed = matches!(self.peek(1), Some('+' | '-'));
            let first = self.peek(if signed { 2 } else { 1 });
            if first.map_or(false, |c| c.is_ascii_digit()) {
                let zero = text.chars().all(|c| c == '0' || c == '.');
                self.advance();
                text.push('e');
                if signed && self.advance() == Some('-') {
                    text.push('-');
                }
                self.digits(&mut text, 10)?;
                is_float = true;
                let value: f64 = text.parse().map_err(|_| self.error("invalid float"))?;
                if value == 0.0 && !zero {
                    return Err(self.error("this Float is too small to be told from 0"));
                }
                if !value.is_finite() {
                    return Err(self.error("this Float is too large"));
                }
                let alone = !self.peek(1).map_or(false, |c| c.is_alphanumeric() || c == '_');
                if self.peek(0) == Some('d') && alone {
                    return Err(self.error("a Decimal takes no exponent"));
                }
            }
        }
        // "5d" is a Decimal, but in "5do" the "d" belongs to the next word.
        // "d" right after the digits makes a Decimal
        let alone = !self.peek(1).map_or(false, |c| c.is_alphanumeric() || c == '_');
        if self.peek(0) == Some('d') && alone {
            self.advance();
            return match crate::decimal::Decimal::parse(&text) {
                Some(_) => Ok(TokenKind::Decimal(text)),
                None => Err(self.error("this Decimal has too many digits")),
            };
        }
        if is_float {
            let value: f64 = text.parse().map_err(|_| self.error("invalid float"))?;
            if !value.is_finite() {
                return Err(self.error("this Float is too large"));
            }
            Ok(TokenKind::Float(value))
        } else {
            match (text.parse(), text.parse::<u64>()) {
                (Ok(value), _) => Ok(TokenKind::Int(value)),
                (_, Ok(value)) => Ok(TokenKind::Big((value / 2) as i64, (value % 2) as i64)),
                _ => Err(self.error("integer is too large")),
            }
        }
    }

    // Raw strings: what you write is what you get. Useful for Windows paths.
    // r"..." on one line, or r""" as a block: a "\" or "${" is itself
    fn raw(&mut self) -> Result<TokenKind, LexError> {
        self.advance(); // r
        if self.peek(1) == Some('"') && self.peek(2) == Some('"') {
            return self.text_block(true);
        }
        self.advance(); // "
        let mut text = String::new();
        loop {
            match self.advance() {
                Some('"') => return Ok(TokenKind::RawStr(text)),
                Some('\n') | None => return Err(self.error("unterminated string")),
                Some(c) => text.push(c),
            }
        }
    }

    // Reads the "{41}" of "\u{41}": up to 6 hex digits, the number of a Unicode
    // character.
    // "\u{1F600}": a character by its number
    fn code_point(&mut self) -> Result<char, LexError> {
        if self.advance() != Some('{') {
            return Err(self.error("write the number as \\u{41}"));
        }
        let mut digits = String::new();
        loop {
            match self.advance() {
                Some('}') => break,
                Some(c) if c.is_ascii_hexdigit() && digits.len() < 6 => digits.push(c),
                _ => return Err(self.error("write the number as \\u{41}")),
            }
        }
        u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32)
            .ok_or_else(|| self.error("there is no character with this number"))
    }

    // The "\" was already taken; this reads what follows and gives the real
    // character it stands for.
    fn escape(&mut self) -> Result<char, LexError> {
        match self.advance() {
            Some('e') => Ok('\u{1b}'),
            Some('0') => Ok('\0'),
            Some('u') => self.code_point(),
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('"') => Ok('"'),
            Some('\'') => Ok('\''),
            Some('\\') => Ok('\\'),
            _ => Err(self.error("unknown escape sequence")),
        }
    }

    // An ordinary "..." string. Inside it, "${...}" holds code. The lexer does not
    // read that code: it copies it as it is into the string, and the parser reads
    // it later. The lexer only has to find where the code ends.
    fn string(&mut self) -> Result<TokenKind, LexError> {
        let start = self.error("unterminated string");
        self.advance(); // opening quote
        // The parser looks for code where "$" meets "{". One made by an escape
        // ("\u{24}{") is text, so the two must not meet there: "plain" is the
        // text as it is, and "text" writes that "$" as code giving it
        let mut text = String::new();
        let mut plain = String::new();
        let (mut code, mut hidden, mut dollar) = (false, false, false);
        loop {
            let c = match self.advance() {
                Some('"') => break,
                Some('\n') | None => return Err(start),
                Some(c) => c,
            };
            let starts = c == '$' && self.peek(0) == Some('{');
            let found = if c == '\\' { self.escape()? } else { c };
            if dollar {
                if found == '{' {
                    text.push_str("${'$'}");
                    hidden = true;
                } else {
                    text.push('$');
                }
                dollar = false;
            }
            if starts {
                self.advance();
                text.push_str("${");
                code = true;
                if !self.code_in_string(&mut text, false) {
                    return Err(start);
                }
            } else {
                plain.push(found);
                if found == '$' {
                    dollar = true;
                } else {
                    text.push(found);
                }
            }
        }
        if dollar {
            text.push('$');
        }
        Ok(if hidden && !code { TokenKind::RawStr(plain) } else { TokenKind::Str(text) })
    }

    // Finds the "}" that closes a "${". It counts "{" and "}" (depth) because the
    // code may have its own, and it skips over strings because a "}" inside a
    // string does not close anything. Example:  "${ name("}") }"  
    // What is between "${" and its "}" is code: it may hold strings of its own.
    // False if the line ends first
    // "lines": whether the code may go on to the next line, as in a text block
    fn code_in_string(&mut self, text: &mut String, lines: bool) -> bool {
        let mut depth = 0;
        loop {
            let Some(c) = self.advance() else {
                return false;
            };
            match c {
                '\n' if !lines => return false,
                // As outside "${...}", for programs that write \" here
                '\\' => match self.escape() {
                    Ok(c) => text.push(c),
                    Err(_) => return false,
                },
                '"' | '\'' => {
                    text.push(c);
                    if !self.string_in_code(text, c) {
                        return false;
                    }
                }
                _ => {
                    text.push(c);
                    match c {
                        '{' => depth += 1,
                        '}' if depth == 0 => return true,
                        '}' => depth -= 1,
                        _ => {}
                    }
                }
            }
        }
    }

    // A string inside the code of a string. It may have "${" again, so this and
    // "code_in_string" call each other (recursion).
    // A string or Char inside "${...}", kept as written: it is read again later
    fn string_in_code(&mut self, text: &mut String, quote: char) -> bool {
        loop {
            let Some(c) = self.advance() else {
                return false;
            };
            text.push(c);
            match c {
                '\n' => return false,
                '\\' => match self.advance() {
                    Some('\n') | None => return false,
                    Some(escaped) => text.push(escaped),
                },
                '$' if quote == '"' && self.peek(0) == Some('{') => {
                    self.advance();
                    text.push('{');
                    if !self.code_in_string(text, false) {
                        return false;
                    }
                }
                c if c == quote => return true,
                _ => {}
            }
        }
    }

    // Multi-line strings. It works in two passes:
    //   1. read the lines until the closing quotes; the spaces before them are
    //      the "indent"
    //   2. remove that indent from every line, then handle the escapes
    // The indent is only known at the end, which is why one pass is not enough.
    // """ on a line of its own ... """: the spaces before the closing quotes
    // are taken off every line. "\r\n" counts as "\n".
    fn text_block(&mut self, raw: bool) -> Result<TokenKind, LexError> {
        let start = self.error("unterminated multi-line string");
        for _ in 0..3 {
            self.advance();
        }
        while matches!(self.peek(0), Some(' ' | '\t' | '\r')) {
            self.advance();
        }
        if self.advance() != Some('\n') {
            return Err(self.error("the text starts on the line after \"\"\""));
        }
        // Where the closing quotes are, and the space before them
        let mut lines: Vec<(String, usize)> = Vec::new(); // Text and line number
        let indent = loop {
            let mut indent = String::new();
            while let Some(c @ (' ' | '\t')) = self.peek(0) {
                indent.push(c);
                self.advance();
            }
            if (0..3).all(|i| self.peek(i) == Some('"')) {
                for _ in 0..3 {
                    self.advance();
                }
                break indent;
            }
            let number = self.line;
            let mut text = indent;
            loop {
                match self.peek(0) {
                    None => return Err(start),
                    Some('\n') => {
                        self.advance();
                        break;
                    }
                    Some('\r') if self.peek(1) == Some('\n') => {
                        self.advance();
                    }
                    // Escapes are read after the indentation is removed
                    Some('\\') if !raw => {
                        self.advance();
                        text.push('\\');
                        match self.advance() {
                            Some('\n') | None => return Err(self.error("unknown escape sequence")),
                            Some(c) => text.push(c),
                        }
                    }
                    Some(c) => {
                        text.push(c);
                        self.advance();
                    }
                }
            }
            lines.push((text, number));
        };
        let mut joined = Joined::default();
        let columns = indent.chars().count();
        for (i, (line, number)) in lines.iter().enumerate() {
            if i > 0 {
                joined.add('\n', false);
            }
            let rest = match line.strip_prefix(&indent) {
                Some(rest) => rest,
                None if line.trim().is_empty() => "",
                None => {
                    let message = "this line has less space before it than the closing \"\"\"";
                    return Err(LexError { message: message.into(), line: *number, column: 1 });
                }
            };
            if raw {
                rest.chars().for_each(|c| joined.add(c, false));
            } else {
                joined.unescape(rest).map_err(|(message, at)| {
                    LexError { message: message.into(), line: *number, column: columns + at + 1 }
                })?;
            }
        }
        Ok(joined.finish(raw))
    }

    // 'a' or '\n': exactly one character between single quotes.
    fn character(&mut self) -> Result<TokenKind, LexError> {
        self.advance(); // opening quote
        let c = match self.advance() {
            Some('\\') => self.escape()?,
            Some(c) if c != '\'' && c != '\n' => c,
            _ => return Err(self.error("invalid char literal")),
        };
        if self.advance() != Some('\'') {
            return Err(self.error("char literal must hold one character"));
        }
        Ok(TokenKind::Char(c))
    }

    // Operators and punctuation. It looks at three characters and tries the longest
    // match first: "**=" must win over "**", and "**" over "*". So in the list
    // below the order is important.
    fn symbol(&mut self) -> Result<TokenKind, LexError> {
        use TokenKind::*;
        // Longest match first: 3 characters, then 2, then 1
        let a = self.peek(0);
        let b = self.peek(1);
        let c = self.peek(2);
        let (kind, length) = match (a, b, c) {
            (Some('.'), Some('.'), Some('<')) => (DotDotLess, 3),
            (Some('<'), Some('<'), Some('=')) => (ShlAssign, 3),
            (Some('>'), Some('>'), Some('=')) => (ShrAssign, 3),
            (Some('*'), Some('*'), Some('=')) => (PowerAssign, 3),
            (Some('<'), Some('<'), _) => (Shl, 2),
            (Some('>'), Some('>'), _) => (Shr, 2),
            (Some('*'), Some('*'), _) => (Power, 2),
            (Some('&'), Some('='), _) => (AmpAssign, 2),
            (Some('|'), Some('='), _) => (PipeAssign, 2),
            (Some('^'), Some('='), _) => (CaretAssign, 2),
            (Some('&'), _, _) => (Amp, 1),
            (Some('|'), Some('>'), _) => (PipeTo, 2),
            (Some('|'), _, _) => (Pipe, 1),
            (Some('^'), _, _) => (Caret, 1),
            (Some('~'), _, _) => (Tilde, 1),
            (Some('.'), Some('.'), _) => (DotDot, 2),
            (Some('='), Some('='), _) => (Eq, 2),
            (Some('='), Some('>'), _) => (FatArrow, 2),
            (Some('!'), Some('='), _) => (NotEq, 2),
            (Some('<'), Some('='), _) => (LessEq, 2),
            (Some('>'), Some('='), _) => (GreaterEq, 2),
            (Some('+'), Some('='), _) => (PlusAssign, 2),
            (Some('-'), Some('='), _) => (MinusAssign, 2),
            (Some('*'), Some('='), _) => (StarAssign, 2),
            (Some('/'), Some('='), _) => (SlashAssign, 2),
            (Some('%'), Some('='), _) => (PercentAssign, 2),
            (Some('+'), _, _) => (Plus, 1),
            (Some('-'), _, _) => (Minus, 1),
            (Some('*'), _, _) => (Star, 1),
            (Some('/'), _, _) => (Slash, 1),
            (Some('%'), _, _) => (Percent, 1),
            (Some('='), _, _) => (Assign, 1),
            (Some('<'), _, _) => (Less, 1),
            (Some('>'), _, _) => (Greater, 1),
            (Some('.'), _, _) => (Dot, 1),
            (Some(','), _, _) => (Comma, 1),
            (Some(';'), _, _) => (Semicolon, 1),
            (Some(':'), _, _) => (Colon, 1),
            (Some('?'), Some('?'), _) => (Coalesce, 2),
            (Some('?'), Some('.'), _) => (QuestionDot, 2),
            (Some('?'), _, _) => (Question, 1),
            (Some('('), _, _) => (LParen, 1),
            (Some(')'), _, _) => (RParen, 1),
            (Some('['), _, _) => (LBracket, 1),
            (Some(']'), _, _) => (RBracket, 1),
            (Some('{'), _, _) => (LBrace, 1),
            (Some('}'), _, _) => (RBrace, 1),
            // Libraries for C are the business of the front end written in
            // NAWA alone: say so, rather than "unexpected character"
            (Some('@'), Some('e'), Some('x')) => {
                let why = "'@export' is not supported by the legacy front end: build a library with \
                           the front end written in NAWA";
                return Err(self.error(why.to_string()));
            }
            _ => {
                return Err(self.error(format!("unexpected character {:?}", a.unwrap_or(' '))))
            }
        };
        for _ in 0..length {
            self.advance();
        }
        Ok(kind)
    }
}

// Used by the parser when it splits "a ${b} c": it gives the position (in
// bytes) of the "}" that ends the code, using the same rules as the lexer.
// Where in "code" the "}" that ends a "${" is
pub fn closing_brace(code: &str) -> Option<usize> {
    let mut lexer = Lexer::new(code);
    if !lexer.code_in_string(&mut String::new(), true) {
        return None;
    }
    let before = lexer.pos - 1;
    Some(code.chars().take(before).map(char::len_utf8).sum())
}

// Small tests of the tricky cases. Run them with: cargo test
// The content of a text block as it is put together. The parser looks for code
// where "$" meets "{": one made by an escape is text, so there the two are kept
// apart ("made" writes that "$" as code giving it; "plain" is the text as it is)
#[derive(Default)]
struct Joined {
    made: String,
    plain: String,
    code: bool,
    hidden: bool,
    dollar: Option<bool>, // A "$" waiting to see what follows; true: an escape
}

impl Joined {
    fn add(&mut self, c: char, escaped: bool) {
        self.plain.push(c);
        match self.dollar.take() {
            Some(first) if c == '{' && (first || escaped) => {
                self.made.push_str("${'$'}");
                self.hidden = true;
            }
            Some(_) => {
                self.made.push('$');
                self.code |= c == '{';
            }
            None => {}
        }
        if c == '$' {
            self.dollar = Some(escaped);
        } else {
            self.made.push(c);
        }
    }

    // The escapes of one line. A mistake is given with the place of its "\"
    fn unescape(&mut self, line: &str) -> Result<(), (&'static str, usize)> {
        let mut chars = line.chars().enumerate();
        while let Some((at, c)) = chars.next() {
            if c != '\\' {
                self.add(c, false);
                continue;
            }
            let found = match chars.next().map(|(_, c)| c) {
                Some('e') => '\u{1b}',
                Some('0') => '\0',
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(c @ ('"' | '\'' | '\\')) => c,
                Some('u') => {
                    let form = ("write the number as \\u{41}", at);
                    if chars.next().map(|(_, c)| c) != Some('{') {
                        return Err(form);
                    }
                    let mut digits = String::new();
                    loop {
                        match chars.next() {
                            Some((_, '}')) => break,
                            Some((_, c)) if c.is_ascii_hexdigit() && digits.len() < 6 => digits.push(c),
                            _ => return Err(form),
                        }
                    }
                    u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32)
                        .ok_or(("there is no character with this number", at))?
                }
                _ => return Err(("unknown escape sequence", at)),
            };
            self.add(found, true);
        }
        Ok(())
    }

    fn finish(mut self, raw: bool) -> TokenKind {
        if self.dollar.take().is_some() {
            self.made.push('$');
        }
        if raw || self.hidden && !self.code {
            TokenKind::RawStr(self.plain)
        } else {
            TokenKind::Str(self.made)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        Lexer::new(source).tokenize().unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn range_is_not_a_float() {
        assert_eq!(kinds("1..3"), vec![Int(1), DotDot, Int(3), Eof]);
        assert_eq!(kinds("0..<10"), vec![Int(0), DotDotLess, Int(10), Eof]);
        assert_eq!(kinds("2.5"), vec![Float(2.5), Eof]);
    }

    #[test]
    fn macro_name_and_not_equal() {
        assert_eq!(kinds("echo!")[0], MacroName("echo!".into()));
        assert_eq!(kinds("a!=b")[1], NotEq);
    }

    #[test]
    fn multi_line_strings() {
        let block = "\"\"\"\r\n    one\r\n      two \\t\"\r\n\r\n    \"\"\";";
        assert_eq!(kinds(block), vec![Str("one\n  two \t\"\n".into()), Semicolon, Eof]);
        assert_eq!(kinds("\"\"\"\n\"\"\""), vec![Str("".into()), Eof]);
        assert_eq!(kinds("\"\" \"a\""), vec![Str("".into()), Str("a".into()), Eof]);
        for bad in ["\"\"\"x\"\"\"", "\"\"\"\nabc", "\"\"\"\n a\n    \"\"\"", "\"\"\"\n\\q\n\"\"\""] {
            assert!(Lexer::new(bad).tokenize().is_err(), "{bad}");
        }
    }

    #[test]
    fn numbers_in_other_forms() {
        assert_eq!(kinds("1_000_000 0xFF 0b1010"), vec![Int(1_000_000), Int(255), Int(10), Eof]);
        assert_eq!(kinds("1_000.5"), vec![Float(1000.5), Eof]);
        for bad in ["1__0", "1_", "0x_1", "0x", "0b12", "0xFFFFFFFFFFFFFFFF", "0x1G"] {
            assert!(Lexer::new(bad).tokenize().is_err(), "{bad}");
        }
    }

    #[test]
    fn reports_unterminated_string() {
        let error = Lexer::new("var x = \"abc").tokenize().unwrap_err();
        assert_eq!((error.line, error.column), (1, 9));
    }
}
