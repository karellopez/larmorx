// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Every vertex's neighbours within two or three hops at once (relay 82 of track D, speed;
//! larmorx's own code): what [`crate::nbhd`]'s translation of `MRISfindNeighborsAtVertex_new`
//! finds and keeps for each vertex when it is asked for all of them, from the 1-hop lists in one
//! array ([`Ring`]) and on several threads. A vertex's search reads only other vertices' 1-hop
//! lists, which no search changes, so the order of the vertices changes nothing.

use larmorx_core::thinlist::ThinList;

use crate::cols::Ring;
use crate::mris::Mris;
use crate::nbhd::MAX_NEIGHBORS;
use crate::{dist, par, topology};

/// Every vertex's 1-hop list again in a row of [`ROW`] places, for the searches that go through
/// most of them many times: a list's length changes from vertex to vertex and cannot be guessed, a
/// row's does not. The places after a list hold the vertex itself, which its neighbours' searches
/// have always seen already. A longer list has its first places only ([`Ring`] has it whole).
#[derive(Default)]
pub(crate) struct Rows(Vec<[i32; ROW]>);

/// The places of a row: 6 neighbours is the mean of a closed surface, more than 8 are rare.
const ROW: usize = 8;

impl Rows {
    pub(crate) fn of(threads: usize, ring: &Ring) -> Rows {
        let n = ring.off.len() - 1;
        let mut rows = vec![[0i32; ROW]; n];
        let ps = par::parts(threads, n);
        par::run_parts(&ps, par::cut(&mut rows, &ps), |lo, _, out| {
            for (k, r) in out.iter_mut().enumerate() {
                let list = ring.list(lo + k);
                *r = [(lo + k) as i32; ROW];
                let m = list.len().min(ROW);
                r[..m].copy_from_slice(&list[..m]);
            }
        });
        Rows(rows)
    }
}

/// One thread's search: the vertices found for the present one, and which vertices it has seen.
pub(crate) struct Search {
    /// `seen[v] == turn`: `v` is the present vertex or in its list.
    seen: Vec<u32>,
    turn: u32,
    list: Vec<i32>,
}

/// The most vertices one step of [`Search::rings`] adds before the list's length is looked at: a
/// vertex's 1-hop neighbours (two for each of at most 255 faces), or a row.
const STEP: usize = 512;

impl Search {
    pub(crate) fn new(nvertices: usize) -> Search {
        Search {
            seen: vec![0; nvertices],
            turn: 0,
            list: vec![0; MAX_NEIGHBORS + 1 + STEP],
        }
    }

    /// The vertices within `hops` hops of `vno`, ring by ring, each ring in the order its
    /// vertices are met through the ring before; how many there are within 1, 2 and 3 hops (a
    /// ring not asked for: the count before it). `None`: more than [`MAX_NEIGHBORS`], or a 1-hop
    /// list longer than [`STEP`].
    #[inline]
    pub(crate) fn rings(
        &mut self,
        ring: &Ring,
        rows: &Rows,
        vno: usize,
        hops: usize,
    ) -> Option<(&[i32], [usize; 3])> {
        self.turn = self.turn.wrapping_add(1);
        if self.turn == 0 {
            self.seen.fill(0);
            self.turn = 1;
        }
        let turn = self.turn;
        let first = ring.list(vno);
        if first.len() > STEP {
            return None;
        }
        let seen = &mut self.seen[..];
        seen[vno] = turn;
        self.list[..first.len()].copy_from_slice(first);
        for &v in first {
            seen[v as usize] = turn;
        }
        let mut count = first.len();
        let mut ends = [count; 3];
        let mut from = 0;
        for h in 1..hops {
            let to = count;
            for i in from..to {
                let w = self.list[i] as usize;
                let row = &rows.0[w];
                let room: &mut [i32; ROW] = (&mut self.list[count..count + ROW])
                    .try_into()
                    .expect("a row's places");
                let mut new = 0;
                for &v in row {
                    // written always, kept only when it is new: no branch to guess (at most
                    // `ROW - 1` were kept before)
                    room[new & (ROW - 1)] = v;
                    let s = &mut seen[v as usize];
                    new += usize::from(*s != turn);
                    *s = turn;
                }
                count += new;
                if ring.off[w + 1] - ring.off[w] > ROW as u32 {
                    let more = &ring.list(w)[ROW..];
                    if more.len() > STEP {
                        return None;
                    }
                    for &v in more {
                        if seen[v as usize] != turn {
                            seen[v as usize] = turn;
                            self.list[count] = v;
                            count += 1;
                        }
                    }
                }
                if count > MAX_NEIGHBORS {
                    return None;
                }
            }
            from = to;
            ends[h..].fill(count);
        }
        if count > MAX_NEIGHBORS {
            return None;
        }
        Some((&self.list[..count], ends))
    }
}

