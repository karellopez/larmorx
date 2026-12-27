// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2surf` (`specs/mri_surf2surf.md`): the values of one surface's vertices on another's.
//!
//! [`program`] follows FreeSurfer's steps. [`options`] reads the command line; [`values`] gets the values; [`gaussian`] is the Gaussian on
//! a sphere (`--conv`); [`report`] writes what is told of the mapping; [`output`] writes the result; [`alone`] holds `--proj-norm` and
//! `--proj-surf`. The mapping ([`crate::mapping`]) and the averages ([`crate::blur`]) are the crate's.

mod alone;
mod averaged;
mod gaussian;
mod options;
mod output;
mod report;
mod values;

use larmorx_core::defects::{FS_1914, FS_1920, FS_1921, FS_1922, FS_1923, FS_2368, FS_2370};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::has_folder;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{ColorTable, Mri, VolGeom};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{mul64, narrow, widen};
use larmorx_fs_core::{Process, Stop, system};
use larmorx_fs_surf::{Columns, Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::mapping::Mapping;
use crate::mri_vol2surf::row_like;
use crate::nearest::Search;
use crate::shared::{self, Read, Shared};
use crate::speech::{CRASHED, fail, no_surface, number, refuse, say, told};
use crate::{blur, files};

use options::{End, Field, Kinds, Options};

const PROGRAM: &str = "mri_surf2surf";
/// The subject that is an icosahedron.
const ICO: &[u8] = b"ico";
/// The radius of the spheres.
const RADIUS: f32 = 100.0;

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    with(p, argv, None)
}

/// The program as a step of a script whose steps share what they read of a common subject.
pub(crate) fn with(
    p: &mut Process,
    argv: &[Vec<u8>],
    shared: Option<&Shared>,
) -> Result<i32, Stop> {
    let mut o = options::parse(p, argv)?;
    let kinds = options::checked(p, &mut o)?;
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    settings(p, &o, &subjects);
    let mut geometry = o.geometry.take().map(|g| *g);
    if let Some(volume) = &o.surface_volume {
        let header = p.read_header(volume, ftype::UNKNOWN)?;
        let header = header.ok_or(Stop::Exit(1))?;
        if geometry.is_none() {
            let mut g = VolGeom::default();
            p.get_vol_geom(&header.geom, &mut g);
            geometry = Some(g);
        }
    }
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut run = Run {
        p,
        o: &o,
        shared,
        kinds,
        subjects,
        threads,
        source_order: o.source.order,
        geometry,
        turned: false,
        mapped: false,
        talairach: None,
        colours: None,
        averages: None,
        no_header: false,
        annotation: None,
        curvature: None,
        painted: None,
    };
    run.go()
}

/// What the program says of itself, the machine and its settings.
fn settings(p: &mut Process, o: &Options, subjects: &[u8]) {
    let folder = system::working_directory().unwrap_or_default();
    p.put_out(b"\n8.2.0\n\n");
    say(p, &[b"setenv SUBJECTS_DIR ", subjects]);
    say(p, &[b"cd ", &folder]);
    say(p, &[&o.said, b" \n"]);
    let user = p.user_name();
    let host = system::host_name().unwrap_or_default();
    say(p, &[b"sysname  ", &system::system_name()]);
    say(p, &[b"hostname ", &host]);
    say(p, &[b"machine  ", &system::machine_type()]);
    say(p, &[b"user     ", &user]);
    let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or_else(|| b"(null)".to_vec());
    let text = |n: &Option<Vec<u8>>| n.clone().unwrap_or_default();
    let whole = |v: i32| v.to_string().into_bytes();
    let (s, t) = (&o.source, &o.target);
    for (what, value) in [
        ("srcsubject", name(&s.subject)),
        ("srcval    ", name(&o.values)),
        ("srctype   ", text(&o.values_format)),
        ("trgsubject", name(&t.subject)),
        ("trgval    ", name(&o.out)),
        ("trgtype   ", text(&o.out_format)),
        ("srcsurfreg", s.sphere.clone()),
        ("trgsurfreg", t.sphere.clone()),
        ("srchemi   ", name(&s.hemisphere)),
        ("trghemi   ", name(&t.hemisphere)),
        ("frame     ", whole(o.frame)),
        ("fwhm-in   ", number(s.fwhm)),
        ("fwhm-out  ", number(t.fwhm)),
        ("label-src ", name(&s.label)),
        ("label-trg ", name(&t.label)),
        ("OKToRevFaceOrder ", whole(i32::from(o.turn_faces))),
        ("UseDualHemi", whole(i32::from(o.both_hemispheres))),
    ] {
        say(p, &[what.as_bytes(), b" = ", &value]);
    }
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    shared: Option<&'a Shared>,
    kinds: Kinds,
    subjects: Vec<u8>,
    threads: usize,
    /// The source's icosahedron.
    source_order: i32,
    /// The geometry of an output that is a surface.
    geometry: Option<VolGeom>,
    /// The registration mirrors: the output's faces are turned round.
    turned: bool,
    /// The values were taken to another surface.
    mapped: bool,
    /// The Talairach transform of the positions.
    talairach: Option<Matrix>,
    /// The colour table of the values' volume, which the output keeps.
    colours: Option<ColorTable>,
    /// The values are a selective average's.
    averages: Option<averaged::Averages>,
    /// A selective average's header stands beside values that are no volume, and FreeSurfer's crash is reproduced (FS-2367).
    no_header: bool,
    /// The colour table of the source's annotation.
    annotation: Option<ColorTable>,
    /// The numbers of a curvature file or a `.w` file, which FreeSurfer keeps with the source's surface.
    curvature: Option<Vec<f32>>,
    painted: Option<Vec<f32>>,
}

