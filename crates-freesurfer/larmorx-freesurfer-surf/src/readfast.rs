// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISread` of an ordinary binary triangle file, all at once (relay 82 of track D, speed;
//! larmorx's own code). FreeSurfer's reader, whose translation is [`crate::readwrite`], makes the
//! surface's records first and then goes over them about twenty times: the face lists, the
//! neighbours, the distances and the normals (each twice), the areas, the rings of 2 and 3 hops.
//! Every surface program begins with it, recon-all's `mri_label2label` 94 times. Here the
//! positions and the faces stay in two arrays until everything is known about them, and each
//! record is then written once, whole.
//!
//! **The surface is the same, bit for bit** (`tests/read_fast.rs` compares whole structures):
//! each value is made by the operations of [`crate::readwrite`]'s way, in their order. What is not
//! computed is what that way computes twice from the same positions, or computes and drops (the
//! faces' angles, FS-120: of finite positions, so without FS-06's notice).
//!
//! **Only an ordinary surface is read here**: a triangle file that holds what its header says,
//! three different vertices to a face, 1 to 255 faces to a vertex, coordinates the reader accepts
//! (at least one `x` not 0), a normal for every vertex, no diagnostics and none of FreeSurfer's
//! switches for its older ways. Any other gives [`Read::NotHere`] before a message is printed or a
//! notice added, and [`crate::readwrite`] reads it from the start.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::thinlist::ThinList;
use larmorx_core::wide::{self, Kernel};
use larmorx_freesurfer_core::diag::verbose_on;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{fast_approx_atan2f_choice, resolve};

use crate::aaa::{FaceNormCacheEntry, FaceNormDeferredEntry, SurfGlobals};
use crate::cols::Ring;
use crate::coords::{Io, centre};
use crate::formats::MRIS_TRIANGULAR_SURFACE;
use crate::mp::{bounding_box, romp_partials, romp_total, sqrt64_errno, vertex_area_share};
use crate::mris::{Face, Mris, Vertex, VertexTopology};
use crate::rings::{Rows, Search};
use crate::sfile::open;
use crate::surfread::triangle_counts;
use crate::trifile::{TRIANGLE_FILE_MAGIC_NUMBER, read_tags, room};
use crate::{par, readwrite};

/// What [`read`] did.
pub(crate) enum Read {
    /// Nothing: the surface is not one of those read here.
    NotHere,
    /// The surface (`None`: refused, its error printed, as `MRISreadOverAlloc` returns `NULL`)
    /// with its rings of 3 hops found, or not.
    Done(Option<(Box<Mris>, bool)>),
}

/// The faces' numbers a vertex's faces are packed with (the corner in the lowest two bits).
const MAX_FACES: usize = 1 << 29;

/// The file's positions and faces, and the vertices' faces in one array.
struct Columns {
    pos: Vec<[f32; 3]>,
    tri: Vec<[i32; 3]>,
    /// Where each vertex's faces start in `inc` (`n + 1` entries).
    off: Vec<u32>,
    /// `4 face + corner`, each vertex's in the faces' order.
    inc: Vec<u32>,
}

/// What the metric properties give the faces: the area and the unit normal.
pub(crate) struct FaceValues {
    pub(crate) area: Vec<f32>,
    pub(crate) cache: Vec<FaceNormCacheEntry>,
}

/// What the faces give their vertices.
pub(crate) struct VertexValues {
    /// The unit normal and `MRIScomputeNormals`' area (the original area of a new surface).
    pub(crate) normal: Vec<[f32; 4]>,
    /// The metric properties' area.
    pub(crate) area: Vec<f32>,
}

