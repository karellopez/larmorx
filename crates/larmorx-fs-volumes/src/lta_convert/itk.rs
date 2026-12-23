// SPDX-License-Identifier: Apache-2.0
//! ITK's text form of an affine transform (`specs/lta_convert.md` §2.5): its sections read into the
//! matrix from the target's scanner coordinates to the source's (RAS, where the file is in LPS).

use larmorx_fs_core::sse::{add32, mul32, sub32, widen};

use crate::cxx::Stream;
use crate::text::doubles;

/// Why a file gives no matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    /// What is wrong has been said.
    Said,
    /// A number of the section is not one: FreeSurfer reads the section for ever (FS-1162).
    NoNumber(&'static str),
    /// The file ends before a number of the section (FS-1163).
    Missing(&'static str),
}

/// What reading a file gives.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Read {
    /// What is printed on the way.
    pub said: Vec<u8>,
    pub end: Result<[[f32; 4]; 4], Trouble>,
    /// The `errno` its numbers leave.
    pub errno: Option<i32>,
}

const PARAMETERS: &str = "Parameters:";
const FIXED: &str = "FixedParameters:";

struct Reader<'a> {
    stream: Stream<'a>,
    /// FreeSurfer's rules at the end of a file (FS-1161, FS-1163), or the corrected ones.
    theirs: bool,
    /// The two axes of a flat image, and whether the transform is one of the plane.
    plane: Option<[usize; 2]>,
    flat: bool,
    /// The numbers read last: one that cannot be read keeps its value.
    numbers: [f32; 3],
    /// The matrix as it is in the file, its translation, and the matrix they make.
    rotation: [[f32; 3]; 3],
    shift: [f32; 3],
    matrix: [[f32; 4]; 4],
}

/// Reads a file's text for a volume with depth, or for a flat one in the `plane` of two axes.
pub(super) fn parse(text: &[u8], plane: Option<[usize; 2]>, theirs: bool) -> Read {
    let mut said = Vec::new();
    let mut reader = Reader {
        stream: Stream::new(text),
        theirs,
        plane,
        flat: false,
        numbers: [0.0; 3],
        rotation: [[0.0; 3]; 3],
        shift: [0.0; 3],
        matrix: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };
    let end = reader.sections(&mut said).map(|()| reader.matrix);
    let errno = reader.stream.errno();
    Read { said, end, errno }
}

impl Reader<'_> {
    fn sections(&mut self, said: &mut Vec<u8>) -> Result<(), Trouble> {
        let (mut word, mut any) = (Vec::new(), false);
        while !self.stream.ended() {
            if !self.theirs && any && self.stream.only_comments_left() {
                break;
            }
            self.stream.skip_comments(&mut word);
            self.stream.word(&mut word);
            match &word[..] {
                b"Transform:" => {
                    self.stream.word(&mut word);
                    said.extend_from_slice(&[b"Transform: ", &word[..], b"\n"].concat());
                    match &word[..] {
                        b"AffineTransform_double_2_2" => self.flat = true,
                        b"AffineTransform_double_3_3" | b"MatrixOffsetTransformBase_double_3_3" => {
                        }
                        _ => return refuse(said, b"Transform type unknown!"),
                    }
                    if self.flat && self.plane.is_none() {
                        return refuse(said, b"Transform is 2D but images 3D?");
                    }
                }
                b"Parameters:" => self.parameters()?,
                b"FixedParameters:" => self.centre(said)?,
                _ => return refuse(said, &[&word[..], b" unknown!"].concat()),
            }
            any = true;
        }
        Ok(())
    }

    /// The next `n` numbers of a section.
    fn read<const N: usize>(&mut self, section: &'static str) -> Result<[f32; N], Trouble> {
        for v in self.numbers.iter_mut().take(N) {
            if !self.stream.float(v) {
                if !self.stream.ended() {
                    return Err(Trouble::NoNumber(section));
                }
                if !self.theirs {
                    return Err(Trouble::Missing(section));
                }
            }
        }
        Ok(std::array::from_fn(|k| self.numbers[k]))
    }

    fn parameters(&mut self) -> Result<(), Trouble> {
        if let Some(axes) = self.plane.filter(|_| self.flat) {
            for r in axes {
                let row: [f32; 2] = self.read(PARAMETERS)?;
                for (c, v) in axes.into_iter().zip(row) {
                    self.matrix[r][c] = v;
                }
            }
            let shift: [f32; 2] = self.read(PARAMETERS)?;
            for (r, v) in axes.into_iter().zip(shift) {
                self.matrix[r][3] = -v;
            }
            return Ok(());
        }
        for r in 0..3 {
            self.rotation[r] = self.read(PARAMETERS)?;
        }
        self.shift = self.read(PARAMETERS)?;
        for (r, row) in self.rotation.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                // x and y point the other way in LPS
                self.matrix[r][c] = if (r == 2) != (c == 2) { -v } else { v };
            }
        }
        self.translate();
        Ok(())
    }

    /// The centre the matrix turns about: `t + f - R f`.
    fn centre(&mut self, said: &mut Vec<u8>) -> Result<(), Trouble> {
        if self.flat {
            let [a, b] = self.read(FIXED)?;
            if a != 0.0 || b != 0.0 {
                let what = "2D fixedParameters not equal to zero (not implemented): %g %g";
                return refuse(said, &doubles(what, &[widen(a), widen(b)]));
            }
            return Ok(());
        }
        let f: [f32; 3] = self.read(FIXED)?;
        for (r, t) in self.shift.iter_mut().enumerate() {
            *t = add32(*t, f[r]);
            for (&v, &fc) in self.rotation[r].iter().zip(&f) {
                *t = sub32(*t, mul32(v, fc));
            }
        }
        self.translate();
        Ok(())
    }

    fn translate(&mut self) {
        let [x, y, z] = self.shift;
        for (row, t) in self.matrix.iter_mut().zip([-x, -y, z]) {
            row[3] = t;
        }
    }
}

/// The end of the program after the reader's message.
fn refuse(said: &mut Vec<u8>, what: &[u8]) -> Result<(), Trouble> {
    said.extend_from_slice(&[b"ERROR readITK: ", what, b"\n"].concat());
    Err(Trouble::Said)
}
