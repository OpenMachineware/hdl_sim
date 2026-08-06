//! Lex 阶段的错误定义
//!
//! 职责：定义 Lex 阶段可能产生的所有错误类型
//! 不负责：错误格式化、颜色输出、诊断建议
//! 错误标定 + 上下文信息收集

use crate::base::Span;
use crate::base::string_pool::StringId;

// ============================================================================
// LexError
// ============================================================================

/// Lex 阶段的错误（纯数据，不包含输出逻辑）
#[derive(Debug, Clone)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
    pub context: LexErrorContext,
}

/// 错误上下文（帮助诊断）
#[derive(Debug, Clone, Default)]
pub struct LexErrorContext {
    /// 当前处理的 token 文本（如果有）
    pub current_text: Option<StringId>,
    /// 当前行内容
    pub line_content: Option<StringId>,
    /// 额外的位置信息
    pub secondary_span: Option<Span>,
    /// 当前文件路径
    pub file_path: Option<StringId>,
}

// ============================================================================
// LexErrorKind
// ============================================================================

#[derive(Debug, Clone)]
pub enum LexErrorKind {
    // ========================================================================
    // 字符相关
    // ========================================================================
    /// 无效字符
    InvalidCharacter {
        char: char,
    },
    /// 未闭合的字符串
    UnclosedString,
    /// 未闭合的转义标识符
    UnclosedEscapedIdentifier,
    /// 未闭合的块注释
    UnclosedBlockComment,
    /// 未闭合的宏调用
    UnclosedMacroCall,
    /// 未闭合的分组（( { [）
    UnclosedGroup {
        expected: char,
    },

    // ========================================================================
    // 操作符相关
    // ========================================================================
    /// 无效操作符 (^^)
    InvalidOperator {
        operator: String,
    },

    // ========================================================================
    // 数字相关
    // ========================================================================
    NumberParseError(NumberErrorKind),

    // ========================================================================
    // 字符串相关
    // ========================================================================
    InvalidEscapeSequence {
        sequence: String,
    },
    InvalidEscapedIdentifier,
    InvalidSystemName,

    // ========================================================================
    // 预处理相关
    // ========================================================================
    /// 未知的预处理指令
    UnknownPreprocessorDirective {
        name: String,
    },
    /// 宏展开深度超出限制
    MacroExpansionDepthExceeded {
        name: String,
    },
    /// 宏定义递归
    MacroRecursiveDef {
        name: String,
    },
    /// 包含文件未找到
    IncludeFileNotFound {
        path: String,
    },
    /// 条件编译不匹配（ifdef/else/endif 不匹配）
    MismatchedConditionalCompilation,
    /// 预处理指令出现在宏展开中
    PreprocessorDirectiveInMacro {
        directive: String,
    },
    UndefinedMacro {
        name: String,
    },
    MacroRedefined {
        name: String,
    },
    /// 宏展开后产生了 `include 指令（不支持，已忽略）
    MacroExpandsToInclude {
        macro_name: String,
    },
    InvalidTimescale,

    // ========================================================================
    // 一般错误
    // ========================================================================
    /// 意外的 Token
    UnexpectedToken {
        expected: Vec<String>,
        found: String,
    },
    /// 未终止的预处理指令
    UnterminatedPreprocessor,

    // ========================================================================
    // 版本控制
    // ========================================================================
    /// 不支持的语言版本
    UnsupportedVersion {
        version: String,
    },

    // ========================================================================
    // 宏相关
    // ========================================================================
    /// 宏参数数量不匹配
    MacroArgCountMismatch {
        name: String,
        expected: usize,
        found: usize,
    },
    /// 无宏参数，不应该有参数
    UnexpectedMacroArguments,
    /// 无效宏参数
    InvalidMacroArgument,
    /// 宏参数未闭合
    MacroArgUnclosed,
    /// 无效的宏符号操作符 (`", `\``, 等)
    InvalidMacroOperator {
        operator: String,
    },
    NestedMacroNotSupported,
}

