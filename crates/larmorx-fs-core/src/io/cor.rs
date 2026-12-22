// SPDX-License-Identifier: Apache-2.0
//! COR volumes (§104): a folder of 8-bit coronal slices `COR-<nnn>` and the text header `COR-.info`,
//! read (`corRead`) and written (`corWrite`). FS-657 to FS-660 and FS-672.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use larmorx_core::defects::{FS_657, FS_658, FS_659, FS_660, FS_672};

use super::cstream::CFile;
use super::format::cstr;
use super::pargz::on_threads;
use super::xfmfile::minc_transform;
use crate::clib::{printf::sprintf_f64, strerror};
use crate::files::{has_folder, is_separator, last_separator, path_of};
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{mul32, narrow, widen};
use crate::volume::ltaread::{Got, sscanf};

/// FreeSurfer's buffer for a line and for a transform's name.
const STRLEN: usize = 1024;
/// Where the flip line's number is read.
const FLIP_AT: usize = 11;
/// The required fields, in the order their absence is told.
const REQUIRED: [&str; 13] = [
    "imnr0", "imnr1", "ptype", "x", "y", "thick", "psiz", "strtx", "endx", "strty", "endy",
    "strtz", "endz",
];

/// What `COR-.info` says.
#[derive(Default)]
struct Info {
    ints: [i32; 5],
    fov: f64,
    thick: f64,
    psiz: f64,
    location: f64,
    ends: [f32; 6],
    tr: f32,
    te: f32,
    ti: f32,
    flip: f32,
    ras_good: i32,
    ras: [[f32; 3]; 4],
    xform: Vec<u8>,
}

/// `sscanf(text, "%*s <conversion>")`'s number.
pub(super) fn whole_after(p: &mut Process, line: &[u8]) -> Option<i32> {
    match sscanf(p, line, b"%*s %d").first() {
        Some(Got::D(v)) => Some(*v),
        _ => None,
    }
}

pub(super) fn double_after(p: &mut Process, line: &[u8]) -> Option<f64> {
    match sscanf(p, line, b"%*s %lf").first() {
        Some(Got::L(v)) => Some(*v),
        _ => None,
    }
}

pub(super) fn float_after(p: &mut Process, line: &[u8]) -> Option<f32> {
    match sscanf(p, line, b"%*s %f").first() {
        Some(Got::F(v)) => Some(*v),
        _ => None,
    }
}

/// A folder's file of slice `n`.
fn slice_name(folder: &[u8], n: i32) -> Vec<u8> {
    [folder, format!("COR-{n:03}").as_bytes()].concat()
}

impl Process {
    /// A COR error: `errno` 0, the code of a bad file, the name after the words.
    fn cor_fail(&mut self, code: i32, before: &str, name: &[u8], after: &str) -> i32 {
        self.errno = 0;
        let b = [before.as_bytes(), name, after.as_bytes()].concat();
        self.error_return(code, code, &b)
    }

    /// The folder of a COR name, with a `/` at its end; none after the error.
    fn cor_folder(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        let bad = codes::BAD_FILE;
        let mut folder = name;
        for again in [false, true] {
            let Ok(md) = std::fs::metadata(path_of(folder)) else {
                self.cor_fail(bad, "corRead(): can't stat ", folder, "");
                return None;
            };
            if md.is_dir() {
                break;
            }
            if again {
                self.cor_fail(bad, "corRead(): ", folder, " isn't a directory");
                return None;
            }
            let end = name.len().saturating_sub(1);
            let slash = last_separator(&name[..end]);
            folder = &name[..slash.unwrap_or(0)];
        }
        let mut folder = folder.to_vec();
        if !folder.last().is_some_and(|&b| is_separator(b)) {
            folder.push(b'/');
        }
        Some(folder)
    }

