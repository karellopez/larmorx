// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_expand`'s program (`mris_expand/mris_expand.cpp` 1-486: `main`, `get_option`, `usage_exit`):
//! the entry point [`run`] (registered as `mris_expand` in the crate's `PROGRAMS`), [`main`] and the
//! options ([`get_option`]). The expansion is `larmorx_freesurfer_deform::growth`.
//!
//! `mris_expand [options] <surface> <mm> <output surface>`. Read beside the surface with `-thickness`
//! or `-tmap`: the thickness (`-thickness_name`), the pial surface (`-pial`) and `sphere`. The output is
//! written as given; with `-N <n>` above 1 each step of the expansion, as
//! `<lh|rh>.<the output's name after its first dot><%03d>` in the working folder, and no output.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-mris-expand.md`): FS-2057 to FS-2068.

use std::io::Write;

use larmorx_core::defects::{FS_2060, FS_2061, FS_2062, FS_2063, FS_2064, FS_2065};
use larmorx_core::ranlux::Ranlux;
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi, double_to_int_x86, fmt_f};
use larmorx_freesurfer_core::diag::DIAG_WRITE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::randomfields::{RfGenerator, rf_spec_init};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::{file_name_only, nint, stricmp};
use larmorx_freesurfer_deform::growth::{Growth, grow_surface};
use larmorx_freesurfer_deform::parms::{INTEGRATE_MOMENTUM, IntegrationParms};
use larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::mri_read;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_vol_geom_from_mri};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::labelsurf::label_rip;
use larmorx_freesurfer_surf::metric::store_metric_properties;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::valfile::write_values;
use larmorx_freesurfer_surf::valfilter::average_vals;
use larmorx_freesurfer_surf::valmarks::rip_zero_thickness_regions;
use larmorx_freesurfer_surf::views::{PIAL_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_surf::vpos::{
    read_canonical_coordinates, read_original_properties, read_vertex_positions,
};

use crate::program::{self, Run, missing_value};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mris_expand";

/// `usage_exit`'s text.
const USAGE: &str = "Usage: mris_expand [options] <input surface> <mm> <output surface>
  Example: mris_expand -thickness lh.white 0.5 lh.graymid
  Example: mris_expand -label labelfile lh.white 0.5 lh.graymid
  Example: mris_expand -tmap thickness_pct_target.mgz lh.white 0.5 lh.graymid
     use a prespecified map of percent thickness to compute the target locations for expansion
  Example: mris_expand -tmap random 2 .25 .75 100 -wd tmap.mgz lh.white 0.5 lh.graymid
     creates a random target distance map with gaussian sampling (mean=.5, std=2) and cropping to .25/.75
     and spatial averaging 100 times (cropping is average averaging). The map will be written to 
     file tmap.mgz
";

/// `mris_expand`'s entry point: its original arguments (without the program's name), the settings,
/// the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// The options (the program's file-scope variables; `parms` holds the integration's).
struct Options {
    use_thickness: i32,
    nsurfaces: i32,
    thickness_name: String,
    pial_name: String,
    tmap_fname: Option<String>,
    tmap_write_fname: Option<String>,
    tmap_std: f32,
    tmap_min: f32,
    tmap_max: f32,
    tmap_avgs: i32,
    nbrs: i32,
    orig_name: Option<String>,
    label: Option<larmorx_freesurfer_io::label::Label>,
    brain: Option<Mri>,
    target_intensity: f64,
    l_norm: f32,
    l_max_spring: f32,
    /// The options given that change nothing (FS-2061).
    idle: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            use_thickness: 0,
            nsurfaces: 1,
            thickness_name: "thickness".into(),
            pial_name: "pial".into(),
            tmap_fname: None,
            tmap_write_fname: None,
            tmap_std: 0.0,
            tmap_min: 0.25,
            tmap_max: 0.75,
            tmap_avgs: 0,
            nbrs: 2,
            orig_name: None,
            label: None,
            brain: None,
            target_intensity: 0.0,
            l_norm: 0.0,
            l_max_spring: 0.0,
            idle: Vec::new(),
        }
    }
}

