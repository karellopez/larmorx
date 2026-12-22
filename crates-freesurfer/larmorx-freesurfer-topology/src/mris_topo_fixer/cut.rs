// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's cuts (relay 75 of track D, `mris_topo_fixer` part 2):
//! `mris_topo_fixer/surface.cpp`'s `KnitPatch` (700-792), `CutLoop` (811-1189) and `CutPatch`
//! (1353-1426). `ExtractPatch`, `IncreaseEuler` and `CorrectTopology` (600-680, 1252-1351) are
//! compiled into the program but never called (the program cuts its patches with `CutPatch`):
//! not translated.
//!
//! Arithmetic in `double`, in the source's order (no fused operations); a NaN takes SSE's rules.

use std::io::Write;

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add64, div64, mul64};

use super::classes::{Loop, check};
use super::fastloop::{FastLoop, LoopNotes};
use super::patchdisk::PatchDisk;
use super::surface::Surface;

fn len(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn idx(n: i32) -> usize {
    usize::try_from(n).expect("an index outside the surface")
}

/// `2/3 a + 1/3 b` as `a*x_a + (1.-a)*x_b` with `a = 2./3.`.
fn third(a: f64, b: f64) -> f64 {
    let w = 2.0 / 3.0;
    add64(mul64(w, a), mul64(1.0 - w, b))
}

impl Surface {
    /// The vertex two thirds of the way from `va` to `vb` (one third from `va`): the one already
    /// made for that edge (`va`'s edge state toward `vb`), else a new one (room for 6 faces and 6
    /// neighbours, `va` its first neighbour, marked 1) recorded in `va`'s edge state.
    fn split(&mut self, va: i32, vb: i32) -> i32 {
        let a = &self.vertices[idx(va)];
        let at = a.v[..len(a.vnum)].iter().position(|&x| x == vb);
        if let Some(p) = at
            && a.e[p] != -1
        {
            return a.e[p];
        }
        let vno = self.nvertices;
        self.nvertices += 1;
        let (xa, ya, za) = (a.x, a.y, a.z);
        let b = &self.vertices[idx(vb)];
        let (xb, yb, zb) = (b.x, b.y, b.z);
        let vnew = &mut self.vertices[idx(vno)];
        vnew.x = third(xa, xb);
        vnew.y = third(ya, yb);
        vnew.z = third(za, zb);
        vnew.allocate_faces(6);
        vnew.allocate_vertices(6);
        vnew.v[0] = va;
        vnew.e[0] = -1;
        vnew.vnum = 1;
        vnew.marked = 1;
        if let Some(p) = at {
            self.vertices[idx(va)].e[p] = vno;
        }
        vno
    }

    /// `vertices[a].v[vnum] = b`, its edge state -1 (no growth: FreeSurfer writes in place).
    fn link(&mut self, a: i32, b: i32) {
        let v = &mut self.vertices[idx(a)];
        let k = len(v.vnum);
        v.v[k] = b;
        v.e[k] = -1;
        v.vnum += 1;
    }

    /// `vertices[a].f[fnum] = fno`, `n[fnum] = pos` (no growth).
    fn put_face(&mut self, a: i32, fno: i32, pos: i32) {
        let v = &mut self.vertices[idx(a)];
        let k = len(v.fnum);
        v.f[k] = fno;
        v.n[k] = pos;
        v.fnum += 1;
    }

    /// Every face entry `old` of vertex `a` becomes `new` with the position `pos`.
    fn retarget(&mut self, a: i32, old: i32, new: i32, pos: i32) {
        let v = &mut self.vertices[idx(a)];
        for p in 0..len(v.fnum) {
            if v.f[p] == old {
                v.f[p] = new;
                v.n[p] = pos;
            }
        }
    }

    /// `KnitPatch(loop, pdisk)`: the disk's ring reset; the disk's vertices added at the loop's
    /// mean position (marked 4; a ring point replaced by its new number), its faces and their
    /// connectivity; then the band of faces between the loop and the ring, each step adding the
    /// face that keeps the two walks' progress closest (`|r p1 - l (p2 + 1)| < |r (p1 + 1) - l
    /// p2|`: one along the ring), its corners linked.
    pub fn knit_patch(&mut self, out: &mut dyn Write, l: &Loop, pdisk: &mut PatchDisk) {
        pdisk.init();
        let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
        for n in 0..len(l.npoints) {
            let v = &self.vertices[idx(l.points[n])];
            x = add64(x, v.x);
            y = add64(y, v.y);
            z = add64(z, v.z);
        }
        let np = f64::from(l.npoints);
        (x, y, z) = (div64(x, np), div64(y, np), div64(z, np));
        for n in 0..len(pdisk.disk.nvertices) {
            let (fnum, vnum, marked) = {
                let s = &pdisk.disk.vertices[n];
                (s.fnum, s.vnum, s.marked)
            };
            pdisk.vtrans[n] = self.nvertices;
            if marked == 2 {
                pdisk.ring.replace(n as i32, self.nvertices);
            }
            let vdst = &mut self.vertices[idx(self.nvertices)];
            self.nvertices += 1;
            vdst.allocate_faces(fnum);
            vdst.allocate_vertices(vnum);
            (vdst.x, vdst.y, vdst.z) = (x, y, z);
            vdst.marked = 4;
        }
        for n in 0..len(pdisk.disk.nfaces) {
            let sv = pdisk.disk.faces[n].v;
            pdisk.ftrans[n] = self.nfaces;
            let f = &mut self.faces[idx(self.nfaces)];
            self.nfaces += 1;
            f.v = sv.map(|x| pdisk.vtrans[idx(x)]);
        }
        for n in 0..len(pdisk.disk.nvertices) {
            let vsrc = &pdisk.disk.vertices[n];
            let vdst = &mut self.vertices[idx(pdisk.vtrans[n])];
            vdst.fnum = vsrc.fnum;
            for p in 0..len(vsrc.fnum) {
                vdst.f[p] = pdisk.ftrans[idx(vsrc.f[p])];
                vdst.n[p] = vsrc.n[p];
            }
            vdst.vnum = vsrc.vnum;
            for p in 0..len(vsrc.vnum) {
                vdst.v[p] = pdisk.vtrans[idx(vsrc.v[p])];
                vdst.e[p] = 0;
            }
        }
        let (ln, rn) = (l.npoints, pdisk.ring.npoints);
        let (mut pos1, mut pos2) = (0i32, 0i32);
        while pos1 < ln || pos2 < rn {
            let (v0, v1, v2);
            let ring = &pdisk.ring;
            if pos1 == ln {
                v0 = l.at(out, 0);
                v1 = ring.at(out, pos2);
                v2 = ring.at(out, (pos2 + 1) % rn);
                pos2 += 1;
            } else if pos2 == rn {
                v1 = l.at(out, pos1);
                v2 = ring.at(out, 0);
                v0 = l.at(out, (pos1 + 1) % ln);
                pos1 += 1;
            } else {
                // `fabs(r*pos1 - l*(pos2+1.)) < fabs(r*(pos1+1.) - l*pos2)`: whole numbers, exact
                let a = (f64::from(rn * pos1) - f64::from(ln) * (f64::from(pos2) + 1.0)).abs();
                let b = (f64::from(rn) * (f64::from(pos1) + 1.0) - f64::from(ln * pos2)).abs();
                if a < b {
                    v0 = l.at(out, pos1);
                    v1 = ring.at(out, pos2);
                    v2 = ring.at(out, (pos2 + 1) % rn);
                    pos2 += 1;
                } else {
                    v1 = l.at(out, pos1);
                    v2 = ring.at(out, pos2);
                    v0 = l.at(out, (pos1 + 1) % ln);
                    pos1 += 1;
                }
            }
            let fno = self.nfaces;
            self.faces[idx(fno)].v = [v2, v1, v0];
            self.vertices[idx(v0)].add_face(fno, 2);
            self.vertices[idx(v1)].add_face(fno, 1);
            self.vertices[idx(v2)].add_face(fno, 0);
            self.nfaces += 1;
            self.vertices[idx(v0)].add_edge(v2);
            self.vertices[idx(v2)].add_edge(v0);
        }
    }

    /// `CutLoop(loop, very_small_patch)`: the surface cut along a loop of faces and both sides
    /// closed with a disk (`disks[wd]`, chosen by the loop's length: below 10, 14, 20 faces, or
    /// with `very_small_patch` 1 below 40, 80, 120). Each loop face (from its first edge whose
    /// neighbour is outside the loop) is split by two new vertices on each of its two other edges
    /// (two thirds of the way from the corner between them and from the far corners), into three
    /// faces; the two rings of new vertices are walked from the first face's and each knit to a
    /// disk ([`Surface::knit_patch`]); the disks' vertices within 2 rings that are not on a border
    /// are smoothed 150 times; the connectivity rebuilt and the Euler number computed. Each of
    /// FreeSurfer's `ASSERT`s prints `e` when it fails (the loop's validity, the room, the rings'
    /// lengths, the result's validity) and the cut goes on.
    pub fn cut_loop(
        &mut self,
        out: &mut dyn Write,
        l: &Loop,
        very_small_patch: i32,
        disks: &mut [PatchDisk],
    ) {
        let (mut first_v1, mut first_v2, mut first_v3, mut first_v4) = (-1, -1, -1, -1);
        if l.npoints == 0 {
            return;
        }
        let valid = self.loop_valid(l);
        check(out, valid);
        let np = l.npoints;
        let wd = if very_small_patch == 1 {
            match np {
                ..40 => 0,
                40..80 => 1,
                80..120 => 2,
                _ => 3,
            }
        } else {
            match np {
                ..10 => 0,
                10..14 => 1,
                14..20 => 2,
                _ => 3,
            }
        };
        let pdisk = &mut disks[wd];
        let mut vertex_list: Vec<i32> = Vec::with_capacity(3 * len(np));
        for f in &mut self.faces[..len(self.maxfaces)] {
            f.marked = 0;
        }
        for &fno in &l.points[..len(np)] {
            self.faces[idx(fno)].marked = 1;
        }
        for v in &mut self.vertices[..len(self.maxvertices)] {
            v.marked = 0;
            let k = len(v.vnum);
            for e in &mut v.e[..k] {
                *e = -1;
            }
        }
        self.expand(
            2 * np + 2 * pdisk.disk.nvertices,
            2 * (2 * np + pdisk.disk.nfaces + pdisk.ring.npoints),
        );
        for n in 0..len(np) {
            let fno = l.points[n];
            let face = self.faces[idx(fno)];
            let mut k = 0usize;
            for i in 0..3 {
                if face.f[i] == -1 || self.faces[idx(face.f[i])].marked == 0 {
                    k = i;
                    break;
                }
            }
            let vn0 = face.v[(k + 2) % 3];
            let vn1 = face.v[k];
            let vn2 = face.v[(k + 1) % 3];
            vertex_list.extend_from_slice(&[vn0, vn1, vn2]);

            let v1 = self.split(vn0, vn1);
            let v2 = self.split(vn0, vn2);
            self.link(v1, v2);
            self.link(v2, v1);
            // the face itself becomes vn0, v1, v2
            self.faces[idx(fno)].v[0] = vn0;
            self.retarget(vn0, fno, fno, 0);
            self.faces[idx(fno)].v[1] = v1;
            self.put_face(v1, fno, 1);
            self.faces[idx(fno)].v[2] = v2;
            self.put_face(v2, fno, 2);

            let v3 = self.split(vn1, vn0);
            let v4 = self.split(vn2, vn0);
            self.link(v3, v4);
            self.link(v4, v3);
            self.link(v3, vn2);

            // new face vn1, vn2, v3
            let nf1 = self.nfaces;
            self.nfaces += 1;
            self.faces[idx(nf1)].v[0] = vn1;
            self.retarget(vn1, fno, nf1, 0);
            self.faces[idx(nf1)].v[1] = vn2;
            self.retarget(vn2, fno, nf1, 1);
            self.faces[idx(nf1)].v[2] = v3;
            self.put_face(v3, nf1, 2);
            // new face vn2, v4, v3
            let nf2 = self.nfaces;
            self.nfaces += 1;
            self.faces[idx(nf2)].v[0] = vn2;
            {
                let w = &mut self.vertices[idx(vn2)];
                w.expand_faces(1);
                w.expand_vertices(1);
            }
            self.put_face(vn2, nf2, 0);
            self.link(vn2, v3);
            self.faces[idx(nf2)].v[1] = v4;
            self.put_face(v4, nf2, 1);
            self.faces[idx(nf2)].v[2] = v3;
            self.put_face(v3, nf2, 2);

            if n == 0 {
                (first_v1, first_v2, first_v3, first_v4) = (v2, v1, v3, v4);
            }
        }
        check(
            out,
            self.nvertices <= self.maxvertices && self.nfaces <= self.maxfaces,
        );
        check(out, vertex_list.len() == 3 * len(np));
        for &vno in &vertex_list {
            let v = &mut self.vertices[idx(vno)];
            for p in 0..len(v.vnum) {
                if v.e[p] >= 0 {
                    v.v[p] = v.e[p];
                    v.e[p] = -1;
                }
            }
        }
        let mut walk = |s: &mut Surface, a: i32, b: i32| {
            let mut ring = Loop::with_capacity(np);
            check(out, a != -1 && b != -1);
            ring.add_point(a);
            s.vertices[idx(a)].marked = 2;
            ring.add_point(b);
            s.vertices[idx(b)].marked = 2;
            let mut current = b;
            loop {
                let v = &s.vertices[idx(current)];
                let next = v.v[..len(v.vnum)]
                    .iter()
                    .copied()
                    .find(|&p| s.vertices[idx(p)].marked == 1);
                let Some(p) = next else { break };
                current = p;
                ring.add_point(p);
                s.vertices[idx(p)].marked = 2;
            }
            check(out, ring.npoints == np);
            ring
        };
        let ring_1 = walk(self, first_v1, first_v2);
        let ring_2 = walk(self, first_v3, first_v4);
        self.knit_patch(out, &ring_1, pdisk);
        self.knit_patch(out, &ring_2, pdisk);
        check(
            out,
            self.nvertices <= self.maxvertices && self.nfaces <= self.maxfaces,
        );
        self.expand_marks(2, 4);
        for v in &mut self.vertices[..len(self.nvertices)] {
            if v.vnum != v.fnum {
                v.marked = 0;
            }
        }
        let vert: Vec<i32> = (0..self.nvertices)
            .filter(|&n| self.vertices[idx(n)].marked == 4)
            .collect();
        self.smooth_list(150, &vert);
        self.init_surface();
        self.get_euler(-1);
        let valid = self.is_surface_valid(out, false);
        check(out, valid);
    }

    /// `CutPatch(seed, maxinitface, nattempts, very_small_patch)`: one loop cut, the Euler number
    /// raised by 2. A seed of -2 asks for the shortest of the loops found from `nattempts` seeds
    /// (`FastLoop::find_minimal_loop`); otherwise a loop from a seed face (the given one first when
    /// it is below `maxinitface`, then drawn by `random`), at most `nattempts` (at least 1) tries.
    /// With two loops found, one is drawn (`random(2)`: 1 the second). Returns 0 for a surface of
    /// Euler number 1 (nothing to do), -1 when no loop was found, -2 when the cut surface is not
    /// valid or its Euler number is not 2 more, else the seed face.
    #[allow(clippy::too_many_arguments)]
    pub fn cut_patch(
        &mut self,
        out: &mut dyn Write,
        random: &mut dyn FnMut(i32) -> Result<i32, Fatal>,
        mut seed: i32,
        mut maxinitface: i32,
        mut nattempts: i32,
        very_small_patch: i32,
        disks: &mut [PatchDisk],
        notes: &mut LoopNotes,
    ) -> Result<i32, Fatal> {
        let mut mode = 0;
        if seed < 0 {
            if seed == -2 {
                mode = 1;
            }
            seed = -1;
        }
        if self.euler == 1 {
            return Ok(0);
        }
        let init_euler = self.euler;
        if maxinitface < 0 || maxinitface > self.nfaces {
            maxinitface = self.nfaces;
        }
        if seed < 0 || seed >= maxinitface {
            seed = -1;
        }
        if nattempts < 1 {
            nattempts = 1;
        }
        let (loops, seed_face) = {
            let defect_faces: Vec<i32> = (0..self.nfaces).collect();
            let mut fl = FastLoop::new(self);
            fl.notes = *notes;
            fl.set_defect_list(&defect_faces);
            let mut ntries = 0;
            let found = loop {
                ntries += 1;
                if ntries > nattempts {
                    break None;
                }
                // FreeSurfer draws again until the face is below `maxinitface`: with no face (0)
                // it never ends; the program's patches always have faces
                if maxinitface <= 0 {
                    break None;
                }
                let mut seed_face = loop {
                    let f = random(maxinitface)?;
                    if (0..maxinitface).contains(&f) {
                        break f;
                    }
                };
                if seed >= 0 && seed < maxinitface {
                    seed_face = seed;
                    seed = -2;
                }
                if mode == 1 {
                    let mut l = Loop::default();
                    fl.find_minimal_loop(out, random, &mut l, maxinitface, nattempts)?;
                    if l.npoints != 0 {
                        break Some(([l, Loop::default()], seed_face));
                    }
                } else if let Some(ls) = fl.find_loop(out, random, seed_face)? {
                    break Some((ls, seed_face));
                }
            };
            *notes = fl.notes;
            let Some(found) = found else {
                return Ok(-1);
            };
            found
        };
        let which = if loops[1].npoints != 0 && random(2)? == 1 {
            1
        } else {
            0
        };
        self.cut_loop(out, &loops[which], very_small_patch, disks);
        self.get_euler(-1);
        if !self.is_surface_valid(out, false) || self.euler != init_euler + 2 {
            return Ok(-2);
        }
        Ok(seed_face)
    }
}
