// SPDX-License-Identifier: Apache-2.0
//! `mris_curvature`: how a surface bends at every vertex, its Gaussian and its mean curvature (`specs/freesurfer-mris-curvature.md`,
//! `specs/mris_curvature.md`). FreeSurfer's files to the last bit, for recon-all's two calls a hemisphere and every other.
//!
//! [`lists`] finds the neighbours each vertex is fitted to, [`larmorx_fs_surf::fundamental`] the curvatures, [`cut`] takes their extremes
//! away; the rest is a number a vertex, chosen, averaged, normalized and written.

pub(crate) mod cut;
mod family;
pub(crate) mod lists;
mod options;
mod sampled;

use larmorx_core::defects::{FS_976, FS_1604, FS_1605, FS_1606, FS_1607, FS_2260, FS_2261};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::fundamental::{Ask, Curvatures};
use larmorx_fs_surf::rings::ALL;
use larmorx_fs_surf::shape::{Four, Shape, form, fours};
use larmorx_fs_surf::threads::{filled, team};
use larmorx_fs_surf::{Surface, names, patch, positions, read, values};

use lists::{Lists, Refused};
pub(crate) use options::atol;
use options::{Call, HELP, Kind, Options, ended, failed, parse};

const PROGRAM: &str = "mris_curvature";

pub(crate) fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

/// `-distance` lists this many neighbours at most.
const MOST: usize = 5000;
/// FreeSurfer's names have room for this many bytes.
const ROOM: usize = 1024;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    // C:start
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let args = left.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    let (o, name) = match parse(p, args)? {
        Call::Surface(o, name) => (o, name),
        Call::Family(f) => return family::run(p, &f),
    };
    let threads = p.io_threads().max(1);
    team(threads, || curvature(p, &o, name, threads))
}

fn curvature(p: &mut Process, o: &Options, name: &[u8], threads: usize) -> Result<i32, Stop> {
    let mut name = name;
    if name.len() >= ROOM {
        p.put_err(b"main: Truncation on line 125\n");
        name = &name[..ROOM - 1];
    }
    // (at the system's own separator too)
    let (folder, last) = (names::folder(name), names::last_part(name));
    let Some(dot) = last.iter().position(|&b| b == b'.') else {
        // (FreeSurfer's message holds memory)
        p.note(&FS_1605, "the name told");
        let shown = if p.mode().reproduce() { b"" } else { last };
        return Err(failed(
            p,
            codes::BAD_PARM,
            &[b"could not scan hemisphere from '", shown, b"'"],
        ));
    };
    // (the hemisphere: the two letters before the first dot)
    let side = &last[dot.saturating_sub(2)..dot];
    let whole = if o.patch {
        if dot < 2 {
            p.note(&FS_1606, "the part before the dot");
        }
        [folder, b"/", side, b".orig"].concat()
    } else {
        name.to_vec()
    };
    let Some(surface) = read::mris_read(p, &whole, true)? else {
        let t = b"could not read surface file ";
        return Err(failed(p, codes::NO_FILE, &[t, name]));
    };
    // C:read
    let mut s = Shape::measured(p, &surface, threads)?;
    if o.patch && patch::read_patch(p, &surface, &mut s, name)? != 0 {
        let t = b"could not read patch file ";
        return Err(failed(p, codes::NO_FILE, &[t, name]));
    }
    // C:shape
    s.set_hops(p, o.hops)?;
    let mut lists = neighbours(p, &s, o, threads)?;
    if o.within > 0.0 {
        let name = [folder, b"/", side, b".sphere"].concat();
        // (those drawn are not in the lists any more: observed)
        lists = on_the_sphere(p, &mut s, &surface, &name, o.within)?;
    }
    // C:lists
    let stem = [folder, b"/", last, &o.suffix].concat();
    if let Some(map) = &o.map {
        let mut run = Run::new(o, s, &surface, stem);
        run.sampled(p, map)?;
        p.put_out(b"mris_curvature done.\n");
        return Ok(0);
    }
    let bends = cut::curvatures(p, &s, &lists, o.share)?;
    // C:fit
    tell(p, &s, &bends);
    let mut run = Run::new(o, s, &surface, stem);
    if o.kinds.contains(&Kind::Stretch) {
        run.lists = lists;
    } else {
        drop(lists);
    }
    for kind in [
        Kind::Difference,
        Kind::Ratio,
        Kind::Contrast,
        Kind::Negative,
        Kind::Most,
        Kind::Least,
        Kind::Stretch,
    ] {
        if o.kinds.contains(&kind) {
            run.kind(p, kind, &bends)?;
        }
    }
    if o.write {
        run.both(p, &bends, &[last, &o.suffix].concat())?;
    }
    // C:rest
    // C:end
    p.put_out(b"mris_curvature done.\n");
    Ok(0)
}

