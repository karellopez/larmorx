// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Queue item 3.1-51, the rest (relay 20), third group: the gradients' averaging of
//! `utils/mrisurf_metricProperties.cpp` (lines 9395-10280): `MRISaverageGradients` (every surface
//! deformation's smoothing of the step; the official build always takes its own algorithm, the
//! fast one only by name), `MRISaverageGradientsFast` and `mrisAverageSignedGradients`.
//!
//! Arithmetic through fs.core's `sse` operations in the official build's operand order (the unit
//! oracle's object code, its OpenMP-outlined loops; `docs/findings/freesurfer-surfio.md` §22).
//! The loops' threads never meet: each vertex's new value reads only the previous pass, so the
//! result does not depend on the thread count. Defect (`larmorx_core::defects`):
//! - **FS-379** (memory): `MRISaverageGradients` of a surface whose neighbour lists are not
//!   symmetric (an unripped neighbour whose own neighbours are all ripped) counts that neighbour
//!   but leaves it out of its list, so the vertex is averaged with other vertices' neighbours and
//!   the last one reads past the list. Both modes average over the vertex's own unripped
//!   neighbours, the left-out one with its unchanged gradient (as the function's other forms do;
//!   noted).
//!
//! `MRISaverageGradientsFastCheck` (a self-test reading `fsaverage`'s `lh.white` from
//! `FREESURFER_HOME` and filling the gradients with `drand48`; no program calls it) is not ported.

use larmorx_core::defects::FS_379;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::verbose_on;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::NO_ERROR;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul};

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::mris::Mris;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The first `vnum` neighbours of vertex `vno`.
fn neighbours(mris: &Mris, vno: usize) -> Vec<usize> {
    let vt = mris.topology(vno);
    let n = usize::try_from(vt.vnum).unwrap_or(0);
    vt.v.as_deref().unwrap_or(&[])[..n]
        .iter()
        .map(|&x| x as usize)
        .collect()
}

/// The vertex `Gdiag_no` when it is 0 or more (FreeSurfer's diagnostic vertex), if the surface
/// has it.
fn diag_vertex(g: &Globals, mris: &Mris) -> Option<usize> {
    usize::try_from(g.gdiag_no)
        .ok()
        .filter(|&v| v < nverts(mris))
}

