// SPDX-License-Identifier: Apache-2.0
//! The surface atlas (`.gcs`; `specs/mris_ca_label.md` §2): what a region's inputs look like at each place of a coarse
//! sphere, and how likely each region is at each place of a fine one, alone and beside its neighbours.
//!
//! In memory everything of a kind lies in one list: the classes of a node, the regions of a place, what was seen beside
//! them. Each class keeps its covariance's inverse and determinant, which FreeSurfer makes again for every likelihood.

use larmorx_core::defects::{FS_1682, FS_1683, FS_1684, FS_1686};
use larmorx_fs_core::Process;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::ColorTable;
use larmorx_fs_core::process::codes;

use super::program::{fatal, lossy, refused};
use crate::em::cli::f;
use crate::em::program::End;

const MAGIC: i32 = 0xabab_cdcd_u32 as i32;
/// The number before the colour table.
const TABLE: i32 = 1;
/// The inputs an atlas may have, and the longest name of one.
const MOST_INPUTS: i32 = 10;
const LONGEST_NAME: i32 = 1024;
/// Of the four directions kept beside a region, the two that hold anything: along the first principal direction and
/// along the second.
pub const DIRECTIONS: usize = 4;

/// An input the atlas was made of.
#[derive(Clone, Debug)]
pub struct Input {
    pub name: Vec<u8>,
    /// How often it was averaged over its neighbours.
    pub averages: i32,
    pub flags: i32,
}

/// The atlas.
#[derive(Debug, Default)]
pub struct Gcs {
    pub inputs: Vec<Input>,
    /// The orders of the icosahedra that carry the classes and the priors.
    pub class_order: i32,
    pub prior_order: i32,
    /// Node `n`'s classes are `class_start[n]..class_start[n + 1]`.
    pub class_start: Vec<u32>,
    pub class_region: Vec<i32>,
    pub class_train: Vec<i32>,
    /// `n` means and `n x n` covariances a class.
    pub mean: Vec<f32>,
    pub covariance: Vec<f32>,
    /// The covariances' inverses and determinants ([`Gcs::solve`]).
    pub inverse: Vec<f32>,
    pub determinant: Vec<f32>,
    /// Place `p`'s regions are `start[p]..start[p + 1]`.
    pub start: Vec<u32>,
    pub region: Vec<i32>,
    pub prior: Vec<f32>,
    /// What was seen beside region entry `e` in direction `d`: `beside[4 e + d]..beside[4 e + d + 1]`.
    pub beside: Vec<u32>,
    pub other: Vec<i32>,
    pub share: Vec<f32>,
    pub table: Option<ColorTable>,
}

/// The file's bytes, read from the front; `None` when it ends too early.
struct Bytes<'a> {
    b: &'a [u8],
    at: usize,
    /// Whether it ended before a matrix's size.
    unsized_matrix: bool,
}

impl Bytes<'_> {
    fn four(&mut self) -> Option<[u8; 4]> {
        let v = self.b.get(self.at..self.at + 4)?.try_into().ok()?;
        self.at += 4;
        Some(v)
    }

    fn int(&mut self) -> Option<i32> {
        self.four().map(i32::from_be_bytes)
    }

    fn float(&mut self) -> Option<f32> {
        self.four().map(f32::from_be_bytes)
    }

    fn blanks(&mut self) {
        while self
            .b
            .get(self.at)
            .is_some_and(|c| matches!(c, b' ' | 9..=13))
        {
            self.at += 1;
        }
    }

    /// The next word of a matrix's text.
    fn word(&mut self) -> Option<&str> {
        self.blanks();
        let from = self.at;
        while self
            .b
            .get(self.at)
            .is_some_and(|c| !matches!(c, b' ' | 9..=13))
        {
            self.at += 1;
        }
        (self.at > from && self.at < self.b.len())
            .then(|| std::str::from_utf8(&self.b[from..self.at]).ok())
            .flatten()
    }

    /// A matrix of `rows` x `cols` numbers added to `to`: `Some(false)` for one of another size.
    fn matrix(&mut self, rows: i32, cols: i32, to: &mut Vec<f32>) -> Option<bool> {
        self.unsized_matrix = true;
        self.word()?;
        let r: i32 = self.word()?.parse().ok()?;
        let c: i32 = self.word()?.parse().ok()?;
        self.unsized_matrix = false;
        if (r, c) != (rows, cols) {
            return Some(false);
        }
        for _ in 0..rows * cols {
            to.push(self.word()?.parse().ok()?);
        }
        self.blanks();
        Some(true)
    }
}

