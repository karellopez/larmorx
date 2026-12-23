// SPDX-License-Identifier: Apache-2.0
//! ANALYZE 7.5 volumes read (§101, `analyzeRead`): a pair `<stem>.hdr` and `<stem>.img`, SPM's
//! `<stem>.mat` beside it with the voxel-to-RAS matrix, or a series of pairs, one a frame. FS-457,
//! FS-645 to FS-652 and FS-656. The header's own form is [`Header`], shared with the writers
//! ([`super::analyzewrite`]).

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{
    FS_457, FS_645, FS_646, FS_647, FS_648, FS_649, FS_650, FS_651, FS_652, FS_656,
};

use super::cstream::CFile;
use super::format::{cstr, ftype};
use super::mgh::{reverse, turned};
use super::niiread::narrowed;
use super::pargz::Convert;
use super::znz::ZnzFile;
use crate::clib::{printf::sprintf_f64, strerror};
use crate::files::path_of;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse::{div32, mul32, mul64, narrow, widen};

/// The bytes of a header.
pub(super) const HEADER_BYTES: usize = 348;
/// FreeSurfer's buffers for the names it reads (FS-646).
const READ_BUFFER: usize = 1000;
const EINVAL: i32 = 22;

/// The fields' places.
pub(super) mod at {
    pub const DATA_TYPE: usize = 4;
    pub const DB_NAME: usize = 14;
    pub const EXTENTS: usize = 32;
    pub const SESSION_ERROR: usize = 36;
    pub const REGULAR: usize = 38;
    pub const HKEY_UN0: usize = 39;
    pub const DIM: usize = 40;
    pub const VOX_UNITS: usize = 56;
    pub const CAL_UNITS: usize = 60;
    pub const DATATYPE: usize = 70;
    pub const BITPIX: usize = 72;
    pub const PIXDIM: usize = 76;
    pub const VOX_OFFSET: usize = 108;
    pub const ROI_SCALE: usize = 112;
    pub const GLMAX: usize = 140;
    pub const GLMIN: usize = 144;
    pub const ORIENT: usize = 252;
    pub const ORIGINATOR: usize = 253;
}

/// The runs of numbers of a header: the place, the size and the count.
const NUMBERS: [(usize, usize, usize); 8] = [
    (0, 4, 1),
    (at::EXTENTS, 4, 1),
    (at::SESSION_ERROR, 2, 1),
    (at::DIM, 2, 8),
    (68, 2, 4),
    (at::PIXDIM, 4, 18),
    (at::ORIGINATOR, 2, 5),
    (316, 4, 8),
];

/// A header's 348 bytes, its numbers little-endian.
#[derive(Clone)]
pub(super) struct Header(pub [u8; HEADER_BYTES]);

impl Default for Header {
    fn default() -> Header {
        Header([0; HEADER_BYTES])
    }
}

impl Header {
    fn bytes<const N: usize>(&self, at: usize) -> [u8; N] {
        let mut b = [0; N];
        b.copy_from_slice(&self.0[at..at + N]);
        b
    }

    pub(super) fn short(&self, at: usize) -> i16 {
        i16::from_le_bytes(self.bytes(at))
    }

    pub(super) fn int(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.bytes(at))
    }

    pub(super) fn float(&self, at: usize) -> f32 {
        f32::from_bits(u32::from_le_bytes(self.bytes(at)))
    }

    pub(super) fn dim(&self, i: usize) -> i32 {
        i32::from(self.short(at::DIM + 2 * i))
    }

    fn pixdim(&self, i: usize) -> f32 {
        self.float(at::PIXDIM + 4 * i)
    }

    pub(super) fn put(&mut self, at: usize, b: &[u8]) {
        self.0[at..at + b.len()].copy_from_slice(b);
    }

    /// The numbers' bytes reversed.
    fn swap(&mut self) {
        for (from, size, count) in NUMBERS {
            for w in self.0[from..from + size * count].chunks_exact_mut(size) {
                w.reverse();
            }
        }
    }

    /// FreeSurfer's swap of the fields only its printout shows (FS-652), from the file's bytes: the
    /// low half of `extents` as a number of its own, `dim[5]` to `dim[7]` as they are.
    fn freesurfers_swap(&mut self, file: &Header) {
        let low = i16::from_be_bytes(file.bytes(at::EXTENTS));
        self.put(at::EXTENTS, &i32::from(low).to_le_bytes());
        let last = file.bytes::<6>(at::DIM + 10);
        self.put(at::DIM + 10, &last);
    }

    /// The bytes from a field to the next NUL.
    fn text(&self, at: usize) -> &[u8] {
        cstr(&self.0[at..])
    }
}

