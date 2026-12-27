// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The shrinking of a surface's largest triangles (`utils/mrisurf_deform.cpp` 5511-5713, queue
//! item 3.5-08, relay 78 of track D): `MRISshrinkFaces`, `MRISshrinkFace` and
//! `MRISshrinkFaceCorner` (`mris_place_surface --shrink`).
//!
//! Defects (`larmorx_core::defects`): FS-1860 (a vertex with more neighbours than faces, as at a
//! surface's open edge: its face list read past its end), FS-2257 (a limit the faces cannot all lie below: FreeSurfer never
//! ends), FS-2259 (no face with three free corners: the limit is 0 and FreeSurfer crashes).
//!
//! Speed (larmorx's arrangement, the same faces in the same order): FreeSurfer looks at every face for the largest one each time;
//! here a tree of maxima over the faces is kept up to date ([`Largest`]).

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1860, FS_2257, FS_2259};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric::compute_area;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props10::mris_triangle_area_stats;

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// The largest of the faces' areas, the first where several are: a tree whose node holds the better of its two halves.
struct Largest {
    /// The leaves' count (a power of two); the leaves begin at this place.
    half: usize,
    /// Each node's face (`u32::MAX`: none).
    best: Vec<u32>,
}

impl Largest {
    fn of(areas: &[f32]) -> Largest {
        let half = areas.len().next_power_of_two().max(1);
        let mut best = vec![u32::MAX; 2 * half];
        for (f, b) in best[half..half + areas.len()].iter_mut().enumerate() {
            *b = f as u32;
        }
        let mut t = Largest { half, best };
        for k in (1..half).rev() {
            t.meet(areas, k);
        }
        t
    }

    /// Node `k` from its two halves: the right one only when its area is larger (the first of equal ones wins, and an
    /// area that is not a number never does).
    fn meet(&mut self, areas: &[f32], k: usize) {
        let (l, r) = (self.best[2 * k], self.best[2 * k + 1]);
        let area = |f: u32| areas.get(f as usize).copied().filter(|a| *a > 0.0);
        self.best[k] = match (area(l), area(r)) {
            (None, Some(_)) => r,
            (Some(a), Some(b)) if b > a => r,
            _ => l,
        };
    }

    /// The face's area has changed.
    fn changed(&mut self, areas: &[f32], f: usize) {
        let mut k = (self.half + f) / 2;
        while k > 0 {
            self.meet(areas, k);
            k /= 2;
        }
    }

    /// The largest area above 0 and its face; face 0 and 0 when there is none.
    fn face(&self, areas: &[f32]) -> (usize, f64) {
        let f = self.best[1] as usize;
        match areas.get(f) {
            Some(&a) if a > 0.0 => (f, f64::from(a)),
            _ => (0, 0.0),
        }
    }
}

/// `MRISshrinkFaceCorner(surf, faceno, nthv, dist, &vx, &vy, &vz)`: the corner `n` of the face
/// moved towards its centroid by the fraction `dist` of its distance to it (0: where it is; 1: the
/// centroid); nothing is stored.
fn shrink_face_corner(surf: &Mris, faceno: usize, n: usize, dist: f64) -> [f64; 3] {
    let f = surf.face(faceno).v;
    let at = |k: usize| {
        let v = surf.vertex(f[k % 3] as usize);
        [v.x, v.y, v.z]
    };
    let (v0, v1, v2) = (at(n), at(n + 1), at(n + 2));
    let mut w = [0.0f64; 3];
    for i in 0..3 {
        // the sum in `float`, the third of it in `double`
        let c = f64::from(v0[i] + v1[i] + v2[i]) / 3.0;
        w[i] = c - f64::from(v0[i]);
    }
    let m = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    std::array::from_fn(|i| f64::from(v0[i]) + dist * m * (w[i] / m))
}

/// `MRISshrinkFace(surf, faceno, newareafraction)`: the face made `newareafraction` times its area
/// by moving its corners towards its centroid; the areas of the faces around its corners
/// computed again (stored in the faces, in `areas` and in `largest`). Returns the largest of them.
fn shrink_face(
    g: &mut Globals,
    surf: &mut Mris,
    areas: &mut [f32],
    largest: &mut Largest,
    faceno: usize,
    newareafraction: f64,
) -> f64 {
    let dist = 1.0 - newareafraction.sqrt();
    let new: [[f64; 3]; 3] = std::array::from_fn(|n| shrink_face_corner(surf, faceno, n, dist));
    let corners = surf.face(faceno).v;
    for (&c, p) in corners.iter().zip(new) {
        let v = surf.vertex_mut(c as usize);
        (v.x, v.y, v.z) = (p[0] as f32, p[1] as f32, p[2] as f32);
    }
    let mut list: Vec<i32> = Vec::new();
    let mut past = false;
    for &c in &corners {
        let vt = surf.topology(c as usize);
        let f = vt.f.as_deref().unwrap_or(&[]);
        let f = &f[..usize::from(vt.num).min(f.len())];
        let wanted = usize::try_from(vt.vnum).unwrap_or(0);
        past |= wanted > f.len();
        // (a vertex with fewer neighbours than faces: only that many of its faces, as FreeSurfer)
        list.extend_from_slice(&f[..wanted.min(f.len())]);
    }
    if past {
        g.notices.add(
            &FS_1860,
            "MRISshrinkFace: a vertex with more neighbours than faces (an open edge): FreeSurfer reads past its face list (its own faces only here)",
        );
    }
    list.sort_unstable();
    list.dedup();
    let mut maxarea = 0.0f64;
    for fno in list {
        let fno = fno as usize;
        let a = (f64::from(compute_area(surf, fno, 0).abs()) / 2.0) as f32;
        surf.face_mut(fno).area = a;
        areas[fno] = a;
        largest.changed(areas, fno);
        if maxarea < f64::from(a) {
            maxarea = f64::from(a);
        }
    }
    maxarea
}

