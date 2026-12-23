// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The removal of a sphere's negative faces by smoothing, on the few vertices it moves (relay 79 of
//! track C; speed, for `mris_register` and `mris_sphere`).
//!
//! `MRISremoveOverlapWithSmoothing` takes up to a thousand steps, each with every metric property of
//! the surface computed twice, to move the corners of a handful of faces. [`Patch`] keeps the
//! positions, the faces and which of them are negative; a step smooths the marked vertices, projects
//! every vertex onto the sphere as `mrisProjectSurface` does (one whose rounding moves it counts as
//! moved) and looks again only at the faces of the vertices that moved. The operations and their
//! order are [`crate::timestep::smoothing_time_step`]'s, the projection's and the metric
//! properties', so the positions and the counts are the same, bit for bit; the surface's own
//! arrays are made anew when the steps end ([`Patch::end`]).
//!
//! As [`crate::trial`], it gives no answer where the metric properties would do more than compute
//! (a face without an area, a vertex whose normal vanishes): [`Patch::step`] then puts the
//! surface where it was before the step, for the step to be taken on it.

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{discrete, mp};

use crate::trial::{SMALL_AREA, face_area, has_normal, onto, with_length};

/// A sphere whose negative faces are being smoothed away.
pub struct Patch {
    pos: Vec<[f32; 4]>,
    faces: Vec<[u32; 3]>,
    /// Which faces are negative, and how many.
    negative: Vec<bool>,
    count: i32,
    /// Each vertex's gradient of the last step that marked it (`dx`, `dy`, `dz`).
    grad: Vec<Option<[f32; 3]>>,
    steps: i32,
}