/// `sscanf(text, "%f", &x)`: `x` as it was when the text gives no number.
fn scan(g: &mut Globals, text: &str, x: &mut f32) {
    let mut b = Bytes::new(text.as_bytes());
    let mut s = Scanf::new(&mut b);
    if let Some(v) = s.f(&mut g.errno, true) {
        *x = v;
    }
}

/// The value after an option, or FS-2062.
fn value<'s>(g: &mut Globals, r: &mut Run, rest: &'s [String], k: usize) -> Result<&'s str, Fatal> {
    match rest.get(k) {
        Some(v) => Ok(v),
        None => Err(missing_value(
            g,
            r,
            &FS_2062,
            NAME,
            &rest[0],
            if k == 1 { "a value" } else { "more values" },
        )),
    }
}

/// `get_option(argc, argv)`: the values taken. `rest[0]` is the option.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    parms: &mut IntegrationParms,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    // the weights whose line goes to standard error: `sscanf`'s, then `atof`'s
    let three = |x: f32| f(f64::from(x), 3);
    let scanned: [(&str, &str); 3] = [
        ("convex", "l_convex"),
        ("norm", "l_norm"),
        ("max_spring", "l_max_spring"),
    ];
    let numbers: [(&str, &str, bool); 9] = [
        ("curv", "l_curv", false),
        ("location", "l_location", false),
        ("nspring", "l_nspring", false),
        ("angle", "l_angle", false),
        ("pangle", "l_angle", true),
        ("spring_norm", "l_spring_norm", false),
        ("nltspring", "l_nltspring", true),
        ("tspring", "l_tspring", false),
        ("surf_repulse", "l_surf_repulse", true),
    ];
    let is = |g: &mut Globals, name: &str| stricmp(g, option, name) == 0;
    if is(g, "thickness") {
        o.use_thickness = 1;
        let _ = writeln!(r.out, "using distance as a % of thickness");
        return Ok(0);
    }
    if is(g, "label") {
        let name = value(g, r, rest, 1)?.to_owned();
        let env = r.env;
        let read = label_read(g, env, r.out, r.err, r.dir, None, &name)?;
        if read.is_none() {
            return Err(Fatal::Exit(1));
        }
        o.label = read;
        let _ = writeln!(r.out, "Ripping vertices outside of label {name}");
        return Ok(1);
    }
    for (name, shown) in scanned {
        if is(g, name) {
            let text = value(g, r, rest, 1)?;
            let x = match name {
                "convex" => &mut parms.l_convex,
                "norm" => &mut o.l_norm,
                _ => &mut o.l_max_spring,
            };
            scan(g, text, x);
            let _ = writeln!(r.err, "using {shown} = {}", three(*x));
            return Ok(1);
        }
    }
    if is(g, "nbrs") {
        o.nbrs = atoi(value(g, r, rest, 1)?.as_bytes());
        let _ = writeln!(r.err, "using neighborhood size = {}", o.nbrs);
        return Ok(1);
    }
    if is(g, "thickness_name") {
        let name = rest.get(1);
        let _ = writeln!(r.out, "using thickness file {}", shown(name));
        o.thickness_name = name.cloned().unwrap_or_default();
        return Ok(1);
    }
    if is(g, "navgs") {
        parms.n_averages = double_to_int_x86(atof(value(g, r, rest, 1)?.as_bytes()));
        parms.min_averages = atoi(value(g, r, rest, 2)?.as_bytes());
        let _ = writeln!(
            r.out,
            "using n_averages {} --> {}",
            parms.n_averages, parms.min_averages
        );
        return Ok(2);
    }
    if is(g, "intensity") {
        o.target_intensity = atof(value(g, r, rest, 1)?.as_bytes());
        let name = value(g, r, rest, 2)?.to_owned();
        let env = r.env;
        o.brain = read_volume(g, r, env, &name)?;
        if o.brain.is_none() {
            // FS-2065
            g.notices.add(
                &FS_2065,
                "mris_expand -intensity: the message for a volume that cannot be read takes one argument too few: FreeSurfer prints what its memory holds",
            );
            let msg = format!("{NAME}: could not load target intensity volume {name}\n");
            log::error_exit(g, r.err, ERROR_NOFILE, &msg)?;
        }
        let _ = writeln!(
            r.out,
            "cropping target locations to at intensity {} in {name}",
            f(o.target_intensity, 0)
        );
        return Ok(2);
    }
    for (name, shown, idle) in numbers {
        if is(g, name) {
            let x = atof(value(g, r, rest, 1)?.as_bytes()) as f32;
            match name {
                "curv" => parms.l_curv = x,
                "location" => parms.l_location = x,
                "nspring" => parms.l_nspring = x,
                "angle" => parms.l_angle = x,
                "spring_norm" => parms.l_spring_norm = x,
                "nltspring" => parms.l_nltspring = x,
                "tspring" => parms.l_tspring = x,
                "surf_repulse" => parms.l_surf_repulse = x,
                _ => {}
            }
            if idle && !fzero(f64::from(x)) {
                o.idle.push(rest[0].clone());
            }
            let _ = writeln!(r.err, "{shown} = {}", three(x));
            return Ok(1);
        }
    }
    if is(g, "wd") {
        let name = rest.get(1);
        let _ = writeln!(r.err, "writing random tmap to {}", shown(name));
        o.tmap_write_fname = name.cloned();
        return Ok(1);
    }
    if is(g, "pial") {
        let name = rest.get(1);
        let _ = writeln!(r.out, "reading pial surface from {}", shown(name));
        o.pial_name = name.cloned().unwrap_or_default();
        return Ok(1);
    }
    if is(g, "tmap") {
        o.use_thickness = -1;
        let name = value(g, r, rest, 1)?;
        if stricmp(g, name, "random") == 0 {
            o.tmap_std = atof(value(g, r, rest, 2)?.as_bytes()) as f32;
            o.tmap_min = atof(value(g, r, rest, 3)?.as_bytes()) as f32;
            o.tmap_max = atof(value(g, r, rest, 4)?.as_bytes()) as f32;
            o.tmap_avgs = atoi(value(g, r, rest, 5)?.as_bytes());
            let two = |x: f32| f(f64::from(x), 2);
            let _ = writeln!(
                r.out,
                "creating random tmap in [{}, {}] with std {} and {} averages",
                two(o.tmap_min),
                two(o.tmap_max),
                two(o.tmap_std),
                o.tmap_avgs
            );
            return Ok(5);
        }
        let _ = writeln!(r.out, "reading thickness target percent map from {name}");
        o.tmap_fname = Some(name.to_owned());
        return Ok(1);
    }
    let first = option.bytes().next().unwrap_or(0).to_ascii_uppercase();
    match first {
        b'O' => {
            let name = rest.get(1);
            let _ = writeln!(
                r.out,
                "reading original metric properties from {}",
                shown(name)
            );
            o.orig_name = name.cloned();
        }
        b'?' | b'U' => return Err(usage_exit(r, 0)),
        b'V' => {
            g.gdiag_no = atoi(value(g, r, rest, 1)?.as_bytes());
            let _ = writeln!(r.out, "debugging vertex {}", g.gdiag_no);
        }
        b'R' => {
            parms.l_repulse = atof(value(g, r, rest, 1)?.as_bytes()) as f32;
            if !fzero(f64::from(parms.l_repulse)) {
                o.idle.push(rest[0].clone());
            }
            let _ = writeln!(r.err, "l_repulse = {}", three(parms.l_repulse));
        }
        b'S' => {
            parms.l_spring = atof(value(g, r, rest, 1)?.as_bytes()) as f32;
            let _ = writeln!(
                r.out,
                "setting spring term to {}",
                f(f64::from(parms.l_spring), 2)
            );
        }
        b'T' => {
            parms.dt = atof(value(g, r, rest, 1)?.as_bytes());
            let _ = writeln!(r.out, "setting dt = {}", f(parms.dt, 2));
        }
        b'W' => {
            parms.write_iterations = atoi(value(g, r, rest, 1)?.as_bytes());
            let _ = writeln!(
                r.out,
                "writing snapshots of expansion every {} iterations",
                parms.write_iterations
            );
            g.gdiag |= DIAG_WRITE;
        }
        b'A' => {
            parms.smooth_averages = atoi(value(g, r, rest, 1)?.as_bytes());
            let _ = writeln!(
                r.out,
                "smoothing surface with {} iterations after expansion",
                parms.smooth_averages
            );
        }
        b'N' => {
            o.nsurfaces = atoi(value(g, r, rest, 1)?.as_bytes());
            let _ = writeln!(r.out, "writing {} surfaces during expansion", o.nsurfaces);
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            return Err(Fatal::Exit(1));
        }
    }
    Ok(1)
}

