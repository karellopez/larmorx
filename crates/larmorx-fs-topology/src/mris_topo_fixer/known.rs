// SPDX-License-Identifier: Apache-2.0
//! What the surface away from its defects, and around one of them, tells of the two tissues' intensities (`specs/mris_topo_fixer.md` §5
//! steps 2 and 3.2).

use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::{Four, Shape};

use super::options::Options;
use crate::mris_fix_topology::bend;
use crate::mris_fix_topology::defects::Defect;
use crate::mris_fix_topology::grid::{Grid, Image, Way};
use crate::mris_fix_topology::learn::{Learnt, tell_statistics};
use crate::mris_fix_topology::options::text;
use crate::mris_fix_topology::statistics::{
    self, Around, Intensities, Logs, Spread, curvature_pairs, intensities,
};

/// A mean and how what it is the mean of scatters.
type Mean = (f64, f64);

/// The image, and what was learnt.
pub(crate) struct Known {
    pub image: Image,
    /// Which tissue is the brighter one: 1 the white matter.
    pub contrast: i32,
    intensities: Intensities,
    logs: Logs,
    /// The defects' vertices.
    inside: Vec<bool>,
    /// The intensities (white, gray) and the two curvatures over all the surface: of the curvatures the usual ones, then all.
    joint: [Mean; 2],
    curvatures: [[Mean; 2]; 2],
}

/// Which of the two tissues is the brighter one away from the defects, told.
fn contrast(p: &mut Process, i: &Intensities, inside: &[bool]) -> i32 {
    let (mut white, mut gray, mut n) = (0f64, 0f64, 0f64);
    for (v, _) in inside.iter().enumerate().filter(|(_, i)| !**i) {
        white += f64::from(i.white[v]);
        gray += f64::from(i.gray[v]);
        n += 1.0;
    }
    let (white, gray) = (white / n, gray / n);
    let [w, g] = [white, gray].map(|m| text("%3.2f", m));
    let t = if white > gray {
        format!("Detecting contrast direction: right direction [ GM ({g}) < WM ({w}) ]\n")
    } else {
        format!("Detecting contrast direction: inverted [ WM ({w}) < GM ({g}) ]\n")
    };
    p.put_err(t.as_bytes());
    if white > gray { 1 } else { -1 }
}

pub(crate) fn learn(
    p: &mut Process,
    o: &Options,
    s: &mut Shape,
    all: &[(usize, Defect)],
    brain: &Mri,
) -> Result<Known, Stop> {
    let image = Image {
        grid: Grid::new(p, brain)?,
        way: Way::new(p, brain)?,
    };
    let mut inside = vec![false; s.vertices()];
    for v in all.iter().flat_map(|(_, d)| &d.vertices) {
        inside[*v as usize] = true;
    }
    s.measure(p)?;
    let i = intensities(&s.mesh, &s.at, &s.normal, &inside, &image, s.threads);
    let contrast = if o.contrast == -2 {
        contrast(p, &i, &inside)
    } else {
        o.contrast
    };
    s.set_hops(p, 2)?;
    let curvatures = bend::of_surface(p, s)?;
    s.reset_hops(p, 1)?;
    s.measure(p)?;
    let pairs = curvature_pairs(&curvatures);
    let spread = Spread::new(p, &curvatures, s, &i, &inside)?;
    let joint = of_pairs(
        256,
        |x, y| spread.joint.at([x as f64, y as f64, 0.0]) as f32,
        |_, b| b as f32,
    );
    let usual = [0, 1].map(|k| (pairs.means[k].into(), scatter_double(&pairs.each[k])));
    let whole = of_pairs(
        100,
        |x, y| pairs.image[y * 100 + x],
        |k, b| pairs.from[k] + pairs.size[k] * b as f32,
    );
    let logs = spread.logs;
    let learnt = Learnt {
        intensities: i,
        spread,
        inside,
        before: Vec::new(),
        original: Vec::new(),
        normal: Vec::new(),
    };
    tell_statistics(p, s, &learnt, &image)?;
    Ok(Known {
        image,
        contrast,
        intensities: learnt.intensities,
        logs,
        inside: learnt.inside,
        joint,
        curvatures: [usual, whole],
    })
}

/// How the usual values of a distribution (those that are a hundredth as frequent as the most frequent one, or more) scatter.
fn scatter(h: &Histogram) -> f64 {
    let top = h.counts.iter().fold(0f32, |m, &c| m.max(c));
    // (the sums in single precision: observed)
    let (mut s, mut s2, mut n) = (0f32, 0f32, 0f32);
    for (&b, &c) in h.bins.iter().zip(&h.counts) {
        if f64::from(c) >= 0.01 * f64::from(top) {
            s += b * c;
            s2 += b * b * c;
            n += c;
        }
    }
    let m = s / n;
    f64::from((s2 / n - m * m).max(0.0)).sqrt()
}