/// Which side of the way a smoothing or a mask is on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Source,
    Target,
}

fn bytes(m: &mut Mri) -> &mut [u8] {
    m.voxels.as_deref_mut().unwrap_or_default()
}

/// Which vertices a label names (FS-1920: one that the surface does not have).
fn marked(p: &mut Process, label: &Label, n: usize) -> Result<Option<Vec<bool>>, Stop> {
    let mut kept = vec![false; n];
    for point in label.points() {
        if let Some(k) = usize::try_from(point.vno)
            .ok()
            .and_then(|v| kept.get_mut(v))
        {
            *k = true;
        } else if point.vno >= 0 {
            let text = format!(
                "ERROR: MRISlabel2Mask(): label vertex {} is >= nvertices {n}\n",
                point.vno
            );
            p.put_out(text.as_bytes());
            p.flush();
            if told(p, &FS_1920, "the label left out", "an error") {
                return Ok(None);
            }
            return Err(Stop::Exit(1));
        }
    }
    Ok(Some(kept))
}

/// The numbers of a volume of `float`s.
fn numbers(m: &Mri) -> &[[u8; 4]] {
    let v = m.voxels.as_deref().unwrap_or_default();
    v.as_chunks::<4>().0
}

impl Run<'_> {
    /// `<subjects>/<subject>/<folder>/<hemisphere>.<name>`.
    fn file(&self, end: &End, folder: &str, name: &[u8]) -> Vec<u8> {
        let part = |n: &Option<Vec<u8>>| n.clone().unwrap_or_default();
        let (subject, side) = (part(&end.subject), part(&end.hemisphere));
        let folder = format!("/{folder}/");
        let parts: [&[u8]; 7] = [
            &self.subjects,
            b"/",
            &subject,
            folder.as_bytes(),
            &side,
            b".",
            name,
        ];
        parts.concat()
    }

    fn surface(&mut self, file: &[u8]) -> Result<Surface, Stop> {
        read::mris_read(self.p, file, true)?.ok_or(Stop::Exit(1))
    }

    fn go(&mut self) -> Result<i32, Stop> {
        let o = self.o;
        let source = self.source_sphere()?;
        self.p.put_out(b"Loading source data\n");
        let mut values = match self.values(&source)? {
            Some(v) => v,
            None => return Ok(0),
        };
        self.colours = values.ct.take();
        if let Some(f) = o.factor {
            say(self.p, &[b"Multiplying by ", &sprintf_f64(b"%lf", f)]);
            for x in bytes(&mut values).as_chunks_mut::<4>().0 {
                *x = narrow(mul64(widen(f32::from_le_bytes(*x)), f)).to_le_bytes();
            }
        }
        if values.geom.width as usize != source.position.len() {
            let text = b"ERROR: dimension mismatch between surface reg";
            return Err(refuse(self.p, &[text]));
        }
        self.made(&mut values);
        if let Some(name) = &o.source_dump {
            say(self.p, &[b"Dumping input to ", name]);
            report::dump_surface(self.p, &source, name);
        }
        self.smoothed(&mut values, &source, Side::Source, None)?;
        let kept = o.prune.then(|| values.clone());
        let mut target = None;
        if self.differ() {
            let goal = self.target_sphere()?;
            (self.curvature, self.painted) = (None, None);
            self.mapped = true;
            values = self.mapped(&source, &goal, &values)?;
            target = Some(goal);
        } else {
            self.p.put_out(b"INFO: trgsubject = srcsubject\n");
        }
        let on: &Surface = target.as_deref().unwrap_or(&source);
        self.smoothed(&mut values, on, Side::Target, kept.as_ref())?;
        if let Some(a) = &self.averages {
            self.p.put_out(b"INFO: Readjusting Frame Power\n");
            a.powers(bytes(&mut values), on.position.len(), true);
        }
        if self.no_header {
            // (FreeSurfer's program writes out what it has said and crashes here)
            self.p.put_out(b"INFO: Readjusting Frame Power\n");
            self.p.flush();
            return Err(CRASHED);
        }
        let surface = match target {
            Some(target) => {
                drop(source);
                target
            }
            None => source,
        };
        self.written(values, &surface)
    }

    /// Whether the target is another surface than the source.
    fn differ(&self) -> bool {
        let (s, t) = (&self.o.source, &self.o.target);
        s.subject != t.subject
            || s.hemisphere != t.hemisphere
            || s.sphere != t.sphere
            || s.subject.as_deref() == Some(ICO) && self.source_order != t.order
    }

    /// `--synth`, `--ones`.
    fn made(&mut self, values: &mut Mri) {
        let o = self.o;
        if o.noise {
            let seed = if o.seed < 0 {
                self.p.pdf_tod_seed() as i64
            } else {
                i64::from(o.seed)
            };
            let text = format!("INFO: synthesizing, pdf = 1, seed = {seed}\n");
            self.p.put_out(text.as_bytes());
            self.p.srand48(seed);
            for x in bytes(values).as_chunks_mut::<4>().0 {
                *x = (self.p.pdf_gaussian() as f32).to_le_bytes();
            }
        }
        if o.ones {
            self.p.put_out(b"INFO: filling input with all 1s\n");
            let one = 1f32.to_le_bytes();
            for x in bytes(values).as_chunks_mut::<4>().0 {
                *x = one;
            }
        }
    }
}

