// SPDX-License-Identifier: Apache-2.0
//! The corpus callosum in the white matter alone (`specs/mri_cc.md` §3): the highest bridge of white
//! matter near the middle of the Talairach space, its sagittal slices without the fornix ([`cut`]).

use std::sync::Mutex;

use larmorx_core::defects::{FS_1205, FS_1206, FS_1207, FS_1210};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::{Lta, Mri, Region, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::resample::orientation;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::talairach::TalPoint;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::cut::cut;
use super::{CRASHED, Callosum, Job, failed};
use crate::mri_fill::moved::Moved;
use crate::text::doubles;
use crate::transform::{self, Kind};
use crate::voxels::Reading;

/// The fill's own labels, taken out first.
const LABELS: [f32; 5] = [200.0, 210.0, 220.0, 230.0, 240.0];
/// White matter in the Talairach space, and its value there.
const THRESHOLD: f32 = 54.0;
const WHITE: f32 = 110.0;
/// The callosum's value, and what is more than half of it.
const VALUE: f32 = 100.0;
const HALF: f32 = 49.0;
/// The smallest value of white matter (`WM_MIN_VAL`).
const ON: i32 = 5;
/// Slices that FreeSurfer's tables hold, and those its choice of the middle reads.
const TABLE: i32 = 42;
const READ: i32 = 17;
/// The callosum's area in mm², and a slice's that is too small to be of it.
const AREA: [f64; 2] = [350.0, 1400.0];
const TINY: i32 = 100;
/// The C library's `errno` for a file that is not there.
const NO_SUCH_FILE: i32 = 2;

fn made(out: VolOut) -> Result<Mri, Stop> {
    match out {
        VolOut::New(m) => Ok(m),
        _ => Err(CRASHED),
    }
}

/// A space of the white matter's grid, its centre a transform's.
fn space(p: &mut Process, m: &Mri, lta: &Lta) -> Result<Mri, Stop> {
    let mut out = crate::voxels::like(p, m, m.kind, 1)?;
    p.modify_talairach_cras(&mut out, Some(lta))?;
    Ok(out)
}

/// A volume moved by a transform into another's grid, two values there: 0 below a threshold, else
/// `high`.
struct Moving<'a> {
    by: Option<Matrix>,
    /// What FreeSurfer calls it.
    named: &'a str,
    threshold: f32,
    high: f32,
    threads: usize,
}

impl Moving<'_> {
    fn run(&self, p: &mut Process, m: &mut Mri, to: &mut Mri) -> Result<(), Stop> {
        p.put_err(format!("{} transform\n", self.named).as_bytes());
        p.matrix_print(Some(true), self.by.as_ref(), 5);
        if !self.quickly(p, m, to)? {
            let how = sample_type::TRILINEAR;
            p.mri_linear_transform_interp(m, Dst::Given(to), self.by.as_ref(), how)?;
            p.mri_binarize(to, Dst::Src, self.threshold, 0.0, self.high)?;
        }
        Ok(())
    }

    /// The same where most voxels are far from the threshold: only those near it are sampled as the
    /// library does.
    fn quickly(&self, p: &mut Process, m: &Mri, to: &mut Mri) -> Result<bool, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth];
        let kinds = [types::UCHAR, types::SHORT, types::INT, types::FLOAT];
        let plain = kinds.contains(&m.kind) && kinds.contains(&to.kind);
        if !plain || m.nframes != 1 || to.nframes != 1 || size.iter().any(|&n| n < 1) {
            return Ok(false);
        }
        let Some(moved) = Moved::new(p, m, self.by.as_ref())? else {
            return Ok(false);
        };
        let values = Reading::of(p, m, 0)?;
        if !values.all_of(self.threads, |v| v.abs() < 1e6) {
            return Ok(false);
        }
        let floats;
        let source: Source<'_> = match values.bytes() {
            Some(bytes) => Source::Bytes(bytes),
            None => {
                floats = crate::voxels::frame(p, m, 0, self.threads)?;
                Source::Floats(&floats)
            }
        };
        let within = source.within(size);
        // (whole numbers are rounded before they are compared)
        let whole = to.kind != types::FLOAT;
        let threshold = f64::from(self.threshold) - if whole { 0.5 } else { 0.0 };
        let g = &to.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let mut on = vec![0u8; w * h * d];
        let near = Mutex::new(Vec::new());
        crate::segmentation::parallel(self.threads, || {
            let rows = on.par_chunks_mut(w.max(1)).enumerate();
            rows.for_each(|(r, row)| {
                let at = [(r % h) as i32, (r / h) as i32];
                let mut close = Vec::new();
                moved.each_near(within, at, row, |x, v, place| {
                    let Some(value) = source.between(size, place) else {
                        return;
                    };
                    if (value - threshold).abs() < 0.01 {
                        close.push(r * w + x);
                    } else if value > threshold {
                        *v = 1;
                    }
                });
                if !close.is_empty()
                    && let Ok(mut near) = near.lock()
                {
                    near.extend(close);
                }
            });
        });
        let near = near.into_inner().map_err(|_| CRASHED)?;
        for k in near {
            let at = [k % w, k / w % h, k / w / h].map(|v| v as i32);
            let [x, y, z] = at;
            let value = moved.between(p, m, at)?;
            p.mri_set_vox_val(to, x, y, z, 0, value, 0)?;
            on[k] = u8::from(p.mri_get_vox_val(to, x, y, z, 0, 0)? >= self.threshold);
        }
        let size = to.bytes_per_vox as usize;
        let high = crate::voxels::encode(to.kind, self.high).ok_or(CRASHED)?;
        let voxels = to.voxels.as_deref_mut().unwrap_or_default();
        for (v, on) in voxels.chunks_exact_mut(size).zip(on) {
            if on != 0 {
                v.copy_from_slice(&high[..size]);
            } else {
                v.fill(0);
            }
        }
        to.geom.ras_good_flag = 1;
        Ok(true)
    }
}

