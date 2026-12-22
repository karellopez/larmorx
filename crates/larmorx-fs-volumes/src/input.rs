// SPDX-License-Identifier: Apache-2.0
//! What the programs do with every volume they read: `MRIread` with its removal of the voxels that
//! are not finite (`specs/freesurfer-io.md` §134) and the test for FreeSurfer's conformed grid
//! (§136).

use larmorx_core::defects::FS_841;
use larmorx_fs_core::clib::glob::file_name_from_wildcard;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{mul32, widen};
use larmorx_fs_core::{Process, Stop};

/// The variable that keeps the voxels that are not finite.
const LEAVE: &str = "FS_LEAVE_NANS";

/// The volumes one program reads whole.
#[derive(Debug, Default)]
pub struct Reader {
    /// The first voxel that is not finite has been named: once for all the volumes of a program.
    named: bool,
}

impl Reader {
    /// `MRIread(name)`: the volume (`kind` its format, [`ftype::UNKNOWN`]: found from the name),
    /// its voxels that are not finite set to 0, or none after the reader's message. A `*` in the
    /// name takes the first file it matches.
    pub fn read(&mut self, p: &mut Process, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
        let file = file_name_from_wildcard(name);
        if file != name {
            // the search for the match leaves no `errno` behind (observed)
            p.errno = 0;
        }
        let mut m = p.mri_read(&file, kind, true)?;
        if let Some(m) = &mut m {
            self.remove_nans(p, m);
        }
        Ok(m)
    }

    /// `MRIread(name)`, the format found from the name.
    pub fn read_named(&mut self, p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
        self.read(p, name, ftype::UNKNOWN)
    }

    /// `MRIremoveNaNs`: every voxel of a float volume that is not finite set to 0, unless
    /// `FS_LEAVE_NANS` is set, with FreeSurfer's two messages.
    pub fn remove_nans(&mut self, p: &mut Process, m: &mut Mri) {
        let Some(voxels) = m.voxels.as_deref_mut().filter(|_| m.kind == types::FLOAT) else {
            return;
        };
        let words = voxels.as_chunks_mut::<4>().0;
        let finite = |w: &[u8; 4]| w[3] & 0x7f != 0x7f || w[2] & 0x80 == 0;
        if words.iter().all(finite) {
            return;
        }
        let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(1) as usize);
        let place = |i: usize| [i % w, i / w % h, i / w / h % d, i / w / h / d];
        let keep = p.env.is_set(LEAVE);
        let (mut count, mut first, mut columns) = (0i32, [usize::MAX; 4], [usize::MAX, 0]);
        for (i, word) in words.iter_mut().enumerate().filter(|(_, w)| !finite(w)) {
            let at = place(i);
            count = count.wrapping_add(1);
            first = first.min(at);
            columns = [columns[0].min(at[0]), columns[1].max(at[0])];
            if !keep {
                *word = [0; 4];
            }
        }
        if columns[0] != columns[1] {
            let what = "the voxel that 'NaN found at voxel' names is the first by column, row, slice and frame";
            p.note(&FS_841, what);
        }
        if !std::mem::replace(&mut self.named, true) {
            let [x, y, z, f] = first;
            p.put_out(format!("NaN found at voxel ({x}, {y}, {z}, {f})\n").as_bytes());
        }
        let mut message = format!("WARNING: {count} NaNs found in volume ").into_bytes();
        message.extend_from_slice(&m.geom.fname);
        message.extend_from_slice(b"...\n");
        p.error_printf(codes::BAD_PARM, &message);
    }
}

/// `mriConformed`: whether a volume is on FreeSurfer's conformed grid: coronal slices, 256 voxels
/// a side, voxel sizes that round to 1.0000 mm.
pub fn is_conformed(p: &mut Process, g: &VolGeom) -> bool {
    p.slice_direction_name(g) == "coronal"
        && [g.width, g.height, g.depth] == [256; 3]
        && [g.xsize, g.ysize, g.zsize]
            .iter()
            .all(|&s| p.nint(widen(mul32(s, 10_000.0))) == 10_000)
}