/// How reading stopped.
enum Stopped {
    Early,
    Sizes(String),
}

/// The vertices of the icosahedron of an order.
pub fn vertices_of(order: i32) -> usize {
    10 * 4usize.pow(order.clamp(0, 12) as u32) + 2
}

impl Gcs {
    pub fn ninputs(&self) -> usize {
        self.inputs.len()
    }

    /// A node's classes.
    #[inline]
    pub fn classes(&self, node: usize) -> std::ops::Range<usize> {
        self.class_start[node] as usize..self.class_start[node + 1] as usize
    }

    /// A place's regions.
    #[inline]
    pub fn regions(&self, place: usize) -> std::ops::Range<usize> {
        self.start[place] as usize..self.start[place + 1] as usize
    }

    /// The class of `region` at a node.
    #[inline]
    pub fn class_of(&self, node: usize, region: i32) -> Option<usize> {
        self.classes(node).find(|&c| self.class_region[c] == region)
    }

    /// Reads the atlas `name`; `None` after the message of a file that is none.
    pub fn read(p: &mut Process, name: &[u8]) -> Result<Option<Gcs>, End> {
        let shown = lossy(name);
        let mut fp = match CFile::open_whole(name) {
            Ok(f) => f,
            Err(e) => {
                p.errno = e;
                let text = format!("GCSAread({shown}): could not open file");
                p.error_printf(codes::BAD_FILE, text.as_bytes());
                return Ok(None);
            }
        };
        let mut b = Bytes {
            b: fp.rest(),
            at: 0,
            unsized_matrix: false,
        };
        let magic = b.int();
        if magic.is_some_and(|m| m != MAGIC) {
            let text = format!(
                "GCSAread({shown}): file magic #{:x} != GCSA_MAGIC (ababcdcd)",
                magic.unwrap_or(0)
            );
            p.error_printf(codes::BAD_FILE, text.as_bytes());
            return Ok(None);
        }
        let mut a = Gcs::default();
        let read = magic.ok_or(Stopped::Early).and_then(|_| a.body(&mut b));
        let (at, unsized_matrix) = (b.at, b.unsized_matrix);
        match read {
            Ok(()) => {}
            Err(Stopped::Early) => {
                if unsized_matrix && p.mode().reproduce() {
                    let text = b"MatrixAsciiReadFrom: could not scanf parms";
                    p.error_printf(codes::BAD_PARM, text);
                    p.flush();
                }
                let text = format!("GCSAread({shown}): the file ends early (at byte {at})");
                return Err(refused(p, &FS_1682, codes::BAD_FILE, &text));
            }
            Err(Stopped::Sizes(what)) => {
                let text = format!("GCSAread({shown}): {what}");
                return Err(refused(p, &FS_1683, codes::BAD_FILE, &text));
            }
        }
        // the numbered parts after the priors
        fp.skip(at);
        loop {
            let mut four = [0u8; 4];
            if fp.read_bytes(&mut four).0 < 4 {
                break;
            }
            if i32::from_be_bytes(four) == TABLE {
                p.put_out(b"reading color table from GCSA file....\n");
                let table = p.ctab_read_from_binary(Some(Stream::C(&mut fp)));
                if table.is_none() {
                    let text = format!("GCSAread({shown}): the colour table cannot be read");
                    return Err(refused(p, &FS_1686, codes::BAD_FILE, &text));
                }
                a.table = table.filter(|t| !t.entries.is_empty() && !t.fname.is_empty());
            }
        }
        Ok(Some(a))
    }

