// SPDX-License-Identifier: Apache-2.0
//! The probe's `smp` (`specs/freesurfer-surfio.md` §171): a surface read, some steps, every measure. Two settings of
//! larmorx's own, for the same numbers another way: `SURF_THREADS` (the threads) and `SURF_ARRANGED` (the vertices numbered
//! along a curve while the steps run).

use std::sync::Arc;

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::{Curvatures, normalize};
use larmorx_fs_surf::read;
use larmorx_fs_surf::rings::ALL;
use larmorx_fs_surf::shape::{Distances, Four, Shape};

use super::args::{Line, bad};
use super::{Bytes, Folder};

/// A list's bytes, little-endian.
#[derive(Default)]
struct List(Vec<u8>);

impl List {
    fn int(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }
    fn float(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
    fn three(&mut self, v: &Four) {
        v[..3].iter().for_each(|c| self.float(*c));
    }
    fn byte(&mut self, v: i32) {
        self.0.push(v as u8);
    }
}

/// MEASURES.
fn measures(bytes: &Bytes, l: &mut Line, s: &Shape, curvature: &[f32]) {
    let s = &s.restored();
    let n = s.vertices();
    let mark = i32::from(s.distance.values().is_some())
        | i32::from(s.original_distance.values().is_some()) << 1;
    for v in [
        s.kind,
        n as i32,
        s.face.len() as i32,
        s.hops,
        s.hops_known,
        s.distance.hops,
        mark,
    ] {
        l.puti(i64::from(v));
    }
    l.putf(s.mean_neighbours);
    l.putd(s.radius);
    let t = &s.totals;
    for v in [
        t.area,
        t.original_area,
        t.negative_area,
        t.negative_original_area,
    ] {
        l.putf(v);
    }
    for v in [t.vertex_area, t.distance, t.distance_deviation] {
        l.putd(v);
    }
    let b = &s.bounds;
    for k in 0..3 {
        l.putf(b.low[k]);
        l.putf(b.high[k]);
    }
    b.centre.iter().for_each(|c| l.putf(*c));
    let mut lists: [List; 11] = Default::default();
    let [
        flags,
        counts,
        near,
        dist,
        odist,
        faces,
        xyz,
        normal,
        area,
        oarea,
        curv,
    ] = &mut lists;
    let r = &s.rings;
    for (v, &curvature) in curvature.iter().enumerate() {
        for i in [
            i32::from(s.is_ripped(v)),
            i32::from(s.border[v]),
            i32::from(s.inverted[v]),
            i32::from(if r.used(v) == ALL {
                r.known(v)
            } else {
                r.used(v)
            }),
            i32::from(r.known(v)),
        ] {
            flags.byte(i);
        }
        let own = s.mesh.corners().of(v);
        counts.int(own.len() as i32);
        for c in r.counts(v) {
            counts.int(i32::from(c));
        }
        let used = r.places(v, r.used(v));
        counts.int(used.len() as i32);
        r.within(v, r.known(v))
            .iter()
            .for_each(|&w| near.int(w as i32));
        let some = |to: &mut List, d: &Distances| {
            if let Some(x) = d.values().filter(|_| d.has(v)) {
                x[used.clone()].iter().for_each(|&x| to.float(x));
            }
        };
        some(dist, &s.distance);
        some(odist, &s.original_distance);
        for c in own {
            faces.int(c.face() as i32);
            faces.int(c.place() as i32);
        }
        xyz.three(&s.at[v]);
        normal.three(&s.normal[v]);
        area.float(s.area[v]);
        oarea.float(s.original_area[v]);
        curv.float(curvature);
    }
    lists.iter().for_each(|b| bytes.put(l, &b.0));
    let mut lists: [List; 6] = Default::default();
    let [ripped, area, angle, oangle, normal, oarea] = &mut lists;
    for f in 0..s.face.len() {
        ripped.byte(i32::from(s.is_face_ripped(f)));
        area.float(s.face[f][3]);
        for (to, from) in [(&mut *angle, &s.angle), (&mut *oangle, &s.original_angle)] {
            for a in from.as_ref().map_or([0.0; 3], |a| a[f]) {
                to.float(a);
            }
        }
        normal.three(&s.face[f]);
        oarea.float(s.face_original_area[f]);
    }
    lists.iter().for_each(|b| bytes.put(l, &b.0));
}

/// LISTS.
fn lists(bytes: &Bytes, l: &mut Line, s: &Shape) {
    let s = &s.restored();
    let r = &s.rings;
    l.puti(i64::from(s.sampled));
    l.putf(s.mean_neighbours);
    let mut lists: [List; 3] = Default::default();
    let [counts, near, odist] = &mut lists;
    for v in 0..s.vertices() {
        let used = r.places(v, r.used(v));
        counts.int(used.len() as i32);
        r.within(v, r.used(v))
            .iter()
            .for_each(|&w| near.int(w as i32));
        if let Some(x) = s
            .original_distance
            .values()
            .filter(|_| s.original_distance.has(v))
        {
            x[used].iter().for_each(|&x| odist.float(x));
        }
    }
    lists.iter().for_each(|b| bytes.put(l, &b.0));
}

/// The curvatures as the steps left them: the surface's `K`, `H`, `k1`, `k2`, planes and their ranges, and the vertices' `curv`.
struct Bent {
    of: Curvatures,
    curv: Vec<f32>,
    range: [f32; 2],
}

impl Bent {
    fn new(n: usize) -> Bent {
        let none = vec![0.0; n];
        let of = Curvatures {
            first: none.clone(),
            second: none.clone(),
            gauss: none.clone(),
            mean: none.clone(),
            planes: vec![[[0.0; 3]; 2]; n],
            ..Curvatures::default()
        };
        Bent {
            of,
            curv: none,
            range: [0.0; 2],
        }
    }

