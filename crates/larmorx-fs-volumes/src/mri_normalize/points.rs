// SPDX-License-Identifier: Apache-2.0
//! The steps of `mri_normalize` on its control points (`specs/mri_normalize.md` §2).

use larmorx_core::defects::FS_1014;
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::DIAG_VERBOSE;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};

use super::{TARGET, binarize, copy, given, own};
use crate::text::{doubles, floats};
use crate::transform::apart;
use crate::voxels::frame;

/// The value of a removed point in the diagnostics' volume.
const REMOVED: f32 = 128.0;

/// §2.1: the bias field that leads from a volume to another.
pub(super) fn bias_of(p: &mut Process, from: &Mri, to: &Mri) -> Result<Mri, Stop> {
    let from_values = frame(p, from, 0, 1)?;
    let to_values = frame(p, to, 0, 1)?;
    let mut bias = crate::voxels::like(p, from, types::FLOAT, 1)?;
    let voxels = bias.voxels.as_deref_mut().unwrap_or_default();
    let quotients = to_values.iter().zip(&from_values).map(|(&t, &f)| {
        if f.abs() < f32::EPSILON {
            1.0
        } else {
            larmorx_fs_core::sse::div32(t, f)
        }
    });
    for (b, q) in voxels.as_chunks_mut::<4>().0.iter_mut().zip(quotients) {
        *b = q.to_le_bytes();
    }
    Ok(bias)
}

/// §2.2: the control points of the segmentation's white matter without its outliers, its middle
/// kept.
pub(super) fn outliers_but_middle(
    p: &mut Process,
    control: &mut Mri,
    m: &Mri,
    below: i32,
) -> Result<(), Stop> {
    binarize(p, control, 1.0)?;
    let plots = p.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE;
    if plots {
        p.mri_write(control, b"sc.mgz", -1)?;
    }
    let distance = p.mri_distance_transform(control, Dst::New, 1, -1.0, 1, None)?;
    let mut distance = given(p, "the distance transform", own(distance))?;
    p.mri_scalar_mul(&mut distance, Dst::Src, -1.0)?;
    let middle = p.mri_non_max_suppress(&mut distance, Dst::New, 0.0, 1)?;
    let mut middle = given(p, "the suppression", own(middle))?;
    binarize(p, &mut middle, 1.0)?;
    let _ = p.mri_copy(&middle, Some(control))?;
    drop((distance, middle));
    let (removed, _) = outliers(p, control, None, m, below)?;
    p.put_out(format!("{removed} control points removed\n").as_bytes());
    if plots {
        p.mri_write(control, b"dc.mgz", -1)?;
    }
    Ok(())
}

/// §2.3: the same with every control point, for a longitudinal stream.
pub(super) fn outliers_of_all(
    p: &mut Process,
    control: &mut Mri,
    m: &Mri,
    below: i32,
) -> Result<(), Stop> {
    let mut before = copy(p, control)?;
    binarize(p, &mut before, 1.0)?;
    let (removed, visited) = outliers(p, control, Some(&before), m, below)?;
    p.put_out(format!("{removed} control points removed (").as_bytes());
    let percent = 100.0 * f64::from(removed) / f64::from(visited);
    let percent = if visited == 0 {
        -f64::NAN.abs()
    } else {
        percent
    };
    p.put_out(&doubles("%2.1f", &[percent]));
    p.put_out(b"%)\n");
    Ok(())
}