    /// `corRead(name, read_volume)` (§104).
    pub fn cor_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let Some(folder) = self.cor_folder(name) else {
            return Ok(None);
        };
        let file = [&folder[..], b"COR-.info"].concat();
        let Ok(mut fp) = CFile::open(&file, b"r") else {
            self.cor_fail(codes::BAD_FILE, "corRead(): can't open file ", &file, "");
            return Ok(None);
        };
        let Some(info) = self.cor_info(&mut fp, &file) else {
            return Ok(None);
        };
        drop(fp);
        let [imnr0, imnr1, ptype, w, h] = info.ints;
        for (what, n, usual) in [
            ("imnr0", imnr0, 1),
            ("imnr1", imnr1, 256),
            ("ptype", ptype, 2),
            ("x", w, 256),
            ("y", h, 256),
        ] {
            if n != usual {
                self.cor_unusual(what, &n.to_string(), usual.to_string(), &file);
            }
        }
        for (what, v) in [("thick", info.thick), ("psiz", info.psiz)] {
            if v != 0.001 {
                let v = String::from_utf8_lossy(&sprintf_f64(b"%g", v)).into_owned();
                self.cor_unusual(what, &v, "0.001".to_owned(), &file);
            }
        }
        let depth = imnr1.wrapping_sub(imnr0).wrapping_add(1);
        let mut m = if volume {
            self.mri_alloc_sequence(w, h, depth, types::UCHAR, 1)?
        } else {
            self.mri_alloc_header(w, h, depth, types::UCHAR, 1)?
        };
        let mut ras = info.ras;
        let mut good = info.ras_good;
        let none = ras[..3].iter().flatten().all(|&v| v == 0.0);
        if none && self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            let rule = "-".repeat(52);
            self.put_err(
                format!("{rule}\nCould not find the direction cosine information.\nWill use the CORONAL orientation.\nIf not suitable, please provide the information in COR-.info file\n{rule}\n")
                    .as_bytes(),
            );
            (ras[0], ras[1], ras[2]) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
            good = 0;
        }
        let metres = |v: f64| narrow(v * 1000.0);
        m.imnr0 = imnr0;
        m.imnr1 = imnr1;
        m.fov = metres(info.fov);
        m.thick = metres(info.thick);
        m.ps = metres(info.psiz);
        m.location = narrow(info.location);
        let e = info.ends.map(|v| mul32(v, 1000.0));
        (m.xstart, m.xend, m.ystart, m.yend, m.zstart, m.zend) =
            (e[0], e[1], e[2], e[3], e[4], e[5]);
        (m.tr, m.te, m.ti) = (info.tr, info.te, info.ti);
        m.flip_angle = widen(info.flip);
        let g = &mut m.geom;
        (g.xsize, g.ysize, g.zsize) = (m.ps, m.ps, m.thick);
        (g.x, g.y, g.z, g.c) = (ras[0], ras[1], ras[2], ras[3]);
        g.ras_good_flag = good;
        g.fname = name.to_vec();
        if !info.xform.is_empty() {
            self.cor_transform(&mut m, name, &info.xform);
        }
        if volume && !self.cor_slices(&mut m, &folder) {
            return Ok(None);
        }
        Ok(Some(m))
    }

    fn cor_unusual(&mut self, what: &str, n: &str, usual: String, file: &[u8]) {
        let mut b =
            format!("warning: non-standard value for {what} ({n}, usually {usual}) in file ")
                .into_bytes();
        b.extend_from_slice(file);
        b.push(b'\n');
        self.put_out(&b);
    }

    /// The header's lines; none when a required field is missing, after its errors.
    fn cor_info(&mut self, fp: &mut CFile, file: &[u8]) -> Option<Info> {
        let mut v = Info::default();
        let mut given = [false; 13];
        // FreeSurfer's line buffer: what a line leaves behind its end is an earlier one's (FS-658)
        let mut buffer = Vec::new();
        loop {
            let line = match fp.fgets(STRLEN) {
                Ok(Some(l)) => l,
                Ok(None) => break,
                Err(e) => {
                    self.errno = e;
                    break;
                }
            };
            if buffer.len() < line.len() + 1 {
                buffer.resize(line.len() + 1, 0);
            }
            buffer[..line.len()].copy_from_slice(&line);
            buffer[line.len()] = 0;
            let line = cstr(&line);
            let starts =
                |w: &str| line.starts_with(w.as_bytes()) && line.get(w.len()) == Some(&b' ');
            // the required fields' places: five integers, two lengths, six ends
            let mut place = None;
            for (k, w) in REQUIRED[..5].iter().enumerate() {
                if place.is_none() && starts(w) {
                    place = Some(k);
                    let n = whole_after(self, line);
                    self.cor_given(&mut given, k, n.is_some());
                    v.ints[k] = n.unwrap_or(v.ints[k]);
                }
            }
            if place.is_some() {
                continue;
            }
            if starts("fov") {
                v.fov = double_after(self, line).unwrap_or(v.fov);
            } else if starts("thick") {
                let n = double_after(self, line);
                self.cor_given(&mut given, 5, n.is_some());
                v.thick = n.unwrap_or(v.thick);
            } else if starts("flip") {
                self.cor_flip(&mut v, line, &buffer);
            } else if starts("psiz") {
                let n = double_after(self, line);
                self.cor_given(&mut given, 6, n.is_some());
                v.psiz = n.unwrap_or(v.psiz);
            } else if starts("locatn") {
                v.location = double_after(self, line).unwrap_or(v.location);
            } else if let Some(k) = REQUIRED[7..].iter().position(|w| starts(w)) {
                let n = float_after(self, line);
                self.cor_given(&mut given, 7 + k, n.is_some());
                v.ends[k] = n.unwrap_or(v.ends[k]);
            } else if starts("tr") {
                v.tr = float_after(self, line).unwrap_or(v.tr);
            } else if starts("te") {
                v.te = float_after(self, line).unwrap_or(v.te);
            } else if starts("ti") {
                v.ti = float_after(self, line).unwrap_or(v.ti);
            } else if starts("ras_good_flag") {
                v.ras_good = whole_after(self, line).unwrap_or(v.ras_good);
            } else if let Some(k) = ["x_ras", "y_ras", "z_ras", "c_ras"]
                .iter()
                .position(|w| starts(w))
            {
                let read = sscanf(self, line, b"%*s %f %f %f");
                for (to, x) in v.ras[k].iter_mut().zip(read) {
                    if let Got::F(x) = x {
                        *to = x;
                    }
                }
            } else if line.starts_with(b"xform") || line.starts_with(b"transform") {
                if let Some(Got::S(word)) = sscanf(self, line, b"%*s %s").into_iter().next() {
                    v.xform = word;
                }
            }
        }
        if given.iter().all(|&g| g) {
            return Some(v);
        }
        self.cor_fail(codes::BAD_FILE, "missing fields in file ", file, ":");
        for (w, _) in REQUIRED.iter().zip(given).filter(|(_, g)| !g) {
            self.error_printf(codes::BAD_FILE, format!("  {w} field missing").as_bytes());
        }
        None
    }

    /// A required field met: without its number FreeSurfer counts it as given (FS-657).
    fn cor_given(&mut self, given: &mut [bool; 13], k: usize, number: bool) {
        if !number && !given[k] {
            self.note(
                &FS_657,
                format!(
                    "a COR header's {} field without its number read as 0 (FreeSurfer: memory contents)",
                    REQUIRED[k]
                ),
            );
        }
        given[k] = true;
    }

    /// The flip line: its number eleven characters in, then degrees to radians (FS-658).
    fn cor_flip(&mut self, v: &mut Info, line: &[u8], buffer: &[u8]) {
        let number = |p: &mut Process, text: &[u8]| match sscanf(p, text, b"%f").first() {
            Some(Got::F(v)) => Some(*v),
            _ => None,
        };
        let number = if line.len() >= FLIP_AT {
            number(self, &line[FLIP_AT..])
        } else if self.mode().reproduce() {
            let left = buffer.get(FLIP_AT..).unwrap_or_default();
            self.note(
                &FS_658,
                "a COR header's short flip line: its number read from what an earlier line left, as in FreeSurfer (memory contents beyond: none)",
            );
            number(self, cstr(left))
        } else {
            self.note(
                &FS_658,
                "a COR header's short flip line: no number (FreeSurfer reads an earlier line's bytes, or memory contents)",
            );
            None
        };
        let angle = widen(number.unwrap_or(v.flip));
        v.flip = narrow((2.0 * std::f64::consts::PI * angle) / 360.0);
    }

    /// The transform a header names (FS-672).
    fn cor_transform(&mut self, m: &mut Mri, name: &[u8], word: &[u8]) {
        let mut file = if word.starts_with(b"/") || (cfg!(windows) && has_folder(word)) {
            word.to_vec()
        } else {
            let mut f = [name, b"/", word].concat();
            if f.len() >= STRLEN {
                f.truncate(STRLEN - 1);
                self.put_err(b"corRead: Truncation on line 1699\n");
            }
            f
        };
        let exists = |n: &[u8]| std::fs::metadata(path_of(n)).is_ok();
        if !exists(&file) {
            let other = [name, b"/../transforms/talairach.xfm"].concat();
            if !exists(&other) {
                let mut b = b"can't find talairach file '".to_vec();
                b.extend_from_slice(&other);
                b.extend_from_slice(b"'\n");
                self.put_out(&b);
                m.transform_fname = file;
                return;
            }
            file = other;
        }
        let read = self.input_transform_file(&file);
        m.free_transform = 1;
        if read.status.is_err() {
            self.note(
                &FS_672,
                "a COR volume's transform that does not load: none (FreeSurfer frees one never written)",
            );
            self.cor_fail(codes::BAD_FILE, "error loading transform from ", &file, "");
            m.transform_fname.clear();
            return;
        }
        m.transform = read.transform.as_ref().and_then(minc_transform);
        if self.gdiag & DIAG_VERBOSE != 0 {
            let b = [b"INFO: loaded talairach xform : ", &file[..], b"\n"].concat();
            self.put_err(&b);
        }
        m.transform_fname = file;
    }

    /// The slices' voxels; `false` after an error.
    fn cor_slices(&mut self, m: &mut Mri, folder: &[u8]) -> bool {
        let g = &m.geom;
        let slice = g.width.max(0) as usize * g.height.max(0) as usize;
        let first = m.imnr0;
        let mut voxels = m.voxels.take().unwrap_or_default();
        let one = |k: usize, to: &mut [u8]| -> Result<(), &'static str> {
            let Ok(mut fp) = CFile::open(&slice_name(folder, first.wrapping_add(k as i32)), b"rb")
            else {
                return Err("corRead(): can't open file ");
            };
            if fp.read_bytes(to).0 < to.len() {
                return Err("corRead(): error reading from file ");
            }
            Ok(())
        };
        let threads = self.io.threads;
        let mut done = false;
        if threads > 1 && slice > 0 {
            // the files on several threads; an error is told by the loop below, in its order
            let pieces = Mutex::new(voxels.chunks_exact_mut(slice).enumerate());
            let failed = AtomicBool::new(false);
            let one = |k: usize, to: &mut [u8]| {
                let name = slice_name(folder, first.wrapping_add(k as i32));
                CFile::open(&name, b"rb").is_ok_and(|mut fp| fp.read_bytes(to).0 == to.len())
            };
            on_threads(threads, &|| {
                while !failed.load(Ordering::Relaxed) {
                    let next = pieces.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some((k, to)) = next else { return };
                    if !one(k, to) {
                        failed.store(true, Ordering::Relaxed);
                    }
                }
            });
            done = !failed.into_inner();
        }
        let mut failed = None;
        if !done {
            for (k, to) in voxels.chunks_exact_mut(slice.max(1)).enumerate() {
                if let Err(what) = one(k, to) {
                    failed = Some((what, slice_name(folder, first.wrapping_add(k as i32))));
                    break;
                }
            }
        }
        m.voxels = Some(voxels);
        let Some((what, name)) = failed else {
            return true;
        };
        self.cor_fail(codes::BAD_FILE, what, &name, "");
        false
    }

    // ---- writing -------------------------------------------------------------------------------

    /// `corWrite(mri, name)` (§104): the status.
    pub fn cor_write(&mut self, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
        let name = cstr(name);
        let (parm, bad) = (codes::BAD_PARM, codes::BAD_FILE);
        if !m.has_voxels() {
            let t = "corWrite(): mri structure to be written contains no voxel data";
            return Ok(self.cor_fail(parm, t, b"", ""));
        }
        let g = &m.geom;
        let (w, h, d) = (g.width, g.height, g.depth);
        let whole = |n: i32| n.to_string();
        let real = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%g", widen(v))).into_owned();
        for (what, odd, n, usual) in [
            ("imnr0", m.imnr0 != 1, whole(m.imnr0), 1),
            ("imnr1", m.imnr1 != 256, whole(m.imnr1), 256),
            ("type", m.kind != types::UCHAR, whole(m.kind), 0),
            ("width", w != 256, whole(w), 256),
            ("height", h != 256, whole(h), 256),
            ("thick", m.thick != 1.0, real(m.thick), 1),
            ("ps", m.ps != 1.0, real(m.ps), 1),
        ] {
            if odd {
                self.put_out(
                    format!(
                        "non-standard value for {what} ({n}, usually {usual}) in volume structure\n"
                    )
                    .as_bytes(),
                );
            }
        }
        let own = self.mode().reproduce();
        if m.kind != types::UCHAR {
            if !own {
                self.note(
                    &FS_659,
                    "a volume that is not 8-bit written as COR: refused (FreeSurfer writes the first bytes of each row)",
                );
                let t = format!(
                    "corWrite(): COR slices hold bytes; the volume's type is {}",
                    m.kind
                );
                return Ok(self.cor_fail(parm, &t, b"", ""));
            }
            self.note(
                &FS_659,
                "a volume that is not 8-bit written as COR: the first bytes of each row, as in FreeSurfer",
            );
        }
        let count = i64::from(m.imnr1) - i64::from(m.imnr0) + 1;
        if count > i64::from(d) {
            if !own {
                self.note(
                    &FS_660,
                    "more COR slices asked for than the volume has: refused (FreeSurfer writes the next frames', then crashes)",
                );
                let t = format!(
                    "corWrite(): imnr0 {} to imnr1 {} asks for {count} slices; the volume has {d}",
                    m.imnr0, m.imnr1
                );
                return Ok(self.cor_fail(parm, &t, b"", ""));
            }
            self.note(
                &FS_660,
                "more COR slices asked for than the volume has: the next frames' slices, as in FreeSurfer",
            );
        }
        let folder = if name.last().is_some_and(|&b| is_separator(b)) {
            name.to_vec()
        } else {
            [name, b"/"].concat()
        };
        if let Err(e) = std::fs::create_dir(path_of(&folder)) {
            self.errno = super::errno_of(&e);
            if self.errno != super::errno::EEXIST {
                let b = [b"ERROR: creating directory ", &folder[..], b"\n"].concat();
                self.put_out(&b);
                let text = strerror(self.errno) + "\n";
                self.put_err(text.as_bytes());
                return Ok(1);
            }
        }
        match std::fs::metadata(path_of(name)) {
            Err(_) => return Ok(self.cor_fail(bad, "corWrite(): can't stat ", name, "")),
            Ok(md) if !md.is_dir() => {
                return Ok(self.cor_fail(bad, "corWrite(): ", name, " isn't a directory"));
            }
            Ok(_) => {}
        }
        let status = self.cor_write_info(m, &[&folder[..], b"COR-.info"].concat());
        if status != 0 {
            return Ok(status);
        }
        let voxels = m.voxels.as_deref().unwrap_or_default();
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        // a tensor volume's rows are all at its first voxel (FS-166)
        let step = if m.kind == types::TENSOR {
            0
        } else {
            w * m.bytes_per_vox as usize
        };
        let mut bytes = vec![0u8; if step == w { 0 } else { w * h }];
        for k in 0..count.max(0) {
            let file = slice_name(&folder, m.imnr0.wrapping_add(k as i32));
            let Ok(mut fp) = CFile::open(&file, b"wb") else {
                let t = "corWrite(): can't open file ";
                return Ok(self.cor_fail(bad, t, &file, " for writing"));
            };
            let at = k as usize * h * step;
            let Some(rows) = voxels.get(at..at + (h * step).max(w * h.min(1))) else {
                // past the last frame's slices
                self.flush();
                return Err(Stop::Exit(139));
            };
            let rows = if step == w {
                rows
            } else {
                for (y, to) in bytes.chunks_exact_mut(w.max(1)).enumerate() {
                    to.copy_from_slice(&rows[y * step..][..w]);
                }
                &bytes
            };
            if fp.write_bytes(rows).1.is_some() {
                let _ = fp.close();
                let t = "corWrite(): error writing to file ";
                return Ok(self.cor_fail(bad, t, &file, " "));
            }
            let _ = fp.close();
        }
        Ok(0)
    }

    fn cor_write_info(&mut self, m: &Mri, file: &[u8]) -> i32 {
        let Ok(mut fp) = CFile::open(file, b"w") else {
            let t = "corWrite(): can't open file ";
            return self.cor_fail(codes::BAD_FILE, t, file, " for writing");
        };
        let g = &m.geom;
        let mut b = format!(
            "imnr0 {}\nimnr1 {}\nptype 2\nx {}\ny {}\n",
            m.imnr0, m.imnr1, g.width, g.height
        )
        .into_bytes();
        let mut line = |name: &str, form: &[u8], values: &[f64]| {
            b.extend_from_slice(name.as_bytes());
            for &v in values {
                b.push(b' ');
                b.extend_from_slice(&sprintf_f64(form, v));
            }
            b.push(b'\n');
        };
        let km = |v: f32| widen(v) / 1000.0;
        line("fov", b"%g", &[km(m.fov)]);
        line("thick", b"%g", &[km(g.zsize)]);
        line("psiz", b"%g", &[km(g.xsize)]);
        line("locatn", b"%g", &[0.0]);
        for (n, v) in [
            ("strtx", m.xstart),
            ("endx", m.xend),
            ("strty", m.ystart),
            ("endy", m.yend),
            ("strtz", m.zstart),
            ("endz", m.zend),
        ] {
            line(n, b"%g", &[km(v)]);
        }
        for (n, v) in [("tr", m.tr), ("te", m.te), ("ti", m.ti)] {
            line(n, b"%f", &[widen(v)]);
        }
        let degrees = (360.0 * m.flip_angle) / (2.0 * std::f64::consts::PI);
        line("flip angle", b"%f", &[degrees]);
        line("ras_good_flag", b"%.0f", &[f64::from(g.ras_good_flag)]);
        for (n, v) in [
            ("x_ras", g.x),
            ("y_ras", g.y),
            ("z_ras", g.z),
            ("c_ras", g.c),
        ] {
            line(n, b"%f", &v.map(widen));
        }
        if !cstr(&m.transform_fname).is_empty() {
            b.extend_from_slice(b"xform ");
            b.extend_from_slice(cstr(&m.transform_fname));
            b.push(b'\n');
        }
        fp.write_bytes(&b);
        let _ = fp.close();
        0
    }
}
