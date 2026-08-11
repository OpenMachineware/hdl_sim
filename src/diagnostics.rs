// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Error diagnostic conversion layer

pub mod lex_diagnostic;
pub mod parser_diagnostic;
pub mod sema_diagnostic;

pub use lex_diagnostic::convert_lex_errors;
pub use parser_diagnostic::convert_parser_errors;
pub use sema_diagnostic::convert_sema_errors;
