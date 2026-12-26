// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The points a user sets where a surface should be (`utils/targetpointset.cpp` 1-466,
//! `SurfacePointSet`; `utils/dtk.fs.cpp` 127-148, 190-210 and 239-263, the track file; queue item
//! 3.5-10, relay 80 of track D, for `mris_place_surface --tps`): each point is given to the vertex
//! nearest to it and to that vertex's neighbours, which are pulled there.
//!
//! The mapping depends on where the surface is and is made again at every gradient and every error;
//! the port keeps the last one while the surface has not moved.
//!
//! Defects: FS-1870 (a file that is not a point set ends the program with an abort), FS-1871 (the
//! neighbours looked up by the point's place in the first mapping), FS-1872 (outputs without a
//! volume or a surface: crashes), FS-1873 (a point no vertex is near), FS-2196 (the track file's places and header:
//! by default a TrackVis file that every reader places alike), FS-2256 (0 rings or fewer).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1870, FS_1871, FS_1872, FS_1873, FS_2196, FS_2256};
use larmorx_core::json;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::sse::DEFAULT_NAN64;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_io::pointset::{FsJson, Point, PointSet};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc, mri_alloc_from_vol_geom};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props::find_closest_vertex;
use larmorx_freesurfer_surf::props9::set_surf_hop_list;
use larmorx_freesurfer_surf::sclust::map_surf_clusters;
use larmorx_freesurfer_surf::valfile::write_patch;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;
use larmorx_freesurfer_volume::coords::{dircos_to_orientation_string, ras_to_surface_ras};

use crate::placeterms::P;

/// The status of a process ended by `SIGSEGV` or `SIGABRT`, as a shell reports it.
const SEGFAULT: i32 = 139;
const ABORT: i32 = 134;

/// A vertex pulled to a target.
#[derive(Clone, Copy, Debug)]
struct Pulled {
    vno: i32,
    /// The points averaged into the target.
    points: i32,
    target: [f64; 3],
    /// From the vertex to the target: the vector, its length, its angle to the normal (degrees).
    way: [f64; 3],
    dist: f64,
    angle: f64,
}

/// `SurfacePointSet`.
#[derive(Debug)]
pub struct SurfacePointSet {
    /// The points in the order of the file, a coordinate that is not a number as the exception
    /// FreeSurfer ends with when it takes it.
    points: Vec<Result<[f32; 3], json::Error>>,
    /// Whether the points are in the surface's own coordinates (`vox2ras` is `tkreg`).
    tkreg: Result<bool, json::Error>,
    pub nhops: i32,
    pub fill_holes: i32,
    pub prune_by_angle: i32,
    pub angle_deg_thresh: f64,
    pub prune_by_dist: i32,
    pub dist_mm_thresh: f64,
    pub debug: bool,
    /// The hop lists made so far (`m_shl`), with their centres.
    hops: Vec<(i32, Vec<Vec<i32>>)>,
    /// `mri`: the volume of the surface's geometry, made when the points need it.
    mri: Option<Mri>,
    /// The last mapping, where the surface was for it, and what it printed.
    list: Vec<Pulled>,
    at: Vec<P>,
    said: String,
    mapped: bool,
}

/// `%g`.
fn g6(x: f64) -> String {
    larmorx_core::cfmt::g(x, 6)
}

fn exception(g: &mut Globals, io: &mut Io, name: &str, e: &json::Error) -> Fatal {
    let what = String::from_utf8_lossy(&e.message).into_owned();
    g.notices.add(
        &FS_1870,
        format!("--tps {name}: not a point set ({what}): FreeSurfer ends with an uncaught exception (an abort, status 134)"),
    );
    if g.notices.reproduce() {
        let _ = write!(
            io.err,
            "terminate called after throwing an instance of 'nlohmann::detail::{}'\n  what():  ",
            e.kind
        );
        let _ = io.err.write_all(&e.message);
        let _ = io.err.write_all(b"\n");
        return Fatal::Exit(ABORT);
    }
    log::error(g, io.err, &format!("--tps {name}: not a point set: {what}"));
    Fatal::Exit(1)
}

