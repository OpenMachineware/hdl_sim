// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Shared node infrastructure for Sea of Nodes IR.
//!
//! `NodeId` and `EdgeRange` are used by all IR layers (HIR, MIR)
//! as the common indexing and edge-slicing primitives.

use std::fmt;

// ============================================================================
// NodeId — global node handle (index into pool nodes array)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const INVALID: Self = NodeId(u32::MAX);
    pub const ROOT: Self = NodeId(0);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n{}", self.0)
    }
}

// ============================================================================
// EdgeRange — contiguous slice [offset, offset+len) in an edge vector
// ============================================================================

#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeRange {
    pub offset: u32,
    pub len: u16,
}
