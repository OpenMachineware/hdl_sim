// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