/// `MRISreadOverAlloc(fname, nVFMultiplier)` of an ordinary triangle file; with `hops3`, also what
/// `MRISread` does after it (the rings of 3 hops with their distances, 1 hop in use), unless the
/// surface must first be moved to tkregister space.
pub(crate) fn read(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
    nvf_multiplier: f64,
    hops3: Option<bool>,
) -> Result<Read, Fatal> {
    if !plain(g, sg, io) {
        return Ok(Read::NotHere);
    }
    let Ok(mut fp) = open(dir, fname, "rb") else {
        return Ok(Read::NotHere);
    };
    let mut magic = [0u8; 3];
    if fp.read_bytes(&mut magic) != 3
        || i32::from_be_bytes([0, magic[0], magic[1], magic[2]]) != TRIANGLE_FILE_MAGIC_NUMBER
    {
        return Ok(Read::NotHere);
    }
    fp.rewind();
    // (a creator's line too long adds its notice here and again in the other way: one notice)
    let (nvertices, nfaces) = triangle_counts(g, &mut fp, fname, false);
    let (nv, nf) = match (usize::try_from(nvertices), usize::try_from(nfaces)) {
        (Ok(v), Ok(f)) if v > 0 && f > 0 && f < MAX_FACES => (v, f),
        _ => return Ok(Read::NotHere),
    };
    let size = std::fs::metadata(resolve(dir, fname)).map_or(0, |m| m.len());
    if 12 * (nv as u64 + nf as u64) > size {
        return Ok(Read::NotHere);
    }
    let threads = g.threads;
    let mut bytes = vec![0u8; 12 * (nv + nf)];
    if fp.read_bytes(&mut bytes) != bytes.len() {
        return Ok(Read::NotHere);
    }
    let Some(c) = Columns::of(threads, &bytes, nv) else {
        return Ok(Read::NotHere);
    };
    drop(bytes);
    let Some(ring) = c.ring(threads) else {
        return Ok(Read::NotHere);
    };
    let fv = face_values(threads, &c.pos, &c.tri);
    let Some(vv) = vertex_values(threads, sg, &c.pos, &c.tri) else {
        return Ok(Read::NotHere);
    };

    // the surface as the reader makes it, still without its records
    let mut mris = Mris {
        nvertices,
        nfaces,
        max_vertices: room(g, nvf_multiplier * f64::from(nvertices)),
        max_faces: room(g, nvf_multiplier * f64::from(nfaces)),
        nsize: 1,
        max_nsize: 1,
        r#type: MRIS_TRIANGULAR_SURFACE,
        ..Mris::default()
    };
    let (Ok(max_v), Ok(max_f)) = (
        usize::try_from(mris.max_vertices),
        usize::try_from(mris.max_faces),
    ) else {
        return Ok(Read::NotHere);
    };
    if max_v < nv || max_f < nf {
        return Ok(Read::NotHere);
    }
    // the rings of 1 hop when 3 are too many (the tags that say so are read after them: the
    // rings are found first, as a surface with too long a list goes back to the other way)
    let mut hops = if hops3.is_some() { 3 } else { 1 };
    let Some(mut tops) = c.topologies(threads, &ring, hops, max_v) else {
        return Ok(Read::NotHere);
    };

    // ---- from here the surface is read here: messages may be printed ----
    sg.read_at_once += 1;
    if !read_tags(g, io, &mut fp, &mut mris, fname, false)? {
        return Ok(Read::Done(None));
    }
    fp.close();
    if mris.useRealRAS != 0 && hops3 == Some(true) {
        hops = 1;
        let one = c.topologies(threads, &ring, hops, max_v);
        tops = one.expect("the lists of 1 hop were made for the lists of 3");
    }
    mris.fname = fname.to_owned();
    mris.hemisphere = readwrite::hemisphere_from_name(fname);
    let (lo, hi) = bounding_box(c.pos.iter().copied());
    (mris.xlo, mris.ylo, mris.zlo) = (lo[0], lo[1], lo[2]);
    (mris.xhi, mris.yhi, mris.zhi) = (hi[0], hi[1], hi[2]);
    mris.xctr = centre(lo[0], hi[0]);
    mris.yctr = centre(lo[1], hi[1]);
    mris.zctr = centre(lo[2], hi[2]);
    readwrite::read_transform(g, io, dir, &mut mris, fname)?;
    mris.radius = c.average_radius();

    // the metric properties' numbers
    sg.mp_calls = sg.mp_calls.wrapping_add(1);
    let _ = fast_approx_atan2f_choice(g, io.env, io.out);
    let sums: Vec<f64> = romp_partials(0, nfaces)
        .iter()
        .map(|&(lo, hi)| {
            fv.area[lo as usize..hi as usize]
                .iter()
                .fold(0.0f64, |s, &a| f64::from(a) + s)
        })
        .collect();
    mris.total_area = romp_total(0.0, &sums) as f32;
    mris.avg_vertex_area = f64::from(sse::div(mris.total_area, nvertices as f32));
    c.mean_distance(g, &ring, &mut mris);
    mris.dist_nsize = hops as i8;
    mris.max_nsize = hops as i8;
    mris.dist_alloced_flags = 1;
    mris.avg_nbrs = sse::div(ring.nbr.len() as i32 as f32, nvertices as f32);

    // what the calls leave behind them
    sg.complete_topology_new.get_or_insert(false);
    let longest = tops[..nv].iter().map(|t| t.vnum).max().unwrap_or(0);
    sg.max_vnum_seen = sg.max_vnum_seen.max(longest);
    if hops == 3 {
        if sg.find_nbrs_calls == 0 {
            sg.find_nbrs_use = (true, false);
        }
        sg.find_nbrs_calls = sg.find_nbrs_calls.wrapping_add(nvertices);
    }

    // the records, each written once
    let mut verts: Vec<Vertex> = Vec::with_capacity(max_v);
    {
        let tops = &tops;
        par::extend(threads, &mut verts, nv, Vec::new, |d: &mut Vec<f32>, v| {
            c.vertex(&tops[v], &vv, v, d)
        });
    }
    verts.resize_with(max_v, Vertex::default);
    let mut faces: Vec<Face> = Vec::with_capacity(max_f);
    par::extend(
        threads,
        &mut faces,
        nf,
        || (),
        |(), f| Face {
            v: c.tri[f],
            area: fv.area[f],
            ..Face::default()
        },
    );
    faces.resize_with(max_f, Face::default);
    let mut cache = fv.cache;
    cache.resize(max_f, FaceNormCacheEntry::default());
    mris.vertices = Some(verts);
    mris.vertices_topology = Some(tops);
    mris.dist_storage = Some(vec![None; max_v]);
    mris.dist_orig_storage = Some(vec![None; max_v]);
    mris.faces = Some(faces);
    mris.faceNormCacheEntries = Some(cache);
    mris.faceNormDeferredEntries = Some(vec![FaceNormDeferredEntry::default(); max_f]);
    Ok(Read::Done(Some((Box::new(mris), hops == 3))))
}

