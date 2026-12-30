// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s program (`mris_make_surfaces/mris_place_surface.cpp` 323-922): the entry
//! point [`run`] (registered as `mris_place_surface` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mris_place_surface --adgws-in <stats> --wm <wm> --invol <T1> --lh --i <surface> --o <surface>
//! --white --seg <aseg> ...` (recon-all's calls). The version options, the options
//! ([`super::options`]), the checks; the version twice, the working folder, `SUBJECTS_DIR` and the
//! command; the statistics read (or detected from `--s`' subject); the surface read, its
//! neighbourhood set, smoothed (`--nsmooth`), its intersections removed, its quality printed; the
//! white and repulsion surfaces read into their own positions; the annotation, the volume and the
//! segmentation read; the volume preprocessed ([`super::preproc`]); the vertices that must not
//! move ripped ([`super::rip`]); then for each scale (white: averages 4, 2, 1, 0 with sigma 2 to
//! 0.25; pial: 16, 8, 4, 2) the target intensities computed
//! (`larmorx_freesurfer_deform::border`) and the surface positioned; the medial wall pinned, the
//! intersections removed, the surface written.
//!
//! The positioning is `larmorx_freesurfer_deform::position` (relay 79 of track D), with the edges'
//! forces (`edgeterms`) and the points a user sets (`tps`; relay 80); the targets on a T2 or FLAIR
//! volume are [`super::multimodal`]'s, those on several volumes [`super::refine`]'s.
//!
//! FreeSurfer's threads (`--threads`, `OMP_NUM_THREADS`) run the target intensities' and the metric
//! properties' loops; the port's run on the same count, one answer for any.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-place-surface.md`): FS-1140 (a working folder of 2,000 bytes or
//! more), FS-1479 (`--alt-border-low`'s label beyond the surface), FS-1558 (a second output that
//! cannot be written), FS-1559 (no input volume), FS-1865 (`--cover-seg` frees the
//! positioning's volume), FS-1866 (`--repulse` and `--surf-repulse` not heeded), and those of the
//! modules; FS-2252 (`--spring_nzr` when no edge is free), FS-2255 (the limits given lost where the statistics are
//! detected).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_1140, FS_1479, FS_1558, FS_1559, FS_1560, FS_1865, FS_1866, FS_2195, FS_2252, FS_2255,
};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{get_vm_peak, resolve};
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, handle_version_option};
use larmorx_freesurfer_deform::border::{
    BorderArgs, compute_border_values, find_expansion_regions,
};
use larmorx_freesurfer_deform::intersect::remove_intersections;
use larmorx_freesurfer_deform::position::{PlaceArgs, Trace, position_surface};
use larmorx_freesurfer_deform::shrink::shrink_faces;
use larmorx_freesurfer_deform::tps::SurfacePointSet;
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MRI_INT, mri_alloc};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::read_annotation;
use larmorx_freesurfer_surf::coords::{Io, blend_xyz_and_txyz};
use larmorx_freesurfer_surf::metric::{average_vertex_positions, store_metric_properties};
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props8;
use larmorx_freesurfer_surf::props10::{
    mris_corner_metric, mris_corners, mris_edge_metric, mris_edge_stats, mris_edges,
    mris_face_metric_on, mris_pretty_print_surf_quality_stats,
};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::ripmidline::{GRAY_CSF, GRAY_WHITE};
use larmorx_freesurfer_surf::surfmri::copy_mris;
use larmorx_freesurfer_surf::valfilter::average_marked_vals;
use larmorx_freesurfer_surf::valmarks::{clear_mark2s, set_val2, set_vals};
use larmorx_freesurfer_surf::views::{
    ORIGINAL_VERTICES, PIAL_VERTICES, TARGET_VERTICES, TMP_VERTICES, WHITE_VERTICES,
};
use larmorx_freesurfer_surf::vpos::read_vertex_positions;

use super::multimodal;
use super::options::{
    CONTRAST_FLAIR, Options, check_options, limit, parse_commandline, white_border_low,
};
use super::preproc::{Volumes, preprocess};
use super::refine::refine_targets;
use super::rip;
use super::stats;
use super::targets::{cbv_zero, cover_seg};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_place_surface";

/// `mris_place_surface.help.xml`, the text `print_help` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_place_surface.help.xml");

/// `getcwd(cwd, 2000)`'s buffer.
const CWD_ROOM: usize = 2000;
/// The status of a process ended by `SIGSEGV` or `SIGABRT`, as a shell reports it.
const SEGFAULT: i32 = 139;
const ABORT: i32 = 134;

/// What the unit probe is given in place of each positioning: the surface as
/// `MRISpositionSurface` would receive it, and the iteration.
pub type Probe<'a> = &'a mut dyn FnMut(&Mris, i32);

