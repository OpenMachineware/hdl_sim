// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
