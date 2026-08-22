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

//! Sema test entry point (for testing/diagnostics, not a stable
//! public API)
//!
//! Provides an in-memory parse -> sema pipeline that drains out
//! structured errors and an annotation pool, so integration tests can
//! assert on the sema result. It does not proceed to the hir/drop
//! stages.
//!
//! Differences from `pipeline::run`:
//! - It accepts an in-memory `&str` source, no file is written
//! - It does not build hir and does not release the AST
//! - It returns `SemaTestOutput` (errors + annotation pool) instead
//!   of `PipelineResult`
//! - The production entry point `run` is unchanged; tests use a
//!   separate entry point

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, SourceDb, StringPool, SymbolPool, TypePool};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::error::{SemaError, SemaErrorKind};
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use rustc_hash::FxHashMap;
use std::path::PathBuf;

use crate::base::{SymbolId, SyntaxId, TypeId};

/// Sema test output: structured errors + annotation pool
///
/// Fields are private and accessed via methods, to avoid leaking
/// `FxHashMap` as a public type.
pub struct SemaTestOutput {
    parse_errors: Vec<ParserError>,
    sema_errors: Vec<SemaError>,
    types: TypePool,
    #[allow(dead_code)]
    strings: StringPool,
    syntax_to_type: FxHashMap<SyntaxId, TypeId>,
    symbol_to_def_syntax: FxHashMap<SymbolId, SyntaxId>,
    #[allow(dead_code)]
    references: FxHashMap<SyntaxId, Vec<SyntaxId>>,
}

impl SemaTestOutput {
    /// No errors in parse + sema
    pub fn ok(&self) -> bool {
        self.parse_errors.is_empty() && self.sema_errors.is_empty()
    }

    pub fn parse_errors(&self) -> &[ParserError] {
        &self.parse_errors
    }

    pub fn sema_errors(&self) -> &[SemaError] {
        &self.sema_errors
    }

    /// Whether a sema error satisfying the predicate exists
    pub fn has_sema_error(&self, p: impl Fn(&SemaErrorKind) -> bool) -> bool {
        self.sema_errors.iter().any(|e| p(&e.kind))
    }

    /// Convenience: whether there is an UndeclaredIdent error
    pub fn has_undeclared(&self) -> bool {
        self.has_sema_error(|k| {
            matches!(k, SemaErrorKind::UndeclaredIdent { .. })
        })
    }

    /// Convenience: whether there is a NotSynthesizable error
    pub fn has_not_synthesizable(&self) -> bool {
        self.has_sema_error(|k| {
            matches!(k, SemaErrorKind::NotSynthesizable { .. })
        })
    }

    /// Get the construct names of all NotSynthesizable errors
    pub fn not_synthesizable_constructs(&self) -> Vec<String> {
        self.sema_errors
            .iter()
            .filter_map(|e| {
                if let SemaErrorKind::NotSynthesizable { construct, .. } =
                    &e.kind
                {
                    Some(construct.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Number of nodes with a resolved type (syntax_to_type table
    /// size)
    pub fn num_types_resolved(&self) -> usize {
        self.syntax_to_type.len()
    }

    /// Number of declared symbols (symbol_to_def_syntax table size)
    pub fn num_symbols(&self) -> usize {
        self.symbol_to_def_syntax.len()
    }

    /// Type pool reference (for asserting builtin types, etc.)
    pub fn type_pool(&self) -> &TypePool {
        &self.types
    }
}

// Re-export ParserError so tests can use
// `hdlsim::driver::sema_check::ParserError`
pub use crate::parser::error::ParserError;

/// Run parse -> sema on an in-memory source and return a structured
/// result (does not proceed to hir/drop).
///
/// For testing/diagnostics, not a stable public API.
pub fn sema_check(src: &str) -> SemaTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    // Locally owned arena / pools (same pattern as pipeline.rs)
    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    // ================================================================
    // Phase 1: parse
    // ================================================================
    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        // parser / lt are dropped here, releasing the borrows on
        // symbols / db
        (units, errors)
    };

    // ================================================================
    // Phase 2: sema (fill the annotation pool)
    // ================================================================
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx);
        visitor.visit_ast(&units);
    }

    // Drain the annotation pool (take avoids &mut conflicts)
    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();
    let syntax_to_type = std::mem::take(&mut sema_ctx.syntax_to_type);
    let symbol_to_def_syntax =
        std::mem::take(&mut sema_ctx.symbol_to_def_syntax);
    let references = std::mem::take(&mut sema_ctx.references);

    // Release sema_ctx (drops &mut types) -> symbols (drops
    // &mut strings) -> units / arena (AST memory pool released)
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    SemaTestOutput {
        parse_errors: parse_errors.into_errors(),
        sema_errors,
        types,
        strings,
        syntax_to_type,
        symbol_to_def_syntax,
        references,
    }
}

/// Sema check in synthesis mode (parse -> sema, enabling errors for
/// non-synthesizable statements).
///
/// Difference from `sema_check`: the sema visitor is set with
/// synthesis_mode=true.
pub fn sema_check_synth(src: &str) -> SemaTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        (units, errors)
    };

    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor =
            SemaVisitor::new(&mut sema_ctx).with_synthesis_mode(true);
        visitor.visit_ast(&units);
    }

    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();
    let syntax_to_type = std::mem::take(&mut sema_ctx.syntax_to_type);
    let symbol_to_def_syntax =
        std::mem::take(&mut sema_ctx.symbol_to_def_syntax);
    let references = std::mem::take(&mut sema_ctx.references);

    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    SemaTestOutput {
        parse_errors: parse_errors.into_errors(),
        sema_errors,
        types,
        strings,
        syntax_to_type,
        symbol_to_def_syntax,
        references,
    }
}
