//! Token 定义 - 所有词法单元的类型

use crate::base::Span;
use std::fmt;

/// 四态逻辑值
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Logic {
    Zero,   // 0
    One,    // 1
    X,      // X (未知)
    Z,      // Z (高阻)
}

impl Logic {
    pub fn as_char(&self) -> char {
        match self {
            Logic::Zero => '0',
            Logic::One => '1',
            Logic::X => 'X',
            Logic::Z => 'Z',
        }
    }

    pub fn from_char(c: char) -> Option<Self> {
        match c {
            '0' => Some(Logic::Zero),
            '1' => Some(Logic::One),
            'x' | 'X' => Some(Logic::X),
            'z' | 'Z' => Some(Logic::Z),
            _ => None,
        }
    }

    pub fn is_determined(&self) -> bool {
        matches!(self, Logic::Zero | Logic::One)
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Logic::X | Logic::Z)
    }
}

impl fmt::Display for Logic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

/// 数字字面量的类型
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberKind {
    Binary(String),
    Octal(String),
    Decimal(String),
    Hex(String),
    Real(String),
    Unknown,
}

impl NumberKind {
    pub fn width(&self) -> Option<usize> {
        match self {
            NumberKind::Binary(s) => Some(s.len()),
            NumberKind::Octal(s) => Some(s.len() * 3),
            NumberKind::Decimal(s) => Some(s.len()),
            NumberKind::Hex(s) => Some(s.len() * 4),
            NumberKind::Real(_) => None,
            NumberKind::Unknown => None,
        }
    }

    pub fn has_unknown(&self) -> bool {
        match self {
            NumberKind::Binary(s) => s.contains('x') || s.contains('X') || s.contains('z') || s.contains('Z'),
            NumberKind::Octal(s) => s.contains('x') || s.contains('X') || s.contains('z') || s.contains('Z'),
            NumberKind::Decimal(s) => s.contains('x') || s.contains('X') || s.contains('z') || s.contains('Z'),
            NumberKind::Hex(s) => s.contains('x') || s.contains('X') || s.contains('z') || s.contains('Z'),
            _ => false,
        }
    }

    pub fn digits(&self) -> &str {
        match self {
            NumberKind::Binary(s) => s,
            NumberKind::Octal(s) => s,
            NumberKind::Decimal(s) => s,
            NumberKind::Hex(s) => s,
            NumberKind::Real(s) => s,
            NumberKind::Unknown => "",
        }
    }
}

impl fmt::Display for NumberKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NumberKind::Binary(s) => write!(f, "2'b{}", s),
            NumberKind::Octal(s) => write!(f, "8'o{}", s),
            NumberKind::Decimal(s) => write!(f, "{}", s),
            NumberKind::Hex(s) => write!(f, "16'h{}", s),
            NumberKind::Real(s) => write!(f, "{}", s),
            NumberKind::Unknown => write!(f, "<unknown>"),
        }
    }
}