// ============================================================================
// NumberErrorKind
// ============================================================================

#[derive(Debug, Clone)]
pub enum NumberErrorKind {
    /// 无效的数字基（如 `'b` 后跟非二进制字符）
    InvalidBaseCharacter,
    /// 数字过大（超出 64 位）
    Overflow,
    /// 无效的实数格式
    InvalidRealFormat,
    /// 无效的指数格式
    InvalidExponent,
    /// 未知的 base（如 `'q`）
    UnknownBase,
    /// 未指定位宽的数字
    UnspecifiedWidth,
    /// 空数字基（`'` 后没有字符）
    EmptyBase,
}

// ============================================================================
// LexError 实现
// ============================================================================

impl LexError {
    pub fn new(kind: LexErrorKind, span: Span) -> Self {
        LexError { kind, span, context: LexErrorContext::default() }
    }

    pub fn with_context(mut self, context: LexErrorContext) -> Self {
        self.context = context;
        self
    }

    pub fn with_secondary(mut self, span: Span) -> Self {
        self.context.secondary_span = Some(span);
        self
    }

    pub fn with_current_text(mut self, text: impl Into<StringId>) -> Self {
        self.context.current_text = Some(text.into());
        self
    }

    pub fn with_line_content(mut self, content: impl Into<StringId>) -> Self {
        self.context.line_content = Some(content.into());
        self
    }

    pub fn with_file_path(mut self, path: impl Into<StringId>) -> Self {
        self.context.file_path = Some(path.into());
        self
    }

    /// 获取错误的基本描述（用于快速了解错误类型）
    pub fn message(&self) -> String {
        match &self.kind {
            LexErrorKind::InvalidCharacter { char } => {
                format!("invalid character '{}'", char)
            }
            LexErrorKind::UnclosedString => {
                "unclosed string literal".to_string()
            }
            LexErrorKind::UnclosedEscapedIdentifier => {
                "unclosed escaped identifier".to_string()
            }
            LexErrorKind::UnclosedBlockComment => {
                "unclosed block comment".to_string()
            }
            LexErrorKind::UnclosedMacroCall => {
                "unclosed macro call".to_string()
            }
            LexErrorKind::UnclosedGroup { expected } => {
                format!("unclosed group, expected '{}'", expected)
            }
            LexErrorKind::InvalidOperator { operator } => {
                format!("invalid operator: {}", operator)
            }
            LexErrorKind::NumberParseError(kind) => match kind {
                NumberErrorKind::InvalidBaseCharacter => {
                    "invalid character in number literal".to_string()
                }
                NumberErrorKind::Overflow => {
                    "number literal too large".to_string()
                }
                NumberErrorKind::InvalidRealFormat => {
                    "invalid real number format".to_string()
                }
                NumberErrorKind::InvalidExponent => {
                    "invalid exponent in real number".to_string()
                }
                NumberErrorKind::UnknownBase => {
                    "unknown number base".to_string()
                }
                NumberErrorKind::UnspecifiedWidth => {
                    "unspecified width number literal".to_string()
                }
                NumberErrorKind::EmptyBase => "empty number base".to_string(),
            },
            LexErrorKind::InvalidEscapeSequence { sequence } => {
                format!("invalid escape sequence '{}' in string", sequence)
            }
            LexErrorKind::InvalidEscapedIdentifier => {
                "invalid escaped identifier preprocessor directive".to_string()
            }
            LexErrorKind::InvalidSystemName => {
                "invalid system command name".to_string()
            }
            LexErrorKind::UnknownPreprocessorDirective { name } => {
                format!("unknown preprocessor directive `{}`", name)
            }
            LexErrorKind::MacroExpansionDepthExceeded { name } => {
                format!("macro `{}` expansion depth exceeded", name)
            }
            LexErrorKind::MacroRecursiveDef { name } => {
                format!("recursive macro definition `{}`", name)
            }
            LexErrorKind::IncludeFileNotFound { path } => {
                format!("include file not found: {}", path)
            }
            LexErrorKind::MismatchedConditionalCompilation => {
                "mismatched conditional compilation (ifdef/else/endif)"
                    .to_string()
            }
            LexErrorKind::PreprocessorDirectiveInMacro { directive } => {
                format!(
                    "preprocessor directive `{}` inside macro expansion",
                    directive
                )
            }
            LexErrorKind::UndefinedMacro { name } => {
                format!(
                    "undefined macro directive `{}` inside macro expansion",
                    name
                )
            }
            LexErrorKind::MacroRedefined { name } => {
                format!("redefined macro directive `{}`", name)
            }
            LexErrorKind::MacroExpandsToInclude { macro_name } => {
                format!(
                    "macro `{}` expands to `include directive (ignored)",
                    macro_name
                )
            }
            LexErrorKind::InvalidTimescale => {
                "invalid `timescale format directive".to_string()
            }
            LexErrorKind::UnexpectedToken { expected, found } => {
                format!(
                    "unexpected token '{}', expected: {}",
                    found,
                    expected.join(" or ")
                )
            }
            LexErrorKind::UnterminatedPreprocessor => {
                "unterminated preprocessor directive".to_string()
            }
            LexErrorKind::UnsupportedVersion { version } => {
                format!("unsupported language version: {}", version)
            }
            LexErrorKind::MacroArgCountMismatch { name, expected, found } => {
                format!(
                    "macro argument count mismatch: expected {}, found {}, in {}",
                    expected, found, name
                )
            }
            LexErrorKind::UnexpectedMacroArguments => {
                "unexpected macro arguments".to_string()
            }
            LexErrorKind::InvalidMacroArgument => {
                "invalid macro argument".to_string()
            }
            LexErrorKind::MacroArgUnclosed => {
                "unclosed macro argument".to_string()
            }
            LexErrorKind::InvalidMacroOperator { operator } => {
                format!("invalid macro operator: {}", operator)
            }
            LexErrorKind::NestedMacroNotSupported => {
                "nested macro not supported".to_string()
            }
        }
    }

