// SPDX-License-Identifier: Apache-2.0
//! `--tps`: points the surface shall pass through (`specs/freesurfer-mris-place-surface.md` §11, `specs/mris_place_surface.md` §10.3).
//! Before every pull and every sum of the errors each point is given to the vertex nearest to it now, those vertices' neighbours take
//! part, and the holes between them when asked.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1870, FS_1871, FS_1872, FS_1873, FS_2196, FS_2256};
use larmorx_core::json::{Dialect, Error, Value, parse};
use larmorx_core::math;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::labels::pointset::{Point, PointSet};
use larmorx_fs_core::mri::{VolGeom, types};
use larmorx_fs_core::volume::geometry::SurfacePoint;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::nearest::Nearest;
use larmorx_fs_surf::shape::{Four, Shape};

use super::options::PointFiles;
use super::{ABORTED, SEGMENTATION_FAULT, refuse, say, text};

/// The points of a file and how they pull.
#[derive(Clone, Debug)]
pub(crate) struct Wanted {
    pub weight: f64,
    /// How many rings around a vertex take part, itself the first.
    hops: i32,
    /// The holes between them take part.
    fill: bool,
    /// Left out: a way farther off the normal, degrees; one shorter, mm.
    most_angle: Option<f64>,
    least_distance: Option<f64>,
    points: Vec<[f64; 3]>,
    /// In the surface's own coordinates, not the scanner's.
    own: bool,
    /// What is wrong with the file, which FreeSurfer sees only when it uses it.
    broken: Option<Error>,
}

/// FreeSurfer's copy of the JSON library: its wording.
struct Words;

impl Dialect for Words {
    fn operator_index_message(&self, numeric: bool, type_name: &str) -> String {
        let what = if numeric { "numeric" } else { "string" };
        format!("cannot use operator[] with a {what} argument with {type_name}")
    }
}

fn number(w: &[u8], usual: f64) -> f64 {
    sscanf_f64(w).unwrap_or(usual)
}

/// The points and whether they are in the surface's own coordinates.
fn read_points(j: &mut Value) -> Result<(Vec<[f64; 3]>, bool), Error> {
    let own = j.index_key(b"vox2ras", &Words)?.get_string()? == b"tkreg";
    let mut points = Vec::new();
    for p in j.index_key(b"points", &Words)?.iter() {
        let mut c = p.clone().index_key(b"coordinates", &Words)?.clone();
        let mut one = |k: &[u8]| c.index_key(k, &Words)?.get_f64();
        points.push([one(b"x")?, one(b"y")?, one(b"z")?]);
    }
    Ok((points, own))
}

/// The end of a program whose JSON library threw what nobody caught (FS-1870).
fn thrown(p: &mut Process, e: &Error) -> Stop {
    let head = format!(
        "terminate called after throwing an instance of 'nlohmann::detail::{}'\n  what():  ",
        e.kind
    );
    p.put_err(&[head.as_bytes(), &e.message, b"\n"].concat());
    Stop::Exit(ABORTED)
}

