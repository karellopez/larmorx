// SPDX-License-Identifier: Apache-2.0
//! Registration files (§46): `regio_read_register` of an `.lta` (the array read by fs.volume's
//! reader, `specs/freesurfer-volume.md` §21) or of tkregister's `register.dat`
//! ([`RegisterRead`]). FS-258.

use larmorx_core::defects::FS_258;

use super::format::{cstr, extension};
use crate::maths::Returned;
use crate::maths::matrix::Matrix;
use crate::mri::lta::{Lta, lta_type};
use crate::process::{Process, Stop};
use crate::volume::ltaread::{FileSystem, RegisterRead};

impl Process {
    /// `regio_read_register(name, ...)` (§46): 0, or 1 after its messages; what it read before a
    /// failure in `got`.
    pub fn read_register(&mut self, name: &[u8], got: &mut RegisterRead) -> Result<i32, Stop> {
        let name = cstr(name);
        if !extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"lta")) {
            return Ok(self.regio_read_text(name, &mut FileSystem, got));
        }
        self.put_out(b"regio_read_register: loading lta\n");
        let Some(lta) = self.lta_read_ex(name, &mut FileSystem)? else {
            return Ok(1);
        };
        got.subject = Some(if lta.subject.is_empty() {
            b"subject-unknown".to_vec()
        } else {
            lta.subject.clone()
        });
        got.intensity = Some(lta.fscale);
        let (inplane, betplane) = match lta.xforms.first() {
            Some(t) => (t.src.xsize, t.src.zsize),
            None => {
                self.note(
                    &FS_258,
                    "an .lta without transforms: its resolutions 0 (FreeSurfer's are memory contents)",
                );
                (0.0, 0.0)
            }
        };
        got.inplane = Some(inplane);
        got.betplane = Some(betplane);
        got.method = Some(0);
        got.matrix = self.lta_tkregister(&lta)?;
        Ok(0)
    }

    fn product(&mut self, a: Option<&Matrix>, b: Option<&Matrix>) -> Result<Option<Matrix>, Stop> {
        Ok(match self.matrix_multiply(a, b, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        })
    }

    fn inverse(&mut self, a: Option<&Matrix>) -> Result<Option<Matrix>, Stop> {
        Ok(match self.matrix_inverse(a, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        })
    }

    /// An array's tkregister matrix (observed: `rrr` on `.lta` files, bit for bit): a
    /// `register.dat`'s own; else, with `V` its voxel-to-voxel matrix (a RAS-to-RAS matrix `M`:
    /// `(inv(S_dst) M) S_src`), `(T_src inv(V)) inv(T_dst)` of the volumes' scanner matrices `S`
    /// and tkregister matrices `T`. Another type: a line on standard output and none.
    fn lta_tkregister(&mut self, lta: &Lta) -> Result<Option<Matrix>, Stop> {
        let Some(t) = lta.xforms.first() else {
            return Ok(None);
        };
        let v = match lta.kind {
            lta_type::REGISTER_DAT => return Ok(t.m_l.clone()),
            lta_type::LINEAR_VOX_TO_VOX => t.m_l.clone(),
            lta_type::LINEAR_RAS_TO_RAS => {
                let (src, dst) = (self.extract_i_to_r(&t.src)?, self.extract_i_to_r(&t.dst)?);
                let back = self.inverse(Some(&dst))?;
                let a = self.product(back.as_ref(), t.m_l.as_ref())?;
                self.product(a.as_ref(), Some(&src))?
            }
            k => {
                self.put_out(
                    format!("ERROR: TransformLTA2RegDat(): type = {k}, must be 1 or 0 or 14\n")
                        .as_bytes(),
                );
                return Ok(None);
            }
        };
        let back = self.inverse(v.as_ref())?;
        let (src, dst) = (self.vox2ras_tkreg(&t.src)?, self.vox2ras_tkreg(&t.dst)?);
        let a = self.product(Some(&src), back.as_ref())?;
        let to = self.inverse(Some(&dst))?;
        self.product(a.as_ref(), to.as_ref())
    }
}
