// SPDX-License-Identifier: Apache-2.0
//! MGH and MGZ volumes read (§43, `mghRead`) and the tags after their data (§44, `MRITAGread`):
//! the header with §17.1's memory for its cut numbers, the voxels read straight into the volume's
//! own buffer (a slice at a time, each number's bytes reversed there), the geometry, the scan
//! parameters and the tags. FS-55 (in the allocation), FS-76, FS-167, FS-253, FS-254, FS-256,
//! FS-257 and FS-1485.

use larmorx_core::defects::{FS_76, FS_167, FS_253, FS_254, FS_256, FS_257, FS_1485};

use super::errno::{EINVAL, ENOMEM};
use super::fstags::{FsTags, NameField, STRLEN, ScanParams, StoredFrame, StoredGeom};
use super::gz::GzFile;
use super::pargz::Convert;
use super::slots::{Kind, Slots};
use super::tags::tag;
use super::xfmfile::minc_transform;
use super::znz::ZnzFile;
use crate::files::{last_separator, path_of};
use crate::maths::matrix::Matrix;
use crate::mri::geom::{DIAG_INFO, DIAG_SHOW, VolGeom};
use crate::mri::volume::Frame;
use crate::mri::{Mri, sizeof, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{narrow, widen};

/// The most command lines a volume keeps (§44).
const MAX_CMDS: usize = 1000;
/// The bytes before an MGH file's voxels.
const HEADER_BYTES: u64 = 284;
/// The most bytes of a tag held at once: a longer one is read in pieces, its first C string kept.
const TAG_PIECE: usize = 1 << 20;

/// The parts of a GCA morph a volume's tags give (§44, tags 10, 12, 14 and 15).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MorphParts {
    /// The source (image) and target (atlas) geometries.
    pub image: StoredGeom,
    pub atlas: StoredGeom,
    /// Whether the file gave the geometries (tag 10 or 15).
    pub geometries: bool,
    pub affine: Option<Matrix>,
    /// A label for each voxel, x slowest.
    pub labels: Option<Vec<i32>>,
}

/// The tags of FreeSurfer's NIfTI extension as they are read (§97).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionTags {
    /// The bytes of the extension left for tags.
    pub left: i64,
    /// The volume's geometry, the RAS transform's tags read over it.
    pub geom: StoredGeom,
    /// Whether the RAS transform was among the tags.
    pub has_transform: bool,
}

impl ExtensionTags {
    /// The tags to read in `left` bytes for a volume of geometry `g`.
    pub fn new(g: &VolGeom, left: i64) -> ExtensionTags {
        ExtensionTags {
            left,
            geom: StoredGeom::from_vol_geom(g),
            has_transform: false,
        }
    }
}

/// A name's last extension (after its last `.`; none: empty).
pub(super) fn extension(name: &[u8]) -> &[u8] {
    name.iter()
        .rposition(|&b| b == b'.')
        .map_or(&[], |i| &name[i + 1..])
}

/// A name field's bytes to its last one other than 0: its string, and after its NUL what an
/// earlier, longer name left (which the tags' writer writes).
fn field_bytes(f: &NameField) -> Vec<u8> {
    let n = f.0.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    f.0[..n].to_vec()
}

/// The tags' form of a frame's parameters as the volume holds them.
pub fn frame_from(s: StoredFrame) -> Frame {
    let mut d = [0.0; 8];
    d[..7].copy_from_slice(&s.d);
    d[7] = s.tm;
    let mut ramp_flat = [0; 8];
    for k in 0..4 {
        ramp_flat[2 * k] = s.ramp[k];
        ramp_flat[2 * k + 1] = s.flat[k];
    }
    Frame {
        kind: s.kind,
        te: s.te,
        tr: s.tr,
        flip: s.flip,
        ti: s.ti,
        td: s.td,
        sequence_type: s.sequence_type,
        echo_spacing: s.echo_spacing,
        echo_train_len: s.echo_train_len,
        read_dir: s.read_dir,
        pe_dir: s.pe_dir,
        slice_dir: s.slice_dir,
        label: s.label,
        name: field_bytes(&s.name),
        dof: s.dof,
        m_ras2vox: s.m_ras2vox,
        thresh: s.thresh,
        units: s.units,
        d,
        diffusion_type: 0,
        ramp_flat,
        amp: s.amp,
    }
}

