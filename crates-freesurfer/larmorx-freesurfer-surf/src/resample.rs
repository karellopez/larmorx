// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Values taken from one surface to another by their registrations (`utils/resample.cpp` 943-1603:
//! `MRISapplyReg`, `surf2surf_nnfr`, `surf2surf_nnfr_jac`), and what the program that does it needs
//! besides: `IcoOrderFromNVtxs` (`utils/icosahedron.cpp`), `MRISannotIndex2Seg` (`utils/mrisutils.cpp`)
//! (queue item 3.5-23).
//!
//! The nearest vertices are searched on the run's threads (FreeSurfer's loops have one), each
//! search depending on nothing but the two surfaces; the sums are taken in FreeSurfer's order.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1914;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, div};
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_io::annotation::annotation_to_index;
use larmorx_freesurfer_io::colortab::ctab_find_annotation;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc, mri_alloc_sequence, mri_copy_header};

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::mht::Mht;
use crate::mris::Mris;
use crate::nearest::VertexGrid;
use crate::par;
use crate::props::find_closest_vertex;
use crate::views::CURRENT_VERTICES;

/// The hash tables' voxel size.
const RES: f32 = 16.0;

/// `IcoOrderFromNVtxs(n)`: the icosahedron's order from 0 to 7 with `n` vertices; else -1 after
/// `ERROR: nIcoVtxs = <n> does not match an IcoOrder` on standard error.
pub fn ico_order_from_nvtxs(err: &mut dyn Write, n: i32) -> i32 {
    const COUNTS: [i32; 8] = [12, 42, 162, 642, 2562, 10242, 40962, 163842];
    match COUNTS.iter().position(|&c| c == n) {
        Some(k) => k as i32,
        None => {
            let _ = writeln!(err, "ERROR: nIcoVtxs = {n} does not match an IcoOrder");
            -1
        }
    }
}

/// `MRISannotIndex2Seg(mris)`: a `float` volume of one row with each vertex's annotation index: its
/// entry in the surface's colour table (-1 when none matches), else in FreeSurfer's default table.
pub fn annot_index2seg(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &Mris,
) -> Result<Mri, Fatal> {
    let mut seg = mri_alloc(g, io.out, io.err, mris.nvertices, 1, 1, MRI_FLOAT)?;
    let env = io.env.clone();
    let mut values = Vec::with_capacity(mris.nvertices as usize);
    for v in mris.vertices.iter().flatten() {
        let k = match mris.ct.as_ref() {
            Some(ct) => ctab_find_annotation(ct, v.annotation),
            None => annotation_to_index(g, &env, io.out, io.err, dir, &mut sg.atable, v.annotation),
        };
        values.push(k as f32);
    }
    store(&mut seg, &values);
    Ok(seg)
}

/// The voxels of a `float` volume of one row, slice and any frames (vertices fastest).
pub fn values_of(m: &Mri) -> Vec<f32> {
    let c = m.chunk.as_deref().unwrap_or(&[]);
    c.as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_ne_bytes(*b))
        .collect()
}

/// Values into the voxels of a `float` volume.
pub fn store(m: &mut Mri, values: &[f32]) {
    if let Some(c) = m.chunk.as_mut() {
        for (b, v) in c.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            *b = v.to_ne_bytes();
        }
    }
}

/// How a vertex is looked for.
#[derive(Clone, Copy)]
pub struct Search<'a> {
    /// The hash table of `to`, unless every vertex is compared.
    pub hash: Option<&'a Mht>,
    pub to: &'a Mris,
}

/// The nearest vertex of a surface to each vertex of another one, and its distance; whether the hash
/// table had none and every vertex was compared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    pub vno: i32,
    pub dmin: f32,
    pub brute: bool,
}

