// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Base64 as Workbench reads and writes it (`Base64`, after VTK's `vtkBase64Utilities`).

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Not a character of the alphabet.
const NONE: u8 = 0xff;

/// The value of each character; `=` counts as 0.
static VALUES: [u8; 256] = {
    let mut t = [NONE; 256];
    let mut i = 0;
    while i < 64 {
        t[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    t[b'=' as usize] = 0;
    t
};

/// The bytes in base64, padded with `=`.
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut groups = bytes.chunks_exact(3);
    for b in &mut groups {
        let v = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        out.extend([
            ALPHABET[(v >> 18) as usize],
            ALPHABET[(v >> 12 & 63) as usize],
            ALPHABET[(v >> 6 & 63) as usize],
            ALPHABET[(v & 63) as usize],
        ]);
    }
    match *groups.remainder() {
        [a] => out.extend([
            ALPHABET[usize::from(a >> 2)],
            ALPHABET[usize::from(a << 4 & 0x30)],
            b'=',
            b'=',
        ]),
        [a, b] => out.extend([
            ALPHABET[usize::from(a >> 2)],
            ALPHABET[usize::from(a << 4 & 0x30 | b >> 4)],
            ALPHABET[usize::from(b << 2 & 0x3c)],
            b'=',
        ]),
        _ => {}
    }
    out
}

/// The bytes of a text in base64, up to its first group with padding or with a character that has
/// no place there.
pub fn decode(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for g in text.chunks_exact(4) {
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| VALUES[usize::from(g[k])]);
        if (a | b | c | d) == NONE || [a, b, c, d].contains(&NONE) {
            break;
        }
        let v = [a << 2 | b >> 4, b << 4 | c >> 2, c << 6 | d];
        if g[2] == b'=' {
            out.push(v[0]);
            break;
        }
        if g[3] == b'=' {
            out.extend(&v[..2]);
            break;
        }
        out.extend(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for n in 0..70u8 {
            let bytes: Vec<u8> = (0..n)
                .map(|i| i.wrapping_mul(151).wrapping_add(n))
                .collect();
            assert_eq!(decode(&encode(&bytes)), bytes);
        }
        assert_eq!(encode(b"any carnal pleas"), b"YW55IGNhcm5hbCBwbGVhcw==");
        assert_eq!(decode(b"YW55\nIGNh"), b"any");
        assert_eq!(decode(b"YW5="), b"an");
        assert_eq!(decode(b"YW5"), b"");
    }
}