impl Wanted {
    /// The eight words after `--tps`.
    pub fn read(p: &mut Process, w: &[Vec<u8>]) -> Result<Wanted, Stop> {
        let name = &w[1];
        say(p, &[b"loading point set ", name]);
        let Ok(content) = std::fs::read(path_of(name)) else {
            say(
                p,
                &[b"ERROR: ", name, b" does not exist or is not readable"],
            );
            return Err(Stop::Exit(1));
        };
        let whole = |w: &[u8], usual: i32| sscanf_i32(w).unwrap_or(usual);
        let refused = |p: &mut Process, e: &Error| {
            p.note(&FS_1870, "refused");
            let why = String::from_utf8_lossy(&e.message).into_owned();
            let name = String::from_utf8_lossy(name).into_owned();
            Err(refuse(p, &format!("{name} is not a point set: {why}")))
        };
        let mut j = match parse(&content, false) {
            Ok((j, _)) => j,
            Err(e) if p.mode().reproduce() => {
                p.note(&FS_1870, "FreeSurfer's abort");
                return Err(thrown(p, &e));
            }
            Err(e) => return refused(p, &e),
        };
        let count = match j.index_key(b"points", &Words) {
            Ok(points) => points.size(),
            Err(e) if p.mode().reproduce() => return Err(thrown(p, &e)),
            Err(e) => return refused(p, &e),
        };
        if count == 0 {
            p.put_err(b"error: could not read point set\n");
            return Err(Stop::Exit(1));
        }
        let (mut points, mut own, mut broken) = (Vec::new(), false, None);
        match read_points(&mut j) {
            Ok(read) => (points, own) = read,
            Err(e) if p.mode().reproduce() => broken = Some(e),
            Err(e) => return refused(p, &e),
        }
        let (weight, hops) = (f64::from(number(&w[0], 0.0) as f32), whole(&w[2], 2));
        let (fill, angle, distance) = (whole(&w[3], 1), whole(&w[4], 1), whole(&w[6], 1));
        let (degrees, far) = (number(&w[5], 60.0), number(&w[7], 1.0));
        p.put_out(
            format!(
                "TargetPointSet w={}, npoints={count}, nhops={hops}, fill={fill} angle={angle} angleth={} dist={distance} distth={}\n",
                text("%g", weight),
                text("%f", degrees),
                text("%f", far)
            )
            .as_bytes(),
        );
        if !p.mode().reproduce() {
            if weight < 0.0 {
                p.note(&FS_1872, "refused");
                return Err(refuse(p, "--tps needs a weight of 0 or more"));
            }
            if hops < 1 {
                p.note(&FS_2256, "the vertices nearest to a point alone");
            }
        }
        Ok(Wanted {
            weight,
            hops,
            fill: fill != 0,
            most_angle: (angle != 0).then_some(degrees),
            least_distance: (distance != 0).then_some(far),
            points,
            own,
            broken,
        })
    }
}

/// A vertex drawn to a place, and by how many points or neighbours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub vertex: u32,
    pub to: [f64; 3],
    count: u32,
    /// How far it was when it was given the place, mm.
    far: f64,
}

/// How a vertex and its place are shown in a set of points: where, a value, a count.
type Shown<'a> = &'a dyn Fn(&Drawn) -> ([f64; 3], f64, u32);

/// The points of a placement.
pub(crate) struct Points {
    wanted: Wanted,
    /// The places in the surface's own coordinates.
    at: Vec<[f32; 3]>,
    /// Every vertex a point ever went to, in the order they first came (FS-1871).
    ever: Vec<u32>,
    pub last: Vec<Drawn>,
    exact: bool,
    told: bool,
    other_first: bool,
}

/// The way from a vertex to a place and its length.
fn way(from: &Four, to: &[f64; 3]) -> ([f64; 3], f64) {
    let d: [f64; 3] = std::array::from_fn(|k| to[k] - f64::from(from[k]));
    (d, ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt())
}

impl Points {
    pub fn new(
        p: &mut Process,
        wanted: Wanted,
        surface: &VolGeom,
        told: bool,
    ) -> Result<Points, Stop> {
        let mut at = Vec::with_capacity(wanted.points.len());
        let mut g = surface.clone();
        for q in &wanted.points {
            let mut q = q.map(|c| f64::from(c as f32));
            if !wanted.own {
                q = p
                    .surface_point(&mut g, SurfacePoint::RasToSurface, q[0], q[1], q[2])?
                    .1;
            }
            at.push(q.map(|c| c as f32));
        }
        Ok(Points {
            wanted,
            at,
            ever: Vec::new(),
            last: Vec::new(),
            exact: p.mode().reproduce(),
            told,
            other_first: false,
        })
    }

    pub fn weight(&self) -> f32 {
        self.wanted.weight as f32
    }

    /// Whether the points pull at all.
    pub fn is_on(&self) -> bool {
        self.wanted.weight != 0.0
    }