/// `MHTfindClosestVertexNo2(hash, to, from, v, &dmin)`, and `MRISfindClosestVertex` where it finds none
/// or without a table, for the vertices `which` of `from` (all: `None`), on the run's threads.
///
/// FS-1914: a vertex to which nothing is near (every vertex of `to` farther than 10000, or not a number):
/// FreeSurfer writes before its tables; the program ends here with an error in both modes.
pub fn nearest(
    g: &mut Globals,
    io: &mut Io,
    s: Search,
    from: &Mris,
    which: Option<&[i32]>,
) -> Result<Vec<Nearest>, Fatal> {
    let n = which.map_or(from.nvertices as usize, <[i32]>::len);
    let vno = |k: usize| which.map_or(k as i32, |w| w[k]);
    let pos = s.hash.and_then(|h| h.vertex_positions(s.to));
    // (the table's answers from small cells of space)
    let grid = pos.as_ref().map(|_| VertexGrid::new(s.to));
    let one = |g: &mut Globals, io: &mut Io, k: usize| -> Result<Nearest, Fatal> {
        let v = from.vertex(vno(k) as usize);
        let p = [v.x, v.y, v.z];
        let (mut vno, mut dmin) = (-1, 0.0);
        if let Some(h) = s.hash {
            (vno, dmin) = match (&pos, &grid) {
                (Some(pos), Some(grid)) => {
                    grid.closest_in_table(g, io.err, s.to, (h, pos), f64::from(RES), p)?
                }
                _ => h.find_closest_vertex_no_xyz(g, io.err, s.to, p)?,
            };
        }
        let brute = vno < 0;
        if brute {
            (vno, dmin) = find_closest_vertex(g, io, s.to, p, CURRENT_VERTICES)?;
        }
        Ok(Nearest { vno, dmin, brute })
    };
    let nt = g.threads.max(1);
    let mut found = None;
    if nt > 1 && n >= par::MIN_PARALLEL {
        let known = g.notices.as_slice().len();
        let env = io.env;
        let jobs = (0..nt)
            .map(|t| {
                let one = &one;
                let mut g = g.clone();
                Box::new(move || {
                    let (mut out, mut err) = (Vec::new(), Vec::new());
                    let part = (t * n / nt..(t + 1) * n / nt)
                        .map(|k| {
                            let mut io = Io {
                                out: &mut out,
                                err: &mut err,
                                env,
                            };
                            one(&mut g, &mut io, k).ok()
                        })
                        .collect::<Option<Vec<Nearest>>>()?;
                    (out.is_empty() && err.is_empty() && g.notices.as_slice().len() == known)
                        .then_some(part)
                }) as par::Job<'_, Option<Vec<Nearest>>>
            })
            .collect();
        // (a message or a notice: searched again in order, so that they come as FreeSurfer's)
        let parts: Option<Vec<Vec<Nearest>>> = par::run_all(nt, jobs).into_iter().collect();
        found = parts.map(|p| p.concat());
    }
    let found = match found {
        Some(f) => f,
        None => (0..n).map(|k| one(g, io, k)).collect::<Result<_, _>>()?,
    };
    if let Some(k) = found.iter().position(|f| f.vno < 0) {
        g.notices.add(
            &FS_1914,
            format!("vertex {} has no vertex of the other surface near it (FreeSurfer writes before its tables)", vno(k)),
        );
        let _ = writeln!(
            io.err,
            "ERROR: vertex {} of a registration surface has no vertex of the other one near it",
            vno(k)
        );
        return Err(Fatal::Exit(1));
    }
    Ok(found)
}

/// What a mapping gives besides the values: per vertex, how many it was mapped to or from, and its
/// average distance from them.
pub struct Mapped {
    pub values: Mri,
    pub src_hits: Mri,
    pub src_dist: Mri,
    pub trg_hits: Mri,
    pub trg_dist: Mri,
}

/// The progress of the loop without a hash table: every hundredth vertex.
fn progress(out: &mut dyn Write, n: i32) {
    for tvtx in 0..n {
        if tvtx % 100 == 0 {
            let _ = write!(out, "{tvtx:5} ");
        }
        if tvtx % 1000 == 999 {
            let _ = writeln!(out);
        }
    }
    let _ = out.flush();
}

/// Sums over frames of `values` (vertices fastest).
struct Frames {
    n_src: usize,
    n_trg: usize,
    frames: usize,
    src: Vec<f32>,
    trg: Vec<f32>,
}