/// The same in double precision, as the curvatures' is.
fn scatter_double(h: &Histogram) -> f64 {
    let top = h.counts.iter().fold(0f32, |m, &c| m.max(c));
    let (mut s, mut s2, mut n) = (0f64, 0f64, 0f64);
    for (&b, &c) in h.bins.iter().zip(&h.counts) {
        if f64::from(c) >= 0.01 * f64::from(top) {
            let (b, c) = (f64::from(b), f64::from(c));
            s += b * c;
            s2 += b * b * c;
            n += c;
        }
    }
    let m = s / n;
    (s2 / n - m * m).max(0.0).sqrt()
}

/// The two means of a distribution of pairs, added up in single precision, the first of a pair outermost.
fn of_pairs(
    side: usize,
    count: impl Fn(usize, usize) -> f32,
    value: impl Fn(usize, usize) -> f32,
) -> [Mean; 2] {
    let (mut m, mut s) = ([0f32; 2], [0f32; 2]);
    for x in 0..side {
        for y in 0..side {
            let c = count(x, y);
            for (k, b) in [x, y].into_iter().enumerate() {
                let v = value(k, b);
                m[k] += v * c;
                s[k] += v * v * c;
            }
        }
    }
    [0, 1].map(|k| (m[k].into(), (s[k] - m[k] * m[k]).max(0.0).sqrt().into()))
}

impl Known {
    /// The two tissues' intensities around a defect, `list` its vertices and border. The new vertices of the defects before it have none: they
    /// count as 0.
    pub fn around(&mut self, p: &mut Process, list: &[u32], mesh: &Mesh) -> Result<Around, Stop> {
        let near = mesh.neighbours();
        let n = mesh.vertices();
        let mut seen = vec![false; n];
        list.iter().for_each(|&v| seen[v as usize] = true);
        let (mut ring, mut hull) = (list.to_vec(), Vec::new());
        for _ in 0..3 {
            let mut next = Vec::new();
            for &w in ring.iter().flat_map(|&v| near.of(v as usize)) {
                if !std::mem::replace(&mut seen[w as usize], true) {
                    next.push(w);
                }
            }
            hull.extend(&next);
            ring = next;
        }
        let i = &mut self.intensities;
        for v in [&mut i.white, &mut i.gray, &mut i.border] {
            v.resize(n, 0.0);
        }
        self.inside.resize(n, false);
        let mut marked = self.inside.clone();
        list.iter().for_each(|&v| marked[v as usize] = true);
        let near = |v: u32| near.of(v as usize);
        statistics::around(p, &hull, &marked, near, &self.intensities, self.logs)
    }

    /// FreeSurfer's lines about a defect.
    pub fn told(&self, n: i32, list: &[u32], at: &[Four], a: &Around) -> String {
        // (the mean of their voxels and of their intensities, in single precision: observed)
        let (mut middle, mut sum) = ([0f32; 3], 0f32);
        for &v in list {
            let q = at[v as usize];
            let voxel = self.image.way.of([q[0].into(), q[1].into(), q[2].into()]);
            (0..3).for_each(|k| middle[k] += voxel[k] as f32);
            sum += self.image.grid.at(voxel) as f32;
        }
        let many = list.len() as f32;
        let [x, y, z] = middle.map(|c| (c / many) as i32);
        let average = text("%3.3f", (sum / many).into());
        let two = |v: f64| text("%2.2f", v);
        let line = |[w, g]: [Mean; 2]| {
            let [w, g] = [w, g].map(|(m, s)| format!("( {} , {} )", two(m), two(s)));
            format!("      -gray {g}  -white {w}")
        };
        let own = [0, 1].map(|k| (a.means[k].into(), scatter(&a.counts[k])));
        let [w, g] = [0, 1].map(|k| {
            let [m, l] = [a.means[k], a.mean_logs[k]].map(|v| text("%f", v.into()));
            format!("{m} [log = {l} ]")
        });
        let mut t = format!(
            "   computing statistics for defect {n}: {} vertices\n   location: [ ({x},{y},{z}) - average intensity = {average} ]\n{}\n{} \n      -intensity ({g}- {w})\n",
            list.len(),
            line(own),
            line(self.joint)
        );
        for [(k1, s1), (k2, s2)] in self.curvatures {
            let [r1, r2] = [k1, k2].map(|k| text("%2.3f", -1.0 / k));
            let [k1, s1, k2, s2] = [k1, s1, k2, s2].map(|v| text("%2.3f", v));
            t +=
                &format!("      -curv (k1={k1} ({s1}) , r1 = {r1} | k2={k2} ({s2}), r2 = {r2} )\n");
        }
        t
    }
}
