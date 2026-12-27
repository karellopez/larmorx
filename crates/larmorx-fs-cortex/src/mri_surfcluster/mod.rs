// SPDX-License-Identifier: Apache-2.0
//! `mri_surfcluster` (`specs/mri_surfcluster.md`): the clusters of a map on a surface, their probabilities, a table of them, maps.
//!
//! [`options`] reads the command line; [`simulations`] are the files that a cluster's probability is counted in, [`chance`] its limits and
//! the theory of random fields; [`table`] is the table. The clusters themselves are the crate's ([`crate::clusters`]). Nearly all the time
//! goes into reading the surface; of the measures that FreeSurfer computes of it only the areas are needed.

mod chance;
mod options;
mod output;
mod simulations;
mod table;

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{
    FS_2377, FS_2382, FS_2383, FS_2386, FS_2387, FS_2390, FS_2391, FS_2392, FS_2393,
};
use larmorx_core::math::Libm;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{add32, add64, div32, div64, mul64, narrow, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::threads::{each, ranges};
use larmorx_fs_surf::{Shape, Surface, read, values};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::annotation::{self, Annotation};
use crate::clusters::{self, Cluster, Range, Sizes};
use crate::files;
use crate::speech::{CRASHED, fail, no_surface, number, refuse, say, told};

use options::Options;

const PROGRAM: &str = "mri_surfcluster";

/// `log10(2)`: from a two-sided test's -log10(p) to a one-sided one's.
const ONE_SIDE: f64 = std::f64::consts::LOG10_2;

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut o = options::parse(p, argv)?;
    options::checked(p, &mut o)?;
    options::settings(p, &o);
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let Some(points) = searched(p, &o)? else {
        return Ok(0);
    };
    let transform = transform(p, &o)?;
    let (surface, annotation) = read_surface(p, &o)?;
    p.put_out(b"Computing metric properties\n");
    let areas = Areas::new(p, &surface, o.halves, threads)?;
    let values = Map::read(p, &o, &surface)?;
    let run = Run {
        o: &o,
        surface,
        annotation,
        areas,
        transform,
        threads,
        failed: false,
        p,
    };
    run.go(values, points)
}

/// The vertices of the label or the mask; none where the mask is empty.
fn searched(p: &mut Process, o: &Options) -> Result<Option<Vec<i32>>, Stop> {
    let mut points = Vec::new();
    if let Some(name) = &o.mask {
        let m = files::whole(p, name)?.ok_or(Stop::Exit(1))?;
        let least = o.mask_threshold as f32;
        let sign = if p.mode().fix() { o.mask_sign } else { 0 };
        let passes = |v: f32| match sign {
            0 => v.abs() > least,
            1 => v > least,
            _ => -v > least,
        };
        let v = files::first_frame(&m);
        let there = (0i32..).zip(&v).filter(|(_, v)| passes(**v));
        points = there.map(|(k, _)| k).collect();
        let n = points.len();
        let text = format!("Found {n} vertices in mask\n");
        p.put_out(text.as_bytes());
        if n == 0 {
            p.put_out(b"No voxels found in mask, so exiting now\n");
            return Ok(None);
        }
        p.put_out(text.as_bytes());
    } else if let Some(name) = &o.label {
        say(p, &[b"Loading clabel ", name, b"."]);
        let Some(label) = files::label(p, None, name)? else {
            return Err(fail(p, &[b"ERROR reading ", name]));
        };
        points = label.points().iter().map(|point| point.vno).collect();
    } else {
        return Ok(Some(points));
    }
    p.put_out(format!("Found {} points in clabel.\n", points.len()).as_bytes());
    Ok(Some(points))
}