impl SurfacePointSet {
    /// The point set in the file `name` (`istream >> json`, then its `points` counted), with the
    /// class's defaults; the count of points. A file without points: `error: could not read point
    /// set`, status 1. FS-1870: a file that is not JSON, or whose points or coordinates are not
    /// what they must be, ends FreeSurfer with an uncaught exception (`reproduce`: the same, where
    /// FreeSurfer meets it); by default an error here, status 1.
    pub fn read(
        g: &mut Globals,
        io: &mut Io,
        dir: Option<&Path>,
        name: &str,
    ) -> Result<(SurfacePointSet, i32), Fatal> {
        let path = resolve(dir, name);
        let bytes = std::fs::read(&path).unwrap_or_default();
        let parsed = json::parse(&bytes, false).and_then(|(mut j, _)| {
            let n = j.index_key(b"points", &FsJson)?.size();
            Ok((j, n))
        });
        let (mut j, n) = match parsed {
            Ok(x) => x,
            Err(e) => return Err(exception(g, io, name, &e)),
        };
        if n < 1 {
            log::fatal(g, io.err, 1, "could not read point set")?;
        }
        // (the library's number scanner clears `errno`)
        g.errno = 0;
        let tkreg = j
            .index_key(b"vox2ras", &FsJson)
            .and_then(|v| Ok(v.get_string()? == b"tkreg"));
        let mut all = j.index_key(b"points", &FsJson).cloned().unwrap_or_default();
        let mut points = Vec::with_capacity(n);
        for i in 0..n {
            let one = |all: &mut json::Value| -> Result<[f32; 3], json::Error> {
                let p = all.index(i, &FsJson)?.index_key(b"coordinates", &FsJson)?;
                let mut at = |k: &[u8]| p.index_key(k, &FsJson)?.get_f32();
                Ok([at(b"x")?, at(b"y")?, at(b"z")?])
            };
            points.push(one(&mut all));
        }
        if !g.notices.reproduce() {
            let first = tkreg
                .as_ref()
                .err()
                .or(points.iter().find_map(|p| p.as_ref().err()));
            if let Some(e) = first.cloned() {
                return Err(exception(g, io, name, &e));
            }
        }
        let set = SurfacePointSet {
            points,
            tkreg,
            nhops: 2,
            fill_holes: 1,
            prune_by_angle: 1,
            angle_deg_thresh: 60.0,
            prune_by_dist: 1,
            dist_mm_thresh: 1.0,
            debug: false,
            hops: Vec::new(),
            mri: None,
            list: Vec::new(),
            at: Vec::new(),
            said: String::new(),
            mapped: false,
        };
        Ok((set, n as i32))
    }

    /// `CostAndGrad(weight, ComputeGradient)`: the sum of the squared distances of the vertices
    /// pulled to their targets, and what the pull adds to each one's gradient (`weight` times the
    /// unit vector to its target), given to `add`. The surface's positions, normals and areas are
    /// those of its metric properties. A weight of 0: 0.
    pub fn cost_and_grad(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        surf: &mut Mris,
        weight: f64,
        mut add: Option<&mut dyn FnMut(i32, [f64; 3])>,
    ) -> Result<f64, Fatal> {
        if weight == 0.0 {
            return Ok(0.0);
        }
        if weight.is_nan() || weight < 0.0 {
            // (the program gives the class its surface only for a weight above 0)
            self.crash(g, false)?;
        }
        self.map(g, io, surf)?;
        let mut sse = 0.0;
        for p in &self.list {
            sse += p.dist * p.dist;
            if let Some(add) = add.as_mut() {
                add(p.vno, p.way.map(|x| weight * x / p.dist));
            }
        }
        if self.debug {
            let _ = writeln!(
                io.out,
                "  targetpointset C&G w={} sse = {}",
                g6(weight),
                g6(sse)
            );
        }
        Ok(sse)
    }