/// Token 类型
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // ============ 关键字 - Verilog (IEEE 1364) ============

    Module,
    Endmodule,
    Primitive,
    Endprimitive,
    Always,
    AssignKeyword,        // assign (关键字)
    Deassign,
    Force,
    Release,
    Initial,
    Final,
    Begin,
    End,
    Fork,
    Join,
    If,
    Else,
    Case,
    Casex,
    Casez,
    Endcase,
    Default,
    For,
    Forever,
    Repeat,
    While,
    Wait,
    Return,
    Break,
    Continue,
    Disable,
    Function,
    Endfunction,
    Task,
    Endtask,
    Specify,
    Endspecific,
    Generate,
    Endgenerate,
    Specparam,
    Parameter,
    Localparam,
    Defparam,
    Input,
    Output,
    Inout,
    Wire,
    Tri,
    Tri0,
    Tri1,
    Triand,
    Trior,
    Trireg,
    Reg,
    Integer,
    Real,
    Realtime,
    Time,
    Event,
    Supply0,
    Supply1,
    Signed,
    Unsigned,
    Scalar,
    Vectored,
    Weak0,
    Weak1,
    Highz0,
    Highz1,
    Large,
    Medium,
    Small,
    Pull0,
    Pull1,
    Rcmos,
    Rpmos,
    Rtran,
    Rtranif0,
    Rtranif1,
    Cmos,
    Pmos,
    Nmos,
    Tran,
    Tranif0,
    Tranif1,
    Nand,
    Nor,
    PrimitiveOr,        // or 原语
    PrimitiveXnor,      // xnor 原语
    PrimitiveXor,       // xor 原语
    PrimitiveAnd,       // and 原语
    PrimitiveNot,       // not 原语
    Buf,
    Bufif0,
    Bufif1,
    Notif0,
    Notif1,
    Pullup,
    Pulldown,

    // ============ 关键字 - SystemVerilog (IEEE 1800) ============

    Class,
    Endclass,
    Interface,
    Endinterface,
    Package,
    Endpackage,
    Import,
    Export,
    Logic,
    Bit,
    Byte,
    Int,
    LongInt,
    ShortInt,
    Struct,
    Union,
    Enum,
    Typedef,
    Const,
    Let,
    AlwaysComb,
    AlwaysLatch,
    AlwaysFf,
    Do,
    Foreach,
    Inside,
    Matches,
    Unique,
    Unique0,
    Priority,
    Rand,
    Randc,
    Constraint,
    Randomize,
    PreRandomize,
    PostRandomize,
    Super,
    This,
    Void,
    Null,
    New,
    Ref,
    Static,
    Automatic,
    Local,
    Protected,
    Virtual,
    Abstract,
    Extends,
    Implements,
    InterfaceClass,
    Type,
    Is,
    Cover,
    Covergroup,
    Endgroup,
    Coverpoint,
    Cross,
    Bins,
    Illegals,
    Iff,
    With,
    Sample,
    Sequence,
    Property,
    Assert,
    Assume,
    Expect,
    Eventually,
    Until,
    SUntil,             // s_until
    SEventually,        // s_eventually
    Throughout,
    Within,
    AcceptOn,
    RejectOn,
    SyncAcceptOn,
    SyncRejectOn,
    Checker,
    EndChecker,
    GlobalClocking,
    Clocking,
    EndClocking,
    DefaultClocking,
    InputSkew,
    OutputSkew,
    Cell,
    Config,
    Design,
    Instance,
    Liblist,
    Incdir,
    Library,
    Use,
    Endconfig,

    // ============ 字面量 ============

    Number(NumberKind),
    String(String),
    Identifier(String),
    EscapedIdentifier(String),
    LogicValue(Logic),
    MacroRef(String),

    // ============ 操作符 ============

    Plus,        // +
    Minus,       // -
    Star,        // *
    Slash,       // /
    Mod,         // %
    Eq,          // ==
    Neq,         // !=
    EqCase,      // ===
    NeqCase,     // !==
    EqWild,      // ==?
    NeqWild,     // !=?
    Lt,          // <
    Gt,          // >
    Le,          // <=
    Ge,          // >=
    AssignOp,    // = (操作符)
    NonBlockAssign, // <= (非阻塞赋值)
    PlusEq,      // +=
    MinusEq,     // -=
    StarEq,      // *=
    SlashEq,     // /=
    ModEq,       // %=
    AndEq,       // &=
    OrEq,        // |=
    XorEq,       // ^=
    LShiftEq,    // <<=
    RShiftEq,    // >>=
    LShift,      // <<
    RShift,      // >>
    ARShift,     // >>>
    ARShiftEq,   // >>>=
    OpAnd,       // & (操作符)
    OpOr,        // | (操作符)
    OpXor,       // ^ (操作符)
    OpNot,       // ! (操作符)
    OpNeg,       // ~ (操作符)
    OpXnor,      // ~^ (操作符)
    OpNotXnor,   // ^~ (操作符)
    AndAnd,      // &&
    OrOr,        // ||
    Inc,         // ++
    Dec,         // --
    Colon,       // :
    Semicolon,   // ;
    Comma,       // ,
    Dot,         // .
    Hash,        // #
    DoubleHash,  // ## (延迟操作符)
    At,          // @
    Dollar,      // $
    Question,    // ?
    LParen,      // (
    RParen,      // )
    LBracket,    // [
    RBracket,    // ]
    LBrace,      // {
    RBrace,      // }
    DoubleStar,  // **
    DoubleColon, // ::
    Arrow,       // ->
    ArrowEq,     // <- (Implication)

    // ============ 预处理指令 ============

    Define,
    Undef,
    Ifdef,
    Ifndef,
    PreprocElse,    // `else
    Endif,
    Include,
    Timescale,
    DefaultNettype,
    ResetAll,
    UnconnectedDrive,
    NounconnectedDrive,
    Celldefine,
    Endcelldefine,
    Protect,
    Endprotect,
    ProtectBegin,
    ProtectEnd,
    BeginKeyWords,
    EndKeyWords,

    // ============ 特殊 ============

    Eof,
    Error,
    Whitespace,
    Comment,
}

