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

//! Global context shared across all IR layers (HIR, MIR, LIR).
//!
//! Owns the immutable lookup tables that every IR layer needs:
//! - `StringPool` — interned strings, name lookups by `StringId` / `SymbolId`
//! - `TypePool` — concrete type information by `TypeId`
//! - `SourceDb` — source file storage + path→file mapping
//!
//! Wrapped in `Arc<GlobalContext>` so each IR pool holds a cheap clone
//! without lifetimes or synchronisation overhead.

use crate::base::source_db::SourceDb;
use crate::base::string_pool::{StringId, StringPool};
use crate::base::symbol_pool::SymbolId;
use crate::base::type_pool::TypePool;

/// Shared read-only context available to all IR layers.
#[derive(Debug)]
pub struct GlobalContext {
    pub strings: StringPool,
    pub types: TypePool,
    pub source_db: SourceDb,
    /// Compiled symbol table: `SymbolId.0` → name `StringId`.
    ///
    /// The lexer/parser intern names into a short-lived `SymbolPool`,
    /// which borrows the string pool and is dropped at the end of
    /// compilation. Runtime consumers (interpreter, VCD writer) need to
    /// resolve `SymbolId` back to a name, so the pipeline snapshots the
    /// id→name mapping here before dropping the pool.
    symbol_names: Vec<Option<StringId>>,
}

impl GlobalContext {
    pub fn new(
        strings: StringPool,
        types: TypePool,
        source_db: SourceDb,
    ) -> Self {
        GlobalContext { strings, types, source_db, symbol_names: Vec::new() }
    }

    /// Install the compiled symbol table (populated by the pipeline).
    pub fn set_symbol_names(&mut self, names: Vec<Option<StringId>>) {
        self.symbol_names = names;
    }

    /// Raw symbol name table (for bulk consumers such as the VCD writer).
    pub fn symbol_name_ids(&self) -> &[Option<StringId>] {
        &self.symbol_names
    }

    /// Resolve a `SymbolId` back to its name (requires the symbol table).
    #[inline]
    pub fn symbol_name(&self, sym: SymbolId) -> Option<&str> {
        let name_id = self.symbol_names.get(sym.0 as usize).copied()??;
        Some(self.strings.get(name_id))
    }
}