/// A volume's values.
enum Source<'a> {
    Bytes(&'a [u8]),
    Floats(&'a [f32]),
}

impl Source<'_> {
    fn at(&self, k: usize) -> f64 {
        match self {
            Source::Bytes(v) => f64::from(v[k]),
            Source::Floats(v) => f64::from(v[k]),
        }
    }

    /// The first and last column, row and slice of the values that are not 0.
    fn within(&self, [w, h, _]: [i32; 3]) -> [[i32; 2]; 3] {
        let (w, h) = (w as usize, h as usize);
        let count = match self {
            Source::Bytes(v) => v.len(),
            Source::Floats(v) => v.len(),
        };
        let mut out = [[i32::MAX, -1]; 3];
        for r in 0..count / w {
            let is = |x: &usize| self.at(r * w + x) != 0.0;
            let Some(first) = (0..w).find(is) else {
                continue;
            };
            let last = (0..w).rfind(is).unwrap_or(first);
            for (o, [a, b]) in out.iter_mut().zip([[first, last], [r % h; 2], [r / h; 2]]) {
                *o = [o[0].min(a as i32), o[1].max(b as i32)];
            }
        }
        out
    }

    /// The value between eight voxels, none outside the volume.
    #[inline(always)]
    fn between(&self, size: [i32; 3], at: [f64; 3]) -> Option<f64> {
        let mut low = [0usize; 3];
        let mut step = [0usize; 3];
        let mut part = [0f64; 3];
        for k in 0..3 {
            let c = at[k];
            let nearest = c.round_ties_even();
            if !(nearest >= 0.0 && nearest < f64::from(size[k])) {
                return None;
            }
            let c = c.max(0.0);
            low[k] = c as usize;
            step[k] = usize::from((low[k] as i32) < size[k] - 1);
            part[k] = c - low[k] as f64;
        }
        let (row, slice) = (size[0] as usize, size[0] as usize * size[1] as usize);
        let first = (low[2] * slice) + low[1] * row + low[0];
        let along = |k: usize| {
            let a = self.at(k);
            a + (self.at(k + step[0]) - a) * part[0]
        };
        let across = |k: usize| {
            let a = along(k);
            a + (along(k + step[1] * row) - a) * part[1]
        };
        let a = across(first);
        Some(a + (across(first + step[2] * slice) - a) * part[2])
    }
}

