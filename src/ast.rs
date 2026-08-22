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

//! SystemVerilog AST - Abstract Syntax Tree

pub mod decl;
pub mod expr;
pub mod literal;
pub mod node;
pub mod stmt;
pub mod r#type;
pub mod visit;

pub use decl::{
    AstClassItem, AstClockingItem, AstCoverBin, AstCoverItem, AstDecl,
    AstGenForInit, AstGenItem, AstInstanceParam, AstInterfaceItem,
    AstModportPort, AstModuleItem, AstPackageItem, AstParam, AstPort,
    AstPortConnection, AstPrimitiveEntry, AstProgramItem, ImportTarget,
    PortDirection, RandModifier,
};
pub use expr::{
    AstDistItem, AstEvent, AstExpr, AstRange, AstStructLiteralField, BinaryOp,
    EdgeKind, EventKind, StreamDirection, UnaryOp,
};
pub use literal::{IntegerBase, IntegerValue, TimeUnit, TimeValue};
pub use node::{AstNode, AstNodeKind};
pub use stmt::{
    AssignOp, AstCaseItem, AstGenCaseItem, AstStmt, DisableTarget, JoinType,
};
pub use r#type::{
    AstArrayRange, AstEnumValue, AstStructField, AstType, AstTypeKind,
    AstUnionField,
};