/// The subject's transform to Talairach space.
fn transform(p: &mut Process, o: &Options) -> Result<Option<Matrix>, Stop> {
    let Some(subject) = &o.subject else {
        return Ok(None);
    };
    let read = p.devolve_xfm(subject, None, Some(&o.transform))?;
    let m = read.new_object().ok_or(Stop::Exit(1))?;
    p.put_out(b"------------- XFM matrix (RAS2RAS) ---------------\n");
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let folder = b"/mri/transforms/";
    say(p, &[&subjects, b"/", subject, folder, &o.transform]);
    p.matrix_print(Some(false), Some(&m), 5);
    p.put_out(b"----------------------------------------------------\n");
    Ok(Some(m))
}

fn read_surface(p: &mut Process, o: &Options) -> Result<(Surface, Option<Annotation>), Stop> {
    let file = match &o.surface_file {
        Some(f) => f.clone(),
        None => o.file(p, "surf", &o.surface),
    };
    say(p, &[b"Reading source surface ", &file]);
    let Some(surface) = read::mris_read(p, &file, true)? else {
        if o.surface_file.is_some() {
            p.note(&FS_2386, "the file named");
        }
        return Err(no_surface(p, -1, &file)?);
    };
    p.put_out(b"Done reading source surface\n");
    let mut annotation = None;
    if let Some(name) = &o.annotation {
        let file = o.file(p, "label", &[name, &b".annot"[..]].concat());
        say(p, &[b"Reading annotation ", &file]);
        annotation = annotation::read(p, &surface, &file)?;
        let Some(a) = &annotation else {
            return Err(refuse(p, &[b"ERROR: reading ", &file]));
        };
        if a.table.is_some() {
            p.set_atable_from_ctable(a.table.as_ref());
        }
    }
    Ok((surface, annotation))
}

/// The areas of a surface, mm².
struct Areas {
    /// Each vertex's: a third of its faces' (half of them with `--no-fix-vertex-area`).
    own: Vec<f32>,
    whole: f32,
}

impl Areas {
    fn new(p: &mut Process, s: &Surface, halves: bool, threads: usize) -> Result<Areas, Stop> {
        let mut shape = if s.ripped.is_some() {
            Shape::measured(p, s, threads)?
        } else {
            Shape::bare(s.mesh.clone(), fours(&s.position))
        };
        shape.threads = threads;
        let face = shape.measure_face_areas();
        let there = |f: usize| !shape.is_face_ripped(f);
        let mut own = vec![0f32; s.position.len()];
        for (f, corners) in s.mesh.faces().iter().enumerate() {
            if there(f) {
                for &v in corners {
                    own[v as usize] = add32(own[v as usize], face[f]);
                }
            }
        }
        for a in &mut own {
            *a = narrow(div64(widen(*a), if halves { 2.0 } else { 3.0 }));
        }
        let mut whole = 0.0;
        for r in ranges(face.len()) {
            let part = r
                .filter(|&f| there(f))
                .fold(0.0, |sum, f| add64(widen(face[f]), sum));
            whole = add64(whole, part);
        }
        Ok(Areas {
            own,
            whole: narrow(whole),
        })
    }
}

/// The mean distance between neighbouring vertices, mm: every vertex to each of its neighbours, added up in FreeSurfer's parts.
fn mean_distance(p: &mut Process, s: &Surface, threads: usize) -> Result<f64, Stop> {
    let near = s.mesh.neighbours();
    let at = fours(&s.position);
    let mut parts = vec![(0f64, 0usize); s.position.len().min(128)];
    let jobs = parts.iter_mut().zip(ranges(s.position.len())).collect();
    each(threads, jobs, |(part, of): (&mut (f64, usize), _)| {
        for v in of {
            let [x, y, z, _] = at[v];
            for &u in near.of(v) {
                let q = &at[u as usize];
                let [x, y, z] = [x - q[0], y - q[1], z - q[2]];
                part.0 += f64::from((x * x + y * y + z * z).sqrt());
            }
            part.1 += near.of(v).len();
        }
    });
    let (sum, n) = parts.iter().fold((0.0, 0), |t, p| (t.0 + p.0, t.1 + p.1));
    let far = sum / n as f64;
    if s.ripped.is_none() && !far.is_nan() {
        return Ok(far);
    }
    Ok(Shape::measured(p, s, threads)?.totals.distance)
}

