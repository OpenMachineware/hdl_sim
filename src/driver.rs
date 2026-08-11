// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
