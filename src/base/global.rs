// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
