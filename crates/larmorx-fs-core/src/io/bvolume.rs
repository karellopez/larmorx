// SPDX-License-Identifier: Apache-2.0
//! bshort and bfloat volumes (§105): one file of 16-bit integers or 32-bit floats a slice, each
//! with a small text header, and the geometry file `<stem>.bhdr`, read (`bvolumeRead`) and written
//! (`bvolumeWrite`). FS-58 and FS-661 to FS-671.

use larmorx_core::defects::{
    FS_661, FS_662, FS_663, FS_664, FS_665, FS_666, FS_668, FS_669, FS_670, FS_671,
};

use super::cor::{double_after, float_after, whole_after};
use super::cstream::CFile;
use super::format::cstr;
use super::mgh::reverse;
use crate::clib::is_c_space;
use crate::clib::printf::sprintf_f64;
use crate::files::{last_separator, path_of};
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, sizeof, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{add32, div32, mul32, narrow, sqrt32, sub32, widen};

const STRLEN: usize = 1024;
/// The frame records FreeSurfer's allocation can hold (as fs.mri §4 step 4: 16 GiB of them).
const MOST_FRAMES: i32 = 13_338_407;

/// The files of a volume's slices.
struct Files {
    /// `<folder>/<stem>`.
    stem: Vec<u8>,
    ext: &'static str,
}

impl Files {
    fn slice(&self, n: usize, ext: &str) -> Vec<u8> {
        [&self.stem[..], format!("_{n:03}.{ext}").as_bytes()].concat()
    }
}

/// A geometry file's numbers.
struct Geometry {
    extent: [i32; 3],
    slice_thick: f32,
    te: f32,
    tr: f32,
    ti: f32,
    flip: f64,
    /// The top left, the top right and the bottom right corners, the slice axis.
    corners: [[f32; 3]; 4],
}

impl Default for Geometry {
    fn default() -> Geometry {
        Geometry {
            extent: [1; 3],
            slice_thick: 1.0,
            te: 0.0,
            tr: 0.0,
            ti: 0.0,
            flip: 0.0,
            corners: [[0.0; 3], [0.0; 3], [0.0; 3], [0.0, 1.0, 0.0]],
        }
    }
}

/// The name without its last `.` part; the whole name without one.
fn without_ending(name: &[u8]) -> &[u8] {
    let dot = name.iter().rposition(|&b| b == b'.');
    &name[..dot.unwrap_or(name.len())]
}

fn general(v: f32) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%g", widen(v))).into_owned()
}

impl Process {
    /// Whether a name exists (`stat`; its failure's `errno`).
    fn bvolume_exists(&mut self, name: &[u8]) -> bool {
        match std::fs::metadata(path_of(name)) {
            Ok(_) => true,
            Err(e) => {
                self.errno = super::errno_of(&e);
                false
            }
        }
    }

    fn bvolume_fail(&mut self, before: &str, name: &[u8], after: &str) -> i32 {
        self.errno = 0;
        let b = [before.as_bytes(), name, after.as_bytes()].concat();
        self.error_return(codes::BAD_FILE, codes::BAD_FILE, &b)
    }

    /// A type the bvolume functions do not know.
    fn bvolume_type(&mut self, who: &str, kind: i32) {
        self.put_err(format!("ERROR: {who}: type ({kind}) is not short or float\n").as_bytes());
    }

    /// The files of a name, or none after the error (FS-670).
    fn bvolume_files(&mut self, name: &[u8], kind: i32) -> Option<Files> {
        let slash = last_separator(name);
        let (folder, last) = match slash {
            Some(i) => (&name[..i], &name[i + 1..]),
            None => (&b"."[..], name),
        };
        if last.is_empty() {
            self.errno = 0;
            let mut b = b"decompose_b_fname(): bad bshort/bfloat file specifier \"".to_vec();
            b.extend_from_slice(name);
            b.push(b'"');
            self.error_printf(codes::BAD_PARM, &b);
            return None;
        }
        let mut folder = folder.to_vec();
        if folder.is_empty() && slash.is_some() {
            if self.mode().reproduce() {
                self.note(
                    &FS_670,
                    "a bvolume in the root folder read from the working folder, as in FreeSurfer",
                );
                folder.push(b'.');
            } else {
                self.note(
                    &FS_670,
                    "a bvolume in the root folder read from there (FreeSurfer: from the working folder)",
                );
            }
        }
        let mut stem = last
            .strip_suffix(b".bshort")
            .or_else(|| last.strip_suffix(b".bfloat"))
            .unwrap_or(last);
        if let Some(i) = stem.iter().rposition(|&b| b == b'_')
            && (i + 1 == stem.len() || i + 4 == stem.len())
        {
            stem = &stem[..i];
        }
        folder.push(b'/');
        folder.extend_from_slice(stem);
        Some(Files {
            stem: folder,
            ext: if kind == types::SHORT {
                "bshort"
            } else {
                "bfloat"
            },
        })
    }