/// Whether nothing asks for what is not done here: a message of the diagnostics, or one of
/// FreeSurfer's older ways.
fn plain(g: &Globals, sg: &SurfGlobals, io: &Io) -> bool {
    let ways = [
        "TRIANGULARSURFACE_NOEXTRA_READ",
        "mrisCompleteTopology_new",
        "MRISfindNeighborsAtVertex_new",
        "MRISfindNeighborsAtVertex_old",
        "FS_FASTER_MP",
        "FREESURFER_OLD_MRIScomputeMetricProperties",
        "FREESURFER_NEW_MRIScomputeMetricProperties",
    ];
    !(sg.read_by_records
        || verbose_on(g)
        || sg.unitize_normal_face == 0
        || sg.fs120_write_face_angles
        || sg.complete_topology_new == Some(true)
        || (sg.find_nbrs_calls != 0 && sg.find_nbrs_use != (true, false))
        || ways.iter().any(|w| io.env.get(w).is_some()))
}

impl Columns {
    /// The columns of a file's bytes after its header; `None`: a coordinate or a vertex number the
    /// reader refuses, a face that has a vertex twice, a vertex of no face or of more than 255,
    /// every `x` 0.
    fn of(threads: usize, bytes: &[u8], nv: usize) -> Option<Columns> {
        let (p, t) = bytes.split_at(12 * nv);
        let number = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let mut pos = vec![[0.0f32; 3]; nv];
        let ps = par::parts(threads, nv);
        let ok = par::run_parts(&ps, par::cut(&mut pos, &ps), |lo, hi, out| {
            let (mut good, mut some) = (true, false);
            for (o, b) in out.iter_mut().zip(p[12 * lo..12 * hi].as_chunks::<12>().0) {
                let v = [0, 4, 8].map(|k| f32::from_bits(number(&b[k..k + 4])));
                // (a NaN is not below the bound)
                good &= (v[0].abs() <= 10000.0) & (v[1].abs() <= 10000.0) & (v[2].abs() <= 10000.0);
                some |= v[0] != 0.0;
                *o = v;
            }
            (good, some)
        });
        if !ok.iter().all(|r| r.0) || !ok.iter().any(|r| r.1) {
            return None;
        }
        let nf = t.len() / 12;
        let mut tri = vec![[0i32; 3]; nf];
        let ps = par::parts(threads, nf);
        let ok = par::run_parts(&ps, par::cut(&mut tri, &ps), |lo, hi, out| {
            let mut good = true;
            for (o, b) in out.iter_mut().zip(t[12 * lo..12 * hi].as_chunks::<12>().0) {
                let v = [0, 4, 8].map(|k| number(&b[k..k + 4]));
                good &= v.iter().all(|&x| (x as usize) < nv);
                good &= (v[0] != v[1]) & (v[1] != v[2]) & (v[2] != v[0]);
                *o = v.map(|x| x as i32);
            }
            good
        });
        if ok.contains(&false) {
            return None;
        }
        // each vertex's faces, counted and then put in the faces' order
        let mut off = vec![0u32; nv + 1];
        for f in &tri {
            for &v in f {
                off[v as usize + 1] += 1;
            }
        }
        if off[1..].iter().any(|&n| n == 0 || n > 255) {
            return None;
        }
        for v in 0..nv {
            off[v + 1] += off[v];
        }
        let mut next = off.clone();
        let mut inc = vec![0u32; 3 * nf];
        for (f, t) in tri.iter().enumerate() {
            for (corner, &v) in t.iter().enumerate() {
                let at = &mut next[v as usize];
                inc[*at as usize] = (4 * f + corner) as u32;
                *at += 1;
            }
        }
        Some(Columns { pos, tri, off, inc })
    }

