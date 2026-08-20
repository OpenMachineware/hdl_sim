// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
