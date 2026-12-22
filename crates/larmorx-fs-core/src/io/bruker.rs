// SPDX-License-Identifier: Apache-2.0
//! Bruker ParaVision studies (§48 to §54): the parameter lines ([`split_parameter`]), the three
//! parameter files' readers (`d3proc`, `reco`, `acqp`), the geometry from their values, a study
//! read as a volume and its voxels' reader. FS-259 (a long name or value), FS-401 (a value the files
//! do not give), FS-402 (2 bytes read a voxel whatever the type), FS-403 (a short `2dseq`), FS-404
//! (the byte order `reco` names), FS-221 for the names; FS-260 (files FreeSurfer leaves open) shows
//! in nothing a caller sees: every file is closed here.

use larmorx_core::defects::{FS_259, FS_401, FS_402, FS_403, FS_404};

use super::cstream::CFile;
use super::format::cstr;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::mfiles::{CStream, Call};
use crate::mri::{Mri, sizeof, types};
use crate::process::{Process, Stop};
use crate::sse;

/// The readers' line buffer (§48): a longer line is taken in pieces.
const LINE_BUFFER: usize = 512;
/// The readers' buffers for a parameter's name and value (FS-259).
const NAME_BUFFER: usize = 256;
const VALUE_BUFFER: usize = 128;
/// `brukerRead`'s buffers for the study's file names (§54, FS-221).
const STUDY_BUFFER: usize = 1024;

/// Which of the values a study's files give (FS-401): one bit each.
mod given {
    pub const WIDTH: u64 = 1;
    pub const HEIGHT: u64 = 1 << 1;
    pub const DEPTH: u64 = 1 << 2;
    pub const TRANSPOSITION: u64 = 1 << 3;
    pub const TYPE: u64 = 1 << 4;
    pub const DIM: u64 = 1 << 5;
    /// The first of three bits each.
    pub const FOV: u64 = 1 << 6;
    pub const SIZE: u64 = 1 << 9;
    pub const FT_SIZE: u64 = 1 << 12;
    pub const TR: u64 = 1 << 15;
    pub const TE: u64 = 1 << 16;
    pub const TI: u64 = 1 << 17;
    pub const FLIP: u64 = 1 << 18;
    pub const READ: u64 = 1 << 19;
    pub const PHASE: u64 = 1 << 20;
    pub const SLICE: u64 = 1 << 21;
    /// The first of nine bits.
    pub const GRADIENT: u64 = 1 << 22;
    pub const ALL: u64 = (1 << 31) - 1;
}

/// A study's record (FreeSurfer's `BrukerTransform`): what `reco` and `acqp` give for the geometry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrukerTransform {
    pub transposition: i32,
    pub fov: [f64; 3],
    pub size: [i32; 3],
    pub ft_size: [i32; 3],
    pub vox_size: [f64; 3],
    pub offset: [f64; 3],
    pub read_offset: f64,
    pub phase1_offset: f64,
    pub slice_offset: f64,
    pub grad_matrix: [f64; 9],
    /// The voxel type (`$RECO_wordtype`).
    pub kind: i32,
    pub dim: i32,
    /// Whether `$RECO_byte_order` is `bigEndian` (FS-404: FreeSurfer does not read it).
    pub big_endian: bool,
    given: u64,
}

/// `d3proc`'s values (§50).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D3proc {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub kind: i32,
    given: u64,
}

impl D3proc {
    /// The values a caller holds before the read.
    pub fn new(width: i32, height: i32, depth: i32, kind: i32) -> D3proc {
        D3proc {
            width,
            height,
            depth,
            kind,
            given: 0,
        }
    }
}

/// `acqp`'s times (ms) and flip angle (radians) (§52).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AcqpTimes {
    pub tr: f64,
    pub te: f64,
    pub ti: f64,
    pub flip_angle: f64,
}