/// The curvatures over the neighbours in use.
pub(crate) fn curvatures(p: &mut Process, s: &Shape) -> Result<Curvatures, Stop> {
    let near = |v: usize| s.rings.within(v, s.rings.used(v));
    s.curvatures_over(p, &near, Ask::default())
}

/// The lists the curvatures are fitted to.
fn neighbours(p: &mut Process, s: &Shape, o: &Options, threads: usize) -> Result<Lists, Stop> {
    let Some([far, count]) = o.sampled.filter(|[far, _]| *far != 0) else {
        return Ok(Lists::of_rings(s, s.hops as u8));
    };
    if far >= 100 {
        let t = b"MRISsampleDistances: temporaries are too small";
        return Err(ended(p, codes::OUT_OF_BOUNDS, t));
    }
    let hops = s.rings.known(0);
    if count == 0 || far < 0 {
        return Ok(Lists::of_rings(s, hops));
    }
    let refused = |p: &mut Process, own: usize, vertex: usize| -> Stop {
        p.note(
            &FS_976,
            "the sampling refused (FreeSurfer reads and writes outside a vertex's list)",
        );
        let sum = i64::from(far) * i64::from(count);
        let t = format!(
            "MRISsampleDistances: cannot sample {sum} neighbours beside the {own} of vertex {vertex}"
        );
        ended(p, codes::BAD_PARM, t.as_bytes())
    };
    if count < 0 {
        return Err(refused(p, s.rings.within(0, hops).len(), 0));
    }
    // (a distance of 0, to a vertex in the same place or to one that was taken out, of which FreeSurfer says a lot)
    let none = |v: usize| {
        let mut near = s.rings.within(v, hops).iter().map(|&w| w as usize);
        !s.is_ripped(v) && near.any(|w| s.is_ripped(w) || s.at[w][..3] == s.at[v][..3])
    };
    if filled(threads, s.vertices(), none).contains(&true) {
        let mut s = s.clone();
        s.sample_at_each_distance(p, far, count)?;
        return Ok(Lists::of_rings(&s, ALL));
    }
    let ahead = p.numbers_ahead()?;
    let (rings, count) = (far as usize, count as usize);
    match lists::sampled(s, hops, rings, count, ahead, threads) {
        Ok(lists) => Ok(lists),
        Err(Refused::Lists { own, vertex }) => Err(refused(p, own, vertex)),
        Err(Refused::Walk) => {
            let t = b"MRISsampleDistances: too many neighbors";
            Err(ended(p, codes::BAD_PARM, t))
        }
    }
}

