// SPDX-License-Identifier: Apache-2.0
//! The maps of finished surfaces (`specs/mris_place_surface.md` §2): the curvature, the vertices' areas, the thickness of the cortex.

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1554, FS_2250};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_surf::{Surface, read, values};

use super::buckets::Buckets;
use super::{needed, positions_of, refuse};

/// A surface and its shape, or the program's end after the reader's message.
fn open(p: &mut Process, name: &[u8], threads: usize) -> Result<(Surface, Shape), Stop> {
    let Some(surface) = read::mris_read(p, name, true)? else {
        return Err(Stop::Exit(1));
    };
    let shape = Shape::measured(p, &surface, threads)?;
    Ok((surface, shape))
}

/// A number FreeSurfer uses unset, 0, when it does not read (FS-1554).
fn number<T: Default>(
    p: &mut Process,
    word: &[u8],
    read: fn(&[u8]) -> Option<T>,
) -> Result<T, Stop> {
    match read(word) {
        Some(v) => Ok(v),
        None if p.mode().reproduce() => {
            p.note(&FS_1554, "0");
            Ok(T::default())
        }
        None => {
            p.note(&FS_1554, "refused");
            let word = String::from_utf8_lossy(word).into_owned();
            Err(refuse(p, &format!("{word} is not a number")))
        }
    }
}

/// The map in its file, and the program's end.
fn save(p: &mut Process, surface: &Surface, map: &[f32], name: &[u8]) -> Result<i32, Stop> {
    let status = values::write_values(p, surface, map, name)?;
    Ok(i32::from(status != 0))
}

fn usage(p: &mut Process, text: &str) -> Result<i32, Stop> {
    p.put_out(format!("ERROR: usage {text}\n").as_bytes());
    Ok(1)
}

/// `--area-map <surface> <out>`.
pub(crate) fn area(p: &mut Process, args: &[Vec<u8>], threads: usize) -> Result<i32, Stop> {
    let [surface, out, ..] = args else {
        return usage(p, "--area surf out");
    };
    let (surface, shape) = open(p, surface, threads)?;
    let status = save(p, &surface, &shape.area, out)?;
    // (FreeSurfer ends well whatever the writer says)
    if status != 0 && p.mode().reproduce() {
        p.note(&FS_2250, "status 0");
        return Ok(0);
    }
    if status != 0 {
        p.note(&FS_2250, "status 1");
    }
    Ok(status)
}

/// `--curv-map <surface> <nbrs> <averages> <out>`: the mean curvature, averaged over the first neighbours.
pub(crate) fn curvature(p: &mut Process, args: &[Vec<u8>], threads: usize) -> Result<i32, Stop> {
    let [name, hops, averages, out, ..] = args else {
        return usage(p, "--curv-map surf nbrs(2) curvature_avgs(10) out");
    };
    let hops = sscanf_i32(hops).unwrap_or(2);
    let averages = number(p, averages, sscanf_i32)?;
    let (surface, mut shape) = open(p, name, threads)?;
    let told = String::from_utf8_lossy(name).into_owned();
    p.put_out(format!("insurf  {told}, nbrs {hops}, curvature_avgs {averages}\n").as_bytes());
    if hops > 1 {
        shape.set_hops(p, hops)?;
    }
    shape.measure(p)?;
    let mut map = mean_curvature(p, &shape)?;
    for _ in 0..averages {
        let before = map.clone();
        each(threads, pieces(&mut map, 4096), |(first, to)| {
            for (i, to) in to.iter_mut().enumerate() {
                let near = shape.rings.within(first + i, 1);
                let sum = near
                    .iter()
                    .fold(before[first + i], |s, &w| s + before[w as usize]);
                *to = sum / (near.len() + 1) as f32;
            }
        });
    }
    save(p, &surface, &map, out)
}

/// The mean of the two principal curvatures at each vertex (`specs/freesurfer-surfio.md` §103).
fn mean_curvature(p: &mut Process, s: &Shape) -> Result<Vec<f32>, Stop> {
    let mut map = vec![0f32; s.vertices()];
    // (each piece of the surface with a process of its own, which prints nothing: one that has something to say is done again with ours)
    let mut spoke = vec![false; s.vertices().div_ceil(1024)];
    let mode = p.mode();
    let jobs = pieces(&mut map, 1024).into_iter().zip(&mut spoke);
    each(s.threads, jobs.collect(), |((first, to), spoke)| {
        let mut own = Process::silent(larmorx_fs_core::Environment::default(), mode);
        for (i, to) in to.iter_mut().enumerate() {
            match bent(&mut own, s, first + i) {
                Ok(h) => *to = h,
                Err(_) => *spoke = true,
            }
        }
        *spoke |= !own.take_notices().is_empty();
    });
    for (k, _) in spoke.iter().enumerate().filter(|(_, s)| **s) {
        for (v, to) in map.iter_mut().enumerate().skip(k * 1024).take(1024) {
            *to = bent(p, s, v)?;
        }
    }
    Ok(map)
}