    fn len(&self) -> usize {
        self.pos.len()
    }

    /// A vertex's faces: the face and the vertex's corner of it, in the faces' order.
    #[inline(always)]
    fn around(&self, v: usize) -> impl ExactSizeIterator<Item = (usize, usize)> + '_ {
        self.inc[self.off[v] as usize..self.off[v + 1] as usize]
            .iter()
            .map(|&x| ((x >> 2) as usize, (x & 3) as usize))
    }

    /// `mrisCompleteTopology`'s 1-hop lists: through each vertex's faces, the face's vertex
    /// before it and the one after it, each where it is new.
    fn ring(&self, threads: usize) -> Option<Ring> {
        let n = self.len();
        let ps = par::parts(threads, n);
        let parts = par::run_parts(&ps, ps.clone(), |lo, hi, _| {
            let mut nbr: Vec<i32> = Vec::with_capacity((self.off[hi] - self.off[lo]) as usize);
            let mut end = Vec::with_capacity(hi - lo);
            let mut seen = vec![u32::MAX; n];
            let mut list = [0i32; 512];
            for v in lo..hi {
                let mut m = 0;
                for (f, c) in self.around(v) {
                    let t = &self.tri[f];
                    for w in [t[(c + 2) % 3], t[(c + 1) % 3]] {
                        // written always, kept only when it is new
                        list[m % 512] = w;
                        let s = &mut seen[w as usize];
                        m += usize::from(*s != v as u32);
                        *s = v as u32;
                    }
                }
                nbr.extend_from_slice(&list[..m]);
                end.push(nbr.len() as u32);
            }
            (nbr, end)
        });
        let total: usize = parts.iter().map(|p| p.0.len()).sum();
        i32::try_from(total).ok()?;
        let mut parts = parts.into_iter();
        let (mut nbr, end) = parts.next()?;
        let mut off = Vec::with_capacity(n + 1);
        off.push(0u32);
        off.extend(end);
        nbr.reserve_exact(total - nbr.len());
        for (more, end) in parts {
            let at = nbr.len() as u32;
            nbr.extend_from_slice(&more);
            off.extend(end.into_iter().map(|e| at + e));
        }
        Some(Ring { off, nbr })
    }

    /// The vertices' topology records with their lists: the faces, the corners, the neighbours
    /// within `hops` hops; `None`: a list too long for FreeSurfer's search.
    fn topologies(
        &self,
        threads: usize,
        ring: &Ring,
        hops: usize,
        max_v: usize,
    ) -> Option<Vec<VertexTopology>> {
        let n = self.len();
        let full = AtomicBool::new(false);
        let mut out: Vec<VertexTopology> = Vec::with_capacity(max_v);
        let rows = if hops > 1 {
            Rows::of(threads, ring)
        } else {
            Rows::default()
        };
        let init = || {
            let search = Search::new(if hops > 1 { n } else { 0 });
            (search, Vec::<i32>::new(), Vec::<u8>::new())
        };
        par::extend(threads, &mut out, n, init, |(search, f, c), v| {
            f.clear();
            c.clear();
            for (face, corner) in self.around(v) {
                f.push(face as i32);
                c.push(corner as u8);
            }
            let first = ring.list(v);
            let (list, ends) = if hops > 1 {
                search.rings(ring, &rows, v, hops).unwrap_or_else(|| {
                    full.store(true, Ordering::Relaxed);
                    (first, [first.len(); 3])
                })
            } else {
                (first, [first.len(); 3])
            };
            let known = |h: usize| if h <= hops { ends[h - 1] as i16 } else { 0 };
            VertexTopology {
                f: Some(ThinList::from_slice(f)),
                n: Some(ThinList::from_slice(c)),
                e: None,
                v: Some(ThinList::from_slice(list)),
                vnum: known(1),
                v2num: known(2),
                v3num: known(3),
                vtotal: known(1),
                nsizeMaxClock: 0,
                nsizeMax: hops as u8,
                nsizeCur: 1,
                num: f.len() as u8,
            }
        });
        if full.into_inner() {
            return None;
        }
        out.resize_with(max_v, VertexTopology::default);
        Some(out)
    }

    /// `MRISaverageRadius`.
    fn average_radius(&self) -> f64 {
        let (mut lo, mut hi) = ([10000.0f64; 3], [-10000.0f64; 3]);
        for p in &self.pos {
            for k in 0..3 {
                let c = f64::from(p[k]);
                if c > hi[k] {
                    hi[k] = c;
                }
                if c < lo[k] {
                    lo[k] = c;
                }
            }
        }
        let c: [f64; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
        let sum = self.pos.iter().fold(0.0f64, |s, p| {
            let [x, y, z] = std::array::from_fn(|k| f64::from(p[k]) - c[k]);
            s + ((x * x + y * y) + z * z).sqrt()
        });
        sum / self.len() as f64
    }

    /// `MRIScomputeAvgInterVertexDist`: the mean and the deviation of the 1-hop distances, summed
    /// range by range.
    fn mean_distance(&self, g: &mut Globals, ring: &Ring, mris: &mut Mris) {
        let ranges = romp_partials(0, mris.nvertices);
        let parts = par::map_ranges(g.threads, &ranges, self, |c, lo, hi| {
            let (mut sum, mut sum2) = (0.0f64, 0.0f64);
            for v in lo..hi {
                for &w in ring.list(v) {
                    let d = f64::from(distance(c.pos[v], c.pos[w as usize]));
                    sum += d;
                    sum2 += d * d;
                }
            }
            (sum, sum2, f64::from(ring.off[hi] - ring.off[lo]))
        });
        let total = |f: fn(&(f64, f64, f64)) -> f64| {
            romp_total(0.0, &parts.iter().map(f).collect::<Vec<_>>())
        };
        let (sum, sum2, n) = (total(|p| p.0), total(|p| p.1), total(|p| p.2));
        let avg = sse::div64(sum, n);
        let arg = sse::div64(
            sse::mul64(n, sse::sub64(sse::div64(sum2, n), sse::mul64(avg, avg))),
            sse::sub64(n, 1.0),
        );
        mris.avg_vertex_dist = avg;
        mris.std_vertex_dist = sqrt64_errno(&mut g.errno, arg);
    }

    /// A vertex's record, `d` a buffer for its distances.
    #[inline(always)]
    fn vertex(&self, t: &VertexTopology, vv: &VertexValues, v: usize, d: &mut Vec<f32>) -> Vertex {
        let p = self.pos[v];
        self.distances(p, t.v.as_deref().unwrap_or(&[]), d);
        let [nx, ny, nz, origarea] = vv.normal[v];
        Vertex {
            x: p[0],
            y: p[1],
            z: p[2],
            tx: p[0],
            ty: p[1],
            tz: p[2],
            nx,
            ny,
            nz,
            origarea,
            area: vv.area[v],
            dist: Some(ThinList::from_slice(d)),
            dist_capacity: d.len() as i32,
            ..Vertex::default()
        }
    }

    /// The distances from `p` to the vertices of `list`, a few at a time.
    #[inline(always)]
    fn distances(&self, p: [f32; 3], list: &[i32], out: &mut Vec<f32>) {
        const AT_ONCE: usize = 8;
        out.clear();
        for part in list.chunks(AT_ONCE) {
            let mut q = [[0.0f32; AT_ONCE]; 3];
            for (i, &w) in part.iter().enumerate() {
                let [x, y, z] = self.pos[w as usize];
                (q[0][i], q[1][i], q[2][i]) = (x, y, z);
            }
            let mut d = [0.0f32; AT_ONCE];
            for i in 0..AT_ONCE {
                d[i] = distance(p, [q[0][i], q[1][i], q[2][i]]);
            }
            out.extend_from_slice(&d[..part.len()]);
        }
    }
}

