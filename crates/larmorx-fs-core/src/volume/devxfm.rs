// SPDX-License-Identifier: Apache-2.0
//! `DevolveXFMWithSubjectsDir` and `DevolveXFM` (spec §63): a subject's transform made to work
//! with tkregister's coordinates, `XFM (N inv(T))`, from the subject's original volume's header
//! (`specs/freesurfer-io.md`'s header alone: `orig.mgz`, `orig.mgh` or the slice folder `orig`) and its
//! transform (`LTAreadEx`). FS-887 for paths of 2,000 bytes or more.

use larmorx_core::defects::FS_887;

use super::ltaread::{FileSystem, TransformInputs};
use crate::io::ftype;
use crate::maths::matrix::Matrix;
use crate::maths::{Output, Returned};
use crate::mri::Mri;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::lta::lta_type;
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};

/// The longest path FreeSurfer builds without writing past its buffer (bytes, with the NUL).
const PATH_BUFFER: usize = 2000;

impl Process {
    /// FS-887 (both modes): a path of 2,000 bytes or more ends the program.
    fn devxfm_path(&mut self, path: &[u8]) -> Result<(), Stop> {
        if path.len() >= PATH_BUFFER {
            self.note(
                &FS_887,
                format!("DevolveXFM: a path of {} bytes: the program ended (FreeSurfer writes past its 2,000 bytes)", path.len()),
            );
            self.error_exit(
                codes::BAD_PARM,
                format!(
                    "DevolveXFM: a path of {} bytes (FreeSurfer writes past its buffer here)\n",
                    path.len()
                )
                .as_bytes(),
            )?;
        }
        Ok(())
    }

    /// `DevolveXFM(subject, XFM, xfmname)` (§63): [`Process::devolve_xfm_with_subjects_dir`]
    /// without a subjects' folder.
    pub fn devolve_xfm(
        &mut self,
        subject: &[u8],
        xfm: Option<&mut Matrix>,
        xfmname: Option<&[u8]>,
    ) -> Result<Returned<Matrix>, Stop> {
        self.devolve_xfm_with_subjects_dir(subject, xfm, xfmname, None)
    }

    /// `DevolveXFMWithSubjectsDir(subject, XFM, xfmname, sdir)` (§63) on the file system:
    /// [`Process::devolve_xfm_from`].
    pub fn devolve_xfm_with_subjects_dir(
        &mut self,
        subject: &[u8],
        xfm: Option<&mut Matrix>,
        xfmname: Option<&[u8]>,
        sdir: Option<&[u8]>,
    ) -> Result<Returned<Matrix>, Stop> {
        self.devolve_xfm_from(subject, xfm, xfmname, sdir, &mut FileSystem)
    }