/// The mean curvature at a vertex: a paraboloid through its neighbours in use, over its tangent plane.
fn bent(p: &mut Process, s: &Shape, v: usize) -> Result<f32, Stop> {
    let near = s.rings.within(v, s.rings.used(v));
    let count = near.len();
    if count == 0 {
        return Ok(0.0);
    }
    let [e1, e2] = s.tangent_plane(v);
    let (at, n) = (s.at[v], s.normal[v]);
    // (a neighbour that is refused leaves its numbers in the next one's place, and at the end they count: the matrix has a row for each)
    let mut rows = vec![[0f32; 3]; count];
    let mut heights = vec![0f32; count];
    let (mut low, mut high) = (10_000f32, -10_000f32);
    let mut taken = 0;
    for &w in near {
        let q = s.at[w as usize];
        let y = [q[0] - at[0], q[1] - at[1], q[2] - at[2]];
        let u = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
        let v = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
        rows[taken] = [(u * u) as f32, ((u + u) * v) as f32, (v * v) as f32];
        heights[taken] = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        let square = (v * v + u * u) as f32;
        if square >= f32::EPSILON {
            let k = heights[taken] / square;
            if k > high {
                high = k;
            }
            if k < low {
                low = k;
            }
            taken += 1;
        }
    }
    let mut a = Matrix::zeros(3, 3, MATRIX_REAL);
    for r in 0..3 {
        for c in 0..3 {
            let sum = rows.iter().fold(0f32, |s, row| s + row[r] * row[c]);
            a.set(r as i32 + 1, c as i32 + 1, sum);
        }
    }
    let condition = p.matrix_condition_number(&a);
    let Returned::New(inverse) = p.matrix_svd_inverse(&a, None)? else {
        return Ok(0.0);
    };
    let mut b = Matrix::zeros(3, 1, MATRIX_REAL);
    for r in 0..3 {
        let sum = rows
            .iter()
            .zip(&heights)
            .fold(0f32, |s, (row, h)| s + row[r] * h);
        b.set(r as i32 + 1, 1, sum);
    }
    let Returned::New(fit) = p.matrix_multiply(Some(&inverse), Some(&b), None)? else {
        return Ok(0.0);
    };
    if f64::from(condition) >= 500_000.0 {
        return Ok((high + low) * 0.5);
    }
    let [c1, c2, c3] = [fit.at(1, 1), fit.at(2, 1), fit.at(3, 1)];
    let mut hessian = Matrix::zeros(2, 2, MATRIX_REAL);
    hessian.set(1, 1, c1 + c1);
    hessian.set(1, 2, c2 + c2);
    hessian.set(2, 1, c2 + c2);
    hessian.set(2, 2, c3 + c3);
    let mut k = [0f32; 2];
    match p.matrix_eigen_system(&hessian, None)? {
        (Returned::New(_), Some(values)) if values.len() >= 2 => k = [values[0], values[1]],
        _ => {
            p.matrix_svd_eigen_values(&hessian, &mut k);
        }
    }
    Ok((k[0] + k[1]) * 0.5)
}

/// `--thickness <white> <pial> <rings> <max> <out>`: the mean of the way from a vertex's white place to the nearest pial one and from its
/// pial place to the nearest white one (`specs/freesurfer-surfio.md` §97).
pub(crate) fn thickness(p: &mut Process, args: &[Vec<u8>], threads: usize) -> Result<i32, Stop> {
    let [white, pial, rings, most, out, ..] = args else {
        return usage(
            p,
            "--thickness white pial nbhd_size(20) maxthickness(5) out",
        );
    };
    let rings = number(p, rings, sscanf_i32)?;
    let most = number(p, most, sscanf_f64)? as f32;
    let (surface, mut shape) = open(p, white, threads)?;
    let inner = shape.at.clone();
    let outer = needed(positions_of(p, &surface, pial)?)?;
    shape.place(outer);
    shape.measure(p)?;
    let n = shape.vertices();
    // each vertex's two ways, and how many rings away the nearest vertex is
    let mut found = vec![[(0f32, 0u8); 2]; n];
    let to_outer = Nearest::new(&shape, &shape.at);
    let to_inner = Nearest::new(&shape, &inner);
    let rings = rings.clamp(0, 250) as u8;
    each(threads, pieces(&mut found, 1024), |(first, to)| {
        let mut walk = Walk::new(n);
        for (i, to) in to.iter_mut().enumerate() {
            let v = first + i;
            *to = [
                to_outer.from(v, &inner[v], 1.0, rings, &mut walk),
                to_inner.from(v, &shape.at[v], -1.0, rings, &mut walk),
            ];
        }
    });
    let mut cut = [0usize; 2];
    let mut counts = vec![0usize; usize::from(rings) + 1];
    let mut map = vec![0f32; n];
    for (way, cut) in cut.iter_mut().enumerate() {
        for (v, found) in found.iter().enumerate() {
            if v % 25_000 == 0 {
                p.put_out(format!("{v} of {n} vertices processed\n").as_bytes());
            }
            let (mut far, ring) = found[way];
            counts[usize::from(ring)] += 1;
            if far > most {
                far = most;
                *cut += 1;
            }
            map[v] = if way == 0 {
                far
            } else {
                ((f64::from(far + map[v])) * 0.5) as f32
            };
        }
    }
    p.put_out(
        format!(
            "thickness calculation complete, {}:{} truncations.\n",
            cut[0], cut[1]
        )
        .as_bytes(),
    );
    for (ring, count) in counts.iter().enumerate() {
        p.put_out(format!("{count} vertices at {ring} distance\n").as_bytes());
    }
    save(p, &surface, &map, out)
}

