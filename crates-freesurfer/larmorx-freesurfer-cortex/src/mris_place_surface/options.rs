// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s options (`mris_place_surface.cpp` 187-321 and 925-1737): the program's
//! variables ([`Options`]), `parse_commandline` ([`parse_commandline`]) and `check_options`
//! ([`check_options`]). The parser reads some files as it meets their options (the statistics, the
//! labels, the masks) and runs `--thickness`, `--curv-map` and `--area-map` to the program's end.
//!
//! Defects: FS-1553 (an option without its values), FS-1554 (a number used unset), FS-1555 (the
//! white surface's lowest border intensity), FS-1556 (`--outvol` without `--wm`), FS-1560 (long
//! paths from `--s`), FS-2258 (`--s` in place of the files given).

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1553, FS_1554, FS_1555, FS_1556, FS_2258};
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi, fmt_f};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::romp::run_threads;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_deform::border::CbvOptions;
use larmorx_freesurfer_deform::parms::{INTEGRATE_MOMENTUM, IntegrationParms, NO_PROJECTION};
use larmorx_freesurfer_deform::tps::SurfacePointSet;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::ripmidline::{GRAY_CSF, GRAY_WHITE};

use super::main::{HELP_XML, NAME, Run, buffer_name};
use super::modes;
use super::rip::RipManager;
use super::stats;
use crate::autodet::AutoDetGwStats;

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `CONTRAST_T1`, `CONTRAST_T2`, `CONTRAST_FLAIR` (`include/mrisurf.h`).
pub const CONTRAST_T1: i32 = 0;
pub const CONTRAST_T2: i32 = 1;
pub const CONTRAST_FLAIR: i32 = 2;

/// `INTEGRATION_PARMS`, with the fields only the placement uses.
#[derive(Debug, Default)]
pub struct PlaceParms {
    pub p: IntegrationParms,
    pub l_hinge: f32,
    pub l_spring_nzr: f32,
    pub l_spring_nzr_len: f32,
    pub check_tol: i32,
}

/// The program's variables and what its options set.
#[derive(Debug)]
pub struct Options {
    pub debug: bool,
    pub checkoptsonly: bool,
    pub parms: PlaceParms,
    pub max_pial_averages: i32,
    pub min_pial_averages: i32,
    pub max_white_averages: i32,
    pub min_white_averages: i32,
    pub pial_sigma: f32,
    pub white_sigma: f32,
    pub max_cbv_dist: f32,
    pub vavgs: i32,
    pub nbrs: i32,
    pub nsmoothsurf: i32,
    pub insurfpath: Option<String>,
    pub blendsurfpath: Option<String>,
    pub blendweight: f64,
    pub outsurfpath: Option<String>,
    pub involpath: Option<String>,
    pub segvolpath: Option<String>,
    pub wmvolpath: Option<String>,
    pub aparcpath: Option<String>,
    pub repulsesurfpath: Option<String>,
    pub whitesurfpath: Option<String>,
    pub subject: Option<String>,
    pub insurfname: Option<String>,
    pub outsurfname: Option<String>,
    pub hemi: Option<String>,
    pub involname: String,
    pub segvolname: String,
    /// -1, [`GRAY_WHITE`] or [`GRAY_CSF`].
    pub surftype: i32,
    pub use_aparc: bool,
    pub adgwsinfile: Option<String>,
    pub adgwsoutfile: Option<String>,
    pub ripflagout: Option<String>,
    pub rip: RipManager,
    pub pinlabel: Option<Label>,
    pub do_intensity_proc: bool,
    pub shrink_thresh: f64,
    pub mm_contrast_type: i32,
    pub mmvolpath: Option<String>,
    /// `mmvols`: `--mm-refine`'s volumes by contrast.
    pub mmvols: std::collections::BTreeMap<i32, Option<Mri>>,
    pub t2_min_inside: f32,
    pub t2_max_inside: f32,
    pub t2_min_outside: f64,
    pub t2_max_outside: f64,
    pub n_averages: i32,
    pub nsubiters: i32,
    pub use_mm_refine: bool,
    pub mm_refine_min_pgrey: f32,
    pub use_mm_refine_weights: bool,
    pub adgws: AutoDetGwStats,
    /// The limits given by options, in their order (FS-2255).
    pub limits_given: Vec<(String, f64)>,
    pub coversegpath: Option<String>,
    pub mri_cover_seg: Option<Mri>,
    pub local_max_file: Option<String>,
    pub target_surface_file: Option<String>,
    pub smooth_after_rip: bool,
    pub cbv_zero: bool,
    /// `TargetPointSet`, once `--tps` has read it, and its five files.
    pub tps: Option<SurfacePointSet>,
    pub tps_debug: bool,
    pub tps_targets: Option<String>,
    pub tps_vertices: Option<String>,
    pub tps_mask: Option<String>,
    pub tps_vector: Option<String>,
    pub tps_patch: Option<String>,
    pub outvolpath: Option<String>,
    pub restore255: bool,
    pub outvolonly: bool,
    pub fill_lat_vents: bool,
    pub dil_lat_vents_mm: f64,
    pub dil_lat_vents_topo: i32,
    pub dil_lat_vents_nnbrs: i32,
    pub stopmask: Option<Mri>,
    pub l_intensity_set: bool,
    pub l_location_set: bool,
    pub l_repulse_set: bool,
    /// `--surf-repulse` given (FS-1866).
    pub l_surf_repulse_set: bool,
    pub l_nspring_set: bool,
    pub l_curv_set: bool,
    /// `LOCATION_MOVE_LEN`.
    pub location_move_len: f64,
    pub cbvo: CbvOptions,
    /// `--white_border_low` and `--white_border_low_factor` as given (FS-1555).
    pub white_border_low_given: Option<f64>,
    pub white_border_low_factor_given: Option<f64>,
}