    /// `MapPointSet()`, unless the surface is where the last one found it.
    fn map(&mut self, g: &mut Globals, io: &mut Io, surf: &mut Mris) -> Result<(), Fatal> {
        let n = usize::try_from(surf.nvertices).unwrap_or(0);
        let here = |v: usize| {
            let v = surf.vertex(v);
            [v.x, v.y, v.z]
        };
        let same = |a: P, b: P| a.map(f32::to_bits) == b.map(f32::to_bits);
        if !(self.mapped && self.at.len() == n && (0..n).all(|v| same(self.at[v], here(v)))) {
            self.at = (0..n).map(here).collect();
            self.said.clear();
            let r = self.map_again(g, io, surf);
            if let Err(e) = r {
                let _ = io.out.write_all(self.said.as_bytes());
                return Err(e);
            }
            self.mapped = true;
        }
        let _ = io.out.write_all(self.said.as_bytes());
        let _ = io.out.flush();
        Ok(())
    }

    /// The largest distance between neighbours: the side of the table's cubes.
    fn max_spacing(surf: &Mris) -> f64 {
        let mut max = -1.0f64;
        for vno in 0..usize::try_from(surf.nvertices).unwrap_or(0) {
            let v = surf.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let t = surf.topology(vno);
            let k = usize::try_from(t.vnum).unwrap_or(0);
            for &u in t.v.as_deref().unwrap_or(&[]).iter().take(k) {
                let u = surf.vertex(u as usize);
                let d = [u.x - v.x, u.y - v.y, u.z - v.z];
                let d = f64::from((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                if d > max {
                    max = d;
                }
            }
        }
        max
    }

    fn map_again(&mut self, g: &mut Globals, io: &mut Io, surf: &mut Mris) -> Result<(), Fatal> {
        let tkreg = match &self.tkreg {
            Ok(t) => *t,
            Err(e) => return Err(exception(g, io, "", &e.clone())),
        };
        let table = Mht::create_vertex_table_resolution(
            g,
            io.err,
            surf,
            CURRENT_VERTICES,
            Self::max_spacing(surf) as f32,
        )?;
        if !tkreg && self.mri.is_none() {
            self.mri = Some(self.template(g, io, surf)?);
        }
        let debug = self.debug;
        let mut said = String::new();
        let mut list: Vec<Pulled> = Vec::new();
        for (i, p) in self.points.iter().enumerate() {
            let p = match p {
                Ok(p) => p.map(f64::from),
                Err(e) => {
                    self.said = said;
                    return Err(exception(g, io, "", &e.clone()));
                }
            };
            let p = match &self.mri {
                Some(m) if !tkreg => {
                    ras_to_surface_ras(g, io.out, io.err, &m.vg, p[0], p[1], p[2])?.1
                }
                _ => p,
            };
            let q = p.map(|x| x as f32);
            let mut vno = table.find_closest_vertex_no_xyz(g, io.err, surf, q)?.0;
            if vno < 0 {
                vno = find_closest_vertex(g, io, surf, q, CURRENT_VERTICES)?.0;
            }
            if vno < 0 {
                g.notices.add(
                    &FS_1873,
                    format!("--tps: no vertex within 10 m of point {i}: FreeSurfer pulls the vertex -1, in memory it does not own, and aborts in the end (status 134)"),
                );
                self.said = said;
                if g.notices.reproduce() {
                    return Err(Fatal::Exit(ABORT));
                }
                let _ = writeln!(io.err, "ERROR: --tps: no vertex is near point {}", i + 1);
                return Err(Fatal::Exit(1));
            }
            let known = list.iter().position(|x| x.vno == vno);
            if debug {
                said.push_str(&format!(
                    "{} {i:2} {vno:5} {} {} {}\n",
                    if known.is_some() { "PA" } else { "P " },
                    g6(p[0]),
                    g6(p[1]),
                    g6(p[2])
                ));
            }
            if let Some(m) = known {
                for (t, x) in list[m].target.iter_mut().zip(p) {
                    *t += x;
                }
                list[m].points += 1;
                continue;
            }
            list.push(Pulled {
                vno,
                points: 1,
                target: p,
                way: [0.0; 3],
                dist: 0.0,
                angle: 0.0,
            });
            if !self.hops.iter().any(|h| h.0 == vno) {
                let mut nhops = self.nhops;
                if nhops < 1 {
                    // FS-2256: no ring at all: FreeSurfer writes into empty lists and crashes
                    g.notices.add(
                        &FS_2256,
                        format!("--tps with {nhops} rings: FreeSurfer crashes (status 139): only the vertices nearest to the points are pulled"),
                    );
                    if !g.notices.reproduce() {
                        nhops = 1;
                    }
                }
                let Some(h) = set_surf_hop_list(g, io, vno, surf, nhops)? else {
                    return Err(Fatal::Exit(1));
                };
                self.hops.push((vno, h.vtxlist));
            }
        }
        drop(table);
        let average = |list: &mut [Pulled]| {
            for p in list {
                if p.points > 1 {
                    p.target = p.target.map(|x| x / f64::from(p.points));
                }
            }
        };
        average(&mut list);

        // each point's vertex passes its target on to its neighbours
        let primary = list.len();
        let f2 = |t: [f64; 3]| t.map(|x| fmt_f(x, 5, 2)).join(",");
        for k in 0..primary {
            let vno0 = list[k].vno;
            // FS-1871: the k-th list ever made, not this vertex's
            let mut hops = &self.hops[k];
            if hops.0 != vno0 {
                g.notices.add(
                    &FS_1871,
                    "--tps: a point's nearest vertex has changed since the first step: FreeSurfer pulls the neighbours of the one it had then",
                );
                if !g.notices.reproduce() {
                    let own = self.hops.iter().find(|h| h.0 == vno0);
                    hops = own.expect("made above");
                }
            }
            for (h, near) in hops.1.iter().enumerate() {
                for (n, &vno) in near.iter().enumerate() {
                    if list[..primary].iter().any(|x| x.vno == vno) {
                        continue;
                    }
                    let nlist = list.len();
                    let target = list[k].target;
                    let known = list.iter().position(|x| x.vno == vno);
                    if debug {
                        said.push_str(&format!(
                            "{} {nlist:3} {k:2} {h} {n:3} {vno:6} {vno0:6}{} [{}]",
                            if known.is_some() { "A" } else { "S" },
                            if known.is_some() { " " } else { "" },
                            f2(target)
                        ));
                        if let Some(m) = known {
                            said.push_str(&format!(" {m:3}"));
                        }
                        said.push('\n');
                    }
                    if let Some(m) = known {
                        for (t, x) in list[m].target.iter_mut().zip(target) {
                            *t += x;
                        }
                        list[m].points += 1;
                    } else {
                        list.push(Pulled {
                            vno,
                            points: 1,
                            target,
                            ..list[k]
                        });
                    }
                }
            }
        }
        average(&mut list[primary..]);
        if self.fill_holes != 0 {
            fill(g, io, surf, &mut list, debug.then_some(&mut said))?;
        }

        for p in &mut list {
            let v = surf.vertex(p.vno as usize);
            let w = |a: f32| f64::from(a);
            let [dx, dy, dz] = [
                p.target[0] - w(v.x),
                p.target[1] - w(v.y),
                p.target[2] - w(v.z),
            ];
            p.way = [dx, dy, dz];
            p.dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let c = (dx * w(v.nx) + dy * w(v.ny) + dz * w(v.nz)) / p.dist;
            p.angle = if c.is_nan() {
                DEFAULT_NAN64
            } else {
                larmorx_core::math::acos(c.clamp(-1.0, 1.0)) * 180.0 / std::f64::consts::PI
            };
        }
        let mut prune = |on: i32, what: &str, out: &dyn Fn(&Pulled) -> bool| {
            if on == 0 {
                return;
            }
            // (its two lines say "before")
            let mut line = |n: usize| {
                if debug {
                    said.push_str(&format!("Prune {what} before n = {n}\n"));
                }
            };
            line(list.len());
            list.retain(|p| !out(p));
            line(list.len());
        };
        let t = self.angle_deg_thresh;
        prune(self.prune_by_angle, "Angle", &|p| {
            let a = p.angle;
            (a < 90.0 && a > t) || (a > 90.0 && 180.0 - a > t)
        });
        let t = self.dist_mm_thresh;
        prune(self.prune_by_dist, "Dist", &|p| p.dist < t);
        self.list = list;
        self.said = said;
        Ok(())
    }

    fn template(&self, g: &mut Globals, io: &mut Io, surf: &Mris) -> Result<Mri, Fatal> {
        mri_alloc_from_vol_geom(g, io.out, io.err, &surf.vg, MRI_UCHAR, 1, true)
    }

    fn point_set(&self, mut of: impl FnMut(&Pulled) -> ([f64; 3], f64)) -> PointSet {
        let mut ps = PointSet {
            vox2ras: b"tkreg".to_vec(),
            ..PointSet::default()
        };
        for (n, p) in self.list.iter().enumerate() {
            let (x, value) = of(p);
            let mut q = Point::new(x[0], x[1], x[2], value);
            (q.index, q.count) = (n as i32 + 1, p.points);
            ps.add(q);
        }
        ps
    }

    /// `ConvertToPointSet()`: the targets, each with its vertex as the value.
    #[must_use]
    pub fn targets(&self) -> PointSet {
        self.point_set(|p| (p.target, f64::from(p.vno)))
    }

    /// `VerticesToPointSet()`: the vertices where they are now, each with its distance to the
    /// target at the last mapping.
    #[must_use]
    pub fn vertices(&self, surf: &Mris) -> PointSet {
        self.point_set(|p| {
            let v = surf.vertex(p.vno as usize);
            ([v.x, v.y, v.z].map(f64::from), p.dist)
        })
    }

    /// FS-1872: whether an output can be made that needs the surface (known to FreeSurfer's class
    /// only with a weight above 0, `mapped`) or, for the tracks, the volume (made only for points
    /// that are not `tkreg`): FreeSurfer crashes without them; by default the output is made of
    /// what there is.
    pub fn crash(&self, g: &mut Globals, volume: bool) -> Result<(), Fatal> {
        if self.mapped && (!volume || self.mri.is_some()) {
            return Ok(());
        }
        g.notices.add(
            &FS_1872,
            "--tps: --tps-vector with points in the surface's own coordinates (tkreg), a weight below 0, or --tps-mask, --tps-vector or --tps-patch with a weight of 0: FreeSurfer reads through a null pointer and crashes (status 139)",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        Ok(())
    }

    /// `MakeMask()`: 1 at the vertices pulled.
    pub fn mask(&self, g: &mut Globals, io: &mut Io, surf: &Mris) -> Result<Mri, Fatal> {
        self.crash(g, false)?;
        let mut m = mri_alloc(g, io.out, io.err, surf.nvertices, 1, 1, MRI_UCHAR)?;
        for p in &self.list {
            mri_set_vox_val(g, io.err, &mut m, p.vno, 0, 0, 0, 1.0, 0)?;
        }
        Ok(m)
    }

    /// `ConvertToTrack(nsteps)` and `DTKwriteTrackSet`: a TrackVis file with a track of `nsteps`
    /// points from each vertex pulled to its target; whether it could be written (`ERROR: cannot
    /// open <file>`). FS-2196: FreeSurfer's places are scanner millimetres where such a file holds voxels, its
    /// header has no matrix, version or size (`reproduce`); by default a file of version 2: the matrix of the
    /// surface's volume, its axes' letters and the places `(voxel + 0.5) size` in that volume.
    pub fn write_tracks(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        dir: Option<&Path>,
        surf: &Mris,
        name: &str,
        nsteps: i32,
    ) -> Result<bool, Fatal> {
        self.crash(g, true)?;
        if self.mri.is_none() {
            self.mri = Some(self.template(g, io, surf)?);
        }
        let mri = self.mri.as_ref().expect("made");
        g.notices.add(
            &FS_2196,
            format!("mris_place_surface --tps-vector {name}: a TrackVis file with the volume's matrix and places in its voxels (FreeSurfer writes scanner millimetres and no matrix)"),
        );
        let size = [mri.xsize, mri.ysize, mri.zsize];
        // `DTK_HDR`, 1,000 bytes
        let mut b = vec![0u8; 1000];
        b[..5].copy_from_slice(b"TRACK");
        for (k, n) in [mri.width, mri.height, mri.depth].into_iter().enumerate() {
            b[6 + 2 * k..8 + 2 * k].copy_from_slice(&(n as i16).to_le_bytes());
            b[12 + 4 * k..16 + 4 * k].copy_from_slice(&size[k].to_le_bytes());
        }
        b[36..38].copy_from_slice(&1i16.to_le_bytes());
        b[38..47].copy_from_slice(b"intensity");
        b[948..951].copy_from_slice(b"LAS");
        b[988..992].copy_from_slice(&(self.list.len() as i32).to_le_bytes());
        let centre = [mri.c_r, mri.c_a, mri.c_s].map(f64::from);
        let half = [mri.width, mri.height, mri.depth].map(|n| f64::from(n) / 2.0);
        let own = !g.notices.reproduce();
        if own {
            let axes = [
                [mri.x_r, mri.x_a, mri.x_s],
                [mri.y_r, mri.y_a, mri.y_s],
                [mri.z_r, mri.z_a, mri.z_s],
            ];
            for (row, &c) in centre.iter().enumerate() {
                let mut at = c;
                for (col, axis) in axes.iter().enumerate() {
                    let m = f64::from(axis[row]) * f64::from(size[col]);
                    at -= m * half[col];
                    let k = 440 + 4 * (4 * row + col);
                    b[k..k + 4].copy_from_slice(&(m as f32).to_le_bytes());
                }
                let k = 440 + 4 * (4 * row + 3);
                b[k..k + 4].copy_from_slice(&(at as f32).to_le_bytes());
            }
            b[500..504].copy_from_slice(&1f32.to_le_bytes());
            b[948..951].copy_from_slice(&dircos_to_orientation_string(&mri.vg).1);
            b[992..996].copy_from_slice(&2i32.to_le_bytes());
            b[996..1000].copy_from_slice(&1000i32.to_le_bytes());
        }
        for p in &self.list {
            b.extend(nsteps.to_le_bytes());
            let v = surf.vertex(p.vno as usize);
            let x = [v.x, v.y, v.z].map(f64::from);
            for step in 0..nsteps {
                let at: [f64; 3] = std::array::from_fn(|k| {
                    let d = p.target[k] - x[k];
                    x[k] + d * f64::from(step) / f64::from(nsteps - 1)
                });
                // the voxel of a place in the surface's own coordinates (the volume's middle their origin; columns
                // to the left, rows down, slices forward)
                let voxel = [
                    half[0] - at[0] / f64::from(size[0]),
                    half[1] - at[2] / f64::from(size[1]),
                    half[2] + at[1] / f64::from(size[2]),
                ];
                for k in 0..3 {
                    let c = if own {
                        voxel[k]
                    } else {
                        f64::from((at[k] + centre[k]) as f32)
                    };
                    // `(c + 0.5) size`
                    b.extend((((c + 0.5) * f64::from(size[k])) as f32).to_le_bytes());
                }
                b.extend(0f32.to_le_bytes());
            }
        }
        let ok = std::fs::write(resolve(dir, name), &b).is_ok();
        if !ok {
            let _ = writeln!(io.out, "ERROR: cannot open {name}");
        }
        Ok(ok)
    }

    /// `WriteAsPatch(name, ndil)`: the vertices pulled and those fewer than `ndil` links from them,
    /// as a patch; whether it could be written.
    pub fn write_as_patch(
        &self,
        g: &mut Globals,
        io: &mut Io,
        dir: Option<&Path>,
        surf: &mut Mris,
        name: &str,
        ndil: i32,
    ) -> Result<bool, Fatal> {
        self.crash(g, false)?;
        let n = usize::try_from(surf.nvertices).unwrap_or(0);
        let before: Vec<_> = (0..n).map(|v| surf.vertex(v).ripflag).collect();
        for v in 0..n {
            surf.vertex_mut(v).ripflag = 1;
        }
        for p in &self.list {
            surf.vertex_mut(p.vno as usize).ripflag = 0;
            if ndil == 0 {
                continue;
            }
            let hops = set_surf_hop_list(g, io, p.vno, surf, ndil)?;
            for &v in hops.iter().flat_map(|h| h.vtxlist.iter().flatten()) {
                surf.vertex_mut(v as usize).ripflag = 0;
            }
        }
        let err = write_patch(g, io, dir, surf, name);
        for (v, r) in before.into_iter().enumerate() {
            surf.vertex_mut(v).ripflag = r;
        }
        Ok(err == 0)
    }

    /// `~SurfacePointSet()`'s lines, at the process's end.
    pub fn farewell(out: &mut dyn Write) {
        let _ = out.write_all(b"SurfacePointSet::Destructor\nSurfacePointSet::Destructor done\n");
    }
}

/// The holes among the vertices pulled: every group of vertices they cut off from the largest rest
/// of the surface is pulled too, each vertex to the target nearest to it.
fn fill(
    g: &mut Globals,
    io: &mut Io,
    surf: &mut Mris,
    list: &mut Vec<Pulled>,
    mut said: Option<&mut String>,
) -> Result<(), Fatal> {
    let n = usize::try_from(surf.nvertices).unwrap_or(0);
    let before: Vec<f32> = (0..n).map(|v| surf.vertex(v).val).collect();
    for v in 0..n {
        surf.vertex_mut(v).val = 1.0;
    }
    for p in list.iter() {
        surf.vertex_mut(p.vno as usize).val = 0.0;
    }
    let (_, clusters) = map_surf_clusters(g, io, surf, 0.5, -1.0, 0, 0.0, None, None)?;
    if let Some(s) = said.as_mut() {
        s.push_str(&format!("NClusters = {clusters}\n"));
    }
    if clusters > 1 {
        for vno in 0..n {
            let v = surf.vertex(vno);
            if v.undefval <= 1 {
                continue;
            }
            let (mut dmin, mut nmin) = (10e10f64, 0);
            for (k, p) in list.iter().enumerate() {
                let sq = |a: f32, b: f64| {
                    let x = (f64::from(a) - b) as f32;
                    x * x
                };
                let d = sq(v.x, p.target[0]) + sq(v.y, p.target[1]) + sq(v.z, p.target[2]);
                if f64::from(d) < dmin {
                    (dmin, nmin) = (f64::from(d), k);
                }
            }
            if let Some(s) = said.as_mut() {
                s.push_str(&format!(
                    "H {vno:6} {:3} {nmin:3}  [{}]\n",
                    v.undefval,
                    list[nmin].target.map(|x| fmt_f(x, 5, 2)).join(",")
                ));
            }
            list.push(Pulled {
                vno: vno as i32,
                points: 1,
                ..list[nmin]
            });
        }
    }
    for (v, x) in before.into_iter().enumerate() {
        surf.vertex_mut(v).val = x;
    }
    Ok(())
}