/// `splitParameterValue(line, name, value)` (§49): the name and the value of a parameter line, the
/// line itself ended at its `=` afterwards; `None` for another line, left as it is.
pub fn split_parameter(line: &mut Vec<u8>) -> Option<(Vec<u8>, Vec<u8>)> {
    let text = cstr(line);
    let mark = text.windows(2).position(|w| w == b"##")? + 2;
    let equals = mark + text[mark..].iter().position(|&c| c == b'=')?;
    let name = text[mark..equals].to_vec();
    let value = text[equals + 1..]
        .iter()
        .take_while(|&&c| c != b'\n')
        .map(|&c| if matches!(c, b'(' | b')') { b' ' } else { c })
        .collect();
    line.truncate(equals);
    Some((name, value))
}

/// A parameter file as the readers take it: its lines, and the line buffer kept between them.
struct Lines {
    fp: CFile,
    /// The buffer's text: the last line read (cut at its `=` when it was a parameter).
    line: Vec<u8>,
}

impl Lines {
    /// The next line into the buffer (`fgets`, 512 bytes); false at the end or a failed read, the
    /// buffer as it was.
    fn next(&mut self, p: &mut Process) -> bool {
        match self.fp.fgets(LINE_BUFFER) {
            Ok(Some(l)) => {
                self.line = l;
                true
            }
            Ok(None) => false,
            Err(e) => {
                p.errno = e;
                false
            }
        }
    }

    /// The buffer's text to its first zero byte.
    fn text(&self) -> &[u8] {
        cstr(&self.line)
    }

    /// The next parameter before `END`: its name and value (FS-259).
    fn parameter(&mut self, p: &mut Process) -> Option<(Vec<u8>, Vec<u8>)> {
        while self.next(p) {
            // the value as FreeSurfer copies it: the rest of the line, its newline included
            let whole = self.text().len();
            let Some((name, value)) = split_parameter(&mut self.line) else {
                continue;
            };
            let copied = whole - self.line.len() - 1;
            if name.len() >= NAME_BUFFER || copied >= VALUE_BUFFER {
                p.note(
                    &FS_259,
                    format!(
                        "a parameter's name of {} bytes and value of {copied} used whole (FreeSurfer's buffers of {NAME_BUFFER} and {VALUE_BUFFER} overflow)",
                        name.len()
                    ),
                );
            }
            return (name != b"END").then_some((name, value));
        }
        None
    }

    /// The value line after a parameter; `None` after the reader's message when the file ends.
    fn value_line(&mut self, p: &mut Process, message: &str) -> Option<Vec<u8>> {
        if self.next(p) {
            return Some(self.text().to_vec());
        }
        p.put_err(message.as_bytes());
        None
    }
}

/// `sscanf(text, "%d")`.
fn integer(p: &mut Process, text: &[u8]) -> Option<i32> {
    Call::new().d(p, &mut CStream::new(text.to_vec()))
}

/// `sscanf(text, "%lf")`.
fn real(p: &mut Process, text: &[u8]) -> Option<f64> {
    Call::new().lf(p, &mut CStream::new(text.to_vec()))
}

/// `sscanf` of several numbers in a row into `into`: how many it read.
fn several<T>(
    p: &mut Process,
    text: &[u8],
    into: &mut [T],
    one: impl Fn(&mut Call, &mut Process, &mut CStream) -> Option<T>,
) -> usize {
    let mut s = CStream::new(text.to_vec());
    let mut call = Call::new();
    for (k, v) in into.iter_mut().enumerate() {
        match one(&mut call, p, &mut s) {
            Some(x) => *v = x,
            None => return k,
        }
    }
    into.len()
}

/// The three numbers of `$RECO_fov`, `$RECO_size` or `$RECO_ft_size` (§51) for the dimension: three,
/// two with the third as the first, or none; the bits of those the line gives.
fn three<T: Copy>(
    p: &mut Process,
    dim: i32,
    text: &[u8],
    into: &mut [T; 3],
    first: u64,
    have: u64,
    one: impl Fn(&mut Call, &mut Process, &mut CStream) -> Option<T>,
) -> u64 {
    let n = match dim {
        3 => 3,
        2 => 2,
        _ => return 0,
    };
    let got = several(p, text, &mut into[..n], one);
    let mut bits = (0..got).fold(0, |b, k| b | first << k);
    if n == 2 {
        into[2] = into[0];
        if (bits | have) & first != 0 {
            bits |= first << 2;
        }
    }
    bits
}

