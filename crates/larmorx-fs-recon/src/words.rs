// SPDX-License-Identifier: Apache-2.0
//! Command lines and names as bytes: a file's name need not be text.

/// Several parts as one name or one line.
macro_rules! text {
    ($($part:expr),* $(,)?) => {
        [$(AsRef::<[u8]>::as_ref(&$part)),*].concat()
    };
}

/// A command line from words, options that may be absent and lists of words.
macro_rules! words {
    ($($part:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut line: $crate::words::Line = Vec::new();
        $($crate::words::Part::add($part, &mut line);)*
        line
    }};
}

pub(crate) use {text, words};

/// A command's words.
pub(crate) type Line = Vec<Vec<u8>>;

/// What a command line is made of.
pub(crate) trait Part {
    fn add(self, line: &mut Line);
}

impl Part for &str {
    fn add(self, line: &mut Line) {
        line.push(self.as_bytes().to_vec());
    }
}

impl Part for String {
    fn add(self, line: &mut Line) {
        line.push(self.into_bytes());
    }
}

impl Part for Vec<u8> {
    fn add(self, line: &mut Line) {
        line.push(self);
    }
}

impl Part for &Vec<u8> {
    fn add(self, line: &mut Line) {
        line.push(self.clone());
    }
}

impl<P: Part> Part for Option<P> {
    fn add(self, line: &mut Line) {
        if let Some(part) = self {
            part.add(line);
        }
    }
}

impl<const N: usize> Part for [&str; N] {
    fn add(self, line: &mut Line) {
        line.extend(self.iter().map(|w| w.as_bytes().to_vec()));
    }
}

impl Part for Line {
    fn add(mut self, line: &mut Line) {
        line.append(&mut self);
    }
}

impl Part for &Line {
    fn add(self, line: &mut Line) {
        line.extend(self.iter().cloned());
    }
}

/// The words of a text that blanks part.
pub(crate) fn split(text: &[u8]) -> Line {
    let blank = |c: &u8| matches!(c, b' ' | b'\t' | b'\n');
    let words = text.split(blank).filter(|w| !w.is_empty());
    words.map(<[u8]>::to_vec).collect()
}
