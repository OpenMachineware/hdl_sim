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

pub mod ast;
pub mod base;
pub mod cpp_gen;
pub mod diagnostics;
pub mod display;
pub mod driver;
pub mod hir;
pub mod ir_common;
pub mod jit;
pub mod lex;
pub mod lir;
pub mod mir;
pub mod parser;
pub mod sema;
pub mod transform;
pub mod vcd;

pub use ast::{
    AstArrayRange, AstCaseItem, AstClassItem, AstClockingItem, AstCoverBin,
    AstCoverItem, AstDecl, AstDistItem, AstEnumValue, AstExpr, AstGenCaseItem,
    AstGenItem, AstInterfaceItem, AstModportPort, AstModuleItem, AstNode,
    AstPackageItem, AstParam, AstPort, AstPrimitiveEntry, AstProgramItem,
    AstRange, AstStmt, AstStructField, AstStructLiteralField, AstType,
    AstUnionField,
};
pub use base::{GlobalContext, SourceDb, StringPool, SymbolPool};
pub use diagnostics::{
    convert_lex_errors, convert_parser_errors, convert_sema_errors,
};
pub use display::DiagnosticEmitter;
pub use driver::{CompileConfig, CompileCtx, OptLevel, PipelineResult, run};
pub use hir::{
    AssignKind, BinaryOpKind, CaseStyle, ConstValue, EdgeKind, EdgeRange,
    HIRBuilder, HIRPool, IRKind, IRNode, JoinKind, JumpKind, LangTag, LoopKind,
    NodeId, PortDirection, ProcessKind, UnaryOpKind,
};
pub use jit::Interpreter;
pub use lex::{
    CharStream, LexError, LexErrorKind, LexToken, Lexer, Preprocessor, Token,
    TokenKind, Trivia,
};
pub use lir::{
    NetlistFormat,
    builder::LIRBuilder,
    cell::{
        BitRange, CellId, CellPort, LIRCell, LIRCellKind, ParamValue, WireId,
    },
    emit_netlist,
    module::{
        LIRInstance, LIRModule, LIRPort, LIRWire,
        PortDirection as LIRPortDirection,
    },
    pool::LIRPool,
};
pub use mir::{
    BlockId, MIRBlock, MIRBuilder, MIRFunction, MIRInst, MIRModule, ValueId,
    pool::MIRPool, run_mir_pipeline,
};
pub use parser::{Parser, ParserError, ParserErrorKind};
pub use sema::{
    SemaContext, SemaError, SemaErrorCollector, SemaErrorKind, TypeResolver,
};
pub use vcd::{VcdWriter, to_vcd_binary};
