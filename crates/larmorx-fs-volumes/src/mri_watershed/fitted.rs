// SPDX-License-Identifier: Apache-2.0
//! The template deformation (`specs/mri_watershed.md` §5): the brain as what a sphere holds that was fitted to the basins,
//! then to the tissues.

use larmorx_core::math::tanh_glibc;
use larmorx_fs_core::mri::{Mri, VolGeom};
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, Grid, Until, V3, along, displaced, held, pulled, reach, three};
use super::basins::Watershed;
use super::guide::Guide;
use super::options::{Options, Template};
use super::tissues;
use super::{Size, error, local, surfaces, template};
use crate::text::doubles;

/// The brain of the input by the last surface: 1 inside.
#[allow(clippy::too_many_arguments)]
pub fn fitted(
    p: &mut Process,
    o: &Options,
    found: &Watershed,
    [input, weighted]: [&[u8]; 2],
    size: Size,
    volume: &Mri,
    guide: Option<&Guide>,
    threads: usize,
) -> Result<Vec<u8>, Stop> {
    let geometry = &volume.geom;
    let mut source = input.to_vec();
    if found.scale != 1.0 {
        for v in &mut source {
            *v = (found.scale * f32::from(*v)).min(255.0) as u8;
        }
    }
    if let (Some(guide), true, Some(weight)) = (guide, o.weighted, o.weight) {
        p.put_out(b"Weighting the input with prior template \n");
        guide.weigh(&mut source, size, weight, threads);
    }
    p.put_out(b"\n****************TEMPLATE DEFORMATION****************\n");
    let grid = Grid::of(p, geometry, o.surface_ras)?;
    let mut coarse = Balloon::read(p, "ic4.tri", grid.clone())?;
    let brain = found.brain();
    let (mut centre, mut radius) = reach(p, &brain, size)?;
    if radius < 30 {
        let w = &found.white;
        if w.value == 110 && w.max == 110 && w.variance == 5 {
            return Err(error(p, "\n Watershed Error !\n"));
        }
        let text = "\n Watershed Error... Try with the T1-weighted volume\n";
        return Err(error(p, text));
    }
    let [x, y, z] = centre.map(|v| v as i32);
    p.put_out(
        format!("\n      second estimation of the COG coord: x={x},y={y}, z={z}, r={radius}")
            .as_bytes(),
    );
    if let Some([x, y, z]) = o.centre {
        centre = [x, y, z].map(f64::from);
        p.put_out(format!("\n      modification of the brain COG: x={x} y={y} z={z}").as_bytes());
    }
    if let Some(r) = o.radius {
        radius = r;
        p.put_out(format!("\n      modification of the brain radius to {r}").as_bytes());
    }
    let middle = to_surface(&grid, centre);
    let scale = f64::from((0.8 * f64::from(radius)) as f32);
    coarse.place([scale; 3], middle);
    let until = Until {
        measure: 5.0,
        least: 20,
        most: 150,
        more: 9,
    };
    let inside = |b: &Balloon, at: [f32; 3]| b.grid.value(&brain, at) != 0;
    let passes = coarse.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let out = (1..=10).rev().any(|h| inside(b, along(x, h as f32, n)));
            let within = (1..15).all(|h| inside(b, along(x, -(h as f32), n)));
            let a = if out { 0.0 } else { -1.0 };
            let f = 0.2 * a + (f64::from(u8::from(within)) - 0.1);
            let t = held(around.tangent);
            [0, 1, 2].map(|k| {
                (0.8 * f64::from(t[k]) + 0.7 * f64::from(around.normal[k]) + f * f64::from(n[k]))
                    as f32
            })
        },
        |_, _, _| Ok(()),
    )?;
    p.put_out(format!("{passes} iterations").as_bytes());
    if o.template == Template::First {
        return Ok(held_by(p, &coarse, input, geometry));
    }
    let split = guide.filter(|_| o.regions);
    let regions = tissues::regions(p, &coarse, split);
    let basins = match super::balloon::mode() / 100_000 % 10 {
        1 => found.counts(&source),
        2 => found.counts(input),
        _ => found.counts(weighted),
    };
    let (tissues, csf) = tissues::measure(
        p,
        o,
        &coarse,
        &source,
        found,
        &basins,
        &regions,
        split.is_some(),
    )?;
    let outside = coarse.outside(0.0);
    outside.places().for_each(|k| source[k] = 0);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let tissues = match o.debug_tissues() {
        Some(t) if t.len() == 3 => tissues.map(|_| tissues::Tissue::given([t[0], t[1], t[2]])),
        Some(t) => {
            std::array::from_fn(|r| tissues::Tissue::given([t[3 * r], t[3 * r + 1], t[3 * r + 2]]))
        }
        None => tissues,
    };
    let (mut fine, middle) = finer(p, &coarse, grid.clone())?;
    // (the centre is kept in voxels)
    let middle = {
        let m = middle.map(|v| v as f32);
        to_surface(&grid, grid.at(m).map(f64::from))
    };
    if std::env::var("LX_SK").is_ok() {
        let head = surfaces::Head {
            input,
            geometry,
            radius,
            middle,
            tissue: tissues[0],
            white: found.white.value,
        };
        surfaces::save(p, o, &fine, &head)?;
        return Ok(brain);
    }
    let passes = second(p, o, &mut fine, &source, &tissues, split)?;
    if passes > 0 {
        p.put_out(format!("{passes} iterations").as_bytes());
    }
    let _ = template::check(p, o, &mut fine, &grid)?;
    p.put_out(b"\n\n********FINAL ITERATIVE TEMPLATE DEFORMATION********");
    p.put_out(b"\nCompute Local values csf/gray");
    let image = local::Image::of(input, size);
    let mut csf = csf;
    let mut whole = tissues[0];
    fine.normals(p);
    let own = local::values(p, &fine, volume, &image, &mut csf, &mut whole)?;
    p.put_out(b"\nFine Segmentation...");
    let passes = local::last(p, &mut fine, &source, &own, found.white.max + 10 + 25)?;
    p.put_out(format!("{passes} iterations\n").as_bytes());
    local::darkest(p, &mut fine, &image, o.dark)?;
    let on = held_by(p, &fine, input, geometry);
    let head = surfaces::Head {
        input,
        geometry,
        radius,
        middle,
        tissue: tissues[0],
        white: found.white.value,
    };
    surfaces::save(p, o, &fine, &head)?;
    return Ok(on);
    #[allow(unreachable_code)]
    Ok(held_by(p, &fine, input, geometry))
}

