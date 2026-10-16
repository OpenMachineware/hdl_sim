// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! VCD identifier encoding.
//!
//! VCD identifiers are short printable-ASCII codes (excluding `$`)
//! that uniquely tag each signal, e.g. `!`, `"`, `#`, ...

/// VCD identifier characters (printable ASCII excluding `$`).
const ID_CHARS: &[u8] = b"!\"#%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

/// Encode a monotonically increasing index as a VCD identifier.
pub(super) fn id_string(mut n: u32) -> String {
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
}
