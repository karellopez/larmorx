// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2label`'s program (`mri_label2label/mri_label2label.cpp`: `AnnotFillHoles` 73-131,
//! `main` 236-903, the stand-alone options of `parse_commandline` 1180-1239): the entry point
//! [`run`] (registered as `mri_label2label` in the crate's `PROGRAMS`) and [`main`].
//!
//! The source label (`LabelRead`) is mapped to the target subject by the surface registration
//! (`--regmethod surface`: each point's vertex of the source registration surface, rescaled to a
//! radius of 100, to the closest vertex of the target's, then each target vertex whose closest
//! source vertex is in the label; the positions of the target's `--trgsurf` surface), or by a
//! volume transform (`--regmethod volume`: the subjects' Talairach transforms, `--xfm` or
//! `--reg`), or `--direct` an annotation through the closest vertices; then written
//! (`LabelWrite`). recon-all runs the surface mapping from `fsaverage` (72 labels per subject)
//! and `--label-cortex`. FreeSurfer has no threads here; the surface reads' loops run on the
//! settings' threads (fs.surf), with one answer for any count.
//!
//! `--usepathfiles` reads the source label from a tksurfer path file and writes the target as one
//! (fs.io's `path`); `--srcmask` keeps the source points whose vertex passes a threshold of a
//! surface values file (fs.surf's `surfvals` and `labelmap::mask_surf_label`); the stand-alone
//! `--baryfill` fills a label's faces with barycentric points (`labelmap::label_bary_fill`).
//!
//! FreeSurfer's defects (`larmorx_core::defects`), corrected by default (`reproduce`:
//! FreeSurfer's):
//! - **FS-1454:** `--to-scanner` reads its template but never converts the label.
//! - **FS-1455:** `--label-cortex` with a hippocampus/amygdala switch that is not a number reads
//!   an unset value (by default an error; `reproduce` 0, noted).
//! - **FS-1456:** `--paint` keeps the source's point count for the target label (the points left
//!   out stay as empty places, written as one point at vertex -1) and gives each painted point the
//!   statistic of the point at its own place in the source label.
//! - **FS-1457:** `--paint` onto a surface with a vertex the source registration surface does not
//!   have (or no vertex found) reads outside that surface.
//! - **FS-1458:** `--sample` with a surface that does not read prints its error with one argument
//!   missing.
//! - **FS-1459:** a target label that cannot be written ends with status 0.
//! - **FS-1460:** a transform, mask or label FreeSurfer's next step needs is missing (`--xfm`
//!   unreadable; `--surf-label2mask` or `--outstat` with a vertex beyond the surface;
//!   `--annot-fill-holes` with a hole label that cannot be made): FreeSurfer crashes (status
//!   139); by default a clear error, status 1. Also `--baryfill` with a label vertex beyond the
//!   surface.
//! - **FS-1499:** `--usepathfiles` warns of several paths for one, and crashes on none.
//! - **FS-1501:** `--baryfill` with a delta that is not a number prints a value never set.
//! - FS-1451 to FS-1453 (fs.surf's cortex label and `LabelFillUnassignedVertices`), FS-1491 to
//!   FS-1494 (fs.io's path files), FS-1495 to FS-1497 (fs.surf's surface values), FS-1498 and
//!   FS-1500 (fs.surf's label mask and barycentric fill).

use std::io::Write;

use larmorx_core::defects::{
    FS_1454, FS_1455, FS_1456, FS_1457, FS_1458, FS_1459, FS_1460, FS_1499, FS_1501,
};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, matrix_print};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::label::{
    LABEL_COORDS_SCANNER_RAS, LABEL_COORDS_TKREG_RAS, Label, label_alloc, label_copy, label_read,
    label_realloc, label_remove_duplicates, label_remove_overlap, label_write,
};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_io::path::{
    ABORTED, ReadMany, path_convert_to_label, path_create_from_label, path_is_path_file,
    path_read_many, path_write_many,
};
use larmorx_freesurfer_io::registerio::{Register, regio_read_register};
use larmorx_freesurfer_mri::ctab::ctab_deep_copy;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_INT, Mri, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::{read_annotation, write_annotation};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::cortexlabel::cortex_label_decc;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::labelmap::{
    BaryFill, label_bary_fill, label_fill_unassigned_vertices, label_unassign, mask_surf_label,
    read_ico_by_order,
};
use larmorx_freesurfer_surf::labelsurf::{
    label_dilate, label_erode, label_remove_holes_surf, mris_label_invert, mris_label2mask,
};
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::metric::average_radius;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mhtfind::VertexPositions;
use larmorx_freesurfer_surf::mp::{compute_metric_properties, scale_brain};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearest::VertexGrid;
use larmorx_freesurfer_surf::props::find_closest_vertex;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::surfvals::{SurfVals, load_surf_vals};
use larmorx_freesurfer_surf::views::{CURRENT_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_surf::vpos::read_white_coordinates;
use larmorx_freesurfer_volume::label_coords::{
    self, LabelDst, label_to_scanner_ras, label_to_surface_ras,
};
use larmorx_freesurfer_volume::ltaapply::devolve_xfm;
use larmorx_freesurfer_volume::ltaread::lta_read_ex;
use larmorx_freesurfer_volume::mri2ops::mri_fix_ento_wm;
use larmorx_freesurfer_volume::voxops::mri_seg_id_list;
use larmorx_freesurfer_volumes::mri_segstats::main::RegLta;

use super::options::{
    Options, Run, StandAlone, check_options, cs, dump_options, fg, parse_commandline, scan_d,
    scan_lf, usage_exit,
};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_label2label";

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// `mri_label2label`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = crate::cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut e = streams.err(&mut terr);
        let mut o = streams.out();
        let mut r = Run {
            out: &mut o,
            err: &mut e,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    // a crash loses what the C library had not written yet
    let crashed =
        (i32::from(status) == SEGFAULT || i32::from(status) == ABORTED) && g.notices.reproduce();
    streams.finish(crashed);
    g.notices.print(err);
    status
}

/// The fs.surf streams of a run.
fn io<'a>(r: &'a mut Run) -> Io<'a> {
    Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    }
}

/// The label conversions' streams.
fn label_io<'a>(r: &'a mut Run) -> label_coords::Io<'a> {
    label_coords::Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    }
}

/// `MRISread(name)`.
fn read_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
) -> Result<Option<Mris>, Fatal> {
    let dir = r.dir;
    readwrite::read(g, sg, &mut io(r), dir, name, true)
}

/// [`read_surface`] for the mapping, which reads the vertices, their normals and their neighbours
/// alone (`look::read_to_look`: the same ones, without the rest of `MRISread`'s work).
fn read_to_map(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
) -> Result<Option<Mris>, Fatal> {
    let dir = r.dir;
    read_to_look(g, sg, &mut io(r), dir, name, true)
}