/// The faces' values at the positions `pos`.
pub(crate) fn face_values(threads: usize, pos: &[[f32; 3]], tri: &[[i32; 3]]) -> FaceValues {
    let nf = tri.len();
    let mut fv = FaceValues {
        area: vec![0.0; nf],
        cache: vec![FaceNormCacheEntry::default(); nf],
    };
    let ps = par::parts(threads, nf);
    let items: Vec<_> = par::cut(&mut fv.area, &ps)
        .into_iter()
        .zip(par::cut(&mut fv.cache, &ps))
        .collect();
    par::run_parts(&ps, items, |lo, hi, (area, cache)| {
        wide::run(Faces {
            pos,
            tri: &tri[lo..hi],
            area,
            cache,
        });
    });
    fv
}

/// `MRIScomputeNormals`' unit normal and area of each vertex (the sums over its faces of their
/// values at its corner, the normal made unit length) and the metric properties' area. `None`:
/// a vertex whose normal has no length (FreeSurfer then moves it).
///
/// A vertex's faces are summed in increasing order: so are they here, where each face, in
/// that order, adds to its three vertices. Each thread has a part of the vertices, and goes
/// through the faces that have a vertex there.
pub(crate) fn vertex_values(
    threads: usize,
    sg: &SurfGlobals,
    pos: &[[f32; 3]],
    tri: &[[i32; 3]],
) -> Option<VertexValues> {
    let n = pos.len();
    let mut out = VertexValues {
        normal: vec![[0.0; 4]; n],
        area: vec![0.0; n],
    };
    let ps = par::parts(threads, n);
    let items: Vec<_> = par::cut(&mut out.normal, &ps)
        .into_iter()
        .zip(par::cut(&mut out.area, &ps))
        .collect();
    let ok = par::run_parts(&ps, items, |lo, hi, (normal, area)| {
        wide::run(Corners {
            pos,
            tri,
            lo,
            hi,
            normal,
            area,
        });
        let mut good = true;
        for (s, a) in normal.iter_mut().zip(area) {
            let d = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            good &= d > 0.0;
            *s = [s[0] / d, s[1] / d, s[2] / d, vertex_area_share(sg, s[3])];
            *a = vertex_area_share(sg, *a);
        }
        good
    });
    (!ok.contains(&false)).then_some(out)
}

