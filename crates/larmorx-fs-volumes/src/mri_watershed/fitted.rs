// SPDX-License-Identifier: Apache-2.0
//! The template deformation (`specs/mri_watershed.md` §5): the brain as what a sphere holds that was fitted to the basins,
//! then to the tissues.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::FS_1851;
use larmorx_core::math::tanh_glibc;
use larmorx_core::wide;
use larmorx_fs_core::mri::{Mri, VolGeom};
use larmorx_fs_core::{Process, Stop};

use super::balloon::{
    Around, Balloon, Grid, Layers, Until, V3, displaced, held, pulled, reach, three,
};
use super::basins::{Watershed, brighter};
use super::guide::Guide;
use super::options::{Options, Template};
use super::tissues::{self, Tissue};
use super::{Size, error, local, surfaces, template};
use crate::text::doubles;

/// What the surface is fitted for.
pub struct Subject<'a> {
    pub options: &'a Options,
    pub found: &'a Watershed,
    /// The input's bytes, and the volume that they are of.
    pub input: &'a [u8],
    pub volume: &'a Mri,
    pub guide: Option<&'a Guide>,
    pub threads: usize,
}

/// The strip's result: the input within the last surface, or what the options make of it.
/// `weighted`: the input as the watershed's was weighted.
pub fn fitted(
    p: &mut Process,
    s: &Subject,
    size: Size,
    weighted: Option<Vec<u8>>,
) -> Result<Vec<u8>, Stop> {
    let Subject {
        options: o,
        found,
        input,
        volume,
        guide,
        threads,
    } = *s;
    let geometry = &volume.geom;
    let mut source = Vec::new();
    if weighted.is_none() || found.scale != 1.0 {
        source.extend_from_slice(input);
    }
    if found.scale != 1.0 {
        brighter(&mut source, |v| f64::from(found.scale * f32::from(v)));
    }
    if let (Some(guide), true, Some(weight)) = (guide, o.weighted, o.weight) {
        p.put_out(b"Weighting the input with prior template \n");
        match weighted.filter(|_| found.scale == 1.0) {
            Some(v) => source = v,
            None => guide.weigh(&mut source, size, weight, threads),
        }
    }
    p.put_out(b"\n****************TEMPLATE DEFORMATION****************\n");
    let mut tkregister = o.surface_ras;
    if o.conformed && !tkregister && geometry.c != [0.0; 3] {
        tkregister = p.mode().reproduce();
        let what = if tkregister {
            "in tkregister's space"
        } else {
            "in the volume's own space"
        };
        p.note(&FS_1851, what);
    }
    let grid = Grid::of(p, geometry, tkregister)?;
    let brain = found.brain();
    let mut coarse = Balloon::read(p, "ic4.tri", grid.clone(), threads)?;
    let radius = placed(p, o, found, &mut coarse, &brain, size)?;
    let passes = first(p, &mut coarse, &brain)?;
    p.put_out(format!("{passes} iterations").as_bytes());
    let mut drawn = o.drawn.then(|| input.to_vec());
    if let Some(on) = &mut drawn {
        coarse.draw(on);
    }
    if o.template == Template::First {
        let within = held_by(p, &coarse, input, geometry);
        let head = surfaces::Head {
            input,
            geometry,
            radius,
            middle: [0.0; 3],
            tissue: None,
            white: found.white,
        };
        surfaces::save(p, o, &coarse, &head, drawn.as_deref_mut())?;
        return Ok(drawn.unwrap_or(within));
    }
    let split = guide.filter(|_| o.regions);
    let regions = tissues::regions(p, &coarse, split);
    let (tissues, csf) =
        tissues::measure(p, o, &coarse, &source, found, &regions, split.is_some())?;
    let outside = coarse.outside(0.0);
    outside.wipe(&mut source, threads);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let (mut fine, middle) = finer(p, &coarse)?;
    // (the centre is kept in voxels)
    let middle = to_surface(&grid, grid.at(middle.map(|v| v as f32)).map(f64::from));
    let passes = second(p, o, &mut fine, &source, &tissues, split)?;
    if passes > 0 {
        p.put_out(format!("{passes} iterations").as_bytes());
    }
    let shape = template::check(p, o, &mut fine, &grid, threads)?;
    p.put_out(b"\n\n********FINAL ITERATIVE TEMPLATE DEFORMATION********");
    p.put_out(b"\nCompute Local values csf/gray");
    let image = local::Image::of(input, size);
    let mut scene = local::Scene {
        volume,
        image: &image,
        white: found.white.value,
        bright: found.white.max + 10 + 25,
        shape: o.shape.then_some(shape),
    };
    let mut whole = local::Whole {
        fluid: csf,
        grey: tissues[0].grey,
        max: tissues[0].max,
    };
    let passes = local::last(p, &mut fine, &source, &mut scene, &mut whole)?;
    p.put_out(format!("{passes} iterations\n").as_bytes());
    local::darkest(p, &mut fine, &image, o.dark)?;
    let within = held_by(p, &fine, input, geometry);
    if let Some(on) = &mut drawn {
        fine.draw(on);
    }
    let head = surfaces::Head {
        input,
        geometry,
        radius,
        middle,
        tissue: Some(tissues[0].with_grey(whole.grey)),
        white: found.white,
    };
    let labels = surfaces::save(p, o, &fine, &head, drawn.as_deref_mut())?;
    Ok(drawn.or(labels).unwrap_or(within))
}

