// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! libbase - compiler foundation library

pub mod arena;
pub mod color;
pub mod diagnostics;
pub mod four_state;
pub mod global;
pub mod id;
pub mod logger;
pub mod source_db;
pub mod span;
pub mod string_pool;
pub mod symbol_pool;
pub mod timer;
pub mod type_pool;

// Convenience re-exports
pub use arena::{DroplessArena, TypedArena};
pub use color::{Color, Style, StyledString};
pub use diagnostics::{
    Diagnostic, DiagnosticBuilder, DiagnosticLevel, SpanLabel,
};
pub use four_state::FourStateValue;
pub use global::GlobalContext;
pub use id::SyntaxId;
pub use source_db::{FileId, SourceDb, SourceFile};
pub use span::{DUMMY_SPAN, Span, Spanned};
pub use string_pool::{StringId, StringPool};
pub use symbol_pool::{SymbolData, SymbolId, SymbolKind, SymbolPool};
pub use timer::{
    SpanGuard, init as timing_init, report as timing_report,
    span as timing_span,
};
pub use type_pool::{
    ArrayRange, AssociativeArrayData, BuiltinType, ClassData, DynamicArrayData,
    EnumData, EnumValue, FunctionData, InterfaceData, ModportData,
    PackedArrayData, ProgramData, QueueData, StructData, StructField, SvType,
    TaskData, TypeId, TypePool, UnionData, UnpackedArrayData, VectorSpec,
    VirtualInterfaceData,
};
