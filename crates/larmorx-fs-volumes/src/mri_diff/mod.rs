// SPDX-License-Identifier: Apache-2.0
//! `mri_diff` (`specs/freesurfer-longitudinal.md` §5): whether two volumes, or two morphs, differ, and in what.
//!
//! [`program`] reads the command line and runs the checks of the headers in FreeSurfer's order; [`values`] compares the
//! voxels, [`tables`] the colour tables, [`morphs`] two morphs, [`report`] is the log.

mod morphs;
mod report;
mod tables;
mod values;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_2088, FS_2102};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::{sub32, widen};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::small::Volumes;
use crate::text::doubles;

const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");

/// The statuses that name a difference.
mod status {
    pub const SIZE: i32 = 101;
    pub const VOXELS: i32 = 102;
    pub const ACQUISITION: i32 = 103;
    pub const GEOMETRY: i32 = 104;
    pub const TYPE: i32 = 105;
    pub const VALUES: i32 = 106;
    pub const ORIENTATION: i32 = 107;
    pub const MORPH: i32 = 201;
    pub const TABLE: i32 = 202;
}

/// The checks that are done.
#[derive(Clone, Copy, Debug)]
struct Checks {
    voxels: bool,
    acquisition: bool,
    geometry: bool,
    kind: bool,
    values: bool,
    orientation: bool,
}

/// What a difference between two values is measured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Measure {
    /// The difference, without its sign or with it.
    Difference { signed: bool },
    /// Between the two values without their signs.
    Magnitudes,
    /// In percent of their mean.
    Percent,
}

/// The command line's settings.
#[derive(Clone, Debug)]
struct Options {
    volumes: [Option<Vec<u8>>; 2],
    checks: Checks,
    thresh: f64,
    count_thresh: i32,
    size_thresh: f64,
    geometry_thresh: f64,
    absolute: bool,
    magnitudes: bool,
    percent: bool,
    roots: bool,
    squares: bool,
    root_mean: bool,
    imaginary: bool,
    log: Vec<u8>,
    difference: Vec<u8>,
    mean: Vec<u8>,
    suspicious: Vec<u8>,
    go_on: bool,
    tables: bool,
    /// `--segdiff`: the label (-1: every one, below: none) and the volume.
    label: Option<(i32, Vec<u8>)>,
    verbose: bool,
    watch: bool,
    only_options: bool,
    /// The call as it was given.
    call: Vec<u8>,
}

impl Options {
    fn new() -> Self {
        Self {
            volumes: Default::default(),
            checks: Checks {
                voxels: true,
                acquisition: true,
                geometry: true,
                kind: true,
                values: true,
                orientation: true,
            },
            thresh: 0.0,
            count_thresh: 0,
            size_thresh: 0.0,
            geometry_thresh: 0.0,
            absolute: true,
            magnitudes: false,
            percent: false,
            roots: false,
            squares: false,
            root_mean: false,
            imaginary: false,
            log: Vec::new(),
            difference: Vec::new(),
            mean: Vec::new(),
            suspicious: Vec::new(),
            go_on: false,
            tables: false,
            label: None,
            verbose: false,
            watch: false,
            only_options: false,
            call: Vec::new(),
        }
    }

    /// The two names.
    fn names(&self) -> [Vec<u8>; 2] {
        self.volumes.clone().map(Option::unwrap_or_default)
    }

    /// The later of `--diffabs` and `--diffpct` wins.
    fn measure(&self) -> Measure {
        if self.percent {
            Measure::Percent
        } else if self.magnitudes {
            Measure::Magnitudes
        } else {
            Measure::Difference {
                signed: !self.absolute,
            }
        }
    }
}