/// The transform's rotation: its columns of length 1, its translation.
fn rotation_of(p: &mut Process, m: &Matrix) -> Result<Matrix, Stop> {
    let mut turned = m.clone();
    (1..=3).for_each(|r| turned.set(r, 4, 0.0));
    let mut scales = Matrix::zeros(4, 4, MATRIX_REAL);
    scales.set(4, 4, 1.0);
    for k in 1..=3 {
        let mut unit = Matrix::zeros(4, 1, MATRIX_REAL);
        unit.set(k, 1, 1.0);
        let Returned::New(column) = p.matrix_multiply(Some(&turned), Some(&unit), None)? else {
            return Err(CRASHED);
        };
        let length = p.vector_len(&column);
        let zero = f64::from(length).abs() < f64::from(f32::EPSILON);
        let scale = if zero {
            1.0
        } else {
            (1.0 / f64::from(length)) as f32
        };
        scales.set(k, k, scale);
    }
    let mut out = super::plane::product(p, &turned, &scales)?;
    (1..=3).for_each(|r| out.set(r, 4, m.at(r, 4)));
    Ok(out)
}

/// The callosum by the white matter; whether something was not written.
pub fn run(p: &mut Process, job: &mut Job) -> Result<bool, Stop> {
    let name = job.name(p, b"wm", 293);
    p.put_out(&[b"reading white matter volume from ", &name[..], b"\n"].concat());
    let read = job.reader.read_named(p, &name)?;
    let file = job.name(p, b"transforms/talairach.xfm", 300);
    let Some(mut lta) = transform::read(p, &file, Kind::Named, false)? else {
        if p.errno == 0 {
            p.errno = NO_SUCH_FILE;
        }
        let text = [b"ERROR: cound not load lta from ", &file[..], b".\n"].concat();
        p.error_exit(codes::BAD_PARM, &text)?;
        return Err(Stop::Exit(252));
    };
    let using: [&[u8]; 3] = [
        b"INFO: Using ",
        &file,
        b" and its offset for Talairach volume ...\n",
    ];
    let using = using.concat();
    let Some(mut m) = read else {
        if p.mode().reproduce() {
            // (the line above waits in the buffer that the crash loses)
            p.note(&FS_1205, "FreeSurfer's crash");
            return Err(CRASHED);
        }
        p.put_out(&using);
        p.note(&FS_1205, "an error");
        let text = [b"could not read white matter volume from ", &name[..]].concat();
        return Err(failed(p, codes::NO_FILE, &text));
    };
    p.put_out(&using);
    for label in LABELS {
        p.mri_replace_values(&mut m, Dst::Src, label, 0.0)?;
    }
    // §3.1: the Talairach space, and the white matter only turned as there
    let threads = job.threads;
    let into = |by: Option<Matrix>, [threshold, high]: [f32; 2]| Moving {
        by,
        named: "voxel to talairach voxel",
        threshold,
        high,
        threads,
    };
    let mut tal = space(p, &m, &lta)?;
    let by = p.mtal_voxel_from_voxel(&m, Some(&lta))?;
    into(by, [THRESHOLD, WHITE]).run(p, &mut m, &mut tal)?;
    let affine = lta.xforms[0].m_l.clone().ok_or(CRASHED)?;
    let mut turn = lta.clone();
    turn.xforms[0].m_l = Some(rotation_of(p, &affine)?);
    // (FreeSurfer makes the turned white matter here too, and never looks at it)
    let mut upright = space(p, &m, &turn)?;
    let by = p.mtal_voxel_from_voxel(&m, Some(&turn))?;
    p.put_err(b"voxel to talairach voxel transform\n");
    p.matrix_print(Some(true), by.as_ref(), 5);
    let mut callosum = crate::voxels::like(p, &tal, tal.kind, 1)?;
    let found = seed(p, &mut tal)?;
    let seed = match found {
        Some(world) => match middle(p, &mut tal, &mut callosum, world)? {
            Some(seed) => Ok(seed),
            None => Err(world),
        },
        None => Err([0.0, 0.0, 27.0]),
    };
    // §3.5: back in the white matter's own space
    let seed = match seed {
        Ok(seed) => seed,
        Err(world) if p.mode().reproduce() => {
            p.note(&FS_1210, "millimetres read as a voxel");
            world
        }
        Err([x, y, z]) => {
            p.note(&FS_1210, "the point's voxel");
            p.world_to_voxel(&mut tal.geom, x, y, z)?
        }
    };
    drop(tal);
    let by = p.mvoxel_from_tal_voxel(&m, Some(&lta))?;
    let back = Moving {
        named: "talairach voxel to voxel",
        ..into(by, [HALF, VALUE])
    };
    back.run(p, &mut callosum, &mut m)?;
    let output = job.name(p, b"cc_org.mgz", 420);
    let text: [&[u8]; 3] = [
        b"writing corpus callosum in original space to ",
        &output,
        b"...\n",
    ];
    p.put_out(&text.concat());
    let status = p.mri_write(&mut m, &output, -1)?;
    let wrong = job.not_written(p, status);
    let at = (seed[0], seed[1], seed[2]);
    let (_, own) = p.talairach_point(TalPoint::TalairachVoxelToVoxel, &callosum, at, Some(&lta))?;
    let own = own.unwrap_or(seed);
    drop(callosum);
    let by = p.mtal_voxel_from_voxel(&m, Some(&turn))?;
    into(by, [HALF, VALUE]).run(p, &mut m, &mut upright)?;
    drop(m);
    let at = (own[0], own[1], own[2]);
    let kind = TalPoint::VoxelToTalairachVoxel;
    let (_, centre) = p.talairach_point(kind, &upright, at, Some(&turn))?;
    lta.xforms.clear();
    let g = &upright.geom;
    let mut last = Callosum::new([g.width, g.height, g.depth], VALUE as i32);
    last.centre = centre.unwrap_or(own);
    let values = Reading::of(p, &upright, 0)?;
    crate::voxels::in_pieces(job.threads, &mut last.codes, |start, codes| {
        let mut v = [0f32; crate::voxels::PIECE];
        let v = &mut v[..codes.len()];
        values.read(start, v);
        for (code, v) in codes.iter_mut().zip(v) {
            *code = u8::from(*v != 0.0);
        }
    });
    let kind = upright.kind;
    let counts = last.divide(p, (job.o.divisions, job.o.thickness), kind)?;
    job.measure(p, &counts)?;
    Ok(wrong)
}