/// The plane formula's distance (no NaN arises: every coordinate is finite, and far from the
/// largest a square can be taken of).
#[inline(always)]
pub(crate) fn distance(p: [f32; 3], q: [f32; 3]) -> f32 {
    let (x, y, z) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
    (z * z + (x * x + y * y)).sqrt()
}

/// The faces worked on at a time.
const LANES: usize = 16;
type Lane = [f32; LANES];
type Three = [Lane; 3];

#[inline(always)]
fn each(f: impl Fn(usize) -> f32) -> Lane {
    let mut o = [0.0; LANES];
    for (i, x) in o.iter_mut().enumerate() {
        *x = f(i);
    }
    o
}

#[inline(always)]
fn minus(a: &Three, b: &Three) -> Three {
    [
        each(|i| a[0][i] - b[0][i]),
        each(|i| a[1][i] - b[1][i]),
        each(|i| a[2][i] - b[2][i]),
    ]
}

/// The cross product as `mrisNormalFace` and `mrisTriangleArea` compute it.
#[inline(always)]
fn cross(a: &Three, b: &Three) -> Three {
    [
        each(|i| a[1][i] * b[2][i] - b[1][i] * a[2][i]),
        each(|i| b[0][i] * a[2][i] - a[0][i] * b[2][i]),
        each(|i| a[0][i] * b[1][i] - b[0][i] * a[1][i]),
    ]
}