impl Process {
    /// A parameter file opened, or its message (without a newline) and none.
    fn open_parameters(&mut self, what: &str, name: &[u8]) -> Option<Lines> {
        match CFile::open(name, b"r") {
            Ok(fp) => Some(Lines {
                fp,
                line: Vec::new(),
            }),
            Err(e) => {
                self.errno = e;
                self.could_not_open(what, name);
                None
            }
        }
    }

    fn could_not_open(&mut self, what: &str, name: &[u8]) {
        let mut m = format!("ERROR: could not open {what} ").into_bytes();
        m.extend_from_slice(name);
        self.put_err(&m);
    }

    /// A message ending in a value of the file: `<text><value>` and a newline.
    fn with_value(text: &str, value: &[u8], end: &str) -> Vec<u8> {
        let mut m = text.as_bytes().to_vec();
        m.extend_from_slice(value);
        m.extend_from_slice(end.as_bytes());
        m
    }

    /// `readBrukerD3proc(name, ...)` (§50): 1, or 0 after its message.
    pub fn read_bruker_d3proc(&mut self, name: &[u8], d: &mut D3proc) -> i32 {
        let Some(mut lines) = self.open_parameters("d3proc", cstr(name)) else {
            return 0;
        };
        while let Some((name, value)) = lines.parameter(self) {
            let (into, bit) = match name.as_slice() {
                b"$IM_SIX" => (&mut d.width, given::WIDTH),
                b"$IM_SIY" => (&mut d.height, given::HEIGHT),
                b"$IM_SIZ" | b"$IM_SIT" => (&mut d.depth, given::DEPTH),
                b"$DATTYPE" => {
                    d.kind = match value.as_slice() {
                        b"ip_short" => types::SHORT,
                        b"ip_int" => types::INT,
                        v => {
                            let m = Self::with_value(
                                "ERROR: currently only short and int types are supported (Value=",
                                v,
                                ").\n",
                            );
                            self.put_err(&m);
                            return 0;
                        }
                    };
                    continue;
                }
                _ => continue,
            };
            if let Some(v) = integer(self, &value) {
                *into = v;
                d.given |= bit;
            }
        }
        1
    }

    /// `readBrukerReco(name, record)` (§51): 1, or 0 after its message.
    pub fn read_bruker_reco(&mut self, name: &[u8], t: &mut BrukerTransform) -> i32 {
        let Some(mut lines) = self.open_parameters("recoFile", cstr(name)) else {
            return 0;
        };
        let mut dim = 0i32;
        while let Some((name, value)) = lines.parameter(self) {
            match name.as_slice() {
                b"$RECO_transposition" => {
                    let Some(l) =
                        lines.value_line(self, "ERROR: value must follow RECO_transposition")
                    else {
                        return 0;
                    };
                    if let Some(v) = integer(self, &l) {
                        t.transposition = v;
                        t.given |= given::TRANSPOSITION;
                    }
                }
                b"$RECO_fov" | b"$RECO_size" | b"$RECO_ft_size" => {
                    if let Some(v) = integer(self, &value) {
                        dim = v;
                    }
                    let (word, follow) = match name.as_slice() {
                        b"$RECO_fov" => ("fov", "ERROR: value must follow RECO_fov"),
                        b"$RECO_size" => ("size", "ERROR: value must follow RECO_size"),
                        _ => ("ft_size", "ERROR: value must follow RECO_size"),
                    };
                    if word == "fov" {
                        t.dim = dim;
                        t.given |= given::DIM;
                    }
                    if dim != 3 {
                        self.put_err(
                            format!(
                                "INFO: {word} dimension is {dim}. The data is not a 3D volume.\n"
                            )
                            .as_bytes(),
                        );
                    }
                    let Some(l) = lines.value_line(self, follow) else {
                        return 0;
                    };
                    let have = t.given;
                    t.given |= match word {
                        "fov" => three(self, dim, &l, &mut t.fov, given::FOV, have, Call::lf),
                        "size" => three(self, dim, &l, &mut t.size, given::SIZE, have, Call::d),
                        _ => three(self, dim, &l, &mut t.ft_size, given::FT_SIZE, have, Call::d),
                    };
                }
                b"$RECO_wordtype" => {
                    // its first 13 characters
                    t.kind = if value.starts_with(b"_16BIT_SGN_IN") {
                        types::SHORT
                    } else if value.starts_with(b"_32BIT_SGN_IN") {
                        types::INT
                    } else {
                        let m = Self::with_value("INFO: unsupported data type ", &value, "\n");
                        self.put_err(&m);
                        return 0;
                    };
                    t.given |= given::TYPE;
                }
                b"$RECO_mode" => {
                    let m = Self::with_value("INFO: reconstruction mode was ", &value, "\n");
                    self.put_out(&m);
                }
                b"ORIGIN" => {
                    let m = Self::with_value("INFO: software by ", &value, "\n");
                    self.put_out(&m);
                }
                b"$RECO_byte_order" => {
                    t.big_endian = value.trim_ascii() == b"bigEndian";
                }
                _ => {}
            }
        }
        for k in 0..3 {
            let vox = sse::div64(sse::mul64(t.fov[k], 10.0), f64::from(t.size[k]));
            let last = f64::from(t.ft_size[k].wrapping_sub(1));
            t.vox_size[k] = vox;
            t.offset[k] = sse::div64(sse::mul64(-vox, last), 2.0);
        }
        1
    }

