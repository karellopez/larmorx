// SPDX-License-Identifier: Apache-2.0
//! The surface away from its defects looked at once, before any of them is touched (`specs/mris_fix_topology.md` §3 steps 9 and 10,
//! §4 steps 3 and 4).

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, set};
use larmorx_fs_surf::threads::{each, pieces};

use super::bend;
use super::defects::Defect;
use super::grid::Image;
use super::options::text;
use super::statistics::{Intensities, Spread, intensities, sides};

/// What was learnt, and the surface's original positions, unsmoothed and smoothed.
pub(crate) struct Learnt {
    pub intensities: Intensities,
    pub spread: Spread,
    /// Which vertices are in a defect.
    pub inside: Vec<bool>,
    pub before: Vec<Four>,
    pub original: Vec<Four>,
    /// The normals of the unsmoothed ones, the defects' vertices' among them.
    pub normal: Vec<Four>,
}

/// Looks at the surface `s`, which lies on the sphere, measured. It is left on its smoothed original positions, measured, two rings of
/// neighbours in use.
pub(crate) fn learn(
    p: &mut Process,
    s: &mut Shape,
    all: &[Defect],
    image: &Image,
) -> Result<Learnt, Stop> {
    let threads = s.threads;
    let mut inside = vec![false; s.vertices()];
    for v in all.iter().flat_map(|d| &d.vertices) {
        inside[*v as usize] = true;
    }
    // the normals of the surface itself; a defect's vertices keep the sphere's
    let mut out = s.clone();
    out.place(s.positions(set::ORIGINAL).into_owned());
    for (v, _) in inside.iter().enumerate().filter(|(_, d)| **d) {
        out.rip(v);
    }
    out.measure_normals_alone(p);
    let mut whole = s.clone();
    whole.place(s.positions(set::ORIGINAL).into_owned());
    whole.measure_normals_alone(p);
    let whole = whole.normal;
    let before = std::mem::take(&mut out.at);
    let normal = std::mem::take(&mut out.normal);
    drop(out);
    let i = intensities(&s.mesh, &before, &normal, &inside, image, threads);
    s.place(before.clone());
    s.average_positions(2);
    let original = s.at.clone();
    s.save(p, set::ORIGINAL)?;
    s.place(before.clone());
    s.set_hops(p, 2)?;
    s.normal = normal;
    let curvatures = bend::of_surface(p, s)?;
    s.place(original.clone());
    s.measure(p)?;
    let spread = Spread::new(p, &curvatures, s, &i, &inside)?;
    Ok(Learnt {
        intensities: i,
        spread,
        inside,
        before,
        original,
        normal: whole,
    })
}

/// How usual the surface outside the defects is, by its own distributions (reported, nothing more).
pub(crate) fn tell_statistics(
    p: &mut Process,
    s: &Shape,
    l: &Learnt,
    image: &Image,
) -> Result<(), Stop> {
    p.put_err(b"Computing Initial Surface Statistics\n");
    let curvatures = bend::of_surface(p, s)?;
    let n = l.inside.iter().filter(|d| !**d).count() as f64;
    // each vertex's three terms, each face's one, then their sums in order
    let mut vertex = vec![[0f64; 3]; s.vertices()];
    each(s.threads, pieces(&mut vertex, 4096), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            let v = first + i;
            if l.inside[v] {
                continue;
            }
            let near = s.rings.within(v, 1).iter().map(|&w| s.at[w as usize]);
            *to = [
                l.spread.of_curvatures(curvatures[v]).into(),
                l.spread.of_dots(&s.at[v], &s.normal[v], near),
                l.spread
                    .of_intensities(sides(image, &s.at[v], &s.normal[v])),
            ];
        }
    });
    let faces = s.mesh.faces();
    let mut face = vec![0f64; faces.len()];
    let taken = |f: usize| !faces[f].iter().any(|&v| l.inside[v as usize]);
    each(s.threads, pieces(&mut face, 4096), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            if taken(first + i) {
                let c = middle(faces[first + i].map(|v| s.at[v as usize]));
                *to = l
                    .spread
                    .of_intensities(sides(image, &c, &s.face[first + i]));
            }
        }
    });
    let count = (0..faces.len()).filter(|&f| taken(f)).count();
    let f = face.iter().sum::<f64>() as f32 / count as f32;
    let [q, c, v] = [0, 1, 2].map(|k| (vertex.iter().map(|t| t[k]).sum::<f64>() / n) as f32);
    let four = |v: f32| text("%2.4f", v.into());
    let t = [
        format!(
            "      -face       loglikelihood: {}  ({})",
            four(f),
            four(f / 2.0)
        ),
        format!(
            "      -vertex     loglikelihood: {}  ({})",
            four(v),
            four(v / 2.0)
        ),
        format!(
            "      -normal dot loglikelihood: {}  ({})",
            four(c),
            four(c)
        ),
        format!(
            "      -quad curv  loglikelihood: {}  ({})",
            four(q),
            four(q / 2.0)
        ),
        format!("      Total Loglikelihood : {}\n", four(f + v + c + q)),
    ];
    p.put_err(t.join("\n").as_bytes());
    Ok(())
}

/// A face's middle.
#[inline(always)]
pub(crate) fn middle(q: [Four; 3]) -> Four {
    [0, 1, 2, 3].map(|k| ((q[0][k] + q[1][k]) + q[2][k]) / 3.0)
}
