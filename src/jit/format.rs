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

//! Formatting for `$display`-style system tasks.
//!
//! Implements the subset of Verilog format specifiers needed for
//! Icarus Verilog compatible output: `%d %h %b %o %s %m %t %x %%`
//! (upper/lower case variants), escaped newlines/tabs, and 4-state
//! (X/Z) rendering.

use crate::base::FourStateValue;

/// Format a `$display`-style format string with 4-state arguments.
///
/// - `fmt`: the format string; `None` prints the arguments separated by
///   spaces (Icarus default when no format string is given).
/// - `args`: evaluated argument values.
/// - `widths`: declared bit width of each argument (used to trim
///   leading zeros in `%h`/`%b`/`%o`).
pub fn format_display(
    fmt: Option<&str>,
    args: &[FourStateValue],
    widths: &[u32],
) -> String {
    let Some(fmt) = fmt else {
        let mut s = String::new();
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                s.push(' ');
            }
            s.push_str(&format_dec(a));
        }
        return s;
    };

    let mut out = String::new();
    let mut chars = fmt.chars().peekable();
    let mut ai = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            },
            '%' => {
                // Optional '0' flag and explicit width digits.
                if chars.peek() == Some(&'0') {
                    chars.next();
                }
                while let Some(&d) = chars.peek() {
                    if d.is_ascii_digit() {
                        chars.next();
                    } else {
                        break;
                    }
                }
                let conv = chars.next();
                match conv {
                    Some('d') | Some('D') | Some('u') | Some('U') => {
                        if let Some(v) = args.get(ai) {
                            out.push_str(&format_dec(v));
                        }
                        ai += 1;
                    }
                    Some('h') | Some('H') => {
                        if let Some(v) = args.get(ai) {
                            out.push_str(&format_hex(v, width_of(ai, widths)));
                        }
                        ai += 1;
                    }
                    Some('b') | Some('B') => {
                        if let Some(v) = args.get(ai) {
                            out.push_str(&format_bin(v, width_of(ai, widths)));
                        }
                        ai += 1;
                    }
                    Some('o') | Some('O') => {
                        if let Some(v) = args.get(ai) {
                            out.push_str(&format_oct(v, width_of(ai, widths)));
                        }
                        ai += 1;
                    }
                    Some('s') | Some('S') => {
                        if let Some(v) = args.get(ai) {
                            out.push_str(&format_str(v));
                        }
                        ai += 1;
                    }
                    Some('m') | Some('M') => {
                        // Hierarchy name: not available in the flat
                        // interpreter model.
                    }
                    Some('t') | Some('T') => {
                        if args.get(ai).is_some() {
                            ai += 1;
                        }
                        // Time is always 0 in the convergent model.
                        out.push('0');
                    }
                    Some('%') => out.push('%'),
                    Some(o) => {
                        out.push('%');
                        out.push(o);
                    }
                    None => out.push('%'),
                }
            }
            c => out.push(c),
        }
    }
    out
}

fn width_of(idx: usize, widths: &[u32]) -> u32 {
    widths.get(idx).copied().unwrap_or(64).max(1)
}

/// Decimal rendering. Any X/Z bit renders as `x`.
fn format_dec(v: &FourStateValue) -> String {
    if v.xz_mask != 0 { "x".to_string() } else { v.value.to_string() }
}

/// Hex rendering, trimmed to the declared width.
fn format_hex(v: &FourStateValue, width: u32) -> String {
    let nibbles = ((width + 3) / 4).max(1);
    let mut out = String::new();
    for i in (0..nibbles).rev() {
        let lo = i * 4;
        let hi = (lo + 3).min(63);
        let mut known = 0u64;
        let mut bits = 0u64;
        for b in lo..=hi {
            known |= (1 - ((v.xz_mask >> b) & 1)) << (b - lo);
            bits |= ((v.value >> b) & 1) << (b - lo);
        }
        if known == 0xF {
            out.push_str(&format!("{:x}", bits));
        } else if known == 0 {
            // Entirely unknown nibble: single 'x'.
            out.push('x');
        } else {
            // Partially known: render bit-by-bit.
            for b in (0..4).rev() {
                if (v.xz_mask >> (lo + b)) & 1 != 0 {
                    out.push('x');
                } else {
                    out.push_str(&format!("{}", (v.value >> (lo + b)) & 1));
                }
            }
        }
    }
    out
}