    /// `readBrukerAcqp(name, ...)` (§52): 1, or 0 after its message.
    pub fn read_bruker_acqp(
        &mut self,
        name: &[u8],
        times: &mut AcqpTimes,
        t: &mut BrukerTransform,
    ) -> i32 {
        let Some(mut lines) = self.open_parameters("acqpFile", cstr(name)) else {
            return 0;
        };
        let mut dim = 0i32;
        while let Some((name, value)) = lines.parameter(self) {
            let (into, bit) = match name.as_slice() {
                b"OWNER" => {
                    for _ in 0..2 {
                        if !lines.next(self) {
                            self.put_err(b"warning, no lines read by fgets\n");
                        }
                        let m = Self::with_value("INFO: ", lines.text(), "");
                        self.put_out(&m);
                    }
                    continue;
                }
                b"$ACQ_dim" => {
                    if let Some(v) = integer(self, &value) {
                        dim = v;
                    }
                    if dim != 3 {
                        self.put_out(
                            format!(
                                "INFO: acqp tells the dimension is not 3 but {dim}\nINFO: usually the volume has multiple 2d slices\nINFO: direction cosine info is meaningless.\n"
                            )
                            .as_bytes(),
                        );
                    }
                    continue;
                }
                b"$ACQ_flip_angle" => {
                    if let Some(v) = real(self, &value) {
                        times.flip_angle = v;
                        t.given |= given::FLIP;
                    }
                    times.flip_angle =
                        sse::div64(sse::mul64(times.flip_angle, std::f64::consts::PI), 180.0);
                    continue;
                }
                b"$ACQ_grad_matrix" => {
                    let Some(l) =
                        lines.value_line(self, "ERROR: float value must follow ACQ_slice_offset")
                    else {
                        return 0;
                    };
                    let mut s = CStream::new(l);
                    let mut call = Call::new();
                    let mut whole = true;
                    for (k, g) in t.grad_matrix.iter_mut().enumerate() {
                        let Some(v) = call.lf(self, &mut s) else {
                            whole = false;
                            break;
                        };
                        *g = v;
                        t.given |= given::GRADIENT << k;
                    }
                    if whole {
                        // the format's last blank
                        call.ws(self, &mut s);
                    }
                    continue;
                }
                b"$ACQ_repetition_time" => (&mut times.tr, given::TR),
                b"$ACQ_echo_time" => (&mut times.te, given::TE),
                b"$ACQ_inversion_time" => (&mut times.ti, given::TI),
                b"$ACQ_read_offset" => (&mut t.read_offset, given::READ),
                b"$ACQ_phase1_offset" => (&mut t.phase1_offset, given::PHASE),
                b"$ACQ_slice_offset" => (&mut t.slice_offset, given::SLICE),
                _ => continue,
            };
            let follow = format!(
                "ERROR: float value must follow {}",
                String::from_utf8_lossy(&name[1..])
            );
            let Some(l) = lines.value_line(self, &follow) else {
                return 0;
            };
            if let Some(v) = real(self, &l) {
                *into = v;
                t.given |= bit;
            }
        }
        1
    }