/// §5.1: the fine sphere where the coarse surface lies; its middle in the surface's coordinates.
fn finer(p: &mut Process, coarse: &Balloon, grid: Grid) -> Result<(Balloon, [f64; 3]), Stop> {
    let mut fine = Balloon::read(p, "ic5.tri", grid)?;
    let n = coarse.vertices();
    let mut middle = [0f64; 3];
    let mut low = coarse.grid.size.map(f64::from);
    let mut high = [0f64; 3];
    for at in &coarse.shape.at {
        for a in 0..3 {
            let v = f64::from(at[a]);
            middle[a] += v;
            low[a] = low[a].min(v);
            high[a] = high[a].max(v);
        }
    }
    let middle = middle.map(|v| v / n as f64);
    let half = [0, 1, 2].map(|a| (high[a] - middle[a]).min(middle[a] - low[a]));
    fine.place(half, middle);
    p.put_out(
        format!(
            "\n      highly tesselated surface with {} vertices",
            fine.vertices()
        )
        .as_bytes(),
    );
    Ok((fine, middle))
}

/// How strongly the second and the last fit pull a vertex along its normal to where its neighbours lie, by how the
/// surface bends there (§5.5).
pub fn smooth(bend: f64, far: f64) -> f64 {
    const E: f64 = (1.0 / 3.33 + 1.0 / 10.0) / 2.0;
    const F: f64 = 6.0 / (1.0 / 3.33 - 1.0 / 10.0);
    let r = far * far / (2.0 * bend.abs());
    (1.0 + tanh_glibc(F * (1.0 / r - E))) / 2.0
}

/// §5.5: the fine sphere fitted to the tissues.
fn second(
    p: &mut Process,
    o: &Options,
    fine: &mut Balloon,
    source: &[u8],
    tissues: &[tissues::Tissue],
    guide: Option<&Guide>,
) -> Result<i32, Stop> {
    if o.template == Template::Smoothed {
        let until = Until {
            measure: 1.0,
            least: 10,
            most: 60,
            more: 0,
        };
        fine.fit(
            p,
            &until,
            |b, v, around, _| {
                let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
                let f = if b.grid.value(source, x) != 0 {
                    0.25
                } else {
                    -0.25
                };
                let (t, s) = (around.tangent, around.normal);
                pulled(t, s, n, f as f32)
            },
            |_, _, _| Ok(()),
        )?;
        return Ok(0);
    }
    p.put_out(b"\n      matching...");
    fine.normals(p);
    let regions = tissues::regions(p, fine, guide);
    let mut planes = Vec::new();
    let until = Until {
        measure: 1.0,
        least: 20,
        most: 100,
        more: 9,
    };
    let mut flat = false;
    let planes = std::cell::RefCell::new(&mut planes);
    let passes = fine.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let t = tissues[usize::from(regions[v]) % tissues.len()];
            let s = around.to;
            let c = f64::from(s[0]) * f64::from(n[0])
                + f64::from(s[1]) * f64::from(n[1])
                + f64::from(s[2]) * f64::from(n[2]);
            flat |= c == 0.0;
            let q = smooth(c, f64::from(around.far));
            let samples = Samples::wide(b, source, x, n, planes.borrow()[v]);
            let f = samples.pull(t.max, t.transition, t.grey) + tanh_glibc(0.1 * c);
            displaced(held(around.tangent), around.normal, q, n, f)
        },
        |b, _, _| {
            **planes.borrow_mut() = tissues::planes(b);
            Ok(())
        },
    )?;
    if flat {
        return Err(error(p, "\n Problem with the normal component being zero"));
    }
    Ok(passes)
}

