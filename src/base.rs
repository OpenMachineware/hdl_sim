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