#[inline(always)]
fn length(a: &Three) -> Lane {
    each(|i| (a[0][i] * a[0][i] + a[1][i] * a[1][i] + a[2][i] * a[2][i]).sqrt())
}

/// `mrisNormalize`: a vector without length stays as it is.
#[inline(always)]
fn unit(a: &Three) -> Three {
    let l = length(a);
    let d = each(|i| if l[i] > 0.0 { l[i] } else { 1.0 });
    [
        each(|i| a[0][i] / d[i]),
        each(|i| a[1][i] / d[i]),
        each(|i| a[2][i] / d[i]),
    ]
}

/// The corners' positions of up to [`LANES`] faces.
#[inline(always)]
fn gather(pos: &[[f32; 3]], tri: &[[i32; 3]]) -> [Three; 3] {
    let mut p = [[[0.0f32; LANES]; 3]; 3];
    for (i, t) in tri.iter().enumerate().take(LANES) {
        for k in 0..3 {
            let q = &pos[t[k] as usize];
            for x in 0..3 {
                p[k][x][i] = q[x];
            }
        }
    }
    p
}

/// The cross product of the edges from a face's first vertex and its length, as
/// `MRIScomputeTriangleProperties` computes them.
#[inline(always)]
fn doubled(p: &[Three; 3]) -> (Three, Lane) {
    let (a, b) = (minus(&p[1], &p[0]), minus(&p[2], &p[0]));
    let w = [
        each(|i| b[2][i] * a[1][i] - a[2][i] * b[1][i]),
        each(|i| a[2][i] * b[0][i] - a[0][i] * b[2][i]),
        each(|i| a[0][i] * b[1][i] - a[1][i] * b[0][i]),
    ];
    let l = each(|i| (w[2][i] * w[2][i] + (w[0][i] * w[0][i] + w[1][i] * w[1][i])).sqrt());
    (w, l)
}

