// SPDX-License-Identifier: Apache-2.0
//! `mris_curvature_stats` (`specs/mris_curvature_stats.md`): how much a surface bends as a whole: curvature files, and the surface's own
//! curvatures, each with its mean, its extremes, its integrals over the surface and a histogram.

mod files;
mod histogram;
mod options;
mod table;

use std::cell::Cell;
use std::f64::consts::PI;

use larmorx_core::defects::{
    FS_375, FS_1625, FS_1626, FS_1627, FS_1628, FS_1631, FS_1632, FS_2436,
};
use larmorx_core::math::{atan2, atanf_glibc};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, add64, div32, div64, mul32, narrow, sqrt64, sub32, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::{Curvatures, normalize};
use larmorx_fs_surf::read::read_shape;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::values::read_values;
use larmorx_fs_surf::{Mesh, Surface};

use crate::nearest::Nearest;
use crate::on_surface::moved;
use files::Written;
use options::{Options, columns, left, number, right};

const PROGRAM: &[u8] = b"mris_curvature_stats";
const HELP: &[u8] = include_bytes!("help.txt");
/// The bytes that FreeSurfer has for a name.
const ROOM: usize = 65_536;

/// A map: a curvature file's numbers, or one of the surface's own curvatures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Map {
    File,
    Gauss,
    Mean,
    First,
    Second,
    Sharpness,
    Curvedness,
    Bending,
    Folding,
    ShapeIndex,
}

/// The surface's own curvatures in the order they are told.
const OWN: [Map; 9] = [
    Map::Gauss,
    Map::Mean,
    Map::First,
    Map::Second,
    Map::Sharpness,
    Map::Curvedness,
    Map::Bending,
    Map::Folding,
    Map::ShapeIndex,
];

impl Map {
    /// Its name in the table, and in its files' names.
    fn names(self) -> [&'static str; 2] {
        match self {
            Map::File => ["Raw", "raw"],
            Map::Gauss => ["K", "K"],
            Map::Mean => ["H", "H"],
            Map::First => ["k1", "K1"],
            Map::Second => ["k2", "K2"],
            Map::Sharpness => ["S", "S"],
            Map::Curvedness => ["C", "C"],
            Map::Bending => ["BE", "BE"],
            Map::Folding => ["FI", "FI"],
            Map::ShapeIndex => ["SI", "SI"],
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Map::File => "",
            Map::Mean | Map::First | Map::Second => "mm^-1",
            _ => "mm^-2",
        }
    }
}

/// A run at work.
struct Run<'a> {
    o: &'a Options,
    s: Surface,
    side: &'a [u8],
    shape: Shape,
    /// The shape before any filter left a vertex out, when each map begins there.
    whole: Option<Shape>,
    /// The number per vertex at hand (a vertex that is left out keeps what it had), and the extremes that go with it.
    values: Vec<f32>,
    range: [f32; 2],
    bends: Curvatures,
    out: Written,
    means: Vec<f64>,
    /// The vertices that the last look with a filter counted, and their area.
    counted: (i32, f32),
    /// The label of the vertices counted was written.
    told: bool,
    /// Something was not written.
    failed: bool,
    /// The discrete curvatures were computed: FreeSurfer has put the faces around each vertex in order.
    walked: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && words.len() == 1 {
        return Ok(0);
    }
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        let t = [PROGRAM, b": no SUBJECTS_DIR in environment.\n"].concat();
        p.error_exit(codes::BAD_PARM, &t)?;
        return Ok(1);
    };
    let (o, rest) = options::parse(p, words.get(1..).unwrap_or_default())?;
    let [subject, side, curvatures @ ..] = rest else {
        p.put_out(HELP);
        return Ok(1);
    };
    let mut run = match Run::begin(p, &o, &subjects, subject, side, !curvatures.is_empty())? {
        Some(run) => run,
        None => return Ok(1),
    };
    // (what was written so far stays when the program ends early, but not when FreeSurfer crashes)
    let end = run.whole_run(p, curvatures);
    let lost = matches!(end, Err(Stop::Exit(139)));
    if !run.out.end(p, lost) {
        run.failed = true;
    }
    end?;
    if run.failed {
        if p.mode().fix() {
            p.note(&FS_1631, "status 1");
            return Ok(1);
        }
        p.note(&FS_1631, "status 0");
    }
    Ok(0)
}

