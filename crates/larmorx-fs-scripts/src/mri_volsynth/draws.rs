// SPDX-License-Identifier: Apache-2.0
//! The distributions and shapes (`specs/mri_volsynth.md` §3): each a volume of floats on the grid asked for.

use larmorx_core::defects::{FS_2000, FS_2003, FS_2004, FS_2517, FS_2519, FS_2520};
use larmorx_core::ranlux::Ranlux;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::text::doubles;

use super::options::{Options, lacking};
use crate::CRASHED;

/// Columns, rows, slices, frames.
pub(super) type Size = [i32; 4];

/// A distribution drawn from RANLUX389.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Field {
    Chi2(f64),
    Z,
    T(f64),
    F(f64, f64),
}

impl Field {
    fn draw(self, r: &mut Ranlux) -> f64 {
        let v = match self {
            Field::Chi2(n) => r.chisq(n),
            Field::Z => r.gaussian(1.0),
            Field::T(n) => r.tdist(n),
            Field::F(n, d) => r.fdist(n, d),
        };
        v.unwrap_or(f64::NAN)
    }

    /// Its mean and standard deviation.
    pub fn moments(self) -> [f64; 2] {
        match self {
            Field::Chi2(n) => [n, (2.0 * n).sqrt()],
            Field::Z => [0.0, 1.0],
            Field::T(n) => [0.0, (n / (n - 2.0)).sqrt()],
            Field::F(n, d) => {
                let square = 2.0 * d * d * (n + d - 2.0);
                let below = n * (d - 2.0) * (d - 2.0) * (d - 4.0);
                [d / (d - 2.0), (square / below).sqrt()]
            }
        }
    }
}

/// The volume, and the distribution that a rescaling after the smoothing goes back to.
pub(super) struct Made {
    pub volume: Mri,
    pub field: Option<Field>,
}

