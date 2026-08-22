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

//! Developer log - for instrumenting to find bugs, remove when done.
//!
//! Usage is identical to println!, auto-colored with file, line, and func.
//!
//! ```rust,ignore
//! log_info!("parsed {} tokens", count);
//! log_warn!("suspicious value: {}", v);
//! log_error!("failed at stage {}", stage);
//! ```

use crate::base::color::{Color, Style, StyledString};
use std::fmt::Write;

// ============================================================================
// Internal output function — macros call this, not called directly
// ============================================================================
#[allow(dead_code)]
pub(crate) fn log_raw(
    level: LogLevel,
    file: &str,
    line: u32,
    func: &str,
    args: std::fmt::Arguments,
) {
    let mut line_out = String::new();

    // timestamp (process start to now)
    static START: std::sync::OnceLock<std::time::Instant> =
        std::sync::OnceLock::new();
    let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
    write!(
        line_out,
        "{} ",
        StyledString::styled(
            format!(
                "[{:>6}.{:03}s]",
                elapsed.as_secs(),
                elapsed.subsec_millis()
            ),
            Style::timestamp(),
        )
    )
    .unwrap();

    // level + icon
    write!(
        line_out,
        "{} ",
        StyledString::styled(
            format!("{} {}", level.icon(), level.label()),
            level.style().bold(),
        )
    )
    .unwrap();

    // location
    write!(
        line_out,
        "{} ",
        StyledString::styled(format!("{}:{}", file, line), Style::location())
    )
    .unwrap();

    // function name
    if !func.is_empty() {
        write!(
            line_out,
            "{} ",
            StyledString::styled(format!("[{}]", func), Style::function())
        )
        .unwrap();
    }

    // user message (white)
    write!(
        line_out,
        "{}",
        StyledString::styled(
            args.to_string(),
            Style::new().color(Color::White)
        )
    )
    .unwrap();

    println!("{}", line_out);
}

// ============================================================================
// LogLevel — slim version, just style/icon/label
// ============================================================================
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Success,
}

impl LogLevel {
    fn label(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Success => "SUCCESS",
        }
    }

    fn icon(&self) -> &'static str {
        match self {
            LogLevel::Trace => "🔍",
            LogLevel::Debug => "🐛",
            LogLevel::Info => "ℹ️",
            LogLevel::Warn => "⚠️",
            LogLevel::Error => "❌",
            LogLevel::Success => "✅",
        }
    }

    fn style(&self) -> Style {
        match self {
            LogLevel::Trace => Style::trace(),
            LogLevel::Debug => Style::debug(),
            LogLevel::Info => Style::info(),
            LogLevel::Warn => Style::warning(),
            LogLevel::Error => Style::error(),
            LogLevel::Success => Style::success(),
        }
    }
}

// ============================================================================
// Macros — syntax identical to println!
// ============================================================================

/// `log_info!("hello {}", name);`
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Info,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Debug,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Trace,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Warn,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Error,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_success {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Success,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}
