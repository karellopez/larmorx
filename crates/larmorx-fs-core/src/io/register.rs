// SPDX-License-Identifier: Apache-2.0
//! Registration files (§46): `regio_read_register` of an `.lta` (the array read by fs.volume's
//! reader, `specs/freesurfer-volume.md` §21) or of tkregister's `register.dat`
//! ([`RegisterRead`]). FS-258.

use larmorx_core::defects::FS_258;

use super::format::{cstr, extension};
use crate::mri::lta::lta_type;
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
        let Some(mut lta) = self.lta_read_ex(name, &mut FileSystem)? else {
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
        if !lta.xforms.is_empty() {
            self.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
            got.matrix = lta.xforms[0].m_l.clone();
        }
        Ok(0)
    }
}
