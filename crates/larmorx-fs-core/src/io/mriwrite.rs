// SPDX-License-Identifier: Apache-2.0
//! A volume written by its name (§84: `MRIwrite`, one volume or several, `MRIwriteType`) and one
//! frame of it (§88: `MRIwriteFrame`), with the b-values and gradients beside the file. FS-432 and
//! FS-438. The writers built so far: MGH and MGZ ([`super::mghwrite`]), NIfTI files and pairs
//! ([`super::niiwrite`]), ANALYZE pairs and series ([`super::analyzewrite`]), COR folders
//! ([`super::cor`]), bshort and bfloat volumes ([`super::bvolume`]); a name or a type of another format is
//! refused with a message of larmorx's own.

use larmorx_core::defects::{FS_432, FS_438};

use super::format::{cstr, ftype, type_to_string};
use crate::files::path_of;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};

/// FreeSurfer's buffer for the names of several volumes (FS-432).
const NAME_BUFFER: usize = 1024;

/// The name of the volume at `place` of several (§84): the last dot before the first `.gz` (which
/// stays with the extension) parts the stem from the extension; the volume's own suffix, or `_<n>`.
fn name_of_several(name: &[u8], suffix: Option<&[u8]>, place: usize) -> Vec<u8> {
    let head = name
        .windows(3)
        .position(|w| w == b".gz")
        .unwrap_or(name.len());
    let (stem, ext) = match name[..head].iter().rposition(|&b| b == b'.') {
        Some(dot) => (&name[..dot], &name[dot + 1..]),
        None => (name, &b"(null)"[..]),
    };
    let mut out = stem.to_vec();
    match suffix {
        Some(s) => out.extend_from_slice(cstr(s)),
        None => out.extend_from_slice(format!("_{place}").as_bytes()),
    }
    out.push(b'.');
    out.extend_from_slice(ext);
    out
}

impl Process {
    /// The threads a volume's voxels are read and written on (1 at the start; FreeSurfer uses one). The volumes,
    /// the files, the messages and the errors are the same for every count.
    pub fn set_io_threads(&mut self, threads: usize) {
        self.io.threads = threads.max(1);
    }

    /// The threads a program was given ([`Process::set_io_threads`]).
    pub fn io_threads(&self) -> usize {
        self.io.threads.max(1)
    }

    /// A volume's file just opened: by default a large compressed one is written quickly, its compressed bytes
    /// not zlib's; with `reproduce` they are FreeSurfer's.
    pub(super) fn volume_file(&self, m: &Mri, fp: &mut super::ZnzFile) {
        if !self.mode().reproduce() {
            let bytes = m.voxels.as_ref().map_or(0, |v| v.len() as u64);
            fp.expect(bytes, self.io.threads);
        }
    }

    /// The format of a name to be written (§84), or the error's status.
    fn format_to_write(&mut self, name: &[u8]) -> Result<i32, i32> {
        let kind = self.mri_identify(name);
        if kind != ftype::UNKNOWN {
            return Ok(kind);
        }
        self.errno = 0;
        let mut m = b"unknown file type for file (".to_vec();
        m.extend_from_slice(name);
        m.push(b')');
        Err(self.error_return(codes::BAD_PARM, codes::BAD_PARM, &m))
    }

    /// `MRIwrite(mri, name, NULL, intent)` (§84), or with a list of one volume, after FreeSurfer's
    /// licence check (the caller's): the status. By default a compressed file of a megabyte of voxels
    /// or more holds the same data as FreeSurfer's in other compressed bytes, written several times faster (with
    /// `reproduce` the bytes are FreeSurfer's).
    pub fn mri_write(&mut self, m: &mut Mri, name: &[u8], intent: i32) -> Result<i32, Stop> {
        let name = cstr(name);
        match self.format_to_write(name) {
            Ok(kind) => self.mri_write_type(m, name, kind, intent),
            Err(status) => Ok(status),
        }
    }

