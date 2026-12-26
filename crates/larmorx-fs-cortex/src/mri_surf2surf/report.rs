// SPDX-License-Identifier: Apache-2.0
//! What `mri_surf2surf` tells of the way between two surfaces (spec §4), its text dumps and one vertex.

use larmorx_core::defects::{FS_2368, FS_2372};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::{ColorTable, Mri};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Columns, Surface};
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::Options;
use super::output::hits_file;
use crate::mapping::{Mapping, counted};
use crate::mri_vol2surf::{progress, row_like};
use crate::speech::{fail, number, refuse, say, told};

/// The farthest a vertex is found by FreeSurfer's table.
const REACH: f64 = 16.0;

/// One mapping's words.
pub(super) struct Way<'a> {
    /// The vertices of the source and of the target.
    pub sizes: [usize; 2],
    pub o: &'a Options,
}

/// How far two places are: by the table's search (`double`), or, farther than it reaches or without it, by the comparison of all.
fn apart(a: [f32; 3], b: [f32; 3], table: bool) -> f32 {
    let d: [f64; 3] = std::array::from_fn(|k| f64::from(a[k]) - f64::from(b[k]));
    let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if table && far <= REACH {
        return far as f32;
    }
    let [x, y, z] = std::array::from_fn(|k| a[k] - b[k]);
    (x * x + y * y + z * z).sqrt()
}

/// Whether the table's search finds nothing.
fn beyond(a: [f32; 3], b: [f32; 3]) -> bool {
    let d: [f64; 3] = std::array::from_fn(|k| f64::from(a[k]) - f64::from(b[k]));
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > REACH
}

fn place(a: [f32; 3]) -> Vec<u8> {
    let [x, y, z] = a.map(|c| number(f64::from(c)));
    [b"(", &x[..], b",", &y, b",", &z, b")"].concat()
}

