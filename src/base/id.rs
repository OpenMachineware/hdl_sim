// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Globally-unique ID type; all IR/semantic-layer IDs are based on this.
//! IDs are valid only within the owning Arena's lifetime;
//! they auto-invalidate on Arena drop with no dangling risk.
use std::fmt;
use std::hash::Hash;
/// Globally-unique node ID for identifying nodes in AST/HIR/MIR IR layers.
/// - An unsigned integer, zero runtime overhead, equivalent to a C pointer.
/// - No lifetime parameter; lifetime is managed by the owning Arena.
///   The ID itself holds no references.
/// - Each IR layer (AST/HIR/MIR) has an independent ID space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct SyntaxId(pub u32);
impl SyntaxId {
    /// Invalid ID constant, used for initialization or placeholder.
    pub const INVALID: SyntaxId = SyntaxId(u32::MAX);
    /// Allocate the next ID; only called by Parser/Arena during node creation.
    #[inline]
    pub fn next(current: &mut u32) -> Self {
        let id = *current;
        *current += 1;
        SyntaxId(id)
    }
}
impl fmt::Display for SyntaxId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