impl TokenKind {
    /// 判断是否为关键字
    // token.rs 中的 is_keyword 需要补全为：
    pub fn is_keyword(&self) -> bool {
        matches!(
        self,
        TokenKind::Module
        | TokenKind::Endmodule
        | TokenKind::Always
        | TokenKind::AssignKeyword
        | TokenKind::If
        | TokenKind::Else
        | TokenKind::For
        | TokenKind::While
        | TokenKind::Case
        // ===== Verilog 原有 =====
        | TokenKind::Class
        | TokenKind::Endclass
        | TokenKind::Logic
        | TokenKind::Cover
        | TokenKind::Function
        | TokenKind::Task
        | TokenKind::Parameter
        | TokenKind::Localparam
        | TokenKind::Input
        | TokenKind::Output
        | TokenKind::Inout
        | TokenKind::Wire
        | TokenKind::Reg
        | TokenKind::Integer
        | TokenKind::Real
        | TokenKind::Time
        | TokenKind::Event
        | TokenKind::Begin
        | TokenKind::End
        | TokenKind::Generate
        | TokenKind::Endgenerate
        // ===== SystemVerilog 需要补全 =====
        | TokenKind::Interface
        | TokenKind::Endinterface
        | TokenKind::Package
        | TokenKind::Endpackage
        | TokenKind::Import
        | TokenKind::Export
        | TokenKind::Bit
        | TokenKind::Byte
        | TokenKind::Int
        | TokenKind::LongInt
        | TokenKind::ShortInt
        | TokenKind::Struct
        | TokenKind::Union
        | TokenKind::Enum
        | TokenKind::Typedef
        | TokenKind::Const
        | TokenKind::Let
        | TokenKind::AlwaysComb
        | TokenKind::AlwaysLatch
        | TokenKind::AlwaysFf
        | TokenKind::Do
        | TokenKind::Foreach
        | TokenKind::Inside
        | TokenKind::Matches
        | TokenKind::Unique
        | TokenKind::Unique0
        | TokenKind::Priority
        | TokenKind::Rand
        | TokenKind::Randc
        | TokenKind::Constraint
        | TokenKind::Randomize
        | TokenKind::Super
        | TokenKind::This
        | TokenKind::Void
        | TokenKind::Null
        | TokenKind::New
        | TokenKind::Ref
        | TokenKind::Static
        | TokenKind::Automatic
        | TokenKind::Local
        | TokenKind::Protected
        | TokenKind::Virtual
        | TokenKind::Abstract
        | TokenKind::Extends
        | TokenKind::Implements
        | TokenKind::InterfaceClass
        | TokenKind::Type
        | TokenKind::Is
        | TokenKind::Covergroup
        | TokenKind::Endgroup
        | TokenKind::Coverpoint
        | TokenKind::Cross
        | TokenKind::Bins
        | TokenKind::Illegals
        | TokenKind::Iff
        | TokenKind::With
        | TokenKind::Sample
        | TokenKind::Sequence
        | TokenKind::Property
        | TokenKind::Assert
        | TokenKind::Assume
        | TokenKind::Expect
        | TokenKind::Eventually
        | TokenKind::Until
        | TokenKind::SUntil
        | TokenKind::SEventually
        | TokenKind::Throughout
        | TokenKind::Within
        | TokenKind::AcceptOn
        | TokenKind::RejectOn
        | TokenKind::SyncAcceptOn
        | TokenKind::SyncRejectOn
        | TokenKind::Checker
        | TokenKind::EndChecker
        | TokenKind::GlobalClocking
        | TokenKind::Clocking
        | TokenKind::EndClocking
        | TokenKind::DefaultClocking
        | TokenKind::InputSkew
        | TokenKind::OutputSkew
        | TokenKind::Cell
        | TokenKind::Config
        | TokenKind::Design
        | TokenKind::Instance
        | TokenKind::Liblist
        | TokenKind::Incdir
        | TokenKind::Library
        | TokenKind::Use
        | TokenKind::Endconfig
    )
    }

