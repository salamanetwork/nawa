#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals and names
    Int(i64),
    Float(f64),
    Decimal(String), // 19.99d
    Str(String),       // Raw text; "${...}" is split later by the parser
    Char(char),
    Ident(String),
    MacroName(String), // e.g. echo!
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
    PipeTo,      // |>

    // Punctuation
    Comma, Semicolon, Colon, LParen, RParen, LBracket, RBracket, LBrace, RBrace,
    RawStr(String), // r"C:\new": nothing in it is read as anything else

    Eof,
}

impl TokenKind {
    // "nawa tokens" writes this; selfhost/Lexer.nw has to write the same
    pub fn describe(&self) -> String {
        use TokenKind::*;
        match self {
            Int(v) => format!("Int {v}"),
            Float(v) => format!("Float {v:?}"),
            Decimal(text) => format!("Decimal {text}"),
            Str(text) => format!("Str {}", one_line(text)),
            RawStr(text) => format!("RawStr {}", one_line(text)),
            Char(c) => format!("Char {}", one_line(&c.to_string())),
            Ident(name) => format!("Ident {name}"),
            MacroName(name) => format!("MacroName {name}"),
            Keyword(crate::token::Keyword::SelfKw) => "Keyword self".into(),
            Keyword(word) => format!("Keyword {}", format!("{word:?}").to_lowercase()),
            symbol => format!("{symbol:?}"),
        }
    }
}

// A text on one line: the new lines, the tabs and "\" are written as escapes
fn one_line(text: &str) -> String {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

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
