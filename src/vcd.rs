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

use rustc_hash::FxHashMap;

/// VCD identifier characters (printable ASCII excluding `$`).
const ID_CHARS: &[u8] = b"!\"#%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

/// Encode a monotonically increasing index as a VCD identifier.
fn id_string(mut n: u32) -> String {
    let base = ID_CHARS.len() as u32;
    let mut s = String::new();
    loop {
        s.push(ID_CHARS[(n % base) as usize] as char);
        n /= base;
        if n == 0 {
            break;
        }
    }
    s
}

/// VCD writer building the dump in memory.
#[derive(Debug, Default)]
pub struct VcdWriter {
    buf: String,
    next_id: u32,
    /// signal name → VCD identifier
    ids: FxHashMap<String, String>,
}

impl VcdWriter {
    pub fn new() -> Self {
        VcdWriter::default()
    }

    /// `$date` / `$version` / `$timescale` header.
    pub fn header(&mut self, date: &str, version: &str, timescale: &str) {
        self.buf.push_str(&format!("$date\n    {date}\n$end\n"));
        self.buf.push_str(&format!("$version\n    {version}\n$end\n"));
        self.buf.push_str(&format!("$timescale {timescale} $end\n"));
    }

    /// Open a `$scope module <name> $end` section.
    pub fn scope(&mut self, scope_type: &str, name: &str) {
        self.buf.push_str(&format!("$scope {scope_type} {name} $end\n"));
    }

    /// Close a scope.
    pub fn upscope(&mut self) {
        self.buf.push_str("$upscope $end\n");
    }

    /// Declare a wire signal; returns its VCD identifier.
    pub fn declare(&mut self, name: &str, width: u32) -> String {
        match self.ids.get(name) {
            Some(existing) => existing.clone(),
            None => {
                let id = id_string(self.next_id);
                self.next_id += 1;
                self.ids.insert(name.to_string(), id.clone());
                let range = if width > 1 {
                    format!(" [{}:0]", width - 1)
                } else {
                    String::new()
                };
                self.buf.push_str(&format!(
                    "$var wire {width} {id} {name}{range} $end\n"
                ));
                id
            }
        }
    }

    /// `$enddefinitions $end`.
    pub fn end_definitions(&mut self) {
        self.buf.push_str("$enddefinitions $end\n");
    }

    /// Write initial values (`#0` + `$dumpvars ... $end`).
    pub fn dump_initial(&mut self, values: &[(String, String)]) {
        self.buf.push_str("#0\n");
        self.dump_values(values);
    }

    /// Write a set of value changes as `$dumpvars ... $end`.
    pub fn dump_values(&mut self, values: &[(String, String)]) {
        self.buf.push_str("$dumpvars\n");
        for (name, binary) in values {
            if let Some(id) = self.ids.get(name) {
                self.buf.push_str(&format!("b{binary} {id}\n"));
            }
        }
        self.buf.push_str("$end\n");
    }

    /// Finish and return the VCD text.
    pub fn into_string(self) -> String {
        self.buf
    }
}

/// Render a 4-state value as a binary VCD string.
pub fn to_vcd_binary(value: u64, xz_mask: u64, width: u32) -> String {
    let width = width.max(1);
    let mut s = String::with_capacity(width as usize);
    for bit in (0..width).rev() {
        let bit = bit.min(63);
        let b = (xz_mask >> bit) & 1;
        let v = (value >> bit) & 1;
        s.push(match (b, v) {
            (1, 0) => 'x',
            (1, 1) => 'z',
            (0, 0) => '0',
            (0, 1) => '1',
            _ => unreachable!(),
        });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_encoding() {
        assert_eq!(id_string(0), "!");
        assert_eq!(id_string(1), "\"");
        // base-94 encoding: n = 94 → low digit '!', high digit '"'
        assert_eq!(id_string(ID_CHARS.len() as u32), "!\"");
    }

    #[test]
    fn full_dump() {
        let mut w = VcdWriter::new();
        w.header("today", "hdl_sim", "1ns");
        w.scope("module", "top");
        let id_a = w.declare("a", 8);
        let id_b = w.declare("clk", 1);
        w.upscope();
        w.end_definitions();
        assert_eq!(id_a, "!");
        assert_eq!(id_b, "\"");
        w.dump_initial(&[
            ("a".to_string(), to_vcd_binary(0x0F, 0, 8)),
            ("clk".to_string(), to_vcd_binary(0, 0, 1)),
        ]);
        let s = w.into_string();
        assert!(s.contains("$timescale 1ns $end\n"));
        assert!(s.contains("$var wire 8 ! a [7:0] $end\n"));
        assert!(s.contains("$var wire 1 \" clk $end\n"));
        assert!(s.contains("b00001111 !\n"));
        assert!(s.contains("b0 \"\n"));
    }

    #[test]
    fn four_state_binary() {
        // 4'b10xz: bit3='1', bit2='0', bit1='x', bit0='z'
        // x = (mask=1, value=0), z = (mask=1, value=1)
        let v = 0b1001;
        let m = 0b0011;
        assert_eq!(to_vcd_binary(v, m, 4), "10xz");
    }
}
