// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Semantic Analysis
//!
//! Responsibilities:
//! 1. Type resolution: resolve AstType into TypeId in TypePool
//! 2. Symbol resolution: bind AstIdentifier to SymbolId in SymbolPool
//! 3. Type checking: verify operator operand type compatibility
//! 4. Build the prerequisite information for HIR construction
//!
//! All semantic errors are collected via SemaError and must be
//! fully handled before entering HIR

pub mod context;
pub mod error;
pub mod resolver;
pub mod visitor;

pub use context::SemaContext;
pub use error::{SemaError, SemaErrorCollector, SemaErrorKind};
pub use resolver::TypeResolver;
pub use visitor::SemaVisitor;