/// `-distance`: each list grown, edge by edge, by every vertex closer than `within` on the sphere beside the surface, which is scaled to the
/// surface's area.
fn on_the_sphere(
    p: &mut Process,
    s: &mut Shape,
    surface: &Surface,
    name: &[u8],
    within: f32,
) -> Result<Lists, Stop> {
    let mut sphere = surface.clone();
    p.gerror = 0;
    let read = positions::read_vertex_positions(p, &mut sphere, name)? == 0;
    // (a file that is not there is no error to FreeSurfer: every vertex then lies at the origin)
    let nowhere = !read && p.gerror == 0;
    if nowhere {
        let reproduce = p.mode().reproduce();
        let how = if reproduce {
            "FreeSurfer's neighbours"
        } else {
            "refused"
        };
        p.note(&FS_2261, how);
    }
    if !read && !(nowhere && p.mode().reproduce()) {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not read canonical coordinates from ?h.sphere"],
        ));
    }
    let (own, area) = (s.at.clone(), s.totals.area);
    s.place(if read {
        fours(&sphere.position)
    } else {
        vec![[0.0; 4]; own.len()]
    });
    s.measure(p)?;
    s.scale_around_centre([(area / s.totals.area).sqrt(); 3]);
    let at = s.at.clone();
    s.place(own);
    s.measure(p)?;
    let mut grown = Lists::default();
    grown.start.push(0);
    let mut met = vec![u32::MAX; s.vertices()];
    let mut told = false;
    let rings = &s.rings;
    for v in 0..s.vertices() {
        let first = grown.items.len();
        if !s.is_ripped(v) {
            let near = rings.within(v, rings.known(v));
            grown.items.extend_from_slice(near);
            near.iter().for_each(|&w| met[w as usize] = v as u32);
            let mut i = first;
            'grow: while i < grown.items.len() {
                for &w in rings.within(grown.items[i] as usize, 1) {
                    if met[w as usize] == v as u32 {
                        continue;
                    }
                    let (a, b) = (&at[v], &at[w as usize]);
                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < within {
                        met[w as usize] = v as u32;
                        grown.items.push(w);
                        if grown.items.len() - first >= MOST {
                            if !told {
                                p.put_out(
                                    format!("max nbrs {MOST} exceeded at vertex {v}\n").as_bytes(),
                                );
                                told = true;
                            }
                            p.note(&FS_1604, "the list ends there");
                            break 'grow;
                        }
                    }
                }
                i += 1;
            }
        }
        grown.start.push(grown.items.len() as u32);
    }
    Ok(grown)
}

/// The integral, the indices and the variation.
fn tell(p: &mut Process, s: &Shape, c: &Curvatures) {
    const ALL: f64 = 4.0 * std::f64::consts::PI;
    let handles = p.nint(1.0 - c.gauss_total / ALL);
    let one = |f: &str, v: f64| text(f, v);
    p.put_err(
        format!(
            "total integrated curvature = {}*4pi ({}) --> {handles} handles\n",
            one("%2.3f", f64::from((c.gauss_total / ALL) as f32)),
            one("%2.3f", f64::from(c.gauss_total as f32))
        )
        .as_bytes(),
    );
    let (mut ici, mut fi, mut variation) = (0f64, 0f64, 0f64);
    for v in (0..s.vertices()).filter(|&v| !s.is_ripped(v)) {
        let area = f64::from(s.area[v]);
        let (k1, k2) = (c.first[v], c.second[v]);
        if c.gauss[v] > 0.0 {
            ici += f64::from(c.gauss[v]) * area;
        }
        let (a, b) = (f64::from(k1.abs()), f64::from(k2.abs()));
        fi += (area * a) * (a - b);
        variation += f64::from(k1 * k1 + k2 * k2) * area;
        if !variation.is_finite() {
            p.error_printf(
                codes::BAD_PARM,
                format!("curvature at vertex {v} is not finite!\n").as_bytes(),
            );
        }
    }
    p.put_err(
        format!(
            "ICI = {}, FI = {}, variation={}\n",
            one("%2.1f", ici / ALL),
            one("%2.1f", fi / ALL),
            one("%2.3f", variation)
        )
        .as_bytes(),
    );
}

/// `n` averages of a number a vertex over it and its neighbours.
pub(crate) fn average(s: &Shape, v: &mut Vec<f32>, n: i32, threads: usize) {
    for _ in 0..n {
        let was = std::mem::take(v);
        *v = filled(threads, was.len(), |i| {
            if s.is_ripped(i) {
                return was[i];
            }
            let (mut sum, mut n) = (was[i], 0f32);
            for &w in s.rings.within(i, 1) {
                if !s.is_ripped(w as usize) {
                    sum += was[w as usize];
                    n += 1.0;
                }
            }
            sum / (n + 1.0)
        });
    }
}

