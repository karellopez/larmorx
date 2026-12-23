// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_ca_label`'s program (`mris_ca_label/mris_ca_label.cpp` 1-615): the entry point [`run`]
//! (registered as `mris_ca_label` in the crate's `PROGRAMS`), [`main`], the options
//! ([`get_option`]), the most likely labels of an icosahedron (`-ml-annot`, [`ml_annot`]) and the
//! cortex label's correction ([`relabel_unknowns_with_cortex_label`]).
//!
//! `mris_ca_label [options] <subject> <hemi> <canonical surface> <classifier> <output file>`. The
//! version options (only those: status 0); the options while the next argument starts with `-`,
//! compared without case: `--help`, `--usage` (the help, status 1), `--version` (the version on
//! standard error, status 1), `-ml-annot <gcs> <order> <annot>`, `-SDIR <dir>`, `-aseg <volume>`,
//! `-surf_dir <name>`, `-MINAREA <fraction>`, `-ORIG <name>`, `-LONG`, `-NOVAR`, `-nbrs <n>`, `-seed
//! <n>`; then by the first letter: `F <n>`, `L <label>`, `T <table>`, `V <vertex>`, `W <n> <prefix>`, `R
//! <annot>`, `P <volume>`, `H` and `U` (the help, status 1); anything else `unknown option <arg>` on
//! standard error, status 1. Then `SUBJECTS_DIR` must be set or given, and five arguments left (else
//! the help, status 1).
//!
//! The atlas read (`gcsa::gcsa_read`), `<subjects>/<subject>/surf/<hemi>.smoothwm` read, its
//! neighbourhood set to 2 hops, its curvature computed, its positions saved as original; the
//! registered sphere read, the atlas's inputs computed; the vertices put on the sphere of
//! radius 100. Without `-R`: the vertices classified, corrected with the aseg, relabelled as a
//! Markov field, corrected again, the small islands relabelled; with `-R` the annotation read
//! (and with `-LONG` relabelled). Then the mode filter (10 passes), with `-L` the vertices outside
//! the cortex label cleared and the unknown ones in it classified again, the annotation written,
//! and with `-P` the probabilities.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-ca-label.md`):
//! FS-1681..FS-1688 (the atlas and the labelling: fs.surf's `gcsa`), FS-1689 (an option's value
//! missing), FS-1690 (names past FreeSurfer's buffers), FS-1691 (`-V` with a vertex the surface does
//! not have), FS-1692 (`-R` with an annotation that cannot be read: labelled as if empty), FS-1693
//! (`-P` with `-R`: a crash), FS-1694 (the probabilities not written: status 0), FS-1695 (`-ml-annot`
//! with an order that is not a number), FS-1696 (a spherical surface that is not there: a crash).

use std::io::Write;

use larmorx_core::defects::{
    FS_1686, FS_1689, FS_1690, FS_1691, FS_1692, FS_1693, FS_1694, FS_1695, FS_1696,
};
use larmorx_freesurfer_core::cscan::{Bytes, Call};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f, strtol10};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{nint, stricmp};
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::annotation::{
    annotation_to_name, read_named_annotation_table, set_atable_from_ctable,
};
use larmorx_freesurfer_io::colortab::ctab_entry_name_to_annotation;
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::gcsa::{self, Snapshots};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_surf::{
    annot, discrete, labelmap, labelsurf, nbhd, positions, project, props6, readwrite, valrest,
    vpos,
};

use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_ca_label";

/// `mris_ca_label.help.xml`, the text `print_help` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_ca_label.help.xml");

/// `STRLEN`: the program's name buffers.
const STRLEN: usize = 1024;
/// `NORM_MEAN`: `which_norm`.
const NORM_MEAN: i32 = 0;
/// `MARK_RELABEL`: the mark of a vertex to classify again.
const MARK_RELABEL: i16 = 2;
/// `-ml-annot`'s passes of the mode filter.
const ML_FILTER: i32 = 2;

