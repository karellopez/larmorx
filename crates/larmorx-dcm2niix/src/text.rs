// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Text as dcm2niix keeps it: a value of the file, cut to the room of its C array.

/// Room of an ordinary text (64 characters and the end mark).
pub const ROOM: usize = 66;
/// Room of a long text.
pub const ROOM_LARGE: usize = 256;

/// The bytes of a text element (its character set is the file's; most are ASCII).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text(Vec<u8>);

impl Text {
    pub fn new() -> Text {
        Text(Vec::new())
    }

    /// The bytes before the first NUL of `bytes`.
    pub fn from_c(bytes: &[u8]) -> Text {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Text(bytes[..end].to_vec())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `part` occurs in it (`strstr`).
    pub fn contains(&self, part: &str) -> bool {
        self.find(part).is_some()
    }

    /// Where `part` first occurs.
    pub fn find(&self, part: &str) -> Option<usize> {
        let part = part.as_bytes();
        self.0.windows(part.len()).position(|w| w == part)
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Only the first `len` bytes stay.
    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    /// Every `from` becomes `to`.
    pub fn replace(&mut self, from: u8, to: u8) {
        for b in &mut self.0 {
            if *b == from {
                *b = to;
            }
        }
    }

    pub fn to_upper(&self) -> Text {
        Text(self.0.to_ascii_uppercase())
    }

    pub fn retain(&mut self, keep: impl Fn(u8) -> bool) {
        self.0.retain(|&b| keep(b));
    }

    /// Changes each byte.
    pub fn map(&mut self, f: impl Fn(u8) -> u8) {
        for b in &mut self.0 {
            *b = f(*b);
        }
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text(s.as_bytes().to_vec())
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.0 == other.as_bytes()
    }
}

/// A text element of `len` bytes, of which `value` holds at least the first `room + 1` (or all):
/// one blank at its end dropped, cut to the room, one `_` at the cut dropped. `None` for an
/// empty element (what the text held before stays).
pub(crate) fn element_text(value: &[u8], len: usize, room: usize) -> Option<Text> {
    if len < 1 {
        return None;
    }
    let mut n = len;
    if len <= value.len() && value[len - 1] == b' ' {
        n -= 1;
    }
    let mut kept = if n < room { n + 1 } else { room };
    if kept == room && value.get(kept - 2) == Some(&b'_') {
        kept -= 2;
    }
    Some(Text::from_c(&value[..(kept - 1).min(value.len())]))
}

/// Everything but the digits and points that follow `key` becomes a blank: with `p`, `p2s4` leaves
/// the 2.
pub(crate) fn only_after_key(text: &mut Text, key: u8) {
    let mut after = false;
    for b in &mut text.0 {
        if !(b.is_ascii_digit() || *b == b'.') {
            after = *b == key;
            *b = b' ';
        } else if !after {
            *b = b' ';
        }
    }
}

/// Everything but the digits becomes a blank.
pub(crate) fn only_digits(bytes: &mut [u8]) {
    for b in bytes {
        if !b.is_ascii_digit() {
            *b = b' ';
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str, room: usize) -> String {
        element_text(s.as_bytes(), s.len(), room)
            .unwrap()
            .to_string()
    }

    #[test]
    fn blanks_and_cuts() {
        assert_eq!(read("AX T2 ", ROOM), "AX T2");
        assert_eq!(read("AX T2  ", ROOM), "AX T2 ");
        assert_eq!(read(" ", ROOM), "");
        assert_eq!(element_text(b"", 0, ROOM), None);
        assert_eq!(
            element_text(b"1.2.3\0", 6, ROOM).unwrap().to_string(),
            "1.2.3"
        );
        let long = "a".repeat(80);
        assert_eq!(read(&long, ROOM).len(), 65);
        let cut = format!("{}_{}", "a".repeat(64), "b");
        assert_eq!(read(&cut, ROOM), "a".repeat(63));
        assert_eq!(read(&"b".repeat(300), ROOM_LARGE).len(), 255);
    }

    #[test]
    fn keys() {
        let mut t = Text::from_c(b"p2s4");
        only_after_key(&mut t, b's');
        assert_eq!(t.to_string(), "   4");
        let mut b = *b"H11-2";
        only_digits(&mut b);
        assert_eq!(&b, b" 11 2");
    }
}
