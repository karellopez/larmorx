// SPDX-License-Identifier: Apache-2.0
//! What `tkregister2_cmdl` writes (`specs/tkregister2_cmdl.md` §6), in FreeSurfer's order.

use larmorx_core::defects::{FS_1772, FS_1781, FS_1783, FS_1786, FS_1788, FS_1789};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{file_exists, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::io::regfile::RegisterInfo;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, VolGeom};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::transform::inverse;

use super::{CRASHED, Pair, Run, Talairach, chain, print, refuse, say, told};

/// What a file's name may be long in FreeSurfer's writers.
const PATH: usize = 1023;

pub(super) fn ends(name: &[u8], end: &[u8]) -> bool {
    extension(name).is_some_and(|e| e.eq_ignore_ascii_case(end))
}

/// A text file written whole, or its error.
fn save(p: &mut Process, name: &[u8], text: &[u8]) -> Result<(), i32> {
    std::fs::write(path_of(name), text).map_err(|e| {
        p.errno = errno_of(&e);
        p.errno
    })
}

/// `--det`'s file.
pub(super) fn determinant(p: &mut Process, name: &[u8], d: f64) -> Result<(), Stop> {
    let text = [&sprintf_f64(b"%f", d)[..], b"\n"].concat();
    if save(p, name, &text).is_err() {
        if told(p, &FS_1781, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        return Err(refuse(
            p,
            &[b"ERROR: cannot open ", name, b" for writing"].concat(),
        ));
    }
    Ok(())
}

/// Rows of numbers, each number with its format.
fn rows(m: &Matrix, n: i32, format: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for r in 1..=n {
        for c in 1..=4 {
            out.extend_from_slice(&sprintf_f64(format, f64::from(m.at(r, c))));
        }
        out.push(b'\n');
    }
    out
}

/// A file kept as `<name>~`.
fn kept(p: &mut Process, name: &[u8]) {
    if !file_exists(name) {
        return;
    }
    // (FreeSurfer copies with a command of the shell, which reads such a name otherwise)
    let odd = name
        .iter()
        .any(|c| b" \t\n;&|<>()$`\\\"'*?[]{}#!".contains(c));
    if odd && told(p, &FS_1783, "no copy", "the copy made") {
        let words: Vec<&[u8]> = name
            .split(|c| b" \t\n".contains(c))
            .filter(|w| !w.is_empty())
            .collect();
        if let [_, .., last] = &words[..] {
            p.put_err(&[b"cp: target '", *last, b"~' is not a directory\n"].concat());
        }
        return;
    }
    let copy = [name, b"~"].concat();
    if let Err(e) = std::fs::copy(path_of(name), path_of(&copy)) {
        let why = strerror(errno_of(&e));
        let text = [
            b"cp: cannot create regular file '",
            &copy[..],
            b"': ",
            why.as_bytes(),
            b"\n",
        ];
        p.put_err(&text.concat());
    }
}

impl Run<'_> {
    /// The registration's files: the exit status.
    pub(super) fn write(
        &mut self,
        p: &mut Process,
        pair: &Pair,
        r: &Matrix,
        talairach: Option<&Talairach>,
    ) -> Result<i32, Stop> {
        let o = self.o;
        let mut failed = false;
        if self.facts.sizes[0] < 0.0 {
            self.facts.sizes = [pair.moving.xsize, pair.moving.zsize];
        }
        say(p, &[b"RegMat ---------------------------"]);
        print(p, Some(r));
        if let Some(name) = &o.reg {
            if self.facts.brightness == 0.0 {
                self.facts.brightness = 0.1;
            }
            kept(p, name);
            super::fits(p, name, PATH)?;
            if self.register(p, pair, r, name)? != 0 {
                say(p, &[b"register: ### can't create file ", name]);
                failed = true;
            }
        }
        if let Some(name) = &o.fsl_out {
            failed |= self.fsl(p, pair, r, name)?;
        }
        if let Some(name) = &o.freeview {
            failed |= self.freeview(p, pair, r, name)?;
        }
        if let Some(name) = &o.lta_out
            && self.array(p, pair, r, name)? != 0
        {
            say(p, &[b"register: ### can't create file ", name]);
            failed = true;
        }
        if let Some(name) = &o.xfm_out {
            let d = p.tkreg_to_native(&pair.target, &pair.moving, Some(r))?;
            let mut text = b"MNI Transform File\n% tkregister2\n\nTransform_Type = Linear;\nLinear_Transform =\n".to_vec();
            if let Some(d) = &d {
                text.extend(rows(d, 3, b"%13.8f "));
                text.truncate(text.len() - 1);
                text.extend_from_slice(b";\n");
            }
            failed |= self.unopened(p, name, &text);
        } else if let Some(t) = talairach {
            failed |= self.talairach(p, r, t)?;
        }
        if failed {
            let kept = told(p, &FS_1772, "status 0", "status 1");
            return Ok(i32::from(!kept));
        }
        Ok(0)
    }

    /// A text file, or its message.
    fn unopened(&self, p: &mut Process, name: &[u8], text: &[u8]) -> bool {
        if save(p, name, text).is_err() {
            say(p, &[b"ERROR: cannot open ", name, b" for writing"]);
            return true;
        }
        false
    }

    fn subject(&self) -> Vec<u8> {
        self.o.subject.clone().unwrap_or_default()
    }

    /// An array of the registration, from the movable volume to the target.
    fn as_array(&self, p: &mut Process, pair: &Pair, r: &Matrix) -> Result<Lta, Stop> {
        let mut lta = p.lta_alloc(1, None)?;
        lta.kind = lta_type::REGISTER_DAT;
        lta.subject = self.subject();
        lta.fscale = self.facts.brightness;
        let t = &mut lta.xforms[0];
        t.sigma = 10000.0;
        t.m_l = Some(r.clone());
        t.src = VolGeom {
            valid: 1,
            ..pair.moving.clone()
        };
        t.dst = VolGeom {
            valid: 1,
            ..pair.target.clone()
        };
        Ok(lta)
    }

    /// `--reg`'s file.
    fn register(&self, p: &mut Process, pair: &Pair, r: &Matrix, name: &[u8]) -> Result<i32, Stop> {
        if ends(name, b"lta") || ends(name, b"xfm") {
            let mut lta = self.as_array(p, pair, r)?;
            if ends(name, b"xfm")
                && !told(
                    p,
                    &FS_1789,
                    "no matrix",
                    "the transform between the scanners' coordinates",
                )
            {
                p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
            }
            return p.lta_write(&lta, name);
        }
        let info = RegisterInfo {
            subject: self.o.subject.as_deref(),
            inplane: pair.moving.xsize,
            betplane: pair.moving.zsize,
            intensity: self.facts.brightness,
            method: 0,
        };
        Ok(p.regio_write_register(name, &info, r))
    }

    /// `--ltaout`'s: between voxels.
    fn array(&self, p: &mut Process, pair: &Pair, r: &Matrix, name: &[u8]) -> Result<i32, Stop> {
        super::fits(p, name, PATH)?;
        let mut lta = self.as_array(p, pair, r)?;
        let register = ends(name, b"dat") || ends(name, b"reg");
        let plain = register && !told(p, &FS_1789, "the voxels' matrix", "tkregister's matrix");
        if self.o.lta_out_inverted {
            p.lta_invert(&mut lta, LtaInto::Itself)?;
        }
        if !plain {
            p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
        }
        p.lta_write(&lta, name)
    }

    /// `--fslregout`: whether it could not be written.
    fn fsl(&self, p: &mut Process, pair: &Pair, r: &Matrix, name: &[u8]) -> Result<bool, Stop> {
        super::fsl_files(p);
        let Some(m) = p.tkreg_to_fsl(&pair.target, &pair.moving, Some(r))? else {
            if told(p, &FS_1786, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            return Err(refuse(
                p,
                b"ERROR: the registration has no inverse: no FSL matrix",
            ));
        };
        Ok(self.unopened(p, name, &rows(&m, 4, b"%13.8f ")))
    }

    /// `--freeview`.
    fn freeview(
        &self,
        p: &mut Process,
        pair: &Pair,
        r: &Matrix,
        name: &[u8],
    ) -> Result<bool, Stop> {
        let (t, m) = (&pair.target, &pair.moving);
        let [kt, km] = [t, m].map(|g| p.vox2ras_tkreg(g));
        let [tt, tm] = [t, m].map(|g| p.vox2ras_scanner(g, 0, false));
        let (kt, km, tt, tm) = (kt?, km?, tt?, tm?);
        let from_scanner = inverse(p, Some(&tt))?;
        let to_voxels = inverse(p, Some(&km))?;
        let f = chain(
            p,
            &[
                Some(&kt),
                from_scanner.as_ref(),
                Some(&tm),
                to_voxels.as_ref(),
                Some(r),
            ],
        )?;
        say(p, &[b"FreeView Matrix ---------------------------"]);
        print(p, f.as_ref());
        let mut sizes = self.facts.sizes;
        if self.facts.no_sizes && !told(p, &FS_1788, "sizes of 0", "the movable volume's sizes") {
            sizes = [m.xsize, m.zsize];
        }
        let mut text = [&self.subject()[..], b"\n"].concat();
        for v in [sizes[0], sizes[1], self.facts.brightness] {
            text.extend_from_slice(&sprintf_f64(b"%f\n", f64::from(v)));
        }
        if let Some(f) = &f {
            text.extend(rows(f, 4, b"%e "));
        }
        text.extend_from_slice(b"round\n");
        if save(p, name, &text).is_err() {
            say(p, &[b"register: ### can't create file ", name]);
            return Ok(true);
        }
        say(p, &[b"register: file ", name, b" written"]);
        Ok(false)
    }

    /// The talairach mode's file written back, and the touch file.
    fn talairach(&self, p: &mut Process, r: &Matrix, t: &Talairach) -> Result<bool, Stop> {
        let o = self.o;
        let mut m = Some(r.clone());
        if o.centre_at_zero {
            say(p, &[b"UnZeroing CRAS for fstal output xfm"]);
            m = chain(p, &[Some(r), t.unzero.as_ref()])?;
        }
        kept(p, &t.file);
        let mut failed = false;
        if let Some(m) = &m {
            failed |= p.regio_write_mincxfm(&t.file, m, Some(&t.info)) != 0;
        }
        let folder = [&o.folder()[..], b"/touch"].concat();
        let _ = std::fs::create_dir(path_of(&folder));
        let name = [&folder[..], b"/talairach.tkregister2.touch"].concat();
        let text = [
            b"talairach registration ",
            &t.file[..],
            b" edited by tkregister2\n",
        ]
        .concat();
        if save(p, &name, &text).is_err() {
            if told(p, &FS_1781, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            say(p, &[b"ERROR: cannot open ", &name, b" for writing"]);
            failed = true;
        }
        Ok(failed)
    }
}