    fn times4(&mut self, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
        Ok(match self.matrix_multiply(Some(a), Some(b), None)? {
            Returned::New(m) => m,
            _ => Matrix::zeros(a.rows, b.cols, MATRIX_REAL),
        })
    }

    /// `buildVoxToRASTransform(volume, record)` (§53): the volume's centre, direction cosines, voxel
    /// sizes and RAS flag; nothing else of it (its cached matrices included). 1.
    pub fn bruker_vox_to_ras(&mut self, m: &mut Mri, t: &BrukerTransform) -> Result<i32, Stop> {
        // a 4 x 4 matrix of the identity with entries given in double, each rounded to float
        let with = |entries: &[(i32, i32, f64)]| {
            let mut a = Matrix::zeros(4, 4, MATRIX_REAL);
            for k in 1..=4 {
                a.set(k, k, 1.0);
            }
            for &(r, c, v) in entries {
                a.set(r, c, sse::narrow(v));
            }
            a
        };
        let swap = t.transposition != 0;
        let transposition = if swap {
            with(&[(1, 1, 0.0), (1, 2, 1.0), (2, 1, 1.0), (2, 2, 0.0)])
        } else {
            with(&[])
        };
        let (v, o) = (t.vox_size, t.offset);
        let voxel = with(&[
            (1, 1, v[0]),
            (2, 2, v[1]),
            (3, 3, v[2]),
            (1, 4, o[0]),
            (2, 4, o[1]),
            (3, 4, o[2]),
        ]);
        let flip = with(&[(1, 1, -1.0), (2, 2, -1.0)]);
        let shift = with(&[
            (1, 4, t.read_offset),
            (2, 4, t.phase1_offset),
            (3, 4, t.slice_offset),
        ]);
        let g = &t.grad_matrix;
        let rotation = with(&[
            (1, 1, g[0]),
            (1, 2, g[3]),
            (1, 3, g[6]),
            (2, 1, g[1]),
            (2, 2, g[4]),
            (2, 3, g[7]),
            (3, 1, g[2]),
            (3, 2, g[5]),
            (3, 3, g[8]),
        ]);
        let mut whole = self.times4(&voxel, &transposition)?;
        for a in [&flip, &shift, &rotation] {
            whole = self.times4(a, &whole)?;
        }
        let mut middle = Matrix::zeros(4, 1, MATRIX_REAL);
        for (k, e) in (1..).zip([m.geom.width, m.geom.height, m.geom.depth]) {
            middle.set(k, 1, sse::narrow(f64::from(e) / 2.0));
        }
        middle.set(4, 1, 1.0);
        let centre = self.times4(&whole, &middle)?;
        let mut inverse = v.map(|x| sse::div64(1.0, x));
        if swap {
            inverse.swap(0, 1);
        }
        let sizes = with(&[(1, 1, inverse[0]), (2, 2, inverse[1]), (3, 3, inverse[2])]);
        let cosines = self.times4(&sizes, &whole)?;
        let column = |a: &Matrix, c: i32| [a.at(1, c), a.at(2, c), a.at(3, c)];
        let geom = &mut m.geom;
        geom.c = column(&centre, 1);
        (geom.x, geom.y, geom.z) = if t.dim == 3 {
            (
                column(&cosines, 1),
                column(&cosines, 2),
                column(&cosines, 3),
            )
        } else {
            ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0])
        };
        let mut vox = v.map(sse::narrow);
        if t.transposition == 1 {
            vox.swap(0, 1);
        }
        [geom.xsize, geom.ysize, geom.zsize] = vox;
        geom.ras_good_flag = 1;
        Ok(1)
    }

    /// `readBrukerVolume(volume, name)` (§54): 1, or 0 after its message; a file that ends before
    /// the voxels releases the volume (`None`). FS-402.
    pub fn read_bruker_volume(&mut self, m: &mut Option<Mri>, name: &[u8]) -> i32 {
        self.bruker_voxels(m, name, false)
    }

    /// [`Process::read_bruker_volume`] with the byte order the study names (FS-404).
    fn bruker_voxels(&mut self, volume: &mut Option<Mri>, name: &[u8], big: bool) -> i32 {
        let name = cstr(name);
        let Some(m) = volume.as_mut() else {
            self.put_err(b"ERROR: readBrukerMethod() must be called before readBrukerVolume");
            return 0;
        };
        m.geom.fname = name.to_vec();
        let mut fp = match CFile::open(name, b"r") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                self.could_not_open("dataFile", name);
                return 0;
            }
        };
        if !matches!(
            m.kind,
            types::UCHAR | types::SHORT | types::FLOAT | types::INT | types::LONG
        ) {
            self.put_err(b"INFO: unknown size.  bail out\n");
            return 0;
        }
        let reproduce = self.mode().reproduce();
        let size = sizeof(m.kind) as usize;
        if size != 2 {
            self.note(
                &FS_402,
                if reproduce {
                    format!("2 bytes a voxel read into a volume of {size} bytes a voxel")
                } else {
                    format!("{size} bytes a voxel read, the volume's type (FreeSurfer reads 2)")
                },
            );
        }
        let row = m.geom.width.max(0) as usize;
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        let short = |p: &mut Process, got: (usize, Option<i32>), want: usize| {
            if let Some(e) = got.1 {
                p.errno = e;
            }
            got.0 < want
        };
        let ends = if size == 2 || !reproduce {
            // the rows follow one another in the file as in memory
            let want = voxels.len();
            short(self, fp.read_bytes(voxels), want)
        } else if row == 0 {
            false
        } else {
            let mut line = vec![0u8; 2 * row];
            let mut ends = false;
            for at in (0..voxels.len()).step_by(row * size) {
                if short(self, fp.read_bytes(&mut line), 2 * row) {
                    ends = true;
                    break;
                }
                // a row of bytes overlaps the next one, and the last ends past the volume
                let n = line.len().min(voxels.len() - at);
                voxels[at..at + n].copy_from_slice(&line[..n]);
            }
            ends
        };
        if ends {
            *volume = None;
            return 0;
        }
        if big {
            self.note(
                &FS_404,
                if reproduce {
                    "the voxels are bigEndian (RECO_byte_order), read in the machine's byte order"
                } else {
                    "the voxels are bigEndian (RECO_byte_order): their bytes swapped (FreeSurfer reads them in the machine's order)"
                },
            );
            if !reproduce && size > 1 {
                for v in voxels.chunks_exact_mut(size) {
                    v.reverse();
                }
            }
        }
        1
    }

    /// `brukerRead(name, read_volume)` (§54): the study as a volume (its voxels zeros without
    /// `read_volume`), or none after its message.
    pub fn bruker_read(&mut self, name: &[u8], read_volume: bool) -> Result<Option<Mri>, Stop> {
        let (found, [_, acqp, voxels, d3proc, reco]) =
            self.check_bruker_files_in(name, true, STUDY_BUFFER);
        if found == 0 {
            return Ok(None);
        }
        let mut t = BrukerTransform::default();
        let mut d = D3proc::default();
        let mut times = AcqpTimes::default();
        if self.read_bruker_reco(&reco, &mut t) == 0
            || self.read_bruker_d3proc(&d3proc, &mut d) == 0
            || self.read_bruker_acqp(&acqp, &mut times, &mut t) == 0
        {
            return Ok(None);
        }
        if (t.given | d.given) & given::ALL != given::ALL {
            self.note(
                &FS_401,
                "a value the study's files do not give taken as 0 (FreeSurfer's is memory contents)",
            );
        }
        let mut m = self.mri_alloc_sequence(d.width, d.height, d.depth, t.kind, 1)?;
        m.tr = sse::narrow(times.tr);
        m.te = sse::narrow(times.te);
        m.ti = sse::narrow(times.ti);
        m.flip_angle = times.flip_angle;
        self.bruker_vox_to_ras(&mut m, &t)?;
        let mut volume = Some(m);
        if read_volume && self.bruker_voxels(&mut volume, &voxels, t.big_endian) == 0 {
            if volume.is_none() {
                self.note(
                    &FS_403,
                    "the study's 2dseq is shorter than its volume: no volume (FreeSurfer crashes)",
                );
            }
            return Ok(None);
        }
        Ok(volume)
    }
}
