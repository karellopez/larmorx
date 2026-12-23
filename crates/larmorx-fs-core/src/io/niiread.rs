// SPDX-License-Identifier: Apache-2.0
//! NIfTI volumes read (§97, `niiRead`: `.nii` and `.nii.gz`) and NIfTI-1 pairs (§98, `nifti1Read`:
//! `<stem>.hdr` and `<stem>.img`): the header in either byte order, the geometry of its two forms,
//! FreeSurfer's extension, the units, the voxels a slice at a time. FS-453 to FS-460, FS-641 to
//! FS-644.

use larmorx_core::defects::{
    Defect, FS_453, FS_454, FS_455, FS_456, FS_457, FS_458, FS_459, FS_460, FS_641, FS_643, FS_644,
};

use super::format::cstr;
use super::mgh::{ExtensionTags, reverse, turned};
use super::niiheader::{HEADER_BYTES, NiftiHeader, at};
use super::pargz::Convert;
use super::znz::ZnzFile;
use crate::clib::{atof, printf::sprintf_f64};
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::geom::DIAG_INFO;
use crate::mri::volume::intent_name;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse::{add32, add64, div32, mul32, mul64, narrow, sqrt32, sub32, sub64, widen};

/// The voxels of the ico7 surface.
const ICO7: i32 = 163_842;
/// FreeSurfer's buffers for a pair's names (FS-453).
const NAME_BUFFER: usize = 1024;
/// FreeSurfer's own extension code.
const ECODE_FREESURFER: i32 = 14;
/// The displacement vectors' intent code.
const INTENT_DISPVECT: i32 = 1006;

/// The two readers' differences: the function's name in messages and whether it reads a pair.
#[derive(Clone, Copy)]
struct Form {
    who: &'static str,
    pair: bool,
}

/// A failure's message: what stands before the file's name and after it.
struct Fail<'a> {
    code: i32,
    /// Whether `errno` is cleared first.
    clear: bool,
    before: &'a str,
    after: &'a str,
}

/// What follows a header.
enum Extension {
    /// The extender says none.
    None,
    /// Extensions without FreeSurfer's.
    Other,
    FreeSurfer(ExtensionTags),
}

/// How a header's numbers become voxels.
struct Data {
    /// The file's data type.
    dt: i32,
    /// The volume's voxel type.
    kind: i32,
    /// The bytes of one number (or complex) in the file.
    size: usize,
    /// The slope and intercept of scaled data.
    scale: Option<(f32, f32)>,
}

/// A float as a 64-bit integer as x86-64 converts it: the lowest number for a NaN or a value
/// outside the range.
fn to_long(v: f32) -> i64 {
    if v.is_nan() || !(-9.223_372e18..9.223_372e18).contains(&v) {
        i64::MIN
    } else {
        v as i64
    }
}

/// The type and size of unscaled data (a pair: no double and no complex).
fn unscaled(dt: i32, pair: bool) -> Option<(i32, usize)> {
    Some(match dt {
        2 => (types::UCHAR, 1),
        4 => (types::SHORT, 2),
        512 => (types::USHRT, 2),
        8 | 768 => (types::INT, 4),
        16 => (types::FLOAT, 4),
        32 if !pair => (types::FLOAT_COMPLEX, 8),
        64 if !pair => (types::FLOAT, 8),
        _ => return None,
    })
}

/// The size of scaled data's numbers.
fn scaled_size(dt: i32) -> Option<usize> {
    Some(match dt {
        2 | 256 => 1,
        4 | 512 => 2,
        8 | 16 | 768 => 4,
        64 => 8,
        _ => return None,
    })
}

/// Doubles as floats.
pub(super) fn narrowed(from: &[u8], to: &mut [u8]) {
    for (o, v) in to
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(from.as_chunks::<8>().0)
    {
        let v = narrow(f64::from_bits(u64::from_le_bytes(*v)));
        *o = v.to_bits().to_le_bytes();
    }
}

/// The scaled values of a slice's numbers (`b`, in the machine's order) into floats' bytes.
fn scale_slice(b: &[u8], dt: i32, slope: f32, inter: f32, to: &mut [u8]) {
    // the plain arithmetic, a NaN worked out again by the original's rule of operands
    let put = |o: &mut [u8; 4], v: f32| {
        let mut r = v * slope + inter;
        if r.is_nan() {
            r = add32(mul32(v, slope), inter);
        }
        *o = r.to_bits().to_le_bytes();
    };
    let to = to.as_chunks_mut::<4>().0;
    match dt {
        2 => to
            .iter_mut()
            .zip(b)
            .for_each(|(o, &v)| put(o, f32::from(v))),
        256 => {
            for (o, &v) in to.iter_mut().zip(b) {
                put(o, f32::from(v as i8));
            }
        }
        4 => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<2>().0) {
                put(o, f32::from(i16::from_le_bytes(*v)));
            }
        }
        512 => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<2>().0) {
                put(o, f32::from(u16::from_le_bytes(*v)));
            }
        }
        8 => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<4>().0) {
                put(o, i32::from_le_bytes(*v) as f32);
            }
        }
        768 => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<4>().0) {
                put(o, u32::from_le_bytes(*v) as f32);
            }
        }
        16 => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<4>().0) {
                let v = f32::from_bits(u32::from_le_bytes(*v));
                let mut r = slope * v + inter;
                if r.is_nan() {
                    r = add32(mul32(slope, v), inter);
                }
                *o = r.to_bits().to_le_bytes();
            }
        }
        _ => {
            for (o, v) in to.iter_mut().zip(b.as_chunks::<8>().0) {
                put(o, narrow(f64::from_bits(u64::from_le_bytes(*v))));
            }
        }
    }
}

