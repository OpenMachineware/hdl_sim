// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! 4-state value rendering.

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
    fn four_state_binary() {
        // 4'b10xz: bit3='1', bit2='0', bit1='x', bit0='z'
        // x = (mask=1, value=0), z = (mask=1, value=1)
        let v = 0b1001;
        let m = 0b0011;
        assert_eq!(to_vcd_binary(v, m, 4), "10xz");
    }
}