/// `MRISshrinkFaces(surf, zthresh, nmax)`: while the largest face's area is above the mean plus
/// `zthresh` standard deviations of the areas (both from before), that face shrunk to the mean
/// ([`shrink_face`]; at most `nmax + 1` times when `nmax` is above 0); the statistics before and
/// after and the count printed, the metric properties computed again. Returns the count. FS-2257: a limit so near the mean
/// that the faces cannot all lie below it is never reached: the shrinking stops after 1,000 times as many as there are
/// faces, in both modes. FS-2259: with no face whose three corners are free the mean is of nothing, 0: FreeSurfer draws the surface
/// to points and crashes (`reproduce`); by default nothing is shrunk.
pub fn shrink_faces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    surf: &mut Mris,
    zthresh: f64,
    nmax: i32,
) -> Result<i32, Fatal> {
    compute_metric_properties(g, sg, io, surf)?;
    let line = |io: &mut Io, what: &str, s: &[f64; 5]| {
        let _ = writeln!(
            io.out,
            "Shrink {what} {} {} {} {} {}",
            s[0] as i32,
            g6(s[1]),
            g6(s[2]),
            g6(s[3]),
            g6(s[4])
        );
    };
    let Some(s) = mris_triangle_area_stats(g, sg, io, surf, None)? else {
        g.notices.add(
            &FS_2259,
            "--shrink with no face whose three corners are free to move: the limit is the mean of nothing, and FreeSurfer crashes (status 139); nothing is shrunk",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        return Ok(0);
    };
    line(io, "Pre: ", &s);
    let (mean, std, mut areamax) = (s[1], s[2], s[4]);
    let thresh = mean + zthresh * std;
    let _ = writeln!(
        io.out,
        "MRISshrinkFaces(): {} {} {} {} {}",
        g6(mean),
        g6(std),
        g6(zthresh),
        g6(thresh),
        g6(areamax)
    );
    if areamax < thresh {
        return Ok(0);
    }
    let nf = usize::try_from(surf.nfaces).unwrap_or(0);
    let mut areas: Vec<f32> = (0..nf).map(|f| surf.face(f).area).collect();
    let mut largest = Largest::of(&areas);
    let most = i32::try_from(nf.saturating_mul(1000)).unwrap_or(i32::MAX);
    let mut iter = 0;
    while areamax > thresh {
        if iter >= most {
            g.notices.add(
                &FS_2257,
                format!("--shrink {}: the faces cannot all lie below the limit, and FreeSurfer never ends: stopped after {iter} faces", g6(zthresh)),
            );
            break;
        }
        if nmax > 0 && iter > nmax {
            break;
        }
        iter += 1;
        let (big, area) = largest.face(&areas);
        areamax = area;
        let fraction = mean / f64::from(areas[big]);
        let local = shrink_face(g, surf, &mut areas, &mut largest, big, fraction);
        if local > areamax {
            areamax = local;
        }
    }
    let _ = writeln!(io.out, "iter = {iter}");
    compute_metric_properties(g, sg, io, surf)?;
    if let Some(s) = mris_triangle_area_stats(g, sg, io, surf, None)? {
        line(io, "Post:", &s);
    }
    Ok(iter)
}

#[cfg(test)]
mod tests {
    use super::Largest;

    /// FreeSurfer's walk: the first face larger than every one before it.
    fn walk(areas: &[f32]) -> (usize, f64) {
        let (mut big, mut most) = (0, 0.0);
        for (f, &a) in areas.iter().enumerate() {
            if f64::from(a) > most {
                (big, most) = (f, f64::from(a));
            }
        }
        (big, most)
    }

    #[test]
    fn the_largest_face_is_the_walks() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for n in [1usize, 2, 3, 5, 8, 13, 100, 257] {
            // few different values (equal ones many), 0, a number below 0, one that is none
            let value = |k: u64| match k % 9 {
                0 => 0.0,
                1 => -1.0,
                2 => f32::from_bits(0x7fc0_0000),
                k => k as f32 * 0.5,
            };
            let mut areas: Vec<f32> = (0..n).map(|_| value(next())).collect();
            let mut tree = Largest::of(&areas);
            for _ in 0..300 {
                assert_eq!(tree.face(&areas), walk(&areas), "{areas:?}");
                let f = next() as usize % n;
                areas[f] = value(next());
                tree.changed(&areas, f);
            }
        }
        let none = Largest::of(&[]);
        assert_eq!(none.face(&[]), (0, 0.0));
    }
}