/// The streams and the environment of a run.
pub struct Run<'a, 'p> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    /// The environment the program sees (`--sd` sets `SUBJECTS_DIR` in it).
    pub env: Environment,
    pub dir: Option<&'a std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
    /// `--tps-debug` given: the point set's last lines at the process's end.
    pub farewell: bool,
    /// The unit probe's hook (`None`: the program).
    pub probe: Option<Probe<'p>>,
    /// The positioning's view for the probes.
    pub trace: Trace<'p>,
    /// When the loop over the scales began.
    start: std::time::Instant,
}

impl Run<'_, '_> {
    /// `getenv("SUBJECTS_DIR")` as `%s` shows it.
    pub fn subjects_dir(&self) -> String {
        self.env
            .get("SUBJECTS_DIR")
            .map_or_else(|| "(null)".to_owned(), |v| v.to_string_lossy().into_owned())
    }
}

/// `mris_place_surface`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; a crash or an abort (`reproduce`) loses what
/// FreeSurfer had not written out (all but its full 4,096-byte buffers after its last flush).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_probed(args, settings, out, err, None, Trace::default())
}

/// [`run`] with the unit probe's hook and view.
pub fn run_probed<'p>(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
    probe: Option<Probe<'p>>,
    trace: Trace<'p>,
) -> u8 {
    let mut g = Globals::of(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let streams = cstdout::streams(&g, out);
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: settings.env.clone(),
            dir: settings.dir.as_deref(),
            lost: false,
            farewell: false,
            probe,
            trace,
            start: std::time::Instant::now(),
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        let crash = i32::from(status) == SEGFAULT || i32::from(status) == ABORT;
        if r.farewell && !crash {
            SurfacePointSet::farewell(r.out);
        }
        (status, r.lost || crash)
    };
    streams.finish(lost && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `sprintf` into a buffer of `room` bytes: FS-1560, a path that does not fit aborts the official
/// build; by default the whole path is kept, noted.
pub fn buffer_name(
    g: &mut Globals,
    r: &mut Run,
    path: String,
    room: usize,
) -> Result<String, Fatal> {
    if path.len() >= room {
        g.notices.add(
            &FS_1560,
            format!(
                "{NAME}: a path of {} bytes made from --s does not fit FreeSurfer's buffer of {room} (it aborts); kept whole",
                path.len()
            ),
        );
        if g.notices.reproduce() {
            let _ = r
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            return Err(Fatal::Exit(ABORT));
        }
    }
    Ok(path)
}

/// The working folder `cd` prints: FS-1140, a name of 2,000 bytes or more does not fit the
/// program's buffer and FreeSurfer prints what its stack held; larmorx prints the whole name by
/// default and nothing in `reproduce`, noted.
fn cwd_line(g: &mut Globals, r: &Run) -> String {
    let cwd = system::cwd(r.dir).unwrap_or_default();
    if cwd.len() < CWD_ROOM {
        return cwd;
    }
    g.notices.add(
        &FS_1140,
        format!(
            "{NAME}: a working folder of {} bytes, 2,000 or more, does not fit FreeSurfer's buffer (it prints memory contents after cd)",
            cwd.len()
        ),
    );
    if g.notices.reproduce() {
        String::new()
    } else {
        cwd
    }
}

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

fn gf(v: f32) -> String {
    g6(f64::from(v))
}

/// An `Io` on the run's streams with `env`.
macro_rules! io {
    ($r:expr, $env:expr) => {
        Io {
            out: &mut *$r.out,
            err: &mut *$r.err,
            env: $env,
        }
    };
}

/// `mris_place_surface`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env0 = r.env.clone();
    let (nargs, left) = handle_version_option(g, &env0, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let cmdline = argv2cmdline(&left);
    let cwd = cwd_line(g, r);
    g.progname = left[0].clone();
    diag_init(g, &env0, r.out);
    g.gdiag |= DIAG_SHOW;
    let mut sg = SurfGlobals::default();
    let mut o = Options::new();
    parse_commandline(g, &mut sg, r, &mut o, &left[1..])?;
    check_options(g, r, &mut o)?;
    if o.checkoptsonly {
        return Ok(());
    }
    repulsion_weights(g, &mut o);
    let version = get_version();
    let _ = write!(
        r.out,
        "{version}\n{version}\n\ncd {cwd}\nsetenv SUBJECTS_DIR {}\n{cmdline}\n\n",
        r.subjects_dir()
    );
    let _ = r.out.flush();
    if o.adgwsinfile.is_none() {
        let (subject, hemi) = (o.subject.clone(), o.hemi.clone());
        if stats::auto_detect_subject(
            g,
            &mut sg,
            r,
            &mut o.adgws,
            subject.as_deref(),
            hemi.as_deref(),
        )? != 0
        {
            return Err(Fatal::Exit(1));
        }
        o.adgws.white_border_low_factor = -10.0;
        keep_given_limits(g, &mut o);
    }
    if let Some(name) = o.adgwsoutfile.as_deref() {
        let ok = std::fs::write(resolve(r.dir, name), o.adgws.print()).is_ok();
        if !ok {
            return Err(Fatal::Exit(1));
        }
    }
    let mut surf = read_surface(g, &mut sg, r, &o)?;
    let e = place(g, &mut sg, r, &mut o, &mut surf);
    // the surface's many lists are released with the process, as FreeSurfer's
    larmorx_freesurfer_core::leave::leave(surf);
    e
}

/// FS-2255: the statistics detected after the options are read take the place of every limit an option gave
/// (`--white_border_hi` and the nine others); by default the given ones are kept.
fn keep_given_limits(g: &mut Globals, o: &mut Options) {
    let given = std::mem::take(&mut o.limits_given);
    let mut lost = Vec::new();
    for (name, v) in &given {
        let Some(limit) = limit(&mut o.adgws, name) else {
            continue;
        };
        if limit.to_bits() == v.to_bits() {
            continue;
        }
        lost.push(format!("{name} {} ({} detected)", g6(*v), g6(*limit)));
        if !g.notices.reproduce() {
            *limit = *v;
        }
    }
    if !lost.is_empty() {
        g.notices.add(
            &FS_2255,
            format!(
                "{NAME} without --adgws-in: FreeSurfer loses {}",
                lost.join(", ")
            ),
        );
    }
}

/// The weights of the two repulsions by the surface's kind: the white surface 5 from its own
/// vertices and 0 from another surface, the pial one 0 (unless `--repulse`) and 5. FS-1866:
/// FreeSurfer gives the white surface these whatever `--repulse` and `--surf-repulse` said, and the
/// pial one 5 for `--surf-repulse 0`; by default larmorx keeps the weights given.
fn repulsion_weights(g: &mut Globals, o: &mut Options) {
    let p = &mut o.parms.p;
    let given = (p.l_repulse, p.l_surf_repulse);
    let official = match o.surftype {
        GRAY_WHITE => (5.0, 0.0),
        GRAY_CSF => (
            if o.l_repulse_set { given.0 } else { 0.0 },
            if given.1 == 0.0 { 5.0 } else { given.1 },
        ),
        _ => return,
    };
    let kept = (
        if o.l_repulse_set { given.0 } else { official.0 },
        if o.l_surf_repulse_set {
            given.1
        } else {
            official.1
        },
    );
    if kept != official {
        g.notices.add(
            &FS_1866,
            format!(
                "{NAME}: --repulse or --surf-repulse given, FreeSurfer places the surface with {} and {}",
                gf(official.0),
                gf(official.1)
            ),
        );
    }
    let w = if g.notices.reproduce() {
        official
    } else {
        kept
    };
    (p.l_repulse, p.l_surf_repulse) = w;
}

/// The input surface read and prepared: the blend, the neighbourhood, the smoothing, the metric
/// properties, the intersections, the quality, the other surfaces' positions, the annotation.
fn read_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
) -> Result<Mris, Fatal> {
    let env = r.env.clone();
    let dir = r.dir;
    let insurf = o.insurfpath.clone().expect("checked");
    let _ = writeln!(r.out, "Reading in input surface {insurf}");
    let Some(mut surf) = readwrite::read(g, sg, &mut io!(r, &env), dir, &insurf, true)? else {
        return Err(Fatal::Exit(1));
    };
    let surf_ref = &mut surf;
    let mut io = io!(r, &env);
    // `MRISreadVertexPositions`: any error ends the program with status 1
    let read_positions = |g: &mut Globals,
                          sg: &mut SurfGlobals,
                          io: &mut Io,
                          surf: &mut Mris,
                          name: &str|
     -> Result<(), Fatal> {
        match read_vertex_positions(g, sg, io, dir, surf, name)? {
            0 => Ok(()),
            _ => Err(Fatal::Exit(1)),
        }
    };
    if let Some(name) = o.blendsurfpath.as_deref() {
        save_vertex_positions(g, &mut io, surf_ref, TMP_VERTICES)?;
        read_positions(g, sg, &mut io, surf_ref, name)?;
        blend_xyz_and_txyz(surf_ref, o.blendweight as f32, (1.0 - o.blendweight) as f32);
    }
    mris_edges(&mut io, surf_ref);
    mris_corners(g, &mut io, surf_ref)?;
    compute_metric_properties(g, sg, &mut io, surf_ref)?;
    if o.nbrs > 1 {
        set_neighborhood_size_and_dist(g, sg, &mut io, surf_ref, o.nbrs)?;
    }
    if o.nsmoothsurf > 0 {
        if !o.smooth_after_rip {
            let _ = writeln!(
                io.out,
                "Smoothing surface before ripping with {} iterations",
                o.nsmoothsurf
            );
            average_vertex_positions(g, &mut io, surf_ref, o.nsmoothsurf)?;
        }
    } else {
        let _ = io.out.write_all(b"Not smoothing input surface\n");
    }
    compute_metric_properties(g, sg, &mut io, surf_ref)?;
    store_metric_properties(surf_ref);
    remove_intersections(g, &mut io, surf_ref, 0)?;
    set_vals(surf_ref, -1.0);
    set_val2(surf_ref, 0.0);
    clear_mark2s(surf_ref);
    mris_face_metric_on(g.threads, sg, &mut io, surf_ref);
    mris_edge_metric(g, sg, &mut io, surf_ref)?;
    mris_corner_metric(g, &mut io, surf_ref)?;
    let mut text = Vec::new();
    mris_pretty_print_surf_quality_stats(g, sg, &mut io, &mut text, surf_ref)?;
    let _ = io.out.write_all(&text);
    let _ = io.out.flush();

    for (name, what, which) in [
        (o.whitesurfpath.as_deref(), "white", WHITE_VERTICES),
        (o.repulsesurfpath.as_deref(), "repulsion", ORIGINAL_VERTICES),
    ] {
        let Some(name) = name else {
            save_vertex_positions(g, &mut io, surf_ref, which)?;
            continue;
        };
        let _ = writeln!(io.out, "Reading {what} surface coordinates from {name}");
        save_vertex_positions(g, &mut io, surf_ref, TMP_VERTICES)?;
        read_positions(g, sg, &mut io, surf_ref, name)?;
        save_vertex_positions(g, &mut io, surf_ref, which)?;
        restore_vertex_positions(g, &mut io, surf_ref, TMP_VERTICES)?;
    }
    if o.surftype == GRAY_CSF {
        save_vertex_positions(g, &mut io, surf_ref, PIAL_VERTICES)?;
    }
    save_vertex_positions(g, &mut io, surf_ref, TMP_VERTICES)?;

    match o.aparcpath.as_deref() {
        Some(name) => {
            let _ = writeln!(io.out, "Reading in aparc {name}");
            if read_annotation(g, sg, &mut io, dir, surf_ref, name, -1, None)? != NO_ERROR {
                log::error_exit(
                    g,
                    io.err,
                    ERROR_NOFILE,
                    &format!("{name}: could not read annotation"),
                )?;
            }
        }
        None => {
            let _ = io.out.write_all(b"Not reading in aparc\n");
        }
    }
    Ok(surf)
}

/// `CBV_OPTIONS::ReadAltBorderLowLabel()`: the label's vertices take the other lowest border
/// intensity. FS-1479: a vertex number outside the surface is written outside the map by
/// FreeSurfer; larmorx leaves it out, in both modes, noted.
fn read_alt_border_low_label(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    nvertices: i32,
) -> Result<(), Fatal> {
    let name = o.cbvo.alt_border_low_label_file.clone().expect("given");
    let _ = writeln!(r.out, "CBVO Reading label {name}");
    let _ = r.out.flush();
    let env = r.env.clone();
    let Some(l) = label_read(g, &env, r.out, r.err, r.dir, None, &name)? else {
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "CBVO Creating mask {nvertices}");
    let mask = o.cbvo.alt_border_low_mask.as_mut().expect("allocated");
    let n = usize::try_from(l.n_points).unwrap_or(0).min(l.lv.len());
    let mut outside = 0;
    for p in &l.lv[..n] {
        match usize::try_from(p.vno).ok().and_then(|i| mask.get_mut(i)) {
            Some(m) => *m = 1,
            None => outside += 1,
        }
    }
    if outside > 0 {
        g.notices.add(
            &FS_1479,
            format!("{NAME}: --alt-border-low's label has {outside} points without a vertex of the surface (FreeSurfer writes outside its map)"),
        );
    }
    Ok(())
}

/// The volumes, the ripping, the loop over the scales and the writing.
fn place(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &mut Options,
    surf: &mut Mris,
) -> Result<(), Fatal> {
    let env = r.env.clone();
    let Some(involpath) = o.involpath.clone() else {
        g.notices.add(
            &FS_1559,
            format!("{NAME}: no input volume (--invol): FreeSurfer crashes where it reads it (status 139)"),
        );
        if g.notices.reproduce() {
            let _ = r.out.write_all(b"Reading in input volume (null)\n");
            return Err(Fatal::Exit(SEGFAULT));
        }
        let _ = writeln!(r.err, "ERROR: no input volume set (--invol)");
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "Reading in input volume {involpath}");
    let Some(invol) = mri_read_volume(g, r.out, r.err, &env, r.dir, &involpath)? else {
        return Err(Fatal::Exit(1));
    };
    let mut seg = None;
    if let Some(name) = o.segvolpath.clone() {
        let _ = writeln!(r.out, "Reading in seg volume {name}");
        seg = mri_read_volume(g, r.out, r.err, &env, r.dir, &name)?;
        if seg.is_none() {
            return Err(Fatal::Exit(1));
        }
    }
    let seg = seg.as_ref();
    let vols = if o.do_intensity_proc {
        preprocess(g, r, o, invol, seg)?
    } else {
        Volumes {
            invol,
            cbv: None,
            ps: None,
        }
    };
    let hemi = o.hemi.clone();
    let surftype = o.surftype;
    let mut rip = std::mem::take(&mut o.rip);
    // (`RIP_MNGR` on each iteration too: the white surface's midline)
    let again = seg.is_some() && surftype == GRAY_WHITE && rip.midline;
    let mut rip_all = |g: &mut Globals,
                       sg: &mut SurfGlobals,
                       r: &mut Run,
                       surf: &mut Mris|
     -> Result<(), Fatal> {
        match rip.rip_vertices(g, sg, r, surf, seg, &vols.invol, hemi.as_deref(), surftype)? {
            0 => Ok(()),
            _ => Err(Fatal::Exit(1)),
        }
    };
    rip_all(g, sg, r, surf)?;
    if o.nsmoothsurf > 0 && o.smooth_after_rip {
        let _ = writeln!(
            r.out,
            "Smoothing surface after ripping with {} iterations",
            o.nsmoothsurf
        );
        average_vertex_positions(g, &mut io!(r, &env), surf, o.nsmoothsurf)?;
    }
    let mut mmvol = None;
    let mut mm_kept = None;
    if let Some(name) = o.mmvolpath.clone() {
        let _ = writeln!(r.out, "Reading in multimodal volume {name}");
        mmvol = mri_read_volume(g, r.out, r.err, &env, r.dir, &name)?;
        if mmvol.is_none() {
            return Err(Fatal::Exit(1));
        }
    }
    if mmvol.is_some() || o.use_mm_refine || o.use_mm_refine_weights {
        let _ = r.out.write_all(b"Using multi modal weights \n");
        let _ = r.out.flush();
        let p = &mut o.parms.p;
        if !o.l_intensity_set {
            p.l_intensity = 0.0;
        } else if mmvol.is_some() && p.l_intensity > 0.0 {
            // FS-2195 (kept in both modes)
            g.notices.add(
                &FS_2195,
                format!("{NAME}: --intensity {} with --mmvol: the first volume is pulled towards the second volume's values", gf(p.l_intensity)),
            );
        }
        if !o.l_location_set {
            p.l_location = 0.5;
        }
        if !o.l_repulse_set {
            p.l_repulse = 0.025;
        }
        if !o.l_nspring_set {
            p.l_nspring = 1.0;
        }
        if !o.l_curv_set {
            p.l_curv = 0.5;
        }
        o.parms.check_tol = 1;
        o.max_pial_averages = 4;
    }
    {
        let p = &o.parms.p;
        let _ = writeln!(
            r.out,
            "opt weights int={} loc={} rep={} nspr={} curv={}",
            gf(p.l_intensity),
            gf(p.l_location),
            gf(p.l_repulse),
            gf(p.l_nspring),
            gf(p.l_curv)
        );
        let _ = r.out.flush();
    }
    {
        let p = &mut o.parms;
        if (p.l_hinge > 0.0 || p.l_spring_nzr > 0.0) && p.l_spring_nzr != 0.0 {
            // the edges' mean length, at which the springs rest
            let s = mris_edge_stats(g, sg, &mut io!(r, &env), surf, 0, None)?;
            p.l_spring_nzr_len = match s {
                Some(s) => s[1] as f32,
                None => {
                    // FS-2252: no edge whose four corners are free: FreeSurfer reads through a null pointer
                    g.notices.add(
                        &FS_2252,
                        format!("{NAME} --spring_nzr: no edge has its four corners free (FreeSurfer crashes, status 139): the mean length of all edges is the resting one"),
                    );
                    if g.notices.reproduce() {
                        return Err(Fatal::Exit(SEGFAULT));
                    }
                    let edges = surf.edges.as_deref().unwrap_or(&[]);
                    let sum: f64 = edges.iter().map(|e| e.len).sum();
                    (sum / edges.len().max(1) as f64) as f32
                }
            };
        }
    }
    let mid = (f64::from(surf.nvertices) / 2.0).round() as usize;
    if surf.nvertices > 0 {
        let v = surf.vertex(mid);
        let t = |a: f32, b: f32, c: f32| format!("({},{},{})", gf(a), gf(b), gf(c));
        let _ = writeln!(
            r.out,
            "vertex {mid}: xyz = {} oxyz = {} wxzy = {} pxyz = {} ",
            t(v.x, v.y, v.z),
            t(v.origx, v.origy, v.origz),
            t(v.whitex, v.whitey, v.whitez),
            t(v.pialx, v.pialy, v.pialz)
        );
        let _ = r.out.flush();
    }

    let a = &o.adgws;
    let mut b = BorderArgs {
        inside_hi: 0.0,
        border_hi: 0.0,
        border_low: 0.0,
        outside_low: 0.0,
        outside_hi: 0.0,
        sigma: 0.0,
        max_thickness: 2.0 * o.max_cbv_dist,
        which: surftype,
        thresh: 0.5,
        flags: o.parms.p.flags,
        vno_start: -1,
        vno_stop: -1,
        verbose: true,
    };
    let (mut sigma, n_min);
    if surftype == GRAY_WHITE {
        sigma = f64::from(o.white_sigma);
        if o.n_averages == 0 {
            o.n_averages = o.max_white_averages;
        }
        n_min = o.min_white_averages;
        b.inside_hi = a.white_inside_hi;
        b.border_hi = a.white_border_hi;
        b.outside_low = a.white_outside_low;
        b.outside_hi = a.white_outside_hi;
        b.border_low = white_border_low(g, o);
    } else {
        sigma = f64::from(o.pial_sigma);
        if o.n_averages == 0 {
            o.n_averages = o.max_pial_averages;
        }
        n_min = o.min_pial_averages;
        b.inside_hi = a.pial_inside_hi;
        b.border_hi = a.pial_border_hi;
        b.border_low = a.pial_border_low;
        b.outside_low = a.pial_outside_low;
        b.outside_hi = a.pial_outside_hi;
    }
    o.cbvo.alloc(r.out, surf);
    if o.cbvo.alt_border_low_label_file.is_some() {
        let _ = r.out.write_all(b"CBVO High Myelin\n");
        let f = o.cbvo.alt_border_low_factor;
        o.cbvo.alt_border_low =
            f * f64::from(o.adgws.gray_mean) + (1.0 - f) * f64::from(o.adgws.white_mean);
        read_alt_border_low_label(g, r, o, surf.nvertices)?;
        let _ = writeln!(
            r.out,
            "AltBorderLowFactor = {}, AltBorderLow = {}",
            g6(f),
            g6(o.cbvo.alt_border_low)
        );
    }

    if let Some(t) = o.tps.as_mut() {
        t.debug = o.tps_debug;
        let w = o.parms.p.l_targetpointset;
        if (w.is_nan() || w < 0.0) && !g.notices.reproduce() {
            t.crash(g, false)?;
            let _ = writeln!(r.err, "ERROR: --tps: the weight {} is not above 0", gf(w));
            return Err(Fatal::Exit(1));
        }
    }

    let _ = writeln!(r.out, "n_averages {}", o.n_averages);
    r.start = std::time::Instant::now();
    // `involCBV` once `--cover-seg` has replaced it
    let mut cover = None;
    // (FS-1865: FreeSurfer has freed the volume the surface is positioned on)
    let mut freed = false;
    // (`--mm-refine`'s `<out>.target` not written)
    let mut targets_failed = false;
    let mut i = 0;
    while o.n_averages >= n_min {
        let _ = writeln!(
            r.out,
            "Iteration {i} =========================================\nn_averages={}, current_sigma={}",
            o.n_averages,
            g6(sigma)
        );
        let _ = r.out.flush();
        if o.shrink_thresh >= 0.0 && i == 1 {
            let _ = writeln!(r.out, "Shrinking big triangles {}", g6(o.shrink_thresh));
            shrink_faces(g, sg, &mut io!(r, &env), surf, o.shrink_thresh, 0)?;
        }
        if again {
            let _ = r.out.write_all(b"Freezing midline and others\n");
            let _ = r.out.flush();
            rip_all(g, sg, r, surf)?;
        }
        if i == 0
            && let Some(cs) = o.mri_cover_seg.as_ref()
        {
            cover = cover_seg(g, &mut io!(r, &env), surf, vols.cbv(), cs, surftype)?;
            if vols.cbv.is_none() {
                g.notices.add(
                    &FS_1865,
                    format!("{NAME} --cover-seg: FreeSurfer frees the one volume it has for the targets and the positioning, and then positions the surface on it"),
                );
                freed = true;
            }
        }
        o.parms.p.sigma = sigma as f32;
        o.parms.p.n_averages = o.n_averages;
        b.sigma = sigma;
        let mut io = io!(r, &env);
        if o.use_mm_refine {
            let _ = writeln!(
                io.out,
                "Computing pial target locations using multimodal ({})",
                o.mm_contrast_type
            );
            let _ = io.out.flush();
            let least = o.mm_refine_min_pgrey;
            let all = r.trace.refine_sees_all;
            refine_targets(g, &mut io, surf, &o.mmvols, seg, &vols.invol, least, all)?;
            if !write_targets(g, sg, &mut io, r.dir, surf, o)? {
                targets_failed = true;
            }
        } else if let Some(t2) = mmvol.as_ref() {
            let _ = writeln!(
                io.out,
                "Computing pial target locations using multimodal ({})",
                o.mm_contrast_type
            );
            let _ = io.out.flush();
            let flair = o.mm_contrast_type == CONTRAST_FLAIR;
            let a = multimodal::Args {
                contrast: o.mm_contrast_type,
                min_inside: f64::from(o.t2_min_inside),
                max_inside: f64::from(o.t2_max_inside),
                min_outside: o.t2_min_outside,
                max_outside: o.t2_max_outside,
                max_outward_dist: 3.0,
                left_inside_pct: if flair { 0.01 } else { 0.1 },
                right_inside_pct: 0.01,
                left_outside_pct: 0.5,
                right_outside_pct: 0.5,
                wm_weight: 3.0,
                pial_sigma: f64::from(o.pial_sigma),
            };
            let dir = r.dir;
            multimodal::pial_targets(
                g,
                sg,
                &mut io,
                dir,
                surf,
                t2,
                seg,
                &vols.invol,
                &a,
                &mut mm_kept,
            )?;
        } else if o.cbv_zero {
            cbv_zero(g, &mut io, surf, cover.as_ref().unwrap_or(vols.cbv()))?;
        } else {
            let _ = io.out.write_all(b"Computing target border values \n");
            compute_border_values(
                g,
                &mut io,
                surf,
                &mut o.cbvo,
                cover.as_ref().unwrap_or(vols.cbv()),
                &b,
                None,
                o.stopmask.as_ref(),
                seg,
                cma_label_to_name,
            )?;
            if seg.is_some() && surftype == GRAY_WHITE {
                let _ = io.out.write_all(b"Finding expansion regions\n");
                let _ = io.out.flush();
                find_expansion_regions(g, &mut io, surf);
            }
            if o.vavgs > 0 {
                let _ = writeln!(
                    io.out,
                    "Averaging target values for {} iterations...",
                    o.vavgs
                );
                average_marked_vals(surf, o.vavgs);
            }
        }
        let p = &mut o.parms.p;
        if surftype == GRAY_CSF {
            p.l_tspring = p.l_tspring.min(1.0);
        }
        p.l_nspring = p.l_nspring.min(1.0);
        p.l_spring = p.l_spring.min(1.0);
        let _ = writeln!(
            io.out,
            "Positioning Surface: tspring = {}, nspring = {}, spring = {}, niters = {} l_repulse = {}, l_surf_repulse = {}, checktol = {}",
            gf(p.l_tspring),
            gf(p.l_nspring),
            gf(p.l_spring),
            p.niterations,
            gf(p.l_repulse),
            gf(p.l_surf_repulse),
            o.parms.check_tol
        );
        let _ = io.out.flush();
        for subiter in 0..o.nsubiters {
            let _ = writeln!(r.out, "\n\nPositioning surface subiter {subiter}");
            let _ = r.out.flush();
            match r.probe.as_mut() {
                Some(f) => f(surf, i),
                None if freed && g.notices.reproduce() => return Err(Fatal::Exit(SEGFAULT)),
                None => position_surface(
                    g,
                    sg,
                    &mut io!(r, &env),
                    r.dir,
                    surf,
                    vols.ps(),
                    vols.ps(),
                    &mut o.parms.p,
                    PlaceArgs {
                        check_tol: o.parms.check_tol,
                        location_move_len: o.location_move_len,
                        l_hinge: o.parms.l_hinge,
                        l_spring_nzr: o.parms.l_spring_nzr,
                        l_spring_nzr_len: o.parms.l_spring_nzr_len,
                    },
                    o.tps.as_mut(),
                    &mut r.trace,
                )?,
            }
            let _ = r.out.write_all(b"  done positioning surface\n");
            let _ = r.out.flush();
        }
        if o.n_averages == 0 {
            break;
        }
        o.n_averages /= 2;
        sigma /= 2.0;
        i += 1;
    }
    if r.probe.is_some() {
        return Ok(());
    }
    drop(vols);
    finish(g, r, o, surf, targets_failed)
}

/// `<out>.target`: the surface with its vertices at their targets (`--mm-refine`, at every scale,
/// the last one's kept); whether it was written.
fn write_targets(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    surf: &Mris,
    o: &Options,
) -> Result<bool, Fatal> {
    let mut to = props8::clone(g, sg, io, surf)?;
    for vno in 0..usize::try_from(surf.nvertices).unwrap_or(0) {
        let from = surf.vertex(vno);
        let v = to.vertex_mut(vno);
        (v.x, v.y, v.z) = (from.targx, from.targy, from.targz);
    }
    let name = format!("{}.target", o.outsurfpath.as_deref().expect("checked"));
    let e = readwrite::write(g, io, dir, &mut to, &name)?;
    larmorx_freesurfer_core::leave::leave(to);
    Ok(e == 0)
}

/// The medial wall pinned, the intersections removed, the surface and the second outputs
/// written. FS-1558: FreeSurfer ends with status 0 when one of those cannot be written; larmorx
/// with 1 by default, noted.
fn finish(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    surf: &mut Mris,
    targets_failed: bool,
) -> Result<(), Fatal> {
    let env = r.env.clone();
    let dir = r.dir;
    if let Some(l) = o.pinlabel.as_ref() {
        let _ = r.out.write_all(b"Pinning medial wall to white surface\n");
        rip::pin_medial_wall_to_white(surf, l);
    }
    let _ = r.out.write_all(b"Removing intersections\n");
    let _ = r.out.flush();
    remove_intersections(g, &mut io!(r, &env), surf, 0)?;
    let minutes = r.start.elapsed().as_millis() as f32;
    let name = o.outsurfpath.clone().expect("checked");
    let _ = write!(
        r.out,
        "#ET# mris_place_surface {} minutes\n\n\nWriting output to {name}\n",
        fmt_f(f64::from(minutes / (60.0 * 1000.0)), 5, 2)
    );
    if readwrite::write(g, &mut io!(r, &env), dir, surf, &name)? != 0 {
        let _ = writeln!(r.out, "ERROR: writing to {name}");
        return Err(Fatal::Exit(1));
    }
    let mut failed: Vec<String> = Vec::new();
    if targets_failed {
        failed.push(format!("{name}.target"));
    }
    if let Some(name) = o.ripflagout.clone() {
        let _ = writeln!(r.out, "Writing ripflagout to {name}");
        let m = copy_mris(g, &mut io!(r, &env), None, surf, 0, "ripflag")?.into_new();
        let Some(mut m) = m else {
            return Err(Fatal::Exit(1));
        };
        if mri_write(g, r.out, r.err, &env, dir, &mut m, &name, None, -1)? != 0 {
            failed.push(name);
        }
    }
    if let Some(name) = o.local_max_file.clone() {
        let _ = writeln!(r.out, "Writing LocalMaxFoundFlag to {name}");
        let found = o.cbvo.local_max_found.as_deref().expect("allocated");
        let n = found.len() as i32;
        let mut m = mri_alloc(g, r.out, r.err, n, 1, 1, MRI_INT)?;
        for (i, &v) in found.iter().enumerate() {
            mri_set_vox_val(g, r.err, &mut m, i as i32, 0, 0, 0, v as f32, 0)?;
        }
        if mri_write(g, r.out, r.err, &env, dir, &mut m, &name, None, -1)? != 0 {
            failed.push(name);
        }
    }
    if let Some(name) = o.target_surface_file.clone() {
        let mut io = io!(r, &env);
        save_vertex_positions(g, &mut io, surf, TMP_VERTICES)?;
        restore_vertex_positions(g, &mut io, surf, TARGET_VERTICES)?;
        let _ = writeln!(io.out, "writing surface targets to {name}");
        // (`MRISwrite` answers 1 for an STL file it has written)
        let e = readwrite::write(g, &mut io, dir, surf, &name)?;
        restore_vertex_positions(g, &mut io, surf, TMP_VERTICES)?;
        let stl = name.to_ascii_lowercase().ends_with(".stl");
        if (e != 0) != stl {
            failed.push(name);
        }
    }
    if let Some(t) = o.tps.as_mut() {
        let mut io = io!(r, &env);
        for (name, targets) in [(&o.tps_targets, true), (&o.tps_vertices, false)] {
            if let Some(name) = name {
                let ps = if targets {
                    t.targets()
                } else {
                    t.vertices(surf)
                };
                if std::fs::write(resolve(dir, name), ps.save_bytes()).is_err() {
                    failed.push(name.clone());
                }
            }
        }
        if let Some(name) = &o.tps_mask {
            let mut m = t.mask(g, &mut io, surf)?;
            if mri_write(g, io.out, io.err, &env, dir, &mut m, name, None, -1)? != 0 {
                failed.push(name.clone());
            }
        }
        if let Some(name) = &o.tps_vector
            && !t.write_tracks(g, &mut io, dir, surf, name, 10)?
        {
            failed.push(name.clone());
        }
        if let Some(name) = &o.tps_patch
            && !t.write_as_patch(g, &mut io, dir, surf, name, 3)?
        {
            failed.push(name.clone());
        }
    }
    let _ = writeln!(
        r.out,
        "#VMPC# mris_place_surfaces VmPeak  {}\nmris_place_surface done",
        get_vm_peak(g)
    );
    if !failed.is_empty() {
        g.notices.add(
            &FS_1558,
            format!(
                "{NAME}: {} could not be written (FreeSurfer ends with status 0)",
                failed.join(", ")
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