/// The volume of the distribution asked for; `template`: whether the grid is a volume's.
pub(super) fn synthesize(
    p: &mut Process,
    o: &Options,
    size: Size,
    voxel: [f32; 3],
    template: bool,
    points: &[[f32; 3]],
) -> Result<Made, Stop> {
    let [w, h, d, frames] = size;
    let plain = |volume| Made {
        volume,
        field: None,
    };
    let fresh = |p: &mut Process, r: VolOut| match r {
        VolOut::New(m) => Ok(m),
        _ => {
            let _ = p;
            Err(Stop::Exit(1))
        }
    };
    let (n, den) = (f64::from(o.numerator), f64::from(o.freedom));
    let dof = f64::from(o.freedom);
    Ok(match &o.distribution[..] {
        b"gaussian" => {
            let (mean, deviation) = (o.mean as f32, o.deviation as f32);
            let m = p.mri_randn(w, h, d, frames, mean, deviation, None)?;
            plain(fresh(p, m)?)
        }
        b"uniform" => {
            let mut m = empty(p, size)?;
            each(&mut m, |_| p.drand48_state().drand48() as f32);
            plain(m)
        }
        b"const" => {
            let m = p.mri_const(w, h, d, frames, o.a as f32, None)?;
            plain(fresh(p, m)?)
        }
        b"sphere" => plain(sphere(p, o, size, voxel)?),
        b"delta" => plain(delta(p, o, size)?),
        b"chi2" => {
            p.put_out(format!("Synthesizing chi2 with dof={}\n", o.freedom).as_bytes());
            drawn(p, o, size, Field::Chi2(dof))?
        }
        b"z" => {
            p.put_out(b"Synthesizing z \n");
            drawn(p, o, size, Field::Z)?
        }
        b"t" => {
            p.put_out(format!("Synthesizing t with dof={}\n", o.freedom).as_bytes());
            drawn(p, o, size, Field::T(dof))?
        }
        b"F" => {
            let (num, den_) = (o.numerator, o.freedom);
            p.put_out(format!("Synthesizing F with num={num} den={den_}\n").as_bytes());
            drawn(p, o, size, Field::F(n, den))?
        }
        b"tr" => {
            let text = format!(
                "Synthesizing t with dof={} as ratio of z/sqrt(chi2)\n",
                o.freedom
            );
            p.put_out(text.as_bytes());
            let mut r = p.rf_spec_init(o.seed as u64).generator;
            let above = field(p, size, &mut r, Field::Z)?;
            let mut m = field(p, size, &mut r, Field::Chi2(dof))?;
            let root = |b: f32| f64::from(b).sqrt() as f32;
            ratio(p, &above, &mut m, root, dof.sqrt() as f32);
            Made {
                volume: m,
                field: Some(Field::T(dof)),
            }
        }
        b"Fr" => {
            let (num, den_) = (o.numerator, o.freedom);
            let text = format!("Synthesizing F with num={num} den={den_} as ratio of two chi2\n");
            p.put_out(text.as_bytes());
            let mut r = p.rf_spec_init(o.seed as u64).generator;
            let above = field(p, size, &mut r, Field::Chi2(n))?;
            let mut m = field(p, size, &mut r, Field::Chi2(den))?;
            ratio(p, &above, &mut m, |b| b, (den / n) as f32);
            Made {
                volume: m,
                field: Some(Field::F(n, den)),
            }
        }
        b"voxcrs" => {
            p.put_out(b"Filling with vox CRS\n");
            plain(indices(p, o, size, template, 3)?)
        }
        name @ (b"crs" | b"sliceno" | b"indexno") => {
            let (title, count) = match name {
                b"crs" => ("CRS \n", 3),
                b"sliceno" => ("SliceNo \n", 1),
                _ => ("IndexNo \n", 1),
            };
            p.put_out(title.as_bytes());
            if !template {
                let text = [b"ERROR: need --temp with ", name, b"\n"].concat();
                p.put_out(&text);
                return Err(Stop::Exit(1));
            }
            plain(indices(p, o, size, template, count)?)
        }
        b"boundingbox" => {
            p.put_out(b"Setting bounding box \n");
            plain(block(p, o, size, template)?)
        }
        b"checker" => {
            p.put_out(b"Checker \n");
            if !template {
                return Err(lacking(p, "--checker needs --template"));
            }
            let mut m = empty(p, size)?;
            each(&mut m, |[x, y, z, f]| {
                let v = (x % 2 + 1 + 2 * (y % 2)) as f32;
                let v = if z % 2 == 1 { -v } else { v };
                if f % 2 == 1 { 10.0 * v } else { v }
            });
            plain(m)
        }
        b"grid" => {
            let [dx, dy, dz] = o.grid;
            p.put_out(format!("Grid {dx} {dy} {dz}\n").as_bytes());
            plain(grid(p, o, size)?)
        }
        b"cube" => plain(cube(p, o, size, voxel)?),
        b"cp" => {
            p.put_out(b"Synthesizing control points volume \n");
            if !template && o.points_named {
                return Err(lacking(p, "--cp needs --template"));
            }
            let mut m = empty(p, size)?;
            let mut outside = false;
            for q in points {
                let at = q.map(|v| p.nint(v.into()));
                if (0..3).any(|k| !(0..size[k]).contains(&at[k])) {
                    outside = true;
                } else if frames > 0 {
                    let k = (at[2] as usize * h as usize + at[1] as usize) * w as usize;
                    let to = &mut voxels(&mut m)[k + at[0] as usize];
                    *to = (f32::from_le_bytes(*to) + 1.0).to_le_bytes();
                }
            }
            if outside {
                let reproduce = p.mode().reproduce();
                let told = ["the points outside left out", "FreeSurfer's crash"];
                p.note(&FS_2519, told[usize::from(reproduce)]);
                if reproduce {
                    return Err(Stop::Exit(CRASHED));
                }
            }
            plain(m)
        }
        name => {
            let text = [
                b"ERROR: pdf ",
                name,
                b" unrecognized, must be gaussian, uniform,\nconst, delta, checker\n",
            ];
            p.put_out(&text.concat());
            return Err(Stop::Exit(1));
        }
    })
}

/// A volume of floats, all 0.
fn empty(p: &mut Process, [w, h, d, frames]: Size) -> Result<Mri, Stop> {
    p.mri_alloc_sequence(w, h, d, types::FLOAT, frames)
}

fn voxels(m: &mut Mri) -> &mut [[u8; 4]] {
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    voxels.as_chunks_mut::<4>().0
}

/// Each voxel's value from its column, row, slice and frame, columns first.
fn each(m: &mut Mri, mut value: impl FnMut([i32; 4]) -> f32) {
    let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(1) as usize);
    for (k, to) in voxels(m).iter_mut().enumerate() {
        let at = [k % w, k / w % h, k / w / h % d, k / w / h / d].map(|v| v as i32);
        *to = value(at).to_le_bytes();
    }
}

/// Draws of a distribution: frames first, then slices, rows, columns.
fn field(p: &mut Process, size: Size, r: &mut Ranlux, field: Field) -> Result<Mri, Stop> {
    let mut m = empty(p, size)?;
    let [w, h, d, frames] = size.map(|n| n.max(0) as usize);
    let to = voxels(&mut m);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                for f in 0..frames {
                    let v = field.draw(r) as f32;
                    to[((f * d + z) * h + y) * w + x] = v.to_le_bytes();
                }
            }
        }
    }
    let notices = r.take_notices();
    notices.into_iter().for_each(|n| p.note(n.defect, n.detail));
    Ok(m)
}

