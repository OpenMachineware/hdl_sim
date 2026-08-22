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

//! HIR test entry point (for testing, not a stable public API)
//!
//! Provides an in-memory parse -> sema -> hir pipeline and returns an
//! HIRPool + TypePool + StringPool, so integration tests can walk the
//! Sea of Nodes and assert on its structure.
//!
//! Differences from `sema_check`:
//! - It continues building HIR after sema and returns an HIRPool
//!   instead of an annotation pool
//! - The AST arena is released after HIR construction finishes

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, SourceDb, StringPool, SymbolPool, TypePool};
use crate::hir::{HIRBuilder, HIRPool, NodeId};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use std::path::PathBuf;

/// HIR test output: HIRPool + top-level modules +
/// type/string pools.
pub struct HirTestOutput {
    pub hir_pool: HIRPool,
    pub module_ids: Vec<NodeId>,
    pub types: TypePool,
    pub strings: StringPool,
    parse_errors: Vec<ParserError>,
    sema_errors: Vec<SemaError>,
}

impl HirTestOutput {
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

    /// Find the first node matching the kind predicate
    pub fn find(&self, p: impl Fn(&IRKind) -> bool) -> Option<NodeId> {
        self.hir_pool.iter().find(|(_, node)| p(&node.kind)).map(|(id, _)| id)
    }

    /// Collect all nodes matching the kind predicate
    pub fn find_all(&self, p: impl Fn(&IRKind) -> bool) -> Vec<NodeId> {
        self.hir_pool
            .iter()
            .filter(|(_, node)| p(&node.kind))
            .map(|(id, _)| id)
            .collect()
    }
}

// Re-export parser/sema error types
use crate::hir::IRKind;
use crate::parser::error::ParserError;
use crate::sema::error::SemaError;

/// Run parse -> sema -> hir on an in-memory source and return a
/// structured result.
///
/// For testing only, not a stable public API.
pub fn hir_check(src: &str) -> HirTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    // Phase 1: parse
    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        (units, errors)
    };

    // Phase 2: sema
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx);
        visitor.visit_ast(&units);
    }

    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();

    // Phase 3: hir
    let mut hir_pool = HIRPool::new();
    let module_ids = {
        let mut builder = HIRBuilder::new(&mut hir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        ids
    };

    // Phase 4: release AST + sema
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    HirTestOutput {
        hir_pool,
        module_ids,
        types,
        strings,
        parse_errors: parse_errors.into_errors(),
        sema_errors,
    }
}
