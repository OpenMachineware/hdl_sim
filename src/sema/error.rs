//! Sema 阶段错误定义
//!
//! 所有语义错误在进入 HIR 之前必须被捕获

use crate::base::SyntaxId;
use crate::base::{Span, SymbolId, TypeId};

// ============================================================================
// SemaError
// ============================================================================

#[derive(Debug, Clone)]
pub struct SemaError {
    /// 关联触发该错误的 AST 语法节点
    /// 与 Span 互补：Span 定位文本位置，SyntaxNodeId 定位语法树节点
    pub syntax_id: SyntaxId,
    pub kind: SemaErrorKind,
    pub span: Span,
    pub context: SemaErrorContext,
}

#[derive(Debug, Clone, Default)]
pub struct SemaErrorContext {
    pub expected_type: Option<TypeId>,
    pub found_type: Option<TypeId>,
    pub symbol_name: Option<SymbolId>,
    pub note: Option<String>,
    pub secondary_span: Option<Span>,
}

impl SemaError {
    pub fn new(syntax_id: SyntaxId, kind: SemaErrorKind, span: Span) -> Self {
        SemaError {
            syntax_id,
            kind,
            span,
            context: SemaErrorContext::default(),
        }
    }

    pub fn with_expected_type(mut self, ty: TypeId) -> Self {
        self.context.expected_type = Some(ty);
        self
    }

    pub fn with_found_type(mut self, ty: TypeId) -> Self {
        self.context.found_type = Some(ty);
        self
    }

    pub fn with_symbol(mut self, sym: SymbolId) -> Self {
        self.context.symbol_name = Some(sym);
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.context.note = Some(note.into());
        self
    }

    pub fn with_secondary(mut self, span: Span) -> Self {
        self.context.secondary_span = Some(span);
        self
    }

    pub fn message(&self) -> String {
        match &self.kind {
            SemaErrorKind::TypeMismatch { expected, found } => {
                format!(
                    "type mismatch: expected {:?}, found {:?}",
                    expected, found
                )
            }
            SemaErrorKind::InvalidType { message } => {
                format!("invalid type: {}", message)
            }
            SemaErrorKind::TypeNotFound { name } => {
                format!("type not found: {}", name)
            }
            SemaErrorKind::TypeAlreadyDefined { name } => {
                format!("type already defined: {}", name)
            }
            SemaErrorKind::IncompatibleTypes { left, right, op } => {
                format!(
                    "incompatible types for operation '{}': {:?} and {:?}",
                    op, left, right
                )
            }
            SemaErrorKind::UnsupportedType { message } => {
                format!("unsupported type: {}", message)
            }
            SemaErrorKind::SymbolNotFound { name } => {
                format!("symbol not found: {}", name)
            }
            SemaErrorKind::SymbolAlreadyDefined { name } => {
                format!("symbol already defined: {}", name)
            }
            SemaErrorKind::SymbolNotResolved { name } => {
                format!("symbol not resolved: {}", name)
            }
            SemaErrorKind::ScopeError { message } => {
                format!("scope error: {}", message)
            }
            SemaErrorKind::HierarchicalPathError { message } => {
                format!("hierarchical path error: {}", message)
            }
            SemaErrorKind::AssignmentError { message } => {
                format!("assignment error: {}", message)
            }
            SemaErrorKind::ReadOnlySignal { name } => {
                format!("read-only signal cannot be assigned: {}", name)
            }
            SemaErrorKind::InvalidLValue { message } => {
                format!("invalid lvalue: {}", message)
            }
            SemaErrorKind::PortMismatch { port_name, expected, found } => {
                format!(
                    "port type mismatch '{}': expected {:?}, found {:?}",
                    port_name, expected, found
                )
            }
            SemaErrorKind::PortDirectionMismatch {
                port_name,
                expected,
                found,
            } => {
                format!(
                    "port direction mismatch '{}': expected {}, found {}",
                    port_name, expected, found
                )
            }
            SemaErrorKind::UnconnectedPort { name } => {
                format!("unconnected port: {}", name)
            }
            SemaErrorKind::PortCountMismatch { module, expected, got } => {
                format!(
                    "port count mismatch for module '{}': expected {}, got {}",
                    module, expected, got
                )
            }
            SemaErrorKind::ArrayIndexError { message } => {
                format!("array index error: {}", message)
            }
            SemaErrorKind::ArrayBoundError { message } => {
                format!("array bound error: {}", message)
            }
            SemaErrorKind::NotSynthesizable { construct, note } => {
                format!("`{}` is not synthesizable: {}", construct, note)
            }
            SemaErrorKind::ModuleNotFound { name } => {
                format!("module not found: {}", name)
            }
            SemaErrorKind::ModuleAlreadyDefined { name } => {
                format!("module already defined: {}", name)
            }
            SemaErrorKind::NotImplemented { feature } => {
                format!("not implemented: {}", feature)
            }
            SemaErrorKind::InternalError { message } => {
                format!("internal error: {}", message)
            }
            SemaErrorKind::WidthMismatch { expected, found } => {
                format!(
                    "width mismatch: expected {} bits, found {} bits",
                    expected, found
                )
            }
            SemaErrorKind::SignednessMismatch { left, right } => {
                format!("signedness mismatch: {:?} and {:?}", left, right)
            }
            SemaErrorKind::ConstEvalError { message } => {
                format!("constant evaluation error: {}", message)
            }
            SemaErrorKind::EventControlError { message } => {
                format!("event control error: {}", message)
            }
            SemaErrorKind::UndeclaredIdent { name } => {
                format!("undeclared identifier: {}", name.to_string())
            }
        }
    }
}