impl Way<'_> {
    /// The lines before the first half.
    pub fn begins(&self, p: &mut Process) {
        let o = self.o;
        if o.new_way {
            let [back, jac, hash] = [o.both_ways, o.jacobian, o.table].map(i32::from);
            let text = format!(
                "Using MRISapplyReg()\nMRISapplyReg(): nsurfs = 2, revmap={back}, jac={jac},  hash={hash}\n  Skipping ripped vertices\n"
            );
            p.put_out(text.as_bytes());
            if o.table {
                p.put_out(b"MRISapplyReg: building hash tables (res=16).\n");
            }
            return;
        }
        let (end, name) = match o.jacobian {
            true => (" with Jacobian Correction", "surf2surf_nnfr_jac"),
            false => ("", "surf2surf_nnfr"),
        };
        let text = format!(
            "Using surf2surf_nnfr()\nMapping Source Volume onto Source Subject Surface{end}\n"
        );
        p.put_out(text.as_bytes());
        if o.table {
            p.put_out(format!("{name}: building source hash (res=16).\n").as_bytes());
        }
    }

    /// The lines of the first half.
    pub fn forward(&self, p: &mut Process, source: &Columns, target: &Columns, map: &Mapping) {
        let o = self.o;
        let m = self.sizes[1];
        if o.new_way {
            let far = |t: usize| {
                let (a, s) = (target.at(t), map.from[t]);
                let b = source.at(s as usize);
                beyond(a, b).then_some((a, s, b))
            };
            let last = b" of pair 0 unmapped in hash, using brute force";
            if o.jacobian && o.table {
                for t in (0..m).filter(|&t| far(t).is_some()) {
                    say(p, &[format!("Target vertex {t}").as_bytes(), last]);
                }
            }
            p.put_out(format!("MRISapplyReg: Forward Loop ({m})\n").as_bytes());
            if !o.table {
                p.put_out(&progress(m));
                return;
            }
            for (t, (a, s, b)) in (0..m).filter_map(|t| Some((t, far(t)?))) {
                say(
                    p,
                    &[format!("Target vertex {t} ").as_bytes(), &place(a), last],
                );
                let first = format!("  Source vertex {s} ");
                let last = b" of pair 0 mapped using brute force";
                say(p, &[first.as_bytes(), &place(b), last]);
            }
            return;
        }
        if o.jacobian {
            for k in ["1st", "2nd"] {
                p.put_out(format!("Surf2SurfJac: {k} Forward Loop ({m})\n").as_bytes());
            }
            return;
        }
        p.put_out(format!("Surf2Surf: Forward Loop ({m})\n").as_bytes());
        if !o.table {
            p.put_out(&progress(m));
        }
        p.put_out(b"\n");
    }

    /// The lines before the other half.
    pub fn back(&self, p: &mut Process) {
        let o = self.o;
        let n = self.sizes[0];
        if o.new_way {
            p.put_out(format!("MRISapplyReg: Reverse Loop ({n})\n").as_bytes());
            return;
        }
        let who = ["Surf2Surf", "Surf2SurfJac"][usize::from(o.jacobian)];
        if o.table {
            p.put_out(b"surf2surf_nnfr: building target hash (res=16).\n");
        }
        p.put_out(format!("{who}: Reverse Loop ({n})\n").as_bytes());
    }

    /// The lines after both.
    pub fn ends(&self, p: &mut Process, source: &Columns, target: &Columns, map: &Mapping) {
        let o = self.o;
        let m = self.sizes[1];
        let never = map.source_hits.iter().filter(|&&h| h == 0).count();
        if o.new_way {
            if o.both_ways {
                for &[s, t] in map.given.iter().filter(|_| o.table) {
                    if beyond(source.at(s as usize), target.at(t as usize)) {
                        let text = format!(
                            "Source vertex {s} of pair 0 unmapped in hash, using brute force\n"
                        );
                        p.put_out(text.as_bytes());
                    }
                }
                let hits = map.given.len();
                p.put_out(format!("  Reverse Loop had {hits} hits\n").as_bytes());
            }
            if !o.jacobian {
                let text = format!("MRISapplyReg: Dividing by number of hits ({m})\n");
                p.put_out(text.as_bytes());
            }
            p.put_out(format!("MRISapplyReg: nSrcLost = {never}\n").as_bytes());
            return;
        }
        if o.both_ways {
            let text = format!("Reverse Loop had {} hits\n", map.given.len());
            p.put_out(text.as_bytes());
        }
        if !o.jacobian {
            let text = format!("Surf2Surf: Dividing by number of hits ({m})\n");
            p.put_out(text.as_bytes());
        }
        p.put_out(format!("INFO: nSrcLost = {never}\n").as_bytes());
        if o.jacobian {
            p.put_out(b"surf2surf_nnfr_jac() done\n");
        }
        let (once, _, others, mean) = counted(&map.target_hits);
        let line = format!("nTrg121 = {once:5}, nTrgMulti = {others:5}, MnTrgMultiHits = ");
        say(p, &[line.as_bytes(), &number(mean)]);
        let (once, never, others, mean) = counted(&map.source_hits);
        let line = format!(
            "nSrc121 = {once:5}, nSrcLost = {never:5}, nSrcMulti = {others:5}, MnSrcMultiHits = "
        );
        say(p, &[line.as_bytes(), &number(mean)]);
    }

    /// `--vtxmap`: each target vertex and the source vertex it takes.
    pub fn pairs(
        &self,
        p: &mut Process,
        name: &[u8],
        source: &Columns,
        target: &Columns,
        map: &Mapping,
    ) -> Result<(), Stop> {
        let mut text = Vec::with_capacity(90 * map.from.len());
        let point = |text: &mut Vec<u8>, v: usize, a: [f32; 3]| {
            let [x, y, z] = a.map(|c| sprintf_f64(b"%6.1f", f64::from(c)));
            text.extend_from_slice(format!("{v:6}  (").as_bytes());
            text.extend_from_slice(&[&x[..], b",", &y, b",", &z, b")   "].concat());
        };
        for (t, &s) in map.from.iter().enumerate() {
            let (a, b) = (target.at(t), source.at(s as usize));
            point(&mut text, t, a);
            point(&mut text, s as usize, b);
            let far = f64::from(apart(a, b, self.o.table));
            text.push(b' ');
            text.extend_from_slice(&sprintf_f64(b"%5.4f", far));
            text.push(b'\n');
        }
        if std::fs::write(path_of(name), &text).is_err() {
            return Err(refuse(p, &[b"ERROR: could not open ", name]));
        }
        Ok(())
    }

    /// The same as `--new`'s function writes it where the variable `FS_MRISAPPLYREG_STVPAIR` names a file: without the vertices that
    /// the table's search did not find, and without a word when the file cannot be made.
    pub fn new_pairs(&self, name: &[u8], source: &Columns, target: &Columns, map: &Mapping) {
        let mut text = Vec::with_capacity(70 * map.from.len());
        for (t, &s) in map.from.iter().enumerate() {
            let (a, b) = (source.at(s as usize), target.at(t));
            if self.o.table && beyond(a, b) {
                continue;
            }
            for (v, at, end) in [(s as usize, a, "    "), (t, b, "\n")] {
                text.extend_from_slice(v.to_string().as_bytes());
                for c in at {
                    text.extend_from_slice(&sprintf_f64(b" %8.4f", f64::from(c)));
                }
                text.extend_from_slice(end.as_bytes());
            }
        }
        let _ = std::fs::write(path_of(name), &text);
    }

    /// `--srchits`, `--srcdist`, `--trghits`, `--trgdist` (with `like`'s header and colour table).
    pub fn reports(
        &self,
        p: &mut Process,
        source: &Surface,
        target: &Surface,
        map: &Mapping,
        like: Option<(&Mri, Option<&ColorTable>)>,
    ) -> Result<(), Stop> {
        let o = self.o;
        let floats = |h: &[u32]| h.iter().map(|&h| h as f32).collect::<Vec<f32>>();
        if let Some(name) = &o.source_hits {
            say(p, &[b"INFO: saving source hits to ", name]);
            hits_file(p, &floats(&map.source_hits), name)?;
        }
        let mut far = [Vec::new(), Vec::new()];
        if o.source_distance.is_some() || o.target_distance.is_some() {
            let sums;
            (far, sums) = self.distances(&source.position, &target.position, map);
            let several = map.target_hits.iter().any(|&h| h > 1);
            if o.jacobian
                && several
                && o.target_distance.is_some()
                && told(p, &FS_2372, "the distances' sums", "the distances' means")
            {
                far[1] = sums;
            }
        }
        let [from, to] = far;
        if let Some(name) = &o.source_distance {
            say(p, &[b"INFO: saving source distance to ", name]);
            hits_file(p, &from, name)?;
        }
        if let Some(name) = &o.target_hits {
            say(p, &[b"INFO: saving target hits to ", name]);
            hits_file(p, &floats(&map.target_hits), name)?;
        }
        if let Some(name) = &o.target_distance {
            say(p, &[b"INFO: saving target distance to ", name]);
            let mut m = super::values::row(p, &[&to])?;
            if let Some((values, colours)) = like {
                let voxels = m.voxels.take();
                m = row_like(p, values, to.len() as i32, 1)?;
                (m.voxels, m.ct) = (voxels, colours.cloned());
            }
            if p.write_named(&mut m, name)? != 0 {
                return Err(refuse(p, &[b"ERROR: writing ", name]));
            }
        }
        Ok(())
    }

    /// How far, on average, each vertex is from those it was mapped with (-10: with none); and the target's sums.
    fn distances(
        &self,
        source: &Columns,
        target: &Columns,
        map: &Mapping,
    ) -> ([Vec<f32>; 2], Vec<f32>) {
        let mut from = vec![0f32; self.sizes[0]];
        let mut to = vec![0f32; self.sizes[1]];
        let first = map.from.iter().zip(0..).map(|(&s, t)| [s, t]);
        for [s, t] in first.chain(map.given.iter().copied()) {
            let (s, t) = (s as usize, t as usize);
            let far = apart(target.at(t), source.at(s), self.o.table);
            from[s] += far;
            to[t] += far;
        }
        let sums = to.clone();
        for (v, hits) in [(&mut from, &map.source_hits), (&mut to, &map.target_hits)] {
            for (v, &h) in v.iter_mut().zip(hits) {
                *v = if h == 0 { -10.0 } else { *v / h as f32 };
            }
        }
        ([from, to], sums)
    }
}