/// `MRIread(name)`.
fn read_volume(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `MRIwrite(mri, name)`: its status.
fn write_volume(g: &mut Globals, r: &mut Run, mri: &mut Mri, name: &str) -> Result<i32, Fatal> {
    mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        mri,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

/// `LabelRead(NULL, name)`.
fn read_label(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Label>, Fatal> {
    label_read(g, r.env, r.out, r.err, r.dir, None, name)
}

/// `LabelWrite(label, name)`: its status.
fn write_label(g: &mut Globals, r: &mut Run, area: &Label, name: &str) -> Result<i32, Fatal> {
    label_write(g, r.env, r.out, r.err, r.dir, area, name)
}

/// An error on standard error, status 1 (`fprintf(stderr, ...); exit(1)`).
fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.err, "{text}");
    Fatal::Exit(1)
}

/// FS-1460: an object FreeSurfer's next step needs is missing: its crash (`reproduce`), else a
/// clear error.
fn missing(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    g.notices.add(
        &FS_1460,
        format!("{NAME}: {what}: FreeSurfer crashes on the missing object"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    match log::error_exit(g, r.err, 1, &format!("{NAME}: {what}")) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// `--usepathfiles`' source label: `INFO: Attempting to read a path file.`; the file must be a path
/// file (`ERROR: <f> is not a path file`, status 1) that reads (`ERROR reading <f>`, status 1;
/// FS-1491's abort in `reproduce`); `WARNING: Multiple paths read, only using first one.` for more
/// than one path (FS-1499: FreeSurfer prints it for one too, and crashes on none); its first path as
/// the label (`Couldn't convert path to label` cannot happen).
fn read_path_label(g: &mut Globals, r: &mut Run, srclabelfile: &str) -> Result<Label, Fatal> {
    let _ = writeln!(r.out, "INFO: Attempting to read a path file.");
    let dir = r.dir;
    if !path_is_path_file(g, r.err, dir, srclabelfile)? {
        return Err(fail(
            r,
            &format!("ERROR: {srclabelfile} is not a path file"),
        ));
    }
    let paths = match path_read_many(g, r.err, dir, srclabelfile)? {
        ReadMany::Aborted => return Err(Fatal::Exit(ABORTED)),
        ReadMany::Done(code, paths) => {
            if code != NO_ERROR {
                return Err(fail(r, &format!("ERROR reading {srclabelfile}")));
            }
            paths
        }
    };
    if paths.len() == 1 {
        g.notices.add(
            &FS_1499,
            format!("{NAME}: {srclabelfile} holds one path: FreeSurfer warns of several"),
        );
    }
    let warn = if g.notices.reproduce() {
        !paths.is_empty()
    } else {
        paths.len() > 1
    };
    if warn {
        let _ = writeln!(r.out, "WARNING: Multiple paths read, only using first one.");
    }
    let Some(first) = paths.first() else {
        g.notices.add(
            &FS_1499,
            format!("{NAME}: {srclabelfile} holds no path: FreeSurfer crashes (status 139)"),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        return Err(fail(r, &format!("ERROR: {srclabelfile} holds no path")));
    };
    path_convert_to_label(g, r.env, r.err, first)
}

/// `LabelHasVertex(vno, label)` for many vertices of one surface: each vertex's first point
/// among the label's points (-1: none), kept as points are added at the end.
struct FirstPoint(Vec<i32>);

impl FirstPoint {
    fn new(area: &Label, nvertices: i32) -> FirstPoint {
        let mut first = vec![-1i32; usize::try_from(nvertices).unwrap_or(0)];
        let n = usize::try_from(area.n_points)
            .unwrap_or(0)
            .min(area.lv.len());
        for (k, lv) in area.lv[..n].iter().enumerate() {
            if let Some(f) = usize::try_from(lv.vno).ok().and_then(|v| first.get_mut(v))
                && *f < 0
            {
                *f = k as i32;
            }
        }
        FirstPoint(first)
    }

    /// The first point of `vno`, -1 for none (a vertex beyond the surface: none, as the label
    /// holds only the surface's vertices where this is asked).
    fn get(&self, vno: i32) -> i32 {
        usize::try_from(vno)
            .ok()
            .and_then(|v| self.0.get(v).copied())
            .unwrap_or(-1)
    }

    fn added(&mut self, vno: i32, k: i32) {
        if let Some(f) = usize::try_from(vno).ok().and_then(|v| self.0.get_mut(v))
            && *f < 0
        {
            *f = k;
        }
    }
}

/// `main(argc, argv)` with `args` = `argv[1..]`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let _ = writeln!(r.out);
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let args = &left[1..];
    if args.is_empty() {
        return Err(usage_exit(r, NAME));
    }
    let mut o = Options::default();
    let mut sg = SurfGlobals::default();
    if let Some(sa) = parse_commandline(g, r, &mut o, args, NAME)? {
        return stand_alone(g, &mut sg, r, sa);
    }
    check_options(r, &mut o)?;
    dump_options(r, &o);

    // the environment
    if o.subjects_dir.is_none() {
        o.subjects_dir = r
            .env
            .get("SUBJECTS_DIR")
            .map(|v| v.to_string_lossy().into_owned());
    }
    let Some(sd) = o.subjects_dir.clone() else {
        return Err(fail(r, "ERROR: SUBJECTS_DIR not defined in environment"));
    };
    let fshome = match r.env.get("FREESURFER_HOME") {
        Some(v) => v.to_string_lossy().into_owned(),
        // (printed below, and read only for an icosahedron: FS-2023)
        None if !g.notices.reproduce() => String::new(),
        None => return Err(fail(r, "ERROR: FREESURFER_HOME not defined in environment")),
    };
    let _ = writeln!(r.out, "SUBJECTS_DIR    {sd}");
    let _ = writeln!(r.out, "FREESURFER_HOME {fshome}");

    // the source label
    let srclabelfile = o.srclabelfile.clone().unwrap_or_default();
    let mut srclabel = if o.usepathfiles {
        read_path_label(g, r, &srclabelfile)?
    } else {
        let _ = writeln!(r.out, "Loading source label.");
        let Some(l) = read_label(g, r, &srclabelfile)? else {
            return Err(fail(r, &format!("ERROR reading {srclabelfile}")));
        };
        l
    };
    if o.to_scanner_template.is_some() && !o.to_scanner_coords && !o.usepathfiles {
        g.notices.add(
            &FS_1454,
            "mri_label2label: --to-scanner reads its template but FreeSurfer never converts the label",
        );
        if !g.notices.reproduce() {
            o.to_scanner_coords = true;
        }
    }
    if !o.usepathfiles && o.to_scanner_coords && srclabel.coords != LABEL_COORDS_SCANNER_RAS {
        let _ = writeln!(r.out, "Converting label to scanner RAS");
        let mut t = o.to_scanner_template.take().expect("read by --to-scanner");
        let lio = &mut label_io(r);
        srclabel = label_to_scanner_ras(g, lio, &srclabel, &mut t, None, LabelDst::Same)?;
        o.to_scanner_template = Some(t);
    }
    if !o.usepathfiles && o.to_tkr_coords && srclabel.coords != LABEL_COORDS_TKREG_RAS {
        let _ = writeln!(r.out, "Converting label to TkReg RAS");
        let mut t = o.to_tkr_template.take().expect("read by --to-tkr");
        let lio = &mut label_io(r);
        srclabel = label_to_surface_ras(g, lio, &srclabel, &mut t, None, LabelDst::Same)?;
        o.to_tkr_template = Some(t);
    }
    let _ = writeln!(r.out, "Found {} points in source label.", srclabel.n_points);
    let _ = r.out.flush();

    if o.do_direct_surface {
        return direct(g, &mut sg, r, &o, &sd);
    }

    let regmethod = o.regmethod.clone().unwrap_or_default();
    let mut trglabel = None;
    if regmethod == "volume" {
        trglabel = Some(volume_mapping(g, r, &o, &srclabel)?);
    }
    if regmethod == "surface" {
        trglabel = Some(surface_mapping(g, &mut sg, r, &o, &sd, srclabel)?);
    }
    let mut trglabel = trglabel.expect("check_options leaves surface or volume");
    if o.use_scanner_coords {
        trglabel.space = b"scanner".to_vec();
    }

    let trglabelfile = o.trglabelfile.clone().unwrap_or_default();
    if o.usepathfiles {
        let path = path_create_from_label(&trglabel);
        let _ = writeln!(r.out, "Writing path file {trglabelfile} ");
        let dir = r.dir;
        if path_write_many(g, r.err, dir, &trglabelfile, &[path])? != NO_ERROR {
            return Err(fail(r, &format!("ERROR writing {trglabelfile}")));
        }
        let _ = writeln!(r.out, "{NAME}: Done\n");
        return Ok(());
    }
    if let Some(sample) = o.sample_surf_file.clone() {
        let Some(mut mris) = read_surface(g, &mut sg, r, &sample)? else {
            g.notices.add(
                &FS_1458,
                "mri_label2label: --sample's error message reads an argument FreeSurfer does not pass",
            );
            let text = if g.notices.reproduce() {
                format!("{sample}: could not load sampling surface (null)")
            } else {
                format!("{NAME}: could not load sampling surface {sample}")
            };
            log::error_exit(g, r.err, ERROR_NOFILE, &text)?;
            return Err(Fatal::Exit(ERROR_NOFILE));
        };
        let _ = writeln!(r.out, "sampling label onto surface {sample}...");
        label_unassign(&mut trglabel);
        let lio = &mut io(r);
        label_fill_unassigned_vertices(
            g,
            &mut sg,
            lio,
            &mut mris,
            &mut trglabel,
            CURRENT_VERTICES,
            None,
        )?;
    }
    let _ = writeln!(
        r.out,
        "Writing label file {trglabelfile} {}",
        trglabel.n_points
    );
    if write_label(g, r, &trglabel, &trglabelfile)? != NO_ERROR {
        let _ = writeln!(r.out, "ERROR: writing label file");
        g.notices.add(
            &FS_1459,
            format!(
                "{NAME}: the label {trglabelfile} was not written: FreeSurfer ends with status 0"
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    let _ = writeln!(r.out, "{NAME}: Done\n");
    Ok(())
}

/// `--direct <src annot> <trg annot>`: the source registration surface's annotation read; each
/// target registration vertex takes the annotation of the closest source vertex (current
/// positions, the hash at `--hashres`); written; status 0.
fn direct(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    sd: &str,
) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Starting direct surface-based mapping");
    let srcsubject = cs(&o.srcsubject).to_owned();
    let trgsubject = cs(&o.trgsubject).to_owned();
    let (srchemi, trghemi) = (cs(&o.srchemi).to_owned(), cs(&o.trghemi).to_owned());
    let srcsurfreg = cs(&o.srcsurfreg).to_owned();
    let trgsurfreg = cs(&o.trgsurfreg).to_owned();
    let name = match &o.srcsurfregfile {
        None => format!("{sd}/{srcsubject}/surf/{srchemi}.{srcsurfreg}"),
        Some(f) => f.clone(),
    };
    let Some(mut src) = read_surface(g, sg, r, &name)? else {
        return Err(fail(r, &format!("ERROR: could not read {name}")));
    };
    let src_annot = cs(&o.src_annot_fname).to_owned();
    let st = {
        let dir = r.dir;
        read_annotation(g, sg, &mut io(r), dir, &mut src, &src_annot, -1, None)?
    };
    if st != NO_ERROR {
        log::error_exit(
            g,
            r.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read annotation from {src_annot}"),
        )?;
        return Err(Fatal::Exit(ERROR_NOFILE));
    }
    let name = match &o.trgsurfregfile {
        None if srchemi == trghemi => format!("{sd}/{trgsubject}/surf/{trghemi}.{trgsurfreg}"),
        None => format!("{sd}/{srcsubject}/surf/{trghemi}.{srchemi}.{srcsurfreg}"),
        Some(f) => f.clone(),
    };
    let _ = writeln!(r.out, "Reading target registration \n {name}");
    let Some(mut trg) = read_surface(g, sg, r, &name)? else {
        return Err(fail(r, &format!("ERROR: could not read {name}")));
    };
    let _ = writeln!(
        r.out,
        "Building source registration hash (res={}).",
        fg(f64::from(o.hashres))
    );
    let hash = Mht::create_vertex_table_resolution(g, r.err, &src, CURRENT_VERTICES, o.hashres)?;
    trg.ct = src.ct.clone();
    for vno in 0..usize::try_from(trg.nvertices).unwrap_or(0) {
        let p = {
            let v = trg.vertex(vno);
            [v.x, v.y, v.z]
        };
        let (s, _) = hash.find_closest_vertex_no_xyz(g, r.err, &src, p)?;
        if s < 0 {
            let _ = writeln!(r.out, "trg vertex {vno} could not be mapped!");
            continue;
        }
        trg.vertex_mut(vno).annotation = src.vertex(s as usize).annotation;
    }
    let trg_annot = cs(&o.trg_annot_fname).to_owned();
    let _ = writeln!(r.out, "writing mapped annotation to {trg_annot}");
    let dir = r.dir;
    write_annotation(g, sg, &mut io(r), dir, &mut trg, &trg_annot, true)?;
    Ok(())
}

/// The vector `(x, y, z, 1)` of `float`s.
fn vec4(g: &mut Globals, r: &mut Run) -> Result<Matrix, Fatal> {
    let mut v = matrix_alloc(g, r.out, r.err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
    v.set_relt(4, 1, 1.0);
    Ok(v)
}

/// `MatrixInverse(m, m)`: `m` inverted in place (left as the inversion leaves it when singular).
fn invert_in_place(g: &mut Globals, r: &mut Run, m: &mut Matrix) -> Result<(), Fatal> {
    let src = m.clone();
    matrix_inverse(g, r.out, r.err, Some(&src), Some(m))?;
    Ok(())
}

/// `MatrixPrint(stdout, m)`.
fn print_matrix(g: &mut Globals, r: &mut Run, m: &Matrix) {
    let mut sink: Vec<u8> = Vec::new();
    let mut none: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut sink), &mut none, r.err, Some(m), 5);
    let _ = r.out.write_all(&sink);
    // `MatrixPrint` ends with `fflush(stdout)`: a crash after it keeps the matrix
    let _ = r.out.flush();
}

/// The volume mapping: the source-to-target matrix (`--xfm`'s first transform; `--reg`'s
/// registration inverted; else the target's Talairach transform inverted times the source's,
/// `DevolveXFM`), printed, inverted with `--xfm-invert`; each point's position through it
/// (`float`), its vertex and statistic kept; the first five printed.
fn volume_mapping(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    srclabel: &Label,
) -> Result<Label, Fatal> {
    let trgsubject = cs(&o.trgsubject).to_owned();
    let trglabelfile = cs(&o.trglabelfile).to_owned();
    let mut trglabel = label_alloc(
        g,
        r.env,
        r.err,
        srclabel.n_points,
        Some(trgsubject.as_bytes()),
        Some(trglabelfile.as_bytes()),
    )?;
    trglabel.n_points = srclabel.n_points;
    let _ = writeln!(
        r.out,
        "Starting volumetric mapping {} points",
        trglabel.n_points
    );

    let env = r.env.clone();
    let mut m = match &o.reg_file {
        None => match &o.xfm_file {
            Some(xfm) => {
                let _ = write!(r.out, "Reading in xmf file {xfm}");
                let mut lio = GcaLtaIo { env: &env };
                let lta = lta_read_ex(g, r.out, r.err, r.dir, xfm, &mut lio)?;
                match lta
                    .and_then(|l| l.xforms.into_iter().next())
                    .and_then(|x| x.m_l)
                {
                    Some(m) => m,
                    None => {
                        return Err(missing(
                            g,
                            r,
                            &format!("the transform {xfm} could not be read"),
                        ));
                    }
                }
            }
            None => {
                let srcsubject = cs(&o.srcsubject).to_owned();
                let mut lio = GcaLtaIo { env: &env };
                let src = devolve_xfm(g, r.out, r.err, r.dir, &srcsubject, None, None, &mut lio)?;
                let Some(src) = src.into_new() else {
                    return Err(Fatal::Exit(1));
                };
                let trg = devolve_xfm(g, r.out, r.err, r.dir, &trgsubject, None, None, &mut lio)?;
                let Some(trg) = trg.into_new() else {
                    return Err(Fatal::Exit(1));
                };
                let inv = matrix_inverse(g, r.out, r.err, Some(&trg), None)?.into_new();
                matrix_multiply(g, r.out, r.err, inv.as_ref(), Some(&src), None)?
                    .into_new()
                    .ok_or(Fatal::Exit(1))?
            }
        },
        Some(regfile) => {
            let _ = writeln!(r.out, "Reading reg file {regfile}");
            let mut reg = Register {
                subject: None,
                inplaneres: 0.0,
                betplaneres: 0.0,
                intensity: 0.0,
                r: None,
                float2int: 0,
            };
            let mut lio = RegLta { env: &env };
            let st = regio_read_register(g, r.out, r.err, r.dir, regfile, &mut reg, &mut lio)?;
            if st != 0 {
                let _ = writeln!(r.out, "ERROR: reading registration {regfile}");
                return Err(Fatal::Exit(1));
            }
            let _ = writeln!(r.out, "Inverting reg to make it Src2Trg");
            let mut m = reg.r.expect("a registration read");
            invert_in_place(g, r, &mut m)?;
            m
        }
    };
    let _ = writeln!(r.out, "Src2TrgVolReg: -----------------");
    print_matrix(g, r, &m);
    if o.invert_xfm {
        let _ = writeln!(r.out, "Inverting ");
        invert_in_place(g, r, &mut m)?;
        let _ = writeln!(r.out, "Inverted Src2TrgVolReg: -----------------");
        print_matrix(g, r, &m);
    }

    let mut xyz_src = vec4(g, r)?;
    let mut xyz_trg = matrix_alloc(g, r.out, r.err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
    for n in 0..usize::try_from(srclabel.n_points).unwrap_or(0) {
        let s = srclabel.lv[n];
        xyz_src.set_relt(1, 1, s.x);
        xyz_src.set_relt(2, 1, s.y);
        xyz_src.set_relt(3, 1, s.z);
        matrix_multiply(
            g,
            r.out,
            r.err,
            Some(&m),
            Some(&xyz_src),
            Some(&mut xyz_trg),
        )?;
        let t = &mut trglabel.lv[n];
        t.vno = s.vno;
        t.x = xyz_trg.relt(1, 1);
        t.y = xyz_trg.relt(2, 1);
        t.z = xyz_trg.relt(3, 1);
        t.stat = s.stat;
        if n < 5 {
            let f = |x: f32| format_double("%6.4f", f64::from(x)).unwrap_or_default();
            let _ = writeln!(
                r.out,
                "{:3}  {} {} {}    {} {} {}",
                n,
                f(s.x),
                f(s.y),
                f(s.z),
                f(t.x),
                f(t.y),
                f(t.z)
            );
        }
    }
    Ok(trglabel)
}

/// The surface mapping (see the module's documentation); the target label.
fn surface_mapping(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    sd: &str,
    mut srclabel: Label,
) -> Result<Label, Fatal> {
    let _ = writeln!(r.out, "Starting surface-based mapping");
    let srcsubject = cs(&o.srcsubject).to_owned();
    let trgsubject = cs(&o.trgsubject).to_owned();
    let (srchemi, trghemi) = (cs(&o.srchemi).to_owned(), cs(&o.trghemi).to_owned());
    let srcsurfreg = cs(&o.srcsurfreg).to_owned();
    let trgsurfreg = cs(&o.trgsurfreg).to_owned();

    // the source registration surface
    let mut src = if srcsubject != "ico" {
        let name = match &o.srcsurfregfile {
            None => format!("{sd}/{srcsubject}/surf/{srchemi}.{srcsurfreg}"),
            Some(f) => f.clone(),
        };
        let _ = writeln!(r.out, "Reading source registration \n {name}");
        let Some(mut s) = read_to_map(g, sg, r, &name)? else {
            return Err(fail(r, &format!("ERROR: could not read {name}")));
        };
        {
            let dir = r.dir;
            read_white_coordinates(g, sg, &mut io(r), dir, &mut s, Some("white"))?;
        }
        {
            let lio = &mut io(r);
            label_fill_unassigned_vertices(
                g,
                sg,
                lio,
                &mut s,
                &mut srclabel,
                WHITE_VERTICES,
                None,
            )?;
        }
        if o.do_rescale {
            let _ = write!(r.out, "Rescaling ... ");
            let subj_radius = average_radius(&s) as f32;
            let scale = o.ico_radius / subj_radius;
            scale_brain(&mut s, scale);
            let _ = writeln!(r.out, " original radius = {}", fg(f64::from(subj_radius)));
        }
        s
    } else {
        let _ = writeln!(
            r.out,
            "Reading icosahedron, order = {}, radius = {}",
            o.srcicoorder,
            fg(f64::from(o.ico_radius))
        );
        let dir = r.dir;
        let s = read_ico_by_order(g, sg, &mut io(r), dir, o.srcicoorder, o.ico_radius)?;
        let Some(s) = s else {
            let _ = writeln!(r.out, "ERROR reading icosahedron");
            return Err(Fatal::Exit(1));
        };
        s
    };

    // the target surfaces (TrgSurf is TrgSurfReg for the icosahedron)
    let (mut trg_surf, mut trg_reg) = if trgsubject != "ico" {
        let name = format!("{sd}/{trgsubject}/surf/{trghemi}.{}", o.trgsurface);
        let _ = writeln!(r.out, "Reading target surface \n {name}");
        let Some(ts) = read_to_map(g, sg, r, &name)? else {
            return Err(fail(r, &format!("ERROR: could not read {name}")));
        };
        let name = match &o.trgsurfregfile {
            None if srchemi == trghemi => format!("{sd}/{trgsubject}/surf/{trghemi}.{trgsurfreg}"),
            None => format!("{sd}/{srcsubject}/surf/{trghemi}.{srchemi}.{srcsurfreg}"),
            Some(f) => f.clone(),
        };
        let _ = writeln!(r.out, "Reading target registration \n {name}");
        let Some(mut treg) = read_to_map(g, sg, r, &name)? else {
            return Err(fail(r, &format!("ERROR: could not read {name}")));
        };
        if ts.nvertices != treg.nvertices {
            let _ = writeln!(
                r.out,
                "ERROR: vertex mismatch between target surface and registration"
            );
            return Err(Fatal::Exit(1));
        }
        if o.do_rescale {
            let _ = write!(r.out, "Rescaling ... ");
            let subj_radius = average_radius(&treg) as f32;
            let scale = o.ico_radius / subj_radius;
            scale_brain(&mut treg, scale);
            let _ = writeln!(r.out, " original radius = {}", fg(f64::from(subj_radius)));
        }
        (Some(ts), treg)
    } else {
        let _ = writeln!(
            r.out,
            "Reading icosahedron, order = {}, radius = {}",
            o.trgicoorder,
            fg(f64::from(o.ico_radius))
        );
        let dir = r.dir;
        let s = read_ico_by_order(g, sg, &mut io(r), dir, o.trgicoorder, o.ico_radius)?;
        let Some(s) = s else {
            let _ = writeln!(r.out, "ERROR reading icosahedron");
            return Err(Fatal::Exit(1));
        };
        (None, s)
    };

    let (mut trg_hash, mut src_hash) = (None, None);
    if o.usehash {
        let res = fg(f64::from(o.hashres));
        let _ = writeln!(r.out, "Building target registration hash (res={res}).");
        trg_hash = Some(Mht::create_vertex_table_resolution(
            g,
            r.err,
            &trg_reg,
            CURRENT_VERTICES,
            o.hashres,
        )?);
        let _ = writeln!(r.out, "Building source registration hash (res={res}).");
        src_hash = Some(Mht::create_vertex_table_resolution(
            g,
            r.err,
            &src,
            CURRENT_VERTICES,
            o.hashres,
        )?);
    }
    // the tables' surfaces by small cells, for the many searches (the same answers)
    let trg_pos = trg_hash.as_ref().and_then(|h| Nearby::new(h, &trg_reg));
    let src_pos = src_hash.as_ref().and_then(|h| Nearby::new(h, &src));
    if o.useprojfrac {
        let fname = format!("{sd}/{srcsubject}/surf/{srchemi}.thickness");
        let _ = writeln!(r.out, "Reading thickness {fname}");
        let dir = r.dir;
        let ts = trg_surf.as_mut().unwrap_or(&mut trg_reg);
        read_curvature_file(g, sg, &mut io(r), dir, ts, &fname, None, None)?;
        let _ = writeln!(r.out, "Done");
    }

    if let Some(maskfile) = &o.srcmaskfile {
        let _ = writeln!(r.out, "INFO: masking label");
        let dir = r.dir;
        let vals = load_surf_vals(
            g,
            sg,
            &mut io(r),
            dir,
            maskfile,
            o.srcmaskfmt.as_deref(),
            &mut src,
            None,
        )?;
        let mask = match vals {
            SurfVals::Vals(m) => *m,
            SurfVals::Null => return Err(Fatal::Exit(1)),
            SurfVals::Crash => return Err(Fatal::Exit(SEGFAULT)),
        };
        let masked = mask_surf_label(
            g,
            r.env,
            r.out,
            r.err,
            &srclabel,
            &mask,
            o.srcmaskthresh,
            &o.srcmasksign,
            o.srcmaskframe,
        )?;
        let Some(masked) = masked else {
            return Err(Fatal::Exit(1));
        };
        srclabel = masked;
        let _ = writeln!(
            r.out,
            "Found {} points in source label after masking.",
            srclabel.n_points
        );
        if srclabel.n_points == 0 {
            let _ = writeln!(r.out, "ERROR: no overlap between mask and label");
            return Err(Fatal::Exit(1));
        }
    }

    if o.src_inv {
        let _ = writeln!(r.out, "Inverting source label");
        let inv = mris_label_invert(g, &mut io(r), &src, &srclabel)?;
        let Some(inv) = inv else {
            return Err(missing(g, r, "the inverted source label could not be made"));
        };
        srclabel = inv;
    }

    let trgsubj = trgsubject.clone();
    let trglabelfile = cs(&o.trglabelfile).to_owned();
    let mut trglabel = label_alloc(
        g,
        r.env,
        r.err,
        srclabel.n_points,
        Some(trgsubj.as_bytes()),
        Some(trglabelfile.as_bytes()),
    )?;
    trglabel.n_points = srclabel.n_points;

    let mut paint: Option<(Mris, Option<Mht>)> = None;
    if o.do_paint {
        let name = format!(
            "{sd}/{srcsubject}/surf/{srchemi}.{}",
            cs(&o.paint_surf_name)
        );
        let _ = writeln!(r.out, "Painting onto {name}");
        let Some(ps) = read_surface(g, sg, r, &name)? else {
            let _ = writeln!(r.out, "ERROR: could not read {name}");
            return Err(Fatal::Exit(1));
        };
        let ph = if o.usehash {
            Some(Mht::create_vertex_table_resolution(
                g,
                r.err,
                &ps,
                CURRENT_VERTICES,
                o.hashres,
            )?)
        } else {
            None
        };
        paint = Some((ps, ph));
    }

    // each source point's vertex to the closest target vertex
    let reproduce = g.notices.reproduce();
    let mut allzero = true;
    let mut m = 0usize;
    let mut dminmin = 10e10f32;
    let mut srcvtxnominmin = 0i32;
    let src_n = usize::try_from(srclabel.n_points).unwrap_or(0);
    let mut skipped = false;
    for n in 0..src_n {
        let srcvtxno;
        if let Some((ps, ph)) = &paint {
            let p = [srclabel.lv[n].x, srclabel.lv[n].y, srclabel.lv[n].z];
            let (s, dmin) = match ph {
                Some(h) => h.find_closest_vertex_no_xyz(g, r.err, ps, p)?,
                None => find_closest_vertex(g, &mut io(r), ps, p, CURRENT_VERTICES)?,
            };
            if o.debug {
                let f = |x: f32| format_double("%5.2f", f64::from(x)).unwrap_or_default();
                let _ = writeln!(
                    r.out,
                    "{n:3} {s:6} ({},{},{}) {}",
                    f(p[0]),
                    f(p[1]),
                    f(p[2]),
                    fg(f64::from(dmin))
                );
            }
            if f64::from(dmin) > o.paint_max {
                skipped = true;
                continue;
            }
            if dmin < dminmin {
                dminmin = dmin;
                srcvtxnominmin = s;
            }
            if s < 0 || s >= src.nvertices {
                g.notices.add(
                    &FS_1457,
                    format!(
                        "{NAME}: --paint: vertex {s} of the painted surface is not one of the source registration surface's {} vertices: FreeSurfer reads outside that surface",
                        src.nvertices
                    ),
                );
                if reproduce {
                    return Err(Fatal::Exit(SEGFAULT));
                }
                return Err(fail(
                    r,
                    &format!(
                        "{NAME}: --paint: vertex {s} of the painted surface is not one of the source registration surface's"
                    ),
                ));
            }
            srcvtxno = s;
        } else {
            srcvtxno = srclabel.lv[n].vno;
            if srcvtxno < 0 || srcvtxno >= src.nvertices {
                let out = &mut *r.out;
                let _ = writeln!(out, "ERROR: there is a vertex in the label that cannot be ");
                let _ = writeln!(out, "matched to the surface. This usually occurs when");
                let _ = writeln!(out, "the label and surface are from different subjects or ");
                let _ = writeln!(out, "hemispheres or the surface has been changed since");
                let _ = writeln!(out, "the label was created.");
                let _ = writeln!(
                    out,
                    "Label point {n}: vno = {srcvtxno}, max = {}",
                    src.nvertices
                );
                return Err(Fatal::Exit(1));
            }
        }
        if srcvtxno != 0 {
            allzero = false;
        }
        let trgvtxno = match &trg_hash {
            Some(h) => {
                let (t, dmin) = closest_no2(g, r, h, trg_pos.as_ref(), &trg_reg, &src, srcvtxno)?;
                if t < 0 {
                    let v = src.vertex(srcvtxno as usize);
                    let (x, y, z) = (v.x, v.y, v.z);
                    let out = &mut *r.out;
                    let _ = writeln!(out, "ERROR: trgvtxno = {t} < 0");
                    let _ = writeln!(out, "srcvtxno = {srcvtxno}, dmin = {}", fg(f64::from(dmin)));
                    let _ = writeln!(
                        out,
                        "srcxyz = {}, {}, {}",
                        fg(f64::from(x)),
                        fg(f64::from(y)),
                        fg(f64::from(z))
                    );
                    return Err(Fatal::Exit(1));
                }
                t
            }
            None => {
                let v = src.vertex(srcvtxno as usize);
                let p = [v.x, v.y, v.z];
                find_closest_vertex(g, &mut io(r), &trg_reg, p, CURRENT_VERTICES)?.0
            }
        };
        let ts = trg_surf.as_ref().unwrap_or(&trg_reg);
        let tv = ts.vertex(trgvtxno as usize);
        let (dx, dy, dz) = projection(o, tv.curv, [tv.nx, tv.ny, tv.nz]);
        let stat = if reproduce || !o.do_paint {
            srclabel.lv[m].stat
        } else {
            srclabel.lv[n].stat
        };
        let t = &mut trglabel.lv[m];
        t.vno = trgvtxno;
        t.x = tv.x + dx;
        t.y = tv.y + dy;
        t.z = tv.z + dz;
        t.stat = stat;
        m += 1;
    }
    let _ = writeln!(r.out, "INFO: found  {m} nlabel points");
    if skipped {
        g.notices.add(
            &FS_1456,
            format!(
                "{NAME}: --paint left out {} of {src_n} points: FreeSurfer keeps the source's point count (an empty point at vertex -1 written) and takes the painted points' statistics from the wrong places",
                src_n - m
            ),
        );
        if !reproduce {
            trglabel.n_points = m as i32;
        }
    }
    if o.do_paint {
        let _ = writeln!(
            r.out,
            "dminmin = {} at source vertex {srcvtxnominmin}",
            format_double("%lf", f64::from(dminmin)).unwrap_or_default()
        );
        if let Some(f) = o.dminmin_file.clone() {
            let mut mritmp = mri_alloc(g, r.out, r.err, src.nvertices, 1, 1, MRI_INT)?;
            mri_set_vox_val(g, r.err, &mut mritmp, srcvtxnominmin, 0, 0, 0, 1.0, 0)?;
            if write_volume(g, r, &mut mritmp, &f)? != 0 {
                return Err(Fatal::Exit(1));
            }
        }
    }
    drop(paint);

    // each target vertex not in the label whose closest source vertex is
    if o.reversemap {
        let ts_n = trg_surf.as_ref().unwrap_or(&trg_reg).nvertices;
        let _ = writeln!(
            r.out,
            "Performing mapping from target back to the source label {ts_n}"
        );
        let mut in_trg = FirstPoint::new(&trglabel, ts_n);
        let in_src = FirstPoint::new(&srclabel, src.nvertices);
        let mut nrevhits = 0i32;
        for trgvtxno in 0..ts_n {
            let ts = trg_surf.as_ref().unwrap_or(&trg_reg);
            if ts.vertex(trgvtxno as usize).ripflag != 0 {
                continue;
            }
            if in_trg.get(trgvtxno) != -1 {
                continue;
            }
            let srcvtxno = match &src_hash {
                Some(h) => {
                    let (s, dmin) =
                        closest_no2(g, r, h, src_pos.as_ref(), &src, &trg_reg, trgvtxno)?;
                    if s < 0 {
                        let v = trg_reg.vertex(trgvtxno as usize);
                        let p = [v.x, v.y, v.z];
                        let out = &mut *r.out;
                        let _ = writeln!(out, "ERROR: srcvtxno = {s} < 0");
                        let _ =
                            writeln!(out, "trgvtxno = {trgvtxno}, dmin = {}", fg(f64::from(dmin)));
                        let _ = writeln!(
                            out,
                            "trgregxyz = {}, {}, {}",
                            fg(f64::from(p[0])),
                            fg(f64::from(p[1])),
                            fg(f64::from(p[2]))
                        );
                        let _ = writeln!(
                            out,
                            "  This means that a vertex in the target surface could"
                        );
                        let _ = writeln!(out, "  not be mapped to a vertex in the source surface");
                        let _ = writeln!(out, "  because the xyz of the target is outside of the ");
                        let _ = writeln!(out, "  range of the hash table.");
                        let (_, d) = find_closest_vertex(g, &mut io(r), &src, p, CURRENT_VERTICES)?;
                        let _ = writeln!(r.out, "dmin = {}", fg(f64::from(d)));
                        return Err(Fatal::Exit(1));
                    }
                    s
                }
                None => {
                    let v = trg_reg.vertex(trgvtxno as usize);
                    let p = [v.x, v.y, v.z];
                    find_closest_vertex(g, &mut io(r), &src, p, CURRENT_VERTICES)?.0
                }
            };
            let n_src = in_src.get(srcvtxno);
            if n_src == -1 {
                continue;
            }
            let ts = trg_surf.as_ref().unwrap_or(&trg_reg);
            let tv = ts.vertex(trgvtxno as usize);
            let (dx, dy, dz) = projection(o, tv.curv, [tv.nx, tv.ny, tv.nz]);
            let (x, y, z) = (tv.x + dx, tv.y + dy, tv.z + dz);
            let want = trglabel.n_points + 1;
            trglabel = label_realloc(g, r.env, r.err, Some(trglabel), want)?;
            let k = trglabel.n_points;
            let t = &mut trglabel.lv[k as usize];
            t.vno = trgvtxno;
            t.x = x;
            t.y = y;
            t.z = z;
            t.stat = srclabel.lv[n_src as usize].stat;
            trglabel.n_points += 1;
            in_trg.added(trgvtxno, k);
            nrevhits += 1;
        }
        let _ = writeln!(r.out, "Number of reverse mapping hits = {nrevhits}");
        drop(src_hash.take());
    }

    if allzero {
        let out = &mut *r.out;
        let _ = writeln!(out, "---------------------------------------------");
        let _ = writeln!(out, "WARNING: all source vertex numbers were zero.");
        let _ = writeln!(out, "Make sure that the source label is surface-based.");
        let _ = writeln!(out, "---------------------------------------------");
    }

    let _ = writeln!(r.out, "Checking for and removing duplicates");
    label_remove_duplicates(g, r.err, &mut trglabel);

    if o.trg_inv {
        let _ = writeln!(r.out, "Inverting target label");
        let inv = mris_label_invert(g, &mut io(r), &trg_reg, &trglabel)?;
        let Some(inv) = inv else {
            return Err(missing(g, r, "the inverted target label could not be made"));
        };
        trglabel = inv;
    }

    {
        let ts = trg_surf.as_mut().unwrap_or(&mut trg_reg);
        let lio = &mut io(r);
        if o.label_ring > 0 {
            let interior = label_copy(g, lio.env, lio.err, &trglabel, None)?;
            label_dilate(
                g,
                lio,
                &mut trglabel,
                ts,
                o.label_ring,
                CURRENT_VERTICES,
                None,
            )?;
            label_remove_overlap(g, &mut trglabel, &interior);
        }
        if o.label_dilate != 0 {
            label_dilate(
                g,
                lio,
                &mut trglabel,
                ts,
                o.label_dilate,
                CURRENT_VERTICES,
                None,
            )?;
        }
        if o.label_erode != 0 {
            label_erode(g, lio, &mut trglabel, ts, o.label_erode)?;
        }
        if o.label_close != 0 {
            label_dilate(
                g,
                lio,
                &mut trglabel,
                ts,
                o.label_close,
                CURRENT_VERTICES,
                None,
            )?;
            label_erode(g, lio, &mut trglabel, ts, o.label_close)?;
        }
        if o.label_open != 0 {
            label_erode(g, lio, &mut trglabel, ts, o.label_open)?;
            label_dilate(
                g,
                lio,
                &mut trglabel,
                ts,
                o.label_open,
                CURRENT_VERTICES,
                None,
            )?;
        }
    }

    if let Some(f) = o.out_mask_file.clone() {
        let _ = writeln!(r.out, "Creating output {f}");
        let mask = mris_label2mask(g, &mut io(r), &trg_reg, &trglabel, None, 0, false)?.into_new();
        let Some(mut mask) = mask else {
            return Err(missing(
                g,
                r,
                &format!("the output mask {f} could not be made"),
            ));
        };
        if o.do_out_mask_stat {
            let _ = writeln!(r.out, "Saving output statistic");
            for n in 0..usize::try_from(trglabel.n_points).unwrap_or(0) {
                let lv = trglabel.lv[n];
                mri_set_vox_val(g, r.err, &mut mask, lv.vno, 0, 0, 0, lv.stat, 0)?;
            }
        }
        write_volume(g, r, &mut mask, &f)?;
    }
    drop((src, trg_reg, trg_hash, trg_surf));
    Ok(trglabel)
}

/// A table's surface for many searches: its vertices' positions taken once, and the vertices by
/// small cells of space (`nearest::VertexGrid`), which looks at some dozens of vertices where the
/// table's 16 mm buckets hold thousands.
struct Nearby {
    at: VertexPositions,
    grid: VertexGrid,
}

impl Nearby {
    /// `None` for a table of another set of positions than the current ones.
    fn new(h: &Mht, mris: &Mris) -> Option<Nearby> {
        (h.which() == CURRENT_VERTICES).then_some(())?;
        Some(Nearby {
            at: h.vertex_positions(mris)?,
            grid: VertexGrid::new(mris),
        })
    }
}

/// `MHTfindClosestVertexNo2(mht, mris, mris_for_v, vertex vno)`:
/// through [`Nearby`] when there is one (`VertexGrid::closest_in_table`, the same answer: the probe
/// is the vertex's current position, as the table's position set; `vno` is always one of
/// `mris_for_v`'s here).
#[allow(clippy::too_many_arguments)]
fn closest_no2(
    g: &mut Globals,
    r: &mut Run,
    h: &Mht,
    near: Option<&Nearby>,
    mris: &Mris,
    mris_for_v: &Mris,
    vno: i32,
) -> Result<(i32, f32), Fatal> {
    match near {
        Some(near) if (0..mris_for_v.nvertices).contains(&vno) => {
            let v = mris_for_v.vertex(vno as usize);
            let (p, res) = ([v.x, v.y, v.z], f64::from(h.vres()));
            near.grid
                .closest_in_table(g, r.err, mris, (h, &near.at), res, p)
        }
        _ => h.find_closest_vertex_no2(g, r.out, r.err, mris, mris_for_v, vno),
    }
}

/// The projection along the target vertex's normal: `--projabs`' distance, or `--projfrac`'s
/// fraction of the vertex's thickness (`curv`), each component in `float`; none without either.
fn projection(o: &Options, curv: f32, nrm: [f32; 3]) -> (f32, f32, f32) {
    if !(o.useprojabs || o.useprojfrac) {
        return (0.0, 0.0, 0.0);
    }
    let mut projdist = 0.0f32;
    if o.useprojabs {
        projdist = o.projabs;
    }
    if o.useprojfrac {
        projdist = o.projfrac * curv;
    }
    (projdist * nrm[0], projdist * nrm[1], projdist * nrm[2])
}

/// A stand-alone option, run where the command line names it; its status ends the program.
fn stand_alone(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    sa: StandAlone,
) -> Result<(), Fatal> {
    let status = match sa {
        StandAlone::SurfLabel2Mask([label, surf, mask]) => {
            let Some(lb) = read_label(g, r, &label)? else {
                return Err(Fatal::Exit(1));
            };
            let Some(s) = read_surface(g, sg, r, &surf)? else {
                return Err(Fatal::Exit(1));
            };
            let m = mris_label2mask(g, &mut io(r), &s, &lb, None, 0, false)?.into_new();
            let Some(mut m) = m else {
                return Err(missing(
                    g,
                    r,
                    &format!("--surf-label2mask: the mask of {label} on {surf} could not be made"),
                ));
            };
            write_volume(g, r, &mut m, &mask)?
        }
        StandAlone::LabelCortex {
            surf,
            aseg,
            keep,
            out,
            entowm,
        } => {
            let Some(mut lsurf) = read_surface(g, sg, r, &surf)? else {
                return Err(Fatal::Exit(1));
            };
            let Some(mut aseg) = read_volume(g, r, &aseg)? else {
                return Err(Fatal::Exit(1));
            };
            compute_metric_properties(g, sg, &mut io(r), &mut lsurf)?;
            let keep01 = match scan_d(g, &keep) {
                Some(v) => v,
                None => {
                    g.notices.add(
                        &FS_1455,
                        format!(
                            "{NAME}: --label-cortex's KeepHipAmyg01 '{keep}' is not a number: FreeSurfer reads an unset value (0 here)"
                        ),
                    );
                    if !g.notices.reproduce() {
                        return Err(fail(
                            r,
                            &format!(
                                "ERROR: --label-cortex: KeepHipAmyg01 '{keep}' is not a number"
                            ),
                        ));
                    }
                    0
                }
            };
            if let Some(e) = entowm {
                let _ = writeln!(r.out, "Reading in entowm seg {e}");
                let Some(ento) = read_volume(g, r, &e)? else {
                    return Err(Fatal::Exit(1));
                };
                mri_fix_ento_wm(g, r.out, r.err, &mut aseg, &ento, 3, 2.0, 41.0, false)?;
            }
            let lc = cortex_label_decc(g, sg, &mut io(r), &mut lsurf, &aseg, 4, 4, -1, keep01)?;
            let Some(lc) = lc else {
                return Err(Fatal::Exit(1));
            };
            write_label(g, r, &lc, &out)?
        }
        StandAlone::BaryFill([surf, label, delta, out]) => {
            let Some(s) = read_surface(g, sg, r, &surf)? else {
                return Err(Fatal::Exit(1));
            };
            let Some(lab) = read_label(g, r, &label)? else {
                return Err(Fatal::Exit(1));
            };
            let (delta, shown) = match scan_lf(g, &delta) {
                Some(d) => (d, d),
                None => {
                    g.notices.add(
                        &FS_1501,
                        format!(
                            "{NAME}: --baryfill's delta '{delta}' is not a number: FreeSurfer prints a value it never set (0 here)"
                        ),
                    );
                    if !g.notices.reproduce() {
                        return Err(fail(
                            r,
                            &format!("ERROR: --baryfill: delta '{delta}' is not a number"),
                        ));
                    }
                    // FreeSurfer's fill never reads it
                    (0.1, 0.0)
                }
            };
            let _ = writeln!(r.out, "delta = {}", fmt_f(shown, 0, 6));
            let filled = label_bary_fill(g, &mut io(r), &s, &lab, delta)?;
            let outlab = match filled {
                BaryFill::Label(l) => *l,
                BaryFill::NoMask => {
                    return Err(missing(
                        g,
                        r,
                        &format!("--baryfill: the mask of {label} on {surf} could not be made"),
                    ));
                }
                BaryFill::Aborted => return Err(Fatal::Exit(ABORTED)),
            };
            let _ = writeln!(r.out, "writing to {out}");
            write_label(g, r, &outlab, &out)?;
            0
        }
        StandAlone::AnnotFillHoles([surf, annot, outannot]) => {
            let Some(mut s) = read_surface(g, sg, r, &surf)? else {
                return Err(Fatal::Exit(1));
            };
            let Some(a) = read_volume(g, r, &annot)? else {
                return Err(Fatal::Exit(1));
            };
            let Some(mut a2) = annot_fill_holes(g, r, &mut s, &a)? else {
                return Err(Fatal::Exit(1));
            };
            write_volume(g, r, &mut a2, &outannot)?
        }
    };
    Err(Fatal::Exit(status))
}

/// `AnnotFillHoles(surf, annot)` with an annotation volume (one voxel per vertex): `Found <n>
/// segids`; a label per segmentation number of its vertices (current positions), its holes
/// filled (`LabelRemoveHolesSurf`); an `int` volume (the annotation's colour table copied) of each
/// filled label's number at its vertices, later numbers over earlier ones. FS-1460 when a filled
/// label cannot be made (FreeSurfer crashes on it).
fn annot_fill_holes(
    g: &mut Globals,
    r: &mut Run,
    surf: &mut Mris,
    annot: &Mri,
) -> Result<Option<Mri>, Fatal> {
    let segids = mri_seg_id_list(g, r.err, annot, 0)?;
    let _ = writeln!(r.out, "Found {} segids", segids.len());
    let nv = surf.nvertices;
    let mut labels = Vec::with_capacity(segids.len());
    for _ in 0..segids.len() {
        labels.push(label_alloc(g, r.env, r.err, nv, None, None)?);
    }
    for vno in 0..nv {
        let segid = mri_get_vox_val(g, r.err, annot, vno, 0, 0, 0, 0)? as i32;
        let Some(n) = segids.iter().position(|&s| s == segid) else {
            return Err(missing(
                g,
                r,
                &format!(
                    "--annot-fill-holes: vertex {vno}'s number {segid} is not in the annotation's list"
                ),
            ));
        };
        let v = surf.vertex(vno as usize);
        let (x, y, z) = (v.x, v.y, v.z);
        let lab = &mut labels[n];
        let np = lab.n_points as usize;
        let lv = &mut lab.lv[np];
        lv.vno = vno;
        (lv.x, lv.y, lv.z) = (x, y, z);
        lab.n_points += 1;
    }
    let mut filled = Vec::with_capacity(labels.len());
    for lab in &labels {
        let f = label_remove_holes_surf(g, &mut io(r), surf, lab)?;
        let Some(f) = f else {
            return Err(missing(
                g,
                r,
                "--annot-fill-holes: a label's holes could not be filled",
            ));
        };
        filled.push(f);
    }
    drop(labels);
    let mut annot2 = mri_alloc(g, r.out, r.err, nv, 1, 1, MRI_INT)?;
    annot2.ct = ctab_deep_copy(g, r.err, annot.ct.as_ref());
    for (n, lab) in filled.iter().enumerate() {
        for k in 0..usize::try_from(lab.n_points).unwrap_or(0) {
            let lv = lab.lv[k];
            mri_set_vox_val(g, r.err, &mut annot2, lv.vno, 0, 0, 0, segids[n] as f32, 0)?;
        }
    }
    Ok(Some(annot2))
}
