//! Parser 阶段的错误定义

use crate::base::Span;
use crate::lex::token::TokenKind;

/// Parser 阶段错误
#[derive(Debug, Clone)]
pub struct ParserError {
    pub kind: ParserErrorKind,
    pub span: Span,
    pub context: ParserErrorContext,
}

/// Parser 错误上下文
#[derive(Debug, Clone, Default)]
pub struct ParserErrorContext {
    pub current_token: Option<TokenKind>,
    pub expected_tokens: Vec<TokenKind>,
    pub note: Option<String>,
}

impl ParserError {
    pub fn new(kind: ParserErrorKind, span: Span) -> Self {
        ParserError { kind, span, context: ParserErrorContext::default() }
    }

    pub fn with_expected(mut self, expected: Vec<TokenKind>) -> Self {
        self.context.expected_tokens = expected;
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.context.note = Some(note.into());
        self
    }
}

/// Parser 错误类型
#[derive(Debug, Clone)]
pub enum ParserErrorKind {
    // ========================================================================
    // Token 相关
    // ========================================================================
    /// 意外的 Token
    UnexpectedToken {
        found: TokenKind,
    },
    /// 期望 Token 但遇到 EOF
    UnexpectedEof {
        expected: Vec<TokenKind>,
    },
    /// 无效的 Token 序列
    InvalidTokenSequence,

    // ========================================================================
    // 表达式相关
    // ========================================================================
    /// 表达式解析失败
    InvalidExpression,
    /// 无效的运算符
    InvalidOperator {
        op: String,
    },
    /// 运算符优先级错误
    PrecedenceError,
    /// 未闭合的括号
    UnclosedParen,
    /// 未闭合的方括号
    UnclosedBracket,
    /// 未闭合的花括号
    UnclosedBrace,

    // ========================================================================
    // 声明相关
    // ========================================================================
    /// 无效的模块声明
    InvalidModuleDecl,
    /// 无效的接口声明
    InvalidInterfaceDecl,
    /// 无效的类声明
    InvalidClassDecl,
    /// 无效的函数/任务声明
    InvalidSubroutineDecl,
    /// 无效的类型声明
    InvalidTypeDecl,
    InvalidProgramDecl,
    InvalidPackageDecl,

    // ========================================================================
    // 类型相关
    // ========================================================================
    /// 无效的类型
    InvalidType,
    /// 未知的类型
    UnknownType {
        name: String,
    },
    /// 类型参数错误
    InvalidTypeParam,

    // ========================================================================
    // 语句相关
    // ========================================================================
    /// 无效的语句
    InvalidStatement,
    /// 无效的控制流
    InvalidControlFlow,
    /// 无效的赋值
    InvalidAssignment,

    // ========================================================================
    // 语法错误
    // ========================================================================
    /// 语法错误（通用）
    SyntaxError {
        message: String,
    },
    /// 缺失的分隔符
    MissingSeparator {
        expected: char,
    },
    /// 多余的 Token
    ExtraToken {
        found: TokenKind,
    },
}

// ============================================================================
// ParserErrorCollector
// ============================================================================

/// Parser 错误收集器
#[derive(Debug, Clone, Default)]
pub struct ParserErrorCollector {
    errors: Vec<ParserError>,
    has_fatal: bool,
}

impl ParserErrorCollector {
    pub fn new() -> Self {
        ParserErrorCollector { errors: Vec::new(), has_fatal: false }
    }

    pub fn push(&mut self, error: ParserError) {
        self.errors.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn len(&self) -> usize {
        self.errors.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ParserError> {
        self.errors.iter()
    }

    pub fn into_errors(self) -> Vec<ParserError> {
        self.errors
    }

    pub fn has_fatal(&self) -> bool {
        self.has_fatal
    }
}
