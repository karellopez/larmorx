// SPDX-License-Identifier: Apache-2.0
//! Base64 (RFC 4648) for whole arrays: 3 bytes as 4 letters, a table look-up for each two letters.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The two letters of every 12 bits.
static PAIRS: [[u8; 2]; 4096] = {
    let mut t = [[0; 2]; 4096];
    let mut i = 0;
    while i < 4096 {
        t[i] = [LETTERS[i >> 6], LETTERS[i & 63]];
        i += 1;
    }
    t
};

/// What is no letter.
const NONE: u8 = 0xff;

static VALUES: [u8; 256] = {
    let mut t = [NONE; 256];
    let mut i = 0;
    while i < 64 {
        t[LETTERS[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// `bytes` in base64, added to `out`, filled up with `=` where they are no multiple of 3.
pub fn encode(bytes: &[u8], out: &mut Vec<u8>) {
    let start = out.len();
    out.resize(start + bytes.len().div_ceil(3) * 4, b'=');
    let (threes, rest) = bytes.as_chunks::<3>();
    let (fours, _) = out[start..].as_chunks_mut::<4>();
    for (o, b) in fours.iter_mut().zip(threes) {
        let v = usize::from(b[0]) << 16 | usize::from(b[1]) << 8 | usize::from(b[2]);
        let (x, y) = (PAIRS[v >> 12], PAIRS[v & 4095]);
        *o = [x[0], x[1], y[0], y[1]];
    }
    if let Some(o) = fours.get_mut(threes.len()) {
        let at = |i: usize| usize::from(rest.get(i).copied().unwrap_or(0));
        let v = at(0) << 16 | at(1) << 8;
        let (x, y) = (PAIRS[v >> 12], PAIRS[v & 4095]);
        o[..2].copy_from_slice(&x);
        if rest.len() == 2 {
            o[2] = y[0];
        }
    }
}

/// Whether `c` is a blank or a line's end.
fn blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

/// A text in base64 read piece by piece.
pub struct Decoder<'a> {
    text: &'a [u8],
    /// Whether blanks between the letters are passed over (else they end the text).
    blanks: bool,
    /// Blanks stood before a letter: they were passed over, or ended the text.
    pub met_blanks: bool,
    /// Blanks were passed over since the last letter.
    after_blanks: bool,
    held: u32,
    count: u32,
    done: bool,
}

impl<'a> Decoder<'a> {
    /// `text` from its first letter on.
    pub fn new(text: &'a [u8], blanks: bool) -> Decoder<'a> {
        Decoder {
            text,
            blanks,
            met_blanks: false,
            after_blanks: false,
            held: 0,
            count: 0,
            done: false,
        }
    }

    /// Fills `out` as far as the text goes: how many bytes there were. Fewer than `out` holds: the text
    /// has ended (at its end, at `=` or at what is no letter).
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        let mut n = 0;
        while n < out.len() && !self.done {
            if self.count == 0 {
                // whole groups of four letters
                let (fours, _) = self.text.as_chunks::<4>();
                let (threes, _) = out[n..].as_chunks_mut::<3>();
                let mut k = 0;
                for (o, f) in threes.iter_mut().zip(fours) {
                    let v = f.map(|c| VALUES[c as usize]);
                    if v[0] | v[1] | v[2] | v[3] > 63 {
                        break;
                    }
                    let v = u32::from(v[0]) << 18
                        | u32::from(v[1]) << 12
                        | u32::from(v[2]) << 6
                        | u32::from(v[3]);
                    *o = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                    k += 1;
                }
                if k > 0 {
                    self.met_blanks |= self.after_blanks;
                    self.after_blanks = false;
                }
                self.text = &self.text[4 * k..];
                n += 3 * k;
                if n == out.len() {
                    break;
                }
            }
            // one letter
            let Some((&c, rest)) = self.text.split_first() else {
                self.done = true;
                break;
            };
            match VALUES[c as usize] {
                NONE if blank(c) => {
                    if !self.blanks {
                        self.met_blanks = self.more();
                        self.done = true;
                        break;
                    }
                    self.after_blanks = true;
                }
                NONE => {
                    self.done = true;
                    break;
                }
                v => {
                    self.met_blanks |= self.after_blanks;
                    self.after_blanks = false;
                    self.held = self.held << 6 | u32::from(v);
                    self.count += 6;
                    if self.count >= 8 {
                        self.count -= 8;
                        out[n] = (self.held >> self.count) as u8;
                        self.held &= (1 << self.count) - 1;
                        n += 1;
                    }
                }
            }
            self.text = rest;
        }
        n
    }

    /// Reads what is left: whether all of it is letters, `=` at the end, and blanks. (Workbench takes a text
    /// apart before it looks at the bytes: one wrong character at its very end is enough to refuse it.)
    pub fn sound(mut self) -> bool {
        let mut some = [0; 3 * 1024];
        while self.read(&mut some) == some.len() {}
        let end = self.text.iter().skip_while(|&&c| c == b'=');
        end.into_iter().all(|&c| blank(c))
    }

    /// Whether letters are left (behind blanks, too).
    pub fn more(&self) -> bool {
        !self.done
            && self
                .text
                .iter()
                .find(|&&c| !blank(c))
                .is_some_and(|&c| VALUES[c as usize] != NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> String {
        let mut out = Vec::new();
        encode(bytes, &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_standard_s_examples() {
        for (b, t) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(text(b.as_bytes()), t);
            let mut out = [0; 16];
            let n = Decoder::new(t.as_bytes(), false).read(&mut out);
            assert_eq!(&out[..n], b.as_bytes());
        }
    }

    #[test]
    fn a_wrong_character_at_the_end_is_found() {
        let sound = |t: &str| Decoder::new(t.as_bytes(), true).sound();
        assert!(sound("Zm9vYmFy") && sound("Zm9vYg==") && sound("Zm9v\nYg==\n"));
        assert!(!sound("Zm9vYg='") && !sound("Zm9vYmF'") && !sound("Zm9v'mFy"));
        // (blanks between groups of four are noticed)
        let mut d = Decoder::new(b"Zm9v\nYmFy", true);
        assert_eq!((d.read(&mut [0; 6]), d.met_blanks), (6, true));
    }

    #[test]
    fn pieces_and_blanks_do_not_matter() {
        let bytes: Vec<u8> = (0..1000u32).map(|i| ((i * i) >> 3) as u8).collect();
        let t = text(&bytes);
        let folded: String = t
            .as_bytes()
            .chunks(61)
            .map(|c| String::from_utf8(c.to_vec()).unwrap() + "\n ")
            .collect();
        for size in [1, 2, 3, 7, 64, 999, 1000, 2000] {
            for (t, blanks) in [(&t, false), (&folded, true)] {
                let mut d = Decoder::new(t.as_bytes(), blanks);
                let mut out = Vec::new();
                loop {
                    let mut some = vec![0; size];
                    let n = d.read(&mut some);
                    out.extend_from_slice(&some[..n]);
                    if n < size {
                        break;
                    }
                }
                assert!(out == bytes);
                assert_eq!(d.met_blanks, blanks);
            }
        }
        let mut d = Decoder::new(folded.as_bytes(), false);
        assert_eq!(d.read(&mut [0; 1000]), 45);
        assert!(d.met_blanks);
    }
}