    /// `MRIwrite(mri, name, several, intent)` (§84) with a list of two volumes or more, each under
    /// its own name: the last one's status. (A list of one is [`Process::mri_write`].)
    pub fn mri_write_several(
        &mut self,
        several: &mut [Mri],
        name: &[u8],
        intent: i32,
    ) -> Result<i32, Stop> {
        let name = cstr(name);
        if let [m] = several {
            return self.mri_write(m, name, intent);
        }
        let kind = match self.format_to_write(name) {
            Ok(kind) => kind,
            Err(status) => return Ok(status),
        };
        let mut status = 0;
        for (i, m) in several.iter_mut().enumerate() {
            let each = name_of_several(name, m.fname_suffix.as_deref(), i);
            if each.len() >= NAME_BUFFER {
                self.note(
                    &FS_432,
                    "a name of 1,024 bytes or more for one of several volumes used whole (FreeSurfer writes past its buffer)",
                );
            }
            status = self.mri_write_type(m, &each, kind, intent)?;
        }
        Ok(status)
    }

    /// `MRIwriteType(mri, name, type, intent)` (§84): the status.
    pub fn mri_write_type(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        kind: i32,
        intent: i32,
    ) -> Result<i32, Stop> {
        let name = cstr(name);
        if kind != ftype::COR {
            match std::fs::metadata(path_of(name)) {
                Ok(md) if md.is_dir() => {
                    self.errno = 0;
                    let mut t = b"MRIwriteType(): ".to_vec();
                    t.extend_from_slice(name);
                    t.extend_from_slice(
                        format!(
                            " is an existing directory. (type={kind})\n{:16}A filename should be specified instead.",
                            ""
                        )
                        .as_bytes(),
                    );
                    return Ok(self.error_return(codes::BAD_FILE, codes::BAD_FILE, &t));
                }
                Ok(_) => {}
                Err(e) => self.errno = super::errno_of(&e),
            }
        }
        let status = self.write_format(m, name, kind, intent)?;
        if status == 0 && m.bvals.is_some() {
            self.write_beside(m, name);
        }
        Ok(status)
    }

    /// The format's own writer, or the refusal of a format without one.
    fn write_format(
        &mut self,
        m: &mut Mri,
        name: &[u8],
        kind: i32,
        intent: i32,
    ) -> Result<i32, Stop> {
        let refused = match kind {
            ftype::MGH => return self.mgh_write(m, name, -1, intent),
            ftype::NII => return self.nii_write(m, name, intent),
            ftype::NIFTI1 => return self.nifti1_write(m, name),
            ftype::COR => return self.cor_write(m, name),
            ftype::BSHORT => return self.bvolume_write(m, name, types::SHORT),
            ftype::BFLOAT => return self.bvolume_write(m, name, types::FLOAT),
            ftype::BHDR => return self.bhdr_write(m, name),
            ftype::ANALYZE => return self.analyze_write(m, name),
            ftype::ANALYZE4D => return self.analyze_write_4d(m, name),
            ftype::IMAGE if m.geom.depth != 1 => {
                let mut t = b"MRIwriteType(".to_vec();
                t.extend_from_slice(name);
                t.extend_from_slice(b"): image files cannnot have depth > 1\n");
                self.error_exit(codes::BAD_PARM, &t)?;
                return Ok(codes::BAD_PARM);
            }
            ftype::MORPH | ftype::ITK_MORPH if m.nframes != 3 => {
                let what = if kind == ftype::MORPH {
                    "gcam"
                } else {
                    "itk warp"
                };
                let t = format!(
                    "MRIwriteType: {what} - input mri must have 3 frames, not {}",
                    m.nframes
                );
                return Ok(self.error_return(-1, codes::UNSUPPORTED, t.as_bytes()));
            }
            ftype::MORPH => return self.morph_of_volume_write(m, name),
            ftype::GENESIS => "GENESIS",
            ftype::GE_LX => "GE LX",
            ftype::SIEMENS => "SIEMENS",
            ftype::SDT => "SDT",
            ftype::OTL => "OTL",
            ftype::RAW => "RAW",
            ftype::SIGNA => "SIGNA",
            ftype::DICOM => "DICOM",
            ftype::SIEMENS_DICOM => "SIEMENS DICOM",
            ftype::BRUKER => "BRUKER",
            ftype::XIMG => "XIMG",
            ftype::MINC
            | ftype::BRIK
            | ftype::GDF
            | ftype::NRRD
            | ftype::GIFTI
            | ftype::IMAGE
            | ftype::ITK_MORPH => {
                self.errno = 0;
                let mut t = b"MRIwriteType(): larmorx does not write ".to_vec();
                t.extend_from_slice(type_to_string(kind));
                t.extend_from_slice(b" files yet: ");
                t.extend_from_slice(name);
                return Ok(self.error_return(codes::UNSUPPORTED, codes::UNSUPPORTED, &t));
            }
            _ => {
                self.errno = 0;
                return Ok(self.error_return(
                    codes::BAD_PARM,
                    codes::BAD_PARM,
                    b"MRIwriteType(): code inconsistency (file type recognized but not caught)",
                ));
            }
        };
        self.errno = 0;
        let t = format!("MRIwriteType(): writing of {refused} file type not supported");
        Ok(self.error_return(codes::BAD_PARM, codes::BAD_PARM, t.as_bytes()))
    }