/// `MRISaverageGradients(mris, num_avgs)`: `num_avgs` passes in which each unripped vertex with
/// an unripped neighbour (the first `vnum`) takes `(d + d1 + ... + dk) (1 / (k + 1))` of its own
/// and its unripped neighbours' gradients `dx`, `dy`, `dz` from the previous pass (the sum in
/// `float` in the neighbours' order, multiplied by the `float` reciprocal); the others keep
/// theirs; `tdx` ... are not touched. With `Gdiag_no` above 0 and `DIAG_VERBOSE`,
/// `MRISaverageGradients()` first; nothing more for `num_avgs` 0 or less. With `Gdiag_no` 0 or more,
/// `before averaging %d times dot = %2.2f ` and ` after dot = %2.2f D = (%2.2f, %2.2f, %2.2f), N =
/// (%2.1f, %2.1f, %2.1f)` of that vertex's gradient and normal (standard output). More than 150
/// passes read `FREESURFER_MRISaverageGradients_optimize_suppress` once in the program (when set:
/// `FREESURFER_MRISaverageGradients_optimize_suppress so not optimizing`; the passes' order of
/// work changes, not their numbers). FS-379.
pub fn average_gradients(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    num_avgs: i32,
) -> i32 {
    if g.gdiag_no > 0 && verbose_on(g) {
        let _ = writeln!(io.out, "MRISaverageGradients()");
    }
    if num_avgs <= 0 {
        return NO_ERROR;
    }
    let diag = diag_vertex(g, mris);
    if let Some(d) = diag {
        let v = mris.vertex(d);
        let dot = add(add(mul(v.dx, v.nx), mul(v.dy, v.ny)), mul(v.dz, v.nz));
        let _ = write!(
            io.out,
            "before averaging {num_avgs} times dot = {} ",
            fmt_f(f64::from(dot), 2, 2)
        );
    }
    let n = nverts(mris);
    // relay 73 of track D (speed): FreeSurfer's own layout (its `datas`, `controls` and
    // `neighbors`, and the order its optimisation of many passes gives them,
    // `MRISaverageGradients_index_le`): the vertices that change (unripped, with an unripped
    // neighbour; their unripped neighbours counted with repeats, in their lists' order) numbered
    // first, each part's in blocks of 2^14 vertices and within a block by their count of
    // neighbours (the inner loop's length then changes seldom), then by number; every other
    // vertex after them, in order (a ripped vertex is in no list; an unripped one without
    // unripped neighbours keeps its gradient and is read by its neighbours: FS-379). The
    // gradients in that numbering (four lanes, the fourth 0: a neighbour's three components added
    // at once, each lane the same `float` sum), the neighbours by their new numbers in one list
    // read straight through in each pass. Every set-up loop runs on the run's threads by parts of
    // the vertices; a vertex reads only the previous pass, so neither the order nor the thread
    // count changes a value.
    let ps = crate::par::parts(g.threads, n);
    let (verts, tops) = if n == 0 {
        (&[][..], &[][..])
    } else {
        (
            &mris.vertices.as_deref().expect("MRIS::vertices is NULL")[..n],
            &mris
                .vertices_topology
                .as_deref()
                .expect("MRIS::vertices_topology is NULL")[..n],
        )
    };
    let mut rip = vec![false; n];
    {
        let views = crate::par::cut(&mut rip, &ps);
        crate::par::run_parts(&ps, views, |lo, hi, r| {
            for (k, v) in verts[lo..hi].iter().enumerate() {
                r[k] = v.ripflag != 0;
            }
        });
    }
    let rip = &rip;
    // the 1-hop lists kept in one array by the caller (relay 73 of track D), when they are this
    // surface's
    let ring = sg.ring.as_ref().filter(|r| r.off.len() == n + 1);
    // each vertex's unripped neighbours (none for a ripped vertex), in its own order
    let nbrs_of = |vno: usize| {
        let l: &[i32] = if rip[vno] {
            &[]
        } else if let Some(r) = ring {
            r.list(vno)
        } else {
            let vt = &tops[vno];
            &vt.v.as_deref().unwrap_or(&[])[..usize::try_from(vt.vnum).unwrap_or(0)]
        };
        l.iter().filter(|&&x| !rip[x as usize])
    };
    let mut cnt: Vec<u32> = vec![0; n];
    {
        let views = crate::par::cut(&mut cnt, &ps);
        crate::par::run_parts(&ps, views, |lo, hi, out| {
            for vno in lo..hi {
                out[vno - lo] = nbrs_of(vno).count() as u32;
            }
        });
    }
    let cnt = &cnt;
    if num_avgs > 150 && sg.avg_gradients_optimize.is_none() {
        let suppress = io
            .env
            .get("FREESURFER_MRISaverageGradients_optimize_suppress")
            .is_some();
        if suppress {
            let _ = writeln!(
                io.out,
                "FREESURFER_MRISaverageGradients_optimize_suppress so not optimizing"
            );
        }
        sg.avg_gradients_optimize = Some(!suppress);
    }
    // each part's vertices that change, in their order; the others
    let orders: Vec<(Vec<u32>, Vec<u32>)> =
        crate::par::run_parts(&ps, vec![(); ps.len()], |lo, hi, ()| {
            let (mut on, mut off) = (Vec::new(), Vec::new());
            for (vno, &c) in cnt.iter().enumerate().take(hi).skip(lo) {
                if c > 0 {
                    on.push(vno as u32);
                } else {
                    off.push(vno as u32);
                }
            }
            if num_avgs > 150 {
                on.sort_unstable_by_key(|&v| (v >> 14, cnt[v as usize], v));
            }
            (on, off)
        });
    let active: usize = orders.iter().map(|o| o.0.len()).sum();
    // the parts' first new numbers, for the vertices that change and for the others
    let mut bases = Vec::with_capacity(ps.len());
    let (mut a, mut b) = (0usize, active);
    for o in &orders {
        bases.push((a, b));
        a += o.0.len();
        b += o.1.len();
    }
    let mut pos_of: Vec<u32> = vec![0; n];
    {
        let views = crate::par::cut(&mut pos_of, &ps);
        let items: Vec<_> = views.into_iter().zip(orders.iter().zip(&bases)).collect();
        crate::par::run_parts(&ps, items, |lo, _, (out, ((on, off), &(a, b)))| {
            for (j, &v) in on.iter().enumerate() {
                out[v as usize - lo] = (a + j) as u32;
            }
            for (j, &v) in off.iter().enumerate() {
                out[v as usize - lo] = (b + j) as u32;
            }
        });
    }
    let pos_of = &pos_of;
    // each part's program: its vertices' counts, reciprocals and neighbours (new numbers), and
    // the gradients of its vertices in their new places
    struct Program {
        cnt: Vec<u32>,
        inv: Vec<f32>,
        nbr: Vec<u32>,
        lonely: usize,
    }
    let mut cur: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    let programs: Vec<Program> = {
        // the new places of each part: its vertices that change, then its others
        let mut cuts: Vec<(usize, usize)> = Vec::with_capacity(2 * ps.len());
        for (o, &(a, b)) in orders.iter().zip(&bases) {
            cuts.push((a, a + o.0.len()));
            cuts.push((b, b + o.1.len()));
        }
        let mut order: Vec<usize> = (0..cuts.len()).collect();
        order.sort_unstable_by_key(|&k| cuts[k].0);
        let sorted: Vec<(usize, usize)> = order.iter().map(|&k| cuts[k]).collect();
        let mut views: Vec<Option<&mut [[f32; 3]]>> = crate::par::cut(&mut cur, &sorted)
            .into_iter()
            .map(Some)
            .collect();
        let mut mine: Vec<Option<&mut [[f32; 3]]>> = (0..cuts.len()).map(|_| None).collect();
        for (slot, &k) in order.iter().enumerate() {
            mine[k] = views[slot].take();
        }
        let mut it = mine.into_iter();
        let items: Vec<_> = orders
            .iter()
            .map(|o| (o, it.next().flatten(), it.next().flatten()))
            .collect();
        crate::par::run_parts(&ps, items, |_, _, ((on, off), con, coff)| {
            let mut p = Program {
                cnt: Vec::with_capacity(on.len()),
                inv: Vec::with_capacity(on.len()),
                nbr: Vec::new(),
                lonely: 0,
            };
            let con = con.unwrap_or_default();
            for (j, &v) in on.iter().enumerate() {
                let v = v as usize;
                let c = cnt[v];
                p.cnt.push(c);
                p.inv.push(div(1.0, (c + 1) as f32));
                let mut lone = false;
                p.nbr.extend(nbrs_of(v).map(|&x| {
                    lone |= cnt[x as usize] == 0;
                    pos_of[x as usize]
                }));
                p.lonely += usize::from(lone);
                let w = &verts[v];
                con[j] = [w.dx, w.dy, w.dz];
            }
            let coff = coff.unwrap_or_default();
            for (j, &v) in off.iter().enumerate() {
                let w = &verts[v as usize];
                coff[j] = [w.dx, w.dy, w.dz];
            }
            p
        })
    };
    let lonely: usize = programs.iter().map(|p| p.lonely).sum();
    if lonely > 0 {
        g.notices.add(
            &FS_379,
            format!("MRISaverageGradients: {lonely} vertices have an unripped neighbour whose own neighbours are all ripped; averaged with it (FreeSurfer leaves it out of their lists and reads other vertices' neighbours)"),
        );
    }
    let mut next = cur.clone();
    // the parts' places in the new numbering (the vertices that change)
    let tops_new: Vec<(usize, usize)> = orders
        .iter()
        .zip(&bases)
        .map(|(o, &(a, _))| (a, a + o.0.len()))
        .collect();
    // relay 70 of track D: each pass on the run's threads in contiguous parts of the vertices, as
    // FreeSurfer's OpenMP loop over its chunks; a vertex reads only the previous pass, so each
    // pass is the one thread's at any count. Relay 73: on several threads, each part's thread
    // runs every pass and the parts meet after each (`par::run_parts_barrier`), the two buffers
    // shared as atomic words (plain loads and stores: the meeting orders them)
    if tops_new.len() > 1 && num_avgs > 1 {
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
        let words = |v: &[[f32; 3]]| -> Vec<AtomicU32> {
            v.iter()
                .flat_map(|c| c.iter().map(|x| AtomicU32::new(x.to_bits())))
                .collect()
        };
        let bufs = [words(&cur), words(&cur)];
        let bufs = &bufs;
        crate::par::run_parts_barrier(
            &tops_new,
            programs.iter().collect(),
            |_, lo, _, p, barrier| {
                for pass in 0..num_avgs as usize {
                    let (src, dst) = (&bufs[pass % 2], &bufs[1 - pass % 2]);
                    let ld = |i: usize| f32::from_bits(src[i].load(Relaxed));
                    let mut k = 0usize;
                    for (e, (&c, &r)) in p.cnt.iter().zip(&p.inv).enumerate() {
                        let l = &p.nbr[k..k + c as usize];
                        k += c as usize;
                        let me = 3 * (lo + e);
                        let own = [ld(me), ld(me + 1), ld(me + 2)];
                        let (mut d0, mut d1, mut d2) = (own[0], own[1], own[2]);
                        for &x in l {
                            let j = 3 * x as usize;
                            d0 += ld(j);
                            d1 += ld(j + 1);
                            d2 += ld(j + 2);
                        }
                        let mut o = [d0 * r, d1 * r, d2 * r];
                        if (o[0] + o[1] + o[2]).is_nan() {
                            for k in 0..3 {
                                if o[k].is_nan() {
                                    let mut e = own[k];
                                    for &x in l {
                                        e = add(e, ld(3 * x as usize + k));
                                    }
                                    o[k] = mul(e, r);
                                }
                            }
                        }
                        for k in 0..3 {
                            dst[me + k].store(o[k].to_bits(), Relaxed);
                        }
                    }
                    barrier.wait();
                }
            },
        );
        let last = &bufs[num_avgs as usize % 2];
        for (e, c) in cur[..active].iter_mut().enumerate() {
            for k in 0..3 {
                c[k] = f32::from_bits(last[3 * e + k].load(Relaxed));
            }
        }
    } else {
        for _ in 0..num_avgs {
            let views: Vec<_> = crate::par::cut(&mut next[..active], &tops_new)
                .into_iter()
                .zip(programs.iter())
                .collect();
            let cur_r = &cur;
            crate::par::run_parts(&tops_new, views, |lo, _, (out, p)| {
                let mut k = 0usize;
                for (e, (&c, &r)) in p.cnt.iter().zip(&p.inv).enumerate() {
                    let l = &p.nbr[k..k + c as usize];
                    k += c as usize;
                    // plain arithmetic first (relay 70 of track D, speed): the same operations in
                    // the same order give the same bits unless a NaN arises, and a NaN in a sum
                    // reaches its product (a sum or product with a NaN is a NaN), so only a NaN
                    // result is computed again with SSE's NaN rules
                    let own = cur_r[lo + e];
                    let (mut d0, mut d1, mut d2) = (own[0], own[1], own[2]);
                    for &x in l {
                        let c = &cur_r[x as usize];
                        d0 += c[0];
                        d1 += c[1];
                        d2 += c[2];
                    }
                    let mut o = [d0 * r, d1 * r, d2 * r];
                    // one test for the three: a NaN in any makes the sum a NaN (a sum that is a
                    // NaN without one, of infinities, only recomputes the same values)
                    if (o[0] + o[1] + o[2]).is_nan() {
                        for k in 0..3 {
                            if o[k].is_nan() {
                                let mut e = own[k];
                                for &x in l {
                                    e = add(e, cur_r[x as usize][k]);
                                }
                                o[k] = mul(e, r);
                            }
                        }
                    }
                    out[e] = o;
                }
            });
            std::mem::swap(&mut cur, &mut next);
        }
    }
    if n > 0 {
        let cur = &cur;
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        let views = crate::par::cut(verts, &ps);
        crate::par::run_parts(&ps, views, |lo, _, vs| {
            for (k, v) in vs.iter_mut().enumerate() {
                if cnt[lo + k] > 0 {
                    let c = cur[pos_of[lo + k] as usize];
                    [v.dx, v.dy, v.dz] = [c[0], c[1], c[2]];
                }
            }
        });
    }
    if let Some(d) = diag {
        let v = mris.vertex(d);
        let dot = add(add(mul(v.nx, v.dx), mul(v.ny, v.dy)), mul(v.nz, v.dz));
        let f = |x: f32, p: usize| fmt_f(f64::from(x), 2, p);
        let _ = writeln!(
            io.out,
            " after dot = {} D = ({}, {}, {}), N = ({}, {}, {})",
            f(dot, 2),
            f(v.dx, 2),
            f(v.dy, 2),
            f(v.dz, 2),
            f(v.nx, 1),
            f(v.ny, 1),
            f(v.nz, 1)
        );
    }
    NO_ERROR
}