/// The run: its settings and what it has found.
struct Run<'a> {
    p: &'a mut Process,
    o: Options,
    /// The last difference's status.
    found: i32,
    /// An output could not be written (FS-2088).
    unwritten: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_diff");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    let mut o = options(p, args)?;
    for w in &argv {
        o.call.extend_from_slice(w);
        o.call.push(b' ');
    }
    for (k, name) in o.volumes.iter().enumerate() {
        if name.is_none() {
            p.put_out(format!("ERROR: need to spec volume {}\n", k + 1).as_bytes());
            return Ok(1);
        }
    }
    if o.only_options {
        return Ok(0);
    }
    if o.watch {
        let head = report::head(p, &o);
        p.put_out(&head);
    }
    p.put_out(&[&o.call[..], b"\n"].concat());
    report::remove(p, &o.log)?;
    let mut run = Run {
        p,
        o,
        found: 0,
        unwritten: false,
    };
    let found = if is_morph(&run.o.names()[0]) {
        morphs::compare(&mut run)?
    } else {
        run.volumes()?
    };
    if run.unwritten {
        let fix = run.p.mode().fix();
        run.p.note(
            &FS_2088,
            if fix {
                "status 1"
            } else {
                "the status of the comparison"
            },
        );
        if fix {
            return Ok(1);
        }
    }
    Ok(found)
}

fn is_morph(name: &[u8]) -> bool {
    name.ends_with(b".m3z") || name.ends_with(b".m3d")
}

/// A number as `sscanf` reads it: what holds none keeps the value.
fn number(word: &[u8], to: &mut f64) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

/// The options, and the two names among them.
fn options(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::new();
    let mut rest = args;
    while let Some((word, after)) = rest.split_first() {
        if o.watch {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), word, b"\n"].concat());
        }
        rest = after;
        let name = word.to_ascii_lowercase();
        let takes = match &name[..] {
            b"--v1"
            | b"--v2"
            | b"--thresh"
            | b"--count-thresh"
            | b"--res-thresh"
            | b"--geo-thresh"
            | b"--rgb-thresh"
            | b"--log"
            | b"--diff-file"
            | b"--diff"
            | b"--avg-diff"
            | b"--diff_label_suspicious" => 1,
            b"--segdiff" => 2,
            b"--merge-edits" => 4,
            _ => 0,
        };
        if rest.len() < takes {
            // (`--segdiff`'s message says one)
            return Err(p.cmd_arg_n_err(word, if takes == 4 { 4 } else { 1 }));
        }
        let (values, after) = rest.split_at(takes);
        rest = after;
        let c = &mut o.checks;
        match &name[..] {
            b"--help" => {
                p.put_out(USAGE);
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                p.put_out(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"--debug" => o.watch = true,
            b"--verbose" => o.verbose = true,
            b"--checkopts" => o.only_options = true,
            b"--nocheckopts" => o.only_options = false,
            b"--notallow-res" => c.voxels = false,
            b"--notallow-acq" => c.acquisition = false,
            b"--notallow-geo" => c.geometry = false,
            b"--notallow-prec" => c.kind = false,
            b"--notallow-pix" => c.values = false,
            b"--notallow-ori" => c.orientation = false,
            b"--notallow-type" | b"--rgb-thresh" => {}
            b"--qa" => (c.values, c.geometry) = (false, false),
            b"--pix-only" | b"--pixonly" | b"--po" => {
                *c = Checks {
                    voxels: false,
                    acquisition: false,
                    geometry: false,
                    kind: false,
                    values: true,
                    orientation: false,
                };
            }
            b"--count" => c.values = true,
            b"--thresh" => number(&values[0], &mut o.thresh),
            b"--count-thresh" => o.count_thresh = sscanf_i32(&values[0]).unwrap_or(o.count_thresh),
            b"--res-thresh" => {
                number(&values[0], &mut o.size_thresh);
                c.voxels = true;
            }
            b"--geo-thresh" => {
                number(&values[0], &mut o.geometry_thresh);
                c.voxels = true;
            }
            b"--no-absdiff" => o.absolute = false,
            b"--absdiff" => o.absolute = true,
            b"--diffabs" => o.magnitudes = true,
            b"--diffpct" => o.percent = true,
            b"--rss" => o.roots = true,
            b"--ssd" => o.squares = true,
            b"--rms" => (o.root_mean, c.values) = (true, true),
            b"--diff-imag" => o.imaginary = true,
            b"--log" | b"--diff-file" => o.log.clone_from(&values[0]),
            b"--diff" => {
                o.difference.clone_from(&values[0]);
                c.values = true;
            }
            b"--avg-diff" => o.mean.clone_from(&values[0]),
            b"--diff_label_suspicious" => o.suspicious.clone_from(&values[0]),
            b"--no-exit-on-diff" | b"--no-exit-on-error" => o.go_on = true,
            b"--diff-ctab" => o.tables = true,
            b"--segdiff" => {
                o.label = Some((sscanf_i32(&values[0]).unwrap_or(-2), values[1].clone()));
                *c = Checks {
                    voxels: true,
                    acquisition: true,
                    geometry: false,
                    kind: true,
                    values: false,
                    orientation: true,
                };
            }
            b"--merge-edits" => return Err(Stop::Exit(exit_status(merge(p, values)?))),
            b"--v1" => o.volumes[0] = Some(values[0].clone()),
            b"--v2" => o.volumes[1] = Some(values[0].clone()),
            _ => match o.volumes.iter_mut().find(|v| v.is_none()) {
                Some(v) => *v = Some(word.clone()),
                None => {
                    p.put_err(&[b"ERROR: Option ", &word[..], b" unknown\n"].concat());
                    if larmorx_fs_core::cmdargs::is_single_dash(word) {
                        p.put_err(&[b"       Did you really mean -", &word[..], b" ?\n"].concat());
                    }
                    return Err(Stop::Exit(255));
                }
            },
        }
    }
    Ok(o)
}

