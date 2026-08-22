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

//! Sema-phase error to diagnostic conversion

use crate::base::Diagnostic;
use crate::sema::error::{SemaError, SemaErrorKind};

impl SemaError {
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut diag = match &self.kind {
            SemaErrorKind::TypeMismatch { expected, found } => {
                Diagnostic::error("type mismatch")
                    .with_note(format!("expected type {:?}, found {:?}", expected, found))
                    .with_help("check the type of the expression or variable")
            }
            SemaErrorKind::InvalidType { message } => {
                Diagnostic::error(format!("invalid type: {}", message))
                    .with_help("check the type declaration")
            }
            SemaErrorKind::TypeNotFound { name } => {
                Diagnostic::error(format!("type not found: {}", name))
                    .with_note("this type has not been defined in the current scope")
                    .with_help("check the spelling or add a `typedef`")
            }
            SemaErrorKind::TypeAlreadyDefined { name } => {
                Diagnostic::error(format!("type already defined: {}", name))
                    .with_note("this type name is already in use")
                    .with_help("choose a different name")
            }
            SemaErrorKind::IncompatibleTypes { left, right, op } => {
                Diagnostic::error(format!("incompatible types for operation '{}'", op))
                    .with_note(format!("left type: {:?}, right type: {:?}", left, right))
                    .with_help("check the types of the operands")
            }
            SemaErrorKind::UnsupportedType { message } => {
                Diagnostic::error(format!("unsupported type: {}", message))
                    .with_note("this type is not supported in the current context")
            }
            SemaErrorKind::WidthMismatch { expected, found } => {
                Diagnostic::error(format!("width mismatch: expected {} bits, found {} bits", expected, found))
                    .with_help("check the bit widths of the operands")
            }
            SemaErrorKind::SignednessMismatch { left, right } => {
                Diagnostic::warning(format!("signedness mismatch: {:?} and {:?}", left, right))
                    .with_note("mixing signed and unsigned values may produce unexpected results")
                    .with_help("use explicit casts to resolve the mismatch")
            }
            SemaErrorKind::SymbolNotFound { name } => {
                Diagnostic::error(format!("symbol not found: {}", name))
                    .with_note("this symbol has not been declared in the current scope")
                    .with_help("check the spelling or declare the symbol")
            }
            SemaErrorKind::SymbolAlreadyDefined { name } => {
                Diagnostic::error(format!("symbol already defined: {}", name))
                    .with_note("this symbol name is already in use in the current scope")
                    .with_help("choose a different name")
            }
            SemaErrorKind::SymbolNotResolved { name } => {
                Diagnostic::error(format!("symbol not resolved: {}", name))
                    .with_note("the symbol could not be resolved")
                    .with_help("check the symbol name or import the necessary module")
            }
            SemaErrorKind::ScopeError { message } => {
                Diagnostic::error(format!("scope error: {}", message))
                    .with_help("check the scope of the symbol")
            }
            SemaErrorKind::HierarchicalPathError { message } => {
                Diagnostic::error(format!("hierarchical path error: {}", message))
                    .with_help("check the hierarchical path")
            }
            SemaErrorKind::AssignmentError { message } => {
                Diagnostic::error(format!("assignment error: {}", message))
                    .with_help("check the assignment")
            }
            SemaErrorKind::ReadOnlySignal { name } => {
                Diagnostic::error(format!("read-only signal cannot be assigned: {}", name))
                    .with_note("signals declared as `input` or `wire` cannot be assigned in procedural blocks")
                    .with_help("declare the signal as `reg` or `logic` if you need to assign it")
            }
            SemaErrorKind::InvalidLValue { message } => {
                Diagnostic::error(format!("invalid lvalue: {}", message))
                    .with_help("the left-hand side of an assignment must be a writable signal")
            }
            SemaErrorKind::PortMismatch { port_name, expected, found } => {
                Diagnostic::error(format!("port type mismatch: {}", port_name))
                    .with_note(format!("expected {:?}, found {:?}", expected, found))
                    .with_help("check the port connection")
            }
            SemaErrorKind::PortDirectionMismatch { port_name, expected, found } => {
                Diagnostic::error(format!("port direction mismatch: {}", port_name))
                    .with_note(format!("expected {}, found {}", expected, found))
                    .with_help("check the port direction")
            }
            SemaErrorKind::UnconnectedPort { name } => {
                Diagnostic::warning(format!("unconnected port: {}", name))
                    .with_note("this port is not connected in the instance")
                    .with_help("connect the port or use a default value")
            }
            SemaErrorKind::PortCountMismatch { module, expected, got } => {
                Diagnostic::error(format!(
                    "port count mismatch for module '{}': expected {}, got {}",
                    module, expected, got
                ))
                .with_help("check the port list of the instantiated module")
            }
            SemaErrorKind::ArrayIndexError { message } => {
                Diagnostic::error(format!("array index error: {}", message))
                    .with_help("check the array index")
            }
            SemaErrorKind::ArrayBoundError { message } => {
                Diagnostic::error(format!("array bound error: {}", message))
                    .with_help("check the array bounds")
            }
            SemaErrorKind::ModuleNotFound { name } => {
                Diagnostic::error(format!("module not found: {}", name))
                    .with_note("this module has not been defined or is not in the library")
                    .with_help("check the module name and library search path")
            }
            SemaErrorKind::ModuleAlreadyDefined { name } => {
                Diagnostic::error(format!("module already defined: {}", name))
                    .with_note("this module name is already in use")
                    .with_help("choose a different module name")
            }
            SemaErrorKind::ConstEvalError { message } => {
                Diagnostic::error(format!("constant evaluation error: {}", message))
                    .with_help("the expression must be a compile-time constant")
            }
            SemaErrorKind::EventControlError { message } => {
                Diagnostic::error(format!("event control error: {}", message))
                    .with_help("check the event control expression")
            }
            SemaErrorKind::NotImplemented { feature } => {
                Diagnostic::error(format!("not implemented: {}", feature))
                    .with_note("this feature is not yet supported")
            }
            SemaErrorKind::NotSynthesizable { construct, note } => {
                Diagnostic::error(format!("`{}` is not synthesizable", construct))
                    .with_note(note)
                    .with_help("use only synthesizable constructs for netlist output")
            }
            SemaErrorKind::InternalError { message } => {
                Diagnostic::bug(format!("internal error: {}", message))
                    .with_note("this is a compiler bug, please report it")
            }
            SemaErrorKind::UndeclaredIdent { name } => {
                Diagnostic::bug(format!("undeclared identifier: {}",
                                        name.to_string()))
            }
        };

        diag = diag.with_span(self.span);

        if let Some(name) = self.context.symbol_name {
            diag = diag.with_note(format!("symbol: {}", name));
        }

        if let Some(note) = &self.context.note {
            diag = diag.with_note(note);
        }

        // with_secondary does not exist, use with_label instead
        if let Some(secondary) = self.context.secondary_span {
            diag = diag.with_label(crate::base::SpanLabel::secondary(
                secondary,
                "related location",
            ));
        }

        diag
    }
}

pub fn convert_sema_errors(errors: Vec<SemaError>) -> Vec<Diagnostic> {
    errors.into_iter().map(|e| e.to_diagnostic()).collect()
}
