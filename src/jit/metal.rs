// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Apple Metal GPU acceleration
//!
//! Uses Metal Shading Language (MSL) to execute batch FourStateValue
//! operations on the GPU.
//!
//! ## Applicable scenarios
//!
//! Metal GPU acceleration is only beneficial for:
//! - Very wide signals (> 4096 bits), i.e. vectors of > 64
//!   FourStateValues
//! - Parallel batch operations across many independent signal pairs
//!
//! For the current u64 width (single FourStateValue) per-instruction
//! execution, GPU dispatch overhead (> 0.01ms) far exceeds the cost of
//! a single bitwise operation (< 1ns); using GPU would slow things down.
//!
//! ## Status: Stub
//!
//! Currently a stub. Future full implementation requires:
//! 1. Use the `metal` crate or `objc` FFI to call Metal API
//! 2. Write MSL compute kernels (stored in
//!    src/jit/metal_kernels.metal)
//! 3. Implement MTLDevice → MTLComputePipelineState initialization
//! 4. Implement MTLBuffer creation and data transfer
//! 5. Implement MTLCommandBuffer submission and synchronization
//!
//! ## Reference architecture
//!
//! ```ignore
//! struct MetalAccelerator {
//!     device: metal::Device,
//!     pipeline_and: metal::ComputePipelineState,
//!     pipeline_or: metal::ComputePipelineState,
//!     pipeline_xor: metal::ComputePipelineState,
//!     pipeline_not: metal::ComputePipelineState,
//!     queue: metal::CommandQueue,
//! }
//!
//! impl MetalAccelerator {
//!     fn batch_bit_and(
//!         &self,
//!         dst: &mut [FourStateValue],
//!         a: &[FourStateValue],
//!         b: &[FourStateValue],
//!     ) -> Result<(), MetalError> {
//!         // 1. Create MTLBuffer (shared memory)
//!         // 2. Write a, b
//!         // 3. Dispatch threadgroups
//!         // 4. Wait for completion
//!         // 5. Read back from dst buffer
//!     }
//! }
//! ```

/// Metal accelerator stub
pub struct MetalAccelerator {
    _private: (),
}

/// Metal error
#[derive(Debug)]
pub enum MetalError {
    NotSupported,
    DeviceNotFound,
    PipelineCreationFailed(String),
    BufferAllocationFailed,
    CommandExecutionFailed(String),
}

impl std::fmt::Display for MetalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetalError::NotSupported => write!(
                f,
                "Metal GPU acceleration is currently a stub. \
                 On current platforms 4-state ops are already \
                 optimized via u64 bit-parallel; Metal acceleration \
                 is only beneficial for very wide signals (> 4096 bit)."
            ),
            MetalError::DeviceNotFound => {
                write!(f, "Metal device not found")
            }
            MetalError::PipelineCreationFailed(s) => {
                write!(f, "Metal pipeline creation failed: {}", s)
            }
            MetalError::BufferAllocationFailed => {
                write!(f, "Metal buffer allocation failed")
            }
            MetalError::CommandExecutionFailed(s) => {
                write!(f, "Metal command execution failed: {}", s)
            }
        }
    }
}

impl MetalAccelerator {
    /// Initialize the Metal accelerator
    #[allow(clippy::new_without_default)]
    pub fn new() -> Result<Self, MetalError> {
        Err(MetalError::NotSupported)
    }

    /// Check whether Metal is available on the current platform
    pub fn is_available() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metal_stub() {
        let result = MetalAccelerator::new();
        assert!(result.is_err());
    }

    #[test]
    fn test_metal_not_available() {
        assert!(!MetalAccelerator::is_available());
    }
}