impl Options {
    /// The variables at the start of `main`.
    pub fn new() -> Self {
        let p = IntegrationParms {
            projection: NO_PROJECTION,
            tol: 1e-4,
            dt: 0.5,
            base_dt: 0.5,
            l_curv: 1.0,
            l_intensity: 0.2,
            l_tspring: 1.0,
            l_nspring: 0.5,
            integration_type: INTEGRATE_MOMENTUM,
            dt_increase: 1.0,
            dt_decrease: 0.5,
            error_ratio: 50.0,
            niterations: 100,
            ..Default::default()
        };
        Options {
            debug: false,
            checkoptsonly: false,
            parms: PlaceParms {
                p,
                ..Default::default()
            },
            max_pial_averages: 16,
            min_pial_averages: 2,
            max_white_averages: 4,
            min_white_averages: 0,
            pial_sigma: 2.0,
            white_sigma: 2.0,
            max_cbv_dist: 5.0,
            vavgs: 5,
            nbrs: 2,
            nsmoothsurf: 0,
            insurfpath: None,
            blendsurfpath: None,
            blendweight: 0.0,
            outsurfpath: None,
            involpath: None,
            segvolpath: None,
            wmvolpath: None,
            aparcpath: None,
            repulsesurfpath: None,
            whitesurfpath: None,
            subject: None,
            insurfname: None,
            outsurfname: None,
            hemi: None,
            involname: "brain.finalsurfs.mgz".to_owned(),
            segvolname: "aseg.presurf.mgz".to_owned(),
            surftype: -1,
            use_aparc: false,
            adgwsinfile: None,
            adgwsoutfile: None,
            ripflagout: None,
            rip: RipManager::default(),
            pinlabel: None,
            do_intensity_proc: false,
            shrink_thresh: -1.0,
            mm_contrast_type: -1,
            mmvolpath: None,
            mmvols: std::collections::BTreeMap::new(),
            t2_min_inside: 0.0,
            t2_max_inside: 0.0,
            t2_min_outside: 0.0,
            t2_max_outside: 0.0,
            n_averages: 0,
            nsubiters: 1,
            use_mm_refine: false,
            mm_refine_min_pgrey: 20.0,
            use_mm_refine_weights: false,
            adgws: AutoDetGwStats::default(),
            limits_given: Vec::new(),
            coversegpath: None,
            mri_cover_seg: None,
            local_max_file: None,
            target_surface_file: None,
            smooth_after_rip: false,
            cbv_zero: false,
            tps: None,
            tps_debug: false,
            tps_targets: None,
            tps_vertices: None,
            tps_mask: None,
            tps_vector: None,
            tps_patch: None,
            outvolpath: None,
            restore255: false,
            outvolonly: false,
            fill_lat_vents: false,
            dil_lat_vents_mm: 0.0,
            dil_lat_vents_topo: 1,
            dil_lat_vents_nnbrs: 1,
            stopmask: None,
            l_intensity_set: false,
            l_location_set: false,
            l_repulse_set: false,
            l_surf_repulse_set: false,
            l_nspring_set: false,
            l_curv_set: false,
            location_move_len: 0.25,
            cbvo: CbvOptions::default(),
            white_border_low_given: None,
            white_border_low_factor_given: None,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

macro_rules! scan_as {
    ($name:ident, $kind:ident, $t:ty) => {
        /// `sscanf(s, "%d"`, `"%f"` or `"%lf"`: the number, or `None` when it assigns none.
        pub fn $name(g: &mut Globals, s: &str) -> Option<$t> {
            let mut b = Bytes::new(s.as_bytes());
            let mut sc = Scanf::new(&mut b);
            let v = sc.$kind(&mut g.errno, true);
            if sc.finish(&mut g.errno) == 1 {
                v
            } else {
                None
            }
        }
    };
}
scan_as!(scan_d, d, i32);
scan_as!(scan_f, f, f32);
scan_as!(scan_lf, lf, f64);

/// `print_usage(); exit(1)`: the help (`outputHelpXml`) on standard output.
pub fn usage_exit(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// FS-1553: an option FreeSurfer does not check, given last.
fn missing(g: &mut Globals, r: &mut Run, option: &str) -> Fatal {
    g.notices.add(
        &FS_1553,
        format!("{NAME}: {option} given without its value: FreeSurfer reads a missing argument and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        r.lost = true;
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "ERROR: {option} flag needs a value");
    Fatal::Exit(1)
}

/// The weight an option sets (`atof` into a `float`), with its line.
fn weight(r: &mut Run, name: &str, s: &str) -> f32 {
    let w = atof(s.as_bytes()) as f32;
    say_weight(r, name, w);
    w
}

fn say_weight(r: &mut Run, name: &str, w: f32) {
    let _ = writeln!(r.out, "{name} = {}", fmt_f(f64::from(w), 2, 3));
}

/// A volume an option reads where it stands (`MRIread`).
fn read_volume(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    let env = r.env.clone();
    mri_read_volume(g, r.out, r.err, &env, r.dir, name)
}

/// `parse_commandline(argc, argv)` on the arguments after the program's name. An option's value
/// that does not read as the number wanted leaves the variable as it was.
pub fn parse_commandline(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &mut Options,
    args: &[String],
) -> Result<(), Fatal> {
    if args.is_empty() {
        return Err(usage_exit(g, r));
    }
    let mut i = 0;
    while i < args.len() {
        let option = args[i].as_str();
        let rest = &args[i + 1..];
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - i);
        }
        let mut used = 0usize;
        // `if(nargc < n) CMDargNErr(option, n)`
        macro_rules! need {
            ($n:expr) => {{
                if rest.len() < $n {
                    return Err(cmd_arg_n_err(r.err, option, $n as i32));
                }
                used = $n;
            }};
        }
        // `sscanf(pargv[k], ..., &x)`
        macro_rules! scan {
            ($f:ident, $k:expr, $to:expr) => {
                if let Some(v) = $f(g, &rest[$k]) {
                    $to = v;
                }
            };
        }
        let set = |to: &mut Option<String>| *to = Some(rest[0].clone());
        let low = option.to_ascii_lowercase();
        // (`strcasecmp`, `stricmp`: any case; `strcmp`: as written)
        match low.as_str() {
            "--help" => return Err(usage_exit(g, r)),
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--checkopts" => o.checkoptsonly = true,
            "--nocheckopts" => o.checkoptsonly = false,
            "--seg" => {
                need!(1);
                set(&mut o.segvolpath);
            }
            "--no-seg" => o.segvolpath = None,
            "--wm" => {
                need!(1);
                set(&mut o.wmvolpath);
                o.do_intensity_proc = true;
            }
            "--invol" => {
                need!(1);
                set(&mut o.involpath);
            }
            "--stopmask" => {
                need!(1);
                o.stopmask = read_volume(g, r, &rest[0])?;
                if o.stopmask.is_none() {
                    return Err(Fatal::Exit(1));
                }
            }
            "--mmvol" => {
                need!(2);
                set(&mut o.mmvolpath);
                match rest[1].to_ascii_lowercase().as_str() {
                    "t2" => {
                        o.mm_contrast_type = CONTRAST_T2;
                        (o.t2_min_inside, o.t2_max_inside) = (110.0, 300.0);
                        (o.t2_min_outside, o.t2_max_outside) = (130.0, 300.0);
                    }
                    "flair" => {
                        o.mm_contrast_type = CONTRAST_FLAIR;
                        (o.t2_min_inside, o.t2_max_inside) = (50.0, 200.0);
                        (o.t2_min_outside, o.t2_max_outside) = (10.0, 50.0);
                    }
                    _ => {
                        let _ = r
                            .out
                            .write_all(b"ERROR: mmvol must be either t2 or flair weighted\n");
                        return Err(Fatal::Exit(1));
                    }
                }
                o.surftype = GRAY_CSF;
            }
            "--cover-seg" | "--cover_seg" => {
                need!(1);
                set(&mut o.coversegpath);
            }
            "--mm-min-p-grey" => {
                let a = rest.first().ok_or_else(|| missing(g, r, option))?;
                o.mm_refine_min_pgrey = atof(a.as_bytes()) as f32;
                used = 1;
            }
            "--mm-weights" => o.use_mm_refine_weights = true,
            "--mm-refine" => {
                o.use_mm_refine = true;
                let a = rest.first().ok_or_else(|| missing(g, r, option))?;
                let n = atoi(a.as_bytes());
                for k in 0..usize::try_from(n).unwrap_or(0) {
                    let (Some(kind), Some(name)) = (rest.get(k * 2 + 1), rest.get(k * 2 + 2))
                    else {
                        return Err(missing(g, r, option));
                    };
                    let (c, label) = match kind.to_ascii_lowercase().as_str() {
                        "t2" => (CONTRAST_T2, "T2"),
                        "flair" => (CONTRAST_FLAIR, "FLAIR"),
                        "t1" => (CONTRAST_T1, "T1"),
                        _ => {
                            let _ = r
                                .out
                                .write_all(b"ERROR: mmvol must be either t2 or flair weighted\n");
                            return Err(Fatal::Exit(1));
                        }
                    };
                    let _ = writeln!(r.out, "{c} {label} {name}");
                    let _ = r.out.flush();
                    let m = read_volume(g, r, name)?;
                    o.mmvols.insert(c, m);
                }
                o.surftype = GRAY_CSF;
                used = usize::try_from(i64::from(n) * 2 + 1).unwrap_or(0);
            }
            "--rip-surf" => {
                need!(1);
                set(&mut o.rip.surf_file);
            }
            "--rip-label" => {
                need!(1);
                set(&mut o.rip.label_file);
                o.rip.midline = false;
            }
            "--rip-overlay" => {
                need!(1);
                set(&mut o.rip.overlay_file);
            }
            "--max-cbv-dist" => {
                need!(1);
                scan!(scan_f, 0, o.max_cbv_dist);
            }
            "--adgws" | "--adgws-in" => {
                need!(1);
                set(&mut o.adgwsinfile);
                if stats::read(g, r, &mut o.adgws, &rest[0]) != 0 {
                    let _ = writeln!(r.out, "ERROR: reading {}", rest[0]);
                    return Err(Fatal::Exit(1));
                }
            }
            "--adgws-out" => {
                need!(1);
                set(&mut o.adgwsoutfile);
            }
            "--intensity" => {
                need!(1);
                o.parms.p.l_intensity = weight(r, "l_intensity", &rest[0]);
                o.l_intensity_set = true;
            }
            "--hinge" => {
                need!(1);
                o.parms.l_hinge = weight(r, "l_hinge", &rest[0]);
            }
            "--spring_nzr" => {
                need!(1);
                o.parms.l_spring_nzr = weight(r, "l_spring_nzr", &rest[0]);
            }
            "--spring" => {
                need!(1);
                o.parms.p.l_spring = weight(r, "l_spring", &rest[0]);
            }
            "--tspring" => {
                need!(1);
                o.parms.p.l_tspring = weight(r, "l_tspring", &rest[0]);
            }
            "--nspring" => {
                need!(1);
                o.parms.p.l_nspring = weight(r, "l_nspring", &rest[0]);
                o.l_nspring_set = true;
            }
            "--curv" => {
                need!(1);
                o.parms.p.l_curv = weight(r, "l_curv", &rest[0]);
                o.l_curv_set = true;
            }
            "--surf-repulse" => {
                need!(1);
                scan!(scan_f, 0, o.parms.p.l_surf_repulse);
                say_weight(r, "l_surf_repulse", o.parms.p.l_surf_repulse);
                o.l_surf_repulse_set = true;
            }
            "--repulse" => {
                need!(1);
                scan!(scan_f, 0, o.parms.p.l_repulse);
                say_weight(r, "l_repulse", o.parms.p.l_repulse);
                o.l_repulse_set = true;
            }
            "--location" => {
                need!(1);
                scan!(scan_f, 0, o.parms.p.l_location);
                say_weight(r, "l_location", o.parms.p.l_location);
                o.l_location_set = true;
            }
            "--tps" => {
                if rest.len() < 8 {
                    let _ = r.out.write_all(b"--tps weight pointset nhops fill01 angleprune01 AngleDegThresh distprune01 DistMmThresh\n  also --tps-debug --tps-targetpoinset --tps-vertexpointset --tps-mask --tps-vector --tps-patch\n");
                }
                if rest.len() < 8 {
                    return Err(cmd_arg_n_err(r.err, option, 8));
                }
                scan!(scan_f, 0, o.parms.p.l_targetpointset);
                let _ = writeln!(r.out, "loading point set {}", rest[1]);
                if fio_file_exists_readable(g, r.dir, &rest[1]) == 0 {
                    let _ = writeln!(
                        r.out,
                        "ERROR: {} does not exist or is not readable",
                        rest[1]
                    );
                    return Err(Fatal::Exit(1));
                }
                let env = r.env.clone();
                let mut io = Io {
                    out: &mut *r.out,
                    err: &mut *r.err,
                    env: &env,
                };
                let (mut t, npoints) = SurfacePointSet::read(g, &mut io, r.dir, &rest[1])?;
                scan!(scan_d, 2, t.nhops);
                scan!(scan_d, 3, t.fill_holes);
                scan!(scan_d, 4, t.prune_by_angle);
                scan!(scan_lf, 5, t.angle_deg_thresh);
                scan!(scan_d, 6, t.prune_by_dist);
                scan!(scan_lf, 7, t.dist_mm_thresh);
                let _ = writeln!(
                    r.out,
                    "TargetPointSet w={}, npoints={npoints}, nhops={}, fill={} angle={} angleth={} dist={} distth={}",
                    cfmt::g(f64::from(o.parms.p.l_targetpointset), 6),
                    t.nhops,
                    t.fill_holes,
                    t.prune_by_angle,
                    fmt_f(t.angle_deg_thresh, 0, 6),
                    t.prune_by_dist,
                    fmt_f(t.dist_mm_thresh, 0, 6)
                );
                o.tps = Some(t);
                used = 8;
            }
            "--tps-debug" => {
                o.tps_debug = true;
                r.farewell = true;
            }
            "--tps-targetpointset"
            | "--tps-vertexpointset"
            | "--tps-mask"
            | "--tps-vector"
            | "--tps-patch" => {
                // (written only with --tps)
                need!(1);
                set(match low.as_str() {
                    "--tps-targetpointset" => &mut o.tps_targets,
                    "--tps-vertexpointset" => &mut o.tps_vertices,
                    "--tps-mask" => &mut o.tps_mask,
                    "--tps-vector" => &mut o.tps_vector,
                    _ => &mut o.tps_patch,
                });
            }
            "--location-mov-len" => {
                let a = rest.first().ok_or_else(|| missing(g, r, option))?;
                o.location_move_len = match scan_lf(g, a) {
                    Some(v) => v,
                    None => {
                        g.notices.add(
                            &FS_1554,
                            format!("{NAME}: --location-mov-len '{a}' is not a number: FreeSurfer uses what its stack held (0 in reproduce)"),
                        );
                        if !g.notices.reproduce() {
                            let _ = writeln!(
                                r.err,
                                "ERROR: --location-mov-len: the length {a} is not a number"
                            );
                            return Err(Fatal::Exit(1));
                        }
                        0.0
                    }
                };
                let _ = writeln!(
                    r.out,
                    "Setting LOCATION_MOVE_LEN to {}",
                    cfmt::g(o.location_move_len, 6)
                );
                used = 1;
            }
            "--n_averages" | "--subiters" | "--shrink" => {
                if rest.is_empty() {
                    return Err(missing(g, r, option));
                }
                match low.as_str() {
                    "--n_averages" => scan!(scan_d, 0, o.n_averages),
                    "--subiters" => scan!(scan_d, 0, o.nsubiters),
                    _ => scan!(scan_lf, 0, o.shrink_thresh),
                }
                used = 1;
            }
            "--segvolname" => {
                need!(1);
                o.segvolname = rest[0].clone();
            }
            "--involname" => {
                need!(1);
                o.involname = rest[0].clone();
            }
            "--thickness" => return Err(modes::thickness(g, sg, r, rest)?),
            "--curv-map" => return Err(modes::curv_map(g, sg, r, &mut o.nbrs, rest)?),
            "--area-map" => return Err(modes::area_map(g, sg, r, rest)?),
            "--fit" => return Err(modes::fit(g, sg, r, rest)?),
            "--threads" | "--nthreads" => {
                need!(1);
                // `omp_set_num_threads(n)` (libgomp: at least 1); a value that does not read
                // leaves 1
                let n = scan_d(g, &rest[0]).unwrap_or(1);
                g.threads = run_threads(usize::try_from(n.max(1)).unwrap_or(1));
            }
            // `omp_get_max_threads()`: the run's own count
            "--max-threads" => {}
            "--max-threads-1" | "--max-threads-minus-1" => {
                g.threads = g.threads.saturating_sub(1).max(1);
            }
            "--alt-border-low" => {
                need!(2);
                set(&mut o.cbvo.alt_border_low_label_file);
                scan!(scan_lf, 1, o.cbvo.alt_border_low_factor);
            }
            "--local-max" => {
                need!(1);
                set(&mut o.local_max_file);
            }
            "--target" => {
                need!(1);
                set(&mut o.target_surface_file);
            }
            _ => match option {
                "--white" => o.surftype = GRAY_WHITE,
                "--pial" => o.surftype = GRAY_CSF,
                "--use-aparc" => o.use_aparc = true,
                "--rip-wmsa" => o.rip.wmsa = true,
                "--no-rip-wmsa" => o.rip.wmsa = false,
                "--rip-freeze" => o.rip.freeze = true,
                "--no-rip-freeze" => o.rip.freeze = false,
                "--rip-lesion" => o.rip.lesion = true,
                "--no-rip-lesion" => o.rip.lesion = false,
                "--rip-bg" => o.rip.bg = true,
                "--rip-bg-lof" => o.rip.bg_lof = true,
                "--no-rip-bg-lof" => o.rip.bg_lof = false,
                "--rip-bg-no-annot" => o.rip.bg_require_annot = false,
                "--no-rip-bg" => o.rip.bg = false,
                "--rip-midline" => o.rip.midline = true,
                "--no-rip-midline" => o.rip.midline = false,
                "--no-rip" => {
                    o.rip.wmsa = false;
                    o.rip.freeze = false;
                    o.rip.lesion = false;
                    o.rip.bg = false;
                    o.rip.midline = false;
                }
                "--no-intensity-proc" => o.do_intensity_proc = false,
                "--first-peak-d1" => o.cbvo.find_first_peak_d1 = true,
                "--no-first-peak-d1" => o.cbvo.find_first_peak_d1 = false,
                "--first-peak-d2" => o.cbvo.find_first_peak_d2 = true,
                "--no-first-peak-d2" => o.cbvo.find_first_peak_d2 = false,
                "--neg-sign" => {
                    g.sample_volume_derivative_sign = -1.0;
                    let _ = r
                        .out
                        .write_all(b"Settting MRIsampleVolumeDerivativeSign to -1\n");
                }
                "--cbv-zero" => o.cbv_zero = true,
                "--no-cbv-zero" => o.cbv_zero = false,
                "--lh" => o.hemi = Some("lh".to_owned()),
                "--rh" => o.hemi = Some("rh".to_owned()),
                "--smooth-after-rip" => o.smooth_after_rip = true,
                "--restore-255" => o.restore255 = true,
                "--rip-projection" => {
                    need!(3);
                    scan!(scan_lf, 0, o.rip.dmin);
                    scan!(scan_lf, 1, o.rip.dmax);
                    scan!(scan_lf, 2, o.rip.dstep);
                }
                "--fill-lat-vents" => {
                    need!(3);
                    o.fill_lat_vents = true;
                    scan!(scan_lf, 0, o.dil_lat_vents_mm);
                    scan!(scan_d, 1, o.dil_lat_vents_topo);
                    scan!(scan_d, 2, o.dil_lat_vents_nnbrs);
                }
                "--pin-medial-wall" => {
                    need!(1);
                    let env = r.env.clone();
                    o.pinlabel = label_read(g, &env, r.out, r.err, r.dir, Some(b""), &rest[0])?;
                    if o.pinlabel.is_none() {
                        return Err(Fatal::Exit(1));
                    }
                }
                "--no-pin-medial-wall" => o.pinlabel = None,
                "--i" => {
                    need!(1);
                    set(&mut o.insurfpath);
                    o.parms.p.l_tspring = 0.3;
                    o.parms.p.l_nspring = 0.3;
                }
                "--outvol" | "--outvol-only" => {
                    need!(1);
                    set(&mut o.outvolpath);
                    if option == "--outvol-only" {
                        o.outvolonly = true;
                    }
                }
                "--blend-surf" => {
                    need!(2);
                    scan!(scan_lf, 0, o.blendweight);
                    o.blendsurfpath = Some(rest[1].clone());
                }
                "--o" => {
                    need!(1);
                    set(&mut o.outsurfpath);
                }
                "--repulse-surf" => {
                    need!(1);
                    set(&mut o.repulsesurfpath);
                }
                "--white-surf" => {
                    need!(1);
                    set(&mut o.whitesurfpath);
                }
                "--aparc" => {
                    need!(1);
                    set(&mut o.aparcpath);
                    set(&mut o.rip.aparc_path);
                    o.use_aparc = true;
                }
                "--white_border_hi"
                | "--white_border_low"
                | "--white_border_low_factor"
                | "--white_outside_low"
                | "--white_inside_hi"
                | "--white_outside_hi"
                | "--pial_border_hi"
                | "--pial_border_low"
                | "--pial_outside_low"
                | "--pial_inside_hi"
                | "--pial_outside_hi" => {
                    need!(1);
                    let v = atof(rest[0].as_bytes());
                    match option {
                        "--white_border_low_factor" => {
                            o.adgws.white_border_low_factor = v;
                            o.white_border_low_factor_given = Some(v);
                        }
                        _ => {
                            if option == "--white_border_low" {
                                o.white_border_low_given = Some(v);
                            }
                            if let Some(to) = limit(&mut o.adgws, option) {
                                *to = v;
                            }
                            o.limits_given.push((option.to_owned(), v));
                        }
                    }
                }
                "--nsmooth" => {
                    need!(1);
                    scan!(scan_d, 0, o.nsmoothsurf);
                }
                "--mm_min_inside" => {
                    need!(1);
                    scan!(scan_f, 0, o.t2_min_inside);
                }
                "--mm_max_inside" => {
                    need!(1);
                    scan!(scan_f, 0, o.t2_max_inside);
                }
                "--mm_min_outside" => {
                    need!(1);
                    scan!(scan_lf, 0, o.t2_min_outside);
                }
                "--mm_max_outside" => {
                    need!(1);
                    scan!(scan_lf, 0, o.t2_max_outside);
                }
                "--debug-vertex" => {
                    need!(1);
                    g.gdiag_no = atoi(rest[0].as_bytes());
                    let _ = writeln!(r.out, "Gdiag_no set to {}", g.gdiag_no);
                }
                "--ripflag-out" => {
                    need!(1);
                    set(&mut o.ripflagout);
                }
                "--sd" => {
                    need!(1);
                    let _ = writeln!(r.out, "using {} as SUBJECTS_DIR...", rest[0]);
                    r.env.set("SUBJECTS_DIR", &rest[0]);
                }
                "--s" => {
                    need!(4);
                    o.subject = Some(rest[0].clone());
                    o.hemi = Some(rest[1].clone());
                    o.insurfname = Some(rest[2].clone());
                    o.outsurfname = Some(rest[3].clone());
                    if rest[2] == "white.preaparc" || rest[2] == "white" {
                        o.use_aparc = true;
                    }
                }
                _ => {
                    let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                    if cmd_single_dash(option) {
                        let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                    }
                    return Err(Fatal::Exit(-1));
                }
            },
        }
        i += 1 + used;
    }
    Ok(())
}

/// The limit of the statistics an option sets.
pub fn limit<'a>(a: &'a mut AutoDetGwStats, option: &str) -> Option<&'a mut f64> {
    Some(match option {
        "--white_border_hi" => &mut a.white_border_hi,
        "--white_border_low" => &mut a.white_border_low,
        "--white_outside_low" => &mut a.white_outside_low,
        "--white_inside_hi" => &mut a.white_inside_hi,
        "--white_outside_hi" => &mut a.white_outside_hi,
        "--pial_border_hi" => &mut a.pial_border_hi,
        "--pial_border_low" => &mut a.pial_border_low,
        "--pial_outside_low" => &mut a.pial_outside_low,
        "--pial_inside_hi" => &mut a.pial_inside_hi,
        "--pial_outside_hi" => &mut a.pial_outside_hi,
        _ => return None,
    })
}

/// `check_options()`: the checks, `--s`' paths, `--cover-seg`'s volume. FS-2258: with `--s` FreeSurfer takes the subject's
/// own volumes and parcellation in place of the files that options name; by default the files given are used.
pub fn check_options(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    let fail = |r: &mut Run, m: &str| {
        let _ = writeln!(r.out, "ERROR: {m}");
        Err(Fatal::Exit(1))
    };
    if o.surftype == -1 {
        return fail(r, "must specify surface type --white or --pial");
    }
    if o.insurfpath.is_none() && o.subject.is_none() {
        return fail(r, "no input surface set");
    }
    if o.outsurfpath.is_none() && o.subject.is_none() {
        return fail(r, "no output surface set");
    }
    if o.insurfpath.is_some() && o.subject.is_some() {
        return fail(r, "cannot use both --i and --s");
    }
    if o.outsurfpath.is_some() && o.subject.is_some() {
        return fail(r, "cannot use both --o and --s");
    }
    if let (None, Some(subject)) = (&o.insurfpath, o.subject.clone()) {
        let sd = r.subjects_dir();
        let (hemi, inname, outname) = (
            o.hemi.clone().unwrap_or_default(),
            o.insurfname.clone().unwrap_or_default(),
            o.outsurfname.clone().unwrap_or_default(),
        );
        let mut path = |g: &mut Globals, rest: String| {
            buffer_name(g, r, format!("{sd}/{subject}/{rest}"), 2000).map(Some)
        };
        o.insurfpath = path(g, format!("surf/{hemi}.{inname}"))?;
        if inname != "orig" {
            o.nsmoothsurf = 0;
        }
        let given = [
            ("--invol", o.involpath.take()),
            ("--seg", o.segvolpath.take()),
            ("--wm", o.wmvolpath.take()),
            ("--aparc", o.aparcpath.take()),
        ];
        if o.use_aparc {
            o.aparcpath = path(g, format!("label/{hemi}.aparc.annot"))?;
        }
        o.outsurfpath = path(g, format!("surf/{hemi}.{outname}"))?;
        o.involpath = path(g, format!("mri/{}", o.involname))?;
        o.segvolpath = path(g, format!("mri/{}", o.segvolname))?;
        o.wmvolpath = path(g, "mri/wm.mgz".to_owned())?;
        let rip = o.rip.surf_file.is_some() && o.aparcpath.is_some();
        let named: Vec<String> = given
            .iter()
            .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k} {v}")))
            .collect();
        if !named.is_empty() || (rip && o.rip.aparc_path.is_none()) {
            let what = if named.is_empty() {
                "FreeSurfer gives --rip-surf's surface no parcellation: the subject's own is given to it".to_owned()
            } else {
                format!(
                    "FreeSurfer takes the subject's own in place of {}: the files given are used",
                    named.join(", ")
                )
            };
            g.notices
                .add(&FS_2258, format!("{NAME} --s {subject}: {what}"));
        }
        if !g.notices.reproduce() {
            let [invol, seg, wm, aparc] = given.map(|x| x.1);
            let or = |to: &mut Option<String>, given: Option<String>| {
                if given.is_some() {
                    *to = given;
                }
            };
            or(&mut o.involpath, invol);
            or(&mut o.segvolpath, seg);
            or(&mut o.wmvolpath, wm);
            or(&mut o.aparcpath, aparc);
            o.rip.aparc_path.clone_from(&o.aparcpath);
        }
        o.do_intensity_proc = true;
    }
    // (the checks of --mmvol look at a volume that is read later: they never run)
    if o.surftype == GRAY_CSF && o.repulsesurfpath.is_none() {
        return fail(r, "must supply a repulse surface when placing pial surface");
    }
    if o.pinlabel.is_some() && o.whitesurfpath.is_none() {
        return fail(r, "must spec --white-surf with --pin-medial-wall");
    }
    if let Some(name) = o.coversegpath.clone() {
        let _ = write!(r.out, "Reading in {name}");
        o.mri_cover_seg = read_volume(g, r, &name)?;
        if o.mri_cover_seg.is_none() {
            return Err(Fatal::Exit(1));
        }
    }
    if o.cbv_zero {
        o.do_intensity_proc = false;
    }
    if o.fill_lat_vents && o.segvolpath.is_none() {
        return fail(r, "--fill-lat-vents requires a segmentation");
    }
    if !o.do_intensity_proc && (o.outvolpath.is_some() || o.fill_lat_vents) {
        g.notices.add(
            &FS_1556,
            format!("{NAME}: --outvol, --outvol-only and --fill-lat-vents do nothing without the intensity preprocessing (--wm)"),
        );
        if !g.notices.reproduce() {
            return fail(
                r,
                "--outvol, --outvol-only and --fill-lat-vents need the intensity preprocessing (--wm, not --no-intensity-proc or --cbv-zero)",
            );
        }
    }
    Ok(())
}

