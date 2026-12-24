// SPDX-License-Identifier: Apache-2.0
//! The steps after the volume lies on its grid (`specs/mri_convert.md` §4.7).

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{div64, widen};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};

use super::input::{made, times};
use super::options::Options;
use super::{failed, grid, no_volume, say, say_all};
use crate::text::doubles;
use crate::voxels::{self, Reading};

pub(super) fn change(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    colours: Option<ColorTable>,
    threads: usize,
) -> Result<(), Stop> {
    if o.invert_contrast >= 0.0 {
        say(p, "inverting contrast...");
        let v = p.mri_invert_contrast(m, Dst::New, o.invert_contrast)?;
        made(p, m, v, "--invert_contrast")?;
    }
    if let Some([axis, n, wrap]) = o.shift {
        say(p, "shifting dim ...");
        let v = p.mri_shift_dim(m, axis, n, wrap)?;
        *m = v.ok_or_else(|| no_volume(p, "--shift"))?;
    }
    if let Some(order) = o.reorder {
        say(p, "reordering axes...");
        match p.mri_reorder(m, None, order)? {
            Returned::New(new) => *m = new,
            _ => return Err(failed(p, &[b"error reordering axes"])),
        }
    }
    if let Some(order) = o.reorder4 {
        say(p, "reordering all axes...");
        let [a, b, c, d] = order;
        say(p, &format!("reordering, values are {a} {b} {c} {d}"));
        match p.mri_reorder4(m, order)? {
            Some(new) => *m = new,
            None => return Err(failed(p, &[b"error reordering all axes"])),
        }
    }
    if let Some(stem) = &o.image_stem {
        m.gdf_image_stem.clone_from(stem);
    }
    if o.reports.out_info {
        say(p, "output structure:");
        p.mri_dump(m);
    }
    if o.reports.out_matrix {
        say(p, "output ijk -> ras:");
        grid::matrix(p, m)?;
    }
    if o.reports.out_stats {
        p.mri_print_stats(m, false)?;
    }
    segmentation(p, o, m)?;
    frames(p, o, m, threads)?;
    if let Some(n) = o.cut_ends {
        say(p, &format!("Cutting ends: n = {n}"));
        let v = p.mri_cut_end_slices(m, n)?;
        *m = v.ok_or_else(|| no_volume(p, "--cutends"))?;
    }
    if let Some(centre) = o.crop {
        let size = o.crop_size;
        let [x, y, z] = [0, 1, 2].map(|k| centre[k].wrapping_sub(size[k] / 2));
        let [dx, dy, dz] = size;
        let v = p.mri_extract(m, Dst::New, x, y, z, dx, dy, dz)?;
        made(p, m, v, "--crop")?;
    }
    scale(p, o, m, threads)?;
    if o.sphinx {
        say(p, "Changing orientation information to Sphinx");
        m.geom.hfs_to_sphinx();
    }
    if let Some(matrix) = &o.autoalign {
        m.auto_align.clone_from(matrix);
    }
    table(p, o, m, colours)
}

/// `--erode-seg`, `--dil-seg`.
fn segmentation(p: &mut Process, o: &Options, m: &mut Mri) -> Result<(), Stop> {
    if let Some(n) = o.erode {
        say(p, &format!("Eroding segmentation {n}"));
        let v = p.mri_erode_segmentation(m, Dst::New, n, 0)?;
        made(p, m, v, "--erode-seg")?;
    }
    if let Some(n) = o.dilate {
        let mut mask = None;
        if let Some(name) = &o.dilate_mask {
            say_all(p, &[b"Dilating segmentation, mask ", name]);
            mask = crate::input::Reader::default().read_named(p, name)?;
            if mask.is_none() {
                say_all(p, &[b"ERROR: could not read ", name]);
                return Err(Stop::Exit(1));
            }
        } else {
            say(p, &format!("Dilating segmentation {n}"));
        }
        let (v, _) = p.mri_dilate_segmentation(m, Dst::New, n, mask.as_ref(), 0, 0.5)?;
        made(p, m, v, "--dil-seg")?;
    }
    Ok(())
}