/// FS-1632: a name that has no room.
fn fitting(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if name.len() < ROOM {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1632, "FreeSurfer's abort");
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        return Err(Stop::Exit(134));
    }
    p.note(&FS_1632, "the whole name");
    Ok(())
}

impl<'a> Run<'a> {
    /// The surface and the label read, the files opened (§2, steps 1 to 3).
    fn begin(
        p: &mut Process,
        o: &'a Options,
        subjects: &[u8],
        subject: &[u8],
        side: &'a [u8],
        curvatures: bool,
    ) -> Result<Option<Run<'a>>, Stop> {
        let shown = [subject, b"/", side, b".", &o.surface].concat();
        let file = [subjects, b"/", subject, b"/surf/", side, b".", &o.surface].concat();
        fitting(p, &file)?;
        columns(p, "Setting surface", &shown);
        left(p, "Reading surface...");
        let read = read_shape(p, &file, true, p.io_threads())?;
        right(p, b"ok");
        let Some((s, mut shape)) = read else {
            let t = [PROGRAM, b": could not read surface file ", &file].concat();
            p.error_exit(codes::NO_FILE, &t)?;
            return Ok(None);
        };
        if let Some(name) = &o.label {
            left(p, "Reading label...");
            let label = p.label_read(Some(subject), name)?;
            right(p, b"ok");
            let Some(label) = label else {
                let t = [PROGRAM, b": could not read label file ", name].concat();
                p.error_exit(codes::NO_FILE, &t)?;
                return Ok(None);
            };
            leave_out(&s, &mut shape, &label);
        }
        let Some(out) = Written::open(p, o, side, curvatures)? else {
            return Ok(None);
        };
        // (a second measure of the same surface says the same, but where the first one moved a vertex)
        if o.label.is_some() || moved(&s) {
            shape.measure(p)?;
        }
        let n = shape.vertices();
        Ok(Some(Run {
            o,
            side,
            whole: (o.filters.any() && p.mode().fix()).then(|| shape.clone()),
            s,
            shape,
            values: vec![0.0; n],
            range: [0.0; 2],
            bends: Curvatures {
                gauss: vec![0.0; n],
                mean: vec![0.0; n],
                ..Curvatures::default()
            },
            out,
            means: Vec::new(),
            counted: (0, 0.0),
            told: false,
            failed: false,
            walked: false,
        }))
    }

    fn vertices(&self) -> usize {
        self.values.len()
    }

    /// The vertices that are not left out.
    fn there(&self) -> impl Iterator<Item = usize> + use<'_, 'a> {
        (0..self.vertices()).filter(|&v| !self.shape.is_ripped(v))
    }

    /// Whether only some of the vertices are looked at.
    fn partial(&self) -> bool {
        self.o.label.is_some() || self.o.filters.any()
    }

    /// The curvature files and the surface's own curvatures (§2, steps 4 to 7).
    fn whole_run(&mut self, p: &mut Process, files: &[Vec<u8>]) -> Result<(), Stop> {
        if self.whole.is_some() && self.o.filters.gaussian() && !files.is_empty() {
            // (a filter by the Gaussian curvature needs it now; FreeSurfer has none yet)
            self.bends = self.quietly_bent(p)?;
        }
        for file in files {
            if !self.of_file(p, file)? {
                break;
            }
        }
        if self.o.own {
            self.own(p, files.is_empty())?;
        }
        if self.means.len() > 1 {
            let n = self.means.len() as f64;
            let sum: f64 = self.means.iter().fold(0.0, |s, &m| add64(s, m));
            let squares: f64 = self.means.iter().fold(0.0, |s, &m| add64(s, m * m));
            let mean = div64(sum, n);
            let spread = sqrt64(div64(squares, n) - mean * mean);
            let t = format!(
                "\nMean across {n} curvatures: {} +- {}\n",
                table::text("%8.4e", mean),
                table::text("%8.4e", spread)
            );
            self.out.log(p, t.as_bytes());
        }
        self.out.log(p, b"\n\n");
        Ok(())
    }

    /// A curvature file; false: it was not read, and none after it will be.
    fn of_file(&mut self, p: &mut Process, name: &[u8]) -> Result<bool, Stop> {
        let own = [self.side, b".", name].concat();
        columns(p, "Setting texture", name);
        left(p, "Reading texture...");
        let mut read = Values::none(self.vertices());
        if read_values(p, &self.s, &own, &mut read)? != 0 {
            let surface = [self.side, b".", &self.o.surface].concat();
            let t = [
                b"\n\t\t***WARNING!***\n\tSome error has occurred while reading '",
                &own[..],
                b"'.\n\tThis might be due a vertex incompatibility\n\tbetween the surface '",
                &surface,
                b"' and curv '",
                &own,
                b"'.\n\n\tYou might be able to correct this by re-running\n\t'mris_make_surfaces' on this dataset.\n\n\tSkipping this (and any remaining) curvature files.\n\tAny measurements / calcuations that depend on the\n\tcurvature file will be skipped.\n\t\t*************\n\n",
            ]
            .concat();
            p.put_err(&t);
            return Ok(false);
        }
        self.values = read.curvature;
        self.range = read.range;
        right(p, b"ok");
        if let Some(whole) = &self.whole {
            self.shape = whole.clone();
        }
        if self.there().count() < self.vertices() {
            self.find_range();
        }
        if let Some(n) = self.o.zero {
            self.set_to_nothing(p, n)?;
        }
        self.average();
        if let Some(k) = self.o.scale {
            let mean = self.mean();
            let k = widen(k);
            self.each(|v| narrow(add64((widen(v) - mean) * k, mean)));
            self.write(p, "scaled")?;
        }
        let filtered = self.partial();
        p.put_out(format!("Gb_filter = {}\n", i32::from(self.o.filters.any())).as_bytes());
        if filtered {
            self.look(p);
        }
        if let (Some(low), Some(high)) = (self.o.low, self.o.high) {
            let mean = self.mean();
            let mut range = [100_000f64, -100_000.0];
            for v in self.there() {
                let c = widen(self.values[v]);
                if c < range[0] {
                    range[0] = c;
                }
                if c > range[1] {
                    range[1] = c;
                }
            }
            let k = div64(widen(sub32(high, low)), range[1] - range[0]);
            self.each(|v| narrow(add64((widen(v) - mean) * k, mean)));
            self.write(p, "scaled")?;
        }
        if self.o.normalize {
            normalize(p, &self.shape, &mut self.values);
            self.find_range();
            self.write(p, "norm")?;
        }
        self.weigh(p);
        self.told_of(p, Map::File, &own)?;
        Ok(true)
    }

    /// `of` every number that is not left out.
    fn each(&mut self, of: impl Fn(f32) -> f32) {
        for v in 0..self.vertices() {
            if !self.shape.is_ripped(v) {
                self.values[v] = of(self.values[v]);
            }
        }
    }

    fn mean(&self) -> f64 {
        let (sum, n) = self.there().fold((0.0, 0.0), |(s, n), v| {
            (add64(s, widen(self.values[v])), n + 1.0)
        });
        div64(sum, n)
    }

    /// The numbers' extremes: the first starts both.
    fn find_range(&mut self) {
        let mut range: Option<[f32; 2]> = None;
        for v in self.there() {
            let c = self.values[v];
            let [low, high] = range.get_or_insert([c; 2]);
            if c < *low {
                *low = c;
            }
            if c > *high {
                *high = c;
            }
        }
        if let Some(r) = range {
            self.range = r;
        }
    }

    /// Each number with its neighbours', averaged.
    fn average(&mut self) {
        let mesh: &Mesh = &self.s.mesh;
        for _ in 0..self.o.averages {
            let next: Vec<f32> = (0..self.values.len())
                .map(|v| {
                    if self.shape.is_ripped(v) {
                        return self.values[v];
                    }
                    let (mut sum, mut n) = (self.values[v], 0f32);
                    for &u in mesh.neighbours().of(v) {
                        if !self.shape.is_ripped(u as usize) {
                            sum = add32(sum, self.values[u as usize]);
                            n += 1.0;
                        }
                    }
                    div32(sum, n + 1.0)
                })
                .collect();
            self.values = next;
        }
        if self.o.averages > 0 {
            self.find_range();
        }
    }

    /// `-z`: a vertex's curvatures are 0.
    fn set_to_nothing(&mut self, p: &mut Process, n: i32) -> Result<(), Stop> {
        let count = self.vertices() as i32;
        if n > count || (n == count || n < 0) && p.mode().fix() {
            if n <= count {
                p.note(&FS_1627, "an error");
            }
            let t = [PROGRAM, b": target vertex is out of range."].concat();
            p.error_exit(codes::SIZE, &t)?;
            return Err(Stop::Exit(1));
        }
        if n < 0 {
            p.note(&FS_1627, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        if n == count {
            p.note(&FS_1627, "no vertex");
        } else {
            self.values[n as usize] = 0.0;
        }
        self.find_range();
        Ok(())
    }

    /// The filters and the label: the vertices looked at, those left out from here on, and how many there are (§4).
    fn look(&mut self, p: &mut Process) {
        left(p, "Scanning surface for labels and/or filters...");
        let (mut n, mut area) = (0i32, 0f32);
        let before = p.mode().reproduce();
        for v in 0..self.vertices() {
            if self.shape.is_ripped(v) {
                continue;
            }
            let kept = self.o.filters.keep(self.values[v], self.bends.gauss[v]);
            if kept || before {
                n += 1;
                area = add32(area, self.shape.area[v]);
            }
            if !kept {
                self.shape.rip(v);
            }
        }
        if self.o.filters.any() {
            p.note(
                &FS_1625,
                if before {
                    "FreeSurfer's order and counts"
                } else {
                    "each map by its own values"
                },
            );
        }
        self.counted = (n, area);
        right(p, b"ok");
        columns(p, "Filtered vertices", n.to_string().as_bytes());
        columns(p, "Filtered Area (mm^2)", &number(area));
    }

    /// The curvatures without a word, for a filter.
    fn quietly_bent(&self, p: &Process) -> Result<Curvatures, Stop> {
        let mut quiet = Process::silent(p.env.clone(), p.mode());
        let mut shape = self.shape.clone();
        Ok(bent(&mut quiet, self.o, &mut shape)?.unwrap_or_else(|| self.bends.clone()))
    }

    /// The surface's own curvatures (§2, step 5).
    fn own(&mut self, p: &mut Process, first: bool) -> Result<(), Stop> {
        let what = if self.o.discrete {
            "Calculating Discrete Principal Curvatures..."
        } else {
            "Calculating Continuous Principal Curvatures..."
        };
        left(p, what);
        if self.there().next().is_none() {
            if p.mode().fix() {
                p.note(&FS_2436, "an error");
                p.put_err(b"\nmris_curvature_stats: no vertex is left to look at\n");
                return Err(Stop::Exit(1));
            }
            // (the neighbours of nobody have no distances)
            p.note(&FS_2436, "FreeSurfer's failed assertion");
            self.shape.set_hops(p, 2)?;
            return Err(Stop::Exit(139));
        }
        if let Some(c) = bent(p, self.o, &mut self.shape)? {
            self.bends = c;
        }
        self.walked = self.o.discrete;
        if !self.o.discrete {
            right(p, b"ok");
        }
        if let Some(n) = self.o.zero {
            self.keep_nothing(p, n)?;
        }
        let each_filtered = self.whole.is_some();
        if self.partial() && first && !each_filtered {
            self.look(p);
        }
        let name = [self.side, b".", &self.o.surface].concat();
        let mut integrals = Vec::new();
        for map in OWN {
            if map == Map::ShapeIndex && !self.o.shape_index {
                continue;
            }
            if let Some(whole) = &self.whole {
                self.shape = whole.clone();
            }
            self.take(p, map);
            self.weigh(p);
            if each_filtered {
                self.look(p);
            }
            integrals.push(self.told_of(p, map, &name)?);
            self.write(p, map.names()[1])?;
        }
        let kind = if self.o.discrete {
            "discrete"
        } else {
            "2nd order form"
        };
        let mut t = format!("\n{:<55}{kind:>10}\n", "curv -- calculation type:");
        let quarter = |v: f64| div32_pi(v as f32);
        let [folding, gauss] = [OWN.iter().position(|&m| m == Map::Folding), Some(0)]
            .map(|k| k.map_or([0.0; 4], |k| integrals[k]));
        for (what, v) in [
            ("curv -- Folding Index (FI):", folding[0]),
            (
                "curv -- Intrinsic Curvature Index - positive (ICIp):",
                gauss[2],
            ),
            (
                "curv -- Intrinsic Curvature Index - negative (ICIn):",
                gauss[3],
            ),
            (
                "curv -- Intrinsic Curvature Index - natural  (ICIt):",
                gauss[0],
            ),
        ] {
            t.push_str(&format!(
                "{what:<55}{}\n",
                table::text("%10.5f", quarter(v))
            ));
        }
        self.out.log(p, t.as_bytes());
        Ok(())
    }

    /// `-z` after the surface's own curvatures (FS-1626).
    fn keep_nothing(&mut self, p: &mut Process, n: i32) -> Result<(), Stop> {
        let there = usize::try_from(n).ok().filter(|&n| n < self.vertices());
        if p.mode().reproduce() {
            p.note(&FS_1626, "the surface's own curvatures as they are");
            return Ok(());
        }
        let Some(v) = there else {
            p.note(&FS_1627, "an error");
            let t = [PROGRAM, b": target vertex is out of range."].concat();
            p.error_exit(codes::SIZE, &t)?;
            return Err(Stop::Exit(1));
        };
        p.note(&FS_1626, "0 at the vertex");
        self.bends.gauss[v] = 0.0;
        self.bends.mean[v] = 0.0;
        self.bends.gauss_range = extremes(&self.bends.gauss);
        self.bends.mean_range = extremes(&self.bends.mean);
        Ok(())
    }

    /// One of the surface's own curvatures as the numbers at hand (§3).
    fn take(&mut self, p: &mut Process, map: Map) {
        let theirs = p.mode().reproduce();
        let differed = Cell::new(false);
        let atanf = |v: f32| {
            let (own, exact) = (atanf_glibc(v), atan2(v.into(), 1.0) as f32);
            if own.to_bits() != exact.to_bits() {
                differed.set(true);
            }
            if theirs { own } else { exact }
        };
        let c = &self.bends;
        let of = |v: usize| -> f32 {
            let (a, b) = (c.first[v], c.second[v]);
            match map {
                Map::Gauss => c.gauss[v],
                Map::Mean | Map::File => c.mean[v],
                Map::First => a,
                Map::Second => b,
                Map::Sharpness => mul32(sub32(a, b), sub32(a, b)),
                Map::Curvedness => narrow(sqrt64(0.5 * widen(add32(mul32(a, a), mul32(b, b))))),
                Map::Bending => add32(mul32(a, a), mul32(b, b)),
                Map::Folding => mul32(a.abs(), sub32(a.abs(), b.abs())),
                Map::ShapeIndex => {
                    if a == b {
                        0.0
                    } else {
                        atanf(div32(add32(a, b), sub32(b, a)))
                    }
                }
            }
        };
        // (FreeSurfer's search of a function's extremes begins with the first vertex's number of before)
        let old = self.values.first().copied().unwrap_or(0.0);
        for v in 0..self.values.len() {
            if !self.shape.is_ripped(v) {
                self.values[v] = of(v);
            }
        }
        if differed.get() {
            p.note_glibc07("atanf");
        }
        match map {
            Map::Gauss => self.range = self.bends.gauss_range,
            Map::Mean | Map::File => self.range = self.bends.mean_range,
            _ => self.keep_range(p, old),
        }
    }

    /// The range of numbers that have just changed; FreeSurfer's search begins with the first vertex's number of before.
    fn keep_range(&mut self, p: &mut Process, old: f32) {
        self.find_range();
        let own = self.range;
        let mut kept = [old; 2];
        for v in self.there() {
            let c = self.values[v];
            if c < kept[0] {
                kept[0] = c;
            }
            if c > kept[1] {
                kept[1] = c;
            }
        }
        if kept == own {
            return;
        }
        if p.mode().reproduce() {
            p.note(&FS_375, "the range with the number of before");
            self.range = kept;
        } else {
            p.note(&FS_375, "the map's own range");
        }
    }

    /// The numbers over or times the vertices' areas, or their shares of the whole.
    fn weigh(&mut self, p: &mut Process) {
        use options::Weight;
        let total = self.shape.totals.area;
        let old = self.values.first().copied().unwrap_or(0.0);
        for w in [
            Weight::OverArea,
            Weight::TimesArea,
            Weight::OverShare,
            Weight::TimesShare,
        ] {
            if !self.o.weights.contains(&w) {
                continue;
            }
            for v in 0..self.vertices() {
                if self.shape.is_ripped(v) {
                    continue;
                }
                let area = self.shape.area[v];
                let c = self.values[v];
                self.values[v] = match w {
                    Weight::OverArea => div32(c, area),
                    Weight::TimesArea => mul32(c, area),
                    Weight::OverShare => div32(c, div32(area, total)),
                    Weight::TimesShare => mul32(c, div32(area, total)),
                };
            }
            self.keep_range(p, old);
        }
    }

    /// The smallest and the largest number with their vertices (§5).
    fn searched(&self, p: &mut Process) -> [(f32, usize); 2] {
        let first = self.there().next().unwrap_or(0);
        // (FreeSurfer begins with the first vertex though it was left out)
        let start = if p.mode().reproduce() { 0 } else { first };
        let mut found = [(self.values[start], start); 2];
        if first != start || first != 0 {
            p.note(&FS_1628, "the first vertex");
        }
        for v in self.there() {
            let c = self.values[v];
            if c < found[0].0 {
                found[0] = (c, v);
            }
            if c > found[1].0 {
                found[1] = (c, v);
            }
        }
        found
    }

    /// The numbers written beside the surface.
    fn write(&mut self, p: &mut Process, what: &str) -> Result<(), Stop> {
        if !self.o.write {
            return Ok(());
        }
        let name = [
            self.side,
            b".",
            &self.o.surface,
            b".",
            what.as_bytes(),
            b".crv",
        ]
        .concat();
        if larmorx_fs_surf::values::write_values(p, &self.s, &self.values, &name)? != 0 {
            self.failed = true;
        }
        Ok(())
    }
}

/// A surface's own curvatures, over the neighbours of the neighbours too when they come from a fit (the polyhedron's need none); none for
/// a plane.
fn bent(p: &mut Process, o: &Options, shape: &mut Shape) -> Result<Option<Curvatures>, Stop> {
    if !o.discrete {
        shape.set_hops(p, 2)?;
        return shape.curvatures(p);
    }
    let mut c = shape.discrete_curvatures(p, o.signed)?;
    c.gauss_range = extremes(&c.gauss);
    c.mean_range = extremes(&c.mean);
    Ok(Some(c))
}

/// Every number's extremes, those of vertices that are left out too: the first starts both.
fn extremes(v: &[f32]) -> [f32; 2] {
    let first = v.first().copied().unwrap_or(0.0);
    v.iter().fold([first; 2], |[low, high], &c| {
        [
            if c < low { c } else { low },
            if c > high { c } else { high },
        ]
    })
}

/// A quarter of a number over pi.
fn div32_pi(v: f32) -> f64 {
    widen(narrow(div64(widen(div32(v, 4.0)), PI)))
}

/// Every vertex outside a label left out; a point that names no vertex takes the nearest one within a millimetre (§2, step 2).
fn leave_out(s: &Surface, shape: &mut Shape, label: &larmorx_fs_core::labels::Label) {
    let n = shape.vertices();
    let mut kept = vec![false; n];
    let mut near = None;
    let mut ties = Vec::new();
    for q in label.points() {
        let own = usize::try_from(q.vno).ok().filter(|&v| v < n);
        let v = own.or_else(|| {
            let near = near.get_or_insert_with(|| Nearest::new(&s.position));
            near.in_table([q.x, q.y, q.z], 1.0, &mut ties).map(|f| f.0)
        });
        if let Some(v) = v {
            kept[v] = true;
        }
    }
    for (v, _) in kept.iter().enumerate().filter(|(_, k)| !**k) {
        shape.rip(v);
    }
}
