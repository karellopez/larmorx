// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A voxel's new label (`Surf2VolSeg`'s methods `RelabelSegVox`, `RelabelSegVoxWithRibbon`,
//! `RelabelSegVoxWithSurf`, `GetClosestVertexNo`, `GetNearestVertexWithAnnot`, `CRS2SurfRAS`), and
//! the lines `--debug` and `--crs-test` print of it.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1951, FS_1952, FS_1953, FS_1954};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::mul_rows4;
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sqrt64, sub64};
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mhtfind::VertexPositions;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearest::VertexGrid;
use larmorx_freesurfer_volume::cma::{is_cerebellar_gm, is_cortex, is_hypo, is_white_class};

use super::main::NAME;
use super::options::Options;
use crate::program::SEGFAULT;

/// The labels named here (`cma.h`): the left hemisphere's cortex, white matter and white matter
/// hypointensities, then the right one's; the hypointensities of no side.
const CORTEX: [i32; 2] = [3, 42];
const WHITE: [i32; 2] = [2, 41];
const SIDED_HYPO: [i32; 2] = [78, 79];
const HYPO: i32 = 77;
/// `GRAY_WHITE`, `GRAY_CSF`.
const GRAY_WHITE: i32 = 1;
const GRAY_CSF: i32 = 2;
/// The distance of a surface not looked at or without a vertex near.
const FAR: f32 = 1e10;

/// A surface as the voxels' searches need it.
pub struct Surface {
    pub mris: Mris,
    pub table: Mht,
    pub at: VertexPositions,
    pub grid: VertexGrid,
    /// Each vertex's annotation as a place in its colour table (-1: none).
    pub ids: Vec<i32>,
}

/// The surfaces of the hemispheres asked for (left, right; white, pial) and the volume's geometry.
pub struct Scene<'a> {
    pub o: &'a Options,
    pub hemis: [Option<[Surface; 2]>; 2],
    pub vox2ras: [[f32; 4]; 4],
}

/// What a thread keeps: its messages, the values the lines of `--debug` give (0 where FreeSurfer
/// prints what its memory held before the first voxel it searches for).
pub struct Worker {
    pub g: Globals,
    pub err: Vec<u8>,
    pub text: String,
    pub ndotcheck: i32,
    /// The first column with a voxel whose vertex's annotation is looked up without a colour table.
    pub untabled: i32,
    hemi: i32,
    surftype: i32,
    dmin: f64,
}

impl Worker {
    pub fn new(g: Globals) -> Worker {
        Worker {
            g,
            err: Vec::new(),
            text: String::new(),
            ndotcheck: 0,
            untabled: i32::MAX,
            hemi: 0,
            surftype: 0,
            dmin: 0.0,
        }
    }
}

/// How a search looks at the surfaces: which hemispheres, whether the pial one, the side of each a
/// voxel must lie on (`WhiteDotDir`, `PialDotDir`; 0: any).
struct Look {
    hemis: [bool; 2],
    pial: bool,
    dir: [f64; 2],
}

fn g6(x: f64) -> String {
    cfmt::g(x, 6)
}