/// The vertices of a surface where they are asked for: FreeSurfer goes through a vertex's twenty rings, some 1,500 vertices, for the
/// nearest; here those nearer than its own are found by where they are, and only the nearest one's way through the mesh is walked.
struct Nearest<'a> {
    s: &'a Shape,
    at: &'a [Four],
    near: Buckets,
}

/// Whether a product of two directions says that they point against each other (one that is no number does not).
fn is_against(d: f32) -> bool {
    d < 0.0
}

/// The cubes' width, mm.
const CUBE: f32 = 2.0;

/// A walk over the rings around a vertex.
struct Walk {
    seen: Vec<u32>,
    turn: u32,
    list: Vec<u32>,
}

impl Walk {
    fn new(n: usize) -> Walk {
        Walk {
            seen: vec![0; n],
            turn: 0,
            list: Vec::new(),
        }
    }

    /// The first of some vertices met around `v`, and its ring, up to `rings`.
    fn first(&mut self, s: &Shape, v: usize, wanted: &[u32], rings: u8) -> Option<(u32, u8)> {
        self.turn += 1;
        self.list.clear();
        self.list.push(v as u32);
        self.seen[v] = self.turn;
        let mut from = 0;
        for ring in 1..=rings {
            let end = self.list.len();
            for i in from..end {
                for &w in s.rings.within(self.list[i] as usize, 1) {
                    if self.seen[w as usize] != self.turn {
                        self.seen[w as usize] = self.turn;
                        if wanted.contains(&w) {
                            return Some((w, ring));
                        }
                        self.list.push(w);
                    }
                }
            }
            if self.list.len() == end {
                return None;
            }
            from = end;
        }
        None
    }
}

impl<'a> Nearest<'a> {
    fn new(s: &'a Shape, at: &'a [Four]) -> Nearest<'a> {
        Nearest {
            s,
            at,
            near: Buckets::new(at, CUBE, |_| true),
        }
    }

    /// How far it is from `p`, a place of vertex `v`, to the nearest vertex within `rings` rings that lies on the side of `v`'s normal (its
    /// way from `p` times `side`) and looks the same way, and that one's ring: 0 for `v` itself.
    fn from(&self, v: usize, p: &Four, side: f32, rings: u8, walk: &mut Walk) -> (f32, u8) {
        let n = self.s.normal[v];
        let dot = |a: [f32; 3], b: &Four| (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2];
        let offset = |w: usize| {
            let q = &self.at[w];
            if side > 0.0 {
                [q[0] - p[0], q[1] - p[1], q[2] - p[2]]
            } else {
                [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
            }
        };
        let own = offset(v);
        let own = (own[2] * own[2] + (own[0] * own[0] + own[1] * own[1])).sqrt();
        // all that are nearer, in no order
        let mut nearer: Vec<(f32, u32)> = Vec::new();
        let cubes = (own / CUBE).ceil() as i32;
        for w in self.near.about(p, cubes) {
            let d = offset(w as usize);
            let far = ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
            let m = self.s.normal[w as usize];
            if far < own
                && !is_against(dot(d, &n))
                && !is_against(dot([m[0], m[1], m[2]], &n))
                && w as usize != v
            {
                nearer.push((far, w));
            }
        }
        // the nearest that can be reached; of several as near the one FreeSurfer meets first
        nearer.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut same = Vec::new();
        for group in nearer.chunk_by(|a, b| a.0 == b.0) {
            same.clear();
            same.extend(group.iter().map(|g| g.1));
            if let Some((_, ring)) = walk.first(self.s, v, &same, rings) {
                return (group[0].0, ring);
            }
        }
        (own, 0)
    }
}