impl Frames {
    fn new(src: &Mri, n_trg: usize) -> Frames {
        let frames = src.nframes as usize;
        Frames {
            n_src: src.vg.width as usize,
            n_trg,
            frames,
            src: values_of(src),
            trg: vec![0.0; n_trg * frames],
        }
    }

    /// `trg[t] += f(src[s])` in every frame.
    fn add(&mut self, s: usize, t: usize, f: impl Fn(f32) -> f32) {
        for k in 0..self.frames {
            let v = &mut self.trg[k * self.n_trg + t];
            *v = add(*v, f(self.src[k * self.n_src + s]));
        }
    }

    fn divide(&mut self, t: usize, n: f32) {
        for k in 0..self.frames {
            let v = &mut self.trg[k * self.n_trg + t];
            *v = div(*v, n);
        }
    }
}

/// A `float` volume of `n` vertices, with the source's header when it is given one.
fn row(
    g: &mut Globals,
    io: &mut Io,
    n: usize,
    frames: i32,
    header: Option<&Mri>,
    values: &[f32],
) -> Result<Mri, Fatal> {
    let mut m = mri_alloc_sequence(g, io.out, io.err, n as i32, 1, 1, MRI_FLOAT, frames)?;
    if let Some(h) = header {
        mri_copy_header(g, io.out, io.err, h, Some(&mut m))?;
    }
    store(&mut m, values);
    Ok(m)
}

