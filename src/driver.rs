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

//! Driver - compiler pipeline entry point
//!
//! Chains parse → sema → hir → drop(AST), producing an owned IR pool.
//!
//! v1 minimal implementation:
//! - Single file input
//! - Errors: abort on parser/sema failure, output via DiagnosticEmitter
//! - Success: return PipelineResult (HIRPool + GlobalContext + module_ids)
//! - AST arena is released at pipeline end; HIR and downstream IRs live
//!   in an independent memory pool
//!
//! Future work (TODO):
//! - Multi-file / include dependencies
//! - Split dual arena (early AST release after lexer/parser rework)
//! - Incremental compilation, caching
//! - OptLevel actually taking effect (v1 is placeholder only)

pub mod cli;
pub mod context;
pub mod hir_check;
pub mod mir_check;
pub mod pipeline;
pub mod sema_check;

pub use cli::hdlsim_main;
pub use context::{CompileConfig, CompileCtx, OptLevel};
pub use hir_check::{HirTestOutput, hir_check};
pub use mir_check::{MirTestOutput, mir_check, mir_check_opt};
pub use pipeline::{PipelineResult, run};
pub use sema_check::{SemaTestOutput, sema_check, sema_check_synth};
