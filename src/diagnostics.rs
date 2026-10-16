// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! Error diagnostic conversion layer

pub mod lex_diagnostic;
pub mod parser_diagnostic;
pub mod sema_diagnostic;

pub use lex_diagnostic::convert_lex_errors;
pub use parser_diagnostic::convert_parser_errors;
pub use sema_diagnostic::convert_sema_errors;