/// A number a vertex less their mean, or the middle one of them, over their deviation from it, and the line that says both.
pub(crate) fn normalize(p: &mut Process, s: &Shape, v: &mut [f32], median: bool) {
    let there = || (0..v.len()).filter(|&i| !s.is_ripped(i));
    let n = there().count() as f64;
    let (what, middle) = if median {
        let mut sorted = v.to_vec();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        ("median", f64::from(middle))
    } else {
        // (from 0: a sum of nothing but -0 is 0)
        let sum = there().fold(0.0, |s, i| s + f64::from(v[i]));
        ("mean", sse::div64(sum, n))
    };
    let squares: f64 = there()
        .map(|i| {
            let d = f64::from(v[i]) - middle;
            d * d
        })
        .sum();
    // (where all are the same they are no numbers afterwards, with x86-64's sign)
    let spread = sse::sqrt64(sse::div64(squares, n));
    let [a, b] = [middle, spread].map(|x| text("%2.3f", x));
    p.put_out(format!("curvature {what} = {a}, std = {b}\n").as_bytes());
    for (i, x) in v.iter_mut().enumerate() {
        if !s.is_ripped(i) {
            *x = sse::narrow(sse::div64(f64::from(*x) - middle, spread));
        }
    }
}

/// What the outputs need.
struct Run<'a> {
    o: &'a Options,
    s: Shape,
    surface: &'a Surface,
    /// The outputs' names but for their last part.
    stem: Vec<u8>,
    /// The neighbours each vertex was fitted to, for the stretch.
    lists: Lists,
}

