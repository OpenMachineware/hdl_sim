use super::Span;

/// 统一的编译器错误类型
#[derive(Debug, Clone)]
pub enum CompilerError {
    SyntaxError {
        span: Option<Span>,
        message: String,
    },
    TypeError {
        span: Option<Span>,
        message: String,
    },
    IOError {
        path: String,
        message: String,
    },
    InternalError {
        message: String,
    },
}

impl CompilerError {
    pub fn syntax(span: Option<Span>, message: impl Into<String>) -> Self {
        Self::SyntaxError {
            span,
            message: message.into(),
        }
    }

    pub fn r#type(span: Option<Span>, message: impl Into<String>) -> Self {
        Self::TypeError {
            span,
            message: message.into(),
        }
    }

    pub fn io(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::IOError {
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::InternalError {
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        match self {
            CompilerError::SyntaxError { message, .. } => message,
            CompilerError::TypeError { message, .. } => message,
            CompilerError::IOError { message, .. } => message,
            CompilerError::InternalError { message } => message,
        }
    }

    pub fn span(&self) -> Option<Span> {
        match self {
            CompilerError::SyntaxError { span, .. } => *span,
            CompilerError::TypeError { span, .. } => *span,
            _ => None,
        }
    }
}

impl std::fmt::Display for CompilerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompilerError::SyntaxError { span, message } => {
                if let Some(span) = span {
                    write!(f, "Syntax error at {}: {}", span, message)
                } else {
                    write!(f, "Syntax error: {}", message)
                }
            }
            CompilerError::TypeError { span, message } => {
                if let Some(span) = span {
                    write!(f, "Type error at {}: {}", span, message)
                } else {
                    write!(f, "Type error: {}", message)
                }
            }
            CompilerError::IOError { path, message } => {
                write!(f, "IO error for '{}': {}", path, message)
            }
            CompilerError::InternalError { message } => {
                write!(f, "Internal compiler error: {}", message)
            }
        }
    }
}

impl std::error::Error for CompilerError {}

// 为了方便使用Result
pub type Result<T> = std::result::Result<T, CompilerError>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::FileId;  // 使用 crate::base::FileId

    #[test]
    fn test_syntax_error() {
        let err = CompilerError::syntax(None, "unexpected token");
        assert_eq!(err.message(), "unexpected token");
        assert!(err.span().is_none());
        assert!(matches!(err, CompilerError::SyntaxError { .. }));
    }

    #[test]
    fn test_syntax_error_with_span() {
        let span = Span::new(FileId(1), 10, 20);
        let err = CompilerError::syntax(Some(span), "unexpected token");
        assert_eq!(err.message(), "unexpected token");
        assert_eq!(err.span(), Some(span));
    }

    #[test]
    fn test_type_error() {
        let err = CompilerError::r#type(None, "mismatched types");
        assert_eq!(err.message(), "mismatched types");
        assert!(matches!(err, CompilerError::TypeError { .. }));
    }

    #[test]
    fn test_io_error() {
        let err = CompilerError::io("test.v", "file not found");
        assert_eq!(err.message(), "file not found");
        assert!(matches!(err, CompilerError::IOError { path, .. } if path == "test.v"));
    }

    #[test]
    fn test_internal_error() {
        let err = CompilerError::internal("something went wrong");
        assert_eq!(err.message(), "something went wrong");
        assert!(matches!(err, CompilerError::InternalError { .. }));
    }

    #[test]
    fn test_error_display() {
        let err = CompilerError::syntax(None, "unexpected token");
        assert_eq!(err.to_string(), "Syntax error: unexpected token");

        let span = Span::new(FileId(1), 10, 20);
        let err = CompilerError::syntax(Some(span), "unexpected token");
        assert_eq!(err.to_string(), format!("Syntax error at {}: unexpected token", span));

        let err = CompilerError::io("test.v", "file not found");
        assert_eq!(err.to_string(), "IO error for 'test.v': file not found");
    }

    #[test]
    fn test_result_type() {
        fn returns_result() -> Result<()> {
            Ok(())
        }
        assert!(returns_result().is_ok());

        fn returns_error() -> Result<()> {
            Err(CompilerError::internal("test"))
        }
        assert!(returns_error().is_err());
    }
}