fn smallest_size(m: &Mri) -> f64 {
    let g = &m.geom;
    let [x, y, z] = [g.xsize, g.ysize, g.zsize].map(f64::from);
    x.min(y).min(z)
}

fn nearest(p: &mut Process, at: [f64; 3]) -> [i32; 3] {
    at.map(|v| p.nint(v))
}

/// §3.2: a point of the callosum: the bridge of white matter that begins lowest near the middle.
fn seed(p: &mut Process, tal: &mut Mri) -> Result<Option<[f64; 3]>, Stop> {
    let v = smallest_size(tal);
    let [spread, thin, thick] = [10.0, 3.0, 20.0].map(|mm: f64| i64::from((mm / v).ceil() as i32));
    let mut region = Region::default();
    p.mri_bounding_box(tal, 1, &mut region)?;
    let origin = p.world_to_voxel(&mut tal.geom, 0.0, 0.0, 0.0)?;
    let [xv, yv, zv] = nearest(p, origin);
    p.put_out(format!("original seed found at x={xv}, y={yv} z={zv} \n").as_bytes());
    let width = tal.geom.width;
    let mut kept = [0i64; 2];
    let (mut top, mut longest) = (0i32, 0i64);
    let (mut open, mut count) = (false, 0i64);
    for x in i64::from(xv) - spread..=i64::from(xv) + spread {
        let column = x as i32;
        let mut e = 50;
        while yv - e >= 0 && yv + e <= 256 {
            let from = yv - e;
            let to = yv + e;
            e += 10;
            let mut first = None;
            for y in from..to {
                let value = p.mri_get_vox_val(tal, column, y, zv, 0, 0)?;
                if p.nint(f64::from(value)) >= ON {
                    first = Some(y);
                    break;
                }
            }
            let Some(y) = first else {
                continue;
            };
            let mut run = 0i64;
            while y + (run as i32) < width
                && p.mri_get_vox_val(tal, column, y + run as i32, zv, 0, 0)? != 0.0
            {
                run += 1;
            }
            // (the first run of the column, whatever its length, ends the search in it)
            if !(run > thin && run < thick) {
                break;
            }
            if y > top || (y == top && run > longest) {
                kept = [x, i64::from(y) + run / 2];
                (top, longest) = (y, run);
            } else if y == top && run == longest && (x == kept[0] + 1 || open) {
                open = true;
                count += 1;
            } else if open {
                kept[0] += count / 2;
                open = false;
            }
            break;
        }
    }
    if top == 0 {
        return Ok(None);
    }
    let [x, y] = kept.map(|v| v as f64);
    let world = p.voxel_to_world(&mut tal.geom, x, y, f64::from(zv))?;
    p.put_out(format!("{x}, {y}, {zv}\n").as_bytes());
    Ok(Some(world))
}

