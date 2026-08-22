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