    fn body(&mut self, b: &mut Bytes) -> Result<(), Stopped> {
        macro_rules! next {
            ($what:expr) => {
                match $what {
                    Some(v) => v,
                    None => return Err(Stopped::Early),
                }
            };
        }
        let n = next!(b.int());
        self.class_order = next!(b.int());
        self.prior_order = next!(b.int());
        if !(1..=MOST_INPUTS).contains(&n) {
            return Err(Stopped::Sizes(format!("{n} inputs (1 to 10 expected)")));
        }
        for _ in 0..n {
            next!(b.int());
            let length = next!(b.int());
            if !(0..=LONGEST_NAME).contains(&length) {
                return Err(Stopped::Sizes(format!(
                    "an input's name of {length} bytes (1,024 at most)"
                )));
            }
            let name = next!(b.b.get(b.at..b.at + length as usize)).to_vec();
            b.at += length as usize;
            let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            self.inputs.push(Input {
                name: name[..end].to_vec(),
                averages: next!(b.int()),
                flags: next!(b.int()),
            });
        }
        for order in [self.class_order, self.prior_order] {
            if !(0..=7).contains(&order) {
                return Err(Stopped::Sizes(format!(
                    "an icosahedron of order {order} (0 to 7 expected)"
                )));
            }
        }
        self.class_start.push(0);
        for _ in 0..vertices_of(self.class_order) {
            let count = next!(b.int());
            next!(b.int());
            for _ in 0..count {
                self.class_region.push(next!(b.int()));
                self.class_train.push(next!(b.int()));
                for (cols, to) in [(1, &mut self.mean), (n, &mut self.covariance)] {
                    if !next!(b.matrix(n, cols, to)) {
                        return Err(Stopped::Sizes(format!(
                            "a matrix of another size than {n} x {cols}"
                        )));
                    }
                }
            }
            self.class_start.push(self.class_region.len() as u32);
        }
        let places = vertices_of(self.prior_order);
        self.start.push(0);
        self.beside.push(0);
        for _ in 0..places {
            let count = next!(b.int());
            next!(b.int());
            for _ in 0..count {
                self.region.push(next!(b.int()));
                self.prior.push(next!(b.float()));
                for _ in 0..DIRECTIONS {
                    next!(b.int());
                    // (kept as a 16-bit number)
                    let seen = next!(b.int()) as i16;
                    for _ in 0..seen {
                        self.other.push(next!(b.int()));
                        self.share.push(next!(b.float()));
                    }
                    self.beside.push(self.other.len() as u32);
                }
            }
            self.start.push(self.region.len() as u32);
        }
        Ok(())
    }

    /// The covariance of class `c` as a matrix.
    fn matrix(&self, c: usize) -> Matrix {
        let n = self.ninputs();
        let mut m = Matrix::zeros(n as i32, n as i32, MATRIX_REAL);
        for (k, &v) in self.covariance[c * n * n..(c + 1) * n * n]
            .iter()
            .enumerate()
        {
            m.set((k / n) as i32 + 1, (k % n) as i32 + 1, v);
        }
        m
    }

    /// Every covariance the identity (`-novar`).
    pub fn without_variance(&mut self) {
        let n = self.ninputs();
        for (k, v) in self.covariance.iter_mut().enumerate() {
            let k = k % (n * n);
            *v = if k / n == k % n { 1.0 } else { 0.0 };
        }
    }