/// The files of one name.
struct Files {
    /// The header, the matrix and the first voxels.
    hdr: Vec<u8>,
    mat: Vec<u8>,
    img: Vec<u8>,
    /// How many files of voxels there are.
    count: i32,
    /// A series: the name before the number, its padding and the first number.
    series: Option<(usize, i32)>,
}

/// A series' file `<stem><n>.<ext>`.
pub(super) fn numbered(stem: &[u8], n: i32, pad: usize, ext: &str) -> Vec<u8> {
    let mut b = stem.to_vec();
    b.extend_from_slice(format!("{n:0pad$}.{ext}").as_bytes());
    b
}

/// The columns of the voxel-to-RAS matrix of an orientation code (§101 step 2): the row of each
/// axis and whether it is turned round, and the row whose offset each axis gives.
fn orientation(code: i32) -> [(usize, bool); 3] {
    match code {
        1 => [(1, true), (3, false), (2, false)],
        2 => [(2, false), (3, false), (1, true)],
        3 => [(1, true), (2, true), (3, false)],
        4 => [(1, true), (3, true), (2, false)],
        5 => [(2, false), (3, true), (1, true)],
        _ => [(1, true), (2, false), (3, false)],
    }
}

/// Mayo's name of an orientation code.
pub(super) fn orientation_name(code: i32) -> &'static str {
    match code {
        0 => "transverse unflipped",
        1 => "coronal unflipped",
        2 => "sagittal unflipped",
        3 => "transverse flipped",
        4 => "coronal flipped",
        _ => "sagittal flipped",
    }
}

/// A float as FreeSurfer's cast gives an int (x86-64's `cvttss2si`), and by default: the nearest
/// limit, 0 for a NaN. The second is whether the two differ.
pub(super) fn to_int(v: f32, reproduce: bool) -> (i32, bool) {
    let inside = (-2_147_483_648.0..2_147_483_648.0).contains(&v);
    if inside {
        (v as i32, false)
    } else if reproduce {
        (i32::MIN, v as i32 != i32::MIN)
    } else {
        (v as i32, v as i32 != i32::MIN)
    }
}

/// The voxels' types: the volume's and the bytes of one number in the file.
fn data_type(code: i32) -> Option<(i32, usize)> {
    Some(match code {
        2 => (types::UCHAR, 1),
        4 => (types::SHORT, 2),
        512 => (types::USHRT, 2),
        8 | 768 => (types::INT, 4),
        16 => (types::FLOAT, 4),
        64 => (types::FLOAT, 8),
        _ => return None,
    })
}

impl Process {
    /// `N_Zero_Pad_Input` (§101): the padding of an ANALYZE series' numbers when it is read; below 0
    /// (as at the start) a name is one pair.
    pub fn set_zero_pad_input(&mut self, pad: i32) {
        self.io.zero_pad_input = pad;
    }

    /// `N_Zero_Pad_Output` (§102): the padding of a written ANALYZE series' numbers; below 0 (as at
    /// the start) the first series written sets it to 3.
    pub fn set_zero_pad_output(&mut self, pad: i32) {
        self.io.zero_pad_output = pad;
    }

    /// `N_Zero_Pad_Output` as it is now.
    pub fn zero_pad_output(&self) -> i32 {
        self.io.zero_pad_output
    }

    /// The C library's overflow check ends the program (FS-646): `reproduce` only.
    pub(super) fn overflow_stop(&mut self) -> Stop {
        self.note(
            &FS_646,
            "an ANALYZE name longer than FreeSurfer's buffer ends the program (status 134), as in FreeSurfer",
        );
        self.put_err(b"*** buffer overflow detected ***: terminated\n");
        self.flush();
        Stop::Exit(134)
    }