/// §5.1: the coarse sphere around the brain's basins; the brain's radius.
fn placed(
    p: &mut Process,
    o: &Options,
    found: &Watershed,
    coarse: &mut Balloon,
    brain: &[u8],
    size: Size,
) -> Result<i32, Stop> {
    let (mut centre, mut radius) = reach(p, brain, size)?;
    if radius < 30 {
        let w = &found.white;
        if w.value == 110 && w.max == 110 && w.variance == 5 {
            return Err(error(p, "\n Watershed Error !\n"));
        }
    }
    let [x, y, z] = centre.map(|v| v as i32);
    p.put_out(
        format!("\n      second estimation of the COG coord: x={x},y={y}, z={z}, r={radius}")
            .as_bytes(),
    );
    if radius < 30 {
        let text = "\n Watershed Error... Try with the T1-weighted volume\n";
        return Err(error(p, text));
    }
    if let Some([x, y, z]) = o.centre {
        centre = [x, y, z].map(f64::from);
        p.put_out(format!("\n      modification of the brain COG: x={x} y={y} z={z}").as_bytes());
    }
    if let Some(r) = o.radius {
        radius = r;
        p.put_out(format!("\n      modification of the brain radius to {r}").as_bytes());
    }
    let scale = f64::from((0.8 * f64::from(radius)) as f32);
    coarse.place([scale; 3], to_surface(&coarse.grid, centre));
    Ok(radius)
}

/// §5.3's first fit: the coarse sphere on the basins.
fn first(p: &mut Process, coarse: &mut Balloon, brain: &[u8]) -> Result<i32, Stop> {
    let until = Until {
        measure: 5.0,
        least: 20,
        most: 150,
        more: 9,
    };
    // (each place worked out in double precision and rounded once, as the second fit's)
    let inside = |b: &Balloon, x: V3, h: i32, n: V3| {
        let at = [0, 1, 2].map(|a| (f64::from(h) * f64::from(n[a]) + f64::from(x[a])) as f32);
        b.grid.value(brain, at) != 0
    };
    let pull = |_: &(), b: &Balloon, v: usize, around: &Around| {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let out = (1..=10).rev().any(|h| inside(b, x, h, n));
        let within = (1..15).all(|h| inside(b, x, -h, n));
        let a = if out { 0.0 } else { -1.0 };
        let f = 0.2 * a + (f64::from(u8::from(within)) - 0.1);
        displaced(held(around.tangent), around.normal, 0.7, n, f)
    };
    coarse.fit(
        p,
        &until,
        &mut (),
        |_, _, _| Ok(()),
        pull,
        |_, _, _, _| Ok(()),
    )
}