// ============================================================================
// SemaErrorKind
// ============================================================================

#[derive(Debug, Clone)]
pub enum SemaErrorKind {
    // ========================================================================
    // 类型错误
    // ========================================================================
    TypeMismatch {
        expected: TypeId,
        found: TypeId,
    },
    InvalidType {
        message: String,
    },
    TypeNotFound {
        name: String,
    },
    TypeAlreadyDefined {
        name: String,
    },
    IncompatibleTypes {
        left: TypeId,
        right: TypeId,
        op: String,
    },
    UnsupportedType {
        message: String,
    },
    WidthMismatch {
        expected: u64,
        found: u64,
    },
    SignednessMismatch {
        left: String,
        right: String,
    },

    // ========================================================================
    // 符号错误
    // ========================================================================
    SymbolNotFound {
        name: String,
    },
    SymbolAlreadyDefined {
        name: String,
    },
    SymbolNotResolved {
        name: String,
    },

    // ========================================================================
    // 作用域错误
    // ========================================================================
    ScopeError {
        message: String,
    },
    HierarchicalPathError {
        message: String,
    },

    // ========================================================================
    // 赋值错误
    // ========================================================================
    AssignmentError {
        message: String,
    },
    ReadOnlySignal {
        name: String,
    },
    InvalidLValue {
        message: String,
    },

    // ========================================================================
    // 端口/连接错误
    // ========================================================================
    PortMismatch {
        port_name: String,
        expected: TypeId,
        found: TypeId,
    },
    PortDirectionMismatch {
        port_name: String,
        expected: String,
        found: String,
    },
    UnconnectedPort {
        name: String,
    },
    /// 模块实例化时端口连接数与定义不匹配
    PortCountMismatch {
        module: SymbolId,
        expected: usize,
        got: usize,
    },

    // ========================================================================
    // 数组错误
    // ========================================================================
    ArrayIndexError {
        message: String,
    },
    ArrayBoundError {
        message: String,
    },

    // ========================================================================
    // 模块错误
    // ========================================================================
    ModuleNotFound {
        name: SymbolId,
    },
    ModuleAlreadyDefined {
        name: String,
    },

    // ========================================================================
    // 常量求值错误
    // ========================================================================
    ConstEvalError {
        message: String,
    },

    // ========================================================================
    // 事件控制错误
    // ========================================================================
    EventControlError {
        message: String,
    },

    // ========================================================================
    // 综合错误
    // ========================================================================
    /// 不可综合的构造（仅在综合模式下报告）
    NotSynthesizable {
        construct: String,
        note: String,
    },

    // ========================================================================
    // 通用错误
    // ========================================================================
    NotImplemented {
        feature: String,
    },
    InternalError {
        message: String,
    },
    UndeclaredIdent {
        name: SymbolId,
    },
}

// ============================================================================
// SemaErrorCollector
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct SemaErrorCollector {
    errors: Vec<SemaError>,
    has_error: bool,
}

impl SemaErrorCollector {
    pub fn new() -> Self {
        SemaErrorCollector { errors: Vec::new(), has_error: false }
    }

    pub fn push(&mut self, error: SemaError) {
        self.has_error = true;
        self.errors.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn has_error(&self) -> bool {
        self.has_error
    }

    pub fn len(&self) -> usize {
        self.errors.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &SemaError> {
        self.errors.iter()
    }

    pub fn into_errors(self) -> Vec<SemaError> {
        self.errors
    }

    pub fn extend(&mut self, mut other: SemaErrorCollector) {
        self.errors.append(&mut other.errors);
        self.has_error = self.has_error || other.has_error;
    }

    pub fn clear(&mut self) {
        self.errors.clear();
        self.has_error = false;
    }
}

// ============================================================================
// 便捷宏
// ============================================================================

#[macro_export]
macro_rules! sema_error {
    ($ctx:expr, $syntax_id:expr, $kind:expr, $span:expr) => {{
        let err = $crate::sema::SemaError::new($syntax_id, $kind, $span);
        $ctx.errors.push(err);
    }};
    ($ctx:expr, $syntax_id:expr, $kind:expr, $span:expr, $($note:tt)+) => {{
        let err = $crate::sema::SemaError::new($syntax_id, $kind, $span)
            .with_note(format!($($note)+));
        $ctx.errors.push(err);
    }};
}