    pub(super) fn note_long_analyze(&mut self) {
        self.note(
            &FS_646,
            "an ANALYZE name longer than FreeSurfer's buffer used whole (FreeSurfer ends the program)",
        );
    }

    /// The first frame's number (§101, FS-645).
    fn spm_start_frame(&mut self) -> i32 {
        let Some(v) = self.env.get("SPM_START_FRAME") else {
            return 1;
        };
        let n = sscanf_i32(v);
        if n.is_none() {
            self.note(
                &FS_645,
                "SPM_START_FRAME is not a number: the first frame is 1 (FreeSurfer uses memory it never wrote)",
            );
        }
        let n = n.unwrap_or(1);
        self.put_out(format!("Using env var SPM_START_FRAME = {n}\n").as_bytes());
        n
    }

    /// The files of a name, or none after the message.
    fn analyze_files(&mut self, name: &[u8]) -> Result<Option<Files>, Stop> {
        let pad = self.io.zero_pad_input;
        let long = |p: &mut Process, n: usize| {
            if n < READ_BUFFER {
                return Ok(());
            }
            if p.mode().reproduce() {
                return Err(p.overflow_stop());
            }
            p.note_long_analyze();
            Ok(())
        };
        // asked for the names, then for a series' count
        let first = self.spm_start_frame();
        let own = name.strip_suffix(b".img");
        if own.is_some() && pad >= 0 {
            self.put_out(b"ERROR: CountAnalyzeFiles: file with .img extension specified        with zero pad variable.\n");
            return Ok(None);
        }
        let stem = own.unwrap_or(name);
        let mut files = if pad < 0 {
            long(self, stem.len() + 4)?;
            Files {
                hdr: [stem, b".hdr"].concat(),
                mat: [stem, b".mat"].concat(),
                img: [stem, b".img"].concat(),
                count: 0,
                series: None,
            }
        } else {
            long(self, stem.len() + 2 + pad.to_string().len() + 5)?;
            let pad = pad as usize;
            let img = numbered(stem, first, pad, "img");
            long(self, img.len())?;
            Files {
                hdr: numbered(stem, first, pad, "hdr"),
                mat: numbered(stem, first, pad, "mat"),
                img,
                count: 0,
                series: Some((pad, first)),
            }
        };
        match files.series {
            None => files.count = i32::from(self.opens(&files.img)),
            Some((pad, _)) => {
                let mut n = self.spm_start_frame();
                while self.opens(&numbered(stem, n, pad, "img")) {
                    files.count += 1;
                    n = n.wrapping_add(1);
                }
            }
        }
        if files.count == 0 {
            let mut b = b"ERROR: analyzeRead(): cannot find any files for ".to_vec();
            b.extend_from_slice(name);
            b.push(b'\n');
            self.put_out(&b);
            return Ok(None);
        }
        Ok(Some(files))
    }

    /// niftilib's `is_nifti_file` of a `.hdr` name (§101): 1 a single NIfTI-1 file, 2 a pair, 0 an
    /// ANALYZE header, -1 anything else.
    fn nifti_code(&mut self, hdr: &[u8]) -> i32 {
        let stem = hdr.strip_suffix(b".hdr").unwrap_or(hdr);
        let mut found = None;
        for (ext, z) in [
            (&b".hdr"[..], false),
            (b".nii", false),
            (b".nii.gz", true),
            (b".hdr.gz", true),
        ] {
            match ZnzFile::open(&[stem, ext].concat(), b"rb", z) {
                Ok(f) => {
                    found = Some(f);
                    break;
                }
                Err(e) => self.errno = e,
            }
        }
        let Some(mut f) = found else {
            let mut b = b"** no header file found for '".to_vec();
            b.extend_from_slice(hdr);
            b.extend_from_slice(b"'\n");
            self.put_err(&b);
            return -1;
        };
        let mut h = Header::default();
        let (_, got, e) = f.read_copied(&mut h.0, 1, HEADER_BYTES);
        if let Some(e) = e {
            self.errno = e;
        }
        if got < HEADER_BYTES {
            return -1;
        }
        match h.0[344..348] {
            [b'n', kind @ (b'i' | b'+'), b'1'..=b'9', 0] => {
                if kind == b'+' {
                    1
                } else {
                    2
                }
            }
            _ if h.int(0) == 348 || h.int(0).swap_bytes() == 348 => 0,
            _ => -1,
        }
    }