/// The map.
struct Map {
    values: Vec<f32>,
    /// The volume they came from, without them.
    header: Option<Mri>,
}

impl Map {
    fn read(p: &mut Process, o: &Options, s: &Surface) -> Result<Map, Stop> {
        p.put_out(b"Loading source values\n");
        let n = s.position.len();
        let name = o.values.clone().unwrap_or_default();
        if o.format.as_deref() == Some(b"curv") {
            let file = o.file(p, "surf", &name);
            say(p, &[b"Reading curvature file ", &file]);
            // (FreeSurfer's program writes out here what it has said, and where it reads such a file as a volume)
            p.flush();
            let mut to = Values::none(n);
            if values::read_values(p, s, &file, &mut to)? != 0 {
                return Err(Stop::Exit(1));
            }
            return Ok(Map {
                values: to.curvature,
                header: None,
            });
        }
        if Options::paint(&o.format) {
            let v = files::vertex_values(p, &name, n)?;
            return Ok(Map {
                values: v.ok_or(Stop::Exit(1))?,
                header: None,
            });
        }
        let named = o.format.as_ref().map(|f| p.string_to_type(f));
        let kind = match named {
            Some(k) if k != ftype::UNKNOWN => k,
            _ => p.mri_identify(&name),
        };
        if kind == ftype::CURV {
            p.flush();
        }
        let Some(mut m) = files::of_kind(p, &name, kind)? else {
            let format = o.format.clone().unwrap_or_default();
            let text: [&[u8]; 4] = [b"ERROR: could not read ", &name, b" as type ", &format];
            return Err(refuse(p, &text));
        };
        let g = &m.geom;
        if g.height != 1 || g.depth != 1 {
            let slices = g.height * g.depth;
            let (all, frames) = (g.width * slices, m.nframes);
            p.put_out(format!("Reshaping {slices}\n").as_bytes());
            let to = p.mri_reshape(&mut m, all, 1, 1, frames)?;
            m = to.ok_or(Stop::Exit(1))?;
        }
        let have = m.geom.width;
        if have as usize != n {
            let text = format!(
                "ERROR: dimension inconsistency in source data\n       Number of surface vertices = {n}\n       Number of value vertices = {have}"
            );
            return Err(fail(p, &[text.as_bytes()]));
        }
        if o.frame >= m.nframes {
            let text = format!(
                "ERROR: desired frame ({}) exceeds number available ({})",
                o.frame, m.nframes
            );
            return Err(refuse(p, &[text.as_bytes()]));
        }
        let values = files::frame(&m, o.frame as usize);
        m.voxels = None;
        Ok(Map {
            values,
            header: Some(m),
        })
    }
}

/// The areas that count: the group's own where the surface has them.
fn counted<'a>(s: &'a Surface, areas: &'a Areas) -> &'a [f32] {
    s.group_vertex_area.as_deref().unwrap_or(&areas.own)
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    surface: Surface,
    annotation: Option<Annotation>,
    areas: Areas,
    transform: Option<Matrix>,
    threads: usize,
    /// An output was not written, and the default says so by its status (FS-2390).
    failed: bool,
}

/// What the search came to, for the table.
struct Found {
    /// The vertices looked at, and their areas.
    vertices: usize,
    area: f32,
    /// The largest and the smallest value, and where.
    most: (f32, usize),
    least: (f32, usize),
    /// The threshold as given, or by the false discovery rate.
    threshold: f64,
}