/// The spheres and the way between them.
impl Run<'_> {
    /// An icosahedron of the spheres' radius.
    fn icosahedron(&mut self, order: i32, source: bool) -> Result<Surface, Stop> {
        let home = self.p.env.get("FREESURFER_HOME").unwrap_or(b"(null)");
        let file = [home, format!("/lib/bem/ic{order}.tri").as_bytes()].concat();
        say(self.p, &[b"   Reading icosahedron ", &file]);
        let read = read::mris_read(self.p, &file, true)?;
        Ok(match read {
            Some(mut s) => {
                let far = s.position.triples().map(|t| t.map(|c| c * RADIUS));
                let far: Vec<[f32; 3]> = far.collect();
                s.position = Columns::from_triples(far.into_iter());
                s
            }
            None => {
                self.p
                    .put_err(b"ERROR: ReadIcoByOrder: failed reading icosahedron file\n");
                if source {
                    let text = format!("Source Ico Order = {order}\n");
                    self.p.put_out(text.as_bytes());
                }
                return Err(no_surface(self.p, -1, &file)?);
            }
        })
    }

    fn source_sphere(&mut self) -> Result<Read, Stop> {
        let o = self.o;
        let end = &o.source;
        if end.subject.as_deref() == Some(ICO) {
            if self.source_order < 0 {
                let n = self.count()?;
                let order = (0..=7).find(|&k| 10 * 4i64.pow(k) + 2 == n);
                let Some(order) = order else {
                    self.p.put_err(
                        format!("ERROR: nIcoVtxs = {n} does not match an IcoOrder\n").as_bytes(),
                    );
                    let text = format!("ERROR: number of vertices = {n}, does not mach ico");
                    return Err(refuse(self.p, &[text.as_bytes()]));
                };
                self.source_order = order as i32;
            }
            let s = self.icosahedron(self.source_order, true)?;
            let text = format!("Source Ico Order = {}\n", self.source_order);
            self.p.put_out(text.as_bytes());
            return Ok(Read::own(s));
        }
        let name = if o.both_hemispheres {
            let other = o.target.hemisphere.as_deref().unwrap_or_default();
            [other, b".", &end.sphere].concat()
        } else {
            end.sphere.clone()
        };
        let file = self.file(end, "surf", &name);
        say(self.p, &[b"Reading source surface reg ", &file]);
        match shared::surface(self.p, self.shared, &file)? {
            Some(s) => {
                if let Some(v) = o.vertex.filter(|&v| v > 0) {
                    report::vertex(self.p, v, &s)?;
                }
                Ok(s)
            }
            None => {
                let watched = o.vertex.is_some_and(|v| v > 0);
                if watched && told(self.p, &FS_2368, "FreeSurfer's crash", "an error") {
                    return Err(CRASHED);
                }
                Err(no_surface(self.p, -1, &file)?)
            }
        }
    }

    fn target_sphere(&mut self) -> Result<Read, Stop> {
        let end = &self.o.target;
        if end.subject.as_deref() == Some(ICO) {
            let s = self.icosahedron(end.order, false)?;
            self.p.put_out(b"Done\n");
            return Ok(Read::own(s));
        }
        let file = self.file(end, "surf", &end.sphere);
        say(self.p, &[b"Reading target surface reg ", &file]);
        let read = shared::surface(self.p, self.shared, &file)?;
        let Some(s) = read else {
            return Err(no_surface(self.p, -1, &file)?);
        };
        self.p.put_out(b"Done\n");
        Ok(s)
    }

    /// The values on the target's vertices.
    fn mapped(&mut self, source: &Read, target: &Read, v: &Mri) -> Result<Mri, Stop> {
        let o = self.o;
        let how = if o.table { Search::Table } else { Search::All };
        let cells = source.cells().zip(target.cells());
        let Some((from, to)) = cells else {
            return Err(self.lost(0));
        };
        let words = report::Way {
            sizes: [source.position.len(), target.position.len()],
            o,
        };
        words.begins(self.p);
        let mut map = match Mapping::forward(&from, &to, how, self.threads) {
            Ok(m) => m,
            Err(v) => return Err(self.lost(v)),
        };
        // (FreeSurfer leaves out what is asked for with `--new`, and the map with `--jac`)
        let asked = [
            &o.map,
            &o.source_hits,
            &o.source_distance,
            &o.target_hits,
            &o.target_distance,
        ];
        let left_out =
            o.new_way && asked.iter().any(|n| n.is_some()) || o.jacobian && o.map.is_some();
        let write = !left_out || !told(self.p, &FS_2370, "files left out", "every file written");
        if let Some(name) = o.map.as_ref().filter(|_| write) {
            words.pairs(self.p, name, &source.position, &target.position, &map)?;
        }
        words.forward(self.p, &source.position, &target.position, &map);
        if let Some(name) = self
            .p
            .env
            .get("FS_MRISAPPLYREG_STVPAIR")
            .map(<[u8]>::to_vec)
            && o.new_way
        {
            words.new_pairs(&name, &source.position, &target.position, &map);
        }
        let shared = o.jacobian.then(|| map.source_hits.clone());
        if o.both_ways {
            words.back(self.p);
            if let Err(v) = map.back(&from, &to, how, self.threads) {
                return Err(self.lost(v));
            }
        }
        words.ends(self.p, &source.position, &target.position, &map);
        let mut out = row_like(self.p, v, target.position.len() as i32, v.nframes)?;
        let given = v.voxels.as_deref().unwrap_or_default();
        map.apply(given, bytes(&mut out), shared.as_deref(), self.threads);
        if write || !o.new_way {
            // (FreeSurfer's function for `--jac` makes a volume of its own)
            let like = (!o.jacobian).then_some((v, self.colours.as_ref()));
            words.reports(self.p, source, target, &map, like)?;
            if o.target_hits.is_some() {
                // (FreeSurfer writes them from the target's own values, which stay)
                self.painted = Some(map.target_hits.iter().map(|&h| h as f32).collect());
            }
        }
        Ok(out)
    }

    /// A vertex that no vertex of the other sphere is near.
    fn lost(&mut self, v: usize) -> Stop {
        self.p.note(&FS_1914, format!("vertex {v}: an error"));
        let text = format!(
            "ERROR: vertex {v} of a registration surface has no vertex of the other near it"
        );
        fail(self.p, &[text.as_bytes()])
    }
}