/// The control points that are far darker than the brightest of `around` (none: the control points
/// themselves, as they are at the time) within 5 voxels and than the white matter's peak, taken out:
/// how many, and how many there were.
fn outliers(
    p: &mut Process,
    control: &mut Mri,
    around: Option<&Mri>,
    m: &Mri,
    below: i32,
) -> Result<(i32, i32), Stop> {
    let mut h = p.mri_histogram_label(m, around.unwrap_or(control), 1, 256)?;
    let smooth = p.histo_smooth(&mut h, larmorx_fs_core::maths::Output::New, 2.0)?;
    let larmorx_fs_core::maths::Returned::New(smooth) = smooth else {
        return given(p, "the histogram", None);
    };
    let peak = p.histo_find_highest_peak_in_region(&smooth, 1, smooth.nbins - 1);
    let peak = match usize::try_from(peak).ok().and_then(|k| smooth.bins.get(k)) {
        Some(&v) => crate::input::to_int(p, v.into()),
        None => {
            p.note(&FS_1014, "0");
            0
        }
    };
    let least = (peak - below) as f32;
    let [w, h, d] = super::extents(control);
    let (mut removed, mut visited) = (0, 0);
    let mut diagnostic = None;
    if p.gdiag & DIAG_WRITE != 0 {
        diagnostic = Some(p.mri_clone_new(control)?);
    }
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let v = p.mri_get_vox_val(control, x, y, z, 0, 0)?;
                if p.nint(v.into()) == 0 {
                    continue;
                }
                visited += 1;
                let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                if !(v < least) {
                    continue;
                }
                let at = (x, y, z);
                let most = p.mri_max_in_label_in_region(m, around.unwrap_or(control), 1, at, 5)?;
                if v + (below as f32) < most as f32 {
                    p.mri_set_vox_val(control, x, y, z, 0, 0.0, 0)?;
                    removed += 1;
                    if let Some(d) = &mut diagnostic {
                        p.mri_set_vox_val(d, x, y, z, 0, REMOVED, 0)?;
                    }
                }
            }
        }
    }
    if let Some(mut d) = diagnostic {
        p.put_out(b"writing out.mgz outlier volume\n");
        p.mri_write(&mut d, b"out.mgz", -1)?;
    }
    Ok((removed, visited))
}

/// [`apart`] with the control points that the run keeps.
pub(super) fn told_apart<T>(
    p: &mut Process,
    f: impl FnOnce(&mut Process) -> T,
) -> (T, Vec<u8>, Vec<u8>) {
    let kept = std::mem::take(p.norm_state());
    let ((made, kept), out, err) = apart(p, |p| {
        *p.norm_state() = kept;
        (f(p), std::mem::take(p.norm_state()))
    });
    *p.norm_state() = kept;
    (made, out, err)
}

/// `MRI3dUseFileControlPoints(m, name)`: how many control points the file gives.
pub(super) fn of_file(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
    let (n, out, err) = told_apart(p, |p| p.mri_3d_use_file_points(m, name));
    // (FreeSurfer writes the threshold without the brackets that the library puts around it)
    let line = b"thresholding control points at <";
    match out.strip_prefix(line) {
        Some(rest) => {
            let end = rest.iter().position(|&c| c == b'>').unwrap_or(rest.len());
            p.put_out(&line[..line.len() - 1]);
            p.put_out(&rest[..end]);
            p.put_out(rest.get(end + 1..).unwrap_or_default());
        }
        None => p.put_out(&out),
    }
    p.put_err(&err);
    n
}

/// The gentle search's line on the diagnostic voxel; empty without one in the volume.
pub(super) fn is_point(
    p: &mut Process,
    m: &mut Mri,
    [above, below]: [f32; 2],
    left_out: Option<&Mri>,
    threads: usize,
) -> Result<String, Stop> {
    let ([x, y, z], [w, h, d]) = (p.gvoxel, super::extents(m));
    if !((0..w).contains(&x) && (0..h).contains(&y) && (0..d).contains(&z)) {
        return Ok(String::new());
    }
    let (found, ..) = told_apart(p, |p| {
        p.mri_norm_gently_find_points(m, TARGET, above, below, None, left_out, threads)
    });
    let Some(control) = found? else {
        return Ok(String::new());
    };
    let not = match p.mri_get_vox_val(&control, x, y, z, 0, 0)? > 0.0 {
        true => "",
        false => " NOT",
    };
    let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
    let line = format!("({x}, {y}, {z}) is{not} a control point (T1=%2.0f)\n");
    Ok(String::from_utf8_lossy(&floats(&line, &[v])).into_owned())
}