impl Run<'_> {
    /// Where to look: every vertex, those of the label or mask, or the others.
    fn inside(&mut self, points: &[i32]) -> Result<Vec<bool>, Stop> {
        let o = self.o;
        let n = self.surface.position.len();
        if o.mask.is_none() && o.label.is_none() {
            return Ok(vec![true; n]);
        }
        let mut inside = vec![o.inverse; n];
        for &v in points {
            let Some(k) = usize::try_from(v).ok().and_then(|v| inside.get_mut(v)) else {
                self.p.note(&FS_2387, format!("vertex {v}: an error"));
                self.p.flush();
                let text = format!(
                    "ERROR: vertex {v} of the label or mask is none of the surface's {n} vertices"
                );
                return Err(fail(self.p, &[text.as_bytes()]));
            };
            *k = !o.inverse;
        }
        Ok(inside)
    }

    fn go(mut self, map: Map, points: Vec<i32>) -> Result<i32, Stop> {
        let o = self.o;
        let Map {
            mut values,
            mut header,
        } = map;
        let inside = self.inside(&points)?;
        for (v, _) in values.iter_mut().zip(&inside).filter(|(_, i)| !**i) {
            *v = 0.0;
        }
        let mut found = self.looked_at(&values, &inside);
        if o.vertex_significance.is_some() {
            self.vertex_significance(&values)?;
            // (FreeSurfer's later maps have the header of this one)
            header = None;
        }
        if o.fdr > 0.0 {
            found.threshold = self.by_discovery_rate(&values, &inside)?;
        }
        let [least, most] = self.adjusted(found.threshold);
        self.p.put_out(b"Searching for Clusters ...\n");
        let f = |v: f64| sprintf_f64(b"%f", v);
        let sign = format!("), thsignid={}, minarea=", o.sign);
        let text: [&[u8]; 9] = [
            b"thmin=",
            &f(found.threshold),
            b" (",
            &f(least),
            b"), thmax=",
            &f(o.most),
            b" (",
            &number(most),
            sign.as_bytes(),
        ];
        say(self.p, &[&text.concat(), &f(widen(o.smallest))]);
        let range = Range {
            least: least as f32,
            most: most as f32,
            sign: o.sign,
        };
        let (mut number, mut clusters) = self.grown(&values, range);
        self.places(&mut clusters)?;
        self.chances(&mut clusters, &found)?;
        clusters::sort(&mut clusters);
        let moved = (1..).zip(&clusters).any(|(k, c)| c.number != k);
        let corrected = "the maps numbered as the table";
        if moved && told(self.p, &FS_2377, "the maps keep the first order", corrected) {
            // (from here on a vertex' number is taken for a place in the table)
            for (k, c) in (1..).zip(&mut clusters) {
                c.number = k;
            }
        } else {
            clusters::renumber(&mut number, &mut clusters);
        }
        self.first_chance(&clusters)?;
        let known = o.simulated.is_some() || o.fwhm > 0.0;
        if let Some(most) = o.most_chance.filter(|p| *p > 0.0 && known) {
            let text = crate::speech::number(most);
            say(self.p, &[b"Pruning by CW P-Value ", &text]);
            clusters::prune(self.p, &mut clusters, most, &mut number, &mut values);
        }
        let maps = output::Maps {
            values,
            number,
            header,
        };
        self.written(&clusters, &found, maps)
    }

    /// The values' range over all vertices, the areas looked at.
    fn looked_at(&mut self, values: &[f32], inside: &[bool]) -> Found {
        let first = values.first().copied().unwrap_or(0.0);
        let (mut most, mut least) = ((first, 0), (first, 0));
        for (k, &v) in values.iter().enumerate() {
            if v > most.0 {
                most = (v, k);
            }
            if v < least.0 {
                least = (v, k);
            }
        }
        let area = counted(&self.surface, &self.areas)
            .iter()
            .zip(inside)
            .filter(|(_, i)| **i);
        let area = area.fold(0f32, |sum, (&a, _)| add32(sum, a));
        let vertices = inside.iter().filter(|i| **i).count();
        let n = values.len();
        let p = &mut *self.p;
        let text = format!(
            "number of voxels in search space = {vertices}\nDone loading source values (nvtxs = {n})\n"
        );
        p.put_out(text.as_bytes());
        for (what, (v, k)) in [("max", most), ("min", least)] {
            let text = format!("overall {what} = ");
            let end = format!(" at vertex {k}");
            say(p, &[text.as_bytes(), &number(widen(v)), end.as_bytes()]);
        }
        let own = i32::from(self.surface.group_vertex_area.is_some());
        let f = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%f", widen(v))).into_owned();
        let text = format!(
            "surface nvertices {n}\nmetric props tot surface area {}\ngroup_avg_vtxarea_loaded {own}\nmasked surface area {}\n",
            f(self.areas.whole),
            f(area)
        );
        p.put_out(text.as_bytes());
        Found {
            vertices,
            area,
            most,
            least,
            threshold: self.o.least.unwrap_or(-1.0),
        }
    }

    /// `--fdr`: the threshold by a false discovery rate.
    fn by_discovery_rate(&mut self, values: &[f32], inside: &[bool]) -> Result<f64, Stop> {
        let o = self.o;
        let libm = Libm::quiet(self.p.mode());
        let rate = sprintf_f64(b"%lf", o.fdr);
        let text = b"Setting voxel-wise threshold with FDR = ";
        say(self.p, &[text, &rate]);
        self.p.put_out(b"Assuming input map is -log10(p)\n");
        let wrong = |v: f32| o.sign > 0 && v < 0.0 || o.sign < 0 && v > 0.0;
        let there = values.iter().zip(inside);
        let there = there.filter(|(v, i)| **i && !wrong(**v));
        let mut chance: Vec<f64> = there
            .map(|(v, _)| libm.pow(10.0, -widen(v.abs())))
            .collect();
        if chance.is_empty() {
            let text = b"WARNING: MRISfdr2vwth(): no vertices met threshold";
            say(self.p, &[text]);
            return Err(refuse(self.p, &[b"ERROR: computing FDR threshold"]));
        }
        let n = chance.len();
        let least = -libm.log10(self.p.fdr2vwth(&mut chance, o.fdr));
        let text = format!("MRISfdr2vwth(): np = {n}, nv = {}, fdr = ", values.len());
        let (rate, shown) = (number(o.fdr), number(least));
        say(self.p, &[text.as_bytes(), &rate, b", vwth=", &shown]);
        say(self.p, &[b"FDR Voxel-wise threshold is ", &shown]);
        Ok(least)
    }

    /// The thresholds for one sign: a two-sided test's -log10(p) read as a one-sided one's.
    fn adjusted(&mut self, least: f64) -> [f64; 2] {
        let o = self.o;
        let (mut least, mut most) = (least, o.most);
        if o.sign != 0 && o.adjust {
            self.p.put_out(
                b"Adjusting threshold for 1-tailed test.\n\
                  If the input is not a -log10(p) volume, re-run with --no-adjust.\n",
            );
            least -= ONE_SIDE;
            if most > 0.0 {
                most -= ONE_SIDE;
            }
        } else {
            self.p
                .put_out(b"NOT Adjusting threshold for 1-tailed test\n");
        }
        say(self.p, &[b"thminadj = ", &number(least)]);
        [least, most]
    }

    /// The clusters, largest first, at most as many as asked for.
    fn grown(&mut self, values: &[f32], range: Range) -> (Vec<i32>, Vec<Cluster>) {
        let o = self.o;
        let s = &self.surface;
        let group = s.group_area;
        let own = s.group_vertex_area.is_some();
        let n = values.len() as f32;
        let even = self
            .p
            .env
            .get("FS_CLUSTER_USE_AVG_VERTEX_AREA")
            .and_then(sscanf_i32);
        let whole = if own { group } else { self.areas.whole };
        let sizes = Sizes {
            area: counted(s, &self.areas),
            scale: (group > 0.0 && !own).then(|| div32(group, self.areas.whole)),
            even: even.filter(|v| *v != 0).map(|_| div32(whole, n)),
            smoothness: o.smoothness.as_deref(),
        };
        let (mut number, count) = clusters::grow(&s.mesh, values, range, o.smallest, &sizes);
        let to = self.transform.as_ref();
        let position = &s.position;
        let mut all = clusters::summary(self.p, position, values, &number, count, &sizes, to);
        clusters::note_depth(self.p, &s.mesh, &number, &all);
        clusters::sort(&mut all);
        clusters::renumber(&mut number, &mut all);
        let first = all.first().map_or(0.0, |c| c.area);
        let larger = |most: f32, c: &Cluster| if c.area > most { c.area } else { most };
        let largest = all.iter().fold(first, larger);
        let f = sprintf_f64(b"%lf", widen(largest));
        let text = format!("Found {count} clusters\nMax cluster size ");
        say(self.p, &[text.as_bytes(), &f]);
        if o.at_most > 0 && all.len() > o.at_most as usize {
            let text = format!("Only reporting on {} clusters\n", o.at_most);
            self.p.put_out(text.as_bytes());
            all.truncate(o.at_most as usize);
            clusters::renumber(&mut number, &mut all);
        }
        (number, all)
    }

    /// The places of the largest values from the MNI's space to Talairach's; those of a surface without a subject.
    fn places(&mut self, clusters: &mut [Cluster]) -> Result<(), Stop> {
        if self.transform.is_none() && !clusters.is_empty() {
            let corrected = "the surface's own places";
            if told(self.p, &FS_2392, "places of 0", corrected) {
                for c in clusters.iter_mut() {
                    (c.place, c.centre) = ([0.0; 3], [0.0; 3]);
                }
            }
        }
        if self.o.corrected {
            self.p.put_out(b"INFO: fixing MNI talairach coordinates\n");
            for c in clusters {
                let [x, y, z] = c.place;
                c.place = self.p.fix_mni_tal(x, y, z)?.1;
            }
        }
        Ok(())
    }

    /// The clusters' probabilities: by the simulations, or by the theory of random fields.
    fn chances(&mut self, clusters: &mut [Cluster], found: &Found) -> Result<(), Stop> {
        let o = self.o;
        if let Some(s) = &o.simulated {
            let from = self.p.env.get("FS_CSDPVALCLUSTSIZE_GTE").is_some();
            for c in clusters.iter_mut() {
                if from {
                    self.p
                        .put_out(b"Using GTE ===================================\n");
                }
                [c.p, c.p_low, c.p_high] = s.chance(self.p, widen(c.area), from);
            }
        }
        if o.fwhm > 0.0 {
            self.by_field(clusters, found)?;
        }
        if o.bonferroni > 0 {
            let libm = Libm::quiet(self.p.mode());
            let n = f64::from(o.bonferroni);
            for c in clusters {
                for p in [&mut c.p, &mut c.p_low, &mut c.p_high] {
                    *p = 1.0 - libm.pow(1.0 - *p, n);
                }
            }
        }
        Ok(())
    }

    fn by_field(&mut self, clusters: &mut [Cluster], found: &Found) -> Result<(), Stop> {
        let o = self.o;
        options::fit_for_field(self.p, found.threshold)?;
        let far = mean_distance(self.p, &self.surface, self.threads)?;
        let width = div64(o.fwhm, far);
        let mut vertices = found.vertices as f64;
        if o.sign == 0 {
            vertices /= 2.0;
        }
        let mut text = b"GRF: fwhm = ".to_vec();
        for (v, then) in [
            (o.fwhm, ", dist = "),
            (far, ", fwhmvtx = "),
            (width, ", thmin = "),
            (found.threshold, ", grfnsearch = "),
            (vertices, "\n"),
        ] {
            text.extend(number(v));
            text.extend(then.bytes());
        }
        self.p.put_out(&text);
        let libm = Libm::quiet(self.p.mode());
        let field = chance::Field::new(&libm, width, vertices, found.threshold);
        for c in clusters {
            let mut p = field.chance(c.vertices);
            if o.sign == 0 {
                p = mul64(p, 2.0);
                if p > 1.0 && !told(self.p, &FS_2393, "a probability above 1", "at most 1") {
                    p = 1.0;
                }
            }
            (c.p, c.p_low, c.p_high) = (p, 0.0, 0.0);
        }
        Ok(())
    }

    /// `--maxcwpval`.
    fn first_chance(&mut self, clusters: &[Cluster]) -> Result<(), Stop> {
        let Some(name) = &self.o.first_chance else {
            return Ok(());
        };
        let text = match clusters {
            [] => b"1.0\n".to_vec(),
            [_] if told(self.p, &FS_2382, "1.0", "its own") => b"1.0\n".to_vec(),
            [first, ..] => [&sprintf_f64(b"%10.5lf", first.p)[..], b"\n"].concat(),
        };
        self.small(name, &text)
    }

    /// A small text; where it cannot be written FreeSurfer crashes (FS-2390).
    fn small(&mut self, name: &[u8], text: &[u8]) -> Result<(), Stop> {
        if options::text_file(self.p, name, text, "FreeSurfer's crash") {
            if self.p.mode().reproduce() && !larmorx_fs_core::files::file_exists(name) {
                return Err(CRASHED);
            }
            return Ok(());
        }
        self.unwritten(name);
        Ok(())
    }

    /// An output that was not written: told, and the program's status is 1.
    fn unwritten(&mut self, name: &[u8]) {
        self.p
            .put_err(&[b"ERROR: could not write ", name, b"\n"].concat());
        self.failed = true;
    }

    /// The same for one whose writer said so.
    fn wrote(&mut self, status: i32) {
        if status != 0 && !told(self.p, &FS_2390, "status 0", "status 1") {
            self.failed = true;
        }
    }

    /// `--vwsig`, `--vwsigmax`.
    fn vertex_significance(&mut self, values: &[f32]) -> Result<(), Stop> {
        let o = self.o;
        let (Some(name), Some(s)) = (&o.vertex_significance, &o.simulated) else {
            return Ok(());
        };
        self.p.put_out(b"Computing voxel-wise significance\n");
        let (map, most) = s.significances(self.p, values, o.sign, o.bonferroni);
        if map.iter().any(|v| v.is_infinite()) {
            let text = "a value beyond every simulation: infinity in both modes";
            self.p.note(&FS_2391, text);
        }
        let mut m = self.row(&map, None)?;
        let status = self.p.write_named(&mut m, name)?;
        self.wrote(status);
        if let Some(name) = &o.vertex_most {
            let text = [&sprintf_f64(b"%10.5f", most)[..], b"\n"].concat();
            self.small(name, &text)?;
        }
        Ok(())
    }

    /// Values as a row of vertices, with the header of the map's volume or a new one.
    fn row(&mut self, v: &[f32], header: Option<&Mri>) -> Result<Mri, Stop> {
        let mut m = self
            .p
            .mri_alloc_sequence(v.len() as i32, 1, 1, types::FLOAT, 1)?;
        if let Some(h) = header {
            self.p.mri_copy_header(h, Some(&mut m))?;
        }
        m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
        Ok(m)
    }

    /// The largest cluster's area, as `--maxareafile` has it.
    fn largest(&mut self, clusters: &[Cluster]) -> f32 {
        match clusters.first() {
            Some(c) => c.area,
            None => {
                self.p.note(&FS_2383, "no cluster: 0 in both modes");
                0.0
            }
        }
    }
}