impl<'a> Run<'a> {
    fn new(o: &'a Options, s: Shape, surface: &'a Surface, stem: Vec<u8>) -> Run<'a> {
        let lists = Lists::default();
        Run {
            o,
            s,
            surface,
            stem,
            lists,
        }
    }

    fn average(&self, v: &mut Vec<f32>) {
        average(&self.s, v, self.o.averages, self.s.threads);
    }

    fn normalize(&self, p: &mut Process, v: &mut [f32]) {
        if self.o.normalize {
            normalize(p, &self.s, v, self.o.median);
        }
    }

    /// The file one kind goes to; FreeSurfer's names end where its room does.
    fn file(&self, p: &mut Process, last: &[u8], line: u32) -> Vec<u8> {
        let mut name = [&self.stem[..], b".", last].concat();
        if name.len() >= ROOM {
            p.put_err(format!("main: Truncation on line {line}\n").as_bytes());
            name.truncate(ROOM - 1);
        }
        name
    }

    /// Writes a number a vertex; FreeSurfer goes on when it cannot.
    fn write(&self, p: &mut Process, v: &[f32], file: &[u8]) -> Result<(), Stop> {
        if values::write_values(p, self.surface, v, file)? != 0 {
            if p.mode().fix() {
                p.note(&FS_1607, "status 1");
                return Err(Stop::Exit(1));
            }
            p.note(&FS_1607, "status 0 all the same");
        }
        Ok(())
    }

    /// How much farther each vertex's neighbours are than on the `smoothwm` surface beside this one, at most.
    fn stretch(&self, p: &mut Process) -> Result<Vec<f32>, Stop> {
        let mut other = self.surface.clone();
        if positions::read_vertex_positions(p, &mut other, b"smoothwm")? != 0 {
            let t = b"MRISreadOriginalProperties: could not read surface file smoothwm";
            p.error_printf(codes::BAD_FILE, t);
            // (FreeSurfer has no original distances then)
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "FreeSurfer's crash"
            } else {
                "refused"
            };
            p.note(&FS_2260, how);
            return Err(Stop::Exit(if reproduce { 139 } else { 1 }));
        }
        // (a vertex without a normal moves when a surface is measured)
        let place = |p: &mut Process, at: Option<Vec<Four>>| -> Result<Vec<Four>, Stop> {
            let mut s = self.s.clone();
            if let Some(at) = at {
                s.place(at);
                // (the other surface is measured as a patch is: such a vertex moves within a plane)
                s.kind = form::PATCH;
            }
            s.measure(p)?;
            Ok(s.at)
        };
        let was = place(p, Some(fours(&other.position)))?;
        let now = place(p, None)?;
        let far = |at: &[Four], v: usize, w: u32| {
            let (p, q) = (&at[v], &at[w as usize]);
            let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            (d[2] * d[2] + (d[1] * d[1] + d[0] * d[0])).sqrt()
        };
        let most = |v: usize| {
            let near = self.lists.of(v).iter();
            let more = near.map(|&w| far(&now, v, w) - far(&was, v, w));
            more.fold(0f32, |m, d| if d > m { d } else { m })
        };
        let there = |v: usize| if self.s.is_ripped(v) { 0.0 } else { most(v) };
        Ok((0..self.s.vertices()).map(there).collect())
    }

    /// `-param` (§6): the numbers of a map on the sphere at the vertices.
    fn sampled(&mut self, p: &mut Process, name: &[u8]) -> Result<(), Stop> {
        let mut v = sampled::numbers(p, &mut self.s, name, self.o.frame)?;
        self.normalize(p, &mut v);
        let file = self.file(p, b"param", 0);
        p.put_err(&[b"writing parameterized curvature to ", &file[..], b"...\n"].concat());
        self.write(p, &v, &file)?;
        p.put_err(b"done.\n");
        Ok(())
    }

    fn kind(&mut self, p: &mut Process, kind: Kind, c: &Curvatures) -> Result<(), Stop> {
        if kind == Kind::Negative && self.o.patch {
            // (a patch is a plane then)
            self.s.kind = form::PLANE;
            self.s.measure(p)?;
        }
        let (what, last, line): (_, &[u8], _) = match kind {
            Kind::Difference => ("curvature difference", b"diff", 230),
            Kind::Ratio => ("curvature ratio", b"ratio", 246),
            Kind::Contrast => ("curvature contrast", b"contrast", 262),
            Kind::Negative => ("negative vertex curvature", b"neg", 281),
            Kind::Most => ("curvature maxima", b"max", 325),
            Kind::Least => ("curvature minima", b"min", 342),
            Kind::Stretch => ("curvature stretch", b"stretch", 360),
        };
        let (k1, k2) = (&c.first, &c.second);
        let pick = |of: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
            let of = |(v, (&a, &b)): (usize, (&f32, &f32))| {
                if self.s.is_ripped(v) { 0.0 } else { of(a, b) }
            };
            k1.iter().zip(k2).enumerate().map(of).collect()
        };
        let mut v = match kind {
            Kind::Difference => pick(&|a, b| (a - b).abs()),
            Kind::Most => pick(&|a, b| if a.abs() > b.abs() { a } else { b }),
            Kind::Least => pick(&|a, b| if a.abs() > b.abs() { b } else { a }),
            Kind::Ratio => ratio(&self.s, k1, k2),
            Kind::Contrast => contrast(&self.s, k1, k2),
            Kind::Negative => {
                let mut of = vec![0f32; self.s.vertices()];
                for (f, face) in self.s.mesh.faces().iter().enumerate() {
                    if self.s.face[f][3] < 0.0 && !self.s.is_face_ripped(f) {
                        face.iter().for_each(|&v| of[v as usize] = 1.0);
                    }
                }
                (0..of.len())
                    .filter(|&v| self.s.is_ripped(v))
                    .for_each(|v| of[v] = 0.0);
                of
            }
            Kind::Stretch => self.stretch(p)?,
        };
        if kind == Kind::Most {
            let there = || (0..v.len()).filter(|&i| !self.s.is_ripped(i));
            let low = there().fold(100_000f32, |m, i| if v[i] < m { v[i] } else { m });
            let high = there().fold(-100_000f32, |m, i| if v[i] > m { v[i] } else { m });
            let [a, b] = [low, high].map(|x| text("%2.2f", x.into()));
            p.put_out(format!("kmin = {a}, kmax = {b}\n").as_bytes());
        }
        let file = self.file(p, last, line);
        self.average(&mut v);
        p.put_err(&[b"writing ", what.as_bytes(), b" to ", &file, b"...\n"].concat());
        if !matches!(kind, Kind::Difference | Kind::Negative) {
            self.normalize(p, &mut v);
        }
        self.write(p, &v, &file)?;
        if kind == Kind::Negative {
            let faces = self.s.face.iter().enumerate();
            let inside_out = faces.filter(|(f, n)| n[3] < 0.0 && !self.s.is_face_ripped(*f));
            let n = inside_out.count();
            p.put_err(format!("{n} negative triangles\ndone.\n").as_bytes());
            for v in (0..self.s.vertices()).filter(|&v| !self.s.is_ripped(v)) {
                let mut faces = self.s.mesh.corners().of(v).iter();
                if faces.any(|c| !self.s.is_face_ripped(c.face()) && self.s.face[c.face()][3] < 0.0)
                {
                    p.put_out(format!("{v}\n").as_bytes());
                }
            }
            return Ok(());
        }
        p.put_err(b"done.\n");
        Ok(())
    }

    /// The Gaussian and the mean curvature.
    fn both(&mut self, p: &mut Process, c: &Curvatures, name: &[u8]) -> Result<(), Stop> {
        let kind: &[u8] = if self.o.volumes { b".mgz" } else { b"" };
        for (what, letter, of, line) in [
            ("Gaussian", b"K", &c.gauss, 377),
            ("mean", b"H", &c.mean, 401),
        ] {
            let mut v = of.clone();
            if self.o.share > 0.0 {
                cut::cut(p, &self.s, &mut v, self.o.share)?;
            }
            self.average(&mut v);
            let last = [&letter[..], kind].concat();
            let file = self.file(p, &last, line);
            if letter == b"H" {
                p.put_err(b"done.\n");
            }
            p.put_err(
                &[
                    b"writing ",
                    what.as_bytes(),
                    b" curvature to ",
                    &file,
                    b"...\n",
                ]
                .concat(),
            );
            self.normalize(p, &mut v);
            if letter == b"K" {
                // (FreeSurfer writes it twice, once with the numbers' own name: what fails is told twice)
                let one = values::write_values(p, self.surface, &v, &file)?;
                if one != 0 {
                    self.write(p, &v, &file)?;
                }
                continue;
            }
            p.put_out(&[name, b".", &last, b"\n"].concat());
            if values::write_values(p, self.surface, &v, &file)? != 0 {
                return Err(Stop::Exit(1));
            }
        }
        Ok(())
    }
}