/// §5.1: the fine sphere where the coarse surface lies; its middle in the surface's coordinates.
fn finer(p: &mut Process, coarse: &Balloon) -> Result<(Balloon, [f64; 3]), Stop> {
    let mut fine = Balloon::read(p, "ic5.tri", coarse.grid.clone(), coarse.threads)?;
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

/// §5.5: the fine sphere fitted to the tissues; the passes' count, 0 where FreeSurfer does not tell it.
fn second(
    p: &mut Process,
    o: &Options,
    fine: &mut Balloon,
    source: &[u8],
    tissues: &[Tissue],
    guide: Option<&Guide>,
) -> Result<i32, Stop> {
    if o.template == Template::Smoothed {
        let until = Until {
            measure: 1.0,
            least: 10,
            most: 60,
            more: 0,
        };
        let pull = |_: &(), b: &Balloon, v: usize, around: &Around| {
            let inside = b.grid.value(source, three(&b.shape.at[v])) != 0;
            let f = if inside { 0.25 } else { -0.25 };
            pulled(around.tangent, around.normal, three(&b.shape.normal[v]), f)
        };
        fine.fit(
            p,
            &until,
            &mut (),
            |_, _, _| Ok(()),
            pull,
            |_, _, _, _| Ok(()),
        )?;
        return Ok(0);
    }
    p.put_out(b"\n      matching...");
    // (by the normals of the sphere as it was read: FreeSurfer makes them anew only for the first pass)
    let regions = tissues::regions(p, fine, guide);
    let lost = guide.map_or(tissues[0], |_| Tissue::beside(tissues));
    let until = Until {
        measure: 1.0,
        least: 20,
        most: 100,
        more: 9,
    };
    let flat = AtomicBool::new(false);
    let pull = |_: &(), b: &Balloon, v: usize, around: &Around| {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let t = tissues.get(usize::from(regions[v])).unwrap_or(&lost);
        let s = around.to;
        let c = f64::from(s[0]) * f64::from(n[0])
            + f64::from(s[1]) * f64::from(n[1])
            + f64::from(s[2]) * f64::from(n[2]);
        if c == 0.0 {
            flat.store(true, Ordering::Relaxed);
        }
        let q = smooth(c, f64::from(around.far));
        let samples = Samples::wide(b, source, x, n);
        let f = samples.pull(t.max, t.transition, t.grey) + tanh_glibc(0.1 * c);
        displaced(held(around.tangent), around.normal, q, n, f)
    };
    let passes = fine.fit(
        p,
        &until,
        &mut (),
        |_, _, _| Ok(()),
        pull,
        |_, _, _, _| Ok(()),
    )?;
    if flat.into_inner() {
        return Err(error(p, "\n Problem with the normal component being zero"));
    }
    Ok(passes)
}

/// The values around a vertex: four layers of nine from its place inwards (§5.3).
pub struct Samples([f32; 36]);

impl Samples {
    /// The second fit's: each place worked out in double precision and rounded once.
    fn wide(b: &Balloon, v: &[u8], x: V3, n: V3) -> Samples {
        Samples::made::<true>(b, v, x, n)
    }

    /// The others'.
    pub fn of(b: &Balloon, v: &[u8], x: V3, n: V3) -> Samples {
        Samples::made::<false>(b, v, x, n)
    }

    fn made<const ONCE: bool>(b: &Balloon, volume: &[u8], at: V3, normal: V3) -> Samples {
        Samples(wide::run(Layers::<ONCE> {
            volume,
            grid: &b.grid,
            at,
            normal,
            plane: tissues::plane(normal),
            depth: 0.0,
        }))
    }

    fn mean(&self, h: usize) -> f32 {
        let l = &self.0[9 * h..][..9];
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
        self.0[4]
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
        // (where the bounds overlap, FS-1661, a sample is the first of the two)
        let all = self.0.iter();
        let greys = all.clone().filter(|&&v| v >= g).count();
        let darks = all.filter(|&&v| v < t && v < g).count();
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

/// The input within a surface; how much that is told (§5.0.3).
fn held_by(p: &mut Process, b: &Balloon, input: &[u8], g: &VolGeom) -> Vec<u8> {
    let outside = b.outside(0.0);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let mut to = input.to_vec();
    outside.wipe(&mut to, b.threads);
    let n = to.len() - outside.count() as usize;
    let voxel = f64::from(g.xsize * g.ysize * g.zsize);
    p.put_out(&doubles(
        &format!("\n\nBrain Size = {n} voxels, voxel volume = %2.3f mm3\n           = %.0f mmm3 = %.3f cm3\n"),
        &[voxel, n as f64 * voxel, f64::from(n as f32 / 1000.0) * voxel],
    ));
    to
}

/// A place in voxels as the surface's coordinates.
pub fn to_surface(grid: &Grid, at: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = at.map(|v| v as f32);
    grid.to_surface
        .map(|r| f64::from(((r[0] * x + r[1] * y) + r[2] * z) + r[3]))
}