    /// 判断是否为操作符
    pub fn is_operator(&self) -> bool {
        matches!(
            self,
            TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::Mod
            | TokenKind::Eq
            | TokenKind::Neq
            | TokenKind::Lt
            | TokenKind::Gt
            | TokenKind::Le
            | TokenKind::Ge
            | TokenKind::AssignOp
            | TokenKind::OpAnd
            | TokenKind::OpOr
            | TokenKind::OpXor
            | TokenKind::OpNot
            | TokenKind::OpNeg
            | TokenKind::AndAnd
            | TokenKind::OrOr
            | TokenKind::Inc
            | TokenKind::Dec
            | TokenKind::EqCase
            | TokenKind::NeqCase
            | TokenKind::EqWild
            | TokenKind::NeqWild
            | TokenKind::LShift
            | TokenKind::RShift
            | TokenKind::ARShift
            | TokenKind::NonBlockAssign
        )
    }

    /// 判断是否为字面量
    pub fn is_literal(&self) -> bool {
        matches!(
            self,
            TokenKind::Number(_) | TokenKind::String(_) | TokenKind::LogicValue(_)
        )
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // 关键字
            TokenKind::Module => write!(f, "module"),
            TokenKind::Endmodule => write!(f, "endmodule"),
            TokenKind::Always => write!(f, "always"),
            TokenKind::AssignKeyword => write!(f, "assign"),
            TokenKind::If => write!(f, "if"),
            TokenKind::Else => write!(f, "else"),
            TokenKind::For => write!(f, "for"),
            TokenKind::While => write!(f, "while"),
            TokenKind::Case => write!(f, "case"),
            TokenKind::Class => write!(f, "class"),
            TokenKind::Logic => write!(f, "logic"),
            TokenKind::Begin => write!(f, "begin"),
            TokenKind::End => write!(f, "end"),
            TokenKind::Function => write!(f, "function"),
            TokenKind::Task => write!(f, "task"),
            TokenKind::Input => write!(f, "input"),
            TokenKind::Output => write!(f, "output"),
            TokenKind::Inout => write!(f, "inout"),
            TokenKind::Wire => write!(f, "wire"),
            TokenKind::Reg => write!(f, "reg"),
            TokenKind::Cover => write!(f, "cover"),
            TokenKind::Interface => write!(f, "interface"),
            TokenKind::Endinterface => write!(f, "endinterface"),
            TokenKind::Package => write!(f, "package"),
            TokenKind::Endpackage => write!(f, "endpackage"),

            // 字面量
            TokenKind::Number(n) => write!(f, "number({})", n),
            TokenKind::String(s) => write!(f, "\"{}\"", s),
            TokenKind::Identifier(s) => write!(f, "{}", s),
            TokenKind::EscapedIdentifier(s) => write!(f, "\\{}", s),
            TokenKind::LogicValue(l) => write!(f, "{}", l),
            TokenKind::MacroRef(s) => write!(f, "`{}", s),

            // 操作符
            TokenKind::Plus => write!(f, "+"),
            TokenKind::Minus => write!(f, "-"),
            TokenKind::Star => write!(f, "*"),
            TokenKind::Slash => write!(f, "/"),
            TokenKind::Mod => write!(f, "%"),
            TokenKind::Eq => write!(f, "=="),
            TokenKind::Neq => write!(f, "!="),
            TokenKind::EqCase => write!(f, "==="),
            TokenKind::NeqCase => write!(f, "!=="),
            TokenKind::EqWild => write!(f, "==?"),
            TokenKind::NeqWild => write!(f, "!=?"),
            TokenKind::Lt => write!(f, "<"),
            TokenKind::Gt => write!(f, ">"),
            TokenKind::Le => write!(f, "<="),
            TokenKind::Ge => write!(f, ">="),
            TokenKind::AssignOp => write!(f, "="),
            TokenKind::NonBlockAssign => write!(f, "<="),
            TokenKind::PlusEq => write!(f, "+="),
            TokenKind::MinusEq => write!(f, "-="),
            TokenKind::StarEq => write!(f, "*="),
            TokenKind::SlashEq => write!(f, "/="),
            TokenKind::ModEq => write!(f, "%="),
            TokenKind::AndEq => write!(f, "&="),
            TokenKind::OrEq => write!(f, "|="),
            TokenKind::XorEq => write!(f, "^="),
            TokenKind::LShiftEq => write!(f, "<<="),
            TokenKind::RShiftEq => write!(f, ">>="),
            TokenKind::LShift => write!(f, "<<"),
            TokenKind::RShift => write!(f, ">>"),
            TokenKind::ARShift => write!(f, ">>>"),
            TokenKind::ARShiftEq => write!(f, ">>>="),
            TokenKind::PrimitiveAnd => write!(f, "and"),
            TokenKind::PrimitiveOr => write!(f, "or"),
            TokenKind::PrimitiveXor => write!(f, "xor"),
            TokenKind::PrimitiveNot => write!(f, "not"),
            TokenKind::PrimitiveXnor => write!(f, "xnor"),
            TokenKind::OpAnd => write!(f, "&"),
            TokenKind::OpOr => write!(f, "|"),
            TokenKind::OpXor => write!(f, "^"),
            TokenKind::OpNot => write!(f, "!"),
            TokenKind::OpNeg => write!(f, "~"),
            TokenKind::OpXnor => write!(f, "~^"),
            TokenKind::OpNotXnor => write!(f, "^~"),
            TokenKind::AndAnd => write!(f, "&&"),
            TokenKind::OrOr => write!(f, "||"),
            TokenKind::Inc => write!(f, "++"),
            TokenKind::Dec => write!(f, "--"),
            TokenKind::DoubleStar => write!(f, "**"),
            TokenKind::DoubleColon => write!(f, "::"),
            TokenKind::Arrow => write!(f, "->"),
            TokenKind::ArrowEq => write!(f, "<-"),

            // 分隔符
            TokenKind::Colon => write!(f, ":"),
            TokenKind::Semicolon => write!(f, ";"),
            TokenKind::Comma => write!(f, ","),
            TokenKind::Dot => write!(f, "."),
            TokenKind::Hash => write!(f, "#"),
            TokenKind::DoubleHash => write!(f, "##"),
            TokenKind::At => write!(f, "@"),
            TokenKind::Dollar => write!(f, "$"),
            TokenKind::Question => write!(f, "?"),
            TokenKind::LParen => write!(f, "("),
            TokenKind::RParen => write!(f, ")"),
            TokenKind::LBracket => write!(f, "["),
            TokenKind::RBracket => write!(f, "]"),
            TokenKind::LBrace => write!(f, "{{"),
            TokenKind::RBrace => write!(f, "}}"),

            // 预处理指令
            TokenKind::Define => write!(f, "`define"),
            TokenKind::Undef => write!(f, "`undef"),
            TokenKind::Ifdef => write!(f, "`ifdef"),
            TokenKind::Ifndef => write!(f, "`ifndef"),
            TokenKind::PreprocElse => write!(f, "`else"),
            TokenKind::Endif => write!(f, "`endif"),
            TokenKind::Include => write!(f, "`include"),
            TokenKind::Timescale => write!(f, "`timescale"),

            // 特殊
            TokenKind::Eof => write!(f, "<EOF>"),
            TokenKind::Error => write!(f, "<error>"),
            TokenKind::Whitespace => write!(f, "<whitespace>"),
            TokenKind::Comment => write!(f, "<comment>"),

            // 其他未覆盖的
            _ => write!(f, "{:?}", self),
        }
    }
}

