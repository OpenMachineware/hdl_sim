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
