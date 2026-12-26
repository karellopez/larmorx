// SPDX-License-Identifier: Apache-2.0
//! A volume read as FreeSurfer's programs read it (§134): `MRIread` and `MRIreadEx`, a name with a wildcard, the
//! voxels that are not finite set to zero (`MRIremoveNaNs`). FS-249, FS-841 and FS-1489.
//!
//! FreeSurfer looks for these voxels on its threads, so which one its line names depends on them; here the walk is
//! the one of a single thread, whatever [`Process::set_io_threads`] says.

use larmorx_core::defects::{FS_841, FS_1489};

use super::format::{cstr, ftype};
use super::pargz::on_threads;
use crate::clib::glob::glob_errno;
use crate::clib::scan_d;
use crate::maths::Returned;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};

/// The voxels looked at on one thread at a time, in bytes.
const PIECE: usize = 1 << 20;

/// Whether a float's bits are a NaN's or an infinity's.
fn odd(w: &[u8; 4]) -> bool {
    u32::from_le_bytes(*w) & 0x7f80_0000 == 0x7f80_0000
}

/// Whether any voxel's first float is not finite, `step` floats a voxel.
fn any_odd(v: &[u8], step: usize) -> bool {
    let words = v.as_chunks::<4>().0;
    words.chunks(4096).any(|w| {
        if step == 1 {
            // no way out inside: the whole piece in the processor's vectors
            w.iter().fold(false, |any, w| any | odd(w))
        } else {
            w.iter().step_by(step).any(odd)
        }
    })
}

impl Process {
    /// The frame a file of values is read at from now on (`MRISsetReadFrame`, `specs/freesurfer-surfio.md` §47).
    pub fn set_values_frame(&mut self, frame: i32) {
        self.io.values_frame = Some(frame);
    }

    /// The frame a file of values is read at (`MRISgetReadFrame`): the one that was set, else the variable `MRIS_READVAL_FRAME`'s, else 0.
    pub fn values_frame(&mut self) -> i32 {
        if let Some(f) = self.io.values_frame.filter(|&f| f >= 0) {
            return f;
        }
        let Some(t) = self.env.get("MRIS_READVAL_FRAME") else {
            return 0;
        };
        scan_d(t).1.unwrap_or(0)
    }

    /// `MRIread(name)` (§134): the volume whole, its non-finite voxels set to zero; none after the reader's
    /// messages. FreeSurfer's licence check comes before it (the caller's).
    pub fn mri_read_whole(&mut self, name: &[u8]) -> Result<Option<Mri>, Stop> {
        self.mri_read_whole_frame(name, -1)
    }

    /// `MRIreadEx(name, frame)` (§134): [`Process::mri_read_whole`], or one frame of it (`frame` from 0 on,
    /// unless the name chooses its own).
    pub fn mri_read_whole_frame(&mut self, name: &[u8], frame: i32) -> Result<Option<Mri>, Stop> {
        let mut name = cstr(name).to_vec();
        if name.contains(&b'*') {
            self.note_long(&name);
            let mut errno = 0;
            if let (0, mut found) = glob_errno(&name, &mut errno) {
                name = found.swap_remove(0);
                self.errno = errno;
            }
        }
        let Some(mut m) = self.read_frames(&name, ftype::UNKNOWN, true, frame)? else {
            return Ok(None);
        };
        self.mri_remove_nans(&mut m);
        Ok(Some(m))
    }

    /// The frames `MRIreadEx` asks for when the name gives none.
    pub(super) fn frame_asked(&mut self, frame: i32) -> Option<Option<(i32, i32)>> {
        if frame < -1 {
            self.note(
                &FS_1489,
                "a frame below -1 asked for: an error (FreeSurfer reads voxels before the volume's own)",
            );
            self.error_printf(
                codes::BAD_PARM,
                format!("mri_read(): frame ({frame}) is less than zero\n").as_bytes(),
            );
            return None;
        }
        Some((frame >= 0).then_some((frame, frame)))
    }

    /// `MRIremoveNaNs(mri, mri)` (§134): the voxels of a float volume that are not finite (of a complex one, their
    /// real parts) counted and set to zero, unless the environment holds `FS_LEAVE_NANS`; the first one the process
    /// meets named, and the count.
    pub fn mri_remove_nans(&mut self, m: &mut Mri) {
        let name = m.geom.fname.clone();
        let said = self.remove_nans(m);
        self.nans_found(said, &name);
    }

    /// `MRIremoveNaNs(mri, NULL)` (§134): the same into a copy, the volume left as it is.
    pub fn mri_without_nans(&mut self, m: &Mri) -> Result<Option<Mri>, Stop> {
        let Returned::New(mut out) = self.mri_copy(m, None)? else {
            return Ok(None);
        };
        // the copy is what is looked at: what FreeSurfer's leaves out is not counted (FS-161)
        let count = self.remove_nans(&mut out);
        self.nans_found(count, &m.geom.fname);
        Ok(Some(out))
    }

    /// The non-finite voxels' count, the voxels set to zero.
    fn remove_nans(&mut self, m: &mut Mri) -> u32 {
        let step = match m.kind {
            types::FLOAT => 1,
            types::FLOAT_COMPLEX => 2,
            _ => return 0,
        };
        let threads = self.io.threads;
        let leave = self.env.is_set("FS_LEAVE_NANS");
        let e = |k: usize| m.geom.extent(k).max(0) as usize;
        let (w, h, d) = (e(0), e(1), e(2));
        let Some(v) = m.voxels.as_deref_mut() else {
            return 0;
        };
        // almost every volume has none
        let any = if threads > 1 && v.len() > PIECE {
            let next = std::sync::Mutex::new(v.chunks(PIECE));
            let found = std::sync::atomic::AtomicBool::new(false);
            on_threads(threads, &|| {
                while let Some(piece) = { next.lock().expect("no panic").next() } {
                    if any_odd(piece, step) {
                        found.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
            found.into_inner()
        } else {
            any_odd(v, step)
        };
        if !any || w * h * d == 0 {
            return 0;
        }
        let (mut count, mut first, mut column) = (0u32, None, None);
        let mut columns = false;
        for (i, voxel) in v
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .step_by(step)
            .enumerate()
        {
            if !odd(voxel) {
                continue;
            }
            count = count.wrapping_add(1);
            let (x, i) = (i % w, i / w);
            let (y, i) = (i % h, i / h);
            let at = (x, y, i % d, i / d);
            // FreeSurfer's walk: x outermost, the frame innermost
            if first.is_none_or(|f| at < f) {
                first = Some(at);
            }
            columns |= *column.get_or_insert(x) != x;
            if !leave {
                *voxel = [0; 4];
            }
        }
        if columns {
            self.note(
                &FS_841,
                "the voxel that a single thread meets first is the one named (FreeSurfer's threads name any)",
            );
        }
        if let Some((x, y, z, f)) = first.filter(|_| !self.io.nan_said) {
            self.io.nan_said = true;
            self.put_out(format!("NaN found at voxel ({x}, {y}, {z}, {f})\n").as_bytes());
        }
        count
    }

    fn nans_found(&mut self, count: u32, name: &[u8]) {
        if count == 0 {
            return;
        }
        let mut t = format!("WARNING: {} NaNs found in volume ", count as i32).into_bytes();
        t.extend_from_slice(cstr(name));
        t.extend_from_slice(b"...\n");
        self.error_printf(codes::BAD_PARM, &t);
    }
}
