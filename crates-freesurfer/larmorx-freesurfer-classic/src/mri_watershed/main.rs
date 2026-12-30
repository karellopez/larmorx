// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_watershed`'s program (`mri_watershed/mri_watershed.cpp` 90-126, 572-997, 998-1400): the
//! entry point [`run`] (registered as `mri_watershed` in the crate's `PROGRAMS`), [`main`], the
//! options ([`get_option`]), `Error` ([`error`]) and `ApplyXMasks` ([`apply_xmasks`]).
//!
//! `mri_watershed [options] <input> <output>`. The version options first; then an empty line, the
//! options while the next argument starts with `-` (compared with case, but the single letters
//! `-s`, `-c`, `-b`, `-w`, `-r`, `-h`, `-t`, `-n` in either case); then at least two arguments
//! (else the help, status 1): the last two are the input and the output. `-copy` copies the input
//! to the output; otherwise the atlas (`-brain_atlas <gca> <transform>`) makes the three prior
//! maps and changes the defaults (the Talairach region, the atlas's seeds, the template's weighting,
//! the basin prior 0.32, the pre-weight 0.82, a preflooding height of 25 becomes 10), a transform
//! that is not voxel to voxel made voxel to voxel; the input conformed (or made `uchar`); the skull
//! strip (`MRIstripSkull`); the input masked by the result when it was weighted, conformed or
//! retyped; `-xthresh`, `-xmask`; the output written; `-keep`'s edits; `-mask`'s volumes.
//!
//! The defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-watershed.md`):
//! - **FS-1654** (crash): an option given last (or before too few arguments) whose number or file
//!   FreeSurfer reads past the arguments (`atoi`, `sscanf`, `strcpy` or `MRIread` of a missing
//!   argument: status 139). By default `<option> needs <n> value(s)` and the help, status 1.
//! - **FS-1659** (an option without effect): `-no_ta`, `-no_seedpt` and `-no_wta` set their
//!   feature off, but the atlas turns each on whatever it was (each becomes 1 when it was 0), and
//!   without the atlas they are off anyway: the options never change anything. By default they
//!   turn their feature off with the atlas (rule A); `reproduce`: no effect.
//! - **FS-1655** (crash): a 51st `-mask`: FreeSurfer's message reads a number as its text and
//!   crashes (status 139). By default the message `too many mask volumes specified (max=50)`,
//!   status 1 (`ERROR_UNSUPPORTED`).
//! - **FS-1667** (`-keep` on volumes that are not cubes: the slices counted by the height),
//!   **FS-1668** and **FS-1669** (`transform_to_voxels`), **FS-1670** (`-dark` with a negative
//!   number: passes that never end in practice; an error in both modes), **FS-1671** (more than 20
//!   exclusion masks: FreeSurfer crashes).
//! - **FS-1851** (the map of the conformed input: `conformed_map`).
//! - **FS-1853** (`-brain_atlas` on an input that is conformed first: `conformed_to_atlas`).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{
    Defect, FS_1654, FS_1655, FS_1659, FS_1667, FS_1668, FS_1669, FS_1670, FS_1671, FS_1851,
    FS_1853,
};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_copy, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::write_rusage;
use larmorx_freesurfer_core::version::{get_all_info, handle_version_option};
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::reinit::gca_reinit;
use larmorx_freesurfer_gca::transform::{Transform, Xform, transform_read};
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::mriio::{mri_add_command_line, mri_read_volume, mri_write};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_UCHAR, Mri, mri_copy_vol_geom_from_mri};
use larmorx_freesurfer_mri::vol_geom::{extract_i_to_r, extract_r_to_i, reinit_cache};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::Pair;
use larmorx_freesurfer_volume::combine::mri_dim_mismatch;
use larmorx_freesurfer_volume::conform::mri_conform;
use larmorx_freesurfer_volume::conformed::mri_conformed;
use larmorx_freesurfer_volume::mriset::mri_mask;
use larmorx_freesurfer_volume::resize::mri_change_type;
use larmorx_freesurfer_volume::xform::mri_get_resample_matrix;

use super::atlas::make_atlas_maps;
use super::strip::mri_strip_skull;
use super::types::{MAX_MASK_VOLUMES, MriVariables, StripParms};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_watershed";

/// `mri_watershed.help.xml`, the text `usageHelp` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_watershed.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The most exclusion masks FreeSurfer's table holds (`xmasks[20]`).
const MAX_XMASKS: usize = 20;
/// The status of a process ended by `SIGABRT` (the C library's checked copies).
pub const ABORT: i32 = 134;

/// The settings the options give besides [`StripParms`] (the file-scope variables of
/// `mri_watershed.cpp`).
#[derive(Default)]
pub struct Options {
    /// `CopyOnly`.
    pub copy_only: bool,
    /// `rusage_file` (`None`: `NULL`).
    pub rusage_file: Option<String>,
    pub xthresh: f64,
    pub xthreshset: bool,
    /// `xmasks[0 .. nxmasks]`.
    pub xmasks: Vec<Mri>,
    /// `mask_in_fnames`, `mask_out_fnames`.
    pub mask_in: Vec<String>,
    pub mask_out: Vec<String>,
    /// `-no_ta`, `-no_seedpt`, `-no_wta` given (FS-1659).
    pub no_ta: bool,
    pub no_seedpt: bool,
    pub no_wta: bool,
}

