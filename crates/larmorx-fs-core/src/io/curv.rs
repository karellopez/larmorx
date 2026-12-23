// SPDX-License-Identifier: Apache-2.0
//! A surface's value files read as volumes of one row, a number per vertex (`specs/freesurfer-io.md` §119,
//! `MRISreadCurvAsMRI`): `lh.thickness`, `lh.area`, `lh.curv`.

use larmorx_core::defects::FS_49;

use super::cstream::CFile;
use super::slots::Slots;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};

/// The first 3 bytes of a value file.
const MARK: i32 = 0xff_ffff;
/// The intent of a volume of a surface's values (`specs/freesurfer-mri.md` §4).
const SHAPE: i32 = 2;

impl Process {
    /// `MRISreadCurvAsMRI(name, read_volume)`: a value file's numbers, one voxel a vertex. A file without the mark
    /// (the older format, with its numbers in hundredths, too) gives nothing and no message.
    pub fn curv_read(&mut self, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
        let mut fp = match CFile::open_whole(name) {
            Ok(f) => f,
            Err(e) => {
                self.errno = e;
                return Ok(None);
            }
        };
        let mut mark = 0;
        self.fread3(&mut mark, &mut fp);
        if mark != MARK {
            return Ok(None);
        }
        let mut s = Slots::new();
        let [n, _, each] = [(); 3].map(|()| self.fread_int_in(&mut fp, &mut s, &FS_49));
        if each != 1 {
            let mut m = b"ERROR: MRISreadCurvAsMRI: ".to_vec();
            m.extend_from_slice(name);
            m.extend_from_slice(format!(", vals/vertex {each} unsupported\n").as_bytes());
            self.put_out(&m);
            return Ok(None);
        }
        let mut m = self.mri_alloc(n, 1, 1, types::FLOAT, 1, volume)?;
        m.intent = SHAPE;
        m.version = (SHAPE << 8) | 1;
        if let Some(v) = m.voxels.as_mut().filter(|_| volume) {
            let words = v.as_chunks_mut::<4>().0;
            // the numbers the file holds whole at once, the others one by one with their messages
            let there = fp.rest().as_chunks::<4>().0;
            let k = there.len().min(words.len());
            for (to, from) in words.iter_mut().zip(there) {
                *to = f32::from_be_bytes(*from).to_bits().to_le_bytes();
            }
            fp.skip(4 * k);
            for to in &mut words[k..] {
                *to = self.fread_float(&mut fp).to_bits().to_le_bytes();
            }
        }
        Ok(Some(m))
    }
}
