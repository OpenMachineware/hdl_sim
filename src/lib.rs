pub mod ast;
pub mod base;
pub mod diagnostics;
pub mod display;
pub mod driver;
pub mod hir;
pub mod lex;
pub mod parser;
pub mod sema;
pub mod vhir;

pub use ast::{
    AstArrayRange, AstCaseItem, AstClassItem, AstClockingItem, AstCoverBin,
    AstCoverItem, AstDecl, AstDistItem, AstEnumValue, AstExpr, AstGenCaseItem,
    AstGenItem, AstInterfaceItem, AstModportPort, AstModuleItem, AstNode,
    AstPackageItem, AstParam, AstPort, AstPrimitiveEntry, AstProgramItem,
    AstRange, AstStmt, AstStructField, AstStructLiteralField, AstType,
    AstUnionField,
};
pub use base::{SourceDb, StringPool, SymbolPool};
pub use diagnostics::{
    convert_lex_errors, convert_parser_errors, convert_sema_errors,
};
pub use display::DiagnosticEmitter;
pub use driver::{CompileConfig, CompileCtx, OptLevel, PipelineResult, run};
pub use hir::{
    AlgebraicSimplifier, BasicBlock, BasicBlockId, CFGBuilder,
    ConditionalConstantPropagation, ConstantPropagation, CopyPropagation,
    DeadAssignmentElimination, DeadCodeElimination, GlobalValueNumbering,
    HIRScanner, LoopInvariantCodeMotion, OptimizationStats, Pass, PassResult,
    PhiInfo, SSABuilder, SSAInfo, SSAValue, SSAValueId, SwitchCase, Terminator,
    UnSSABuilder, UnSSAResult,
};
pub use lex::{
    CharStream, LexError, LexErrorKind, LexToken, Lexer, Preprocessor, Token,
    TokenKind, Trivia,
};
pub use parser::{Parser, ParserError, ParserErrorKind};
pub use sema::{
    SemaContext, SemaError, SemaErrorCollector, SemaErrorKind, TypeResolver,
};
pub use vhir::{
    AssignKind, BinaryOpKind, CaseStyle, ConstValue, EdgeKind, EdgeRange,
    IRKind, IRNode, IRPool, JoinKind, JumpKind, LangTag, LoopKind, NodeId,
    PortDirection, ProcessKind, UnaryOpKind, VHIRBuilder,
};