/// `surf2surf_nnfr(...)`, or with `jac` `surf2surf_nnfr_jac(...)`: the source's values on the target's
/// vertices by the nearest vertices of the two registrations (`SrcSurfReg`, `TrgSurfReg`: their current
/// positions).
///
/// Forward: each target vertex takes the values of the nearest source vertex (with `jac` divided by
/// how many target vertices that source vertex has). With `reverse`, each source vertex no target
/// vertex took is then added to its nearest target vertex, and (without `jac`) a target vertex's
/// values are divided by how many it got. `map_file` (`--vtxmap`; not with `jac`): a line per target
/// vertex with the two vertices, their positions and their distance. `None` after `surf2surf_nnfr():
/// Vals and Reg dimension mismatch` and the counts on standard error.
#[allow(clippy::too_many_arguments)]
pub fn surf2surf_nnfr(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    vals: &Mri,
    src: &Mris,
    trg: &Mris,
    reverse: bool,
    use_hash: bool,
    jac: bool,
    map_file: Option<&str>,
) -> Result<Option<Mapped>, Fatal> {
    if vals.vg.width != src.nvertices {
        let _ = write!(
            io.err,
            "surf2surf_nnfr(): Vals and Reg dimension mismatch\nnVals = {}, nReg {}\n",
            vals.vg.width, src.nvertices
        );
        return Ok(None);
    }
    let (ns, nt) = (src.nvertices as usize, trg.nvertices as usize);
    let who = if jac {
        "surf2surf_nnfr_jac"
    } else {
        "surf2surf_nnfr"
    };
    let mut hash = None;
    if use_hash {
        let _ = writeln!(io.out, "{who}: building source hash (res=16).");
        hash = Some(Mht::create_vertex_table_resolution(
            g,
            io.err,
            src,
            CURRENT_VERTICES,
            RES,
        )?);
    }
    let mut map = None;
    if let Some(name) = map_file.filter(|_| !jac) {
        match std::fs::File::create(resolve(dir, name)) {
            Ok(f) => map = Some(std::io::BufWriter::new(f)),
            Err(_) => {
                let _ = writeln!(io.out, "ERROR: could not open {name}");
                return Err(Fatal::Exit(1));
            }
        }
    }
    if jac {
        let _ = writeln!(io.out, "Surf2SurfJac: 1st Forward Loop ({nt})");
    } else {
        let _ = writeln!(io.out, "Surf2Surf: Forward Loop ({nt})");
        if !use_hash {
            progress(io.out, trg.nvertices);
        }
    }
    let search = Search {
        hash: hash.as_ref(),
        to: src,
    };
    let near = nearest(g, io, search, trg, None)?;
    drop(hash);
    let mut f = Frames::new(vals, nt);
    let (mut src_hits, mut src_dist) = (vec![0.0f32; ns], vec![0.0f32; ns]);
    let (mut trg_hits, mut trg_dist) = (vec![0.0f32; nt], vec![0.0f32; nt]);
    for (t, n) in near.iter().enumerate() {
        let s = n.vno as usize;
        src_hits[s] += 1.0;
        trg_hits[t] += 1.0;
        src_dist[s] = add(src_dist[s], n.dmin);
        trg_dist[t] = add(trg_dist[t], n.dmin);
        if !jac {
            f.add(s, t, |v| v);
        }
        if let Some(fp) = map.as_mut() {
            let (a, b) = (trg.vertex(t), src.vertex(s));
            let place = |v: &crate::mris::Vertex| {
                [v.x, v.y, v.z]
                    .map(|x| larmorx_freesurfer_core::cstd::fmt_f(f64::from(x), 6, 1))
                    .join(",")
            };
            let _ = writeln!(
                fp,
                "{t:6}  ({})   {s:6}  ({})    {}",
                place(a),
                place(b),
                larmorx_freesurfer_core::cstd::fmt_f(f64::from(n.dmin), 5, 4)
            );
        }
    }
    drop(map);
    if jac {
        let _ = writeln!(io.out, "Surf2SurfJac: 2nd Forward Loop ({nt})");
        for (t, n) in near.iter().enumerate() {
            let s = n.vno as usize;
            let hits = src_hits[s];
            f.add(s, t, |v| div(v, hits));
        }
    } else {
        let _ = writeln!(io.out);
    }
    if reverse {
        let mut hash = None;
        if use_hash {
            let _ = writeln!(io.out, "surf2surf_nnfr: building target hash (res=16).");
            hash = Some(Mht::create_vertex_table_resolution(
                g,
                io.err,
                trg,
                CURRENT_VERTICES,
                RES,
            )?);
        }
        let loops = if jac { "Surf2SurfJac" } else { "Surf2Surf" };
        let _ = writeln!(io.out, "{loops}: Reverse Loop ({ns})");
        let lost: Vec<i32> = (0..ns as i32)
            .filter(|&s| src_hits[s as usize] == 0.0)
            .collect();
        let search = Search {
            hash: hash.as_ref(),
            to: trg,
        };
        for (&s, n) in lost.iter().zip(nearest(g, io, search, src, Some(&lost))?) {
            let (s, t) = (s as usize, n.vno as usize);
            src_hits[s] += 1.0;
            trg_hits[t] += 1.0;
            src_dist[s] = add(src_dist[s], n.dmin);
            trg_dist[t] = add(trg_dist[t], n.dmin);
            f.add(s, t, |v| v);
        }
        let _ = writeln!(io.out, "Reverse Loop had {} hits", lost.len());
    }
    if !jac {
        let _ = writeln!(io.out, "Surf2Surf: Dividing by number of hits ({nt})");
        for t in 0..nt {
            if trg_hits[t] > 1.0 {
                trg_dist[t] = div(trg_dist[t], trg_hits[t]);
                f.divide(t, trg_hits[t]);
            }
        }
    }
    let mut lost = 0;
    for s in 0..ns {
        if src_hits[s] > 1.0 {
            src_dist[s] = div(src_dist[s], src_hits[s]);
        } else if src_hits[s] == 0.0 {
            src_dist[s] = -10.0;
            lost += 1;
        }
    }
    let _ = writeln!(io.out, "INFO: nSrcLost = {lost}");
    if jac {
        let _ = writeln!(io.out, "surf2surf_nnfr_jac() done");
        let _ = io.out.flush();
    }
    let header = (!jac).then_some(vals);
    Ok(Some(Mapped {
        values: row(g, io, nt, vals.nframes, Some(vals), &f.trg)?,
        src_hits: row(g, io, ns, 1, header, &src_hits)?,
        src_dist: row(g, io, ns, 1, header, &src_dist)?,
        trg_hits: row(g, io, nt, 1, header, &trg_hits)?,
        trg_dist: row(g, io, nt, 1, header, &trg_dist)?,
    }))
}