/// The settings the options give (the file-scope variables of `mris_ca_label.cpp`).
struct Options {
    min_area_pct: f64,
    read_fname: Option<String>,
    prob_fname: Option<String>,
    nbrs: i32,
    filter: i32,
    orig_name: String,
    aseg: Option<Mri>,
    surf_dir: String,
    subjects_dir: String,
    snapshots: Snapshots,
    novar: bool,
    refine: bool,
    cortex_label: Option<Label>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            min_area_pct: 0.1,
            read_fname: None,
            prob_fname: None,
            nbrs: 2,
            filter: 10,
            orig_name: "smoothwm".to_owned(),
            aseg: None,
            surf_dir: "surf".to_owned(),
            subjects_dir: String::new(),
            snapshots: Snapshots::default(),
            novar: false,
            refine: false,
            cortex_label: None,
        }
    }
}

/// `mris_ca_label`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `print_help()`: the help on standard output, then status 1 (also for `usage_exit(0)`).
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// `ErrorExit(code, message)`.
fn fail(g: &mut Globals, r: &mut Run, code: i32, message: &str) -> Fatal {
    match log::error_exit(g, r.err, code, message) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// An option without its value (FS-1689). FreeSurfer reads the `NULL` after the last argument:
/// `crashes`, or `line` with `(null)` in the value's place and then the help, as the arguments
/// are then too few; by default the option named on standard error and status 1.
fn missing(g: &mut Globals, r: &mut Run, opt: &str, line: Option<String>) -> Fatal {
    let what = match &line {
        None => "crashes (status 139)",
        Some(_) => "takes '(null)' for it",
    };
    g.notices.add(
        &FS_1689,
        format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and {what}"),
    );
    if g.notices.reproduce() {
        let Some(line) = line else {
            return r.crash();
        };
        let _ = r.out.write_all(line.as_bytes());
        return no_subjects_dir(g, r).unwrap_or_else(|| print_help(g, r));
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    Fatal::Exit(1)
}

/// Whether `SUBJECTS_DIR` is missing from the environment, and the end that gives.
fn no_subjects_dir(g: &mut Globals, r: &mut Run) -> Option<Fatal> {
    if r.env.get("SUBJECTS_DIR").is_some() {
        return None;
    }
    let m = format!("{}: SUBJECTS_DIR not defined in environment", g.progname);
    Some(fail(g, r, ERROR_BADPARM, &m))
}

/// A name FreeSurfer copies into a buffer of 1,024 bytes: longer ones abort it (FS-1690).
fn fits(g: &mut Globals, r: &mut Run, what: &str, len: usize, room: usize) -> Result<(), Fatal> {
    if len < room {
        return Ok(());
    }
    g.notices.add(
        &FS_1690,
        format!("{NAME}: {what} of {len} bytes is taken whole (FreeSurfer's buffer holds {}: it aborts)", room - 1),
    );
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(())
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let name = rest[0].clone();
    let option = &name[1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    let value = rest.get(1).cloned();
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "ml-annot") {
        return Err(ml_annot(g, r, sg, &rest[1..])?);
    }
    if is(g, "SDIR") {
        let Some(v) = value else {
            return Err(missing(g, r, &name, None));
        };
        fits(g, r, "the subjects' folder", v.len(), STRLEN)?;
        let _ = writeln!(r.out, "using {v} as subjects directory");
        o.subjects_dir = v;
        return Ok(1);
    }
    if is(g, "aseg") {
        let Some(v) = value else {
            return Err(missing(g, r, &name, None));
        };
        o.aseg = mri_read_volume(g, r.out, r.err, r.env, r.dir, &v)?;
        if o.aseg.is_none() {
            let m = format!("{}: could not open {v}", g.progname);
            return Err(fail(g, r, ERROR_BADFILE, &m));
        }
        let _ = writeln!(r.out, "using {v} aseg volume to correct midline");
        return Ok(1);
    }
    if is(g, "surf_dir") {
        let line = |v: &str| format!("using {v} instead of surf for subdirectory search\n");
        let Some(v) = value else {
            return Err(missing(g, r, &name, Some(line("(null)"))));
        };
        let _ = r.out.write_all(line(&v).as_bytes());
        o.surf_dir = v;
        return Ok(1);
    }
    if is(g, "MINAREA") {
        let Some(v) = value else {
            return Err(missing(g, r, &name, None));
        };
        o.min_area_pct = atof(v.as_bytes());
        let _ = writeln!(
            r.out,
            "setting minimum area threshold for connectivity to {}",
            fmt_f(o.min_area_pct, 2, 2)
        );
        if o.min_area_pct < 0.0 || o.min_area_pct > 1.0 {
            let m = format!("{}: MIN_AREA_PCT must be in [0,1]\n", g.progname);
            return Err(fail(g, r, ERROR_BADPARM, &m));
        }
        return Ok(1);
    }
    if is(g, "ORIG") {
        let line = |v: &str| format!("using {v} as original surface\n");
        let Some(v) = value else {
            return Err(missing(g, r, &name, Some(line("(null)"))));
        };
        let _ = r.out.write_all(line(&v).as_bytes());
        o.orig_name = v;
        return Ok(1);
    }
    if is(g, "LONG") {
        o.refine = true;
        let _ = writeln!(r.out, "will refine the initial labeling read-in from -R ");
        return Ok(0);
    }
    if is(g, "NOVAR") {
        o.novar = true;
        let _ = writeln!(r.out, "setting all covariance matrices to the identity...");
        return Ok(0);
    }
    if is(g, "nbrs") {
        let Some(v) = value else {
            return Err(missing(g, r, &name, None));
        };
        o.nbrs = atoi(v.as_bytes());
        let _ = writeln!(r.err, "using neighborhood size={}", o.nbrs);
        return Ok(1);
    }
    if is(g, "seed") {
        let Some(v) = value else {
            return Err(missing(g, r, &name, None));
        };
        set_random_seed(g, strtol10(v.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number generator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'F') => {
            let Some(v) = value else {
                return Err(missing(g, r, &name, None));
            };
            o.filter = atoi(v.as_bytes());
            let _ = writeln!(
                r.out,
                "applying mode filter {} times before writing...",
                o.filter
            );
            Ok(1)
        }
        Some(b'L') => {
            let Some(v) = value else {
                return Err(missing(g, r, &name, None));
            };
            o.cortex_label = label_read(g, r.env, r.out, r.err, r.dir, None, &v)?;
            if o.cortex_label.is_none() {
                return Err(fail(g, r, ERROR_NOFILE, ""));
            }
            Ok(1)
        }
        Some(b'T') => {
            let Some(v) = value else {
                return Err(missing(g, r, &name, None));
            };
            let status = read_named_annotation_table(
                g,
                r.env,
                r.out,
                r.err,
                r.dir,
                &mut sg.atable,
                v.as_bytes(),
            );
            if status != NO_ERROR {
                let m = format!("{}: could not read annotation file {v}...\n", g.progname);
                return Err(fail(g, r, ERROR_BADFILE, &m));
            }
            Ok(1)
        }
        Some(b'V') => {
            let Some(v) = value else {
                return Err(missing(g, r, &name, None));
            };
            g.gdiag_no = atoi(v.as_bytes());
            let _ = writeln!(
                r.out,
                "printing diagnostic information about vertex {}",
                g.gdiag_no
            );
            Ok(1)
        }
        Some(b'W') => {
            let Some(v) = value else {
                return Err(missing(g, r, &name, None));
            };
            o.snapshots.every = atoi(v.as_bytes());
            let line = |v: &str, n: i32| {
                format!("writing out snapshots of gibbs process every {n} iterations to {v}\n")
            };
            let Some(v) = rest.get(2) else {
                let line = line("(null)", o.snapshots.every);
                return Err(missing(g, r, &name, Some(line)));
            };
            o.snapshots.fname = v.clone();
            let _ = r.out.write_all(line(v, o.snapshots.every).as_bytes());
            Ok(2)
        }
        Some(b'R') => {
            let line = |v: &str| format!("reading precomputed parcellation from {v}...\n");
            let Some(v) = value else {
                return Err(missing(g, r, &name, Some(line("(null)"))));
            };
            let _ = r.out.write_all(line(&v).as_bytes());
            o.read_fname = Some(v);
            Ok(1)
        }
        Some(b'P') => {
            let line = |v: &str| format!("saving vertex label probability to {v}...\n");
            let Some(v) = value else {
                return Err(missing(g, r, &name, Some(line("(null)"))));
            };
            let _ = r.out.write_all(line(&v).as_bytes());
            o.prob_fname = Some(v);
            Ok(1)
        }
        Some(b'H') | Some(b'U') => Err(print_help(g, r)),
        _ => {
            let _ = writeln!(r.err, "unknown option {name}");
            Err(Fatal::Exit(1))
        }
    }
}

/// `-ml-annot <gcs> <order> <annot>` on the arguments after it: the icosahedron of that order at radius
/// 100, the atlas `$FREESURFER_HOME/average/<gcs>`, each vertex's most likely label
/// (`GCSAbuildMostLikelyLabels`; FS-1681), two passes of the mode filter, the annotation written;
/// the program's end.
fn ml_annot(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    args: &[String],
) -> Result<Fatal, Fatal> {
    let [gcsfile, order, outannot, ..] = args else {
        let _ = writeln!(
            r.out,
            "ERROR: -ml-annot requires 3 args: gcs icoorder outannot"
        );
        return Ok(Fatal::Exit(1));
    };
    let mut b = Bytes::new(order.as_bytes());
    let icoorder = match Call::new().i32(&mut b, &mut g.errno) {
        Some(n) => n,
        None => {
            // `sscanf` leaves the `int` it was to fill as it was: never set
            g.notices.add(
                &FS_1695,
                format!(
                    "{NAME}: -ml-annot's order '{order}' is not a number: FreeSurfer goes on with \
                     what its memory held"
                ),
            );
            if !g.notices.reproduce() {
                let _ = writeln!(r.err, "{NAME}: -ml-annot: '{order}' is not an order");
                return Ok(Fatal::Exit(1));
            }
            0
        }
    };
    let _ = writeln!(r.out, "ML Label: {gcsfile} {icoorder} {outannot}");
    let dir = r.dir;
    let Some(mut ico) = labelmap::read_ico_by_order(g, sg, &mut r.io(), dir, icoorder, 100.0)?
    else {
        return Ok(Fatal::Exit(1));
    };
    let fsh = r
        .env
        .get("FREESURFER_HOME")
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = format!("{fsh}/average/{gcsfile}");
    fits(g, r, "the atlas's name", name.len(), 2000)?;
    let _ = writeln!(r.out, "Reading gcsa from {name}");
    let Some(gcsa) = gcsa::gcsa_read(g, sg, &mut r.io(), dir, &name)? else {
        return Ok(Fatal::Exit(1));
    };
    ico.ct = gcsa.ct.clone();
    let _ = writeln!(r.out, "Building most likely labels");
    gcsa::build_most_likely_labels(g, &mut r.io(), &gcsa, &mut ico)?;
    let _ = writeln!(r.out, "Filtering labels");
    valrest::mode_filter_annotations(g, sg, &mut r.io(), dir, &mut ico, ML_FILTER)?;
    let err = annot::write_annotation(g, sg, &mut r.io(), dir, &mut ico, outannot, true)?;
    Ok(Fatal::Exit(i32::from(err != NO_ERROR)))
}

/// `if(Gdiag_no >= 0) printf("vertex %d: label %s\n", ...)`. (A vertex the surface does not have, which only
/// `reproduce` gets this far with: FreeSurfer reads outside the vertices, FS-1691.)
fn show_vertex(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    mris: &Mris,
) -> Result<(), Fatal> {
    let Ok(vno) = usize::try_from(g.gdiag_no) else {
        return Ok(());
    };
    if g.gdiag_no >= mris.nvertices {
        return Err(r.crash());
    }
    let a = mris.vertex(vno).annotation;
    let (name, _) = annotation_to_name(g, r.env, r.out, r.err, r.dir, &mut sg.atable, a);
    let _ = r.out.write_all(format!("vertex {vno}: label ").as_bytes());
    let _ = r.out.write_all(&name);
    let _ = r.out.write_all(b"\n");
    Ok(())
}

/// `relabel_unknowns_with_cortex_label(gcsa, mris, cortex_label)`: every vertex outside the label gets
/// annotation 0; inside it, one whose annotation is 0 or below, or the colour table's
/// `Medial_wall`, `unknown` or `corpuscallosum`, is marked and takes its most likely label but these
/// (`GCSAreclassifyMarked`).
fn relabel_unknowns_with_cortex_label(
    g: &mut Globals,
    r: &mut Run,
    gcsa: &gcsa::Gcsa,
    nodes: &gcsa::Nodes,
    mris: &mut Mris,
    cortex_label: &Label,
) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "rationalizing unknown annotations with cortex label");
    let ct = mris.ct.clone().expect("the atlas's colour table");
    let mut exclude = Vec::new();
    for name in ["Medial_wall", "unknown", "corpuscallosum"] {
        let annot = ctab_entry_name_to_annotation(g, name.as_bytes(), &ct);
        if annot >= 0 {
            exclude.push(annot);
            let _ = writeln!(r.out, "relabeling {name} label...");
        }
    }
    discrete::clear_marks(mris);
    labelsurf::label_mark(g, cortex_label, mris);
    let mut marked = 0;
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let shown = vno as i64 == i64::from(g.gdiag_no);
        let v = mris.vertex_mut(vno);
        if v.marked == 0 {
            if shown {
                let _ = writeln!(
                    r.out,
                    "vertex not in cortex.label - changing annotation to unknown"
                );
            }
            v.annotation = 0;
            continue;
        }
        if v.annotation <= 0 {
            if shown {
                let _ = writeln!(
                    r.out,
                    "vertex label unknown but in cortex.label - marking for reclassification"
                );
            }
            v.marked = MARK_RELABEL;
            marked += 1;
        }
        if exclude.contains(&v.annotation) {
            if shown {
                let _ = writeln!(
                    r.out,
                    "vertex label in exclude list - marking for reclassification"
                );
            }
            v.marked = MARK_RELABEL;
            marked += 1;
        }
    }
    let _ = writeln!(r.out, "{marked} vertices marked for relabeling...");
    gcsa::reclassify_marked(g, &mut r.io(), gcsa, nodes, mris, MARK_RELABEL, &exclude)
}