/// The smoothing and the masks (§5).
impl Run<'_> {
    /// The passes of a side: as counted on the command line, or of its width on the subject's white surface.
    fn passes(&mut self, side: Side) -> Result<i32, Stop> {
        let o = self.o;
        let (end, what) = match side {
            Side::Source => (&o.source, "source"),
            Side::Target => (&o.target, "target"),
        };
        if end.fwhm <= 0.0 || end.fwhm.is_nan() {
            return Ok(end.passes);
        }
        let file = self.file(end, "surf", b"white");
        let count = |p: &mut Process| {
            let white = read::mris_read(p, &file, true)?;
            Ok(white.map(|white| blur::times(p, &white, end.fwhm)))
        };
        let known = shared::passes(self.p, self.shared, &file, end.fwhm, count);
        let n = match known {
            Some(n) => Some(n),
            None => count(self.p)?,
        };
        let Some(n) = n else {
            return Err(refuse(self.p, &[b"ERROR: could not read ", &file]));
        };
        let fwhm = sprintf_f64(b"%lf", end.fwhm);
        let std = sprintf_f64(b"%lf", gaussian::deviation(end.fwhm));
        // (the target's second line begins with a blank)
        let begins: &[u8] = [&b"std = "[..], b" std = "][usize::from(side == Side::Target)];
        let first = format!("Approximating gaussian smoothing of {what} with fwhm = ");
        say(self.p, &[first.as_bytes(), &fwhm, b","]);
        let last = format!(", with {n} iterations of nearest-neighbor smoothing");
        say(self.p, &[begins, &std, last.as_bytes()]);
        Ok(n)
    }

    /// The vertices of a side's label; none without one, or where FreeSurfer goes on without it.
    fn mask(&mut self, side: Side, on: &Surface) -> Result<Option<Vec<bool>>, Stop> {
        let o = self.o;
        let (end, title): (_, &[u8]) = match side {
            Side::Source => (&o.source, b"Reading source subject label mask "),
            Side::Target => (&o.target, b"Reading target space mask label "),
        };
        let Some(name) = &end.label else {
            return Ok(None);
        };
        say(self.p, &[title, name]);
        let n = on.position.len();
        let read = |p: &mut Process| {
            let label = files::label(p, end.subject.as_deref(), name)?;
            marked(p, &label.ok_or(Stop::Exit(1))?, n)
        };
        let file = match has_folder(name) {
            true => name.clone(),
            false => {
                let stem = name.strip_suffix(b".label").unwrap_or(name);
                let subject = end.subject.as_deref().unwrap_or_default();
                [
                    &self.subjects[..],
                    b"/",
                    subject,
                    b"/label/",
                    stem,
                    b".label",
                ]
                .concat()
            }
        };
        let known = shared::label(self.p, self.shared, &file, n, read);
        let invert = o.invert && side == Side::Source;
        let kept = match known {
            Some(kept) => Some(kept),
            None => read(self.p)?,
        };
        let Some(mut kept) = kept else {
            if invert {
                return Err(CRASHED);
            }
            return Ok(None);
        };
        if invert {
            self.p.put_out(b"Inverting label\n");
            for k in &mut kept {
                *k = !*k;
            }
        }
        Ok(Some(kept))
    }

    /// One side's smoothing, or its mask alone. `source`: the values before the mapping, by which FreeSurfer prunes both.
    fn smoothed(
        &mut self,
        values: &mut Mri,
        on: &Surface,
        side: Side,
        source: Option<&Mri>,
    ) -> Result<(), Stop> {
        let o = self.o;
        let passes = self.passes(side)?;
        let n = on.position.len();
        let mut mask = self.mask(side, on)?;
        let end = [&o.source, &o.target][usize::from(side == Side::Target)];
        if passes < 1 {
            if let Some(kept) = &mask {
                self.p.put_out(b"masking the input\n");
                self.compared(values, n)?;
                clear(bytes(values), kept);
            }
            return Ok(());
        }
        let what = ["input", "output"][usize::from(side == Side::Target)];
        if o.prune {
            let shown = sprintf_f64(b"%e", o.threshold);
            let text = format!("Pruning {what} smoothing mask by thr: ");
            say(self.p, &[text.as_bytes(), &shown]);
            let mut of = source.unwrap_or(values);
            if side == Side::Target && self.differ() {
                let corrected = "the output's mask pruned by the output's values";
                if !told(self.p, &FS_1921, "pruned by the source's values", corrected) {
                    of = values;
                }
            }
            let mut threshold = o.threshold;
            if threshold != f64::from(f32::MIN_POSITIVE)
                && told(
                    self.p,
                    &FS_1922,
                    "the values of 0 pruned",
                    "the threshold used",
                )
            {
                threshold = 0.0;
            }
            mask = Some(pruned(of, mask, threshold));
        }
        if o.gaussian {
            return self.convolved(values, on, side, end.fwhm);
        }
        let text = format!("NN smoothing {what} with n = {passes}\n");
        self.p.put_out(text.as_bytes());
        if mask.as_ref().is_some_and(|m| m.len() != n) {
            // (FS-1921: the source's values have another count of vertices)
            let text = b"ERROR: MRISsmoothMRIFast(): Surf/Mask dimension mismatch\n";
            self.p.put_out(text);
            return Ok(());
        }
        blur::average_within(
            &on.mesh,
            bytes(values),
            mask.as_deref(),
            passes,
            self.threads,
        );
        Ok(())
    }

    /// The library's line where the values' geometry is not that of a mask made for a surface.
    fn compared(&mut self, values: &Mri, n: usize) -> Result<(), Stop> {
        let mask =
            self.p
                .mri_alloc_sequence(n as i32, 1, 1, larmorx_fs_core::mri::types::FLOAT, 1)?;
        let [mut a, mut b] = [VolGeom::default(), VolGeom::default()];
        self.p.get_vol_geom(&values.geom, &mut a);
        self.p.get_vol_geom(&mask.geom, &mut b);
        if self.p.vg_is_not_equal_thresh(&a, &b, 1e-4) != 0 {
            self.p.put_out(
                b"INFO: MRImask(): geometries differ but not using MRImaskDifferentGeometry() \n",
            );
        }
        Ok(())
    }

    /// `--conv`: a Gaussian on the sphere, without a mask.
    fn convolved(
        &mut self,
        values: &mut Mri,
        on: &Surface,
        side: Side,
        fwhm: f64,
    ) -> Result<(), Stop> {
        let end: &[u8] = if side == Side::Target {
            b" (assuming sphere)"
        } else {
            b""
        };
        if fwhm <= 0.0 && !told(self.p, &FS_1923, "values that are no numbers", "an error") {
            let text = b"ERROR: --conv needs a width (--fwhm-src, --fwhm), not a count of averages";
            return Err(fail(self.p, &[text]));
        }
        say(self.p, &[b"Convolving with gaussian", end]);
        gaussian::convolve(self.p, on, bytes(values), fwhm.max(0.0), self.threads)
    }
}

/// 0 outside a mask, in every frame.
fn clear(values: &mut [u8], kept: &[bool]) {
    for frame in values.as_chunks_mut::<4>().0.chunks_mut(kept.len().max(1)) {
        for (x, k) in frame.iter_mut().zip(kept) {
            if !k {
                *x = [0; 4];
            }
        }
    }
}

/// A mask without the vertices that have a value of `threshold` or less (by its size) in some frame.
fn pruned(values: &Mri, mask: Option<Vec<bool>>, threshold: f64) -> Vec<bool> {
    let n = values.geom.width.max(0) as usize;
    let mut kept = mask.unwrap_or_else(|| vec![true; n]);
    for frame in numbers(values).chunks(n.max(1)) {
        for (k, x) in kept.iter_mut().zip(frame) {
            *k &= f64::from(f32::from_le_bytes(*x)).abs() > threshold;
        }
    }
    kept
}