fn drawn(p: &mut Process, o: &Options, size: Size, f: Field) -> Result<Made, Stop> {
    let mut r = p.rf_spec_init(o.seed as u64).generator;
    Ok(Made {
        volume: field(p, size, &mut r, f)?,
        field: Some(f),
    })
}

/// `scale a / below(b)` of every voxel, 0 where that is 0. FreeSurfer divides the first frame alone (FS-2517).
fn ratio(p: &mut Process, above: &Mri, m: &mut Mri, below: impl Fn(f32) -> f32, scale: f32) {
    let mut divided = usize::MAX;
    if m.nframes > 1 {
        let reproduce = p.mode().reproduce();
        let told = ["every frame a ratio", "the first frame alone a ratio"];
        p.note(&FS_2517, told[usize::from(reproduce)]);
        if reproduce {
            divided = m.vox_per_vol as usize;
        }
    }
    let above = above.voxels.as_deref().unwrap_or_default();
    let pairs = voxels(m).iter_mut().zip(above.as_chunks::<4>().0);
    for (k, (to, a)) in pairs.enumerate() {
        let (a, b) = (f32::from_le_bytes(*a), below(f32::from_le_bytes(*to)));
        let v = match b {
            _ if k >= divided => a,
            0.0 => 0.0,
            b => a / b,
        };
        *to = (v * scale).to_le_bytes();
    }
}

fn sphere(p: &mut Process, o: &Options, size: Size, voxel: [f32; 3]) -> Result<Mri, Stop> {
    let half = [size[0], size[1], size[2]].map(|n| n as f32 / 2.0);
    let radius = match o.radius_mm {
        Some(mm) => {
            let mean = (voxel[0] + voxel[1] + voxel[2]) / 3.0;
            mm / f64::from(mean)
        }
        None if o.radius < 0.0 => {
            let square: f64 = half.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
            square.sqrt() / 2.0
        }
        None => o.radius,
    };
    p.put_out(&doubles("voxradius = %f\n", &[radius]));
    let middle = if o.middle_given {
        o.middle
    } else {
        std::array::from_fn(|k| size[k] / 2)
    };
    let most = radius * radius;
    // (the squared distance; and whether it is more than an `int` holds)
    let square = |at: [i32; 3]| -> i128 {
        (0..3)
            .map(|k| (i128::from(at[k]) - i128::from(middle[k])).pow(2))
            .sum()
    };
    let far = (0..8).any(|corner| {
        square(std::array::from_fn(|k| {
            if corner >> k & 1 == 1 { size[k] - 1 } else { 0 }
        })) > i128::from(i32::MAX)
    });
    let wrap = far && p.mode().reproduce();
    if far {
        let told = ["the distance as it is", "the sum of 32 bits"];
        p.note(&FS_2520, told[usize::from(wrap)]);
    }
    let mut m = empty(p, size)?;
    each(&mut m, |[x, y, z, _]| {
        let square = square([x, y, z]);
        let square = if wrap {
            f64::from(square as i32)
        } else {
            square as f64
        };
        if square > most { 0.0 } else { o.a as f32 }
    });
    Ok(m)
}

fn delta(p: &mut Process, o: &Options, size: Size) -> Result<Mri, Stop> {
    let at = if o.at_given {
        o.at
    } else {
        size.map(|n| n / 2)
    };
    let [x, y, z, f] = at;
    let text = format!("delta set to %g at {x} {y} {z} {f}\n");
    p.put_out(&doubles(&text, &[o.delta]));
    let mut m = empty(p, size)?;
    if (0..4).any(|k| !(0..size[k]).contains(&at[k])) {
        // (FreeSurfer writes at another voxel, or beside the volume)
        p.note(&FS_2003, "an error, status 1");
        p.put_err(b"ERROR: mri_volsynth: --delta-crsf is outside the volume\n");
        return Err(Stop::Exit(1));
    }
    each(&mut m, |here| {
        if here == at {
            o.delta as f32
        } else {
            o.background as f32
        }
    });
    Ok(m)
}

/// Volumes of a voxel's own numbers, which have a number of frames of their own (FS-2000).
fn indices(
    p: &mut Process,
    o: &Options,
    size: Size,
    template: bool,
    frames: i32,
) -> Result<Mri, Stop> {
    let [w, h, _, _] = size;
    own_frames(p, o, template, frames)?;
    let mut m = empty(p, [size[0], size[1], size[2], frames])?;
    let name = &o.distribution[..];
    each(&mut m, |[x, y, z, f]| match name {
        b"sliceno" => z as f32,
        b"indexno" => (z * h * w + y * w + x) as f32,
        _ => [x, y, z][f as usize] as f32,
    });
    Ok(m)
}

