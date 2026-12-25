// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What dcm2niix prints while it reads: kept in order with its stream, so that files read side by
//! side print as if they had been read one after the other.

use larmorx_core::cfmt;
pub use larmorx_core::cfmt::Stream;

/// Messages in the order they were made, their bytes as dcm2niix prints them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Messages(Vec<(Stream, Vec<u8>)>);

impl Messages {
    pub fn iter(&self) -> impl Iterator<Item = (Stream, &[u8])> {
        self.0.iter().map(|(s, b)| (*s, b.as_slice()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Everything printed on one stream.
    pub fn bytes(&self, stream: Stream) -> Vec<u8> {
        let parts = self.0.iter().filter(|(s, _)| *s == stream);
        parts.flat_map(|(_, b)| b.iter().copied()).collect()
    }

    /// Adds what was printed elsewhere.
    pub fn extend(&mut self, more: Messages) {
        self.0.extend(more.0);
    }

    pub(crate) fn out(&mut self, message: Vec<u8>) {
        self.0.push((Stream::Out, message));
    }

    pub(crate) fn warning(&mut self, message: Vec<u8>) {
        self.0
            .push((Stream::Out, [b"Warning: ", message.as_slice()].concat()));
    }

    pub(crate) fn error(&mut self, message: Vec<u8>) {
        self.0
            .push((Stream::Err, [b"Error: ", message.as_slice()].concat()));
    }
}

/// A piece of a message.
pub(crate) trait Piece {
    fn put(&self, line: &mut Vec<u8>);
}

impl Piece for &str {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self.as_bytes());
    }
}

impl Piece for String {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self.as_bytes());
    }
}

impl Piece for &[u8] {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self);
    }
}

impl<const N: usize> Piece for &[u8; N] {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(*self);
    }
}

impl Piece for Vec<u8> {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self);
    }
}

impl Piece for &Vec<u8> {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self);
    }
}

impl Piece for &crate::Text {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(self.as_bytes());
    }
}

macro_rules! whole {
    ($($t:ty)*) => {$(
        impl Piece for $t {
            fn put(&self, line: &mut Vec<u8>) {
                line.extend_from_slice(self.to_string().as_bytes());
            }
        }
    )*};
}
whole!(i32 u32 i64 u64 usize);

/// A yes or no as C prints it.
impl Piece for bool {
    fn put(&self, line: &mut Vec<u8>) {
        line.push(b'0' + u8::from(*self));
    }
}

/// `%g`.
pub(crate) struct G(pub f64);

impl Piece for G {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(cfmt::g(self.0, 6).as_bytes());
    }
}

/// `%f`.
pub(crate) struct F(pub f64);

impl Piece for F {
    fn put(&self, line: &mut Vec<u8>) {
        line.extend_from_slice(cfmt::f(self.0, 6).as_bytes());
    }
}

/// Several `%g` with a separator between them.
pub(crate) struct Gs<'a>(pub &'a [f32], pub &'a str);

impl Piece for Gs<'_> {
    fn put(&self, line: &mut Vec<u8>) {
        for (i, v) in self.0.iter().enumerate() {
            if i > 0 {
                self.1.put(line);
            }
            G(f64::from(*v)).put(line);
        }
    }
}

/// The bytes of a message from its pieces.
macro_rules! text {
    ($($piece:expr),* $(,)?) => {{
        let mut line: Vec<u8> = Vec::new();
        $($crate::message::Piece::put(&$piece, &mut line);)*
        line
    }};
}
pub(crate) use text;