    /// Gives every point to a vertex, and its place to the vertices around that one.
    pub fn map(&mut self, p: &mut Process, s: &Shape) -> Result<(), Stop> {
        if self.exact {
            if let Some(e) = &self.wanted.broken {
                p.note(&FS_1870, "FreeSurfer's abort");
                return Err(thrown(p, e));
            }
            if self.wanted.weight < 0.0 || self.wanted.hops < 1 {
                let of = if self.wanted.weight < 0.0 {
                    &FS_1872
                } else {
                    &FS_2256
                };
                p.note(of, "FreeSurfer's crash");
                return Err(Stop::Exit(SEGMENTATION_FAULT));
            }
        }
        let n = s.vertices();
        const NONE: u32 = u32::MAX;
        // the place of every vertex in the list
        let mut place = vec![NONE; n];
        let mut list: Vec<Drawn> = Vec::new();
        let widest = widest(s);
        let near = Nearest::new(&s.at, |v| !s.is_ripped(v));
        for q in &self.at {
            let found = near
                .find(&s.at, *q, widest, |_| true)
                .map(|(v, _)| v)
                .or_else(|| nearest_of_all(s, q));
            let Some(v) = found else {
                let how = if self.exact {
                    "FreeSurfer's abort"
                } else {
                    "refused"
                };
                p.note(&FS_1873, how);
                return Err(if self.exact {
                    Stop::Exit(ABORTED)
                } else {
                    refuse(p, "a point of --tps has no vertex near it that can move")
                });
            };
            if !self.ever.contains(&v) {
                self.ever.push(v);
            }
            add(&mut list, &mut place, v, q.map(f64::from));
        }
        mean(&mut list);
        let first = list.len();
        // the rings around each, by FreeSurfer's rule around the vertex that was the nearest at its first look (FS-1871)
        let mut met = vec![NONE; n];
        let mut ring: Vec<u32> = Vec::new();
        for k in 0..first {
            let from = if self.exact {
                self.ever[k]
            } else {
                list[k].vertex
            };
            self.other_first |= self.ever[k] != list[k].vertex;
            let to = list[k].to;
            ring.clear();
            ring.push(from);
            met[from as usize] = k as u32;
            let mut begun = 0;
            for hop in 0..self.wanted.hops {
                let end = ring.len();
                if hop > 0 {
                    for i in begun..end {
                        for &w in s.rings.within(ring[i] as usize, 1) {
                            if met[w as usize] != k as u32 {
                                met[w as usize] = k as u32;
                                ring.push(w);
                            }
                        }
                    }
                    begun = end;
                }
                for &w in &ring[begun..] {
                    if (place[w as usize] as usize) >= first {
                        add(&mut list, &mut place, w, to);
                    }
                }
            }
        }
        mean(&mut list[first..]);
        if self.wanted.fill {
            fill_holes(s, &mut list, &place);
        }
        if let Some(most) = self.wanted.most_angle {
            list.retain(|d| {
                let (e, long) = way(&s.at[d.vertex as usize], &d.to);
                let n = &s.normal[d.vertex as usize];
                let c = ((e[0] * f64::from(n[0]) + e[1] * f64::from(n[1]))
                    + e[2] * f64::from(n[2]))
                    / long;
                let c = c.clamp(-1.0, 1.0);
                let angle = math::acos(c) * 180.0 / std::f64::consts::PI;
                !((angle < 90.0 && angle > most) || (angle > 90.0 && 180.0 - angle > most))
            });
        }
        if let Some(least) = &self.wanted.least_distance {
            list.retain(|d| {
                let (_, long) = way(&s.at[d.vertex as usize], &d.to);
                // (a way of no number stays)
                long.partial_cmp(least) != Some(std::cmp::Ordering::Less)
            });
        }
        for d in &mut list {
            d.far = way(&s.at[d.vertex as usize], &d.to).1;
        }
        if self.told {
            p.put_out(
                format!(
                    "TargetPointSet: {} points nearest to {first} vertices, {} vertices pulled\n",
                    self.at.len(),
                    list.len()
                )
                .as_bytes(),
            );
        }
        self.last = list;
        Ok(())
    }