impl Scene<'_> {
    /// `CRS2SurfRAS(c, r, s, &x, &y, &z)`.
    fn ras(&self, crs: [i32; 3]) -> [f64; 3] {
        let v = [crs[0] as f32, crs[1] as f32, crs[2] as f32, 1.0];
        let p = mul_rows4(&self.vox2ras, v);
        [p[0], p[1], p[2]].map(f64::from)
    }

    /// The hemisphere of a label of the cortex or the white matter (0 left, 1 right), of the
    /// hypointensities of no side by the voxel's place.
    fn hemisphere(&self, crs: [i32; 3], label: i32) -> usize {
        for of in [CORTEX, WHITE, SIDED_HYPO] {
            if let Some(h) = of.iter().position(|&l| l == label) {
                return h;
            }
        }
        // (a place that is not a number: the right one)
        let x = self.ras(crs)[0];
        usize::from(x > 0.0 || x.is_nan())
    }

    /// `RelabelSegVox(c, r, s, ...)`: the new label of a voxel labelled `vol` (`ribbon`: its label
    /// in the ribbon, with `--fix-presurf-with-ribbon`).
    pub fn relabel(
        &self,
        w: &mut Worker,
        crs: [i32; 3],
        vol: i32,
        ribbon: i32,
    ) -> Result<i32, Fatal> {
        let o = self.o;
        let [c, r, s] = crs;
        let mut new = vol;
        w.ndotcheck = 0;
        if o.debug {
            let _ = writeln!(
                w.text,
                "RelabelSegVox(): {c} {r} {s}   {} {} {}   {vol}",
                i32::from(o.fix_presurf),
                i32::from(o.label_cortex),
                i32::from(o.label_wm)
            );
        }
        if o.fix_presurf {
            new = self.with_ribbon(w, crs, vol, ribbon)?;
        }
        if o.label_cortex && is_cortex(vol) && !self.kept(w, crs, vol) {
            new = self.with_surface(w, crs, vol)?;
            if new != 0 {
                new = new.wrapping_add(self.side(w.hemi, |s| s.offset, 0));
            }
        }
        if o.label_wm && (is_white_class(vol) || is_hypo(vol)) && !self.kept(w, crs, vol) {
            new = self.with_surface(w, crs, vol)?;
            if w.dmin > o.wm_distance {
                new = 0;
            }
            new = if new > 0 {
                new.wrapping_add(self.side(w.hemi, |s| s.offset, 0))
            } else {
                self.side(w.hemi, |s| s.unlabeled, new)
            };
        }
        if o.debug {
            let _ = writeln!(
                w.text,
                "RelabelSegVox(): {c} {r} {s}   {vol} {new}   {} {} {} {}",
                w.ndotcheck,
                w.hemi,
                w.surftype,
                g6(w.dmin)
            );
        }
        Ok(new)
    }

    /// The setting of the hemisphere `hemi` (1 left, 2 right), `other` for none.
    fn side(&self, hemi: i32, of: fn(&super::options::Side) -> i32, other: i32) -> i32 {
        match hemi {
            1 => of(&self.o.sides[0]),
            2 => of(&self.o.sides[1]),
            _ => other,
        }
    }

    /// Whether a voxel of the cortex or the white matter keeps its label by default where
    /// FreeSurfer makes it unknown: one of the hemisphere not asked for (`--lh`, `--rh`; FS-1951),
    /// a hypointensity with `--no-hypo-as-wm` (FS-1953).
    fn kept(&self, w: &mut Worker, crs: [i32; 3], vol: i32) -> bool {
        let o = self.o;
        if o.sides.iter().any(|s| !s.wanted) && !o.sides[self.hemisphere(crs, vol)].wanted {
            w.g.notices.add(
                &FS_1951,
                format!(
                    "{NAME}: --lh or --rh: FreeSurfer makes the other hemisphere's voxels unknown"
                ),
            );
        } else if o.label_wm && !o.hypo_as_wm && is_hypo(vol) {
            w.g.notices.add(
                &FS_1953,
                format!("{NAME}: --label-wm with --no-hypo-as-wm: FreeSurfer makes the hypointensities unknown"),
            );
        } else {
            return false;
        }
        !w.g.notices.reproduce()
    }

    /// `RelabelSegVoxWithRibbon(c, r, s, ndotcheck)`: cortex, white matter, cerebellar cortex,
    /// hypointensities and background against the ribbon; white matter outside the ribbon by the
    /// vertex closest to it: unknown near the cortex (`?h.cortex.label`), kept near the medial wall.
    fn with_ribbon(
        &self,
        w: &mut Worker,
        crs: [i32; 3],
        vol: i32,
        ribbon: i32,
    ) -> Result<i32, Fatal> {
        let [c, r, s] = crs;
        if self.o.debug {
            let _ = writeln!(
                w.text,
                "RelabelSegVoxWithRibbon(): {c} {r} {s}   {vol} {ribbon} "
            );
        }
        let (cortex, white) = (is_cortex(vol), is_white_class(vol));
        let (cerebellum, hypo) = (is_cerebellar_gm(vol), is_hypo(vol));
        if !cortex && !white && !cerebellum && !hypo && vol != 0 {
            return Ok(vol);
        }
        if ribbon == 0 && vol == 0 {
            return Ok(vol);
        }
        let (to_cortex, to_white) = (is_cortex(ribbon), is_white_class(ribbon));
        if cortex {
            if ribbon == 0 || to_white {
                return Ok(ribbon);
            }
            if to_cortex {
                return Ok(vol);
            }
        }
        if cerebellum {
            if ribbon == 0 {
                return Ok(vol);
            }
            if to_cortex || to_white {
                return Ok(ribbon);
            }
        }
        if hypo {
            if ribbon == 0 || to_cortex {
                return Ok(ribbon);
            }
            if to_white {
                return Ok(if self.o.hypo_as_wm { ribbon } else { vol });
            }
        }
        if white {
            if to_cortex {
                return Ok(ribbon);
            }
            if to_white {
                return Ok(vol);
            }
        }
        let look = Look {
            hemis: [self.o.sides[0].wanted, self.o.sides[1].wanted],
            pial: true,
            dir: [0.0, 0.0],
        };
        // (its own hemisphere, surface and distance: the caller's are not touched)
        let mut own = Found::default();
        let Some((surface, vno)) = self.closest(w, crs, &look, &mut own)? else {
            return Ok(0);
        };
        let mask = surface.mris.vertex(vno).marked2;
        if self.o.debug {
            let _ = writeln!(
                w.text,
                "{c} {r} {s}   {vno} {} {} {}   {mask}",
                own.surftype,
                own.hemi,
                g6(own.dmin)
            );
        }
        Ok(if mask != 0 { ribbon } else { vol })
    }

    /// `RelabelSegVoxWithSurf(volseg, c, r, s, LabelType, ...)`: the place in the colour table of
    /// the annotation of the vertex closest to a voxel of the cortex (the white and pial surfaces,
    /// outside the first and inside the second) or of the white matter (inside the white surface); 0
    /// when none is near; of the nearest annotated vertex around when it has none.
    fn with_surface(&self, w: &mut Worker, crs: [i32; 3], vol: i32) -> Result<i32, Fatal> {
        let o = self.o;
        let cortex = o.label_cortex;
        let mut found = Found {
            hemi: 0,
            surftype: 0,
            dmin: 1e9,
        };
        let keep = |w: &mut Worker, f: &Found| {
            (w.hemi, w.surftype, w.dmin) = (f.hemi, f.surftype, f.dmin);
        };
        keep(w, &found);
        if o.debug {
            let [c, r, s] = crs;
            let [x, y, z] = self.ras(crs).map(g6);
            let _ = writeln!(
                w.text,
                "RelabelSegVoxWithSurf(): LabelType {} volsegid {vol}, LabelHypoAsWM {}, crs {c} {r} {s}, xyz {x} {y} {z}",
                if cortex { 1 } else { 2 },
                i32::from(o.hypo_as_wm)
            );
        }
        let mut look = Look {
            hemis: [false; 2],
            pial: cortex,
            dir: if cortex { [1.0, -1.0] } else { [-1.0, 0.0] },
        };
        if cortex {
            look.hemis = std::array::from_fn(|h| o.sides[h].wanted && vol == CORTEX[h]);
        } else {
            if !is_white_class(vol) && !(o.hypo_as_wm && is_hypo(vol)) {
                return Ok(vol);
            }
            let left = vol == HYPO && self.ras(crs)[0] <= 0.0;
            let right = vol == HYPO && self.ras(crs)[0] > 0.0;
            for (h, here) in [left, right].into_iter().enumerate() {
                look.hemis[h] =
                    o.sides[h].wanted && (vol == WHITE[h] || vol == SIDED_HYPO[h] || here);
            }
        }
        if o.debug {
            let _ = writeln!(
                w.text,
                "  Allow LH {} RH {} White 1 Pial {}, WDD {}, PDD {}",
                i32::from(look.hemis[0]),
                i32::from(look.hemis[1]),
                i32::from(look.pial),
                look.dir[0] as i32,
                look.dir[1] as i32
            );
        }
        let closest = self.closest(w, crs, &look, &mut found)?;
        let Some((surface, vno)) = closest else {
            found.hemi = 1 + self.hemisphere(crs, vol) as i32;
            keep(w, &found);
            if o.debug {
                let _ = writeln!(w.text, "  Closest Surf is NULL, hemi set to {}", found.hemi);
            }
            return Ok(0);
        };
        keep(w, &found);
        if surface.mris.ct.is_none() {
            w.untabled = w.untabled.min(crs[0]);
        }
        let mut id = surface.ids[vno];
        let annot = surface.mris.vertex(vno).annotation;
        if o.debug {
            let v = surface.mris.vertex(vno);
            let [x, y, z] = [v.x, v.y, v.z].map(|x| g6(f64::from(x)));
            let _ = writeln!(
                w.text,
                "  vtxno {vno} vtxxyz = [{x},{y},{z}] annot {annot}   annotid {id}"
            );
        }
        if id == -1 {
            id = self.annotated_around(w, surface, vno)?;
            if o.debug {
                let _ = writeln!(
                    w.text,
                    "  nearest annot {annot}   annotid {id} (nHopsMax {})",
                    o.hops
                );
            }
            id = id.max(0);
        }
        Ok(id)
    }

    /// The way from a vertex to the point against its normal (`dotfunc`), a cosine. FS-1952:
    /// FreeSurfer divides by `sqrt(dx^2 + dy^2 dz^2)`: the sign, all that counts, is the same but
    /// where that is 0 (a point with the vertex's x and its y or z: not a number, taken as the
    /// right side).
    fn dot(&self, w: &mut Worker, p: [f64; 3], surface: &Surface, vno: usize, dir: f64) -> f64 {
        let v = surface.mris.vertex(vno);
        let at = [v.x, v.y, v.z].map(f64::from);
        let n = [v.nx, v.ny, v.nz].map(f64::from);
        let d: [f64; 3] = std::array::from_fn(|k| sub64(p[k], at[k]));
        let with = |rms: f64| {
            let u = d.map(|x| div64(x, rms));
            add64(
                add64(mul64(u[0], n[0]), mul64(u[1], n[1])),
                mul64(u[2], n[2]),
            )
        };
        let xx = mul64(d[0], d[0]);
        let yy = mul64(d[1], d[1]);
        let theirs = with(sqrt64(add64(xx, mul64(mul64(yy, d[2]), d[2]))));
        let right = with(sqrt64(add64(add64(xx, yy), mul64(d[2], d[2]))));
        if (theirs * dir < 0.0) != (right * dir < 0.0) {
            w.g.notices.add(
                &FS_1952,
                format!("{NAME}: a voxel straight along an axis from its closest vertex: FreeSurfer does not see on which side of the surface it lies"),
            );
        }
        if w.g.notices.reproduce() {
            theirs
        } else {
            right
        }
    }

    /// `GetClosestVertexNo(...)`: the vertex closest to the voxel on the surfaces looked at, the
    /// first of equal distances (left white, left pial, right white, right pial); a surface whose
    /// closest vertex has the voxel on its wrong side gives its closest vertex on the right one.
    fn closest<'s>(
        &'s self,
        w: &mut Worker,
        crs: [i32; 3],
        look: &Look,
        found: &mut Found,
    ) -> Result<Option<(&'s Surface, usize)>, Fatal> {
        *found = Found {
            hemi: -1,
            surftype: -1,
            dmin: 1e10,
        };
        w.ndotcheck = 0;
        let p = self.ras(crs);
        let debug = self.o.debug;
        if debug {
            let [x, y, z] = p.map(g6);
            let _ = writeln!(w.text, "voxxyz = [{x} {y} {z}]");
        }
        // (vertex, distance) of each surface
        let mut near = [[(-1i32, FAR); 2]; 2];
        for (h, name) in ["lh", "rh"].into_iter().enumerate() {
            let Some(surfaces) = self.hemis[h].as_ref().filter(|_| look.hemis[h]) else {
                continue;
            };
            for (k, kind) in ["white", "pial"].into_iter().enumerate() {
                if k == 1 && !look.pial {
                    continue;
                }
                let surface = &surfaces[k];
                let (mut vno, mut d) = surface.grid.closest_in_table(
                    &mut w.g,
                    &mut w.err,
                    &surface.mris,
                    (&surface.table, &surface.at),
                    f64::from(self.o.hashres),
                    p.map(|x| x as f32),
                )?;
                if vno < 0 {
                    d = FAR;
                } else if look.dir[k] != 0.0 {
                    let dot = self.dot(w, p, surface, vno as usize, look.dir[k]);
                    if dot * look.dir[k] < 0.0 {
                        let print = |w: &mut Worker, dot: f64, vno: i32, d: f32, again: bool| {
                            // (the left hemisphere's lines hold no distance, and the white one's a
                            // blank more)
                            let _ = match (again, h, k) {
                                (true, ..) => writeln!(
                                    w.text,
                                    "  new dot = {}, vtxno {vno}, d={}",
                                    g6(dot),
                                    g6(f64::from(d))
                                ),
                                (_, 0, _) => writeln!(
                                    w.text,
                                    "{name} {kind} dot check failed dot = {}, vtxno {vno}{}",
                                    g6(dot),
                                    if k == 0 { " " } else { "" }
                                ),
                                _ => writeln!(
                                    w.text,
                                    "{name} {kind} dot check failed dot = {}, vtxno {vno}, d={}",
                                    g6(dot),
                                    g6(f64::from(d))
                                ),
                            };
                        };
                        if debug {
                            print(w, dot, vno, d, false);
                        }
                        let (v, far) = surface.grid.closest_with_dot_check(p, look.dir[k]);
                        (vno, d) = (v, far as f32);
                        w.ndotcheck += 1;
                        if debug && h == 1 {
                            // FS-1954: without such a vertex FreeSurfer reads the one before its
                            // first
                            let dot = match usize::try_from(vno) {
                                Ok(v) => self.dot(w, p, surface, v, look.dir[k]),
                                Err(_) => {
                                    w.g.notices.add(
                                        &FS_1954,
                                        format!("{NAME}: --debug: no vertex has the voxel on its right side: FreeSurfer reads one before the first (memory contents)"),
                                    );
                                    f64::NAN
                                }
                            };
                            print(w, dot, vno, d, true);
                        }
                    }
                }
                near[h][k] = (vno, d);
            }
        }
        if debug {
            for (h, name) in ["lh", "rh"].into_iter().enumerate() {
                for (k, kind) in ["w", "p"].into_iter().enumerate() {
                    let (vno, d) = near[h][k];
                    let _ = writeln!(
                        w.text,
                        "{name}{kind}vtx {vno} d{name}{kind} {}",
                        g6(f64::from(d))
                    );
                }
            }
        }
        let all = [near[0][0], near[0][1], near[1][0], near[1][1]];
        if all.iter().all(|&(v, _)| v < 0) {
            return Ok(None);
        }
        for (i, &(vno, d)) in all.iter().enumerate() {
            if !all.iter().all(|&(_, other)| d <= other) {
                continue;
            }
            let (h, k) = (i / 2, i % 2);
            *found = Found {
                hemi: h as i32 + 1,
                surftype: [GRAY_WHITE, GRAY_CSF][k],
                dmin: f64::from(d),
            };
            let surface = self.hemis[h].as_ref().map(|s| &s[k]);
            return Ok(surface.zip(usize::try_from(vno).ok()));
        }
        Ok(None)
    }

    /// `GetNearestVertexWithAnnot(CenterVtx, Surf, nHops)`: the annotation of the first annotated
    /// vertex around `center` (`SetSurfHopList`'s order: hop by hop up to `nHops - 1` links away,
    /// each hop's in the order of its predecessors' neighbours), or -1.
    fn annotated_around(
        &self,
        w: &mut Worker,
        surface: &Surface,
        center: usize,
    ) -> Result<i32, Fatal> {
        let hops = self.o.hops;
        if hops < 1 {
            w.g.notices.add(
                &larmorx_core::defects::FS_530,
                format!("{NAME}: --nhops {hops}: no vertex around is looked at"),
            );
            if w.g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            return Ok(-1);
        }
        let mut seen: HashSet<usize> = HashSet::from([center]);
        let mut hop = vec![center];
        for n in 0..hops {
            if let Some(&id) = hop.iter().map(|&v| &surface.ids[v]).find(|&&id| id != -1) {
                return Ok(id);
            }
            if n + 1 == hops || hop.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for &v in &hop {
                let t = surface.mris.topology(v);
                let count = usize::try_from(t.vnum).unwrap_or(0);
                for &nbr in t.v.as_deref().unwrap_or(&[]).iter().take(count) {
                    if seen.insert(nbr as usize) {
                        next.push(nbr as usize);
                    }
                }
            }
            hop = next;
        }
        Ok(-1)
    }
}

/// What a search found: the hemisphere (1 left, 2 right), the surface, the distance.
#[derive(Default)]
struct Found {
    hemi: i32,
    surftype: i32,
    dmin: f64,
}

/// Each vertex's annotation as `of` gives its place, one call for each annotation.
pub fn places(mris: &Mris, mut of: impl FnMut(i32) -> i32) -> Vec<i32> {
    let mut known: HashMap<i32, i32> = HashMap::new();
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    (0..n)
        .map(|v| {
            let annot = mris.vertex(v).annotation;
            *known.entry(annot).or_insert_with(|| of(annot))
        })
        .collect()
}