fn own_frames(p: &mut Process, o: &Options, template: bool, frames: i32) -> Result<(), Stop> {
    if template && o.frames > frames {
        let reproduce = p.mode().reproduce();
        let told = ["an error, status 1", "FreeSurfer's crash"];
        p.note(&FS_2000, told[usize::from(reproduce)]);
        if reproduce {
            return Err(Stop::Exit(CRASHED));
        }
        p.put_err(b"ERROR: mri_volsynth: --nframes does not go with this --pdf\n");
        return Err(Stop::Exit(1));
    }
    Ok(())
}

/// A box of a value in another (kept as FreeSurfer has it: one voxel more than its extent along each axis).
fn block(p: &mut Process, o: &Options, size: Size, template: bool) -> Result<Mri, Stop> {
    own_frames(p, o, template, 1)?;
    let first: [i32; 3] = std::array::from_fn(|k| o.block[k].max(0));
    let last: [i32; 3] = std::array::from_fn(|k| {
        let long = o.block[k + 3];
        first[k].wrapping_add(if long < 0 { size[k] } else { long })
    });
    let axes = [("x", "width"), ("y", "height"), ("z", "depth")];
    for (at, end) in [(first, ""), (last, "2")] {
        for k in 0..3 {
            if at[k] >= size[k] {
                let (axis, long) = axes[k];
                let text = format!("ERROR: MRIsegBoundingBox: region {axis}{end} >= {long}\n");
                p.put_out(text.as_bytes());
                return Err(Stop::Exit(1));
            }
        }
    }
    let mut m = empty(p, [size[0], size[1], size[2], 1])?;
    each(&mut m, |at| {
        let inside = (0..3).all(|k| (first[k]..=last[k]).contains(&at[k]));
        if inside { o.a as f32 } else { o.b as f32 }
    });
    Ok(m)
}

fn grid(p: &mut Process, o: &Options, size: Size) -> Result<Mri, Stop> {
    if o.grid.iter().any(|&n| n <= 0) {
        let negative = o.grid.iter().all(|&n| n != 0);
        let crash = negative && p.mode().reproduce();
        p.note(
            &FS_2004,
            ["an error, status 1", "FreeSurfer's crash"][usize::from(crash)],
        );
        if crash {
            return Err(Stop::Exit(CRASHED));
        }
        p.put_err(b"ERROR: mri_volsynth: --grid needs distances above 0\n");
        return Err(Stop::Exit(1));
    }
    let mut m = empty(p, size)?;
    each(&mut m, |at| {
        let on = (0..3).all(|k| at[k] % o.grid[k] == 0);
        if on { o.a as f32 } else { 0.0 }
    });
    Ok(m)
}

/// The middle and the eight corners of a cube.
fn cube(p: &mut Process, o: &Options, size: Size, voxel: [f32; 3]) -> Result<Mri, Stop> {
    let axes = [0, 1, 2].map(|k| {
        let n = f64::from(size[k]);
        let long = o.edge / f64::from(voxel[k]);
        [n / 2.0, (n - long) / 2.0, (n + long) / 2.0].map(|v| p.nint(v))
    });
    let [[c0, c1, c2], [r0, r1, r2], [s0, s1, s2]] = axes;
    let text = format!("Cube %f ({c0} {r0} {s0}) {c1} {c2} {r1} {r2} {s1} {s2}\n");
    p.put_out(&doubles(&text, &[o.edge]));
    let [w, h, d, _] = size;
    let text = format!("dim {w} {h} {d}, res = %f %f %f\n");
    p.put_out(&doubles(&text, &voxel.map(f64::from)));
    if (0..3).any(|k| axes[k][1] <= 0 || axes[k][2] >= size[k] - 1) {
        return Err(Stop::Exit(1));
    }
    let mut m = empty(p, size)?;
    each(&mut m, |[x, y, z, f]| {
        let at = [x, y, z];
        let middle = (0..3).all(|k| at[k] == axes[k][0]);
        let corner = (0..3).all(|k| at[k] == axes[k][1] || at[k] == axes[k][2]);
        if f == 0 && (middle || corner) {
            o.a as f32
        } else {
            0.0
        }
    });
    Ok(m)
}

/// The header of another volume with this one's voxels.
pub(super) fn with_header(p: &mut Process, from: &Mri, m: &mut Mri) -> Result<(), Stop> {
    let _ = matches!(p.mri_copy_header(from, Some(m))?, Returned::Nothing);
    Ok(())
}