/// `%s` of an argument that may be missing.
fn shown(s: Option<&String>) -> &str {
    s.map_or("(null)", String::as_str)
}

fn usage_exit(r: &mut Run, code: i32) -> Fatal {
    let _ = r.out.write_all(USAGE.as_bytes());
    Fatal::Exit(code)
}

/// `MRIread(name)`.
fn read_volume(
    g: &mut Globals,
    r: &mut Run,
    env: &larmorx_freesurfer_core::run::Environment,
    name: &str,
) -> Result<Option<Mri>, Fatal> {
    mri_read(
        g,
        r.out,
        r.err,
        env,
        r.dir,
        name,
        MRI_VOLUME_TYPE_UNKNOWN,
        true,
        -1,
        -1,
    )
}

/// An error that ends the program (`ErrorExit(ERROR_NOFILE, ...)`).
fn no_file(g: &mut Globals, r: &mut Run, message: &str) -> Fatal {
    match log::error_exit(g, r.err, ERROR_NOFILE, message) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// `mris_expand.cpp`'s `main` after its declarations.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut parms = IntegrationParms {
        l_spring: 0.05,
        l_location: 1.0,
        n_averages: 16,
        integration_type: INTEGRATE_MOMENTUM,
        l_repulse: 0.025,
        dt: 0.25,
        ..Default::default()
    };
    let mut o = Options::default();
    let argv = program::start(g, r, NAME, args)?;
    let mut rest = &argv[..];
    let start = Timer::new();
    while rest.first().is_some_and(|a| a.starts_with('-')) {
        let taken = get_option(g, r, &mut o, &mut parms, rest)?;
        rest = rest.get(taken + 1..).unwrap_or(&[]);
    }
    let [in_fname, mm, out_fname] = rest else {
        return Err(usage_exit(r, 1));
    };
    let mm_out = atof(mm.as_bytes()) as f32;
    let fname = file_name_only(out_fname);
    parms.base_name = fname
        .split_once('.')
        .map_or_else(|| "expanded".to_owned(), |(_, b)| b.to_owned());
    if g.gdiag & DIAG_WRITE != 0 {
        let log_fname = format!("{fname}.log");
        open_log(g, r, &mut parms, &log_fname)?;
        let _ = writeln!(r.out, "writing log results to {log_fname}");
    }
    for name in &o.idle {
        g.notices.add(
            &FS_2061,
            format!("mris_expand {name}: a weight that FreeSurfer's expansion never uses"),
        );
    }
    let percent = f(100.0 * f64::from(mm_out), 1);
    let _ = if o.use_thickness > 0 {
        writeln!(
            r.out,
            "expanding surface {in_fname} by {percent}% of thickness and writing it to {out_fname}"
        )
    } else if o.use_thickness < 0 {
        let map = if fzero(f64::from(o.tmap_std)) {
            o.tmap_fname.as_deref().unwrap_or("(null)")
        } else {
            "random"
        };
        writeln!(
            r.out,
            "expanding surface {in_fname} by percentages in {map} and writing it to {out_fname}"
        )
    } else {
        writeln!(
            r.out,
            "expanding surface {in_fname} by {} mm and writing it to {out_fname}",
            f(f64::from(mm_out), 1)
        )
    };
    let dir = r.dir;
    let mut sg = SurfGlobals::default();
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut r.io(), dir, in_fname, true)? else {
        return Err(no_file(
            g,
            r,
            &format!("{NAME}: MRISread({in_fname}) failed"),
        ));
    };
    let outside = o.label.as_ref().map(|label| {
        label_rip(&mut mris, label, 1);
        (0..usize::try_from(mris.nvertices).unwrap_or(0))
            .map(|v| mris.vertex(v).ripflag != 0)
            .collect::<Vec<bool>>()
    });
    if o.nbrs > 1 {
        set_neighborhood_size_and_dist(g, &mut sg, &mut r.io(), &mut mris, o.nbrs)?;
    }
    if o.use_thickness != 0 {
        read_thickness(g, &mut sg, r, &mut mris, &o)?;
    }
    compute_metric_properties(g, &mut sg, &mut r.io(), &mut mris)?;
    if let Some(name) = &o.orig_name {
        read_original_properties(g, &mut sg, &mut r.io(), dir, &mut mris, Some(name))?;
    } else {
        store_metric_properties(&mut mris);
    }
    if let Some(brain) = &o.brain
        && fzero(f64::from(mris.vg.xsize))
    {
        mri_copy_vol_geom_from_mri(brain, &mut mris.vg);
    }
    let shares = shares(g, r, &mut mris, &o, mm_out)?;
    if o.nsurfaces < 1 {
        g.notices.add(
            &FS_2063,
            format!(
                "mris_expand -N {}: no surface is expanded nor written",
                o.nsurfaces
            ),
        );
        if g.notices.fix() {
            let _ = writeln!(r.err, "{NAME}: -N {}: no surface to write", o.nsurfaces);
            return Err(Fatal::Exit(1));
        }
    }
    if parms.n_averages < 0 || parms.min_averages < 0 {
        g.notices.add(
            &FS_2060,
            format!(
                "mris_expand -navgs {} {}: a count of averages below 0: FreeSurfer's spring weight is then not a number",
                parms.n_averages, parms.min_averages
            ),
        );
        if g.notices.fix() {
            let _ = writeln!(
                r.err,
                "{NAME}: -navgs {} {}: a count of averages below 0",
                parms.n_averages, parms.min_averages
            );
            return Err(Fatal::Exit(1));
        }
    }
    let growth = Growth {
        use_thick: o.use_thickness,
        nsurfaces: o.nsurfaces,
        shares: shares.as_ref(),
        brain: o.brain.as_ref(),
        target_intensity: o.target_intensity,
        l_norm: o.l_norm,
        l_max_spring: o.l_max_spring,
        outside: outside.as_deref(),
    };
    grow_surface(
        g,
        &mut sg,
        &mut r.io(),
        dir,
        &mut mris,
        mm_out,
        &mut parms,
        &growth,
    )?;
    let mut written = NO_ERROR;
    if o.nsurfaces == 1 {
        let _ = writeln!(r.out, "writing expanded surface to {out_fname}...");
        written = readwrite::write(g, &mut r.io(), dir, &mut mris, out_fname)?;
    }
    let msec = start.milliseconds();
    let seconds = nint(g, f64::from(msec as f32 / 1000.0));
    let _ = writeln!(
        r.out,
        "surface expansion took {} minutes and {} seconds.",
        seconds / 60,
        seconds % 60
    );
    // (the process ends here: the surface's records are left to it)
    larmorx_freesurfer_core::leave::leave(mris);
    if written != NO_ERROR {
        g.notices.add(
            &FS_2064,
            format!("mris_expand: {out_fname} was not written: FreeSurfer ends with status 0"),
        );
        if g.notices.fix() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

/// The log file of `-W` (`INTEGRATION_PARMS_openFp`).
fn open_log(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut IntegrationParms,
    name: &str,
) -> Result<(), Fatal> {
    let path = larmorx_freesurfer_core::utils::resolve(r.dir, name);
    match std::fs::File::create(path) {
        Ok(file) => {
            parms.fp = Some(file);
            Ok(())
        }
        Err(e) => {
            if let Some(n) = log::errno_of(&e) {
                g.errno = n;
            }
            let _ = writeln!(
                r.err,
                "{}/utils/mrisurf_metricProperties.cpp:8934 Error opening parms.fp using filename {name} mode w",
                larmorx_freesurfer_core::diag::BUILD_ROOT
            );
            Err(Fatal::Exit(1))
        }
    }
}

/// The thickness, the pial positions and the sphere of a surface expanded by a share of its
/// thickness; the vertices without thickness left out.
fn read_thickness(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let _ = writeln!(r.out, "reading thickness {}...", o.thickness_name);
    // (FreeSurfer writes its output out while it finds the kind of this file: what a later crash keeps)
    let _ = r.out.flush();
    let name = &o.thickness_name;
    if read_curvature_file(g, sg, &mut r.io(), dir, mris, name, None, None)? != NO_ERROR {
        return Err(no_file(
            g,
            r,
            &format!("{NAME}: could not load thickness file"),
        ));
    }
    save_vertex_positions(g, &mut r.io(), mris, WHITE_VERTICES)?;
    if read_vertex_positions(g, sg, &mut r.io(), dir, mris, &o.pial_name)? != NO_ERROR {
        return Err(no_file(
            g,
            r,
            &format!("{NAME}: could not read pial vertex positions\n"),
        ));
    }
    if read_canonical_coordinates(g, sg, &mut r.io(), dir, mris, "sphere")? != NO_ERROR {
        return Err(no_file(g, r, ""));
    }
    save_vertex_positions(g, &mut r.io(), mris, PIAL_VERTICES)?;
    restore_vertex_positions(g, &mut r.io(), mris, WHITE_VERTICES)?;
    rip_zero_thickness_regions(mris);
    Ok(())
}

/// A generator for [`rf_spec_init`], which only seeds it.
struct Seeded(std::rc::Rc<std::cell::RefCell<Ranlux>>);

impl RfGenerator for Seeded {
    fn set(&mut self, seed: u64) {
        self.0.borrow_mut().reseed(seed);
    }
}

/// Each vertex's share of the thickness: `-tmap`'s map, or a random one (Gaussian about `mean`,
/// smoothed over the neighbours, kept inside its bounds, 0 where a vertex is left out).
fn shares(
    g: &mut Globals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
    mean: f32,
) -> Result<Option<Mri>, Fatal> {
    if let Some(name) = &o.tmap_fname {
        let env = r.env;
        let Some(map) = read_volume(g, r, env, name)? else {
            return Err(no_file(
                g,
                r,
                &format!("{NAME}: could not read tmap vertex percentages from {name}\n"),
            ));
        };
        if map.vg.width != mris.nvertices {
            return Err(no_file(
                g,
                r,
                &format!(
                    "{NAME}: tmap width {} != mris->nvertices {} in {name}\n",
                    map.vg.width, mris.nvertices
                ),
            ));
        }
        return Ok(Some(map));
    }
    if fzero(f64::from(o.tmap_std)) {
        return Ok(None);
    }
    let rng = std::rc::Rc::new(std::cell::RefCell::new(Ranlux::new(0, g.mode())));
    let held = std::rc::Rc::clone(&rng);
    rf_spec_init(g, 0, move || Box::new(Seeded(held)));
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let _ = writeln!(r.out, "creating random tmap distances");
    for vno in 0..n {
        let draw = rng.borrow_mut().gaussian(f64::from(o.tmap_std));
        let Ok(x) = draw else {
            return Err(Fatal::Exit(1));
        };
        mris.vertex_mut(vno).val = (x + f64::from(mean)) as f32;
    }
    g.notices.extend(rng.borrow_mut().take_notices());
    average_vals(mris, o.tmap_avgs);
    let mut map = mri_alloc_sequence(g, r.out, r.err, mris.nvertices, 1, 1, MRI_FLOAT, 1)?;
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        // `MIN(MAX(dist, tmap_min), tmap_max)`
        let mut d = if v.val > o.tmap_min {
            v.val
        } else {
            o.tmap_min
        };
        d = if d < o.tmap_max { d } else { o.tmap_max };
        if v.ripflag != 0 {
            d = 0.0;
        }
        if vno as i32 == g.gdiag_no {
            let _ = writeln!(
                r.out,
                "vno {vno}: val {}, ripflag {}",
                fmt_f(f64::from(d), 0, 6),
                v.ripflag
            );
        }
        v.val = d;
        mri_set_vox_val(g, r.err, &mut map, vno as i32, 0, 0, 0, d, 0)?;
    }
    if let Some(name) = &o.tmap_write_fname {
        let _ = writeln!(r.out, "writing random tmap to {name}");
        let dir = r.dir;
        write_values(g, &mut r.io(), dir, mris, name)?;
    }
    Ok(Some(map))
}