/// The frames that stay.
fn frames(p: &mut Process, o: &Options, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let mut wanted = o.frames.clone();
    if o.middle_frame {
        wanted = vec![p.nint(f64::from(m.nframes / 2))];
    }
    if !wanted.is_empty() {
        let list: String = wanted.iter().map(|f| format!(" {f}")).collect();
        let word = if wanted.len() == 1 { "frame" } else { "frames" };
        say(p, &format!("keeping {word}{list}"));
        if wanted.iter().any(|f| !(0..m.nframes).contains(f)) {
            let last = m.nframes - 1;
            say(
                p,
                &format!("   ERROR: valid frame numbers are between 0 and {last}"),
            );
            return Err(Stop::Exit(1));
        }
        keep(p, m, &wanted, threads)?;
    }
    let ends = [
        (o.drop, "drop", "Dropping last", 0),
        (o.skip, "skip", "Skipping", o.skip),
    ];
    for (n, word, doing, first) in ends {
        if n <= 0 {
            continue;
        }
        say(p, &format!("{doing} {n} frames"));
        if m.nframes <= n {
            let have = m.nframes;
            say(
                p,
                &format!("   ERROR: can't {word}, volume only has {have} frames"),
            );
            return Err(Stop::Exit(1));
        }
        let left: Vec<i32> = (first..first + m.nframes - n).collect();
        keep(p, m, &left, threads)?;
    }
    if let Some(range) = o.subsample {
        let [start, delta, end] = range;
        say(
            p,
            &format!("SubSample: Start = {start}  Delta = {delta}, End = {end}"),
        );
        every(p, m, range, threads)?;
    }
    Ok(())
}

/// `fMRIsubSample` (`specs/freesurfer-filter.md` §17): every so many frames, as floats.
fn every(
    p: &mut Process,
    m: &mut Mri,
    [start, delta, end]: [i32; 3],
    threads: usize,
) -> Result<(), Stop> {
    let stop = if end < 0 { m.nframes } else { end };
    if start > stop {
        say(p, "ERROR: fMRIsubSample(): Start > Stop");
        return Err(Stop::Exit(1));
    }
    let n = (f64::from(stop) - f64::from(start)) / f64::from(delta);
    let n = crate::input::to_int(p, n.ceil());
    let mut out = p.mri_clone_by_space(m, types::FLOAT, n)?;
    if n != out.nframes {
        let have = out.nframes;
        say(
            p,
            &format!("ERROR: fMRIsubSample(): frame mismatch ({n}, {have})"),
        );
        return Err(Stop::Exit(1));
    }
    if n == 0 {
        out.frames = Some(Vec::new());
    }
    for to in 0..n {
        let from = Reading::of(p, m, start.wrapping_add(to.wrapping_mul(delta)))?;
        let take = |k, values: &mut [f32]| from.read(k, values);
        voxels::change(p, &mut out, to, threads, take)?;
    }
    *m = out;
    Ok(())
}

/// The frames of a list, in its order.
fn keep(p: &mut Process, m: &mut Mri, list: &[i32], threads: usize) -> Result<(), Stop> {
    let mut out = voxels::like(p, m, m.kind, list.len() as i32)?;
    for (to, &f) in list.iter().enumerate() {
        let from = Reading::of(p, m, f)?;
        let take = |k, values: &mut [f32]| from.read(k, values);
        voxels::change(p, &mut out, to as i32, threads, take)?;
    }
    *m = out;
    Ok(())
}

/// The output's scale.
fn scale(p: &mut Process, o: &Options, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let mut by = o.out_scale;
    if let Some([c, r, s]) = o.rescale_voxel {
        say(p, &format!("rescale voxel {c} {r} {s}"));
        let v = widen(p.mri_get_vox_val(m, c, r, s, 0, 0)?);
        if v == 0.0 {
            say(p, "Rescale voxel has a value of 0");
            return Err(Stop::Exit(1));
        }
        by = div64(by, v);
        p.put_out(&doubles("Voxel val = %g, scaling by %g\n", &[v, by]));
    }
    if by != 1.0 {
        p.put_out(&doubles("scaling output intensities by %2.3f\n", &[by]));
        times(p, m, larmorx_fs_core::sse::narrow(by), threads)?;
    }
    Ok(())
}

/// The colour table.
fn table(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    of_input: Option<ColorTable>,
) -> Result<(), Stop> {
    match o.colours.as_deref() {
        Some(b"remove") => {
            if m.ct.take().is_some() {
                say(p, "removing color lookup table");
            }
        }
        Some(name) => {
            say(p, "embedding color lookup table");
            m.ct = p.ctab_read_ascii(name);
            if m.ct.is_none() {
                let text = b"error: could not read lookup table from ";
                return Err(failed(p, &[text, name]));
            }
        }
        None => m.ct = of_input,
    }
    Ok(())
}
