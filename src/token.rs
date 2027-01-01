// token.rs: the "words" of Nawa.
//
// The compiler does not read a program letter by letter. First the lexer
// (lexer.rs) cuts the text into tokens, and only then the parser (parser.rs)
// reads the tokens. For example:
//
//     var x = 10;
//
// becomes:  Keyword(Var)  Ident("x")  Assign  Int(10)  Semicolon  Eof
//
// This file only says which kinds of tokens exist. Making them is lexer.rs.

// One variant for every kind of token. Some variants carry a value: Int(10)
// carries the number, Ident("x") carries the name. The others, like Plus,
// say all there is to say by their name.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // A whole number is stored as i64 (64 bits, with a sign). The sign is never
    // part of the token: "-5" is Minus then Int(5).
    // Literals and names
    Int(i64),
    // Too large for an Int but not for an UnsignedInteger64, as "hi * 2 + lo"
    Big(i64, i64),
    Float(f64),
    Decimal(String), // 19.99d
    Str(String),       // Raw text; "${...}" is split later by the parser
    Char(char),
    Ident(String),
    MacroName(String), // e.g. echo!
    // A reserved word ("class", "if", ...). The list is at the end of this file.
    Keyword(Keyword),

    // Operators
    Plus, Minus, Star, Slash, Percent,
    Assign, PlusAssign, MinusAssign, StarAssign, SlashAssign, PercentAssign,
    Amp, Pipe, Caret, Tilde, Shl, Shr, Power,
    AmpAssign, PipeAssign, CaretAssign, ShlAssign, ShrAssign, PowerAssign,
    Eq, NotEq, Less, LessEq, Greater, GreaterEq,
    Dot, DotDot, DotDotLess,
    FatArrow, // =>
    Question, // String?
    Coalesce, // ??
    QuestionDot, // ?.
    // "x |> f" means "f(x)": it lets calls be read from left to right.
    PipeTo,      // |>

    // Punctuation
    Comma, Semicolon, Colon, LParen, RParen, LBracket, RBracket, LBrace, RBrace,
    RawStr(String), // r"C:\new": nothing in it is read as anything else

    // "End of file". The lexer adds it once, at the end. With it the parser can
    // always look at "the next token" without checking if there is one.
    Eof,
}

impl TokenKind {
    // Writes a token as one line of text. The lexer written in Nawa
    // (selfhost/Lexer.nw) must produce exactly the same text, and the test
    // tests/selfhost.rs compares the two, token by token.
    // "nawa tokens" writes this; selfhost/Lexer.nw has to write the same
    pub fn describe(&self) -> String {
        use TokenKind::*;
        match self {
            Int(v) => format!("Int {v}"),
            Big(hi, lo) => format!("Big {hi} {lo}"),
            Float(v) => format!("Float {v:?}"),
            Decimal(text) => format!("Decimal {text}"),
            Str(text) => format!("Str {}", one_line(text)),
            RawStr(text) => format!("RawStr {}", one_line(text)),
            Char(c) => format!("Char {}", one_line(&c.to_string())),
            Ident(name) => format!("Ident {name}"),
            MacroName(name) => format!("MacroName {name}"),
            Keyword(crate::token::Keyword::SelfKw) => "Keyword self".into(),
            Keyword(word) => format!("Keyword {}", format!("{word:?}").to_lowercase()),
            // All the operators and punctuation: the name of the variant is the text.
            symbol => format!("{symbol:?}"),
        }
    }
}

// A string token may hold real new lines. Printed as they are, one token would
// take several lines, so they are written as "\n" and the like.
// A text on one line: the new lines, the tabs and "\" are written as escapes
pub fn one_line(text: &str) -> String {
    let mut made = String::new();
    for c in text.chars() {
        match c {
            '\\' => made.push_str("\\\\"),
            '\n' => made.push_str("\\n"),
            '\r' => made.push_str("\\r"),
            '\t' => made.push_str("\\t"),
            c if (c as u32) < 32 => made.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => made.push(c),
        }
    }
    made
}

// A token and where it starts in the source. Line and column are used only to
// say where a mistake is.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

// A Rust macro (code that writes code). Each keyword is written only once,
// below, as  Variant => "text". From that one list the macro makes both:
//   1. the enum "Keyword"
//   2. the function "Keyword::lookup", which finds the keyword of a word
// So the two can never disagree. To add a keyword, add one entry below.
macro_rules! keywords {
    ($($variant:ident => $text:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub enum Keyword { $($variant),* }

        impl Keyword {
            pub fn lookup(text: &str) -> Option<Keyword> {
                match text {
                    $($text => Some(Keyword::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

keywords! {
    And => "and", As => "as", Break => "break", Class => "class",
    Const => "const", Continue => "continue", Define => "define", Do => "do",
    Else => "else", End => "end", Ensures => "ensures", Enum => "enum",
    False => "false", For => "for", Function => "function", If => "if",
    Implements => "implements", Import => "import", In => "in",
    Inherits => "inherits", Is => "is", Interface => "interface", Invariant => "invariant",
    Macro => "macro", New => "new", Not => "not", Null => "null", Of => "of", Old => "old",
    Open => "open", Or => "or", Override => "override", Package => "package",
    Private => "private", Public => "public", Requires => "requires",
    Result => "result", Return => "return", SelfKw => "self",
    Static => "static", Super => "super", Then => "then", True => "true",
    Var => "var", While => "while",
    // Reserved for future versions
    When => "when", Default => "default", Match => "match", Case => "case", Record => "record",
    Struct => "struct", Test => "test", Throws => "throws", Try => "try",
    Catch => "catch", Assert => "assert", Throw => "throw", Async => "async", Await => "await",
}