    /// Adds the points' pull of the free vertices, or of the still ones (`still`): these do not move, but nothing ever clears their pull, so
    /// the points' adds up from step to step and with it the box that decides in which order the others move (observed).
    pub fn pull(&self, s: &Shape, still: bool, pulls: &mut [Four]) {
        for d in &self.last {
            let v = d.vertex as usize;
            if s.is_ripped(v) != still {
                continue;
            }
            let (e, long) = way(&s.at[v], &d.to);
            for k in 0..3 {
                pulls[v][k] = (f64::from(pulls[v][k]) + (self.wanted.weight * e[k]) / long) as f32;
            }
        }
    }

    /// What the vertices' distances add to the errors.
    pub fn missed(&self, s: &Shape) -> f64 {
        let mut sum = 0.0;
        for d in &self.last {
            let long = way(&s.at[d.vertex as usize], &d.to).1;
            sum += long * long;
        }
        self.wanted.weight * sum
    }

    /// The notices, and the files asked for of the last mapping; whether one could not be written.
    pub fn write(
        &self,
        p: &mut Process,
        s: &Shape,
        surface: &VolGeom,
        files: &PointFiles,
    ) -> Result<bool, Stop> {
        if self.other_first {
            let how = if self.exact {
                "around the first ones all the same"
            } else {
                "around the vertices nearest now"
            };
            p.note(&FS_1871, how);
        }
        let mut good = true;
        let set = |point: Shown| PointSet {
            points: (self.last.iter().zip(1..))
                .map(|(d, i)| {
                    let (at, value, count) = point(d);
                    Point {
                        index: i,
                        count: count as i32,
                        ..Point::new(at[0], at[1], at[2], value)
                    }
                })
                .collect(),
            vox2ras: b"tkreg".to_vec(),
            ..PointSet::default()
        };
        let mut save =
            |name: &[u8], bytes: &[u8]| good &= std::fs::write(path_of(name), bytes).is_ok();
        if let Some(name) = &files.targets {
            save(name, &set(&|d| (d.to, d.vertex.into(), d.count)).json());
        }
        if let Some(name) = &files.vertices {
            let one = |d: &Drawn| {
                let at = &s.at[d.vertex as usize];
                ([at[0], at[1], at[2]].map(f64::from), d.far, d.count)
            };
            save(name, &set(&one).json());
        }
        let wants = [&files.mask, &files.ways, &files.patch];
        let crashes = (!self.is_on() && wants.iter().any(|w| w.is_some()))
            || (self.wanted.own && files.ways.is_some());
        if crashes {
            p.note(
                &FS_1872,
                if self.exact {
                    "FreeSurfer's crash"
                } else {
                    "written"
                },
            );
        }
        if crashes && self.exact && !self.is_on() {
            return Err(Stop::Exit(SEGMENTATION_FAULT));
        }
        if let Some(name) = &files.mask {
            let mut m = p.mri_alloc(s.vertices() as i32, 1, 1, types::UCHAR, 1, true)?;
            let mut held = vec![0u8; s.vertices()];
            for d in &self.last {
                held[d.vertex as usize] = 1;
            }
            m.voxels = Some(held);
            good &= crate::volumes::write(p, &mut m, name, 0)? == 0;
        }
        if let Some(name) = &files.ways {
            if crashes && self.exact {
                return Err(Stop::Exit(SEGMENTATION_FAULT));
            }
            let how = if self.exact {
                "FreeSurfer's file"
            } else {
                "a file every reader places alike"
            };
            p.note(&FS_2196, how);
            let ways = self.ways(p, s, surface)?;
            good &= std::fs::write(path_of(name), ways).is_ok();
        }
        if let Some(name) = &files.patch {
            good &= std::fs::write(path_of(name), self.patch(s)).is_ok();
        }
        Ok(!good)
    }