/// The white surface's lowest border intensity. FreeSurfer takes `f * gray_mean + (1 - f) *
/// white_mean` with `f` the statistics' factor (1 unless given: the gray mean), and 0 where the
/// factor is -9 or less (as it sets it, -10, when it detects the statistics itself). FS-1555: a
/// value given with `--white_border_low`, a factor given beside detected statistics, and the
/// detected limit are used by default.
pub fn white_border_low(g: &mut Globals, o: &Options) -> f64 {
    let a = &o.adgws;
    let mix = |f: f64| f * f64::from(a.gray_mean) + (1.0 - f) * f64::from(a.white_mean);
    let theirs = if a.white_border_low_factor > -9.0 {
        mix(a.white_border_low_factor)
    } else {
        0.0
    };
    let ours = match (o.white_border_low_factor_given, o.white_border_low_given) {
        (Some(f), _) if f > -9.0 => mix(f),
        (_, Some(v)) => v,
        _ if a.white_border_low_factor > -9.0 => theirs,
        _ => a.white_border_low,
    };
    if ours.to_bits() != theirs.to_bits() {
        g.notices.add(
            &FS_1555,
            format!(
                "{NAME}: the white surface's lowest border intensity is {} in FreeSurfer; {} is the one given or detected",
                cfmt::g(theirs, 6),
                cfmt::g(ours, 6)
            ),
        );
        if g.notices.reproduce() {
            return theirs;
        }
    }
    ours
}