/// [`FaceValues`] of a run of faces.
struct Faces<'a> {
    pos: &'a [[f32; 3]],
    tri: &'a [[i32; 3]],
    area: &'a mut [f32],
    cache: &'a mut [FaceNormCacheEntry],
}

impl Kernel for Faces<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let parts = self
            .tri
            .chunks(LANES)
            .zip(self.area.chunks_mut(LANES))
            .zip(self.cache.chunks_mut(LANES));
        for ((tri, area), cache) in parts {
            let (w, l) = doubled(&gather(self.pos, tri));
            let s = each(|i| if l[i] < f32::EPSILON { 1.0 } else { 1.0 / l[i] });
            let n = w.map(|x| each(|i| x[i] * s[i]));
            for (i, (a, c)) in area.iter_mut().zip(cache).enumerate() {
                *a = l[i] * 0.5;
                *c = FaceNormCacheEntry {
                    nx: n[0][i],
                    ny: n[1][i],
                    nz: n[2][i],
                    orig_area: 0.0,
                };
            }
        }
    }
}

/// The faces' values added to the vertices `lo..hi`, in the faces' order: at each corner, the unit
/// normal `mrisNormalFace` gives there and `mrisTriangleArea`; the metric properties' area.
///
/// At a face's corner `n`, `mrisNormalFace` and `mrisTriangleArea` take the edges from the vertex
/// before it and to the one after it: the face's edges `e[n - 1]` and `e[n]`, `e[k] = p[k + 1] -
/// p[k]`. So three edges, each made unit length once, serve the three corners.
struct Corners<'a> {
    pos: &'a [[f32; 3]],
    tri: &'a [[i32; 3]],
    lo: usize,
    hi: usize,
    normal: &'a mut [[f32; 4]],
    area: &'a mut [f32],
}

impl Corners<'_> {
    #[inline(always)]
    fn add(&mut self, tri: &[[i32; 3]]) {
        let p = gather(self.pos, tri);
        let e = [
            minus(&p[1], &p[0]),
            minus(&p[2], &p[1]),
            minus(&p[0], &p[2]),
        ];
        let u = [unit(&e[0]), unit(&e[1]), unit(&e[2])];
        let mut at = [[[0.0f32; LANES]; 4]; 3];
        for (c, o) in at.iter_mut().enumerate() {
            let b = (c + 2) % 3;
            let [x, y, z] = unit(&cross(&u[b], &u[c]));
            let l = length(&cross(&e[b], &e[c]));
            *o = [x, y, z, each(|i| l[i] / 2.0)];
        }
        let (_, l) = doubled(&p);
        for (i, t) in tri.iter().enumerate().take(LANES) {
            for c in 0..3 {
                let v = (t[c] as usize).wrapping_sub(self.lo);
                if let (Some(s), Some(a)) = (self.normal.get_mut(v), self.area.get_mut(v)) {
                    for x in 0..4 {
                        s[x] += at[c][x][i];
                    }
                    *a += l[i] * 0.5;
                }
            }
        }
    }
}

impl Kernel for Corners<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let tri = self.tri;
        if self.hi - self.lo == self.pos.len() {
            for part in tri.chunks(LANES) {
                self.add(part);
            }
            return;
        }
        let mut mine = [[0i32; 3]; LANES];
        let mut m = 0;
        let len = self.hi - self.lo;
        for t in tri {
            // written always, kept when a vertex of it is this part's
            mine[m % LANES] = *t;
            m += usize::from(t.iter().any(|&v| (v as usize).wrapping_sub(self.lo) < len));
            if m == LANES {
                self.add(&mine);
                m = 0;
            }
        }
        self.add(&mine[..m]);
    }
}
