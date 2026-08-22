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
