// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! Minimal VCD (Value Change Dump) writer.
//!
//! Emits the standard VCD format consumed by waveform viewers such as
//! GTKWave and Icarus Verilog's `vvp`:
//!
//! ```text
//! $date ... $end
//! $version ... $end
//! $timescale 1ns $end
//! $scope module top $end
//! $var wire 8 ! sig [7:0] $end
//! $upscope $end
//! $enddefinitions $end
//! #0
//! $dumpvars
//! b00001111 !
//! $end
//! ```
//!
//! Values are rendered as 4-state binary strings (`0`/`1`/`x`/`z`).

pub mod binary;
pub mod id;
pub mod writer;

pub use binary::to_vcd_binary;
pub use writer::VcdWriter;