/// The atlas's colour table is needed by what the options ask for and is not there (FS-1686).
fn needs_table(g: &mut Globals, r: &mut Run, atlas: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1686,
        format!("{NAME}: {atlas} holds no colour table: FreeSurfer crashes at the first name it looks up"),
    );
    if g.notices.reproduce() {
        return Err(r.crash());
    }
    let m = format!("{}: {atlas} holds no color table", g.progname);
    Err(fail(g, r, ERROR_BADFILE, &m))
}

/// Whether every vertex's canonical position is still the origin: a sphere whose reader failed without
/// setting the library's error code (a file that is not there is looked for as GIFTI).
fn nothing_read(mris: &Mris) -> bool {
    (0..usize::try_from(mris.nvertices).unwrap_or(0)).all(|vno| {
        let v = mris.vertex(vno);
        v.cx == 0.0 && v.cy == 0.0 && v.cz == 0.0
    })
}

/// `mris_ca_label`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut rest = program::start(g, r, NAME, args)?;
    let start = Timer::new();
    let mut sg = SurfGlobals::default();
    let mut o = Options::default();
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut sg, &mut o, &rest)?;
        let take = (1 + n).min(rest.len());
        rest.drain(..take);
    }
    if o.subjects_dir.is_empty() {
        if let Some(end) = no_subjects_dir(g, r) {
            return Err(end);
        }
        let v = r
            .env
            .get("SUBJECTS_DIR")
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default();
        fits(g, r, "SUBJECTS_DIR", v.len(), STRLEN)?;
        o.subjects_dir = v;
    }
    let [subject_name, hemi, canon_surf_name, atlas, out_fname, ..] = &rest[..] else {
        return Err(print_help(g, r));
    };
    let dir = r.dir;
    if o.read_fname.is_some() && o.prob_fname.is_some() && !g.notices.reproduce() {
        g.notices.add(
            &FS_1693,
            format!("{NAME}: -P with -R: no probability is computed for an annotation that is read (FreeSurfer crashes after it wrote the annotation)"),
        );
        let m = format!("{}: -P cannot be used with -R", g.progname);
        return Err(fail(g, r, ERROR_BADPARM, &m));
    }

    let version = get_version();
    let _ = writeln!(r.out, "{version}\n  {version}");
    let _ = r.out.flush();
    let _ = writeln!(r.out, "reading atlas from {atlas}...");
    let Some(mut gcsa) = gcsa::gcsa_read(g, &mut sg, &mut r.io(), dir, atlas)? else {
        let m = format!("{}: could not read classifier from {atlas}", g.progname);
        return Err(fail(g, r, ERROR_NOFILE, &m));
    };

    let mut fname = format!(
        "{}/{subject_name}/{}/{hemi}.{}",
        o.subjects_dir, o.surf_dir, o.orig_name
    );
    if fname.len() >= STRLEN {
        g.notices.add(
            &FS_1690,
            format!(
                "{NAME}: the surface's name of {} bytes is taken whole (FreeSurfer cuts it at 1,023)",
                fname.len()
            ),
        );
        if g.notices.reproduce() {
            let mut end = STRLEN - 1;
            while !fname.is_char_boundary(end) {
                end -= 1;
            }
            fname.truncate(end);
            let _ = writeln!(r.err, "main: Truncation on line 149");
        }
    }
    let _ = writeln!(r.out, "reading surface from {fname}...");
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut r.io(), dir, &fname, true)? else {
        let m = format!(
            "{}: could not read surface file {fname} for {subject_name}",
            g.progname
        );
        return Err(fail(g, r, ERROR_NOFILE, &m));
    };
    nbhd::reset_neighborhood_size(g, &mut r.io(), &mut mris, o.nbrs)?;
    mris.ct = gcsa.ct.clone();
    set_atable_from_ctable(g, r.out, r.err, &mut sg.atable, gcsa.ct.as_ref());
    if g.gdiag_no >= mris.nvertices {
        g.notices.add(
            &FS_1691,
            format!(
                "{NAME}: -V {}: the surface has {} vertices (FreeSurfer reads outside them)",
                g.gdiag_no, mris.nvertices
            ),
        );
        if !g.notices.reproduce() {
            let m = format!(
                "{}: -V {}: the surface has {} vertices",
                g.progname, g.gdiag_no, mris.nvertices
            );
            return Err(fail(g, r, ERROR_BADPARM, &m));
        }
    }

    props6::compute_second_fundamental_form(g, &mut sg, &mut r.io(), dir, &mut mris)?;
    positions::save_vertex_positions(g, &mut r.io(), &mut mris, ORIGINAL_VERTICES)?;
    let err =
        vpos::read_canonical_coordinates(g, &mut sg, &mut r.io(), dir, &mut mris, canon_surf_name)?;
    let unread = err == NO_ERROR && nothing_read(&mris);
    if unread {
        g.notices.add(
            &FS_1696,
            format!("{NAME}: the spherical surface {canon_surf_name} cannot be read: FreeSurfer takes every vertex at the origin and crashes"),
        );
    }
    if err != NO_ERROR || (unread && !g.notices.reproduce()) {
        let m = format!(
            "{}: could not read spherical coordinate system from {canon_surf_name} for {subject_name}",
            g.progname
        );
        return Err(fail(g, r, ERROR_NOFILE, &m));
    }
    let err = gcsa::load_default_data(
        g,
        &mut sg,
        &mut r.io(),
        dir,
        &mut gcsa,
        &mut mris,
        false,
        NORM_MEAN,
    )?;
    if err != 0 {
        return Err(Fatal::Exit(err));
    }
    if o.novar {
        gcsa::set_covariances_to_identity(g, &mut r.io(), &mut gcsa)?;
    }
    positions::restore_vertex_positions(g, &mut r.io(), &mut mris, CANONICAL_VERTICES)?;
    project::project_onto_sphere(g, &mut r.io(), &mut mris, 100.0);
    positions::save_vertex_positions(g, &mut r.io(), &mut mris, CANONICAL_VERTICES)?;

    let nodes = gcsa.nodes(g, &mut r.io(), &mris)?;
    let mut probs = None;
    match &o.read_fname {
        None => {
            let _ = writeln!(r.out, "labeling surface...");
            probs = Some(gcsa::gcsa_label(
                g,
                &mut sg,
                &mut r.io(),
                dir,
                &gcsa,
                &nodes,
                &mut mris,
            )?);
            show_vertex(g, r, &mut sg, &mris)?;
            if let Some(aseg) = &o.aseg {
                gcsa::relabel_with_aseg(g, &mut sg, &mut r.io(), &gcsa, &nodes, &mut mris, aseg)?;
            }
            let _ = writeln!(r.out, "relabeling using gibbs priors...");
            gcsa::reclassify_using_gibbs_priors(
                g,
                &mut sg,
                &mut r.io(),
                dir,
                &gcsa,
                &nodes,
                &mut mris,
                &o.snapshots,
            )?;
            show_vertex(g, r, &mut sg, &mris)?;
            if let Some(aseg) = &o.aseg {
                gcsa::relabel_with_aseg(g, &mut sg, &mut r.io(), &gcsa, &nodes, &mut mris, aseg)?;
            }
            finish_labels(g, r, &mut sg, &gcsa, &nodes, &mut mris, &o)?;
        }
        Some(name) => {
            let err =
                annot::read_annotation(g, &mut sg, &mut r.io(), dir, &mut mris, name, -1, None)?;
            if err != NO_ERROR {
                g.notices.add(
                    &FS_1692,
                    format!(
                        "{NAME}: the annotation {name} cannot be read (FreeSurfer goes on as if \
                         every vertex had none, and ends with status 0)"
                    ),
                );
                if !g.notices.reproduce() {
                    let m = format!("{}: could not read annotation file {name}", g.progname);
                    return Err(fail(g, r, ERROR_NOFILE, &m));
                }
            }
            if o.refine {
                gcsa::reclassify_using_gibbs_priors(
                    g,
                    &mut sg,
                    &mut r.io(),
                    dir,
                    &gcsa,
                    &nodes,
                    &mut mris,
                    &o.snapshots,
                )?;
                show_vertex(g, r, &mut sg, &mris)?;
                finish_labels(g, r, &mut sg, &gcsa, &nodes, &mut mris, &o)?;
            }
        }
    }

    valrest::mode_filter_annotations(g, &mut sg, &mut r.io(), dir, &mut mris, o.filter)?;
    show_vertex(g, r, &mut sg, &mris)?;
    if let Some(label) = &o.cortex_label {
        if mris.ct.is_none() {
            needs_table(g, r, atlas)?;
        }
        relabel_unknowns_with_cortex_label(g, r, &gcsa, &nodes, &mut mris, label)?;
    }

    let _ = writeln!(r.out, "writing output to {out_fname}...");
    let err = annot::write_annotation(g, &mut sg, &mut r.io(), dir, &mut mris, out_fname, true)?;
    if err != NO_ERROR {
        let m = format!(
            "{}: could not write annot file {out_fname} for {subject_name}",
            g.progname
        );
        return Err(fail(g, r, ERROR_NOFILE, &m));
    }
    if let Some(name) = &o.prob_fname {
        let _ = writeln!(r.out, "Writing probs to {name}");
        let Some(probs) = &mut probs else {
            // `MRIwrite(NULL, ...)`
            g.notices.add(
                &FS_1693,
                format!("{NAME}: -P with -R: no probability is computed for an annotation that is read (FreeSurfer crashes after it wrote the annotation)"),
            );
            return Err(r.crash());
        };
        let status = mri_write(
            g,
            r.out,
            r.err,
            r.env,
            dir,
            probs,
            name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
        if status != NO_ERROR {
            g.notices.add(
                &FS_1694,
                format!("{NAME}: the probabilities could not be written to {name} (FreeSurfer ends with status 0)"),
            );
            if !g.notices.reproduce() {
                let m = format!("{}: could not write {name}", g.progname);
                return Err(fail(g, r, ERROR_BADFILE, &m));
            }
        }
    }
    let msec = start.milliseconds();
    let seconds = nint(g, f64::from(msec as f32 / 1000.0));
    let _ = writeln!(
        r.out,
        "classification took {} minutes and {} seconds.",
        seconds / 60,
        seconds % 60
    );
    Ok(())
}

/// What follows the Markov field: the small islands relabelled, and with `-W` the last snapshot.
fn finish_labels(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    gcsa: &gcsa::Gcsa,
    nodes: &gcsa::Nodes,
    mris: &mut Mris,
    o: &Options,
) -> Result<(), Fatal> {
    let dir = r.dir;
    gcsa::relabel_islands(g, &mut r.io(), gcsa, nodes, mris, 5, o.min_area_pct as f32)?;
    show_vertex(g, r, sg, mris)?;
    if o.snapshots.every != 0 {
        let name = format!("{}_post.annot", o.snapshots.fname);
        gcsa::snapshot(g, sg, &mut r.io(), dir, mris, &name)?;
    }
    Ok(())
}
