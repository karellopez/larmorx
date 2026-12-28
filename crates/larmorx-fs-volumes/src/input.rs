// SPDX-License-Identifier: Apache-2.0
//! What the programs do with every volume they read: `MRIread` with its removal of the voxels that
//! are not finite (`specs/freesurfer-io.md` §134) and the test for FreeSurfer's conformed grid
//! (§136).

use larmorx_core::defects::{FS_17, FS_841};
use larmorx_fs_core::clib::glob::file_name_from_wildcard;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::io::{errno_of, ftype};
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div64, mul32, mul64, narrow, widen};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::text::doubles;
use crate::transform::apart;

/// The variable that keeps the voxels that are not finite.
const LEAVE: &str = "FS_LEAVE_NANS";

/// The volumes one program reads whole.
#[derive(Debug, Default)]
pub struct Reader {
    /// The first voxel that is not finite has been named: once for all the volumes of a program.
    named: bool,
    /// The voxels of a GDF volume outside its header's box are made 0.
    pub crop_gdf: bool,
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
        let mut m = p.read_cropped(&file, kind, true, self.crop_gdf)?;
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

/// What C reads of a file that `fopen` opens (nothing of a folder), or its `errno`.
pub fn contents(name: &[u8]) -> Result<Vec<u8>, i32> {
    const FOLDER: i32 = 21;
    match std::fs::read(larmorx_fs_core::files::path_of(name)) {
        Ok(text) => Ok(text),
        Err(e) if errno_of(&e) == FOLDER => Ok(Vec::new()),
        Err(e) => Err(errno_of(&e)),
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

/// C's `(int) x`: the number cut toward 0; one that no `int` holds (FS-17) the nearest one by
/// default (0 for a NaN), the smallest `int` with `reproduce`.
pub fn to_int(p: &mut Process, x: f64) -> i32 {
    if x > -2_147_483_649.0 && x < 2_147_483_648.0 {
        return x as i32;
    }
    if p.mode().fix() {
        p.note(&FS_17, "the nearest integer (0 for a NaN)");
        return x as i32;
    }
    p.note(&FS_17, "-2147483648");
    i32::MIN
}

/// The volume's lengths along its axes in mm.
fn lengths(g: &VolGeom) -> [f32; 3] {
    [
        mul32(g.xsize, g.width as f32),
        mul32(g.ysize, g.height as f32),
        mul32(g.zsize, g.depth as f32),
    ]
}

/// The longest of three lengths, by FreeSurfer's comparisons.
fn longest([x, y, z]: [f32; 3]) -> f32 {
    let first = if x > y { x } else { y };
    if z > first { z } else { first }
}

/// `MRIfindMinSize`: the smallest voxel size and the cube's width that holds the volume with it.
pub fn find_min_size(p: &mut Process, g: &VolGeom) -> (f32, i32) {
    let (x, y, z) = (g.xsize, g.ysize, g.zsize);
    let size = if x > y {
        if y > z { z } else { y }
    } else if z > x {
        x
    } else {
        z
    };
    let size = narrow(widen(size));
    let ratio = div64(widen(longest(lengths(g))), widen(size));
    let width = p.nint(mul64(ratio, 10_000.0)) / 10_000;
    (size, width.max(256))
}

/// `MRIfindRightSize`: the width of the cube of voxels of that size that holds the volume: 256
/// when it fits or nearly fits; else more, with FreeSurfer's warning.
pub fn find_right_size(p: &mut Process, g: &VolGeom, size: f32) -> i32 {
    let sides = lengths(g);
    let ratio = div64(widen(longest(sides)), widen(size));
    let width = to_int(p, ratio.ceil());
    if f64::from(width) / 256.0 - 1.0 < 0.1 {
        return 256;
    }
    let mut warning =
        b"WARNING ==================++++++++++++++++++++++++=======================================
The physical sizes are "
            .to_vec();
    let [w, h, d] = sides.map(widen);
    warning.extend(doubles("(%.2f mm, %.2f mm, %.2f mm)", &[w, h, d]));
    warning.extend_from_slice(
        b", which cannot fit in 256^3 mm^3 volume.
The resulting volume will have ",
    );
    warning.extend_from_slice(width.to_string().as_bytes());
    warning.extend_from_slice(
        b" slices.
If you find problems, please let us know (freesurfer@nmr.mgh.harvard.edu).
==================================================++++++++++++++++++++++++===============

",
    );
    p.put_err(&warning);
    width
}

/// A label's file (`LabelRead` without a subject).
pub fn label(p: &mut Process, name: &[u8]) -> Result<Option<Label>, Stop> {
    const INVALID: i32 = 22;
    let (read, out, err) = apart(p, |p| p.label_read(None, name));
    p.put_out(&out);
    let perror = format!("{}\n", strerror(p.errno)).into_bytes();
    if !matches!(read, Ok(None)) || !err.starts_with(&perror) {
        p.put_err(&err);
        return read;
    }
    // the C library's `perror`, the first to write on standard error, leaves another `errno`
    // (observed), which the messages after it show
    let shown = |e: i32| format!("error: {}\n", strerror(e)).into_bytes();
    let (from, to) = (shown(p.errno), shown(INVALID));
    let at = err.windows(from.len()).position(|w| w == from);
    let at = at.unwrap_or(err.len());
    p.put_err(&err[..at]);
    if let Some(rest) = err.get(at + from.len()..) {
        p.put_err(&[&to[..], rest].concat());
    }
    p.errno = INVALID;
    read
}