/// `--merge-edits <new> <old> <edited> <out>`: the new volume with what was edited by hand in the old one.
fn merge(p: &mut Process, names: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut reader = Volumes::default();
    let mut read = |p: &mut Process, k: usize| reader.need(p, &names[k]);
    let (new, old, edited) = (read(p, 0)?, read(p, 1)?, read(p, 2)?);
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth, m.nframes];
    if size(&new) != size(&old) || size(&new) != size(&edited) {
        if p.mode().fix() {
            p.note(&FS_2102, "an error");
            return Err(crate::ends::failed(
                p,
                &[b"ERROR: --merge-edits needs three volumes of one size"],
            ));
        }
        p.note(&FS_2102, "the voxels where the volumes have them");
    }
    let mut out = new;
    let count = values::merged(p, &mut out, &old, &edited)?;
    p.put_out(format!("MRIapplyEdits(): copying {count} from man to new\n").as_bytes());
    p.write_named(&mut out, &names[3])
}

impl Run<'_> {
    /// Two volumes: the checks in FreeSurfer's order.
    fn volumes(&mut self) -> Result<i32, Stop> {
        let mut reader = Volumes::default();
        let names = self.o.names();
        let mut read = |p: &mut Process, k: usize| reader.need(p, &names[k]);
        let (mut a, mut b) = (read(self.p, 0)?, read(self.p, 1)?);
        self.sizes(&a, &b)?;
        let c = self.o.checks;
        if c.voxels {
            self.voxel_sizes(&a, &b)?;
        }
        if c.acquisition {
            self.acquisition(&a, &b)?;
        }
        if c.geometry {
            self.geometry(&a, &b)?;
        }
        if c.kind && a.kind != b.kind {
            let line = format!("Volumes differ in precision {} {}\n", a.kind, b.kind);
            self.differ(status::TYPE, line.as_bytes(), line.as_bytes())?;
        }
        if c.values {
            values::compare(self, &mut a, &mut b)?;
        }
        if let Some((label, name)) = self.o.label.clone().filter(|(label, _)| *label >= -1) {
            values::label(self, &a, &b, label, &name)?;
        }
        if c.orientation {
            let [x, y] = [&a, &b].map(|m| {
                let mut text = [0; 4];
                self.p.dircos_to_orientation_string(&m.geom, &mut text);
                String::from_utf8_lossy(&text[..3]).into_owned()
            });
            if x != y {
                let line = format!("Volumes differ in orientation {x} {y}\n");
                self.differ(status::ORIENTATION, line.as_bytes(), line.as_bytes())?;
            }
        }
        if self.o.tables && tables::compare(self.p, &a, &b, self.o.verbose) {
            self.found = status::TABLE;
        }
        Ok(self.found)
    }

    /// A difference: its lines said, the log written anew with its own; the end, unless the rest is asked for.
    fn differ(&mut self, status: i32, said: &[u8], logged: &[u8]) -> Result<(), Stop> {
        self.p.put_out(said);
        report::write(self.p, &self.o, logged)?;
        self.found = status;
        if self.o.go_on || self.unwritten {
            self.ended_early(status)
        } else {
            Err(Stop::Exit(status))
        }
    }

    /// (With an output that could not be written the run ends in [`program`], which knows it.)
    fn ended_early(&mut self, status: i32) -> Result<(), Stop> {
        if self.o.go_on || self.p.mode().fix() {
            Ok(())
        } else {
            Err(Stop::Exit(status))
        }
    }

    fn sizes(&mut self, a: &Mri, b: &Mri) -> Result<(), Stop> {
        let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth, m.nframes];
        let (x, y) = (size(a), size(b));
        if x == y {
            return Ok(());
        }
        let line = |k: i32, [w, h, d, f]: [i32; 4]| format!("v{k}dim {w} {h} {d} {f}\n");
        let (rows, what) = (line(1, x) + &line(2, y), "Volumes differ in dimension\n");
        self.differ(
            status::SIZE,
            [what, &rows].concat().as_bytes(),
            [&rows, what].concat().as_bytes(),
        )?;
        Err(Stop::Exit(status::SIZE))
    }

    fn voxel_sizes(&mut self, a: &Mri, b: &Mri) -> Result<(), Stop> {
        let size = |m: &Mri| [m.geom.xsize, m.geom.ysize, m.geom.zsize];
        let (x, y) = (size(a), size(b));
        let d = [0, 1, 2].map(|k| sub32(x[k], y[k]));
        if !d.iter().any(|&v| widen(v).abs() > self.o.size_thresh) {
            return Ok(());
        }
        let row = |name: &str, v: [f32; 3]| doubles(&format!("{name} %f %f %f\n"), &v.map(widen));
        let (rows, what) = (
            [row("v1res", x), row("v2res", y)].concat(),
            &b"Volumes differ in resolution\n"[..],
        );
        self.differ(
            status::VOXELS,
            &[what, &rows, &row("diff", d)].concat(),
            &[&rows, what].concat(),
        )
    }

    fn acquisition(&mut self, a: &Mri, b: &Mri) -> Result<(), Stop> {
        let of = |m: &Mri| [m.flip_angle, widen(m.tr), widen(m.te), widen(m.ti)];
        let (x, y) = (of(a), of(b));
        if x == y {
            return Ok(());
        }
        let row =
            |name: &str, v: [f64; 4]| doubles(&format!("{name} fa=%f tr=%f te=%f ti=%f\n"), &v);
        let (rows, what) = (
            [row("v1acq", x), row("v2acq", y)].concat(),
            &b"Volumes differ in acquisition parameters\n"[..],
        );
        self.differ(
            status::ACQUISITION,
            &[what, &rows].concat(),
            &[&rows, what].concat(),
        )
    }

    fn geometry(&mut self, a: &Mri, b: &Mri) -> Result<(), Stop> {
        let (x, y) = (
            self.p.extract_i_to_r(&a.geom)?,
            self.p.extract_i_to_r(&b.geom)?,
        );
        for r in 1..=4 {
            for c in 1..=4 {
                let d = sub32(x.at(r, c), y.at(r, c));
                let d = widen(d).abs();
                if d > self.o.geometry_thresh {
                    let said = doubles(
                        &format!("Volumes differ in geometry row={r} col={c} diff=%f (%g)\n"),
                        &[d, d],
                    );
                    let last = doubles(
                        &format!("Volumes differ in geometry vox2ras r={r} c={c} %f\n"),
                        &[d],
                    );
                    let first = &b"v1 vox2ras ----------\n"[..];
                    let logged = [
                        first,
                        &matrix(&x),
                        b"v2 vox2ras ---------\n",
                        &matrix(&y),
                        &last,
                    ]
                    .concat();
                    self.differ(status::GEOMETRY, &said, &logged)?;
                }
            }
        }
        Ok(())
    }
}

/// A matrix's four rows in the log.
fn matrix(m: &Matrix) -> Vec<u8> {
    crate::text::four_rows("% .5f  % .5f  % .5f  % .5f;\n", m)
}