/// §3.3: the callosum's sagittal slices, and its middle one's voxel.
fn middle(
    p: &mut Process,
    tal: &mut Mri,
    callosum: &mut Mri,
    world: [f64; 3],
) -> Result<Option<[f64; 3]>, Stop> {
    let v = smallest_size(tal);
    let slices = (21.0 / v).ceil() as i32;
    let most = (AREA[1] / (v * v)).ceil() as i32;
    let least = (AREA[0] / (v * v)).floor() as i32;
    let half = ((10.0 / v).floor() as i32).max(1);
    if slices > TABLE {
        p.note(&FS_1206, "an error");
        let text = format!(
            "the white-matter path takes voxels of 0.5 mm or more (the smallest here {v} mm: {slices} slices, at most {TABLE})"
        );
        return Err(failed(p, codes::BAD_PARM, text.as_bytes()));
    }
    if slices < READ {
        p.note(&FS_1207, "0 for the slices there are none of");
    }
    let mut areas = vec![0i32; TABLE as usize];
    let mut whole = vec![false; TABLE as usize];
    let [wx, wy, wz] = world;
    for s in 0..slices {
        let x = wx + f64::from(s - half);
        let mut i = 0;
        let (mut plane, mut region, mut at, mut row);
        let mut area;
        loop {
            let place = p.world_to_voxel(&mut tal.geom, x, wy, wz)?;
            row = place[1];
            at = nearest(p, place);
            at[1] -= i;
            let mut source =
                made(p.mri_extract_plane(tal, Dst::New, orientation::SAGITTAL, at[0])?)?;
            area = 0;
            let seed = [at[2], at[1], 0];
            plane = made(p.mri_fill_fg(&mut source, Dst::New, seed, ON, 100, &mut area)?)?;
            region = Region::default();
            p.mri_bounding_box(&plane, 1, &mut region)?;
            if i > 0 {
                p.put_out(format!("moved {i} in slice {s} \n").as_bytes());
            }
            if !(area < TINY && i < 5) {
                break;
            }
            i += 1;
        }
        // (the volume's width, where FreeSurfer means the slice's)
        let width = tal.geom.width;
        let ends = [region.x + region.dx, region.y + region.dy];
        if region.x == 0 || region.y == 0 || ends.iter().any(|&e| e >= width - 1) {
            area = 0;
        }
        let above = p.nint(row) - region.y;
        let low = f64::from(region.dy) < 3.5 * (row - f64::from(region.y));
        if area > 1100 && above > 11 && low {
            whole[s as usize] = true;
        } else {
            area = cut(p, &mut plane, [at[2], at[1]])?;
        }
        areas[s as usize] = area;
        p.mri_fill_plane(&plane, callosum, orientation::SAGITTAL, at[0], 100)?;
    }
    let mut best = None::<(i32, i32)>;
    for c in 6..=14 {
        let sum: i32 = areas[c - 2..=c + 2].iter().sum();
        if sum < best.map_or(50_000, |b| b.0) && sum >= 5 * least && sum <= 5 * most {
            best = Some((sum, c as i32));
        }
    }
    let Some((_, c)) = best else {
        let text = b"mri_cc: could not find valid seed for the cc";
        p.error_printf(codes::BAD_PARM, text);
        return Ok(None);
    };
    let mut by = (c - half) / 2;
    p.put_out(format!("find offset as {by} using area\n").as_bytes());
    let centre = half + by;
    let flagged = |from: i32, to: i32| {
        let range = (centre + from).max(0)..=(centre + to).min(TABLE - 1);
        range.filter(|&c| whole[c as usize]).count() as i32
    };
    let shift = flagged(-6, -1) - flagged(1, 6);
    by += shift;
    p.put_out(format!("find offset as {shift} using shifting\n").as_bytes());
    if by.abs() >= 5 {
        by = 5 * by.signum();
    }
    let x = wx + f64::from(by);
    let at = p.world_to_voxel(&mut tal.geom, x, wy, wz)?;
    p.put_out(&doubles(
        "updating initial cc seed to Tal vol (%.2f, %.2f, %.2f) TAL (%.2f, %.2f, %.2f)\n",
        &[at[0], at[1], at[2], x, wy, wz],
    ));
    Ok(Some(at))
}