    /// `DevolveXFMWithSubjectsDir(subject, XFM, xfmname, sdir)` (§63), the folders and files read
    /// through `inputs`: the subject's original volume's header (`orig.mgz`, `orig.mgh`, the
    /// slice folder `orig`), the transform read (made coronal RAS when voxel-to-voxel) unless
    /// given, then `XFM (N inv(T))`. Nothing (after its line on standard output) where a step
    /// fails.
    pub fn devolve_xfm_from(
        &mut self,
        subject: &[u8],
        xfm: Option<&mut Matrix>,
        xfmname: Option<&[u8]>,
        sdir: Option<&[u8]>,
        inputs: &mut dyn TransformInputs,
    ) -> Result<Returned<Matrix>, Stop> {
        let sd = match sdir {
            Some(s) => s.to_vec(),
            None => match self.env.get("SUBJECTS_DIR") {
                Some(s) => s.to_vec(),
                None => {
                    self.put_out(b"ERROR: SUBJECTS_DIR not defined\n");
                    return Ok(Returned::Nothing);
                }
            },
        };
        let mut base = sd.clone();
        base.push(b'/');
        base.extend_from_slice(subject);
        self.devxfm_path(&base)?;
        if !inputs.is_dir(&base) {
            let mut b = b"ERROR: cannot find subject ".to_vec();
            b.extend_from_slice(subject);
            b.extend_from_slice(b" in ");
            b.extend_from_slice(&sd);
            b.push(b'\n');
            self.put_out(&b);
            return Ok(Returned::Nothing);
        }
        let mut orig = base.clone();
        orig.extend_from_slice(b"/mri/orig");
        self.devxfm_path(&orig)?;
        let show = self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0;
        let mut header: Option<Mri> = None;
        for ext in [&b".mgz"[..], b".mgh"] {
            let mut name = orig.clone();
            name.extend_from_slice(ext);
            if show {
                let mut b = b"Trying ".to_vec();
                b.extend_from_slice(&name);
                b.push(b'\n');
                self.put_out(&b);
            }
            if let Err(e) = inputs.opens(&name) {
                self.errno = e;
                continue;
            }
            if let Some(m) = inputs.volume_header(self, &name, ftype::MGH)? {
                header = Some(m);
                break;
            }
        }
        if header.is_none() {
            if show {
                let mut b = b"Trying ".to_vec();
                b.extend_from_slice(&orig);
                b.push(b'\n');
                self.put_out(&b);
            }
            if inputs.is_dir(&orig) {
                header = inputs.volume_header(self, &orig, ftype::COR)?;
            }
        }
        let Some(header) = header else {
            let mut b = b"ERROR: could not read header for ".to_vec();
            b.extend_from_slice(&orig);
            b.push(b'\n');
            self.put_out(&b);
            return Ok(Returned::Nothing);
        };
        // the transform, unless given
        let mut own: Option<Matrix> = None;
        if xfm.is_none() {
            let mut path = base.clone();
            path.extend_from_slice(b"/mri/transforms/");
            path.extend_from_slice(xfmname.unwrap_or(b"talairach.xfm"));
            self.devxfm_path(&path)?;
            if let Err(e) = inputs.opens(&path) {
                self.errno = e;
                let mut b = b"ERROR: could not open ".to_vec();
                b.extend_from_slice(&path);
                b.extend_from_slice(b" for reading \n");
                self.put_out(&b);
                return Ok(Returned::Nothing);
            }
            let Some(mut lta) = self.lta_read_ex(&path, inputs)? else {
                let mut b = b"ERROR: reading ".to_vec();
                b.extend_from_slice(&path);
                b.push(b'\n');
                self.put_out(&b);
                return Ok(Returned::Nothing);
            };
            if lta.kind == lta_type::LINEAR_VOX_TO_VOX {
                self.lta_voxel_transform_to_coronal_ras_transform(&mut lta)?;
            }
            if lta.xforms.is_empty() {
                self.lta_fs504("DevolveXFM", "a transform file without transforms")?;
                return Ok(Returned::Nothing);
            }
            own = match self.matrix_copy(lta.xforms[0].m_l.as_ref(), Output::New)? {
                Returned::New(m) => Some(m),
                _ => None,
            };
        }
        let n = self.extract_i_to_r(&header.geom)?;
        let t = self.vox2ras_tkreg(&header.geom)?;
        let ti = match self.matrix_inverse(Some(&t), None)? {
            Returned::New(m) => Some(m),
            _ => None,
        };
        let nt = match self.matrix_multiply(Some(&n), ti.as_ref(), None)? {
            Returned::New(m) => Some(m),
            _ => None,
        };
        match xfm {
            Some(x) => {
                let cur = x.clone();
                match self.matrix_multiply(Some(&cur), nt.as_ref(), Some(x))? {
                    Returned::Nothing => Ok(Returned::Nothing),
                    _ => Ok(Returned::Output),
                }
            }
            None => {
                let Some(mut x) = own else {
                    return Ok(Returned::Nothing);
                };
                let cur = x.clone();
                match self.matrix_multiply(Some(&cur), nt.as_ref(), Some(&mut x))? {
                    Returned::Nothing => Ok(Returned::Nothing),
                    _ => Ok(Returned::New(x)),
                }
            }
        }
    }
}