/// `MRISfindNeighborsAtVertex(mris, vno, nsize, ...)` for every vertex, each vertex's rings kept in
/// it: its list, `v2num` (and `v3num`), `nsizeMax`, `nsizeMaxClock`, `vtotal`, and its distances'
/// room (`MRISgrowDist`). `false`, nothing changed: a surface this search is not for (a ripped
/// vertex, a vertex whose rings are known already or that has none, a list with a number that is
/// no vertex, more neighbours than the search's lists hold): [`crate::nbhd`]'s own loop then does
/// it, with its messages.
pub(crate) fn find_all(threads: usize, mris: &mut Mris, nsize: usize) -> bool {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    if !(2..=3).contains(&nsize) {
        return false;
    }
    let (Some(tops), Some(verts)) = (&mris.vertices_topology, &mris.vertices) else {
        return false;
    };
    let storage_fits = mris.dist_storage.as_ref().is_some_and(|s| s.len() >= n);
    if tops.len() < n || verts.len() < n || !storage_fits {
        return false;
    }
    if tops[..n].iter().any(|t| t.nsizeMax != 1 || t.nsizeCur > 1)
        || verts[..n].iter().any(|v| v.ripflag != 0)
    {
        return false;
    }
    let Some(ring) = Ring::of(mris) else {
        return false;
    };
    if ring
        .nbr
        .iter()
        .any(|&v| usize::try_from(v).map_or(true, |v| v >= n))
    {
        return false;
    }
    let rows = Rows::of(threads, &ring);
    let ps = par::parts(threads, n);
    // every list first: a surface that has too long a one is left as it was
    /// A part's lists one after another, and where each vertex's rings end in its own.
    type Lists = (Vec<i32>, Vec<[u16; 3]>);
    let found: Vec<Option<Lists>> = par::run_parts(&ps, ps.clone(), |lo, hi, _| {
        let mut search = Search::new(n);
        let mut lists = Vec::with_capacity((hi - lo) * 20);
        let mut ends = Vec::with_capacity(hi - lo);
        for vno in lo..hi {
            let (list, e) = search.rings(&ring, &rows, vno, nsize)?;
            lists.extend_from_slice(list);
            ends.push(e.map(|x| x as u16));
        }
        Some((lists, ends))
    });
    if found.iter().any(Option::is_none) {
        return false;
    }
    let clock = mris.nsizeMaxClock;
    let Mris {
        vertices,
        vertices_topology,
        dist_storage,
        ..
    } = &mut *mris;
    let items: Vec<_> = par::cut(&mut vertices.as_mut().expect("checked")[..n], &ps)
        .into_iter()
        .zip(par::cut(
            &mut vertices_topology.as_mut().expect("checked")[..n],
            &ps,
        ))
        .zip(par::cut(
            &mut dist_storage.as_mut().expect("checked")[..n],
            &ps,
        ))
        .zip(found.into_iter().flatten())
        .collect();
    let set = par::run_parts(&ps, items, |_, _, (((vs, ts), st), (lists, ends))| {
        let mut set = false;
        let mut at = 0;
        for (k, e) in ends.iter().enumerate() {
            let e = e.map(usize::from);
            let list = &lists[at..at + e[2]];
            at += e[2];
            let t = &mut ts[k];
            // `resizeVertexV`: a list of no neighbour is left as it is; the distances, where the
            // vertex has them, get the list's room
            if !list.is_empty() {
                t.v = Some(ThinList::from_slice(list));
            }
            if vs[k].dist.is_some() {
                let needed = topology::vsize_of(t).max(e[2] as i32);
                set |= dist::change_parts(
                    &mut vs[k],
                    Some(&mut st[k]),
                    false,
                    i32::from(t.vtotal),
                    needed,
                );
            }
            t.v2num = e[1] as i16;
            if nsize == 3 {
                t.v3num = e[2] as i16;
            }
            t.nsizeMax = nsize as u8;
            t.nsizeMaxClock = clock;
            t.vtotal = if t.nsizeCur == 0 { 0 } else { t.vnum };
        }
        set
    });
    if set.contains(&true) {
        mris.dist_alloced_flags |= 1;
    }
    true
}