/// `--cavtx`: where a vertex of the source's sphere is.
pub(super) fn vertex(p: &mut Process, v: i32, s: &Surface) -> Result<(), Stop> {
    let n = s.position.len();
    if v as usize >= n {
        p.note(&FS_2368, "a vertex the surface does not have: an error");
        let text = format!("ERROR: --cavtx {v}: the surface has {n} vertices");
        return Err(fail(p, &[text.as_bytes()]));
    }
    let [x, y, z] = s.position.at(v as usize).map(|c| number(f64::from(c)));
    let first = format!("cavtx = {v}, srcsurfregfile: ");
    say(p, &[first.as_bytes(), &x, b", ", &y, b", ", &z]);
    Ok(())
}

/// `--srcdump`: the source's sphere as text, a vertex a line with its neighbours (numbers from 1, 0 up to the
/// longest list's length).
pub(super) fn dump_surface(p: &mut Process, s: &Surface, name: &[u8]) {
    say(p, &[b"Dumping surface to ", name]);
    let near = s.mesh.neighbours();
    let longest = near.longest();
    let mut text = Vec::with_capacity(100 * s.position.len());
    for (v, a) in s.position.triples().enumerate() {
        text.extend_from_slice(format!("{:6}  ", v + 1).as_bytes());
        for c in a {
            text.extend_from_slice(&sprintf_f64(b" %8.3f", f64::from(c)));
        }
        let near = near.of(v);
        text.extend_from_slice(format!("{:5}  ", near.len()).as_bytes());
        let numbers = near.iter().map(|&u| u + 1);
        for u in numbers.chain(std::iter::repeat_n(0, longest - near.len())) {
            text.extend_from_slice(format!(" {u:6}").as_bytes());
        }
        text.extend_from_slice(b" \n");
    }
    if std::fs::write(path_of(name), &text).is_err() {
        say(p, &[b"ERROR: cannot open ", name, b" for writing"]);
        return;
    }
    p.put_out(b"Done dumping surface\n");
}

/// `--trgdump`: the vertices whose first value is not 0, as text.
pub(super) fn dump_values(
    p: &mut Process,
    s: &Surface,
    v: &[[u8; 4]],
    name: &[u8],
) -> Result<(), Stop> {
    say(p, &[b"Dumping output to ", name]);
    let near = s.mesh.neighbours();
    let mut text = Vec::new();
    for (k, a) in s.position.triples().enumerate() {
        let x = f32::from_le_bytes(v[k]);
        if x == 0.0 {
            continue;
        }
        text.extend_from_slice(format!("{k:5}  {:2} ", near.of(k).len()).as_bytes());
        for c in a {
            text.extend_from_slice(&sprintf_f64(b" %8.4f", f64::from(c)));
        }
        text.extend_from_slice(&[b"   ", &number(f64::from(x))[..], b"\n"].concat());
    }
    if std::fs::write(path_of(name), &text).is_err() {
        return Err(refuse(p, &[b"ERROR: could not open ", name]));
    }
    Ok(())
}