/// `MRISaverageGradientsFast(mris, num_avgs)` (the official build never takes it in
/// `MRISaverageGradients`): `num_avgs` passes in which each unripped vertex takes `(d + d1 + ... +
/// dk) / (k + 1)` of its own and its unripped neighbours' gradients from the previous pass (the
/// sum and quotient in `float`); at the end each unripped vertex's `tdx`, `tdy`, `tdz` copy its
/// gradient. With `Gdiag_no` above 0 and `DIAG_VERBOSE`, `MRISaverageGradientsFast()` first.
pub fn average_gradients_fast(g: &mut Globals, io: &mut Io, mris: &mut Mris, num_avgs: i32) -> i32 {
    if g.gdiag_no > 0 && verbose_on(g) {
        let _ = writeln!(io.out, "MRISaverageGradientsFast()");
    }
    let n = nverts(mris);
    let lists: Vec<Option<Vec<usize>>> = (0..n)
        .map(|vno| {
            (mris.vertex(vno).ripflag == 0).then(|| {
                neighbours(mris, vno)
                    .into_iter()
                    .filter(|&x| mris.vertex(x).ripflag == 0)
                    .collect()
            })
        })
        .collect();
    for _ in 0..num_avgs {
        let mut t: Vec<[f32; 3]> = vec![[0.0; 3]; n];
        for (vno, list) in lists.iter().enumerate() {
            let Some(nb) = list else { continue };
            let v = mris.vertex(vno);
            let mut s = [v.dx, v.dy, v.dz];
            for &x in nb {
                let vn = mris.vertex(x);
                s[0] = add(s[0], vn.dx);
                s[1] = add(s[1], vn.dy);
                s[2] = add(s[2], vn.dz);
            }
            let num = (nb.len() + 1) as f32;
            t[vno] = [div(s[0], num), div(s[1], num), div(s[2], num)];
        }
        for (vno, list) in lists.iter().enumerate() {
            if list.is_some() {
                let v = mris.vertex_mut(vno);
                [v.dx, v.dy, v.dz] = t[vno];
            }
        }
    }
    for (vno, list) in lists.iter().enumerate() {
        if list.is_some() {
            let v = mris.vertex_mut(vno);
            (v.tdx, v.tdy, v.tdz) = (v.dx, v.dy, v.dz);
        }
    }
    NO_ERROR
}

