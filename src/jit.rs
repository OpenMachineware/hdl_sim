//! JIT 即时编译系统
//!
//! 包含解释执行器、SIMD 加速和 SoA 信号存储。

pub mod interp;
pub mod metal;
pub mod signal_store;
pub mod simd;

pub use interp::{Interpreter, LocalInterp, SimulationStats};
pub use signal_store::{SignalSnapshot, SignalStore};

// Re-export simd batch functions
pub use simd::{
    batch_add, batch_lshift, batch_mul, batch_neg, batch_rshift, batch_sub,
};
pub use simd::{
    batch_bit_and, batch_bit_not, batch_bit_or, batch_bit_xor, batch_mux,
};

/// SIMD 后端选择
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimdBackend {
    /// 自动选择最优后端
    Auto,
    /// 纯标量回退
    Soft,
    /// ARM NEON (128-bit)
    Neon,
    /// x86 AVX2 (256-bit)
    Avx2,
}

impl SimdBackend {
    /// 将 Auto 解析为运行时实际后端
    pub fn resolve(self) -> Self {
        match self {
            SimdBackend::Auto => Self::resolve_auto(),
            other => other,
        }
    }

    /// 运行时检测最佳后端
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

    /// 此后端的名称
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