impl Patch {
    /// The surface, its metric properties those of its positions; `None` for one that is not a
    /// sphere, has something ripped, or when the steps print a vertex or verbose diagnostics.
    pub fn of(g: &Globals, sg: &SurfGlobals, io: &Io, mris: &Mris) -> Option<Patch> {
        let plain = |name: &str| io.env.get(name).is_none();
        if (mris.status != MrisStatus::SPHERE && mris.status != MrisStatus::PARAMETERIZED_SPHERE)
            || mris.radius.abs() < f64::from(f32::EPSILON)
            || g.gdiag_no >= 0
            || larmorx_freesurfer_core::diag::verbose_on(g)
            || !plain("FS_FASTER_MP")
            || !plain("FREESURFER_OLD_MRIScomputeMetricProperties")
        {
            return None;
        }
        let nv = usize::try_from(mris.nvertices).ok()?;
        let nf = usize::try_from(mris.nfaces).ok()?;
        let mut pos = Vec::with_capacity(nv);
        for vno in 0..nv {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                return None;
            }
            pos.push(with_length([v.x, v.y, v.z]));
        }
        let mut faces = Vec::with_capacity(nf);
        for fno in 0..nf {
            let f = mris.face(fno);
            if f.ripflag != 0 {
                return None;
            }
            let [a, b, c] = f.v.map(u32::try_from);
            faces.push([a.ok()?, b.ok()?, c.ok()?]);
        }
        let mut p = Patch {
            pos,
            negative: vec![false; nf],
            faces,
            count: 0,
            grad: vec![None; nv],
            steps: 0,
        };
        let all: Vec<u32> = (0..nf as u32).collect();
        p.look(sg, mris, &all).then_some(p)
    }

    /// The negative faces.
    pub fn count(&self) -> i32 {
        self.count
    }

    /// The signs of `faces` anew; `false` where the metric properties would do more than
    /// compute them.
    fn look(&mut self, sg: &SurfGlobals, mris: &Mris, faces: &[u32]) -> bool {
        let mut look: Vec<u32> = Vec::new();
        for &f in faces {
            let corners = self.faces[f as usize];
            let (area, dot) = face_area(corners.map(|v| self.pos[v as usize]));
            if area.is_nan() || area <= 0.0 {
                return false;
            }
            let negative = dot < 0.0;
            if self.negative[f as usize] != negative {
                self.negative[f as usize] = negative;
                self.count += if negative { 1 } else { -1 };
            }
            if dot.is_nan() || dot <= 0.0 || area < SMALL_AREA {
                look.extend(corners);
            }
        }
        look.sort_unstable();
        look.dedup();
        look.iter()
            .all(|&v| has_normal(sg, mris, v as usize, &self.pos))
    }

    /// One step (`mrisSmoothingTimeStep(mris, parms)` with `dt` and `max_nbrs`, `mrisProjectSurface`,
    /// `MRIScomputeMetricProperties`); `false`, the surface put where the steps before left it, when
    /// it must be taken there.
    pub fn step(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        dt: f64,
        max_nbrs: i32,
    ) -> Result<bool, Fatal> {
        let r = mris.radius;
        // the corners of the negative faces, then as many rings more as asked, in vertex order
        let mut marked: Vec<u32> = self
            .negative
            .iter()
            .zip(&self.faces)
            .filter(|(n, _)| **n)
            .flat_map(|(_, f)| *f)
            .collect();
        let ring = |v: u32| {
            let vt = mris.topology(v as usize);
            let n = usize::try_from(vt.vnum).unwrap_or(0);
            let list = vt.v.as_deref().unwrap_or(&[]);
            list[..n.min(list.len())].iter().map(|&x| x as u32)
        };
        for _ in 0..max_nbrs {
            // (a vertex takes the mark of a neighbour in its own list; the lists go both ways)
            let more: Vec<u32> = marked.iter().flat_map(|&v| ring(v)).collect();
            marked.extend(more);
        }
        marked.sort_unstable();
        marked.dedup();
        let mut moved: Vec<(u32, [f32; 3], [f32; 3])> = Vec::with_capacity(marked.len());
        for &v in &marked {
            let [x, y, z, _] = self.pos[v as usize];
            let p = [x, y, z].map(f64::from);
            let (mut d, mut n) = ([0.0f64; 3], 0i32);
            for j in ring(v) {
                let q = self.pos[j as usize];
                for k in 0..3 {
                    d[k] += f64::from(q[k]) - p[k];
                }
                n += 1;
            }
            if n > 0 {
                d = d.map(|c| c / f64::from(n));
            }
            let d = d.map(|c| c as f32);
            let to = std::array::from_fn(|k| (p[k] + f64::from(d[k]) * dt) as f32);
            moved.push((v, d, to));
        }
        let before = self.pos.clone();
        for &(v, _, [x, y, z]) in &moved {
            self.pos[v as usize] = [x, y, z, 0.0];
        }
        // the projection, and the faces of every vertex it or the smoothing moved
        let mut faces: Vec<u32> = Vec::new();
        for (vno, p) in self.pos.iter_mut().enumerate() {
            let q = with_length(onto([p[0], p[1], p[2]].map(f64::from), r));
            let was = &before[vno];
            if q[3].is_nan() || q[3] < f32::EPSILON {
                self.pos = before;
                self.end(g, sg, io, mris)?;
                return Ok(false);
            }
            *p = q;
            if q.map(f32::to_bits) != was.map(f32::to_bits) {
                let vt = mris.topology(vno);
                let list = vt.f.as_deref().unwrap_or(&[]);
                faces.extend(list[..usize::from(vt.num)].iter().map(|&f| f as u32));
            }
        }
        faces.sort_unstable();
        faces.dedup();
        if !self.look(sg, mris, &faces) {
            self.pos = before;
            self.end(g, sg, io, mris)?;
            return Ok(false);
        }
        for (v, d, _) in moved {
            self.grad[v as usize] = Some(d);
        }
        self.steps += 1;
        Ok(true)
    }

    /// The surface where the steps left it, with its metric properties.
    pub fn end(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
    ) -> Result<(), Fatal> {
        if self.steps == 0 {
            return Ok(());
        }
        for (vno, (p, d)) in self.pos.iter().zip(&self.grad).enumerate() {
            let v = mris.vertex_mut(vno);
            [v.x, v.y, v.z, _] = *p;
            if let Some(d) = *d {
                [v.dx, v.dy, v.dz] = d;
            }
        }
        // (counted twice a step in FreeSurfer, once of them here)
        sg.mp_calls = sg.mp_calls.wrapping_add(2 * self.steps - 1);
        self.steps = 0;
        discrete::clear_marks(mris);
        mp::compute_metric_properties(g, sg, io, mris)?;
        Ok(())
    }
}
