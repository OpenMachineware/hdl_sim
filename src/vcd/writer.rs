// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! VCD file writer.

use rustc_hash::FxHashMap;

use super::id::id_string;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vcd::binary::to_vcd_binary;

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
}
