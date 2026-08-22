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

//! Compile context - compile configuration and source repository
//!
//! Intentionally kept as a thin shell: it only holds the
//! configuration + SourceDb to avoid self-references.
//! The arena / pools are owned locally by the pipeline and their
//! owned parts are moved out when it finishes.

use crate::base::SourceDb;
use crate::jit::SimdBackend;
use std::path::PathBuf;

/// Optimization level (v1 placeholder, not yet consumed by the
/// pipeline)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OptLevel {
    /// No optimization
    None,
    O1,
    O2,
    O3,
}

impl Default for OptLevel {
    fn default() -> Self {
        OptLevel::None
    }
}

/// Compile configuration
#[derive(Debug, Clone)]
pub struct CompileConfig {
    /// Entry file path
    pub input_path: PathBuf,
    /// Optimization level
    pub opt_level: OptLevel,
    /// SIMD backend (auto/neon/avx2/soft)
    pub simd_backend: SimdBackend,
    /// Parallel thread count (None = automatic, 0 = disabled)
    pub parallel_threads: Option<usize>,
    /// Synthesis mode: when true, non-synthesizable statements
    /// produce an error
    pub synthesis_mode: bool,
}

impl Default for CompileConfig {
    fn default() -> Self {
        CompileConfig {
            input_path: PathBuf::from("test.sv"),
            opt_level: OptLevel::None,
            simd_backend: SimdBackend::default(),
            parallel_threads: None,
            synthesis_mode: false,
        }
    }
}

/// Compile context
///
/// Holds the configuration and source repository. The pipeline
/// consumes it by value.
pub struct CompileCtx {
    pub config: CompileConfig,
    pub db: SourceDb,
}

impl CompileCtx {
    /// Constructs from an entry file path (compatible with the old
    /// calling convention in main.rs).
    pub fn new(input_path: impl Into<PathBuf>) -> Self {
        CompileCtx {
            config: CompileConfig {
                input_path: input_path.into(),
                ..CompileConfig::default()
            },
            db: SourceDb::new(),
        }
    }

    /// Constructs from a full configuration.
    pub fn with_config(config: CompileConfig) -> Self {
        CompileCtx { config, db: SourceDb::new() }
    }
}
