// SPDX-License-Identifier: Apache-2.0
//! What is measured of each structure (`specs/mris_anatomical_stats.md` §3).

use larmorx_fs_surf::fundamental::Curvatures;
use larmorx_fs_surf::shape::{Four, Shape};

/// A structure's numbers.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Measures {
    pub vertices: usize,
    /// mm², mm³.
    pub area: f64,
    pub volume: f64,
    /// The mean and the deviation, mm.
    pub thickness: f64,
    pub spread: f64,
    pub mean_curvature: f64,
    pub gauss: f64,
    pub folding: f64,
    pub intrinsic: f64,
    /// The vertices' own areas, added up in single precision.
    pub own_area: f32,
}

/// What the measures are made of, a number a vertex.
pub(super) struct Cortex<'a> {
    pub shape: &'a Shape,
    pub bends: &'a Curvatures,
    pub thickness: &'a [f32],
    /// Each vertex's own volume; without them the thickness times the areas of the inner and the outer surface's faces is taken.
    pub volumes: Option<&'a [f32]>,
    pub sides: [&'a [f32]; 2],
    pub range: Option<[f32; 2]>,
}

/// The measures of `n` structures; `of`: each vertex's, below 0 for none.
pub(super) fn measure(c: &Cortex, of: &[i32], n: usize) -> Vec<Measures> {
    let mut to = vec![Measures::default(); n];
    let place = |v: usize| usize::try_from(of[v]).ok().filter(|&k| k < n);
    let s = c.shape;
    for (f, corners) in s.mesh.faces().iter().enumerate() {
        let these = corners.map(|v| place(v as usize));
        if these == [None; 3] {
            continue;
        }
        let area = f64::from(s.face[f][3] / 3.0);
        let volume = if c.volumes.is_none() {
            let t = corners.map(|v| c.thickness[v as usize]);
            let mean = f64::from((t[0] + t[1] + t[2]) / 3.0);
            let [inner, outer] = c.sides.map(|a| f64::from(a[f]));
            0.5 * (mean * inner / 3.0 + mean * outer / 3.0)
        } else {
            0.0
        };
        for k in these.into_iter().flatten() {
            to[k].area += area;
            to[k].volume += volume;
        }
    }
    let inside = |t: f32| c.range.is_none_or(|[low, high]| (low..=high).contains(&t));
    let mut counted = vec![0usize; n];
    for v in 0..of.len() {
        let Some(k) = place(v) else { continue };
        let m = &mut to[k];
        m.vertices += 1;
        if let Some(volumes) = c.volumes {
            m.volume += f64::from(volumes[v]);
        }
        if inside(c.thickness[v]) {
            m.thickness += f64::from(c.thickness[v]);
            counted[k] += 1;
        }
        let area = s.area[v];
        let (k1, k2) = (c.bends.first[v].abs(), c.bends.second[v].abs());
        let (h, g) = (c.bends.mean[v], c.bends.gauss[v]);
        m.own_area += area;
        m.mean_curvature += f64::from(h.abs() * area);
        m.gauss += f64::from(g.abs() * area);
        m.folding += f64::from(area) * f64::from(k1) * (f64::from(k1) - f64::from(k2));
        if g > 0.0 {
            m.intrinsic += f64::from(g * area);
        }
    }
    for (m, &n) in to.iter_mut().zip(&counted) {
        m.thickness /= n.max(1) as f64;
        m.mean_curvature /= m.vertices.max(1) as f64;
        m.gauss /= m.vertices.max(1) as f64;
        m.folding /= 4.0 * std::f64::consts::PI;
        m.intrinsic /= 4.0 * std::f64::consts::PI;
    }
    for (v, &t) in c.thickness.iter().enumerate() {
        if let Some(k) = place(v).filter(|_| inside(t)) {
            let off = f64::from(t) - to[k].thickness;
            to[k].spread += off * off;
        }
    }
    for (m, &n) in to.iter_mut().zip(&counted) {
        m.spread = (m.spread / n.max(1) as f64).sqrt();
    }
    to
}

/// The volume between two triangles, by three tetrahedra with the outer one's first corner in common.
fn prism(white: [Four; 3], pial: [Four; 3]) -> f64 {
    let o = pial[0];
    let from = |q: Four| -> [f32; 3] { std::array::from_fn(|k| q[k] - o[k]) };
    let six = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let n = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        f64::from((a[0] * n[0] + a[1] * n[1] + a[2] * n[2]).abs())
    };
    let [aw, bw, cw] = white.map(from);
    let (bp, cp) = (from(pial[1]), from(pial[2]));
    (six(aw, bw, cw) + six(bp, cp, bw) + six(cp, cw, bw)) / 6.0
}

/// Every vertex's volume, a third of each prism around it, 0 outside `inside`; the sum of all prisms and that of all vertices.
pub(super) fn volumes(
    shape: &Shape,
    white: &[Four],
    pial: &[Four],
    inside: &[bool],
) -> (Vec<f32>, f64, f64) {
    let faces = shape.mesh.faces();
    let mut sums = vec![0f64; inside.len()];
    let mut all = 0f64;
    for f in faces {
        let v = prism(f.map(|v| white[v as usize]), f.map(|v| pial[v as usize]));
        all += v;
        // (kept as a float; the third is taken of a vertex's whole sum: a digit of the total hangs on both, 1,201 made subjects of 1,201)
        for &corner in f {
            sums[corner as usize] += f64::from(v as f32);
        }
    }
    let own: Vec<f32> = (sums.iter().zip(inside))
        .map(|(&s, &inside)| if inside { (s / 3.0) as f32 } else { 0.0 })
        .collect();
    let of_vertices = own.iter().map(|&v| f64::from(v)).sum();
    (own, all, of_vertices)
}