    /// The header of a name, and whether its bytes are reversed; or none after the message.
    fn analyze_header(&mut self, name: &[u8]) -> Option<(Header, Header, bool)> {
        let mut fp = match CFile::open(name, b"r") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut b = b"ERROR: ReadAnalyzeHeader(): cannot open ".to_vec();
                b.extend_from_slice(name);
                b.push(b'\n');
                self.put_out(&b);
                return None;
            }
        };
        let mut file = Header::default();
        let (got, e) = fp.read_bytes(&mut file.0);
        if let Some(e) = e {
            self.errno = e;
        }
        if got < HEADER_BYTES {
            self.error_printf(codes::BAD_FILE, b"ReadAnalyzeHeader(): could not read file");
        }
        let mut h = file.clone();
        let swapped = h.int(0) != 348;
        if swapped {
            h.swap();
        }
        Some((h, file, swapped))
    }

    /// The header's fields on standard output, one a line (`Gdiag_no` above 0).
    pub(super) fn analyze_print(&mut self, h: &Header) {
        fn text(b: &mut Vec<u8>, label: &str, t: &[u8]) {
            b.extend_from_slice(label.as_bytes());
            b.extend_from_slice(t);
            b.push(b'\n');
        }
        fn number(b: &mut Vec<u8>, label: &str, v: i32) {
            text(b, label, v.to_string().as_bytes());
        }
        let mut b = b"Header Key\n".to_vec();
        number(&mut b, "  sizeof_hdr    ", h.int(0));
        text(&mut b, "  data_type     ", h.text(at::DATA_TYPE));
        text(&mut b, "  db_name       ", h.text(at::DB_NAME));
        number(&mut b, "  extents       ", h.int(at::EXTENTS));
        let e = i32::from(h.short(at::SESSION_ERROR));
        number(&mut b, "  session_error ", e);
        text(&mut b, "  regular       ", &h.0[at::REGULAR..][..1]);
        text(&mut b, "  hkey_un0      ", &h.0[at::HKEY_UN0..][..1]);
        b.extend_from_slice(b"Image Dimension \n  dim ");
        for i in 0..8 {
            b.extend_from_slice(format!("{} ", h.dim(i)).as_bytes());
        }
        b.extend_from_slice(b"\n  pixdim ");
        for i in 0..8 {
            b.extend_from_slice(&sprintf_f64(b"%f", widen(h.pixdim(i))));
            b.push(b' ');
        }
        b.push(b'\n');
        text(&mut b, "  vox_units     ", h.text(at::VOX_UNITS));
        text(&mut b, "  cal_units     ", h.text(at::CAL_UNITS));
        let t = i32::from(h.short(at::DATATYPE));
        number(&mut b, "  datatype      ", t);
        number(&mut b, "  bitpix        ", i32::from(h.short(at::BITPIX)));
        for (label, at) in [
            ("  glmax         ", at::GLMAX),
            ("  glmin         ", at::GLMIN),
        ] {
            let v = sprintf_f64(b"%g", widen(h.int(at) as f32));
            text(&mut b, label, &v);
        }
        let o = i32::from(h.0[at::ORIENT] as i8);
        number(&mut b, "  orient        ", o);
        self.put_out(&b);
    }

    /// `analyzeRead(name, read_volume)` (§101).
    pub fn analyze_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let Some(files) = self.analyze_files(name)? else {
            return Ok(None);
        };
        let code = self.nifti_code(&files.hdr);
        if self.gdiag != 0 {
            self.put_out(format!("nifticode = {code}\n").as_bytes());
        }
        if files.count == 1 && code == 2 {
            return self.nifti1_read(&files.hdr, volume);
        }
        let Some((h, file, swapped)) = self.analyze_header(&files.hdr) else {
            return Ok(None);
        };
        let dt = i32::from(h.short(at::DATATYPE));
        let Some((mut kind, mut bytes)) = data_type(dt) else {
            self.note(
                &FS_647,
                "the refused data type printed (FreeSurfer reads it after releasing its memory)",
            );
            self.errno = 0;
            self.error_printf(
                codes::UNSUPPORTED,
                format!("ReadAnalyzeHeader: unsupported data type {dt}").as_bytes(),
            );
            return Ok(None);
        };
        if dt == 512 {
            self.put_err(b"INFO: This is an unsigned short.\n");
        }
        if kind == types::FLOAT && self.env.is_set("ATROPHY_SIMULATOR") {
            self.put_out(b"adjusting analyze type to uchar to correct simulator bug\n");
            (kind, bytes) = (types::UCHAR, 1);
        }
        if self.gdiag_no > 0 {
            let mut shown = h.clone();
            if swapped {
                let mut own = h.clone();
                own.freesurfers_swap(&file);
                if own.0 != h.0 {
                    if self.mode().reproduce() {
                        self.note(
                            &FS_652,
                            "the extents and the last dimensions of a swapped header printed as FreeSurfer swaps them",
                        );
                        shown = own;
                    } else {
                        self.note(
                            &FS_652,
                            "the extents and the last dimensions of a swapped header printed swapped (FreeSurfer: half swapped, or not)",
                        );
                    }
                }
            }
            self.analyze_print(&shown);
        }
        let [w, ht, d, nframes] = self.analyze_extents(&h, &files, bytes);
        let mut m = if volume {
            self.mri_alloc_sequence(w, ht, d, kind, nframes)?
        } else {
            self.mri_alloc_header(w, ht, d, kind, nframes)?
        };
        let size = [1, 2, 3].map(|i| f32::from_bits(h.pixdim(i).to_bits() & 0x7fff_ffff));
        let g = &mut m.geom;
        (g.xsize, g.ysize, g.zsize) = (size[0], size[1], size[2]);
        m.tr = mul32(1000.0, h.pixdim(4));
        let Some((t, good)) = self.analyze_matrix(&h, &files, code, [w, ht, d], size)? else {
            return Ok(None);
        };
        let g = &mut m.geom;
        g.ras_good_flag = good;
        let axis = |c: i32, s: f32| [1, 2, 3].map(|r| div32(t.at(r, c), s));
        (g.x, g.y, g.z) = (axis(1, size[0]), axis(2, size[1]), axis(3, size[2]));
        let mut half = Matrix::zeros(4, 1, MATRIX_REAL);
        for (r, n) in [w, ht, d].into_iter().enumerate() {
            half.set(r as i32 + 1, 1, narrow(f64::from(n) * 0.5));
        }
        half.set(4, 1, 1.0);
        if let Returned::New(c) = self.matrix_multiply(Some(&t), Some(&half), None)? {
            m.geom.c = [1, 2, 3].map(|r| c.at(r, 1));
        }
        if !volume {
            return Ok(Some(m));
        }
        let stem = name.strip_suffix(b".img").unwrap_or(name);
        if !self.analyze_voxels(&mut m, &h, stem, &files, bytes, swapped)? {
            return Ok(None);
        }
        if dt == 768 && kind == types::INT {
            let v = m.voxels.as_deref().unwrap_or_default();
            if v.as_chunks::<4>().0.iter().any(|v| v[3] & 0x80 != 0) {
                self.note(
                    &FS_457,
                    "unsigned 32-bit values above 2,147,483,647 are negative in the int volume (kept)",
                );
            }
        }
        let m = self.analyze_scale(m, h.float(at::ROI_SCALE))?;
        if self.gdiag_no > 0 {
            let (mut lo, mut hi) = (0.0, 0.0);
            self.mri_limits(&m, &mut lo, &mut hi)?;
            let g = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%g", widen(v))).into_owned();
            let line = format!("INFO: analyzeRead(): min = {}, max = {}\n", g(lo), g(hi));
            self.put_out(line.as_bytes());
        }
        Ok(Some(m))
    }

    /// The columns, rows, slices and frames.
    fn analyze_extents(&mut self, h: &Header, files: &Files, bytes: usize) -> [i32; 4] {
        let (mut w, mut ht, d) = (h.dim(1), h.dim(2), h.dim(3));
        let nframes = match (files.count, h.dim(4)) {
            (1, 0) => 1,
            (1, n) => n,
            (n, _) => n,
        };
        if w == 1 || ht == 1 {
            let length = std::fs::symlink_metadata(path_of(&files.img)).map_or(0, |m| m.len());
            let product = [ht, d, nframes, bytes as i32]
                .into_iter()
                .fold(w, i32::wrapping_mul);
            if length as i64 != i64::from(product) {
                let n = (length / bytes as u64) as i32;
                if w == 1 {
                    ht = n;
                } else {
                    w = n;
                }
                let mut b = b"INFO: ".to_vec();
                b.extend_from_slice(&files.img);
                b.extend_from_slice(format!(" really has {n} rows/cols\n").as_bytes());
                self.put_out(&b);
            }
        }
        [w, ht, d, nframes]
    }

    /// The voxel-to-RAS matrix (§101) and the RAS flag, or none after the error.
    fn analyze_matrix(
        &mut self,
        h: &Header,
        files: &Files,
        code: i32,
        extent: [i32; 3],
        size: [f32; 3],
    ) -> Result<Option<(Matrix, i32)>, Stop> {
        if code == 2 {
            // a series of NIfTI-1 pairs
            let Some(first) = self.mri_read_header(&files.img, ftype::NIFTI1)? else {
                if self.mode().reproduce() {
                    self.note(
                        &FS_651,
                        "a series whose first pair does not read ends the program (status 139), as in FreeSurfer",
                    );
                    self.flush();
                    return Err(Stop::Exit(139));
                }
                self.note(
                    &FS_651,
                    "a series whose first pair does not read gives no volume (FreeSurfer crashes)",
                );
                return Ok(None);
            };
            let t = self.vox2ras_scanner(&first.geom, 0, false)?;
            return Ok(Some((t, first.geom.ras_good_flag)));
        }
        // a missing file leaves `errno` (observed)
        if CFile::open(&files.mat, b"r").is_ok() {
            if let Some(m) = self.matlab_read(&files.mat)? {
                return self.analyze_mat(&m, &files.mat);
            }
            let mut b = b"WARNING: analyzeRead(): matfile ".to_vec();
            b.extend_from_slice(&files.mat);
            b.extend_from_slice(b" exists but could not read ... \n  may not be matlab4 mat file ... proceeding without it.\n");
            self.put_out(&b);
        }
        Ok(Some(self.analyze_orientation(h, files, extent, size)?))
    }

    /// A `.mat` file's matrix with columns, rows and slices counted from 0 (FS-650).
    fn analyze_mat(&mut self, m: &Matrix, name: &[u8]) -> Result<Option<(Matrix, i32)>, Stop> {
        let good = m.cols == 4 && m.rows >= 3;
        if good || self.mode().reproduce() {
            let shift = match self.crs1_to_crs0(None) {
                Returned::New(q) => q,
                _ => return Ok(None),
            };
            let t = self.matrix_multiply(Some(m), Some(&shift), None)?;
            if let Returned::New(t) = t
                && good
            {
                return Ok(Some((t, 1)));
            }
            self.note(
                &FS_650,
                "a .mat file's matrix of another shape ends the program (status 139), as in FreeSurfer",
            );
            self.flush();
            return Err(Stop::Exit(139));
        }
        self.note(
            &FS_650,
            "a .mat file's matrix that is not a voxel-to-RAS matrix refused (FreeSurfer crashes)",
        );
        self.errno = 0;
        let mut b = b"analyzeRead(): ".to_vec();
        b.extend_from_slice(name);
        let shape = format!(
            " holds a {} x {} matrix, not a voxel-to-RAS matrix (4 columns, at least 3 rows)",
            m.rows, m.cols
        );
        b.extend_from_slice(shape.as_bytes());
        self.error_printf(codes::BAD_FILE, &b);
        Ok(None)
    }

    /// The matrix of the header's orientation code (FS-648).
    fn analyze_orientation(
        &mut self,
        h: &Header,
        files: &Files,
        extent: [i32; 3],
        size: [f32; 3],
    ) -> Result<(Matrix, i32), Stop> {
        let code = i32::from(h.0[at::ORIENT] as i8);
        let known = (0..=5).contains(&code);
        let line =
            |before: &str, after: &str| [before.as_bytes(), &files.mat, after.as_bytes()].concat();
        let mut b = Vec::new();
        if known || (code != -1 && self.mode().reproduce()) {
            let dashes = "-".repeat(65) + "\n";
            b.extend_from_slice(dashes.as_bytes());
            b.extend_from_slice(&line(
                "INFO: could not find ",
                " file for direction cosine info.\n",
            ));
            let name = match code {
                0 => "transverse unflipped (default)",
                c if known => orientation_name(c),
                _ => "?",
            };
            b.extend_from_slice(
                format!("INFO: use Analyze 7.5 hdr->hist.orient value: {code}, {name}.\n")
                    .as_bytes(),
            );
            b.extend_from_slice(&line(
                "INFO: if not valid, please provide the information in ",
                " file\n",
            ));
            b.extend_from_slice(dashes.as_bytes());
        } else {
            b.extend_from_slice(&line(
                "WARNING: could not find ",
                " file for direction cosine info.\n",
            ));
            b.extend_from_slice(
                format!(
                    "WARNING: Analyze 7.5 hdr->hist.orient value = {code}, not valid.\nWARNING: assuming transverse flipped\n"
                )
                .as_bytes(),
            );
        }
        self.put_err(&b);
        if !known && code != -1 {
            if self.mode().reproduce() {
                self.note(
                    &FS_648,
                    "an orientation code outside -1 to 5 ends the program (status 139), as in FreeSurfer",
                );
                self.flush();
                return Err(Stop::Exit(139));
            }
            self.note(
                &FS_648,
                "an orientation code outside -1 to 5 taken as -1 (FreeSurfer crashes)",
            );
        }
        let mut t = Matrix::zeros(4, 4, MATRIX_REAL);
        t.set(4, 4, 1.0);
        let axes = orientation(if known { code } else { 3 });
        for (i, (row, turned)) in axes.into_iter().enumerate() {
            let (s, back) = (size[i], -size[i]);
            let (step, offset) = if turned { (back, s) } else { (s, back) };
            t.set(row as i32, i as i32 + 1, step);
            let half = f64::from(extent[i]) * 0.5;
            t.set(row as i32, 4, narrow(mul64(half, widen(offset))));
        }
        Ok((t, i32::from(known)))
    }

    /// The voxels into `m`; `false` after an error.
    fn analyze_voxels(
        &mut self,
        m: &mut Mri,
        h: &Header,
        stem: &[u8],
        files: &Files,
        bytes: usize,
        swapped: bool,
    ) -> Result<bool, Stop> {
        let g = &m.geom;
        if g.width.wrapping_mul(8) < 0 {
            self.put_out(b"ERROR: analyzeRead(): malloc failure\n");
            return Ok(false);
        }
        let [w, ht, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let nframes = m.nframes.max(0) as usize;
        let double = bytes == 8;
        let own = self.mode().reproduce();
        let (row, stored) = (w * bytes, if double { 4 } else { bytes });
        let frame = d * ht * w * stored;
        let first_only = double && nframes > 1 && own;
        if double && nframes > 1 {
            self.note(
                &FS_649,
                if own {
                    "every frame's doubles put into the first frame, as in FreeSurfer"
                } else {
                    "each frame's doubles in their own frame (FreeSurfer: all in the first)"
                },
            );
        }
        let run = |from: &mut [u8], to: &mut [u8]| {
            if double {
                if swapped {
                    reverse(from, 8);
                }
                narrowed(from, to);
            } else {
                turned(from, to, if swapped { bytes } else { 1 });
            }
        };
        let convert = Convert {
            from: bytes,
            to: stored,
            run: &run,
        };
        let mut voxels = m.voxels.take().unwrap_or_default();
        let mut buf = vec![0u8; if double { row * ht } else { 0 }];
        let mut fp = None;
        let mut failed = None;
        // a pair's frames follow one another in one file
        let mut whole = false;
        'frames: for f in 0..nframes {
            if f == 0 || files.series.is_some() {
                let img = match files.series {
                    Some((pad, first)) => numbered(stem, first.wrapping_add(f as i32), pad, "img"),
                    None => files.img.clone(),
                };
                let mut open = match ZnzFile::open(&img, b"rb", false) {
                    Ok(o) => o,
                    Err(e) => {
                        self.errno = e;
                        let mut b = b"ERROR: analyzeRead(): could not open ".to_vec();
                        b.extend_from_slice(&img);
                        b.push(b'\n');
                        self.put_out(&b);
                        m.voxels = Some(voxels);
                        return Ok(false);
                    }
                };
                self.analyze_seek(&mut open, h.float(at::VOX_OFFSET));
                fp = Some((open, img));
            }
            let Some((fp, img)) = &mut fp else { break };
            let start = if first_only { 0 } else { f * frame };
            if files.series.is_none() && f == 0 && !first_only {
                whole = fp.volume(&mut voxels[..nframes * frame], &convert, self.io.threads);
            }
            if whole {
                break;
            }
            if files.series.is_some()
                && fp.volume(&mut voxels[start..start + frame], &convert, self.io.threads)
            {
                continue;
            }
            let slice = ht * w * stored;
            for s in 0..d {
                let place = start + s * slice;
                let to = if double {
                    &mut buf[..]
                } else {
                    &mut voxels[place..place + slice]
                };
                if to.is_empty() {
                    continue;
                }
                let (_, got, e) = fp.read_copied(to, 1, usize::MAX);
                if let Some(e) = e {
                    self.errno = e;
                }
                if got < to.len() {
                    failed = Some((f, s, got / row, (got % row) / bytes, fp.eof(), img.clone()));
                    break 'frames;
                }
                if swapped {
                    reverse(to, bytes);
                }
                if double {
                    narrowed(&buf, &mut voxels[place..place + slice]);
                }
            }
        }
        m.voxels = Some(voxels);
        let Some((f, s, r, n, eof, img)) = failed else {
            return Ok(true);
        };
        if eof {
            self.put_out(b"ERROR: premature end of file\n");
        }
        let text = format!("ERROR: {} ({})\n", strerror(self.errno), self.errno);
        self.put_out(text.as_bytes());
        self.errno = 0;
        let k = s + d * f;
        let text =
            format!("frame = {f}, slice = {s}, k={k}, row = {r}\nnread = {n}, nexpected = {w}\n");
        self.put_out(text.as_bytes());
        self.mri_dump(m);
        let mut b = b"analyzeRead2(): error reading from file ".to_vec();
        b.extend_from_slice(&img);
        b.push(b'\n');
        self.error_printf(codes::BAD_FILE, &b);
        Ok(false)
    }

    /// The seek to a file's first voxel (FS-656).
    fn analyze_seek(&mut self, fp: &mut ZnzFile, offset: f32) {
        let own = self.mode().reproduce();
        let (to, differs) = to_int(offset, own);
        if differs {
            self.note(
                &FS_656,
                if own {
                    "a voxel offset outside an int's range read as the lowest int, as in FreeSurfer"
                } else {
                    "a voxel offset outside an int's range taken as the nearest int, 0 for a NaN (FreeSurfer: the lowest int)"
                },
            );
        }
        if !fp.seek_to(i64::from(to)) {
            self.errno = EINVAL;
        }
    }

    /// The header's scale factor applied.
    fn analyze_scale(&mut self, mut m: Mri, scale: f32) -> Result<Mri, Stop> {
        let line = |p: &mut Process, before: &str| {
            let mut b = before.as_bytes().to_vec();
            b.extend_from_slice(&sprintf_f64(b"%13.9f", widen(scale)));
            b.push(b'\n');
            p.put_out(&b);
        };
        line(self, "  analyzeRead() roi_scale ");
        if self.env.is_set("FS_ANALYZE_NO_RESCALE") {
            self.put_out(b"FS_ANALYZE_NO_RESCALE set, so not rescaling\n");
            return Ok(m);
        }
        let small = f32::EPSILON;
        let applies = (scale - 1.0).abs() > small && scale.abs() > small;
        if !applies {
            return Ok(m);
        }
        if m.kind != types::FLOAT {
            self.put_out(b"  analyzeRead() changing type to float\n");
            if let Some(f) = self.mri_seq_change_type(&mut m, types::FLOAT, 0.0, 0.0, 0)? {
                m = f;
            }
        }
        line(self, "  analyzeRead() scaling by ");
        let by = widen(scale);
        for v in m
            .voxels
            .as_deref_mut()
            .unwrap_or_default()
            .as_chunks_mut::<4>()
            .0
        {
            let r = narrow(mul64(widen(f32::from_le_bytes(*v)), by));
            *v = r.to_bits().to_le_bytes();
        }
        Ok(m)
    }
}