/// `mrisAverageSignedGradients(mris, num_avgs)`: `num_avgs` passes in which each unripped vertex
/// takes the mean of its own gradient and those of its unripped neighbours (the first `vnum`)
/// whose gradient's dot product with its own (`float`) is not below 0: the sums in `double`,
/// divided by the count, kept in `tdx`, `tdy`, `tdz` and then copied into `dx`, `dy`, `dz`. With
/// `Gdiag_no` 0 or more, `before averaging dot = %2.2f ` and ` after dot = %2.2f (%2.3f, %2.3f,
/// %2.3f)` of that vertex (standard output). Nothing for `num_avgs` 0 or less.
pub fn average_signed_gradients(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    num_avgs: i32,
) -> i32 {
    if num_avgs <= 0 {
        return NO_ERROR;
    }
    let diag = diag_vertex(g, mris);
    if let Some(d) = diag {
        let v = mris.vertex(d);
        let dot = add(add(mul(v.dx, v.nx), mul(v.dy, v.ny)), mul(v.dz, v.nz));
        let _ = write!(
            io.out,
            "before averaging dot = {} ",
            fmt_f(f64::from(dot), 2, 2)
        );
    }
    let n = nverts(mris);
    for _ in 0..num_avgs {
        for vno in 0..n {
            if mris.vertex(vno).ripflag != 0 {
                continue;
            }
            let v = mris.vertex(vno);
            let own = [v.dx, v.dy, v.dz];
            let mut d = [f64::from(v.dx), f64::from(v.dy), f64::from(v.dz)];
            let mut num = 0i32;
            for x in neighbours(mris, vno) {
                let vn = mris.vertex(x);
                if vn.ripflag != 0 {
                    continue;
                }
                let dot = add(
                    add(mul(own[0], vn.dx), mul(own[1], vn.dy)),
                    mul(own[2], vn.dz),
                );
                if dot < 0.0 {
                    continue;
                }
                num += 1;
                d[0] = add64(d[0], f64::from(vn.dx));
                d[1] = add64(d[1], f64::from(vn.dy));
                d[2] = add64(d[2], f64::from(vn.dz));
            }
            num += 1;
            let c = f64::from(num as f32);
            let v = mris.vertex_mut(vno);
            v.tdx = div64(d[0], c) as f32;
            v.tdy = div64(d[1], c) as f32;
            v.tdz = div64(d[2], c) as f32;
        }
        for vno in 0..n {
            let v = mris.vertex_mut(vno);
            if v.ripflag != 0 {
                continue;
            }
            (v.dx, v.dy, v.dz) = (v.tdx, v.tdy, v.tdz);
        }
    }
    if let Some(d) = diag {
        let v = mris.vertex(d);
        let dot = add(add(mul(v.nx, v.dx), mul(v.ny, v.dy)), mul(v.nz, v.dz));
        let _ = writeln!(
            io.out,
            " after dot = {} ({}, {}, {})",
            fmt_f(f64::from(dot), 2, 2),
            fmt_f(f64::from(v.dx), 2, 3),
            fmt_f(f64::from(v.dy), 2, 3),
            fmt_f(f64::from(v.dz), 2, 3)
        );
    }
    NO_ERROR
}