    /// A TrackVis file: a line of ten points from each vertex to its place.
    fn ways(&self, p: &mut Process, s: &Shape, g: &VolGeom) -> Result<Vec<u8>, Stop> {
        const HEADER: usize = 1000;
        const PLACES: i32 = 10;
        let mut b = vec![0u8; HEADER];
        b[..5].copy_from_slice(b"TRACK");
        let sizes = [g.xsize, g.ysize, g.zsize];
        for (k, n) in [g.width, g.height, g.depth].into_iter().enumerate() {
            b[6 + 2 * k..8 + 2 * k].copy_from_slice(&(n as i16).to_le_bytes());
            b[12 + 4 * k..16 + 4 * k].copy_from_slice(&sizes[k].to_le_bytes());
        }
        b[36..38].copy_from_slice(&1i16.to_le_bytes());
        b[38..47].copy_from_slice(b"intensity");
        b[988..992].copy_from_slice(&(self.last.len() as i32).to_le_bytes());
        if self.exact {
            // (no matrix; the version and the header's size stay 0, as FreeSurfer leaves them)
            b[948..951].copy_from_slice(b"LAS");
        } else {
            let to_scanner = p.vox2ras_scanner(g, 0, true)?;
            for r in 0..4 {
                for c in 0..4 {
                    let at = 440 + 4 * (4 * r + c);
                    let v = to_scanner.at(r as i32 + 1, c as i32 + 1);
                    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
            // (a surface's geometry says "valid", not that its directions are good)
            let good = VolGeom {
                ras_good_flag: 1,
                ..g.clone()
            };
            p.dircos_to_orientation_string(&good, &mut b[948..952]);
            b[992..996].copy_from_slice(&2i32.to_le_bytes());
            b[996..].copy_from_slice(&(HEADER as i32).to_le_bytes());
        }
        let centre = g.c;
        // a place of the surface in its volume's voxels: the columns run to the left, the rows down, the slices forward
        let half = [g.width, g.height, g.depth].map(|n| f64::from(n) / 2.0);
        let voxel = |x: &[f64; 3]| {
            let [i, j, k] = sizes.map(f64::from);
            [half[0] - x[0] / i, half[1] - x[2] / j, half[2] + x[1] / k]
        };
        for d in &self.last {
            b.extend_from_slice(&PLACES.to_le_bytes());
            let from = &s.at[d.vertex as usize];
            for i in 0..PLACES {
                let x: [f64; 3] = std::array::from_fn(|k| {
                    let a = f64::from(from[k]);
                    a + f64::from(i) * (d.to[k] - a) / f64::from(PLACES - 1)
                });
                let q = if self.exact {
                    // (the places as voxels' numbers although they are millimetres: FreeSurfer's, to the last digit)
                    [0, 1, 2].map(|k| f64::from((x[k] + f64::from(centre[k])) as f32))
                } else {
                    voxel(&x)
                };
                for k in 0..3 {
                    let q = (q[k] + 0.5) * f64::from(sizes[k]);
                    b.extend_from_slice(&(q as f32).to_le_bytes());
                }
                b.extend_from_slice(&0f32.to_le_bytes());
            }
        }
        Ok(b)
    }

    /// The vertices pulled and those fewer than three links away, as a patch of the surface.
    fn patch(&self, s: &Shape) -> Vec<u8> {
        let mut inside = vec![false; s.vertices()];
        let mut ring: Vec<u32> = self.last.iter().map(|d| d.vertex).collect();
        for &v in &ring {
            inside[v as usize] = true;
        }
        for _ in 0..2 {
            let mut next = Vec::new();
            for &v in &ring {
                for &w in s.rings.within(v as usize, 1) {
                    if !std::mem::replace(&mut inside[w as usize], true) {
                        next.push(w);
                    }
                }
            }
            ring = next;
        }
        let held: Vec<usize> = (0..inside.len()).filter(|&v| inside[v]).collect();
        let mut b = Vec::with_capacity(8 + 16 * held.len());
        b.extend_from_slice(&(-1i32).to_be_bytes());
        b.extend_from_slice(&(held.len() as i32).to_be_bytes());
        for v in held {
            b.extend_from_slice(&(v as i32 + 1).to_be_bytes());
            for c in &s.at[v][..3] {
                b.extend_from_slice(&c.to_be_bytes());
            }
        }
        b
    }
}

/// Gives a vertex one more place: a new one at the list's end.
fn add(list: &mut Vec<Drawn>, place: &mut [u32], v: u32, to: [f64; 3]) {
    match place[v as usize] {
        u32::MAX => {
            place[v as usize] = list.len() as u32;
            list.push(Drawn {
                vertex: v,
                to,
                count: 1,
                far: 0.0,
            });
        }
        i => {
            let d = &mut list[i as usize];
            for (sum, c) in d.to.iter_mut().zip(to) {
                *sum += c;
            }
            d.count += 1;
        }
    }
}

/// The mean of the places a vertex was given.
fn mean(list: &mut [Drawn]) {
    for d in list.iter_mut().filter(|d| d.count > 1) {
        d.to = d.to.map(|c| c / f64::from(d.count));
    }
}

/// The largest distance between neighbours.
fn widest(s: &Shape) -> f32 {
    let mut most = -1f32;
    for v in (0..s.vertices()).filter(|&v| !s.is_ripped(v)) {
        let p = &s.at[v];
        for &w in s.rings.within(v, 1) {
            let q = &s.at[w as usize];
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            most = most.max(((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt());
        }
    }
    most
}

/// The free vertex nearest to a point, however far, but within 10 m.
fn nearest_of_all(s: &Shape, q: &[f32; 3]) -> Option<u32> {
    let mut best = (10_000f32, None);
    for (v, p) in s.at.iter().enumerate().filter(|(v, _)| !s.is_ripped(*v)) {
        let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let long = ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
        if long < best.0 {
            best = (long, Some(v as u32));
        }
    }
    best.1
}

/// The vertices of the holes between those in the list, each with the place nearest to it.
fn fill_holes(s: &Shape, list: &mut Vec<Drawn>, place: &[u32]) {
    let n = s.vertices();
    let mut group = vec![u32::MAX; n];
    let mut sizes: Vec<f64> = Vec::new();
    let area = |v: usize| {
        let mut sum = 0f32;
        for c in s.mesh.corners().of(v) {
            let [a, b, c] = s.mesh.faces()[c.face()].map(|w| &s.at[w as usize]);
            let (a, b) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                b[2] * a[1] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            sum += (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt() * 0.5;
        }
        sum / 3.0
    };
    let mut next: Vec<u32> = Vec::new();
    for v in 0..n {
        if place[v] != u32::MAX || group[v] != u32::MAX {
            continue;
        }
        let g = sizes.len() as u32;
        let mut size = 0f64;
        group[v] = g;
        next.push(v as u32);
        while let Some(v) = next.pop() {
            size += f64::from(area(v as usize));
            for &w in s.rings.within(v as usize, 1) {
                let w = w as usize;
                if place[w] == u32::MAX && group[w] == u32::MAX {
                    group[w] = g;
                    next.push(w as u32);
                }
            }
        }
        sizes.push(size);
    }
    let mut largest = 0;
    for (g, size) in sizes.iter().enumerate() {
        if *size > sizes[largest] {
            largest = g;
        }
    }
    for v in (0..n).filter(|&v| group[v] != u32::MAX && group[v] != largest as u32) {
        let mut best: Option<(f32, usize)> = None;
        for (i, d) in list.iter().enumerate() {
            let e: [f32; 3] = std::array::from_fn(|k| {
                let e = f64::from(s.at[v][k]) - d.to[k];
                (e * e) as f32
            });
            let far = (e[0] + e[1]) + e[2];
            if best.is_none_or(|(least, _)| far < least) {
                best = Some((far, i));
            }
        }
        if let Some((_, i)) = best {
            let to = list[i].to;
            list.push(Drawn {
                vertex: v as u32,
                to,
                count: 1,
                far: 0.0,
            });
        }
    }
}
