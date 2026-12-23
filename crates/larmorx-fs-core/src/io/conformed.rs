// SPDX-License-Identifier: Apache-2.0
//! The conformed-size checks and a volume's command lines (§136): `mriConformed`, `MRIfindMinSize`,
//! `MRIfindRightSize` and `MRIaddCommandLine`. FS-12, FS-17 and FS-842.

use larmorx_core::cfmt;
use larmorx_core::defects::FS_842;

use super::format::cstr;
use crate::mri::{Mri, VolGeom};
use crate::process::{Process, codes};
use crate::sse::{mul32, narrow, widen};

/// The command lines a volume of FreeSurfer's holds.
const MAX_CMDS: usize = 1000;
/// FreeSurfer's conformed width.
const CONFORMED: i32 = 256;

/// The physical extents (in single precision) and the longest of them.
fn extents(g: &VolGeom) -> ([f64; 3], f64) {
    let e = |size: f32, n: i32| widen(mul32(size, n as f32));
    let [w, h, d] = [
        e(g.xsize, g.width),
        e(g.ysize, g.height),
        e(g.zsize, g.depth),
    ];
    // every comparison with a NaN is false
    let most = if w > h {
        if w > d { w } else { d }
    } else if d > h {
        d
    } else {
        h
    };
    ([w, h, d], most)
}

impl Process {
    /// `mriConformed(geometry)`: coronal slices, 256 x 256 x 256 voxels of 1 mm (to a ten-thousandth).
    pub fn mri_conformed(&mut self, g: &VolGeom) -> bool {
        self.slice_direction_name(g) == "coronal"
            && [g.width, g.height, g.depth] == [CONFORMED; 3]
            && [g.xsize, g.ysize, g.zsize]
                .into_iter()
                .all(|s| self.nint(widen(mul32(s, 10_000.0))) == 10_000)
    }

    /// `MRIfindMinSize(geometry, &width)`: the smallest voxel size, and the width a cube of such voxels needs
    /// to hold the volume (256 at least).
    pub fn mri_find_min_size(&mut self, g: &VolGeom) -> (f32, i32) {
        let [x, y, z] = [g.xsize, g.ysize, g.zsize].map(widen);
        let least = if x > y {
            if y > z { z } else { y }
        } else if z > x {
            x
        } else {
            z
        };
        let (_, most) = extents(g);
        let width = self.nint(most / least * 10_000.0) / 10_000;
        (narrow(least), width.max(CONFORMED))
    }

    /// `MRIfindRightSize(geometry, size)`: the width a cube of voxels of `size` mm needs, 256 up to 281; a larger
    /// one is told on standard error.
    pub fn mri_find_right_size(&mut self, g: &VolGeom, size: f32) -> i32 {
        let ([w, h, d], most) = extents(g);
        let width = self.to_int((most / f64::from(size)).ceil());
        if width < CONFORMED || f64::from(width - CONFORMED) / 256.0 < 0.1 {
            return CONFORMED;
        }
        let f = |v: f64| cfmt::f(v, 2);
        self.put_err(
            format!(
                "WARNING ==================++++++++++++++++++++++++=======================================\n\
                 The physical sizes are ({} mm, {} mm, {} mm), which cannot fit in 256^3 mm^3 volume.\n\
                 The resulting volume will have {width} slices.\n\
                 If you find problems, please let us know (freesurfer@nmr.mgh.harvard.edu).\n\
                 ==================================================++++++++++++++++++++++++===============\n\n",
                f(w),
                f(h),
                f(d)
            )
            .as_bytes(),
        );
        width
    }

    /// `MRIaddCommandLine(volume, line)`: the line, up to a NUL, as the volume's next command line.
    pub fn mri_add_command_line(&mut self, m: &mut Mri, line: &[u8]) {
        let n = m.cmdlines.len();
        if n >= MAX_CMDS {
            self.note(
                &FS_842,
                "a command line after 1,000 others kept (FreeSurfer writes past its table)",
            );
            self.error_printf(
                codes::BAD_PARM,
                format!("can't add cmd to mri since max cmds ({n}) has been reached").as_bytes(),
            );
        }
        m.cmdlines.push(cstr(line).to_vec());
    }
}
