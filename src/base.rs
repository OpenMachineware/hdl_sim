//! libbase - 编译器基础库

pub mod arena;
pub mod color;
pub mod diagnostics;
pub mod file_mgr;
pub mod file_repo;
pub mod logger;
pub mod span;
pub mod string_pool;
pub mod symbol_pool;
pub mod timer;
pub mod type_pool;

// 便捷导出
pub use arena::{DroplessArena, TypedArena};
pub use color::{Color, Style, StyledString};
pub use diagnostics::{
    Diagnostic, DiagnosticBuilder, DiagnosticLevel, SpanLabel,
};
pub use file_mgr::{FileId, FileMgr};
pub use file_repo::{FileContent, FileRepo};
pub use logger::{LogLevel, Logger};
pub use span::{DUMMY_SPAN, Span, Spanned};
pub use string_pool::{StringId, StringPool};
pub use symbol_pool::{SymbolData, SymbolId, SymbolKind, SymbolPool};
pub use timer::{GlobalTimer, Timer, TimerGuard};
pub use type_pool::{
    ArrayRange, AssociativeArrayData, BuiltinType, ClassData, DynamicArrayData,
    EnumData, EnumValue, FunctionData, InterfaceData, ModportData,
    PackedArrayData, ProgramData, QueueData, StructData, StructField, SvType,
    TaskData, TypeId, TypePool, UnionData, UnpackedArrayData, VectorSpec,
    VirtualInterfaceData,
};