/// The voxel-to-RAS axes and centre of a header's quaternion (§97).
fn quaternion_axes(h: &NiftiHeader, ext: [i32; 3], size: [f32; 3]) -> [[f32; 3]; 4] {
    let q = |i: usize| h.float(at::QUATERN_B + 4 * i);
    let (mut b, mut c, mut d) = (q(0), q(1), q(2));
    let s = add32(add32(mul32(b, b), mul32(c, c)), mul32(d, d));
    let mut a = sub32(1.0, s);
    if a < 1e-7 {
        // a turn of 180 degrees: the vector made of length 1
        let k = div32(1.0, sqrt32(s));
        (b, c, d) = (mul32(b, k), mul32(c, k), mul32(d, k));
        a = 0.0;
    } else {
        a = sqrt32(a);
    }
    let aa = mul32(a, a);
    let a2f = add32(a, a);
    let a2 = add64(widen(a), widen(a));
    let (wb, wc, wd) = (widen(b), widen(c), widen(d));
    let bc = mul64(add64(wb, wb), wc);
    let bd = mul64(add64(wb, wb), wd);
    let cd = mul64(add64(wc, wc), wd);
    let (ab, ac, ad) = (mul64(wb, a2), mul64(wc, a2), mul64(wd, a2));
    let (bb, cc, dd) = (mul32(b, b), mul32(c, c), mul32(d, d));
    let diagonal = |p: f32, m: f32, n: f32| sub32(sub32(add32(aa, p), m), n);
    let x = [
        diagonal(bb, cc, dd),
        narrow(add64(bc, ad)),
        narrow(sub64(bd, widen(mul32(c, a2f)))),
    ];
    let y = [
        narrow(sub64(bc, ad)),
        diagonal(cc, bb, dd),
        narrow(add64(cd, widen(mul32(b, a2f)))),
    ];
    let mut z = [
        narrow(add64(ac, bd)),
        narrow(sub64(cd, ab)),
        diagonal(dd, cc, bb),
    ];
    if h.pixdim(0) < 0.0 {
        z = z.map(|v| -v);
    }
    let half = ext.map(|n| f64::from(n) * 0.5);
    let off = |i: usize| widen(h.float(at::QOFFSET_X + 4 * i));
    let step = |r: f32, k: usize| mul64(widen(mul32(r, size[k])), half[k]);
    let cr = add64(
        add64(add64(step(y[0], 1), step(x[0], 0)), step(z[0], 2)),
        off(0),
    );
    let ca = add64(
        add64(step(z[1], 2), add64(step(x[1], 0), step(y[1], 1))),
        off(1),
    );
    let cs = add64(
        add64(
            add64(
                mul64(widen(mul32(size[0], x[2])), half[0]),
                mul64(half[1], widen(mul32(y[2], size[1]))),
            ),
            mul64(half[2], widen(mul32(z[2], size[2]))),
        ),
        off(2),
    );
    [x, y, z, [narrow(cr), narrow(ca), narrow(cs)]]
}

impl Process {
    /// An error of the readers: no volume.
    fn nii_fail<T>(&mut self, form: Form, f: &Fail<'_>, name: &[u8]) -> Option<T> {
        if f.clear {
            self.errno = 0;
        }
        let mut m = format!("{}(): {}", form.who, f.before).into_bytes();
        m.extend_from_slice(name);
        m.extend_from_slice(f.after.as_bytes());
        self.error_printf(f.code, &m);
        None
    }

    /// A format the readers refuse.
    fn nii_refuse<T>(
        &mut self,
        form: Form,
        code: i32,
        before: &str,
        name: &[u8],
        after: &str,
    ) -> Option<T> {
        self.nii_fail(
            form,
            &Fail {
                code,
                clear: false,
                before,
                after,
            },
            name,
        )
    }

