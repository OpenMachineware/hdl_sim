// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