/// A frame's parameters in the tags' form.
pub fn stored_frame(f: &Frame) -> StoredFrame {
    let mut s = StoredFrame {
        kind: f.kind,
        te: f.te,
        tr: f.tr,
        flip: f.flip,
        ti: f.ti,
        td: f.td,
        tm: f.d[7],
        sequence_type: f.sequence_type,
        echo_spacing: f.echo_spacing,
        echo_train_len: f.echo_train_len,
        read_dir: f.read_dir,
        pe_dir: f.pe_dir,
        slice_dir: f.slice_dir,
        label: f.label,
        name: NameField::from_bytes(&f.name),
        dof: f.dof,
        m_ras2vox: f.m_ras2vox.clone(),
        thresh: f.thresh,
        units: f.units,
        amp: f.amp,
        ..StoredFrame::default()
    };
    s.d.copy_from_slice(&f.d[..7]);
    for k in 0..4 {
        s.ramp[k] = f.ramp_flat[2 * k];
        s.flat[k] = f.ramp_flat[2 * k + 1];
    }
    s
}

/// The bytes of each `size`-byte number of `b` reversed in place.
pub(super) fn reverse(b: &mut [u8], size: usize) {
    match size {
        2 => {
            for w in b.as_chunks_mut::<2>().0 {
                *w = [w[1], w[0]];
            }
        }
        4 => {
            for w in b.as_chunks_mut::<4>().0 {
                *w = u32::from_be_bytes(*w).to_le_bytes();
            }
        }
        8 => {
            for w in b.as_chunks_mut::<8>().0 {
                *w = u64::from_be_bytes(*w).to_le_bytes();
            }
        }
        _ => {}
    }
}

/// The numbers of `from`, `size` bytes each, the bytes of each reversed, into `to`.
pub(super) fn turned(from: &[u8], to: &mut [u8], size: usize) {
    match size {
        2 => {
            for (t, f) in to
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(from.as_chunks::<2>().0)
            {
                *t = [f[1], f[0]];
            }
        }
        4 => {
            for (t, f) in to
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(from.as_chunks::<4>().0)
            {
                *t = u32::from_be_bytes(*f).to_le_bytes();
            }
        }
        8 => {
            for (t, f) in to
                .as_chunks_mut::<8>()
                .0
                .iter_mut()
                .zip(from.as_chunks::<8>().0)
            {
                *t = u64::from_be_bytes(*f).to_le_bytes();
            }
        }
        _ => to.copy_from_slice(from),
    }
}

impl Process {
    fn mgh_failed(&mut self, name: &[u8], frame: i32, what: &str) {
        let mut m = b"mghRead(".to_vec();
        m.extend_from_slice(name);
        m.extend_from_slice(format!(", {frame}): {what}").as_bytes());
        self.error_printf(codes::BAD_PARM, &m);
    }

    /// `n` bytes of a file read and dropped, or passed over in a plain file (§43); a negative
    /// count that would go before the file's start sets `errno` to 22 and changes nothing.
    fn mgh_pass(&mut self, fp: &mut ZnzFile, n: i64) {
        match fp {
            ZnzFile::Plain(f) => {
                let to = f.ftell().wrapping_add(n);
                if to < 0 {
                    self.errno = EINVAL;
                } else if let Err(e) = f.reposition(to as u64, false) {
                    self.errno = e;
                }
            }
            ZnzFile::Compressed(g) => {
                if n < 0 {
                    // the last piece's negative length: zlib refuses it and every later read (a
                    // multiple of 1,024 too: observed)
                    g.refuse();
                    return;
                }
                if !g.pass_over(n as u64, self.io.threads) {
                    self.skip_bytes(super::tags::Src::Znz(fp), n as u64);
                }
            }
        }
    }