/// Token 结构体
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub text: String,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span, text: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            text: text.into(),
        }
    }

    pub fn eof(span: Span) -> Self {
        Self {
            kind: TokenKind::Eof,
            span,
            text: String::new(),
        }
    }

    pub fn error(span: Span, text: impl Into<String>) -> Self {
        Self {
            kind: TokenKind::Error,
            span,
            text: text.into(),
        }
    }

    pub fn is_keyword(&self) -> bool {
        self.kind.is_keyword()
    }

    pub fn is_operator(&self) -> bool {
        self.kind.is_operator()
    }

    pub fn is_literal(&self) -> bool {
        self.kind.is_literal()
    }

    pub fn is_identifier(&self) -> bool {
        matches!(self.kind, TokenKind::Identifier(_))
    }

    pub fn is_eof(&self) -> bool {
        matches!(self.kind, TokenKind::Eof)
    }

    pub fn is_error(&self) -> bool {
        matches!(self.kind, TokenKind::Error)
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logic_values() {
        assert_eq!(Logic::from_char('0'), Some(Logic::Zero));
        assert_eq!(Logic::from_char('1'), Some(Logic::One));
        assert_eq!(Logic::from_char('x'), Some(Logic::X));
        assert_eq!(Logic::from_char('X'), Some(Logic::X));
        assert_eq!(Logic::from_char('z'), Some(Logic::Z));
        assert_eq!(Logic::from_char('Z'), Some(Logic::Z));
        assert_eq!(Logic::from_char('a'), None);

        assert!(Logic::Zero.is_determined());
        assert!(Logic::One.is_determined());
        assert!(!Logic::X.is_determined());
        assert!(!Logic::Z.is_determined());

        assert!(Logic::X.is_unknown());
        assert!(Logic::Z.is_unknown());
        assert!(!Logic::Zero.is_unknown());
    }

    #[test]
    fn test_number_kind() {
        let bin = NumberKind::Binary("1010".to_string());
        assert_eq!(bin.width(), Some(4));
        assert!(!bin.has_unknown());

        let bin_x = NumberKind::Binary("10x0".to_string());
        assert!(bin_x.has_unknown());

        let hex = NumberKind::Hex("ABCD".to_string());
        assert_eq!(hex.width(), Some(16));

        let dec = NumberKind::Decimal("123".to_string());
        assert_eq!(dec.width(), Some(3));
    }

    #[test]
    fn test_token_creation() {
        let span = Span::dummy();
        let token = Token::new(TokenKind::Module, span, "module");
        assert!(token.is_keyword());
        assert!(!token.is_operator());
        assert!(!token.is_literal());

        let id = Token::new(TokenKind::Identifier("foo".to_string()), span, "foo");
        assert!(id.is_identifier());

        let eof = Token::eof(span);
        assert!(eof.is_eof());
    }

    #[test]
    fn test_operator_variants() {
        let span = Span::dummy();

        // 操作符
        let op_and = Token::new(TokenKind::OpAnd, span, "&");
        assert!(op_and.is_operator());

        let op_assign = Token::new(TokenKind::AssignOp, span, "=");
        assert!(op_assign.is_operator());

        // 关键字
        let keyword_assign = Token::new(TokenKind::AssignKeyword, span, "assign");
        assert!(keyword_assign.is_keyword());
    }

    #[test]
    fn test_display() {
        assert_eq!(TokenKind::Module.to_string(), "module");
        assert_eq!(TokenKind::AssignKeyword.to_string(), "assign");
        assert_eq!(TokenKind::AssignOp.to_string(), "=");
        assert_eq!(TokenKind::OpAnd.to_string(), "&");
        assert_eq!(TokenKind::PrimitiveAnd.to_string(), "and");
        assert_eq!(TokenKind::PreprocElse.to_string(), "`else");
        assert_eq!(TokenKind::NonBlockAssign.to_string(), "<=");
        assert_eq!(TokenKind::OpNot.to_string(), "!");
        assert_eq!(TokenKind::OpNeg.to_string(), "~");
    }
}
