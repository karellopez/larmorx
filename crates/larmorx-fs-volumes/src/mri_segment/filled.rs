// SPDX-License-Identifier: Apache-2.0
//! `-fillbg` and `-fillv` of `mri_segment` (`specs/mri_segment.md` §3, steps 11 and 12): the basal
//! ganglia and the ventricles joined to the segmentation.

use larmorx_core::defects::{FS_1227, FS_1228};
use larmorx_fs_core::filter::segments::Segmentation;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};

use super::{bytes, bytes_mut, extents, failed, made};
use crate::bits::Bits;
use crate::text::floats;
use crate::voxels::like;

/// The diagnostic bit of what is shown.
const DIAG_SHOW: u64 = 0x40;
/// The basal ganglia's value in the segmentation, and the ventricles'.
const GANGLIA: u8 = 50;
const VENTRICLES: u8 = 220;

/// The Talairach points of a run: FreeSurfer keeps the last one where it computes none.
struct Points {
    last: [f64; 3],
    option: &'static str,
}

impl Points {
    /// The Talairach point of a voxel.
    fn of(&mut self, p: &mut Process, m: &mut Mri, at: [f64; 3]) -> Result<[f64; 3], Stop> {
        if p.slice_direction_name(&m.geom) != "coronal" {
            if p.mode().fix() {
                p.note(&FS_1228, "an error");
                let what = format!("{} needs a coronal volume", self.option);
                return Err(failed(p, codes::UNSUPPORTED, what.as_bytes()));
            }
            p.note(&FS_1228, "the point that was there before (0 at first)");
        }
        let (_, point) = p.voxel_to_talairach(m, at[0], at[1], at[2])?;
        if let Some(point) = point {
            self.last = point;
        }
        Ok(self.last)
    }
}