    /// `mghRead(name, read_volume, frame)` (§43): the header alone or with the voxels (frame 0 or
    /// more: that frame; below -1: the first `-frame`; -1: all), and what follows them.
    pub fn mgh_read(
        &mut self,
        name: &[u8],
        read_volume: bool,
        frame: i32,
    ) -> Result<Option<Mri>, Stop> {
        let ext = extension(name);
        let compressed =
            ext.eq_ignore_ascii_case(b"mgz") || name.windows(6).any(|w| w == b"mgh.gz");
        if !compressed && !ext.eq_ignore_ascii_case(b"mgh") {
            self.mgh_failed(
                name,
                frame,
                "could not open file.\nFilename extension must be .mgh, .mgh.gz or .mgz",
            );
            return Ok(None);
        }
        let mut fp = match ZnzFile::open(name, b"rb", compressed) {
            Ok(fp) => fp,
            Err(_) => {
                // FreeSurfer's open leaves no reason: no line of `errno`'s
                self.errno = 0;
                self.mgh_failed(name, frame, "could not open file");
                return Ok(None);
            }
        };
        let mut version = 0;
        if self.znzread_int_ex(&mut version, &mut fp) != 1 {
            self.mgh_failed(name, frame, "read error");
            return Ok(None);
        }
        let mut s = Slots::new();
        let mut v = [0i32; 5];
        if self.mode().reproduce() {
            for x in &mut v {
                *x = self.znzread_int_in(&mut fp, &mut s, &FS_167);
            }
        } else {
            let mut b = [0u8; 20];
            let (_, got, e) = fp.read_copied(&mut b, 1, 20);
            if let Some(e) = e {
                self.errno = e;
            }
            if got < 20 {
                self.note(
                    &FS_167,
                    "an MGH header cut by the end of its file inside its sizes and type: a read error (FreeSurfer reads memory contents there)",
                );
                self.mgh_failed(name, frame, "read error");
                return Ok(None);
            }
            for (x, w) in v.iter_mut().zip(b.as_chunks::<4>().0) {
                *x = i32::from_be_bytes(*w);
                s.complete(Kind::Int, &mut w.clone(), 4, false);
            }
        }
        let [width, height, depth, mut nframes, kind] = v;
        let dof = self.znzread_int_in(&mut fp, &mut s, &FS_167);
        let flag = self.znzread_short(&mut fp);
        let mut g = [0f32; 15];
        let mut rest = 254usize;
        if flag > 0 {
            for x in &mut g {
                *x = self.znzread_float_in(&mut fp, &mut s, &FS_167);
            }
            rest -= 60;
        }
        self.skip_bytes(super::tags::Src::Znz(&mut fp), rest as u64);
        if kind == types::TENSOR {
            nframes = 9;
        }
        // the bytes of a frame and of a slice
        let bpv = sizeof(kind) as i64;
        let plane = i64::from(width).wrapping_mul(i64::from(height));
        let frame_bytes = plane.wrapping_mul(i64::from(depth)).wrapping_mul(bpv);
        let m = if read_volume {
            let (first, count) = match frame {
                f if f >= 0 => {
                    let n = i64::from(f).wrapping_mul(frame_bytes);
                    self.mgh_pass(&mut fp, n);
                    (f, 1)
                }
                -1 => (0, nframes),
                f => (0, f.wrapping_neg()),
            };
            if frame < 0 && self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
                self.put_err(format!("read {count} frames\n").as_bytes());
            }
            let mut m = self.mri_alloc_sequence(width, height, depth, kind, count)?;
            self.mgh_identity(&mut m, version, dof);
            if !self.mgh_voxels(name, &mut fp, &mut m, kind, first)? {
                return Ok(None);
            }
            // the frames not read (FS-1485)
            let left = i64::from(nframes) - i64::from(first) - i64::from(count);
            if left > 0 {
                if self.mode().reproduce() {
                    self.note(
                        &FS_1485,
                        "the scan parameters and tags read from the bytes of the frames not read, as in FreeSurfer",
                    );
                } else {
                    self.note(
                        &FS_1485,
                        "the frames not read passed over before the scan parameters and tags",
                    );
                    self.mgh_pass(&mut fp, left.wrapping_mul(frame_bytes));
                }
            }
            m
        } else {
            let mut m = self.mri_alloc_header(width, height, depth, kind, nframes)?;
            self.mgh_identity(&mut m, version, dof);
            if self.io.header_alone {
                return self.mgh_finish(name, None, m, (flag > 0).then_some(g));
            }
            let n = i64::from(nframes).wrapping_mul(frame_bytes);
            if n == 0 && compressed {
                self.note(
                    &FS_76,
                    "the header of a compressed volume without voxels read (FreeSurfer divides by 0)",
                );
            }
            // by default what follows the voxels is taken from the file's compressed end when that gives it: the
            // voxels are not decoded, nor their checksum checked
            let end = if compressed && n > 0 && !self.mode().reproduce() {
                GzFile::from_the_end(name, HEADER_BYTES + n as u64)
            } else {
                None
            };
            match end {
                Some(end) => fp = ZnzFile::Compressed(end),
                None => self.mgh_pass(&mut fp, n),
            }
            m
        };
        self.mgh_finish(name, Some(fp), m, (flag > 0).then_some(g))
    }

    /// The version, the intent and the degrees of freedom of a volume just made.
    fn mgh_identity(&mut self, m: &mut Mri, version: i32, dof: i32) {
        m.dof = dof;
        m.version = version;
        m.intent = (version >> 8) & 0xffff;
        if self.gdiag & DIAG_INFO != 0 {
            self.put_out(
                format!(
                    "[DEBUG] mghRead() mri->intent = {}, mri->version = {}\n",
                    m.intent, m.version
                )
                .as_bytes(),
            );
        }
    }

    /// The voxels of `m`'s frames, read slice by slice into its buffer; `false` when one cannot
    /// be read or the type is not stored (no volume).
    fn mgh_voxels(
        &mut self,
        name: &[u8],
        fp: &mut ZnzFile,
        m: &mut Mri,
        kind: i32,
        first: i32,
    ) -> Result<bool, Stop> {
        let (w, h, d) = (m.geom.width, m.geom.height, m.geom.depth);
        let bytes = w.wrapping_mul(h).wrapping_mul(sizeof(kind) as i32);
        if bytes < 0 {
            self.errno = ENOMEM;
        }
        let slice = bytes.max(0) as usize;
        let size = match kind {
            types::UCHAR => 1,
            types::SHORT | types::USHRT => 2,
            types::INT | types::FLOAT | types::TENSOR | types::FLOAT_COMPLEX => 4,
            _ => 0,
        };
        let mut buffer = m.voxels.take().unwrap_or_default();
        let tensor = kind == types::TENSOR;
        // a tensor volume's rows all start at the voxels' first byte: each row over the last
        let mut one = vec![0u8; if tensor { slice } else { 0 }];
        let row = (w.max(0) as usize) * size;
        let slices = i64::from(m.nframes.max(0)) * i64::from(d.max(0));
        let timing = self
            .env
            .is_set("FS_MGZIO_TIMING")
            .then(std::time::Instant::now);
        if timing.is_some() {
            self.put_out(b"INFO: Environment variable FS_MGZIO_TIMING set\n");
        }
        if self.env.is_set("FS_MGZIO_USEVOXELBUFREAD") {
            let ok = self.mgh_buffer(fp, &mut buffer, slice, slices, sizeof(kind), first, d)?;
            m.voxels = Some(buffer);
            if ok {
                self.mgh_time(timing, " (USEVOXELBUF)");
            }
            return Ok(ok);
        }
        let turn = |from: &mut [u8], to: &mut [u8]| turned(from, to, size);
        let convert = Convert {
            from: size,
            to: size,
            run: &turn,
        };
        let whole = buffer.len() as i64 == slices * slice as i64;
        if whole && size > 0 && !tensor && fp.volume(&mut buffer, &convert, self.io.threads) {
            m.voxels = Some(buffer);
            self.mgh_time(timing, "");
            return Ok(true);
        }
        for k in 0..slices {
            let to = if tensor {
                &mut one[..]
            } else {
                let at = k as usize * slice;
                &mut buffer[at..at + slice]
            };
            let (_, got, e) = fp.read_copied(to, 1, slice);
            if let Some(e) = e {
                self.errno = e;
            }
            if got != slice {
                let z = k % i64::from(d.max(1));
                let mut b = b"mghRead(".to_vec();
                b.extend_from_slice(name);
                b.extend_from_slice(
                    format!("): could not read {bytes} bytes at slice {z}").as_bytes(),
                );
                self.error_printf(codes::BAD_FILE, &b);
                return Ok(false);
            }
            if size == 0 {
                self.error_printf(
                    codes::UNSUPPORTED,
                    format!("mghRead: unsupported type {kind}").as_bytes(),
                );
                return Ok(false);
            }
            reverse(to, size);
            if tensor && row > 0 && h > 0 {
                let from = (h as usize - 1) * row;
                buffer[..row].copy_from_slice(&one[from..from + row]);
            }
        }
        m.voxels = Some(buffer);
        self.mgh_time(timing, "");
        Ok(true)
    }

    /// `FS_MGZIO_TIMING`'s last line.
    fn mgh_time(&mut self, start: Option<std::time::Instant>, how: &str) {
        if let Some(t) = start {
            let t = t.elapsed();
            self.put_out(
                format!(
                    "Total time (mghRead) = {}.{:09} seconds{how}\n",
                    t.as_secs(),
                    t.subsec_nanos()
                )
                .as_bytes(),
            );
        }
    }

    /// `FS_MGZIO_USEVOXELBUFREAD`'s reading (§43): the frames slice after slice into the block
    /// from the start frame's place (FS-256: a frame after the first into the volume's only one).
    #[allow(clippy::too_many_arguments)]
    fn mgh_buffer(
        &mut self,
        fp: &mut ZnzFile,
        buffer: &mut [u8],
        slice: usize,
        slices: i64,
        bpv: u64,
        first: i32,
        depth: i32,
    ) -> Result<bool, Stop> {
        self.put_out(b"INFO: Environment variable FS_MGZIO_USEVOXELBUFREAD set\n");
        self.put_out(b"mghRead(): read voxel buffer ...\n");
        if first > 0 || slices == 0 || depth <= 0 {
            self.note(
                &FS_256,
                "FS_MGZIO_USEVOXELBUFREAD: the frame read into the volume's only frame (FreeSurfer writes past it, or crashes without slices)",
            );
        }
        for k in 0..slices {
            let at = k as usize * slice;
            let to = &mut buffer[at..at + slice];
            let (_, got, e) = fp.read_copied(to, 1, slice);
            if let Some(e) = e {
                self.errno = e;
            }
            if got != slice {
                self.error_printf(
                    codes::BAD_FILE,
                    format!("mghRead (FS_MGZIO_USEVOXELBUFREAD): could not read {slice} bytes per slice, read only {got} bytes\n").as_bytes(),
                );
                return Ok(false);
            }
            reverse(to, if bpv >= 4 { 4 } else { bpv as usize });
        }
        Ok(true)
    }

    /// The scan parameters and the tags after the data.
    fn mgh_parameters(&mut self, m: &mut Mri, name: &[u8], fp: &mut ZnzFile) -> Result<(), Stop> {
        // each scan parameter only after the one before it was read whole
        let (mut flip, mut flip_read) = (0f32, false);
        'params: {
            if self.znzread_float_ex(&mut m.tr, fp) != 1
                || self.znzread_float_ex(&mut flip, fp) != 1
            {
                break 'params;
            }
            flip_read = true;
            for p in [&mut m.te, &mut m.ti, &mut m.fov] {
                if self.znzread_float_ex(p, fp) != 1 {
                    break 'params;
                }
            }
        }
        // a flip angle cut short is not taken (FreeSurfer reads it aside)
        m.flip_angle = if flip_read { widen(flip) } else { 0.0 };
        self.mri_tag_read(m, name, fp, false)
    }

    /// The rest of `mghRead` once the data are passed: the geometry, the scan parameters and the
    /// tags (without `fp`: not read), the axes' ends, the field of view and the name.
    fn mgh_finish(
        &mut self,
        name: &[u8],
        fp: Option<ZnzFile>,
        mut m: Mri,
        g: Option<[f32; 15]>,
    ) -> Result<Option<Mri>, Stop> {
        let shown = self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0;
        match g {
            Some(f) => {
                let geom = &mut m.geom;
                geom.xsize = f[0];
                geom.ysize = f[1];
                geom.zsize = f[2];
                geom.x = [f[3], f[4], f[5]];
                geom.y = [f[6], f[7], f[8]];
                geom.z = [f[9], f[10], f[11]];
                geom.c = [f[12], f[13], f[14]];
                geom.ras_good_flag = 1;
                m.ps = f[0];
                m.thick = f[2];
            }
            None => {
                let geom = &mut m.geom;
                geom.x = [-1.0, 0.0, 0.0];
                geom.y = [0.0, 0.0, -1.0];
                geom.z = [0.0, 1.0, 0.0];
                geom.c = [0.0; 3];
                if shown {
                    let rule = "-".repeat(65);
                    let mut b = format!("{rule}\nCould not find the direction cosine information.\nWill use the CORONAL orientation.\nIf not suitable, please provide the information in ").into_bytes();
                    b.extend_from_slice(name);
                    b.extend_from_slice(format!(".\n{rule}\n").as_bytes());
                    self.put_err(&b);
                }
            }
        }
        if let Some(mut fp) = fp {
            self.mgh_parameters(&mut m, name, &mut fp)?;
        }
        // the axes' ends: half the extent (whole) times the size
        let half = |n: i32, size: f32| narrow(f64::from(n) / 2.0 * widen(size));
        let g = &m.geom;
        (m.xstart, m.xend) = (
            half(g.width.wrapping_neg(), g.xsize),
            half(g.width, g.xsize),
        );
        (m.ystart, m.yend) = (
            half(g.height.wrapping_neg(), g.ysize),
            half(g.height, g.ysize),
        );
        (m.zstart, m.zend) = (
            half(g.depth.wrapping_neg(), g.zsize),
            half(g.depth, g.zsize),
        );
        let spans = [m.xend - m.xstart, m.yend - m.ystart, m.zend - m.zstart];
        // C's `a > b ? a : b`, twice: a NaN on the right wins
        let wider = |a: f32, b: f32| if a > b { a } else { b };
        m.fov = wider(wider(spans[0], spans[1]), spans[2]);
        m.geom.fname = name.to_vec();
        // the cached voxel-to-RAS matrix stays the allocation's: `mri_read` computes it again
        Ok(Some(m))
    }

    // ---- §44 -----------------------------------------------------------------------------------

    /// A tag of `len` bytes read as a C string (to its first NUL); FS-257: a negative length or
    /// one beyond an `int` reads the bytes the file has.
    fn tag_string(&mut self, io: &mut FsTags<'_>, len: i64, what: &str) -> Vec<u8> {
        let odd = !(0..=i64::from(i32::MAX)).contains(&len);
        if odd {
            self.note(
                &FS_257,
                format!("{what} of a length of {len}: the bytes the file has"),
            );
        }
        let want = if len < 0 { i64::MAX } else { len } as u64;
        let mut b = vec![0u8; want.min(TAG_PIECE as u64) as usize];
        let (_, got, e) = io
            .fp
            .read_copied(&mut b, 1, want.min(TAG_PIECE as u64) as usize);
        if let Some(e) = e {
            self.errno = e;
        }
        if got == b.len() && want > got as u64 {
            // the string goes on past the piece: the rest read whole
            let mut left = want - got as u64;
            let mut piece = vec![0u8; TAG_PIECE];
            let mut ended = b.contains(&0);
            while left > 0 {
                let k = left.min(TAG_PIECE as u64) as usize;
                let (_, n, _) = io.fp.read_copied(&mut piece[..k], 1, k);
                if !ended {
                    b.extend_from_slice(&piece[..n]);
                    ended = piece[..n].contains(&0);
                }
                left -= n as u64;
                if n < k {
                    break;
                }
            }
        } else {
            b.truncate(got);
        }
        if let Some(i) = b.iter().position(|&x| x == 0) {
            b.truncate(i);
        }
        b
    }

    /// `MRITAGread(mri, fp, name, niftiheaderext, ...)` (§44): the tags to the end of the file,
    /// in an `.mgz`'s form or in FreeSurfer's NIfTI extension's (of any length:
    /// [`Process::mri_tag_read_extension`] keeps to the extension's).
    pub fn mri_tag_read(
        &mut self,
        m: &mut Mri,
        fname: &[u8],
        fp: &mut ZnzFile,
        nifti: bool,
    ) -> Result<(), Stop> {
        let mut e = nifti.then(|| ExtensionTags::new(&m.geom, i64::MAX));
        self.tags_read(m, fname, fp, e.as_mut())
    }

    /// `MRITAGread` in FreeSurfer's NIfTI extension (§44, §97): the tags within its bytes, the RAS
    /// transform's into `e`'s geometry.
    pub fn mri_tag_read_extension(
        &mut self,
        m: &mut Mri,
        fname: &[u8],
        fp: &mut ZnzFile,
        e: &mut ExtensionTags,
    ) -> Result<(), Stop> {
        self.tags_read(m, fname, fp, Some(e))
    }

    fn tags_read(
        &mut self,
        m: &mut Mri,
        fname: &[u8],
        fp: &mut ZnzFile,
        mut ext: Option<&mut ExtensionTags>,
    ) -> Result<(), Stop> {
        if self.env.is_set("FS_SKIP_TAGS") {
            return Ok(());
        }
        let nifti = ext.is_some();
        let info = self.gdiag & DIAG_INFO != 0;
        let mut io = FsTags { fp, nifti };
        let mut name = NameField::of(&m.transform_fname);
        let mut long_name: Option<Vec<u8>> = None;
        let mut len = 0i64;
        let mut first = true;
        loop {
            let left = ext.as_ref().map_or(-1, |e| e.left);
            // the length left counts from the second tag on (observed)
            if nifti && left < 12 && !first {
                if info {
                    self.put_out(
                        format!("[DEBUG] MRITAGread(): remaining taglen = {left}\n").as_bytes(),
                    );
                }
                break;
            }
            first = false;
            let t = self.fst_read_tagid_len(&mut io, &mut len, 0);
            if t == 0 {
                if info {
                    self.put_out(
                        format!("[DEBUG] MRITAGread(): remaining taglen = {left} (tag = 0)\n")
                            .as_bytes(),
                    );
                }
                break;
            }
            if info {
                self.put_out(
                    format!(
                        "[DEBUG] MRITAGread(): remaining taglen = {left} (tag = {t}, len = {len})\n"
                    )
                    .as_bytes(),
                );
            }
            if let Some(e) = &mut ext {
                e.left = left.wrapping_sub(len.wrapping_add(12));
            }
            match t {
                tag::DOF if nifti => m.dof = self.fst_read_dof(&mut io).1,
                tag::SCAN_PARAMETERS if nifti => {
                    let mut p = ScanParams {
                        pedir: m.pedir.take(),
                        ..ScanParams::default()
                    };
                    self.fst_read_scan_parameters(&mut io, &mut p, len);
                    m.te = p.te;
                    m.ti = p.ti;
                    m.flip_angle = p.flip_angle;
                    m.field_strength = p.field_strength;
                    m.pedir = p.pedir;
                }
                tag::RAS_XFORM | tag::RAS_XFORM_EXTRA if nifti => {
                    if let Some(e) = &mut ext {
                        if t == tag::RAS_XFORM {
                            self.fst_read_ras_xform(&mut io, &mut e.geom);
                            e.has_transform = true;
                        } else {
                            self.fst_read_ras_xform_extra(&mut io, &mut e.geom);
                        }
                    }
                }
                tag::DOF | tag::SCAN_PARAMETERS | tag::RAS_XFORM => {
                    let word = match t {
                        tag::DOF => "TAG_DOF",
                        tag::SCAN_PARAMETERS => "TAG_SCAN_PARAMETERS",
                        _ => "TAG_RAS_XFORM",
                    };
                    self.put_out(
                        format!("[WARN] skip unexpected tag {word}, nifti header extension only\n")
                            .as_bytes(),
                    );
                    self.fst_skip_tag(&mut io, t, len)?;
                }
                tag::RAS_XFORM_EXTRA => {
                    self.note(
                        &FS_253,
                        "the NIfTI header extension's RAS-transform tag in an MGH file skipped",
                    );
                    self.fst_skip_tag(&mut io, t, len)?;
                }
                tag::MRI_FRAME => {
                    let mut f: Vec<StoredFrame> = m
                        .frames
                        .as_deref()
                        .unwrap_or_default()
                        .iter()
                        .map(stored_frame)
                        .collect();
                    if self.fst_read_mri_frames(&mut io, &mut f, len) != 0 {
                        self.put_err(b"couldn't read frame structure from file\n");
                    }
                    m.frames = Some(f.into_iter().map(frame_from).collect());
                }
                tag::OLD_COLORTABLE => m.ct = self.fst_read_old_colortable(&mut io),
                tag::OLD_MGH_XFORM | tag::MGH_XFORM => {
                    long_name = self.talairach_tag(m, fname, &mut io, &mut name, len)?;
                }
                tag::CMDLINE => {
                    if m.cmdlines.len() >= MAX_CMDS {
                        let mut b = b"MRITAGread(".to_vec();
                        b.extend_from_slice(fname);
                        b.extend_from_slice(
                            format!("): too many commands ({}) in file", m.cmdlines.len())
                                .as_bytes(),
                        );
                        self.error_exit(codes::NO_MEMORY, &b)?;
                    }
                    let c = self.tag_string(&mut io, len, "a command line");
                    m.cmdlines.push(c);
                }
                tag::AUTO_ALIGN => m.auto_align = Some(self.fst_read_matrix(&mut io)),
                tag::ORIG_RAS2VOX => m.orig_ras2vox = Some(self.fst_read_matrix(&mut io)),
                tag::PEDIR => {
                    m.pedir = Some(self.tag_string(&mut io, len, "a phase-encoding direction"));
                }
                tag::FIELDSTRENGTH => {
                    // four bytes in the machine's order over the earlier value
                    let mut b = m.field_strength.to_bits().to_le_bytes();
                    let (_, _, e) = io.fp.read_copied(&mut b, 1, 4);
                    if let Some(e) = e {
                        self.errno = e;
                    }
                    m.field_strength = f32::from_bits(u32::from_le_bytes(b));
                }
                tag::GCAMORPH_AFFINE => {
                    let a = self.fst_read_matrix(&mut io);
                    if info {
                        self.put_out(b"[DEBUG] MRITAGread() TAG_GCAMORPH_AFFINE\n");
                        self.matrix_print(Some(false), Some(&a), 5);
                    }
                    m.morph_mut().affine = Some(a);
                }
                tag::GCAMORPH_META => {
                    let (_, format, spacing, k) = self.fst_read_gcamorph_meta(&mut io);
                    m.warp_field_format = format;
                    m.gcamorph_spacing = spacing;
                    m.gcamorph_exp_k = k;
                    if info {
                        self.put_out(b"[DEBUG] MRITAGread() TAG_GCAMORPH_META\n");
                        let mut b = format!("[DEBUG] MRITAGread() warpFieldFormat = {format}, gcamorphSpacing = {spacing}, gcamorphExp_k = ").into_bytes();
                        b.extend_from_slice(&crate::clib::printf::sprintf_f64(b"%f", k));
                        b.push(b'\n');
                        self.put_out(&b);
                    }
                }
                tag::GCAMORPH_GEOM | tag::GCAMORPH_GEOM_PLUSSHEAR => {
                    let shearless = t == tag::GCAMORPH_GEOM;
                    let mut p = std::mem::take(m.morph_mut());
                    self.fst_read_gcamorph_geom(&mut io, &mut p.image, &mut p.atlas, shearless);
                    p.geometries = true;
                    if info {
                        self.put_out(if shearless {
                            b"[DEBUG] MRITAGread() TAG_GCAMORPH_GEOM\n".as_slice()
                        } else {
                            b"[DEBUG] MRITAGread() TAG_GCAMORPH_GEOM_PLUSSHEAR\n"
                        });
                        self.vg_print(&p.image.to_vol_geom(), true);
                        self.vg_print(&p.atlas.to_vol_geom(), true);
                    }
                    *m.morph_mut() = p;
                }
                tag::GCAMORPH_LABELS => {
                    if info {
                        self.put_out(b"[DEBUG] read TAG_GCAMORPH_LABELS\n");
                    }
                    let n = [m.geom.width, m.geom.height, m.geom.depth]
                        .iter()
                        .map(|&e| e.max(0) as usize)
                        .product();
                    let mut l = vec![0i32; n];
                    self.fst_read_gcamorph_labels(&mut io, &mut l);
                    m.morph_mut().labels = Some(l);
                }
                _ => {
                    self.fst_skip_tag(&mut io, t, len)?;
                }
            }
        }
        m.transform_fname = long_name.unwrap_or_else(|| name.cstr().to_vec());
        Ok(())
    }

    /// The talairach transform's tags (30 and 31, §44): the name over the volume's, the folder's
    /// own `transforms/talairach.xfm` first, the transform read when the file exists.
    fn talairach_tag(
        &mut self,
        m: &mut Mri,
        fname: &[u8],
        io: &mut FsTags<'_>,
        name: &mut NameField,
        len: i64,
    ) -> Result<Option<Vec<u8>>, Stop> {
        let want = len.max(0) as u64;
        let mut long = None;
        let first = want.min(STRLEN as u64) as usize;
        let (_, got, e) = io.fp.read_copied(&mut name.0[..first], 1, first);
        if let Some(e) = e {
            self.errno = e;
        }
        if want >= STRLEN as u64 && got == first {
            self.note(
                &FS_254,
                "a talairach transform's name of 1,024 bytes or more used whole",
            );
            let rest = self.tag_string(io, len - STRLEN as i64, "a talairach name");
            if !name.0.contains(&0) {
                long = Some([name.0.as_slice(), &rest].concat());
            }
        }
        if self.gdiag & DIAG_INFO != 0 {
            let mut b = b"[DEBUG] MRITAGread() TAG_MGH_XFORM = ".to_vec();
            b.extend_from_slice(long.as_deref().unwrap_or_else(|| name.cstr()));
            b.extend_from_slice(format!(" ({len})\n").as_bytes());
            self.put_out(&b);
        }
        let dir = match last_separator(fname) {
            Some(i) => &fname[..i],
            None => b".",
        };
        if dir.len() >= STRLEN - 49 {
            self.note(
                &FS_254,
                "a folder's name of 975 bytes or more used whole for its talairach.xfm",
            );
        }
        let own = [dir, b"/transforms/talairach.xfm"].concat();
        // a file that does not exist leaves no `errno` here (observed)
        let exists = |n: &[u8]| std::fs::metadata(path_of(n)).is_ok();
        if exists(&own) {
            name.strcpy(&own);
            long = (own.len() >= STRLEN).then(|| own.clone());
        }
        let used = long.clone().unwrap_or_else(|| name.cstr().to_vec());
        if !exists(&used) {
            return Ok(long);
        }
        m.transform = None;
        m.free_transform = 0;
        let read = self.input_transform_file(&used);
        if read.status.is_err() {
            self.errno = 0;
            let mut b = b"error loading transform from ".to_vec();
            b.extend_from_slice(&used);
            self.error_printf(codes::BAD_FILE, &b);
            name.strcpy(b"");
            m.free_transform = 1;
            return Ok(None);
        }
        m.transform = read.transform.as_ref().and_then(minc_transform);
        m.free_transform = 1;
        if self.gdiag & DIAG_VERBOSE != 0 {
            let mut b = b"INFO: loaded talairach xform : ".to_vec();
            b.extend_from_slice(&used);
            b.push(b'\n');
            self.put_err(&b);
        }
        Ok(long)
    }
}