/// `MRISapplyReg(SrcSurfVals, SurfReg, nsurfs, ReverseMapFlag, DoJac, UseHash)`: the same mapping
/// through one or more pairs of registrations (`regs`: source 1, target 1, source 2, ... where target
/// `k` and source `k + 1` are the same anatomy), the last pair first on the way back from a target
/// vertex. A ripped target vertex, or one whose way meets a ripped vertex, is left at 0.
///
/// `FS_MRISAPPLYREG_STVPAIR` names a text file of the pairs (`<source> <x> <y> <z>    <target> <x> <y>
/// <z>`: the vertices' `tx`, `ty`, `tz`), written for the pairs the tables found.
#[allow(clippy::too_many_arguments)]
pub fn apply_reg(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    vals: &Mri,
    regs: &[&Mris],
    reverse: bool,
    jac: bool,
    use_hash: bool,
) -> Result<Option<Mri>, Fatal> {
    let nsurfs = regs.len();
    let npairs = nsurfs / 2;
    let _ = write!(
        io.out,
        "MRISapplyReg(): nsurfs = {nsurfs}, revmap={}, jac={},  hash={}\n  Skipping ripped vertices\n",
        i32::from(reverse),
        i32::from(jac),
        i32::from(use_hash)
    );
    let (src, trg) = (regs[0], regs[nsurfs - 1]);
    if vals.vg.width != src.nvertices {
        let _ = write!(
            io.out,
            "MRISapplyReg: Vals and Reg dimension mismatch\nnVals = {}, nReg {}\n",
            vals.vg.width, src.nvertices
        );
        return Ok(None);
    }
    for n in 0..npairs.saturating_sub(1) {
        let (a, b) = (2 * n + 1, 2 * n + 2);
        if regs[b].nvertices != regs[a].nvertices {
            let _ = write!(
                io.out,
                "MRISapplyReg: Reg dimension mismatch {b}, {a}\ntarg = {}, next source = {}\n",
                regs[b].nvertices, regs[a].nvertices
            );
            return Ok(None);
        }
    }
    let mut hashes: Vec<Option<Mht>> = Vec::new();
    if use_hash {
        let _ = writeln!(io.out, "MRISapplyReg: building hash tables (res=16).");
        for s in regs {
            hashes.push(Some(Mht::create_vertex_table_resolution(
                g,
                io.err,
                s,
                CURRENT_VERTICES,
                RES,
            )?));
        }
    }
    let hash = |k: usize| hashes.get(k).and_then(Option::as_ref);
    let (ns, nt) = (src.nvertices as usize, trg.nvertices as usize);
    let mut f = Frames::new(vals, nt);
    let (mut src_hits, mut trg_hits) = (vec![0.0f32; ns], vec![0.0f32; nt]);
    // each target surface's vertices' nearest source vertices
    let mut back: Vec<Vec<Nearest>> = Vec::new();
    for n in 0..npairs {
        let search = Search {
            hash: hash(2 * n),
            to: regs[2 * n],
        };
        back.push(nearest(g, io, search, regs[2 * n + 1], None)?);
    }
    if jac {
        for (t, hits) in trg_hits.iter_mut().enumerate() {
            let mut v = t;
            for n in (0..npairs).rev() {
                let x = back[n][v];
                if use_hash && x.brute {
                    let _ = writeln!(
                        io.out,
                        "Target vertex {v} of pair {n} unmapped in hash, using brute force"
                    );
                }
                v = x.vno as usize;
            }
            src_hits[v] += 1.0;
            *hits += 1.0;
        }
    }
    let mut pairs = None;
    if let Some(name) = io
        .env
        .get("FS_MRISAPPLYREG_STVPAIR")
        .filter(|n| !n.is_empty())
    {
        let name = name.to_string_lossy().into_owned();
        match std::fs::File::create(resolve(dir, &name)) {
            Ok(fp) => pairs = Some(std::io::BufWriter::new(fp)),
            Err(_) => {
                let _ = writeln!(io.out, "ERROR: could not open stvpairfile {name}");
            }
        }
    }
    let _ = writeln!(io.out, "MRISapplyReg: Forward Loop ({nt})");
    let g6 = |x: f32| {
        larmorx_freesurfer_core::cstd::format_double("%g", f64::from(x)).unwrap_or_default()
    };
    for (t, trg_hit) in trg_hits.iter_mut().enumerate() {
        if trg.vertex(t).ripflag != 0 {
            continue;
        }
        if !use_hash {
            if t % 100 == 0 {
                let _ = write!(io.out, "{t:5} ");
            }
            if t % 1000 == 999 {
                let _ = writeln!(io.out);
            }
        }
        let (mut v, mut brute, mut skip) = (t, false, false);
        for n in (0..npairs).rev() {
            let (a, b) = (regs[2 * n], regs[2 * n + 1]);
            let from = b.vertex(v);
            if from.ripflag != 0 {
                skip = true;
                break;
            }
            let x = back[n][v];
            brute = use_hash && x.brute;
            let to = a.vertex(x.vno as usize);
            if brute {
                let _ = write!(
                    io.out,
                    "Target vertex {v} ({},{},{}) of pair {n} unmapped in hash, using brute force\n  Source vertex {} \
                     ({},{},{}) of pair {n} mapped using brute force\n",
                    g6(from.x),
                    g6(from.y),
                    g6(from.z),
                    x.vno,
                    g6(to.x),
                    g6(to.y),
                    g6(to.z)
                );
            }
            if to.ripflag != 0 {
                skip = true;
                break;
            }
            v = x.vno as usize;
        }
        if skip {
            continue;
        }
        if let Some(fp) = pairs.as_mut().filter(|_| !brute) {
            let place = |v: &crate::mris::Vertex| {
                [v.tx, v.ty, v.tz]
                    .map(|x| larmorx_freesurfer_core::cstd::fmt_f(f64::from(x), 8, 4))
                    .join(" ")
            };
            let _ = writeln!(
                fp,
                "{v} {}    {t} {}",
                place(src.vertex(v)),
                place(trg.vertex(t))
            );
        }
        let hits = if jac {
            src_hits[v]
        } else {
            src_hits[v] += 1.0;
            *trg_hit += 1.0;
            1.0
        };
        f.add(v, t, |x| div(x, hits));
    }
    drop(pairs);
    if reverse {
        let _ = writeln!(io.out, "MRISapplyReg: Reverse Loop ({ns})");
        let lost: Vec<i32> = (0..ns as i32)
            .filter(|&s| src_hits[s as usize] == 0.0)
            .collect();
        // (the vertices reached so far; each pair's search takes them on)
        let mut at = lost.clone();
        let mut said: Vec<String> = vec![String::new(); lost.len()];
        for n in 0..npairs {
            let search = Search {
                hash: hash(2 * n + 1),
                to: regs[2 * n + 1],
            };
            let found = nearest(g, io, search, regs[2 * n], Some(&at))?;
            for ((v, x), text) in at.iter_mut().zip(found).zip(&mut said) {
                if use_hash && x.brute {
                    text.push_str(&format!(
                        "Source vertex {v} of pair {n} unmapped in hash, using brute force\n"
                    ));
                }
                *v = x.vno;
            }
        }
        for ((&s, &t), text) in lost.iter().zip(&at).zip(&said) {
            let _ = io.out.write_all(text.as_bytes());
            let (s, t) = (s as usize, t as usize);
            src_hits[s] += 1.0;
            trg_hits[t] += 1.0;
            f.add(s, t, |v| v);
        }
        let _ = writeln!(io.out, "  Reverse Loop had {} hits", lost.len());
    }
    if !jac {
        let _ = writeln!(io.out, "MRISapplyReg: Dividing by number of hits ({nt})");
        for (t, &hits) in trg_hits.iter().enumerate() {
            if hits > 1.0 {
                f.divide(t, hits);
            }
        }
    }
    let lost = src_hits.iter().filter(|&&h| h == 0.0).count();
    let _ = writeln!(io.out, "MRISapplyReg: nSrcLost = {lost}");
    Ok(Some(row(g, io, nt, vals.nframes, Some(vals), &f.trg)?))
}
