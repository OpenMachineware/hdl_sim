// src/base/mod.rs
//! Base模块 - 编译器基础设施

pub mod symbol_pool;
pub mod type_pool;
pub mod string_pool;
pub mod diagnostics;
pub mod logger;
pub mod source_map;
pub mod span;
pub mod config;
pub mod error;
pub mod timer;
pub mod color;
pub mod location_map;

// 重新导出
pub use symbol_pool::*;
pub use type_pool::*;
pub use string_pool::*;
pub use diagnostics::*;
pub use logger::*;
pub use source_map::*;
pub use span::*;
pub use config::*;
pub use error::*;
pub use timer::*;
pub use color::*;
pub use location_map::*;