    /// A volume of the bhdr type (§105): the first slice's file beside the name decides whether it
    /// holds floats or shorts.
    pub fn bhdr_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let stem = without_ending(name);
        for (ext, kind) in [("bfloat", types::FLOAT), ("bshort", types::SHORT)] {
            let first = [stem, b"_000.", ext.as_bytes()].concat();
            if self.opens(&first) {
                let m = self.bvolume_read(&first, volume, kind)?;
                return Ok(m.map(|mut m| {
                    m.geom.fname = name.to_vec();
                    m
                }));
            }
        }
        self.bvolume_type("bvolumeRead", -1);
        Ok(None)
    }

    /// `bvolumeRead(name, read_volume, type)` (§105).
    pub fn bvolume_read(
        &mut self,
        name: &[u8],
        volume: bool,
        kind: i32,
    ) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        if kind != types::SHORT && kind != types::FLOAT {
            self.bvolume_type("bvolumeRead", kind);
            return Ok(None);
        }
        let Some(files) = self.bvolume_files(name, kind) else {
            return Ok(None);
        };
        let bhdr = [&files.stem[..], b".bhdr"].concat();
        let m = match CFile::open(&bhdr, b"r") {
            Ok(fp) => self.bvolume_with_geometry(fp, &files, volume, kind)?,
            Err(e) => {
                self.errno = e;
                self.bvolume_without_geometry(&bhdr, &files, volume, kind)?
            }
        };
        let Some(mut m) = m else {
            return Ok(None);
        };
        m.imnr0 = 1;
        let g = &m.geom;
        let half = |n: i32, s: f32| div32(mul32(n as f32, s), 2.0);
        let (x, y, z) = (
            half(g.width, g.xsize),
            half(g.height, g.ysize),
            half(g.depth, g.zsize),
        );
        (m.xstart, m.xend) = (-x, x);
        (m.ystart, m.yend) = (-y, y);
        (m.zstart, m.zend) = (-z, z);
        let (across, down) = (sub32(m.xend, m.xstart), sub32(m.yend, m.ystart));
        m.fov = if across > down { across } else { down };
        m.geom.fname = name.to_vec();
        if !volume {
            // the frame records of a header read alone hold no matrices (observed)
            for f in m.frames.iter_mut().flatten() {
                f.m_ras2vox = None;
            }
            return Ok(Some(m));
        }
        if !self.bvolume_voxels(&mut m, &files) {
            return Ok(None);
        }
        let (mut lo, mut hi) = (0.0, 0.0);
        self.mri_limits(&m, &mut lo, &mut hi)?;
        self.put_out(
            format!(
                "INFO: bvolumeRead: min = {}, max = {}\n",
                general(lo),
                general(hi)
            )
            .as_bytes(),
        );
        m.imnr1 = m.geom.depth;
        m.thick = m.geom.zsize;
        Ok(Some(m))
    }

    /// The four numbers of a slice's header, those it has.
    fn bvolume_header(&mut self, fp: &mut CFile) -> Vec<i32> {
        let (text, e) = fp.read_rest();
        if let Some(e) = e {
            self.errno = e;
        }
        let got = crate::volume::ltaread::sscanf(self, &text, b"%d %d %d %d");
        got.into_iter()
            .filter_map(|g| match g {
                crate::volume::ltaread::Got::D(v) => Some(v),
                _ => None,
            })
            .collect()
    }

    fn note_short_header(&mut self, what: &str) {
        self.note(
            &FS_662,
            format!("a slice's header without its numbers: {what} (FreeSurfer: memory contents)"),
        );
    }

    fn bvolume_with_geometry(
        &mut self,
        mut fp: CFile,
        files: &Files,
        volume: bool,
        kind: i32,
    ) -> Result<Option<Mri>, Stop> {
        let v = self.bhdr_lines(&mut fp);
        let hdr = files.slice(0, "hdr");
        // the geometry first: its own matrix has no message
        let [tl, tr, br, normal] = v.corners;
        let axis = |from: [f32; 3], to: [f32; 3], n: i32, none: [f32; 3]| {
            let mut a = [0f32; 3];
            for (k, a) in a.iter_mut().enumerate() {
                *a = div32(sub32(to[k], from[k]), n as f32);
            }
            let size = sqrt32(add32(
                add32(mul32(a[0], a[0]), mul32(a[1], a[1])),
                mul32(a[2], a[2]),
            ));
            if size == 0.0 {
                return (1.0, none);
            }
            (size, a.map(|v| div32(v, size)))
        };
        let (xsize, x) = axis(tl, tr, v.extent[0], [-1.0, 0.0, 0.0]);
        let (ysize, y) = axis(tr, br, v.extent[1], [0.0, 0.0, -1.0]);
        let Ok(mut fp) = CFile::open(&hdr, b"r") else {
            self.bvolume_fail("cannot open ", &hdr, "");
            return Ok(None);
        };
        let numbers = self.bvolume_header(&mut fp);
        let nframes = match numbers.get(2) {
            Some(&n) => n,
            None => {
                self.error_printf(codes::BAD_FILE, b"bvolumeRead(): could not read file");
                self.note_short_header("one frame");
                1
            }
        };
        if !(0..=MOST_FRAMES).contains(&nframes) {
            let t = format!("get_b_info: could not allocate {nframes} frames");
            self.error_exit(codes::NO_MEMORY, t.as_bytes())?;
        }
        let [w, h, d] = v.extent;
        let mut m = if volume {
            self.mri_alloc_sequence(w, h, d, kind, nframes)?
        } else {
            self.mri_alloc_header(w, h, d, kind, nframes)?
        };
        (m.tr, m.te, m.ti, m.flip_angle) = (v.tr, v.te, v.ti, v.flip);
        (m.thick, m.ps) = (v.slice_thick, xsize);
        m.imnr1 = 0;
        let g = &mut m.geom;
        (g.xsize, g.ysize, g.zsize) = (xsize, ysize, v.slice_thick);
        (g.x, g.y, g.z) = (x, y, normal);
        g.ras_good_flag = 1;
        let mut t = self.vox2ras_scanner(g, 0, false)?;
        for (r, &c) in tl.iter().enumerate() {
            t.set(r as i32 + 1, 4, c);
        }
        let mut half = Matrix::zeros(4, 1, MATRIX_REAL);
        for (r, n) in v.extent.into_iter().enumerate() {
            half.set(r as i32 + 1, 1, narrow(f64::from(n) / 2.0));
        }
        half.set(4, 1, 1.0);
        if let Returned::New(c) = self.matrix_multiply(Some(&t), Some(&half), None)? {
            m.geom.c = [1, 2, 3].map(|r| c.at(r, 1));
        }
        Ok(Some(m))
    }

    /// The lines of a geometry file (FS-661, FS-668, FS-669).
    fn bhdr_lines(&mut self, fp: &mut CFile) -> Geometry {
        let mut v = Geometry::default();
        loop {
            let raw = match fp.fgets(STRLEN) {
                Ok(Some(l)) => l,
                Ok(None) => break,
                Err(e) => {
                    self.errno = e;
                    self.note(
                        &FS_661,
                        "a geometry file that opens but does not read: told once, read as empty (FreeSurfer never ends)",
                    );
                    self.error_printf(codes::BAD_FILE, b"read_bhdr(): could not read file");
                    break;
                }
            };
            if raw.first() == Some(&0) {
                self.note(
                    &FS_669,
                    "a geometry line that starts with a NUL byte ignored (FreeSurfer reads before its buffer)",
                );
                continue;
            }
            let line = cstr(&raw);
            let line = match line.strip_suffix(b"\n") {
                Some(l) => l,
                None if fp.feof() => {
                    if self.mode().reproduce() {
                        self.note(
                            &FS_668,
                            "a geometry file's last line without a newline ignored, as in FreeSurfer",
                        );
                        break;
                    }
                    self.note(
                        &FS_668,
                        "a geometry file's last line without a newline read (FreeSurfer ignores it)",
                    );
                    line
                }
                None => line,
            };
            let blank = line.iter().position(|&c| !is_c_space(c));
            let line = &line[blank.unwrap_or(line.len())..];
            self.bhdr_line(line, &mut v);
        }
        v
    }

    fn bhdr_line(&mut self, line: &[u8], v: &mut Geometry) {
        for (word, k) in [("cols: ", 0), ("rows: ", 1), ("nslices: ", 2)] {
            if line.starts_with(word.as_bytes()) {
                v.extent[k] = whole_after(self, line).unwrap_or(v.extent[k]);
                return;
            }
        }
        if line.starts_with(b"n_time_points: ") {
            // the slices' own headers give the frames
            let _ = whole_after(self, line);
            return;
        }
        if line.starts_with(b"flip_angle") {
            v.flip = double_after(self, line).unwrap_or(v.flip);
            return;
        }
        for (word, to) in [
            ("slice_thick: ", &mut v.slice_thick),
            ("image_te: ", &mut v.te),
            ("image_ti: ", &mut v.ti),
        ] {
            if line.starts_with(word.as_bytes()) {
                *to = float_after(self, line).unwrap_or(*to);
                return;
            }
        }
        if line.starts_with(b"image_tr: ") {
            let seconds = float_after(self, line).unwrap_or(v.tr);
            v.tr = narrow(widen(seconds) * 1000.0);
            return;
        }
        for (corner, name) in ["top_left", "top_right", "bottom_right", "normal"]
            .into_iter()
            .enumerate()
        {
            for (k, ras) in ["r", "a", "s"].into_iter().enumerate() {
                if line.starts_with(format!("{name}_{ras}: ").as_bytes()) {
                    let to = v.corners[corner][k];
                    v.corners[corner][k] = float_after(self, line).unwrap_or(to);
                    return;
                }
            }
        }
    }

    fn bvolume_without_geometry(
        &mut self,
        bhdr: &[u8],
        files: &Files,
        volume: bool,
        kind: i32,
    ) -> Result<Option<Mri>, Stop> {
        if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            let rule = "-".repeat(65);
            let mut b = format!("{rule}\nCould not find the direction cosine information.\nWill use the CORONAL orientation.\nIf not suitable, please provide the information in ").into_bytes();
            b.extend_from_slice(bhdr);
            b.extend_from_slice(format!(" file\n{rule}\n").as_bytes());
            self.put_err(&b);
        }
        let hdr = files.slice(0, "hdr");
        let Ok(mut fp) = CFile::open(&hdr, b"r") else {
            self.bvolume_fail(
                "can't find file ",
                &hdr,
                " (last resort);bailing out on read",
            );
            return Ok(None);
        };
        let numbers = self.bvolume_header(&mut fp);
        if numbers.len() < 3 {
            self.error_printf(codes::BAD_FILE, b"get_b_info(): could not read file");
            self.note_short_header("1 for each it lacks");
        }
        let n = |k: usize| numbers.get(k).copied().unwrap_or(1);
        let (h, w, nframes) = (n(0), n(1), n(2));
        let first = files.slice(0, files.ext);
        if !self.bvolume_exists(&first) {
            self.bvolume_fail("can't find file ", &first, "; bailing out on read");
            return Ok(None);
        }
        let mut d = 1;
        while self.bvolume_exists(&files.slice(d, files.ext)) {
            d += 1;
        }
        let d = d as i32;
        let mut m = if volume {
            self.mri_alloc_sequence(w, h, d, kind, nframes)?
        } else {
            self.mri_alloc_header(w, h, d, kind, nframes)?
        };
        m.imnr1 = d;
        (m.thick, m.ps) = (1.0, 1.0);
        let g = &mut m.geom;
        (g.xsize, g.ysize, g.zsize) = (1.0, 1.0, 1.0);
        (g.x, g.y, g.z) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
        g.c = [0.0; 3];
        g.ras_good_flag = 0;
        Ok(Some(m))
    }

    /// The slices' voxels, frame after frame in each file; `false` after an error.
    fn bvolume_voxels(&mut self, m: &mut Mri, files: &Files) -> bool {
        let hdr = files.slice(0, "hdr");
        let order = CFile::open(&hdr, b"r")
            .map(|mut fp| self.bvolume_header(&mut fp))
            .unwrap_or_default();
        let little = match order.get(3) {
            Some(&o) => o != 0,
            None => {
                self.error_printf(codes::BAD_FILE, b"bvolumeRead(): could not read file");
                self.note_short_header("big-endian");
                false
            }
        };
        let g = &m.geom;
        let size = sizeof(m.kind) as usize;
        let slice = g.width.max(0) as usize * g.height.max(0) as usize * size;
        let d = g.depth.max(0) as usize;
        let mut voxels = m.voxels.take().unwrap_or_default();
        let mut failed = None;
        'slices: for s in 0..d {
            let file = files.slice(s, files.ext);
            let Ok(mut fp) = CFile::open(&file, b"rb") else {
                failed = Some(("bvolumeRead(): error opening file ", file));
                break;
            };
            for f in 0..m.nframes.max(0) as usize {
                let at = (f * d + s) * slice;
                let to = &mut voxels[at..at + slice];
                if fp.read_bytes(to).0 < slice {
                    failed = Some(("bvolumeRead(): error reading from file ", file));
                    break 'slices;
                }
                if !little {
                    reverse(to, size);
                }
            }
        }
        m.voxels = Some(voxels);
        let Some((what, file)) = failed else {
            return true;
        };
        self.bvolume_fail(what, &file, "");
        false
    }

    // ---- writing -------------------------------------------------------------------------------

    /// `MRIwriteType`'s bhdr type (§105): the slices named after the geometry file (FS-666).
    pub fn bhdr_write(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
        let name = cstr(name);
        let mut stem = without_ending(name);
        if !name.ends_with(b".bhdr") {
            if self.mode().fix() {
                self.note(
                    &FS_666,
                    "a bhdr name without its ending refused (FreeSurfer writes files named (null)_000)",
                );
                self.errno = 0;
                let b = [b"MRIwriteType(): ", name, b" is not a .bhdr name"].concat();
                return Ok(self.error_return(codes::BAD_PARM, codes::BAD_PARM, &b));
            }
            self.note(
                &FS_666,
                "a bhdr name without its ending: files named (null)_000, as in FreeSurfer",
            );
            stem = b"(null)";
        }
        let (kind, ext) = if m.kind == types::SHORT {
            (types::SHORT, &b"_000.bshort"[..])
        } else {
            (types::FLOAT, &b"_000.bfloat"[..])
        };
        self.bvolume_write(m, &[stem, ext].concat(), kind)
    }

    /// `bvolumeWrite(mri, name, type)` (§105): the status.
    pub fn bvolume_write(&mut self, m: &mut Mri, name: &[u8], kind: i32) -> Result<i32, Stop> {
        let name = cstr(name);
        if kind != types::SHORT && kind != types::FLOAT {
            self.bvolume_type("bvolumeWrite", kind);
            return Ok(1);
        }
        let mut converted = None;
        if m.kind != kind {
            if !m.has_voxels() {
                self.no_voxels("bvolumeWrite")?;
            }
            if self.gdiag & DIAG_VERBOSE != 0 {
                self.put_out(b"INFO: bvolumeWrite: changing type\n");
                let (mut lo, mut hi) = (0.0, 0.0);
                self.mri_limits(m, &mut lo, &mut hi)?;
                self.put_out(
                    format!(
                        "INFO: bvolumeWrite: range {} {}\n",
                        general(lo),
                        general(hi)
                    )
                    .as_bytes(),
                );
            }
            converted = self.mri_seq_change_type(m, kind, 0.0, 0.0, 1)?;
            if converted.is_none() {
                return Ok(1);
            }
            if m.nframes > 1 {
                self.note(
                    &FS_671,
                    "a volume of several frames converted before it is written (FreeSurfer frees the copy past its frame table and may crash)",
                );
            }
        }
        let own = &*m;
        let v = converted.as_ref().unwrap_or(own);
        let n = name.len();
        let ending = name.ends_with(b".bshort") || name.ends_with(b".bfloat");
        let stem = if ending && n > 11 && name[n - 11] == b'_' {
            &name[..n - 11]
        } else if n > 4 && name[n - 4] == b'_' {
            &name[..n - 4]
        } else {
            name
        };
        let line = [b"INFO: bvolumeWrite: stem = ", stem, b"\n"].concat();
        self.put_out(&line);
        let little = self.env.is_set("BFILE_LITTLE_ENDIAN");
        if little {
            self.put_out(b"INFO: BFILE_LITTLE_ENDIAN is set, so writing as little endian\nswap = 0, order=1234, le=1234 be=4321, endian=1\n");
        }
        let files = Files {
            stem: stem.to_vec(),
            ext: if kind == types::SHORT {
                "bshort"
            } else {
                "bfloat"
            },
        };
        let status = self.bvolume_slices(v, &files, little)?;
        if status != 0 {
            return Ok(status);
        }
        if !cstr(&own.subject_name).is_empty()
            && let Some(status) = self.bvolume_subject(own, v, stem, converted.is_some())?
        {
            return Ok(status);
        }
        self.bvolume_geometry(v, stem)
    }

    fn bvolume_slices(&mut self, m: &Mri, files: &Files, little: bool) -> Result<i32, Stop> {
        let g = &m.geom;
        let size = sizeof(m.kind) as usize;
        let slice = g.width.max(0) as usize * g.height.max(0) as usize * size;
        let d = g.depth.max(0) as usize;
        let voxels = m.voxels.as_deref().unwrap_or_default();
        let mut turned = Vec::new();
        for s in 0..d {
            let hdr = files.slice(s, "hdr");
            let Ok(mut fp) = CFile::open(&hdr, b"w") else {
                return Ok(self.bvolume_fail("bvolumeWrite(): can't open file ", &hdr, ""));
            };
            let text = format!(
                "{} {} {} {}\n",
                g.height,
                g.width,
                m.nframes,
                i32::from(little)
            );
            fp.write_bytes(text.as_bytes());
            let _ = fp.close();
            let file = files.slice(s, files.ext);
            let Ok(mut fp) = CFile::open(&file, b"wb") else {
                return Ok(self.bvolume_fail("bvolumeWrite(): can't open file ", &file, ""));
            };
            if !m.has_voxels() && slice > 0 && m.nframes > 0 {
                self.no_voxels("bvolumeWrite")?;
            }
            for f in 0..m.nframes.max(0) as usize {
                let at = (f * d + s) * slice;
                let from = &voxels[at..at + slice];
                if little {
                    fp.write_bytes(from);
                    continue;
                }
                turned.clear();
                turned.extend_from_slice(from);
                reverse(&mut turned, size);
                fp.write_bytes(&turned);
            }
            let _ = fp.close();
        }
        Ok(0)
    }

    /// The geometry file (FS-664).
    fn bvolume_geometry(&mut self, m: &Mri, stem: &[u8]) -> Result<i32, Stop> {
        let g = &m.geom;
        let mut b = Vec::new();
        for (name, n) in [
            ("cols", g.width),
            ("rows", g.height),
            ("nslices", g.depth),
            ("n_time_points", m.nframes),
        ] {
            b.extend_from_slice(format!("{name:>14}: {n}\n").as_bytes());
        }
        let t = self.vox2ras_scanner(g, 0, false)?;
        let corner = |p: &mut Process, c: i32, r: i32| -> Result<[f32; 3], Stop> {
            let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
            v.set(1, 1, c as f32);
            v.set(2, 1, r as f32);
            v.set(4, 1, 1.0);
            Ok(match p.matrix_multiply(Some(&t), Some(&v), None)? {
                Returned::New(q) => [1, 2, 3].map(|k| q.at(k, 1)),
                _ => [0.0; 3],
            })
        };
        let top_left = [1, 2, 3].map(|r| t.at(r, 4));
        let top_right = corner(self, g.width, 0)?;
        let bottom_right = corner(self, g.width, g.height)?;
        let z = g.z;
        let length = sqrt32(add32(
            add32(mul32(z[0], z[0]), mul32(z[1], z[1])),
            mul32(z[2], z[2]),
        ));
        let normal = z.map(|v| div32(v, length));
        let mut line = |name: &str, v: f64| {
            b.extend_from_slice(format!("{name:>14}: ").as_bytes());
            b.extend_from_slice(&sprintf_f64(b"%f", v));
            b.push(b'\n');
        };
        line("slice_thick", widen(g.zsize));
        for (name, v) in [
            ("top_left", top_left),
            ("top_right", top_right),
            ("bottom_right", bottom_right),
            ("normal", normal),
        ] {
            for (ras, v) in ["r", "a", "s"].into_iter().zip(v) {
                line(&format!("{name}_{ras}"), widen(v));
            }
        }
        line("image_te", widen(m.te));
        line("image_tr", widen(m.tr) / 1000.0);
        line("image_ti", widen(m.ti));
        line("flip_angle", m.flip_angle);
        let ext: &[u8] = if self.mode().reproduce() {
            self.note(
                &FS_664,
                "a bvolume's geometry written to <stem>.hdr, which no reader reads, as in FreeSurfer",
            );
            b".hdr"
        } else {
            self.note(
                &FS_664,
                "a bvolume's geometry written to <stem>.bhdr (FreeSurfer: to <stem>.hdr, which no reader reads)",
            );
            b".bhdr"
        };
        let file = [stem, ext].concat();
        let Ok(mut fp) = CFile::open(&file, b"w") else {
            return Ok(self.bvolume_fail("bvolumeWrite(): can't open file ", &file, ""));
        };
        fp.write_bytes(&b);
        let _ = fp.close();
        Ok(0)
    }

    /// A volume that names a subject (§105; FS-663, FS-665, FS-667): `register.dat` and
    /// `analyse.dat` where the matrices allow them; nothing where the geometry file is written.
    fn bvolume_subject(
        &mut self,
        own: &Mri,
        v: &Mri,
        stem: &[u8],
        converted: bool,
    ) -> Result<Option<i32>, Stop> {
        let subject = cstr(&own.subject_name).to_vec();
        let Some(dir) = self.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
            self.errno = 0;
            self.error_printf(
                codes::BAD_PARM,
                b"bvolumeWrite(): environment variable SUBJECTS_DIR unset",
            );
            if converted {
                self.note(
                    &FS_665,
                    if self.mode().reproduce() {
                        "a converted bvolume of a subject without SUBJECTS_DIR ends the program (status 139), as in FreeSurfer"
                    } else {
                        "a converted bvolume of a subject without SUBJECTS_DIR: the error (FreeSurfer crashes)"
                    },
                );
                if self.mode().reproduce() {
                    self.flush();
                    return Err(Stop::Exit(139));
                }
            }
            return Ok(Some(codes::BAD_PARM));
        };
        let folder = [&dir[..], b"/", &subject].concat();
        let instead = |p: &mut Process, before: &str, after: &str| {
            let b = [
                before.as_bytes(),
                &folder,
                after.as_bytes(),
                b"; writing to bhdr instead\n",
            ]
            .concat();
            p.put_err(&b);
        };
        match std::fs::metadata(path_of(&folder)) {
            Err(_) => {
                instead(self, "can't stat ", "");
                return Ok(None);
            }
            Ok(md) if !md.is_dir() => {
                instead(self, "", " is not a directory");
                return Ok(None);
            }
            Ok(_) => {}
        }
        let mut structural = None;
        for s in ["T1", "orig"] {
            let name = [&folder[..], b"/mri/", s.as_bytes()].concat();
            structural = self.mri_read_info(&name)?;
            if structural.is_some() {
                break;
            }
        }
        let Some(mut structural) = structural else {
            self.put_err(b"can't read the subject's orig or T1 volumes; writing to bhdr instead\n");
            return Ok(None);
        };
        if structural.geom.ras_good_flag == 0 {
            let g = &mut structural.geom;
            (g.x, g.y, g.z) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
        }
        self.bvolume_register(v, &structural, stem, &subject, own)
    }

    /// The matrices of `register.dat` (FS-667) and the two files.
    fn bvolume_register(
        &mut self,
        v: &Mri,
        structural: &Mri,
        stem: &[u8],
        subject: &[u8],
        own: &Mri,
    ) -> Result<Option<i32>, Stop> {
        let matrix = |rows: [[f32; 4]; 4]| {
            let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
            for (r, row) in rows.iter().enumerate() {
                for (c, &x) in row.iter().enumerate() {
                    m.set(r as i32 + 1, c as i32 + 1, x);
                }
            }
            m
        };
        let last = [0.0, 0.0, 0.0, 1.0];
        // the R components alone (kept: FS-667)
        let direction = |m: &Mri| {
            let g = &m.geom;
            let (x, y, z, c) = (g.x[0], g.y[0], g.z[0], g.c[0]);
            matrix([[x, y, z, c], [y, y, y, c], [z, z, z, c], last])
        };
        let centring = |m: &Mri| {
            let g = &m.geom;
            let n = |e: i32| narrow(f64::from(e - 1) / 2.0);
            matrix([
                [1.0, 0.0, 0.0, n(g.width)],
                [0.0, 1.0, 0.0, n(g.height)],
                [0.0, 0.0, 1.0, n(g.depth)],
                last,
            ])
        };
        // the written volume's sizes in both fourth columns
        let s = &v.geom;
        let tkregister = |m: &Mri| {
            let g = &m.geom;
            let half = |n: i32, size: f32| div32(mul32(n as f32, size), 2.0);
            matrix([
                [-g.xsize, 0.0, 0.0, half(g.width, s.xsize)],
                [0.0, 0.0, g.zsize, -half(g.depth, s.zsize)],
                [0.0, -g.ysize, 0.0, half(g.height, s.ysize)],
                last,
            ])
        };
        let sets = [structural, v].map(|m| [direction(m), centring(m), tkregister(m)]);
        let mut bad = false;
        for (set, what) in sets.iter().zip(["structural", "functional"]) {
            for m in set {
                if self.matrix_determinant(m) == 0.0 {
                    bad = true;
                    let t =
                        format!("bvolumeWrite(): bad determinant in matrix (check {what} volume)");
                    self.error_printf(codes::BAD_PARM, t.as_bytes());
                }
            }
        }
        let give_up = |p: &mut Process| {
            p.error_printf(
                codes::BAD_PARM,
                b"bvolumeWrite(): one or more zero determinants; aborting register.dat write and writing bhdr instead",
            );
        };
        if bad {
            give_up(self);
            return Ok(None);
        }
        let [[as_, bs, cs], [af, bf, cf]] = sets;
        let mut inverses = Vec::new();
        for m in [&bf, &af, &cs] {
            match self.matrix_inverse(Some(m), None)? {
                Returned::New(i) => inverses.push(i),
                _ => {
                    self.error_printf(codes::BAD_PARM, b"bvolumeWrite(): error inverting matrix");
                    give_up(self);
                    return Ok(None);
                }
            }
        }
        let mut r = cf;
        for m in [&inverses[0], &inverses[1], &as_, &bs, &inverses[2]] {
            if let Returned::New(p) = self.matrix_multiply(Some(&r), Some(m), None)? {
                r = p;
            }
        }
        let slash = last_separator(stem);
        let (folder, base) = match slash {
            Some(i) => (&stem[..i], &stem[i + 1..]),
            None => (&b"."[..], stem),
        };
        let g = &v.geom;
        let t1 = match cstr(&own.path_to_t1) {
            b"" => b".",
            p => p,
        };
        let analyse = [folder, b"/analyse.dat"].concat();
        let mut text = [t1, b"\n", base, b"_%03d.bshort\n"].concat();
        text.extend_from_slice(
            format!("{} {}\n{} {}\n", g.depth, v.nframes, g.width, g.height).as_bytes(),
        );
        let file = |p: &mut Process, name: &[u8], text: &[u8], warn: bool| {
            if warn {
                let b = [b"warning: overwriting file ", name, b"\n"].concat();
                p.put_err(&b);
            }
            let Ok(mut fp) = CFile::open(name, b"w") else {
                let before = "bvolumeWrite(): couldn't open file ";
                return p.bvolume_fail(before, name, " for writing");
            };
            fp.write_bytes(text);
            let _ = fp.close();
            0
        };
        let there = self.bvolume_exists(&analyse);
        let status = file(self, &analyse, &text, there);
        if status != 0 {
            return Ok(Some(status));
        }
        let register = [folder, b"/register.dat"].concat();
        let there = self.bvolume_exists(&register);
        let warn = if self.mode().reproduce() { true } else { there };
        if !there {
            self.note(
                &FS_663,
                if warn {
                    "the warning about overwriting register.dat printed though it does not exist, as in FreeSurfer"
                } else {
                    "no warning about overwriting a register.dat that does not exist (FreeSurfer prints it)"
                },
            );
        }
        let mut text = [subject, b"\n"].concat();
        text.extend_from_slice(
            format!("{}\n{}\n1\n", general(g.xsize), general(g.zsize)).as_bytes(),
        );
        for row in 1..=4 {
            let v = [1, 2, 3, 4].map(|c| general(r.at(row, c)));
            text.extend_from_slice((v.join(" ") + "\n").as_bytes());
        }
        Ok(Some(file(self, &register, &text, warn)))
    }
}
