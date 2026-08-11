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
use crate::base::string_pool::StringPool;
use crate::base::type_pool::TypePool;

/// Shared read-only context available to all IR layers.
#[derive(Debug)]
pub struct GlobalContext {
    pub strings: StringPool,
    pub types: TypePool,
    pub source_db: SourceDb,
}

impl GlobalContext {
    pub fn new(
        strings: StringPool,
        types: TypePool,
        source_db: SourceDb,
    ) -> Self {
        GlobalContext { strings, types, source_db }
    }
}