/// Binary rendering, padded to the declared width.
fn format_bin(v: &FourStateValue, width: u32) -> String {
    let width = width.max(1) as u32;
    let mut out = String::new();
    for b in (0..width).rev() {
        let b = b.min(63);
        if (v.xz_mask >> b) & 1 != 0 {
            out.push('x');
        } else {
            out.push_str(&format!("{}", (v.value >> b) & 1));
        }
    }
    out
}

/// Octal rendering, trimmed to the declared width.
fn format_oct(v: &FourStateValue, width: u32) -> String {
    let groups = ((width + 2) / 3).max(1);
    let mut out = String::new();
    for i in (0..groups).rev() {
        let lo = i * 3;
        let hi = (lo + 2).min(63);
        let mut known = 0u64;
        let mut bits = 0u64;
        for b in lo..=hi {
            known |= (1 - ((v.xz_mask >> b) & 1)) << (b - lo);
            bits |= ((v.value >> b) & 1) << (b - lo);
        }
        if known == 0x7 {
            out.push_str(&format!("{:o}", bits));
        } else if known == 0 {
            // Entirely unknown group: single 'x'.
            out.push('x');
        } else {
            for b in (0..3).rev() {
                if (v.xz_mask >> (lo + b)) & 1 != 0 {
                    out.push('x');
                } else {
                    out.push_str(&format!("{}", (v.value >> (lo + b)) & 1));
                }
            }
        }
    }
    out
}

/// String rendering: the value is stored little-endian (first character
/// in the lowest byte), rendered most-significant byte first, stopping
/// at the first NUL byte.
fn format_str(v: &FourStateValue) -> String {
    let mut bytes = [0u8; 8];
    for i in 0..8 {
        bytes[i] = ((v.value >> (i * 8)) & 0xFF) as u8;
    }
    let mut end = 8;
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    bytes[..end].iter().rev().map(|&b| b as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::FourStateValue;

    fn fsv(value: u64, xz_mask: u64) -> FourStateValue {
        FourStateValue { value, xz_mask }
    }

    #[test]
    fn plain_text() {
        assert_eq!(
            format_display(Some("hello world"), &[], &[]),
            "hello world"
        );
    }

    #[test]
    fn escaped_newline_tab() {
        assert_eq!(format_display(Some("a\\nb\\tc"), &[], &[]), "a\nb\tc");
    }

    #[test]
    fn formats_dec_hex_bin_oct() {
        let v = fsv(0b1010_1111, 0);
        assert_eq!(
            format_display(Some("%d %h %b %o"), &[v, v, v, v], &[8, 8, 8, 8]),
            "175 af 10101111 257"
        );
    }

    #[test]
    fn hex_trims_to_width() {
        let v = fsv(0x0F, 0);
        // 8-bit width -> "0f"
        assert_eq!(format_display(Some("%h"), &[v], &[8]), "0f");
        // 4-bit width -> "f"
        assert_eq!(format_display(Some("%h"), &[v], &[4]), "f");
    }

    #[test]
    fn xz_rendering() {
        // 8-bit all-X value (note: FourStateValue::x() only sets the
        // LSB; use an explicit mask for a fully unknown value).
        let x = fsv(0, 0xFF);
        assert_eq!(format_display(Some("%d"), &[x], &[8]), "x");
        assert_eq!(format_display(Some("%h"), &[x], &[8]), "xx");
        assert_eq!(format_display(Some("%b"), &[x], &[8]), "xxxxxxxx");
        // partially known nibble: bit-by-bit
        let v = fsv(0b1010, 0b0001); // 4'b101x
        assert_eq!(format_display(Some("%h"), &[v], &[4]), "101x");
    }

    #[test]
    fn no_format_string() {
        let v = fsv(42, 0);
        assert_eq!(format_display(None, &[v], &[8]), "42");
        assert_eq!(
            format_display(None, &[fsv(1, 0), fsv(2, 0)], &[8, 8]),
            "1 2"
        );
    }

    #[test]
    fn string_format() {
        let s = fsv(0x48454C4C_4F, 0); // "HELLO"
        assert_eq!(format_display(Some("%s"), &[s], &[40]), "HELLO");
    }

    #[test]
    fn literal_percent_and_time() {
        assert_eq!(format_display(Some("100%%"), &[], &[]), "100%");
        assert_eq!(format_display(Some("t=%0t"), &[fsv(0, 0)], &[64]), "t=0");
    }
}