/// The program's streams, environment and working directory. Standard output is kept until the
/// end (FreeSurfer's buffer: a crash in `reproduce` loses what it would).
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// The unit checks' view of the skull strip's state at fixed points (`None` in the program).
    pub hook: Option<UnitHook>,
    /// Their view of the template deformation's stages.
    pub surf_hook: Option<SurfHook>,
    /// The defects corrected whatever the mode, by their IDs (FS-1661, FS-1663, FS-1664 only: the unit
    /// checks of what FreeSurfer never reaches, and one correction's effect measured alone; empty in
    /// the program).
    pub corrected: Vec<String>,
    /// An input that is not conformed taken as it is (the golden cases' small heads).
    pub no_conform: bool,
}

impl Run<'_, '_> {
    /// Whether `defect` is corrected in this run (one kept by default, FS-1664, only when a unit check
    /// or a measurement asks for it).
    pub fn corrects(&self, g: &Globals, defect: &Defect) -> bool {
        (defect.fixed_by_default && !g.notices.reproduce())
            || self.corrected.iter().any(|d| d == defect.id)
    }
}

/// A unit check's view of a stage of the template deformation.
pub type SurfHook = fn(&mut dyn Write, &str, &StripParms, &MriVariables);

/// A unit check's view of the state (`examples/fs_watershed_unit.rs`): the stream, the point's
/// name, the step's result, the parameters, the variables and the input volume.
pub type UnitHook = fn(&mut dyn Write, &str, i32, &StripParms, &MriVariables, &Mri);