    /// `niiRead(name, read_volume)` (§97).
    pub fn nii_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let form = Form {
            who: "niiRead",
            pair: false,
        };
        let compressed = name.ends_with(b"z");
        if self.gdiag_no > 0 {
            let line = format!("niiRead: use_compression = {}\n", i32::from(compressed));
            self.put_out(line.as_bytes());
        }
        self.nii_read_as(form, name, name, compressed, volume)
    }

    /// `nifti1Read(name, read_volume)` (§98): the header of `<stem>.hdr`, the voxels of `<stem>.img`.
    pub fn nifti1_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let form = Form {
            who: "nifti1Read",
            pair: true,
        };
        let [hdr, img] = self.nifti1_names(
            name,
            &FS_453,
            [
                "nifti1Read: Truncation on line 7704",
                "nifti1Read: Truncation on line 7708",
            ],
        );
        self.nii_read_as(form, &hdr, &img, false, volume)
    }

    /// The names of a pair (§95, §98): the stem (the name without a last `.img` or `.hdr`) with
    /// `.hdr` and `.img`; one of 1,024 bytes or more is cut with `reproduce`, with FreeSurfer's
    /// message (`defect`).
    pub(super) fn nifti1_names(
        &mut self,
        name: &[u8],
        defect: &'static Defect,
        messages: [&str; 2],
    ) -> [Vec<u8>; 2] {
        let name = cstr(name);
        let stem = name
            .strip_suffix(b".img")
            .or_else(|| name.strip_suffix(b".hdr"))
            .unwrap_or(name);
        [(&b".hdr"[..], messages[0]), (b".img", messages[1])].map(|(ext, message)| {
            let mut n = [stem, ext].concat();
            if n.len() >= NAME_BUFFER {
                if self.mode().reproduce() {
                    self.note(defect, "a pair's name cut to 1,023 bytes, as in FreeSurfer");
                    n.truncate(NAME_BUFFER - 1);
                    self.put_err(format!("{message}\n").as_bytes());
                } else {
                    self.note(
                        defect,
                        "a pair's name of 1,024 bytes or more used whole (FreeSurfer cuts it to 1,023)",
                    );
                }
            }
            n
        })
    }

    fn nii_read_as(
        &mut self,
        form: Form,
        name: &[u8],
        image: &[u8],
        compressed: bool,
        volume: bool,
    ) -> Result<Option<Mri>, Stop> {
        let opening = Fail {
            code: codes::BAD_FILE,
            clear: true,
            before: "error opening file ",
            after: "",
        };
        let Ok(mut fp) = ZnzFile::open(name, b"rb", compressed) else {
            return Ok(self.nii_fail(form, &opening, name));
        };
        let mut h = NiftiHeader::default();
        let (_, got, e) = fp.read_copied(&mut h.0, HEADER_BYTES, 1);
        if let Some(e) = e {
            self.errno = e;
        }
        if got < HEADER_BYTES {
            let f = Fail {
                before: "error reading header from ",
                ..opening
            };
            return Ok(self.nii_fail(form, &f, name));
        }
        let swapped = !(1..=7).contains(&h.dim(0));
        if swapped {
            h.swap();
        }
        let Some((space, time)) = self.nii_checks(form, &mut h, name) else {
            return Ok(None);
        };
        // the frames, the data and the extents
        let mut nframes = if h.dim(0) < 4 { 1 } else { h.dim(4) };
        if !form.pair && h.dim(0) > 4 && h.dim(5) > 0 {
            nframes = nframes.wrapping_mul(h.dim(5));
        }
        if !form.pair && self.gdiag_no > 0 {
            let d: Vec<String> = (0..6).map(|i| h.dim(i).to_string()).collect();
            self.put_out(format!("niiRead(): hdr.dim {}\n", d.join(" ")).as_bytes());
        }
        let Some(data) = self.nii_data(form, &h, name) else {
            return Ok(None);
        };
        let ext = self.nii_extents(&h, swapped);
        let ico7 = ext[0].wrapping_mul(ext[1]).wrapping_mul(ext[2]) == ICO7;
        let icode = i32::from(h.short(at::INTENT_CODE));
        if !form.pair && icode == INTENT_DISPVECT {
            let d: Vec<String> = (0..8).map(|i| h.dim(i).to_string()).collect();
            self.put_out(
                format!(
                    "[INFO] niiRead(): intent_code = 1006, dimensions = {{{}}}\n",
                    d.join(", ")
                )
                .as_bytes(),
            );
        }
        let mut m = if volume {
            self.mri_alloc_sequence(ext[0], ext[1], ext[2], data.kind, nframes)?
        } else {
            let [w, h, d] = if ico7 { [ICO7, 1, 1] } else { ext };
            self.mri_alloc_header(w, h, d, data.kind, nframes)?
        };
        let g = &mut m.geom;
        (g.xsize, g.ysize, g.zsize) = (h.pixdim(1), h.pixdim(2), h.pixdim(3));
        if !form.pair || h.dim(0) == 4 {
            m.tr = h.pixdim(4);
        }
        let info = !form.pair && self.gdiag & DIAG_INFO != 0;
        let offset = to_long(h.float(at::VOX_OFFSET));
        if info {
            let line = format!(
                "[DEBUG] niiRead(): hdr.vox_offset = {offset}, file position = {}\n",
                fp.tell()
            );
            self.put_out(line.as_bytes());
        }
        let sform = self.nii_geometry(form, &mut m, &h)?;
        if info {
            self.geom_print(
                &m.geom,
                Some(b"[DEBUG] niiRead(): geom from Nifti sform/qform:\n"),
            );
        }
        if !form.pair {
            match self.nii_extension(&mut m, name, &mut fp, swapped, offset)? {
                Extension::FreeSurfer(e) if e.has_transform => {
                    self.nii_transform(&mut m, name, &e, &sform, ico7)?;
                }
                Extension::None if icode == INTENT_DISPVECT => {
                    m.intent = 3;
                    m.warp_field_format = 3;
                    m.version = (3 << 8) | 1;
                    self.put_out(b"[INFO] niiRead(): (no header extension) NIFTI_INTENT_DISPVECT => MGZ_INTENT_WARPMAP, mri->version = 769, mri->intent = 3 (WARP)\n");
                }
                _ => {}
            }
        }
        // the units
        let g = &mut m.geom;
        g.xsize = mul32(g.xsize, space);
        g.ysize = mul32(g.ysize, space);
        g.zsize = mul32(g.zsize, space);
        g.c = [
            mul32(g.c[0], space),
            mul32(g.c[1], space),
            mul32(space, g.c[2]),
        ];
        if !form.pair || h.dim(0) == 4 {
            m.tr = mul32(time, m.tr);
        }
        if !form.pair {
            let g = &m.geom;
            let span = |n: i32, s: f32| mul32(n as f32, s);
            let (x, y, z) = (
                span(g.width, g.xsize),
                span(g.height, g.ysize),
                span(g.depth, g.zsize),
            );
            m.fov = x;
            (m.xstart, m.xend) = (mul32(-x, 0.5), mul32(x, 0.5));
            (m.ystart, m.yend) = (mul32(-y, 0.5), mul32(y, 0.5));
            (m.zstart, m.zend) = (mul32(-z, 0.5), mul32(z, 0.5));
            if self.gdiag_no > 0 {
                self.nifti_print(&h);
            }
        }
        if !volume {
            return Ok(Some(m));
        }
        if form.pair {
            match ZnzFile::open(image, b"rb", false) {
                Ok(f) => fp = f,
                Err(_) => return Ok(self.nii_fail(form, &opening, image)),
            }
        } else {
            if info {
                let line = format!("[DEBUG] niiRead(): hdr.vox_offset = {offset}\n");
                self.put_out(line.as_bytes());
            }
            if !fp.seek_to(offset) {
                let f = Fail {
                    before: "error finding voxel data in ",
                    ..opening
                };
                return Ok(self.nii_fail(form, &f, image));
            }
            if info {
                let line = format!(
                    "[DEBUG] niiRead(): zeek to image data, after znzseek({offset}), file position = {}\n",
                    fp.tell()
                );
                self.put_out(line.as_bytes());
            }
        }
        if !self.nii_voxels(form, &mut m, &mut fp, &data, swapped) {
            let f = Fail {
                before: "error reading from ",
                ..opening
            };
            return Ok(self.nii_fail(form, &f, image));
        }
        drop(fp);
        if !ico7 {
            return Ok(Some(m));
        }
        let shaped = self.mri_reshape(&mut m, ICO7, 1, 1, nframes)?;
        if shaped.is_none() {
            if self.mode().reproduce() {
                self.note(
                    &FS_644,
                    "an ico7 pair without frames ends the program (status 139), as in FreeSurfer",
                );
                self.flush();
                return Err(Stop::Exit(139));
            }
            self.note(
                &FS_644,
                "an ico7 pair without frames gives no volume (FreeSurfer crashes)",
            );
        }
        Ok(shaped)
    }

    /// The header's checks in FreeSurfer's order: the space and time factors of its units.
    fn nii_checks(&mut self, form: Form, h: &mut NiftiHeader, name: &[u8]) -> Option<(f32, f32)> {
        let d0 = h.dim(0);
        let bad = codes::BAD_FILE;
        if !(1..=7).contains(&d0) {
            let t = format!("bad number of dimensions ({d0}) in ");
            return self.nii_refuse(form, bad, &t, name, "");
        }
        let magic: &[u8] = if form.pair { b"ni1\0" } else { b"n+1\0" };
        if &h.0[at::MAGIC..] != magic {
            return self.nii_refuse(form, bad, "bad magic number in ", name, "");
        }
        let few = if form.pair { 2..=4 } else { 1..=5 };
        if !few.contains(&d0) {
            let t = format!("{d0} dimensions in ");
            return self.nii_refuse(form, codes::UNSUPPORTED, &t, name, "; unsupported");
        }
        if h.short(at::DATATYPE) == 0 {
            let t = "unknown or no data type in ";
            return self.nii_refuse(form, codes::UNSUPPORTED, t, name, "; bailing out");
        }
        if !form.pair && h.dim(4) == 0 {
            self.put_out(b"WARNING: hdr.dim[4] = 0 (nframes), setting to 1\n");
            h.set_short(at::DIM + 8, 1);
        }
        let units = i32::from(h.0[at::XYZT_UNITS] as i8);
        let space = match units & 7 {
            1 => 1000.0,
            0 | 2 => 1.0,
            3 => 0.001,
            u => {
                let t = format!("unknown space units {u} in ");
                return self.nii_refuse(form, bad, &t, name, "");
            }
        };
        let time = match units & 0x38 {
            8 => 1000.0,
            16 => 1.0,
            24 => 0.001,
            u => {
                if h.dim(4) > 1 {
                    if form.pair {
                        let t = format!("unknown time units {u} in ");
                        return self.nii_refuse(form, bad, &t, name, "");
                    }
                    let mut b =
                        format!("WARNING: niiRead(): unknown time units {u} in ").into_bytes();
                    b.extend_from_slice(name);
                    b.push(b'\n');
                    self.put_out(&b);
                }
                0.0
            }
        };
        let code = i32::from(h.0[at::SLICE_CODE] as i8);
        if code != 0
            && (h.0[at::DIM_INFO] >> 4) & 3 != 0
            && h.float(at::SLICE_DURATION) > 0.0
            && !(1..=6).contains(&code)
        {
            let t = format!("unsupported slice timing pattern {code} in ");
            return self.nii_refuse(form, codes::UNSUPPORTED, &t, name, "");
        }
        Some((space, time))
    }

    /// The data's type and scaling, or none after the refusal.
    fn nii_data(&mut self, form: Form, h: &NiftiHeader, name: &[u8]) -> Option<Data> {
        let dt = i32::from(h.short(at::DATATYPE));
        let (slope, inter) = (h.float(at::SCL_SLOPE), h.float(at::SCL_INTER));
        let scaled = slope != 0.0 && !(slope == 1.0 && inter == 0.0);
        if scaled {
            let Some(size) = scaled_size(dt) else {
                let t = format!("unsupported datatype {dt} (with scl_slope != 0) in ");
                return self.nii_refuse(form, codes::UNSUPPORTED, &t, name, "");
            };
            return Some(Data {
                dt,
                kind: types::FLOAT,
                size,
                scale: Some((slope, inter)),
            });
        }
        let Some((kind, size)) = unscaled(dt, form.pair) else {
            let t = format!("unsupported datatype {dt} (with scl_slope = 0) in ");
            return self.nii_refuse(form, codes::UNSUPPORTED, &t, name, "");
        };
        if dt == 512 {
            self.put_err(b"INFO: This is an unsigned short.\n");
        }
        if dt == 64 {
            self.put_out(
                b"niiRead(): detected input as 64 bit double, reading in as 32 bit float\n",
            );
        }
        Some(Data {
            dt,
            kind,
            size,
            scale: None,
        })
    }

    /// The columns, rows and slices (FS-458, FS-643).
    fn nii_extents(&mut self, h: &NiftiHeader, swapped: bool) -> [i32; 3] {
        let mut ext = [h.dim(1), h.dim(2), h.dim(3)];
        if ext[0] <= 0 {
            ext[0] = h.int(at::GLMIN);
            if swapped && ext[0] != ext[0].swap_bytes() {
                if self.mode().reproduce() {
                    self.note(
                        &FS_643,
                        "the columns from the header's glmin without its bytes swapped, as in FreeSurfer",
                    );
                } else {
                    self.note(
                        &FS_643,
                        "the columns from the header's glmin, its bytes swapped (FreeSurfer: as they are)",
                    );
                    ext[0] = ext[0].swap_bytes();
                }
            }
        }
        let past = h.dim(0).clamp(1, 3) as usize;
        if ext[past..].iter().any(|&e| e != 1) {
            if self.mode().reproduce() {
                self.note(
                    &FS_458,
                    "the header's extents past its number of dimensions used, as in FreeSurfer",
                );
            } else {
                self.note(
                    &FS_458,
                    "1 for the extents past the header's number of dimensions (FreeSurfer uses them)",
                );
                ext[past..].fill(1);
            }
        }
        ext
    }

    /// The geometry of the header's forms (§97): the sform's matrix for the later check (zeros
    /// without one).
    fn nii_geometry(&mut self, form: Form, m: &mut Mri, h: &NiftiHeader) -> Result<Matrix, Stop> {
        let (s, q) = (h.short(at::SFORM_CODE), h.short(at::QFORM_CODE));
        let mut sform = Matrix::zeros(4, 4, MATRIX_REAL);
        let line = |form: Form, which: &str, code: i16| {
            if form.pair {
                format!("INFO: using NIfTI-1 {which} \n")
            } else {
                format!("INFO: using NIfTI-1 {which} ({which}_code={code})\n")
            }
        };
        if s != 0 {
            self.put_err(line(form, "sform", s).as_bytes());
            for r in 0..3 {
                for c in 0..4 {
                    let v = h.float(at::SROW_X + 16 * r + 4 * c);
                    sform.set(r as i32 + 1, c as i32 + 1, v);
                }
            }
            if self.gdiag & DIAG_INFO != 0 {
                self.put_out(b"[DEBUG] niftiSformToMri() sform:\n");
                self.matrix_print(Some(false), Some(&sform), 10);
            }
            self.set_vox2ras_from_matrix(&mut m.geom, &sform)?;
            sform.set(4, 4, 1.0);
            m.geom.ras_good_flag = 1;
            return Ok(sform);
        }
        let g = &mut m.geom;
        let (ext, size) = ([g.width, g.height, g.depth], [g.xsize, g.ysize, g.zsize]);
        if q != 0 {
            self.put_err(line(form, "qform", q).as_bytes());
            [g.x, g.y, g.z, g.c] = quaternion_axes(h, ext, size);
            g.ras_good_flag = 1;
            return Ok(sform);
        }
        let w = b"WARNING: neither NIfTI-1 qform or sform are valid\nWARNING: your volume will probably be incorrectly oriented\n";
        g.x = [-1.0, 0.0, 0.0];
        g.y = [0.0, 1.0, 0.0];
        g.z = [0.0, 0.0, 1.0];
        for k in 0..3 {
            g.c[k] = mul32(mul32(ext[k] as f32, size[k]), 0.5);
        }
        g.ras_good_flag = 0;
        if form.pair {
            self.put_out(w);
        } else {
            self.put_err(w);
        }
        Ok(sform)
    }

    /// The extensions after the header (§97): FreeSurfer's own tags when they are found.
    fn nii_extension(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        fp: &mut ZnzFile,
        swapped: bool,
        offset: i64,
    ) -> Result<Extension, Stop> {
        let info = self.gdiag & DIAG_INFO != 0;
        let mut four = [0u8; 4];
        if self.nii_take(fp, &mut four) < 4 {
            self.note(
                &FS_641,
                "0 for the extender bytes the file does not have (FreeSurfer: memory contents)",
            );
        }
        if four[0] != 1 {
            return Ok(Extension::None);
        }
        if info {
            self.put_out(b"[DEBUG] niiRead(): processing extension ...\n");
        }
        let own = self.mode().reproduce();
        loop {
            let start = fp.tell();
            let mut b = [0u8; 8];
            let got = self.nii_take(fp, &mut b);
            let word = |k: usize| i32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let (mut size, mut code) = (word(0), word(4));
            let odd = |c: i32| !(0..=ECODE_FREESURFER).contains(&c) || c & 1 != 0;
            if swapped && got == 8 && odd(code) != odd(code.swap_bytes()) {
                self.note(
                    &FS_459,
                    if own {
                        "a big-endian file's extension code checked before its bytes are swapped, as in FreeSurfer"
                    } else {
                        "a big-endian file's extension code checked with its bytes swapped (FreeSurfer: before)"
                    },
                );
            }
            let checked = if swapped && !own {
                code.swap_bytes()
            } else {
                code
            };
            if got < 8 || odd(checked) {
                self.put_out(b"[WARN] __niiReadHeaderextension(): no valid extension read, rollback bytes read\n");
                fp.seek_to(start);
                return Ok(Extension::Other);
            }
            if swapped {
                if info {
                    let line = format!(
                        "[DEBUG] __niiReadHeaderextension(): pre-swap exts: ecode {code}, esize {size}\n"
                    );
                    self.put_out(line.as_bytes());
                }
                (size, code) = (size.swap_bytes(), code.swap_bytes());
            }
            if info {
                let line =
                    format!("[DEBUG] __niiReadHeaderextension(): ecode {code}, esize {size}\n");
                self.put_out(line.as_bytes());
            }
            if code == ECODE_FREESURFER {
                return self
                    .nii_freesurfer(m, name, fp, size)
                    .map(Extension::FreeSurfer);
            }
            if own {
                self.note(
                    &FS_460,
                    "another program's extension not passed over, as in FreeSurfer",
                );
                continue;
            }
            self.note(
                &FS_460,
                "another program's extension passed over (FreeSurfer reads on inside it)",
            );
            let next = start.saturating_add(i64::from(size));
            if size < 8 || next.saturating_add(8) > offset || !fp.seek_to(next) {
                return Ok(Extension::Other);
            }
        }
    }

    /// Up to `b`'s bytes from the file: the count.
    fn nii_take(&mut self, fp: &mut ZnzFile, b: &mut [u8]) -> usize {
        let (_, got, e) = fp.read_copied(b, 1, b.len());
        if let Some(e) = e {
            self.errno = e;
        }
        got
    }

    /// FreeSurfer's extension after its size and code: the intent, the version and the tags.
    fn nii_freesurfer(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        fp: &mut ZnzFile,
        size: i32,
    ) -> Result<ExtensionTags, Stop> {
        let info = self.gdiag & DIAG_INFO != 0;
        m.geom.ras_good_flag = 1;
        if info {
            self.put_out(
                b"[DEBUG] __niiReadHeaderextension(): processing NIFTI_ECODE_FREESURFER ...\n",
            );
        }
        let mut b = [0u8; 4];
        self.nii_take(fp, &mut b);
        m.intent = i32::from(u16::from_be_bytes([b[1], b[2]]));
        m.version = (m.intent << 8) | i32::from(b[3]);
        if info {
            let [e, hi, lo, v] = b;
            let (i, n) = (m.intent, m.version);
            self.put_out(
                format!(
                    "[DEBUG] __readFSniiextensionHeader(): {e:02x} {hi:02x} {lo:02x} {v:02x}\n\
                     [DEBUG] __readFSniiextensionHeader(): intent swapped byte order ({hi:02x} {lo:02x}) => ({lo:02x} {hi:02x})\n\
                     [DEBUG] __readFSniiextensionHeader(): intent = {i}, mgh version = {v}, mri->version = {n}\n\
                     [DEBUG] __niiReadHeaderextension(): version = {n}, intent = {i} ({})\n",
                    intent_name(i)
                )
                .as_bytes(),
            );
        }
        let mut e = ExtensionTags::new(&m.geom, i64::from(size) - 12);
        self.mri_tag_read_extension(m, name, fp, &mut e)?;
        Ok(e)
    }

    /// The RAS transform's tag against the header's form (§97): the volume takes it when the two
    /// voxel-to-RAS matrices agree (always for the ico7 surface).
    fn nii_transform(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        e: &ExtensionTags,
        sform: &Matrix,
        ico7: bool,
    ) -> Result<(), Stop> {
        let from_tag = e.geom.to_vol_geom();
        let debug = self.gdiag & DIAG_INFO != 0 || self.env.is_set("TAG_RAS_XFORM_DEBUG");
        if !ico7 {
            let own = f64::from(f32::EPSILON);
            let thresh = self.env.get("VOL_GEOM_THRESH").map_or(own, atof);
            let show = |t: f64| String::from_utf8_lossy(&sprintf_f64(b"%g", t)).into_owned();
            if debug {
                self.put_out(
                    format!(
                        "[DEBUG] niiRead(): geometry check, thresh={} (ras_xform vs sform/qform) ...\n",
                        show(thresh)
                    )
                    .as_bytes(),
                );
                if self.vg_check_geom(&from_tag, &m.geom, thresh, debug)? {
                    let head = |what: &[u8]| {
                        [
                            b"[WARNING] niiRead(",
                            name,
                            b"): vol geom from ",
                            what,
                            b":\n",
                        ]
                        .concat()
                    };
                    self.geom_print(&m.geom, Some(&head(b"Nifti sform/qform")));
                    let t = head(b"TAG_RAS_XFORM in FS header extension");
                    self.geom_print(&from_tag, Some(&t));
                }
                self.put_out(
                    format!(
                        "[DEBUG] niiRead(): volume vox2ras check, thresh={} (ras_xform vs sform/qform) ...\n",
                        show(thresh)
                    )
                    .as_bytes(),
                );
            }
            if self.vg_check_vox2ras(&from_tag, &m.geom, thresh, debug, Some(sform))? {
                if debug {
                    let mut b = [b"[WARNING] niiRead(", name].concat();
                    b.extend_from_slice(
                        format!(
                            "): VOX2RAS differs - TAG_RAS_XFORM vs Nifti sform/qform in FS header extension (thresh={})\n",
                            show(own)
                        )
                        .as_bytes(),
                    );
                    b.extend_from_slice(b"[WARNING] niiRead(");
                    b.extend_from_slice(name);
                    b.extend_from_slice(
                        b"): ignore TAG_RAS_XFORM in FS header extension, use Nifti sform/qform\n",
                    );
                    self.put_out(&b);
                }
                return Ok(());
            }
        }
        if debug {
            self.put_out(
                b"[INFO] niiRead(): update vol geom with TAG_RAS_XFORM in FS header extension\n",
            );
        }
        let g = &mut m.geom;
        (g.x, g.y, g.z) = (from_tag.x, from_tag.y, from_tag.z);
        (g.c, g.s) = (from_tag.c, from_tag.s);
        Ok(())
    }

    // ---- the voxels ----------------------------------------------------------------------------

    /// `buf` read in rows of `row` bytes: nothing when every row came whole, else the count of whole
    /// numbers of `size` bytes in the first that did not.
    fn nii_rows(
        &mut self,
        fp: &mut ZnzFile,
        buf: &mut [u8],
        row: usize,
        size: usize,
    ) -> Option<i32> {
        if row == 0 {
            return None;
        }
        // a plain file gives a whole slice at once; zlib's answer depends on each read's length
        let piece = if matches!(fp, ZnzFile::Plain(_)) {
            buf.len()
        } else {
            row
        };
        for r in buf.chunks_mut(piece.max(1)) {
            let want = r.len();
            let (n, got, e) = fp.read_copied(r, size, want / size);
            if let Some(e) = e {
                self.errno = e;
            }
            if got < want || n < 0 {
                return Some(if piece == row {
                    n
                } else {
                    ((got % row) / size) as i32
                });
            }
        }
        None
    }

    /// The voxels of `m` read (§97, §98); `false` when a row cannot be read.
    fn nii_voxels(
        &mut self,
        form: Form,
        m: &mut Mri,
        fp: &mut ZnzFile,
        data: &Data,
        swapped: bool,
    ) -> bool {
        let g = &m.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let slices = d * m.nframes.max(0) as usize;
        let row = w * data.size;
        let mut voxels = m.voxels.take().unwrap_or_default();
        let ok = match data.scale {
            Some((slope, inter)) => {
                let mut twice = false;
                let mut dt = data.dt;
                if dt == 768 {
                    if self.mode().reproduce() {
                        self.note(
                            &FS_454,
                            "scaled unsigned 32-bit data read twice, first as signed numbers, as in FreeSurfer",
                        );
                        (dt, twice) = (8, true);
                    } else {
                        self.note(
                            &FS_454,
                            "scaled unsigned 32-bit data read once, as unsigned numbers (FreeSurfer reads them twice)",
                        );
                    }
                }
                let mut pass = |p: &mut Process, dt: i32| {
                    let mut buf = vec![0u8; row * h];
                    if buf.is_empty() {
                        return true;
                    }
                    let run = |from: &mut [u8], to: &mut [u8]| {
                        if swapped {
                            reverse(from, data.size);
                        }
                        scale_slice(from, dt, slope, inter, to);
                    };
                    let convert = Convert {
                        from: data.size,
                        to: 4,
                        run: &run,
                    };
                    let all = slices * w * h * 4;
                    if !twice && fp.volume(&mut voxels[..all], &convert, p.io.threads) {
                        return true;
                    }
                    for k in 0..slices {
                        if p.nii_rows(fp, &mut buf, row, data.size).is_some() {
                            return false;
                        }
                        if swapped {
                            reverse(&mut buf, data.size);
                        }
                        let at = k * w * h * 4;
                        scale_slice(&buf, dt, slope, inter, &mut voxels[at..at + w * h * 4]);
                    }
                    true
                };
                pass(self, dt) && (!twice || pass(self, 768))
            }
            None => self.nii_plain_voxels(form, fp, data, swapped, &mut voxels, [w, h, slices]),
        };
        m.voxels = Some(voxels);
        ok
    }

    /// Unscaled voxels: read into the volume's own memory (doubles through a slice).
    fn nii_plain_voxels(
        &mut self,
        form: Form,
        fp: &mut ZnzFile,
        data: &Data,
        swapped: bool,
        voxels: &mut [u8],
        [w, h, slices]: [usize; 3],
    ) -> bool {
        let (row, slice) = (w * data.size, w * h * data.size);
        if slice == 0 || slices == 0 {
            return true;
        }
        let double = data.dt == 64;
        let own = self.mode().reproduce();
        // the numbers a swap turns round (FS-455, FS-456)
        let mut turn = data.size;
        if swapped && double {
            self.note(
                &FS_455,
                if own {
                    "doubles swapped by their 4-byte halves, as in FreeSurfer"
                } else {
                    "doubles swapped by their 8 bytes (FreeSurfer: by 4-byte halves)"
                },
            );
            turn = if own { 4 } else { 8 };
        } else if swapped && data.dt == 32 {
            self.note(
                &FS_456,
                if own {
                    "complex values not swapped, as in FreeSurfer"
                } else {
                    "complex values swapped (FreeSurfer leaves them)"
                },
            );
            turn = if own { 1 } else { 4 };
        }
        let mut buf = vec![0u8; if double { slice } else { 0 }];
        let run = |from: &mut [u8], to: &mut [u8]| {
            if double {
                if swapped {
                    reverse(from, turn);
                }
                narrowed(from, to);
            } else {
                turned(from, to, if swapped { turn } else { 1 });
            }
        };
        let to = if double { 4 } else { data.size };
        let convert = Convert {
            from: data.size,
            to,
            run: &run,
        };
        let all = slices * w * h * to;
        let done = fp.volume(&mut voxels[..all], &convert, self.io.threads);
        for k in 0..if done { 0 } else { slices } {
            let to = if double {
                &mut buf[..]
            } else {
                &mut voxels[k * slice..(k + 1) * slice]
            };
            if let Some(n) = self.nii_rows(fp, to, row, data.size) {
                if !form.pair {
                    self.put_out(format!("ERROR: Read {n}, expected {w}\n").as_bytes());
                }
                return false;
            }
            if swapped {
                reverse(to, turn);
            }
            if double {
                let at = k * w * h * 4;
                narrowed(&buf, &mut voxels[at..at + w * h * 4]);
            }
        }
        if data.dt == 768
            && voxels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|v| i32::from_le_bytes(*v) < 0)
        {
            self.note(
                &FS_457,
                "unsigned 32-bit values above 2,147,483,647 are negative in the int volume (kept)",
            );
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets() {
        assert_eq!(to_long(352.9), 352);
        assert_eq!(to_long(-16.0), -16);
        for v in [f32::NAN, 1e30, f32::NEG_INFINITY] {
            assert_eq!(to_long(v), i64::MIN);
        }
    }
}
