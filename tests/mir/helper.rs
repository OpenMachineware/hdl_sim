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

//! MIR test helper extension trait
//!
//! Provides convenience query methods for `FourStateValue`.

use hdlsim::base::FourStateValue;

/// Convenience judgment extension for FourStateValue.
pub trait ConstValueExt {
    /// Returns true if the value is the specified integer
    /// (a pure value without X/Z).
    fn is_int(&self, n: u64) -> bool;
}

impl ConstValueExt for FourStateValue {
    fn is_int(&self, n: u64) -> bool {
        self.value == n && self.xz_mask == 0
    }
}