    /// The surface's least and greatest curvature from the vertices'.
    fn measure(&mut self, s: &Shape) {
        let mut there = (0..self.curv.len()).filter(|&v| !s.is_ripped(v));
        let Some(first) = there.next() else { return };
        self.range = [self.curv[first]; 2];
        for v in there {
            let c = self.curv[v];
            if c < self.range[0] {
                self.range[0] = c;
            }
            if c > self.range[1] {
                self.range[1] = c;
            }
        }
    }
}

/// CURVATURES.
fn curvatures(bytes: &Bytes, l: &mut Line, s: &Shape, b: &Bent) {
    for r in [b.of.gauss_range, b.of.mean_range] {
        r.into_iter().for_each(|v| l.putf(v));
    }
    l.putd(b.of.gauss_total);
    b.range.into_iter().for_each(|v| l.putf(v));
    let mut lists: [List; 4] = Default::default();
    let [four, curv, planes, normal] = &mut lists;
    for v in 0..s.vertices() {
        for c in [&b.of.gauss, &b.of.mean, &b.of.first, &b.of.second] {
            four.float(c[v]);
        }
        curv.float(b.curv[v]);
        let e = b.of.planes[v];
        e.iter().flatten().for_each(|&c| planes.float(c));
        normal.three(&s.normal[v]);
    }
    lists.iter().for_each(|b| bytes.put(l, &b.0));
}

/// A list of positions: little-endian floats x y z per vertex.
fn triples(l: &mut Line, n: usize) -> Vec<Four> {
    let b = l.getx();
    if b.len() != n * 12 {
        bad("three floats per vertex");
    }
    b.as_chunks::<12>()
        .0
        .iter()
        .map(|b| {
            let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            [f(0), f(4), f(8), 0.0]
        })
        .collect()
}

pub(super) fn smp(p: &mut Process, l: &mut Line, bytes: &Bytes) -> Result<(), Stop> {
    let _folder = Folder::enter(l);
    let n = l.getx();
    let tkregister = l.geti() != 0;
    let threads = std::env::var("SURF_THREADS").map_or(1, |t| t.parse().unwrap_or(1));
    let Some((_, mut s)) = read::read_shape(p, &n, tkregister, threads)? else {
        bad("smp: the surface cannot be read");
    };
    let order = std::env::var_os("SURF_ARRANGED").map(|_| {
        let a = s.mesh.arrangement(&s.at);
        Arc::new(a.order.clone())
    });
    if let Some(o) = &order {
        s = s.arranged(o.clone());
    }
    let place = |v: i32| -> usize {
        let v = v as usize;
        order.as_ref().map_or(v, |o| o.new_of()[v] as usize)
    };
    let arranged = |t: Vec<Four>| order.as_ref().map_or(t.clone(), |o| o.arranged(&t));
    let mut bent = Bent::new(s.vertices());
    for _ in 0..l.geti() {
        let op = l.tok().to_owned();
        match op.as_str() {
            "show" => measures(bytes, l, &s, &bent.curv),
            "kind" => s.kind = l.geti(),
            "patch" => s.patch = l.geti() != 0,
            "radius" => s.radius = l.getd(),
            "rip" => {
                let v = place(l.geti());
                s.rip(v);
            }
            "ripf" => {
                let f = l.geti() as usize;
                s.rip_face(f);
            }
            "pos" => {
                let t = triples(l, s.vertices());
                s.place(arranged(t));
            }
            "nsize" => {
                let h = l.geti();
                s.set_hops(p, h)?;
            }
            "reset" => {
                let h = l.geti();
                s.reset_hops(p, h)?;
                l.puti(0);
            }
            "near" => {
                let (v, h, room) = (l.geti(), l.geti(), l.geti());
                let (list, hops) = s.neighbours_within(p, place(v), h, room as usize)?;
                l.puti(list.len() as i64);
                let (mut a, mut b) = (List::default(), List::default());
                for (w, h) in list.into_iter().zip(hops) {
                    a.int(order.as_ref().map_or(w, |o| o.old_of()[w as usize]) as i32);
                    b.int(h);
                }
                bytes.put(l, &a.0);
                bytes.put(l, &b.0);
            }
            "metric" => {
                s.measure(p)?;
                l.puti(0);
            }
            "normals" => {
                s.measure_normals_alone(p);
                l.puti(0);
            }
            "faces" => {
                s.measure_triangles(p);
                l.puti(0);
            }
            "store" => {
                s.store();
                l.puti(0);
            }
            "restore" => {
                s.restore();
                l.puti(0);
            }
            "save" => {
                let k = l.geti();
                s.save(p, k)?;
                l.puti(0);
            }
            "back" => {
                let k = l.geti();
                s.back(p, k)?;
                l.puti(0);
            }
            "setorig" => s.set_original(),
            "odist" => {
                s.measure_original_distances(p)?;
                l.puti(0);
            }
            "dscale" => {
                let by = l.getf();
                s.scale_distances(by);
                l.puti(0);
            }
            "perr" => {
                let e = s.percent_distance_error(p)?;
                l.putd(e);
            }
            "avgpos" => {
                let k = l.geti();
                s.average_positions(k);
                l.puti(0);
            }
            "avgrad" => {
                let t = triples(l, s.vertices());
                let mut t = arranged(t);
                let k = l.geti();
                s.average_steps(&mut t, k);
                l.puti(0);
                let t = order.as_ref().map_or(t.clone(), |o| o.restored(&t));
                let mut b = List::default();
                t.iter().for_each(|t| b.three(t));
                bytes.put(l, &b.0);
            }
            "origin" => {
                let to = [l.getf(), l.getf(), l.getf()];
                s.move_centre(to);
            }
            "centre" => s.move_centre([0.0; 3]),
            "centres" => s.centre_sphere(p)?,
            "scale" => {
                let by = l.getf();
                s.scale_around_centre([by; 3]);
            }
            "rescale" => {
                s.scale_to_original_area(p)?;
                l.puti(0);
            }
            "rotate" => {
                let (a, b, g) = (l.getf(), l.getf(), l.getf());
                s.rotate(p, a, b, g);
            }
            "sphere" => {
                let r = l.getd();
                s.project_onto_sphere(r);
            }
            "meanr" => l.putd(s.mean_radius()),
            "lists" => lists(bytes, l, &s),
            "seed" => {
                let v = l.geti();
                p.set_random_seed(v.into());
            }
            "sampled" => {
                let (n, k) = (l.geti(), l.geti());
                s.sample_at_each_distance(p, n, k)?;
                l.puti(0);
            }
            "samplec" => {
                let n = l.geti();
                let c: Vec<i32> = (0..=n).map(|_| l.geti()).collect();
                s.sample_distances(p, &c, n)?;
                l.puti(0);
            }
            "curvs" => curvatures(bytes, l, &s, &bent),
            "planes" => {
                bent.of.planes = s.tangent_planes();
                l.puti(0);
            }
            "fund" => {
                if let Some(c) = s.curvatures(p)? {
                    bent.of = c;
                }
                l.puti(0);
            }
            "curv" => {
                let b = l.getx();
                let float = |b: &[u8; 4]| f32::from_le_bytes(*b);
                bent.curv = b.as_chunks::<4>().0.iter().map(float).collect();
            }
            "use" => {
                if l.tok() != "mean" {
                    bad("an unknown step");
                }
                bent.curv.clone_from(&bent.of.mean);
                bent.measure(&s);
                l.puti(0);
            }
            "curvnorm" => {
                if l.geti() != 0 {
                    bad("an unknown step");
                }
                normalize(p, &s, &mut bent.curv);
                bent.measure(&s);
                l.puti(0);
            }
            "negf" => l.puti(s.faces_inside_out() as i64),
            "zeroneg" => {
                s.zero_negative_areas();
                l.puti(0);
            }
            _ => bad("an unknown step"),
        }
    }
    measures(bytes, l, &s, &bent.curv);
    Ok(())
}