    /// The covariances made usable (§2, "Covariances made usable").
    pub fn regularize(&mut self, p: &mut Process) -> Result<(), End> {
        let n = self.ninputs();
        let k = (n * (n + 1) / 2 + n) as f64;
        let classes = self.class_region.len();
        let mut determinant: Vec<f32> = Vec::with_capacity(classes);
        for c in 0..classes {
            let m = self.matrix(c);
            determinant.push(p.matrix_determinant(&m));
        }
        // the mean variances of the classes with enough examples
        let enough = |train: i32, det: f32| {
            (f64::from(train) * n as f64 > 2.5 * k) || (train == 0 && det > 1.0)
        };
        let (mut spread, mut count, mut last) = (vec![0f64; n], 0u32, None);
        for c in 0..classes {
            if enough(self.class_train[c], determinant[c]) {
                count += 1;
                last = Some(c);
                for (i, s) in spread.iter_mut().enumerate() {
                    *s += f64::from(self.covariance[c * n * n + i * (n + 1)]);
                }
            }
        }
        let mut bound = 1e-7;
        if count > 0 {
            let mut text = String::from("average std = ");
            let mut product = 1.0;
            for s in &mut spread {
                *s /= f64::from(count);
                product *= *s;
                text.push_str(&f("%2.1f", s.sqrt()));
                text.push(' ');
            }
            bound = product / 100f64.powi(n as i32);
            text.push_str(&format!(
                "  using min determinant for regularization = {}\n",
                f("%2.3f", bound)
            ));
            p.put_out(text.as_bytes());
        }
        let reproduce = p.mode().reproduce();
        if last.is_none() {
            p.note(
                &FS_1684,
                "a surface atlas without a class of enough examples",
            );
        }
        if reproduce && last.is_none() {
            // (its test for an inverse is given no matrix)
            return Err(fatal(
                p,
                codes::BAD_PARM,
                b"MatrixInverse: NULL input matrix!\n",
            ));
        }
        // (FreeSurfer's test looks at one class's covariance for all of them)
        let mut theirs = match last {
            Some(c) => Some(self.has_inverse(p, c)?),
            _ => None,
        };
        let (mut singular, mut ill) = (0, 0);
        for node in 0..self.class_start.len() - 1 {
            for c in self.classes(node) {
                let (det, train) = (f64::from(determinant[c]), f64::from(self.class_train[c]));
                let own = det > 0.0 && self.has_inverse(p, c)?;
                if det > 0.0 && theirs.is_some_and(|t| t != own) {
                    p.note(
                        &FS_1684,
                        "each class's own covariance tested for an inverse",
                    );
                }
                let solid = theirs.filter(|_| reproduce).unwrap_or(own);
                let weak =
                    (train * (n as f64) < 2.0 * k && det < 0.1) || (det < bound && train < 4.0 * k);
                if det <= 0.0 || !solid {
                    singular += 1;
                } else if weak {
                    ill += 1;
                } else {
                    continue;
                }
                if count > 0 {
                    for (i, s) in spread.iter().enumerate() {
                        let v = &mut self.covariance[c * n * n + i * (n + 1)];
                        *v = (f64::from(*v) + s) as f32;
                    }
                }
                let now = {
                    let m = self.matrix(c);
                    f64::from(p.matrix_determinant(&m))
                };
                let inverted = self.has_inverse(p, c)?;
                if last == Some(c) {
                    // (from here on FreeSurfer's test finds this class's new covariance)
                    theirs = Some(inverted);
                }
                if now <= 1e-7 || !inverted {
                    let (region, _) = p.annotation_to_name(self.class_region[c]);
                    let text = format!(
                        "warning: regularization of node ({node}) label {} failed\n",
                        lossy(&region)
                    );
                    p.put_out(text.as_bytes());
                }
            }
        }
        p.put_out(
            format!(
                "{singular} singular and {ill} ill-conditioned covariance matrices regularized\n"
            )
            .as_bytes(),
        );
        Ok(())
    }

    fn has_inverse(&self, p: &mut Process, c: usize) -> Result<bool, End> {
        let inverse = p.matrix_inverse(Some(&self.matrix(c)), None)?;
        Ok(crate::ca::moved::made(inverse).is_some())
    }

    /// Every class's inverse and determinant, as they are from now on.
    pub fn solve(&mut self, p: &mut Process) -> Result<(), End> {
        let n = self.ninputs();
        for c in 0..self.class_region.len() {
            let m = self.matrix(c);
            self.determinant.push(p.matrix_determinant(&m));
            let inverse = p.matrix_inverse(Some(&m), None)?;
            match crate::ca::moved::made(inverse) {
                Some(i) => {
                    for r in 1..=n as i32 {
                        for c in 1..=n as i32 {
                            self.inverse.push(i.at(r, c));
                        }
                    }
                }
                None => self.inverse.extend(std::iter::repeat_n(f32::NAN, n * n)),
            }
        }
        Ok(())
    }
}

/// An atlas that has to be there (`could not read classifier from`).
pub fn must_read(p: &mut Process, name: &[u8]) -> Result<Gcs, End> {
    match Gcs::read(p, name)? {
        Some(a) => Ok(a),
        None => {
            let text = [
                b"mris_ca_label: could not read classifier from ".as_slice(),
                name,
            ]
            .concat();
            Err(fatal(p, codes::NO_FILE, &text))
        }
    }
}