/// `mri_watershed`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of_original_rounding(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            hook: None,
            surf_hook: None,
            corrected: Vec::new(),
            no_conform: false,
        };
        match main(&mut g, &mut r, args) {
            Ok(code) => code,
            Err(f) => f.status(),
        }
    };
    streams.finish([SEGFAULT, ABORT].contains(&i32::from(status)) && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `Error(string)`: `\nmri_watershed Error: <string>\n` on standard output, then `exit(1)`.
pub fn error(out: &mut dyn Write, string: &str) -> Fatal {
    let _ = write!(out, "\nmri_watershed Error: {string}\n");
    Fatal::Exit(1)
}

/// `usageHelp()`: the help (`outputHelpXml`).
fn usage_help(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// FS-1654: `n` values of option `arg` read where `rest` (the option and what follows) has fewer.
fn need(g: &mut Globals, r: &mut Run, rest: &[String], n: usize) -> Result<(), Fatal> {
    if rest.len() > n {
        return Ok(());
    }
    let arg = &rest[0];
    g.notices.add(
        &FS_1654,
        format!(
            "mri_watershed: option '{arg}' without its {n} value(s): FreeSurfer reads past its arguments and crashes"
        ),
    );
    if g.notices.reproduce() {
        return Err(Fatal::Exit(SEGFAULT));
    }
    let _ = writeln!(r.err, "{NAME}: option {arg} needs {n} value(s)");
    usage_help(g, r);
    Err(Fatal::Exit(1))
}

/// `MRIcopy(src, NULL)`.
pub fn copy_new(g: &mut Globals, r: &mut Run, src: &Mri) -> Result<Mri, Fatal> {
    match mri_copy(g, r.out, r.err, src, None)? {
        Ret::New(m) => Ok(m),
        _ => Err(Fatal::Exit(SEGFAULT)),
    }
}

/// `MRIread(fname)` in the program's environment.
fn read(g: &mut Globals, r: &mut Run, fname: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, fname)
}

/// `MRIwrite(mri, fname)`: its status.
fn write(g: &mut Globals, r: &mut Run, mri: &mut Mri, fname: &str) -> Result<i32, Fatal> {
    mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        mri,
        fname,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

/// `get_option(argc, argv, parms)` on `rest` (`argv[1]` and what follows; `argc` is
/// `rest.len() + 1`): the arguments it takes after its own.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let argc = rest.len() + 1;
    let option = &rest[0][1..];
    let mut nargs = 0usize;
    let int_at = |k: usize| atoi(rest[k - 1].as_bytes());
    match option {
        "-help" | "-usage" => {
            usage_help(g, r);
            return Err(Fatal::Exit(0));
        }
        "brain_atlas" => {
            let _ = writeln!(
                r.out,
                "Mode:          Use the information of atlas (default parms, --help for details)"
            );
            need(g, r, rest, 1)?;
            let gca = gca_read(g, r.out, r.err, r.dir, &rest[1])?;
            if gca.is_none() {
                return Err(error(r.out, "Cannot read the atlas\n"));
            }
            parms.gca = gca;
            need(g, r, rest, 2)?;
            parms.transform = transform_read(g, r.out, r.err, r.env, r.dir, &rest[2])?;
            if parms.transform.is_none() {
                return Err(error(r.out, "Cannot read the transform\n"));
            }
            nargs = 2;
        }
        "more" => {
            parms.skull_type = 1;
            let _ = write!(r.out, "Mode:          surface expanded");
        }
        "debug_voxel" => {
            need(g, r, rest, 3)?;
            g.gx = int_at(2);
            g.gy = int_at(3);
            g.gz = int_at(4);
            nargs = 3;
            let _ = writeln!(r.out, "debugging voxel ({}, {}, {})", g.gx, g.gy, g.gz);
        }
        "T1" => {
            parms.t1 = 1;
            let _ = writeln!(r.out, "Mode:          T1 normalized volume");
        }
        "noT1" => {
            parms.no_t1_analysis = 1;
            let _ = writeln!(r.out, "Mode:          no T1-segment-analysis is done");
        }
        "useSRAS" => {
            parms.use_sras = 1;
            let _ = writeln!(
                r.out,
                "Mode:          use surfaceRAS to save surface vertex positions"
            );
        }
        "less" => {
            parms.skull_type = -1;
            let _ = writeln!(r.out, "Mode:          surface shrunk");
        }
        "copy" => {
            o.copy_only = true;
            let _ = writeln!(r.out, "Simply copying input to output");
        }
        "wat+temp" => {
            parms.template_deformation = 2;
            let _ = writeln!(
                r.out,
                "Mode:          watershed algorithm + first template smoothing"
            );
        }
        "first_temp" => {
            parms.template_deformation = 3;
            let _ = writeln!(
                r.out,
                "Mode:          watershed algorithm + first template smoothing + local matching"
            );
        }
        "mask" => {
            if o.mask_in.len() >= MAX_MASK_VOLUMES {
                g.notices.add(
                    &FS_1655,
                    "mri_watershed: more than 50 -mask volumes: FreeSurfer's message reads a number as its text and crashes",
                );
                if g.notices.reproduce() {
                    return Err(Fatal::Exit(SEGFAULT));
                }
                log::error_exit(
                    g,
                    r.err,
                    ERROR_UNSUPPORTED,
                    &format!("{NAME}: too many mask volumes specified (max={MAX_MASK_VOLUMES})\n"),
                )?;
            }
            need(g, r, rest, 2)?;
            o.mask_in.push(rest[1].clone());
            o.mask_out.push(rest[2].clone());
            let _ = writeln!(
                r.out,
                "Mode:          masking volume {} with brain mask and writing it to {}...",
                rest[1], rest[2]
            );
            nargs = 2;
        }
        "xmask" => {
            need(g, r, rest, 1)?;
            let _ = writeln!(r.out, "Reading {}", rest[1]);
            let Some(m) = read(g, r, &rest[1])? else {
                return Err(Fatal::Exit(1));
            };
            o.xmasks.push(m);
            nargs = 1;
        }
        "sa-xmask" => {
            need(g, r, rest, 1)?;
            let Some(invol) = read(g, r, &rest[1])? else {
                return Err(Fatal::Exit(1));
            };
            o.xmasks.clear();
            let _ = writeln!(r.out, "argc {argc}");
            for k in 4..argc {
                let _ = writeln!(r.out, "Reading {k} {}", rest[k - 1]);
                let Some(m) = read(g, r, &rest[k - 1])? else {
                    return Err(Fatal::Exit(1));
                };
                o.xmasks.push(m);
            }
            let Some(mut outvol) = apply_xmasks(g, r, &invol, &o.xmasks)? else {
                return Err(Fatal::Exit(1));
            };
            need(g, r, rest, 2)?;
            let _ = writeln!(r.out, "writing to {}", rest[2]);
            let err = write(g, r, &mut outvol, &rest[2])?;
            let _ = writeln!(r.out, "done");
            return Err(Fatal::Exit(err));
        }
        "rusage" => {
            o.rusage_file = rest.get(1).cloned();
            nargs = 1;
        }
        "LABEL" => {
            parms.label = 1;
            parms.brainsurf = 1;
            parms.surf = 1;
            if parms.surfname.is_none() {
                parms.surfname = Some("./".to_owned());
            }
            let _ = write!(
                r.out,
                "Mode:          Writing out tissue label into output volume\n                       \
                 Assumption : no bias field and FGM\n                       0 -> exterior\n                       \
                 1 -> scalp\n                       2 -> skull\n                       3 -> csf\n                       \
                 4 -> gray\n                       5 -> white\n                       6 -> fat tissue\n"
            );
        }
        "surf_debug" => {
            parms.surf_dbg = 1;
            let _ = writeln!(
                r.out,
                "Mode:          Writing out surfaces into output volume"
            );
        }
        "brainsurf" => {
            parms.brainsurf = 1;
            parms.surfname = rest.get(1).cloned();
            let _ = writeln!(r.out, "Mode:          Saving brain surface");
            nargs = 1;
        }
        "surf" => {
            parms.brainsurf = 1;
            parms.surf = 1;
            parms.surfname = rest.get(1).cloned();
            let _ = writeln!(r.out, "Mode:          Saving out BEM surfaces");
            nargs = 1;
        }
        "shk_br_surf" => {
            parms.brainsurf = 1;
            need(g, r, rest, 1)?;
            parms.h_shk = int_at(2);
            parms.surfname = rest.get(2).cloned();
            let _ = writeln!(r.out, "Mode:          Saving shrank brain surface");
            nargs = 2;
        }
        "dark" => {
            need(g, r, rest, 1)?;
            parms.dark_iter = int_at(2);
            let _ = writeln!(
                r.out,
                "Mode:          moving to closest darkest points during {} iterations",
                parms.dark_iter
            );
            if parms.dark_iter < 0 {
                g.notices.add(
                    &FS_1670,
                    "mri_watershed -dark with a negative number: FreeSurfer's passes go on for \
                     hours (they count down from it)",
                );
                return Err(error(
                    r.out,
                    "\n-dark needs a number of iterations of 0 or more.\n",
                ));
            }
            nargs = 1;
        }
        "wat" => {
            parms.template_deformation = 0;
            let _ = writeln!(r.out, "Mode:          Watershed algorithm only");
        }
        "no_ta" => {
            parms.tregion = 0;
            o.no_ta = true;
            let _ = writeln!(
                r.out,
                "Mode:          no (Template deformation region params)"
            );
        }
        "no_wta" => {
            parms.preweightemp = 0.0;
            o.no_wta = true;
            let _ = writeln!(r.out, "Mode:          preweight in template deformation");
        }
        "atlas" => {
            parms.atlas = 1;
            let _ = writeln!(r.out, "Mode:          Atlas analysis");
        }
        "no_seedpt" => {
            parms.seedprior = 0.0;
            o.no_seedpt = true;
            let _ = writeln!(
                r.out,
                "Mode:          no (Seed points with atlas (2 in cbm))"
            );
        }
        "man" => {
            let _ = writeln!(r.out, "Mode:          Modification of the local parameters");
            parms.manual_params = 1;
            need(g, r, rest, 3)?;
            parms.manual_csf_max = int_at(2);
            parms.manual_transition_intensity = int_at(3);
            parms.manual_gm_intensity = int_at(4);
            nargs = 3;
        }
        "xthresh" => {
            need(g, r, rest, 1)?;
            // sscanf(argv[2], "%lf", &xthresh): unchanged when nothing converts
            if let Some(x) = sscanf_f64(rest[1].as_bytes()) {
                o.xthresh = x;
            }
            let _ = writeln!(
                r.out,
                "Removing voxels above threshold of {} from final mask",
                cfmt::g(o.xthresh, 6)
            );
            o.xthreshset = true;
            nargs = 1;
        }
        "keep" => {
            parms.keep_edits = 1;
            parms.pre_edit_vol_name = rest.get(1).cloned();
            parms.post_edit_vol_name = rest.get(2).cloned();
            parms.new_with_keep_vol_name = rest.get(3).cloned();
            for name in [&parms.pre_edit_vol_name, &parms.post_edit_vol_name] {
                let readable = match name {
                    Some(n) => fio_file_exists_readable(g, r.dir, n) != 0,
                    None => false,
                };
                if !readable {
                    let _ = writeln!(
                        r.out,
                        "ERROR: volume {} does not exist or is not readable",
                        name.as_deref().unwrap_or("(null)")
                    );
                    return Err(Fatal::Exit(1));
                }
            }
            let _ = writeln!(
                r.out,
                "Keeping brain edits {} {}",
                parms.pre_edit_vol_name.as_deref().unwrap_or("(null)"),
                parms.post_edit_vol_name.as_deref().unwrap_or("(null)")
            );
            nargs = 3;
        }
        _ if option.len() == 1 => match option.as_bytes()[0].to_ascii_uppercase() {
            b'N' => {
                parms.watershed_analyze = 0;
                let _ = writeln!(r.out, "Mode:          No watershed analyze");
            }
            b'S' => {
                if parms.nb_seed_points >= 30 {
                    return Err(error(r.out, "\ntoo many seed points\n"));
                }
                if argc < 7 {
                    return Err(error(
                        r.out,
                        "\n-s option needs 3 seed points, input, output argument\n",
                    ));
                }
                let n = parms.nb_seed_points as usize;
                let (a, b, c) = (int_at(2), int_at(3), int_at(4));
                let s = parms.seed_mut(n);
                s[0] = a;
                s[1] = b;
                s[2] = c;
                if a < 0 {
                    return Err(error(r.out, "\nseed value 'i' out of range 0-255 \n"));
                }
                if b < 0 {
                    return Err(error(r.out, "\nseed value 'j' out of range 0-255 \n"));
                }
                if c < 0 {
                    return Err(error(r.out, "\nseed value 'k' out of range 0-255 \n"));
                }
                nargs = 3;
                parms.nb_seed_points += 1;
            }
            b'C' => {
                let _ = writeln!(r.out, "Mode:          Brain Center manually specified");
                if argc < 7 {
                    return Err(error(
                        r.out,
                        "\n-c option needs 3 coordinate of the brain center, input, and output argument\n",
                    ));
                }
                parms.cx = int_at(2);
                parms.cy = int_at(3);
                parms.cz = int_at(4);
                nargs = 3;
            }
            b'B' => {
                if argc < 4 {
                    return Err(error(
                        r.out,
                        "\n-b option needs the value of the parameter \n",
                    ));
                }
                parms.basinprior = larmorx_freesurfer_core::cstd::atof(rest[1].as_bytes()) as f32;
                let _ = writeln!(
                    r.out,
                    "Mode:          Basin Prior  {}",
                    cfmt::f(f64::from(parms.basinprior), 6)
                );
                nargs = 1;
            }
            b'W' => {
                if argc < 5 {
                    return Err(error(
                        r.out,
                        "\n-w option needs the value of the parameter pre-weight\n",
                    ));
                }
                if parms.preweight != 0.0 {
                    return Err(error(r.out, "Double definition of the preweight\n"));
                }
                parms.preweight = larmorx_freesurfer_core::cstd::atof(rest[1].as_bytes()) as f32;
                let _ = writeln!(
                    r.out,
                    "Mode:          Pre-Weight {} ",
                    cfmt::f(f64::from(parms.preweight), 6)
                );
                nargs = 1;
            }
            b'R' => {
                let _ = writeln!(r.out, "Mode:          Brain Radius manually specified");
                if argc < 5 {
                    return Err(error(
                        r.out,
                        "\n-r needs radius, input, and output argument.\n",
                    ));
                }
                parms.rb = int_at(2);
                nargs = 1;
            }
            b'H' => {
                let _ = writeln!(
                    r.out,
                    "Mode:          Preflooding height manually specified"
                );
                if argc < 5 {
                    return Err(error(
                        r.out,
                        "\n-h needs preflooding height, input, and output argument.\n",
                    ));
                }
                parms.hpf = int_at(2) as u8;
                nargs = 1;
            }
            b'T' => {
                if argc < 5 {
                    return Err(error(
                        r.out,
                        "\n-t needs threshold, input, and output argument.\n",
                    ));
                }
                parms.threshold_analyze = int_at(2);
                let _ = writeln!(
                    r.out,
                    "Mode:          Threshold changed to {}",
                    parms.threshold_analyze
                );
                nargs = 1;
            }
            _ => {
                let _ = writeln!(r.out, "Mode:          unknown option {}", rest[0]);
                usage_help(g, r);
                return Err(Fatal::Exit(1));
            }
        },
        _ => {
            let _ = writeln!(r.out, "Mode:          unknown option {}", rest[0]);
            usage_help(g, r);
            return Err(Fatal::Exit(1));
        }
    }
    let _ = r.out.flush();
    Ok(nargs)
}

/// `ApplyXMasks(invol, nxmasks, xmasks, outvol)` with a new output (`outvol` not the input): the
/// input's copy with every voxel 0 where a mask is 0.5 or more; `None` (after its message) when a
/// mask's dimensions differ from the input's.
pub fn apply_xmasks(
    g: &mut Globals,
    r: &mut Run,
    invol: &Mri,
    xmasks: &[Mri],
) -> Result<Option<Mri>, Fatal> {
    let mut outvol = copy_new(g, r, invol)?;
    if !check_xmasks(g, r, invol, &outvol, xmasks)? {
        return Ok(None);
    }
    mask_with_xmasks(g, r, &mut outvol, xmasks)?;
    Ok(Some(outvol))
}

/// `ApplyXMasks`'s checks: the output's and each mask's dimensions (and frames) against the input.
/// More than 20 masks (FS-1671: past FreeSurfer's table) are all applied; `reproduce`: the crash.
fn check_xmasks(
    g: &mut Globals,
    r: &mut Run,
    invol: &Mri,
    outvol: &Mri,
    xmasks: &[Mri],
) -> Result<bool, Fatal> {
    if xmasks.len() > MAX_XMASKS {
        g.notices.add(
            &FS_1671,
            "mri_watershed: more than 20 exclusion masks: FreeSurfer writes past its table and crashes",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    if mri_dim_mismatch(invol, outvol, true) != 0 {
        let _ = writeln!(
            r.out,
            "ERROR: ApplyXMasks(): input/output dimension mismatch"
        );
        return Ok(false);
    }
    for (n, m) in xmasks.iter().enumerate() {
        if mri_dim_mismatch(invol, m, true) != 0 {
            let _ = writeln!(
                r.out,
                "ERROR: ApplyXMasks(): dimension mismatch bet input and xmask {}",
                n + 1
            );
            return Ok(false);
        }
    }
    Ok(true)
}

/// `ApplyXMasks`'s loop on `vol` (its own output): voxels set to 0 where a mask is 0.5 or more.
fn mask_with_xmasks(
    g: &mut Globals,
    r: &mut Run,
    vol: &mut Mri,
    xmasks: &[Mri],
) -> Result<(), Fatal> {
    let mut nhits = 0i32;
    for c in 0..vol.vg.width {
        for rr in 0..vol.vg.height {
            for s in 0..vol.vg.depth {
                for m in xmasks {
                    let v = mri_get_vox_val(g, r.err, m, c, rr, s, 0, 0)?;
                    if f64::from(v) < 0.5 {
                        continue;
                    }
                    mri_set_vox_val(g, r.err, vol, c, rr, s, 0, 0.0, 0)?;
                    nhits += 1;
                    break;
                }
            }
        }
    }
    let _ = writeln!(r.out, "ApplyXMasks(): nhits = {nhits}");
    Ok(())
}

/// The LTA of the atlas's transform (`(LTA *) transform->xform`).
fn lta_of(t: &mut Option<Transform>) -> Option<&mut larmorx_freesurfer_mri::lta::Lta> {
    match t.as_mut() {
        Some(Transform {
            xform: Xform::Lta(l),
            ..
        }) => Some(l),
        _ => None,
    }
}

/// `main`'s conversion of an atlas transform that is not voxel to voxel: the matrix from the
/// input's voxels through its scanner coordinates and the atlas's (`m_L`) to the voxels of a
/// volume with the input's geometry, both printed; the atlas is given that geometry
/// (`GCAreinit`), the transform marked voxel to voxel.
///
/// FS-1668: that volume is meant to be centred where the transform's target says (`dst`'s
/// centre; without a valid one, `average_305`'s with `USE_AVERAGE305` set), but FreeSurfer copies
/// the input's header over it afterwards: the atlas is taken as centred on the input's centre.
/// The target's centre is kept by default. FS-1669: a morph (`.m3z`) is read as a linear
/// transform.
fn transform_to_voxels(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    input: &Mri,
) -> Result<(), Fatal> {
    let Some(lta) = lta_of(&mut parms.transform) else {
        g.notices.add(
            &FS_1669,
            "mri_watershed: a morph given as the atlas's transform: FreeSurfer reads it as a \
             linear transform and crashes",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        log::error_exit(
            g,
            r.err,
            log::ERROR_BADPARM,
            &format!("{NAME}: the atlas's transform must be linear, not a morph\n"),
        )?;
        return Err(Fatal::Exit(1));
    };
    let x = &mut lta.xforms[0];
    let mut vg = input.vg.clone();
    let center = if x.dst.valid != 0 {
        Some((x.dst.c_r, x.dst.c_a, x.dst.c_s))
    } else if r.env.get("USE_AVERAGE305").is_some() {
        Some((-0.095f32, -16.51f32, 9.75f32))
    } else {
        None
    };
    if let Some(c) = center
        && c != (vg.c_r, vg.c_a, vg.c_s)
    {
        g.notices.add(
            &FS_1668,
            "mri_watershed: the atlas's transform goes to coordinates whose centre is not the \
             input's: FreeSurfer sets the atlas's centre, then copies the input's over it",
        );
        if !g.notices.reproduce() {
            (vg.c_r, vg.c_a, vg.c_s) = c;
            (vg.i_to_r, vg.r_to_i) = (None, None);
        }
    }
    let print = |g: &mut Globals, r: &mut Run, m: Option<&Matrix>| {
        let mut buf = Vec::new();
        matrix_print(g, Some(&mut buf), r.out, r.err, m, 5);
        let _ = r.out.write_all(&buf);
    };
    let _ = writeln!(r.out, "INFO: original RAS-to-RAS transform");
    print(g, r, x.m_l.as_ref());
    let i_to_r = extract_i_to_r(g, r.out, r.err, &input.vg)?;
    let tmp = matrix_multiply(g, r.out, r.err, x.m_l.as_ref(), Some(&i_to_r), None)?.into_new();
    let r_to_i = extract_r_to_i(g, r.out, r.err, &vg)?;
    let vox2vox = matrix_multiply(g, r.out, r.err, r_to_i.as_ref(), tmp.as_ref(), None)?.into_new();
    let _ = writeln!(r.out, "INFO: modified VOX-to-VOX transform");
    print(g, r, vox2vox.as_ref());
    matrix_copy(g, r.out, r.err, vox2vox.as_ref(), x.m_l.as_mut())?;
    parms.transform.as_mut().expect("just read").ttype = LINEAR_VOX_TO_VOX;
    let gca = parms.gca.as_mut().expect("read with the transform");
    gca_reinit(g, r.out, r.err, &vg, gca)
}

/// The conformed input's map from its voxels to the scanner's space. FS-1851: FreeSurfer keeps the map of the new, empty
/// volume it was made in, whose centre is the scanner's origin, and fits and writes the surfaces by it.
fn conformed_map(g: &mut Globals, r: &mut Run, conformed: &mut Mri) -> Result<(), Fatal> {
    let mut vg = conformed.vg.clone();
    reinit_cache(g, r.out, r.err, &mut vg)?;
    if vg.i_to_r == conformed.vg.i_to_r {
        return Ok(());
    }
    let how = if g.notices.reproduce() {
        "in coordinates whose origin is the volume's centre, as in FreeSurfer"
    } else {
        "in the volume's own scanner space (FreeSurfer: in coordinates whose origin is the volume's centre)"
    };
    g.notices.add(
        &FS_1851,
        format!("{NAME}: the input is conformed first: the surfaces are fitted {how}"),
    );
    if !g.notices.reproduce() {
        conformed.vg = vg;
    }
    Ok(())
}

/// The transform of the conformed input to the atlas, from the input's (`to_atlas`) and the matrix that takes a
/// conformed voxel to the input's (`to_input`). FS-1853: FreeSurfer multiplies them the wrong way round, so the atlas
/// lies elsewhere than the transform says unless the two matrices commute.
fn conformed_to_atlas(
    g: &mut Globals,
    r: &mut Run,
    to_atlas: Option<&Matrix>,
    to_input: Option<&Matrix>,
) -> Result<Option<Matrix>, Fatal> {
    let official = matrix_multiply(g, r.out, r.err, to_input, to_atlas, None)?.into_new();
    let right = matrix_multiply(g, r.out, r.err, to_atlas, to_input, None)?.into_new();
    if official == right {
        return Ok(right);
    }
    let how = if g.notices.reproduce() {
        "FreeSurfer's product, which puts the atlas elsewhere"
    } else {
        "a conformed voxel taken to the input's, then to the atlas's (FreeSurfer multiplies the two matrices the wrong way round)"
    };
    g.notices.add(
        &FS_1853,
        format!("{NAME}: -brain_atlas on an input that is conformed first: {how}"),
    );
    Ok(if g.notices.reproduce() {
        official
    } else {
        right
    })
}

/// `main(argc, argv)`: the exit status.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<u8, Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let cmdline = get_all_info(g, r.env, &argv, NAME);
    g.progname = NAME.to_owned();
    let mut parms = StripParms::new();
    let (nargs, argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let _ = writeln!(r.out);
    let mut o = Options::default();
    let mut at = 1usize;
    while argv.len() - at + 1 > 1 && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut parms, &mut o, &argv[at..])?;
        at += nargs + 1;
        if at > argv.len() {
            at = argv.len();
        }
    }
    let argc = argv.len() - at + 1;
    if argc < 3 {
        usage_help(g, r);
        return Err(Fatal::Exit(1));
    }
    let in_fname = argv[argv.len() - 2].clone();
    let out_fname = argv[argv.len() - 1].clone();
    let _ = write!(
        r.out,
        "\n*********************************************************\nThe input file is \
         {in_fname}\nThe output file is {out_fname}\n"
    );

    if o.copy_only {
        let _ = writeln!(r.out, "Info: simply copying input to output and exiting");
        let Some(mut mricp) = read(g, r, &in_fname)? else {
            return Err(Fatal::Exit(1));
        };
        let err = write(g, r, &mut mricp, &out_fname)?;
        let _ = writeln!(r.out, "mri_watershed done");
        return Err(Fatal::Exit(err));
    }

    if (parms.tregion != 0
        || parms.seedprior != 0.0
        || parms.basinprior != 0.0
        || parms.preweight != 0.0
        || parms.preweightemp != 0.0)
        && parms.transform.is_none()
    {
        return Err(error(
            r.out,
            "One of the flags you're using needs a registration file to be effective\n",
        ));
    }

    let mut pre_edit = None;
    let mut post_edit = None;
    if parms.keep_edits != 0 {
        let name = parms.pre_edit_vol_name.clone().unwrap_or_default();
        pre_edit = read(g, r, &name)?;
        if pre_edit.is_none() {
            return Err(Fatal::Exit(1));
        }
        let name = parms.post_edit_vol_name.clone().unwrap_or_default();
        post_edit = read(g, r, &name)?;
        if post_edit.is_none() {
            return Err(Fatal::Exit(1));
        }
    }

    let Some(mut mri_with_skull) = read(g, r, &in_fname)? else {
        return Err(error(r.out, "read failed\n"));
    };
    mri_add_command_line(g, r.err, &mut mri_with_skull, cmdline.as_bytes());

    if parms.transform.is_some() {
        parms.tregion = if parms.tregion == 0 { 1 } else { 0 };
        parms.seedprior = if parms.seedprior == 0.0 { 1.0 } else { 0.0 };
        parms.preweightemp = if parms.preweightemp == 0.0 { 1.0 } else { 0.0 };
        if parms.basinprior == 0.0 {
            parms.basinprior = 0.32;
        }
        if parms.preweight == 0.0 {
            parms.preweight = 0.82;
        }
        if parms.hpf == 25 {
            parms.hpf = 10;
        }
        if o.no_ta || o.no_seedpt || o.no_wta {
            g.notices.add(
                &FS_1659,
                "mri_watershed: -no_ta, -no_seedpt and -no_wta have no effect in FreeSurfer (the \
                 atlas turns their features on whatever they say)",
            );
            if !g.notices.reproduce() {
                if o.no_ta {
                    parms.tregion = 0;
                }
                if o.no_seedpt {
                    parms.seedprior = 0.0;
                }
                if o.no_wta {
                    parms.preweightemp = 0.0;
                }
            }
        }
        if parms.transform.as_ref().map_or(0, |t| t.ttype) != LINEAR_VOX_TO_VOX {
            transform_to_voxels(g, r, &mut parms, &mri_with_skull)?;
        }
        let gca = parms.gca.as_ref().expect("read with the transform");
        let [brain, cer, cergw] = make_atlas_maps(g, r.out, r.err, gca)?;
        parms.mri_atlas_brain = Some(brain);
        parms.mri_atlas_cerebellum = Some(cer);
        parms.mri_atlas_cerebellumgw = Some(cergw);
    }

    let mut conformed = false;
    let mut type_changed = false;
    if !r.no_conform && mri_conformed(g, &mri_with_skull.vg) == 0 {
        let _ = writeln!(r.out, "conforming input...");
        let Some(mut mri_tmp) = mri_conform(g, r.out, r.err, r.env, &mri_with_skull)? else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        conformed_map(g, r, &mut mri_tmp)?;
        if parms.transform.is_some() {
            let _ = writeln!(r.out, "updating LTA to account for conformation");
            let m_conform = mri_get_resample_matrix(g, r.out, r.err, &mri_with_skull, &mri_tmp)?;
            if let Some(lta) = lta_of(&mut parms.transform) {
                let x = &mut lta.xforms[0];
                let to_atlas = conformed_to_atlas(g, r, x.m_l.as_ref(), m_conform.as_ref())?;
                if to_atlas.is_some() {
                    matrix_copy(g, r.out, r.err, to_atlas.as_ref(), x.m_l.as_mut())?;
                }
                mri_copy_vol_geom_from_mri(&mri_tmp, &mut x.src);
            }
        }
        mri_with_skull = mri_tmp;
        conformed = true;
    } else if mri_with_skull.mtype != MRI_UCHAR {
        type_changed = true;
        let _ = writeln!(r.out, "changing type of input volume to 8 bits/voxel...");
        let Some(mri_tmp) = mri_change_type(
            g,
            r.out,
            r.err,
            r.env,
            &mri_with_skull,
            MRI_UCHAR,
            0.0,
            0.999,
            0,
        )?
        else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        mri_with_skull = mri_tmp;
    }
    let _ = r.out.flush();

    let Some(mut mri_without_skull) = mri_strip_skull(g, r, &mri_with_skull, &mut parms)? else {
        let _ = write!(
            r.out,
            "\n**********************************************************\n         \
             MRIstripSkull failed.\n************************************************************\n"
        );
        return Ok(255);
    };
    if parms.preweightemp != 0.0 || conformed || type_changed {
        let Some(again) = read(g, r, &in_fname)? else {
            return Err(error(r.out, "read failed\n"));
        };
        mri_with_skull = again;
        let env = r.env.clone();
        let Some(masked) = mri_mask(
            g,
            r.out,
            r.err,
            &env,
            Pair::New(&mri_with_skull),
            &mri_without_skull,
            0,
            0.0,
        )?
        .into_new() else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        mri_without_skull = masked;
    }

    if o.xthreshset {
        let _ = writeln!(r.out, "Removing voxels over {}", cfmt::g(o.xthresh, 6));
        let mut nremoved = 0i32;
        for c in 0..mri_without_skull.vg.width {
            for rr in 0..mri_without_skull.vg.height {
                for s in 0..mri_without_skull.vg.depth {
                    let v = f64::from(mri_get_vox_val(
                        g,
                        r.err,
                        &mri_without_skull,
                        c,
                        rr,
                        s,
                        0,
                        0,
                    )?);
                    if v < o.xthresh {
                        continue;
                    }
                    mri_set_vox_val(g, r.err, &mut mri_without_skull, c, rr, s, 0, 0.0, 0)?;
                    nremoved += 1;
                }
            }
        }
        let _ = writeln!(r.out, "Removed {nremoved} voxels");
    }
    if !o.xmasks.is_empty() {
        let _ = writeln!(r.out, "Applying XMasks");
        let xmasks = std::mem::take(&mut o.xmasks);
        let copy = copy_new(g, r, &mri_without_skull)?;
        if check_xmasks(g, r, &copy, &mri_without_skull, &xmasks)? {
            mask_with_xmasks(g, r, &mut mri_without_skull, &xmasks)?;
        }
    }
    let _ = write!(
        r.out,
        "\n\n******************************\nSaving {out_fname}\n"
    );
    let _ = r.out.flush();
    write(g, r, &mut mri_without_skull, &out_fname)?;

    if let (Some(pre), Some(post)) = (pre_edit.as_ref(), post_edit.as_ref()) {
        let _ = writeln!(r.out, "Keeping edits ...");
        let mut mritmp = copy_new(g, r, &mri_without_skull)?;
        // FS-1667: FreeSurfer bounds the slices by the height
        let mut slices = pre.vg.depth;
        if pre.vg.height != pre.vg.depth {
            g.notices.add(
                &FS_1667,
                "mri_watershed -keep: the edited volumes' slices are counted by their height in \
                 FreeSurfer: edits past it are lost, or slices past the last one read",
            );
            if g.notices.reproduce() {
                slices = pre.vg.height;
            }
        }
        for c in 0..pre.vg.width {
            for rr in 0..pre.vg.height {
                for s in 0..slices {
                    let preval = mri_get_vox_val(g, r.err, pre, c, rr, s, 0, 0)?;
                    let postval = mri_get_vox_val(g, r.err, post, c, rr, s, 0, 0)?;
                    if preval == postval {
                        continue;
                    }
                    let outval = if postval < 2.0 {
                        postval
                    } else {
                        mri_get_vox_val(g, r.err, &mri_with_skull, c, rr, s, 0, 0)?
                    };
                    mri_set_vox_val(g, r.err, &mut mritmp, c, rr, s, 0, outval, 0)?;
                }
            }
        }
        let name = parms.new_with_keep_vol_name.clone().unwrap_or_default();
        let _ = writeln!(r.out, "Saving kept edits to {name} .....");
        write(g, r, &mut mritmp, &name)?;
    }
    let _ = writeln!(r.out, "done");

    for (fin, fout) in o.mask_in.iter().zip(o.mask_out.iter()) {
        let Some(m) = read(g, r, fin)? else {
            log::error_exit(
                g,
                r.err,
                larmorx_freesurfer_core::log::ERROR_NOFILE,
                &format!("{NAME}: could not read volume {fin}"),
            )?;
            return Err(Fatal::Exit(1));
        };
        let env = r.env.clone();
        let Some(mut stripped) = mri_mask(
            g,
            r.out,
            r.err,
            &env,
            Pair::New(&m),
            &mri_without_skull,
            0,
            0.0,
        )?
        .into_new() else {
            return Err(Fatal::Exit(SEGFAULT));
        };
        let _ = writeln!(r.out, "writing skull stripped volume to {fout}...");
        write(g, r, &mut stripped, fout)?;
    }
    if let Some(f) = o.rusage_file.as_deref() {
        write_rusage(r.dir, "", f);
    }
    let _ = writeln!(r.out, "mri_watershed done");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    fn matrix(rows: [[f32; 4]; 4]) -> Matrix {
        Matrix::from_rows(&rows.map(|r| r.to_vec()))
    }

    /// FS-1853: a conformed voxel goes to the input's voxel first, then to the atlas's.
    #[test]
    fn a_conformed_voxel_goes_through_the_input() {
        // the conformed volume's axes are the input's turned; the atlas is 2 mm wide
        let to_input = matrix([
            [0.0, 1.0, 0.0, 3.0],
            [0.0, 0.0, 1.0, 5.0],
            [1.0, 0.0, 0.0, 7.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let to_atlas = matrix([
            [0.5, 0.0, 0.0, 1.0],
            [0.0, 0.25, 0.0, 0.0],
            [0.0, 0.0, 0.125, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let env = Environment::default();
        for (mode, column) in [
            (UpstreamDefects::Fix, [2.5, 1.25, 0.875]),
            (UpstreamDefects::Reproduce, [3.0, 5.0, 8.0]),
        ] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (std::io::sink(), std::io::sink());
            let mut r = Run {
                out: &mut out,
                err: &mut err,
                env: &env,
                dir: None,
                hook: None,
                surf_hook: None,
                corrected: Vec::new(),
                no_conform: false,
            };
            let m = conformed_to_atlas(&mut g, &mut r, Some(&to_atlas), Some(&to_input));
            let m = m.ok().flatten().expect("a matrix");
            assert_eq!(
                [m.relt(1, 4), m.relt(2, 4), m.relt(3, 4)],
                column,
                "{mode:?}"
            );
            assert!(g.notices.contains(&FS_1853));
        }
    }
}