    /// The b-values and gradients beside a written volume (§84 step 4).
    fn write_beside(&mut self, m: &Mri, name: &[u8]) {
        let Some(stem) = self.id_stem_from_name(name) else {
            return;
        };
        self.put_out(b"Saving bvals and bvecs\n");
        self.dti_write_bvalues(m.bvals.as_ref(), &[&stem, &b".bvals"[..]].concat());
        let space: &[u8] = match m.bvec_space {
            1 => b".scanner_space.bvecs",
            2 => b".voxel_space.bvecs",
            _ => b".unknown_space.bvecs",
        };
        self.dti_write_bvectors(m.bvecs.as_ref(), &[&stem, space].concat());
    }

    /// `MRIwriteFrame(mri, name, frame)` (§88): the frame as a volume of its own, written by its
    /// name; the status (FS-438).
    pub fn mri_write_frame(&mut self, m: &Mri, name: &[u8], frame: i32) -> Result<i32, Stop> {
        if frame >= m.nframes {
            let t = format!(
                "MRIwriteFrame({frame}) - frame out of bounds ({})",
                m.nframes
            );
            self.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        let g = &m.geom;
        let (w, h, d) = (g.width, g.height, g.depth);
        let mut one = self.mri_alloc_sequence(w, h, d, m.kind, 1)?;
        self.mri_copy_header(m, Some(&mut one))?;
        self.copy_pulse_parameters(m, &mut one);
        // a value read and stored again is the same one for the types a float holds
        let whole = matches!(
            m.kind,
            types::UCHAR | types::SHORT | types::USHRT | types::FLOAT
        );
        let bytes = one.bytes_total as usize;
        let at = usize::try_from(frame)
            .ok()
            .and_then(|f| f.checked_mul(bytes));
        match (m.voxels.as_deref(), at) {
            (Some(v), Some(at)) if whole && v.len() >= at + bytes => {
                one.voxels = Some(v[at..at + bytes].to_vec());
            }
            _ => {
                for z in 0..d {
                    for y in 0..h {
                        for x in 0..w {
                            let v = self.mri_get_vox_val(m, x, y, z, frame, 0)?;
                            self.mri_set_vox_val(&mut one, x, y, z, 0, v, 0)?;
                        }
                    }
                }
            }
        }
        let status = self.mri_write(&mut one, name, -1)?;
        if status == 0 {
            return Ok(0);
        }
        if self.mode().reproduce() {
            self.note(
                &FS_438,
                "a frame that could not be written gives the status 0, as in FreeSurfer",
            );
            return Ok(0);
        }
        self.note(
            &FS_438,
            "a frame that could not be written gives the write's status (FreeSurfer: 0)",
        );
        Ok(status)
    }
}
