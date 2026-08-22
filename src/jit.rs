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

//! JIT (Just-In-Time) compilation system
//!
//! Contains the interpreter, SIMD acceleration, and SoA signal storage.

pub mod format;
pub mod interp;
pub mod metal;
pub mod signal_store;
pub mod simd;

pub use format::format_display;
pub use interp::{Interpreter, LocalInterp, SimulationStats};
pub use signal_store::{SignalSnapshot, SignalStore};

// Re-export simd batch functions
pub use simd::{
    batch_add, batch_lshift, batch_mul, batch_neg, batch_rshift, batch_sub,
};
pub use simd::{
    batch_bit_and, batch_bit_not, batch_bit_or, batch_bit_xor,
    batch_merge_conflict, batch_mux,
};

/// SIMD backend selection
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimdBackend {
    /// Auto-select best backend
    Auto,
    /// Pure scalar fallback
    Soft,
    /// ARM NEON (128-bit)
    Neon,
    /// x86 AVX2 (256-bit)
    Avx2,
}

impl SimdBackend {
    /// Resolve Auto to the actual runtime backend
    pub fn resolve(self) -> Self {
        match self {
            SimdBackend::Auto => Self::resolve_auto(),
            other => other,
        }
    }

    /// Detect the best backend at runtime
    #[allow(unreachable_code)]
    fn resolve_auto() -> Self {
        #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
        {
            return SimdBackend::Neon;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            return SimdBackend::Avx2;
        }
        SimdBackend::Soft
    }

    /// Name of this backend
    pub fn name(self) -> &'static str {
        match self {
            SimdBackend::Auto => "auto",
            SimdBackend::Soft => "soft",
            SimdBackend::Neon => "neon",
            SimdBackend::Avx2 => "avx2",
        }
    }
}

impl Default for SimdBackend {
    fn default() -> Self {
        SimdBackend::Auto
    }
}

impl From<&str> for SimdBackend {
    fn from(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "auto" => SimdBackend::Auto,
            "soft" => SimdBackend::Soft,
            "neon" => SimdBackend::Neon,
            "avx2" | "avx" => SimdBackend::Avx2,
            _ => SimdBackend::Auto,
        }
    }
}