/// The values around a vertex: four layers of nine from its place inwards (§5.3).
pub struct Samples([[f32; 9]; 4]);

impl Samples {
    /// The same with [`tissues::across_wide`]'s places, the second fit's.
    fn wide(b: &Balloon, v: &[u8], x: V3, n: V3, planes: [V3; 2]) -> Samples {
        let layer = |h: usize| {
            tissues::NINE.map(|ab| {
                f32::from(
                    b.grid
                        .value(v, tissues::across_wide(x, n, planes, h as f32, ab)),
                )
            })
        };
        Samples([layer(0), layer(1), layer(2), layer(3)])
    }

    pub fn of(b: &Balloon, v: &[u8], x: V3, n: V3, planes: [V3; 2]) -> Samples {
        let layer = |h: usize| {
            tissues::NINE
                .map(|ab| f32::from(b.grid.value(v, tissues::across(x, n, planes, h as f32, ab))))
        };
        Samples([layer(0), layer(1), layer(2), layer(3)])
    }

    fn mean(&self, h: usize) -> f32 {
        let l = &self.0[h];
        (2.0 * l[4] + l[1] + l[3] + l[5] + l[7]) / 6.0
    }

    /// The force along the normal by the fluid's largest value, the transition and the grey matter's value.
    fn pull(&self, max: i32, transition: i32, grey: i32) -> f64 {
        let v = self.first();
        if v == 0.0 {
            return -0.25;
        }
        if v <= max as f32 {
            return -0.1;
        }
        if v < transition as f32 {
            return 0.0;
        }
        self.tissue(transition, grey, 0.1)
    }

    /// The value at the vertex.
    pub fn first(&self) -> f32 {
        self.0[0][4]
    }

    /// The force on the skin's surface by the bone's value and the transition.
    pub fn skin(&self, bone: i32, transition: i32) -> f64 {
        let v = self.first();
        let (b, t) = (bone as f32, transition as f32);
        if v == 0.0 {
            return -0.25;
        }
        if v <= (bone / 2) as f32 {
            return -0.1;
        }
        let m = [0, 1, 2, 3].map(|h| self.mean(h));
        if m[0] < b && m[1] < b {
            return -0.2;
        }
        self.compared(&m, [b, t], t, 25, 0.1)
    }

    /// The force of what lies further in; `none` where nothing is clear.
    pub fn tissue(&self, transition: i32, grey: i32, none: f64) -> f64 {
        let (t, g) = (transition as f32, grey as f32);
        let m = [0, 1, 2, 3].map(|h| self.mean(h));
        if m[1] < t && m[2] < t {
            return if 100.0 * m[0] > 90.0 * m[1] && 100.0 * m[1] > 90.0 * m[2] {
                -0.1
            } else {
                0.0
            };
        }
        self.compared(&m, [t, g], t, 18, none)
    }

    /// The layers, then the samples, by a dark and a bright value; `first` is what the first layer has to be above, `many` how
    /// many dark samples decide.
    fn compared(&self, m: &[f32; 4], [t, g]: [f32; 2], first: f32, many: usize, none: f64) -> f64 {
        let greys = m.iter().filter(|&&m| m >= g).count();
        let darks = m.iter().filter(|&&m| m < t).count();
        if darks >= 3 {
            return -0.2;
        }
        if greys >= 3 && m[0] > first {
            return 0.7;
        }
        if greys == 2 && m[0] > first {
            return 0.5;
        }
        if darks == 0 {
            return 0.3;
        }
        let all = self.0.iter().flatten();
        let greys = all.clone().filter(|&&v| v >= g).count();
        let darks = all.filter(|&&v| v < t).count();
        let others = 36 - greys - darks;
        if darks >= many {
            -0.3
        } else if greys >= 18 {
            0.5
        } else if greys >= 15 {
            0.3
        } else if greys > 9 && darks < 9 {
            0.5
        } else if others > 30 {
            none
        } else {
            0.0
        }
    }
}

/// What a surface holds, and how much (§5.0.3).
fn held_by(p: &mut Process, b: &Balloon, input: &[u8], g: &VolGeom) -> Vec<u8> {
    let outside = b.outside(0.0);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let mut on = vec![1u8; input.len()];
    outside.places().for_each(|k| on[k] = 0);
    let n = on.iter().filter(|&&v| v != 0).count();
    let voxel = f64::from(g.xsize * g.ysize * g.zsize);
    p.put_out(&doubles(
        &format!("\n\nBrain Size = {n} voxels, voxel volume = %2.3f mm3\n           = %.0f mmm3 = %.3f cm3\n"),
        &[voxel, n as f64 * voxel, f64::from(n as f32 / 1000.0) * voxel],
    ));
    on
}

/// A place in voxels as the surface's coordinates.
pub fn to_surface(grid: &Grid, at: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = at.map(|v| v as f32);
    grid.to_surface
        .map(|r| f64::from(((r[0] * x + r[1] * y) + r[2] * z) + r[3]))
}