/// Step 11.
pub(super) fn ganglia(p: &mut Process, m: &mut Mri, s: &mut Mri) -> Result<(), Stop> {
    const CENTRES: [[f32; 3]; 2] = [[-30.0, 5.0, 5.0], [30.0, 5.0, 5.0]];
    const NEAR: f32 = 25.0;
    p.put_err(b"filling basal ganglia....\n");
    let size = extents(m);
    let around = Bits::of(size, bytes(m), |v| (85..=110).contains(&v)).inner(3, 1);
    let mut marked = like(p, m, types::UCHAR, 1)?;
    let (from, to) = (bytes(m), bytes_mut(&mut marked));
    for i in around.places().filter(|&i| from[i] <= 105) {
        to[i] = GANGLIA;
    }
    p.mri_close(&mut marked, Dst::Src)?;
    let mut segments = p.mri_segment(&marked, 1.0, 255.0)?;
    let n = segments.nsegments;
    let line = format!("segmenting thick gray regions: {n} 7 mm segments found\n");
    p.put_err(line.as_bytes());
    for _ in 0..14 {
        p.mri_segment_dilate_threshold(&mut segments, m, m, 80, 100)?;
    }
    let mut points = Points {
        last: [0.0; 3],
        option: "-fillbg",
    };
    let mut out = like(p, m, types::UCHAR, 1)?;
    for k in 0..n {
        let centre = centre(&segments, k);
        let tal = points.of(p, m, centre.map(f64::from))?.map(|v| v as f32);
        let away = CENTRES.map(|c| {
            let d: [f32; 3] = std::array::from_fn(|k| tal[k] - c[k]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        });
        if away.iter().any(|&d| d < NEAR) {
            let area = count(&segments, k);
            let line = format!(
                "filling segment {k} with {area} voxels\n\tc = (%2.1f,%2.1f,%2.1f) tal (%2.1f,%2.1f,%2.1f), dist %2.1f,%2.1f\n"
            );
            let numbers = [&centre[..], &tal, &away].concat();
            p.put_err(&floats(&line, &numbers));
            p.mri_segment_to_image(m, Dst::Given(&mut out), &segments, k)?;
        }
    }
    let mut filled = 0;
    for (s, o) in bytes_mut(s).iter_mut().zip(bytes(&out)) {
        if *o > 0 {
            (*s, filled) = ((*s).max(GANGLIA), filled + 1);
        }
    }
    if p.gdiag & DIAG_SHOW != 0 {
        p.put_err(format!("{filled} basal ganglia points filled\n").as_bytes());
    }
    Ok(())
}

fn centre(of: &Segmentation, k: i32) -> [f32; 3] {
    of.segments[k as usize].centroid
}

fn count(of: &Segmentation, k: i32) -> usize {
    of.segments[k as usize].voxels.len()
}

/// Step 12.
pub(super) fn ventricles(p: &mut Process, m: &mut Mri, s: &mut Mri) -> Result<(), Stop> {
    p.put_err(b"filling ventricles....\n");
    let copied = p.mri_copy(s, None)?.new_object();
    let mut outside = copied.ok_or(Stop::Exit(1))?;
    let [w, h, _] = extents(m).map(|n| n.max(0) as usize);
    for slice in bytes_mut(&mut outside).chunks_mut((w * h).max(1)) {
        for v in slice.iter_mut().filter(|v| **v == VENTRICLES) {
            *v = VENTRICLES - 1;
        }
        flood(slice, [w, h]);
    }
    let inside = p.mri_complement(&mut outside, Dst::New)?;
    let mut inside = made(p, inside)?;
    drop(outside);
    for v in bytes_mut(&mut inside).iter_mut().filter(|v| **v == 1) {
        *v = VENTRICLES;
    }
    let segments = p.mri_segment(&inside, 1.0, 255.0)?;
    let n = segments.nsegments;
    p.put_err(format!("{n} segments found...\n").as_bytes());
    let mut points = Points {
        last: [0.0; 3],
        option: "-fillv",
    };
    let mut out: Option<Mri> = None;
    for k in 0..n {
        let b = segments.segments[k as usize].bounds;
        let area = count(&segments, k);
        if area < 100 || b[5] - b[4] < 7 {
            continue;
        }
        let centre = centre(&segments, k);
        let tal = points.of(p, m, centre.map(f64::from))?.map(|v| v as f32);
        let line = format!(
            "added segment {k}, nvox={area}, bbox [{}:{}, {}:{}, {}:{}]\n\tc = %2.1f, %2.1f, %2.1f (tal = %2.1f, %2.1f, %2.1f)\n",
            b[0], b[1], b[2], b[3], b[4], b[5]
        );
        p.put_err(&floats(&line, &[&centre[..], &tal].concat()));
        let to = match &mut out {
            Some(out) => out,
            None => out.insert(like(p, &inside, types::UCHAR, 1)?),
        };
        p.mri_segment_to_image(&mut inside, Dst::Given(to), &segments, k)?;
    }
    let Some(mut out) = out else {
        if p.mode().reproduce() {
            p.note(&FS_1227, "FreeSurfer's crash");
            points.of(p, m, [0.0; 3])?;
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1227, "nothing added");
        return Ok(());
    };
    for i in 0..bytes(&out).len() {
        if bytes(&out)[i] == 0 {
            continue;
        }
        let at = [i % w, i / w % h, i / w / h].map(|c| c as f64);
        if points.of(p, m, at)?[0].abs() < 5.0 {
            bytes_mut(&mut out)[i] = 0;
        }
    }
    for (s, o) in bytes_mut(s).iter_mut().zip(bytes(&out)) {
        *s = (*s).max(*o);
    }
    Ok(())
}

/// The voxels of 0 of a slice that a path of others joins to its first one, through the eight around
/// each, become [`VENTRICLES`]; so does the first one, whatever it holds.
fn flood(slice: &mut [u8], [w, h]: [usize; 2]) {
    let Some(first) = slice.first_mut() else {
        return;
    };
    *first = VENTRICLES;
    let mut left = vec![0];
    while let Some(i) = left.pop() {
        let (x, y) = (i % w, i / w);
        for y in y.saturating_sub(1)..(y + 2).min(h) {
            for x in x.saturating_sub(1)..(x + 2).min(w) {
                let j = y * w + x;
                if slice[j] == 0 {
                    slice[j] = VENTRICLES;
                    left.push(j);
                }
            }
        }
    }
}
