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

//! Sema context.

use crate::base::type_pool::TypePool;
use crate::base::{Span, SymbolId, SyntaxId};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};
use rustc_hash::FxHashMap;

/// Sema phase context.
///
/// Holds all semantic information that must persist across Visitor walks.
/// The Visitor fills these maps while walking the AST; after the walk, the
/// HIR Builder queries them via syntax_id to build IRNodes.
///
/// Lifetime notes:
/// - `'a` only borrows `type_pool: &'a mut TypePool`. TypePool is an owning
///   structure (no internal lifetimes), so `'a` is not tied to the AST arena
///   or StringPool; it can end immediately after `drop(sema_ctx)`, letting
///   the pipeline move the types out.
/// - Early versions held `&'a mut SymbolPool<'a>` / `&'a DroplessArena` /
///   `&'a SourceDb` here, but sema never accesses them (the visitor keeps its
///   own scope stack, and the resolver only uses type_pool). Those dead
///   fields unified `'a` with the StringPool borrow, locking it to the end of
///   the function and preventing the pipeline from releasing symbols/strings.
///   They have been removed.
pub struct SemaContext<'a> {
    /// Type pool (the resolver's only write target)
    pub type_pool: &'a mut TypePool,
    /// Current module name
    pub current_module: Option<SymbolId>,
    /// Error collector
    pub errors: SemaErrorCollector,

    // ===== Added in the refactor: syntax_id → semantic-information maps =====
    /// AST syntax node → resolved type
    /// Filled by the Visitor after resolving the type; consumed by the HIR
    /// Builder
    pub syntax_to_type: FxHashMap<SyntaxId, crate::base::type_pool::TypeId>,

    /// AST syntax node → the symbol name that node defines
    /// Lets HIR building know "which symbol this node defines"
    pub syntax_to_def_symbol: FxHashMap<SyntaxId, SymbolId>,

    /// Symbol name → the AST syntax node that defines that symbol
    /// Lets HIR building know "where this symbol is defined"
    pub symbol_to_def_syntax: FxHashMap<SymbolId, SyntaxId>,

    /// Reference edges: use-site syntax_id → list of definition-site syntax_ids
    /// The HIR Builder turns this table directly into IRNode edges
    pub references: FxHashMap<SyntaxId, Vec<SyntaxId>>,

    /// Typedef / named-type name → resolved TypeId.
    ///
    /// The type-resolution phase (resolve_named) looks up user-defined types
    /// in this table. After the visitor resolves Typedef/StructDef/UnionDef/
    /// EnumDef in visit_decl, it registers (name, TypeId) here.
    /// The typedef name itself should also be registered on the scope stack
    /// via visitor declare_symbol for undeclared checks, but type lookup goes
    /// through here (because the scope stack stores symbol-definition info,
    /// and resolve_type needs to look up the table in TypeResolver, which
    /// routes through SemaContext).
    pub typedefs: FxHashMap<SymbolId, crate::base::type_pool::TypeId>,

    /// Top-level design unit (module / interface / program / package) name →
    /// its definition site.
    ///
    /// Used for duplicate-module checks. Before the visitor handles a Design
    /// Unit declaration, it queries this table; on a hit it emits a
    /// ModuleAlreadyDefined error and skips the walk of that unit.
    pub defined_design_units: FxHashMap<SymbolId, SyntaxId>,

    /// LocalParam / Parameter constant name → evaluated result.
    ///
    /// Used for constant folding: when eval_constant_expression in the
    /// resolver encounters an Identifier, it looks up this table and replaces
    /// the symbol reference with its constant value, enabling further
    /// derivation of logic-vector widths, generate conditions, etc.
    pub const_values: FxHashMap<SymbolId, u64>,

    /// Module name → port list (port name + direction).
    ///
    /// Filled when a module is defined; used to validate port connections at
    /// module instantiation.
    pub module_ports: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl<'a> SemaContext<'a> {
    pub fn new(type_pool: &'a mut TypePool) -> Self {
        SemaContext {
            type_pool,
            current_module: None,
            errors: SemaErrorCollector::new(),
            syntax_to_type: FxHashMap::default(),
            syntax_to_def_symbol: FxHashMap::default(),
            symbol_to_def_syntax: FxHashMap::default(),
            references: FxHashMap::default(),
            typedefs: FxHashMap::default(),
            defined_design_units: FxHashMap::default(),
            const_values: FxHashMap::default(),
            module_ports: FxHashMap::default(),
        }
    }

    /// Records an error (with a syntax_id)
    pub fn emit_error(
        &mut self,
        syntax_id: SyntaxId,
        span: Span,
        kind: SemaErrorKind,
    ) {
        let err = SemaError::new(syntax_id, kind, span);
        self.errors.push(err);
    }

    /// Records an error with context (with a syntax_id)
    pub fn emit_error_with_context(
        &mut self,
        syntax_id: SyntaxId,
        span: Span,
        kind: SemaErrorKind,
        context: impl FnOnce(SemaError) -> SemaError,
    ) {
        let err = context(SemaError::new(syntax_id, kind, span));
        self.errors.push(err);
    }

    // ========================================================================
    // Convenience query interface (for use by the HIR Builder)
    // ========================================================================

    /// Queries the type of an AST syntax node
    pub fn type_of(
        &self,
        syntax_id: SyntaxId,
    ) -> Option<crate::base::type_pool::TypeId> {
        self.syntax_to_type.get(&syntax_id).copied()
    }

    /// Queries a symbol's definition site (syntax_id)
    pub fn def_syntax_of(&self, name: SymbolId) -> Option<SyntaxId> {
        self.symbol_to_def_syntax.get(&name).copied()
    }

    /// Queries all definition nodes referenced by a use site
    pub fn references_of(
        &self,
        use_syntax_id: SyntaxId,
    ) -> Option<&[SyntaxId]> {
        self.references.get(&use_syntax_id).map(|v| v.as_slice())
    }

    /// Registers a typedef/struct/enum/union name → TypeId mapping.
    /// resolve_named later uses it for name resolution.
    pub fn register_typedef_name(
        &mut self,
        name: SymbolId,
        ty: crate::base::type_pool::TypeId,
    ) {
        self.typedefs.insert(name, ty);
    }

    /// Resolves the type defined by a typedef/struct/enum/union by name.
    /// Returns None if the name is undefined (the caller decides whether to
    /// report TypeNotFound).
    pub fn resolve_typedef_name(
        &self,
        name: SymbolId,
    ) -> Option<crate::base::type_pool::TypeId> {
        self.typedefs.get(&name).copied()
    }

    /// Attempts to register the name of a design unit
    /// (module / interface / program / package).
    /// If a unit with the same name is already registered → returns
    /// Err(SyntaxId) pointing at the original definition site, and the caller
    /// should report ModuleAlreadyDefined; otherwise returns Ok(()) and
    /// registers it.
    pub fn try_register_design_unit(
        &mut self,
        name: SymbolId,
        new_def_syntax: SyntaxId,
    ) -> Result<(), SyntaxId> {
        if let Some(&prev) = self.defined_design_units.get(&name) {
            return Err(prev);
        }
        self.defined_design_units.insert(name, new_def_syntax);
        Ok(())
    }

    /// Attempts to register a localparam/parameter name → constant value
    /// mapping. If the name already exists (duplicate declaration), returns
    /// false and the caller uses SymbolAlreadyDefined.
    pub fn try_register_const_value(
        &mut self,
        name: SymbolId,
        value: u64,
    ) -> bool {
        if self.const_values.contains_key(&name) {
            return false;
        }
        self.const_values.insert(name, value);
        true
    }

    /// Queries a registered localparam/parameter constant value.
    pub fn resolve_const_value(&self, name: SymbolId) -> Option<u64> {
        self.const_values.get(&name).copied()
    }
}
