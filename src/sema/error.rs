// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Sema-phase error definitions
//!
//! All semantic errors must be caught before entering HIR

use crate::base::SyntaxId;
use crate::base::{Span, SymbolId, TypeId};

// ============================================================================
// SemaError
// ============================================================================

#[derive(Debug, Clone)]
pub struct SemaError {
    /// AST syntax node that triggered this error.
    /// Complements Span: Span locates text, SyntaxNodeId locates AST node.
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
    // Type errors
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
    // Symbol errors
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
    // Scope errors
    // ========================================================================
    ScopeError {
        message: String,
    },
    HierarchicalPathError {
        message: String,
    },

    // ========================================================================
    // Assignment errors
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
    // Port / connection errors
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
    /// Instantiation port count does not match module definition
    PortCountMismatch {
        module: SymbolId,
        expected: usize,
        got: usize,
    },

    // ========================================================================
    // Array errors
    // ========================================================================
    ArrayIndexError {
        message: String,
    },
    ArrayBoundError {
        message: String,
    },

    // ========================================================================
    // Module errors
    // ========================================================================
    ModuleNotFound {
        name: SymbolId,
    },
    ModuleAlreadyDefined {
        name: String,
    },

    // ========================================================================
    // Constant evaluation errors
    // ========================================================================
    ConstEvalError {
        message: String,
    },

    // ========================================================================
    // Event control errors
    // ========================================================================
    EventControlError {
        message: String,
    },

    // ========================================================================
    // Synthesis errors
    // ========================================================================
    /// Not synthesizable construct (reported in synthesis mode only)
    NotSynthesizable {
        construct: String,
        note: String,
    },

    // ========================================================================
    // General errors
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
// Convenience macros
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