    /// 获取错误级别（用于诊断）
    pub fn is_fatal(&self) -> bool {
        matches!(
            &self.kind,
            LexErrorKind::IncludeFileNotFound { .. }
                | LexErrorKind::UnterminatedPreprocessor
                | LexErrorKind::MismatchedConditionalCompilation
        )
    }
}

// ============================================================================
// LexError 收集器
// ============================================================================

/// 错误收集器（用于 Lex 阶段）
#[derive(Debug, Clone, Default)]
pub struct LexErrorCollector {
    errors: Vec<LexError>,
    has_fatal: bool,
    count: usize,
}

impl LexErrorCollector {
    pub fn new() -> Self {
        LexErrorCollector { errors: Vec::new(), has_fatal: false, count: 0 }
    }

    pub fn push(&mut self, error: LexError) {
        if error.is_fatal() {
            self.has_fatal = true;
        }
        self.count += 1;
        self.errors.push(error);
    }

    pub fn extend(&mut self, errors: impl IntoIterator<Item = LexError>) {
        for error in errors {
            self.push(error);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn has_fatal(&self) -> bool {
        self.has_fatal
    }

    pub fn len(&self) -> usize {
        self.errors.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &LexError> {
        self.errors.iter()
    }

    pub fn as_slice(&self) -> &[LexError] {
        &self.errors
    }

    pub fn into_errors(self) -> Vec<LexError> {
        self.errors
    }

    /// 合并两个收集器
    pub fn merge(&mut self, other: LexErrorCollector) {
        self.extend(other.errors);
        self.has_fatal = self.has_fatal || other.has_fatal;
        self.count += other.count;
    }
}