/// The greater principal curvature over the other; where that one is none, the smallest or the largest ratio there is.
fn ratio(s: &Shape, k1: &[f32], k2: &[f32]) -> Vec<f32> {
    let none = |v: f32| v.abs() < f32::EPSILON;
    let pair = |v: usize| {
        let (a, b) = (k1[v], k2[v]);
        if a.abs() > b.abs() { (a, b) } else { (b, a) }
    };
    let there = || (0..k1.len()).filter(|&v| !s.is_ripped(v));
    let mut out = vec![0f32; k1.len()];
    let (mut low, mut high) = (10_000f32, -10_000f32);
    for v in there() {
        let (a, b) = pair(v);
        if !none(b) {
            out[v] = (a / b).abs();
            low = if out[v] < low { out[v] } else { low };
            high = if out[v] > high { out[v] } else { high };
        }
    }
    for v in there() {
        let (a, b) = pair(v);
        if none(b) {
            out[v] = if none(a) {
                0.0
            } else if a < 0.0 {
                low
            } else {
                high
            };
        }
    }
    out
}

/// The difference of the principal curvatures over their sum, both counted from the smallest there is.
fn contrast(s: &Shape, k1: &[f32], k2: &[f32]) -> Vec<f32> {
    let there = || (0..k1.len()).filter(|&v| !s.is_ripped(v));
    let least = there()
        .flat_map(|v| [k1[v], k2[v]])
        .fold(10_000f32, |m, k| if k < m { k } else { m });
    let mut out = vec![0f32; k1.len()];
    for v in there() {
        let (a, b) = (k1[v], k2[v]);
        let (a, b) = if a > b { (a, b) } else { (b, a) };
        let (a, b) = (a - least, b - least);
        // (none of both: no number, with x86-64's sign)
        out[v] = sse::div32(a - b, a + b);
    }
    out
}
