// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert`'s command line (`get_option`, `check_options`, `print_help`): the options until the
//! first argument that does not start with `-`, each one's effect in turn (those of `direct` end the
//! program), then what goes together.

use std::io::Write;

use larmorx_core::defects::FS_1962;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::identify::{GIFTI_FILE, MRI_VOLUME_TYPE_UNKNOWN};
use larmorx_freesurfer_io::mriio::mri_read_header;
use larmorx_freesurfer_mri::vol_geom::VolGeom;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::overlay::file_format;
use larmorx_freesurfer_surf::readwrite;

use super::direct;
use super::main::{NAME, required_files};
use crate::cmdline::{scan_d, scan_lf};
use crate::program::{self, Run};

/// `mris_convert.help.xml`, the text `outputHelpXml` renders.
pub const HELP_XML: &[u8] = include_bytes!("mris_convert.help.xml");

/// The call's settings.
pub struct Options {
    pub center: bool,
    pub annot: Option<String>,
    pub ctab: Option<String>,
    pub write_ctab: bool,
    pub da_num: i32,
    pub label: Option<(String, String)>,
    pub labelstats: Option<String>,
    pub parcstats: Option<String>,
    pub combine: bool,
    pub merge: bool,
    pub split: bool,
    pub gifti_dir: Option<String>,
    pub delete_commands: bool,
    pub real_ras: bool,
    pub surf_ras: bool,
    pub cras_add: bool,
    pub cras_subtract: bool,
    pub to_scanner: bool,
    pub to_tkr: bool,
    /// `nUpsample`, `UpsampleSortType`.
    pub upsample: (i32, i32),
    /// `--to-surf`'s surface.
    pub coords: Option<Mris>,
    pub vol_geom: Option<VolGeom>,
    pub remove_vol_geom: bool,
    pub reverse: bool,
    pub xyz_only: bool,
    pub func: Option<String>,
    pub curvatures: Vec<String>,
    pub normals: bool,
    pub orig: Option<String>,
    pub scale: f64,
    pub rescale: bool,
    pub patch: bool,
    pub talairach: Option<String>,
    pub neighbors: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            center: false,
            annot: None,
            ctab: None,
            write_ctab: true,
            da_num: -1,
            label: None,
            labelstats: None,
            parcstats: None,
            combine: false,
            merge: false,
            split: false,
            gifti_dir: None,
            delete_commands: false,
            real_ras: false,
            surf_ras: false,
            cras_add: false,
            cras_subtract: false,
            to_scanner: false,
            to_tkr: false,
            upsample: (0, 0),
            coords: None,
            vol_geom: None,
            remove_vol_geom: false,
            reverse: false,
            xyz_only: false,
            func: None,
            curvatures: Vec::new(),
            normals: false,
            orig: None,
            scale: 0.0,
            rescale: false,
            patch: false,
            talairach: None,
            neighbors: false,
        }
    }
}

impl Options {
    /// Whether the surface is written as it was read: nothing reads its areas or distances.
    pub fn only_written(&self) -> bool {
        !(self.center
            || self.combine
            || self.real_ras
            || self.surf_ras
            || self.cras_add
            || self.cras_subtract
            || self.to_scanner
            || self.to_tkr
            || self.reverse
            || self.rescale)
            && self.upsample.0 <= 0
            && self.coords.is_none()
            && self.talairach.is_none()
            && (self.scale <= 0.0 || self.scale.is_nan())
    }
}

/// `print_help()`, `usage_exit()`: the help, status 1.
pub fn help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// A line on standard output, then status 1.
pub fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// The option's `N` values; FS-1962: FreeSurfer reads a missing one through a `NULL` and crashes.
pub fn needs<const N: usize>(
    g: &mut Globals,
    r: &mut Run,
    args: &[String],
    what: &str,
) -> Result<[String; N], Fatal> {
    if args.len() < N + 1 {
        return Err(program::missing_value(g, r, &FS_1962, NAME, &args[0], what));
    }
    Ok(std::array::from_fn(|k| args[k + 1].clone()))
}

/// The options from the first argument on; the settings and what is left.
pub fn parse<'a>(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    args: &'a [String],
) -> Result<(Options, &'a [String]), Fatal> {
    let mut o = Options::default();
    let mut rest = args;
    while rest.first().is_some_and(|a| a.starts_with('-')) {
        let used = option(g, sg, r, &mut o, rest)?;
        // (an option may take more than there is: nothing is left then)
        if used + 1 > rest.len() {
            return Err(required_files(r, o.combine));
        }
        rest = &rest[used + 1..];
    }
    Ok((o, rest))
}

/// `get_option(argc, argv)`: the option `args[0]`, any case; the number of values it took.
fn option(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &mut Options,
    args: &[String],
) -> Result<usize, Fatal> {
    let dir = r.dir;
    let name = args[0][1..].to_ascii_lowercase();
    // (a value that is missing leaves the option without one; the call then ends for lack of files)
    let value = |k: usize| args.get(k).cloned().or_else(|| Some(String::new()));
    let mut used = 0;
    match name.as_str() {
        "-help" => return Err(help(g, r)),
        "-version" => {
            let _ = writeln!(r.out, "{}", get_version());
            return Err(Fatal::Exit(1));
        }
        "center" | "-center" => {
            o.center = true;
            let _ = writeln!(r.out, "centering surface");
        }
        "-annot" => {
            o.annot = value(1);
            used = 1;
        }
        "-ctab" => {
            o.ctab = value(1);
            used = 1;
        }
        "-no-writect" => o.write_ctab = false,
        "-label2mask" | "-area" | "-max-edge-stat" | "-angle" | "-volume" | "-volume2"
        | "-to-curv" => return Err(direct::run(g, sg, r, &name, args)?),
        "-da_num" => {
            let [text] = needs(g, r, args, "a number")?;
            o.da_num = scan_d(g, &text).unwrap_or(o.da_num);
            used = 1;
        }
        "-label" => {
            o.label = value(1).zip(value(2));
            used = 2;
        }
        "-labelstats" => {
            o.labelstats = value(1);
            used = 1;
        }
        "-parcstats" => {
            o.parcstats = value(1);
            used = 1;
        }
        "-combinesurfs" => o.combine = true,
        "-mergegifti" => o.merge = true,
        "-splitgifti" => o.split = true,
        "-giftioutdir" => {
            o.gifti_dir = value(1);
            used = 1;
        }
        "-delete-cmds" => o.delete_commands = true,
        "-userealras" => o.real_ras = true,
        "-usesurfras" => o.surf_ras = true,
        "-cras_correction" | "-cras_add" | "-cras_remove" | "-cras_subtract" => {
            o.cras_add = name == "-cras_correction" || name == "-cras_add";
            o.cras_subtract = !o.cras_add;
            (o.to_scanner, o.to_tkr) = (false, false);
        }
        "-to-scanner" | "-to-tkr" => {
            if name == "-to-scanner" {
                o.to_scanner = true;
            } else {
                o.to_tkr = true;
            }
            (o.cras_add, o.cras_subtract) = (false, false);
        }
        "-upsample" => {
            let [n, sort] = needs(g, r, args, "a number of times and an order (0 to 4)")?;
            o.upsample.0 = scan_d(g, &n).unwrap_or(o.upsample.0);
            o.upsample.1 = scan_d(g, &sort).unwrap_or(o.upsample.1);
            used = 2;
        }
        "-to-surf" => {
            let [file] = needs(g, r, args, "a surface")?;
            let m = readwrite::read(g, sg, &mut r.io(), dir, &file, false)?;
            o.coords = Some(m.ok_or(Fatal::Exit(1))?);
            used = 1;
        }
        "-vol-geom" => {
            let [file] = needs(g, r, args, "a volume")?;
            let m = mri_read_header(g, r.out, r.err, r.env, dir, &file, MRI_VOLUME_TYPE_UNKNOWN)?;
            o.vol_geom = Some(m.ok_or(Fatal::Exit(1))?.vg);
            used = 1;
        }
        "-remove-vol-geom" => o.remove_vol_geom = true,
        "-left-right-rev" => o.reverse = true,
        _ => match name.as_bytes().first() {
            Some(b'a') => o.xyz_only = true,
            Some(b'f') => {
                o.func = value(1);
                used = 1;
            }
            Some(b'c') => {
                // the values up to the last two arguments or the next one that starts with `--`
                used = 1;
                while args.len() > used + 3 && !is_flag(&args[used + 1]) {
                    used += 1;
                }
                o.curvatures = args.iter().skip(1).take(used).cloned().collect();
                if o.curvatures.is_empty() {
                    o.curvatures.push(String::new());
                }
            }
            Some(b'n') => o.normals = true,
            Some(b'o') => {
                o.orig = value(1);
                used = 1;
            }
            Some(b's') => {
                let [text] = needs(g, r, args, "a number")?;
                o.scale = scan_lf(g, &text).unwrap_or(o.scale);
                used = 1;
            }
            Some(b'r') => o.rescale = true,
            Some(b'p') => o.patch = true,
            Some(b't') => {
                o.talairach = value(1);
                used = 1;
            }
            Some(b'v') => o.neighbors = true,
            Some(b'?' | b'u' | b'h') => return Err(help(g, r)),
            _ => {
                let _ = writeln!(r.err, "unknown option {}", args[0]);
                return Err(Fatal::Exit(1));
            }
        },
    }
    Ok(used)
}

/// `isflag(flag)`: it starts with `--`.
fn is_flag(a: &str) -> bool {
    a.len() >= 2 && a.starts_with("--")
}

/// `check_options()`.
pub fn check(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    infile: &str,
    outfile: &str,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let scanner = o.to_scanner || o.real_ras;
    let tkr = o.to_tkr || o.surf_ras;
    let curvature = !o.curvatures.is_empty();
    let text = if o.curvatures.len() > 1 && !o.merge {
        "ERROR: more than one overlay are specified. Use --mergegifti to combine them into single GIFTI output."
    } else if o.merge && file_format(g, &mut r.io(), dir, outfile)? != GIFTI_FILE {
        "ERROR: --mergegifti only works with GIFTI output"
    } else if o.split && file_format(g, &mut r.io(), dir, infile)? != GIFTI_FILE {
        "ERROR: --splitgifti only works with GIFTI input"
    } else if o.split && o.gifti_dir.is_none() {
        "ERROR: use --giftioutdir to specify output directory for generated GIFTI files"
    } else if o.combine && curvature {
        "ERROR: --combinesurf and -c are mutually exclusive. "
    } else if scanner && tkr {
        "ERROR: --to-scanner/--userealras and --to-tkr/--usesurfras are mutually exclusive. "
    } else if o.talairach.is_some() && curvature {
        "ERROR: cannot specify -t and -c"
    } else if o.labelstats.is_some() && o.label.is_none() {
        "ERROR: cannot specify --labelstats without --label"
    } else if o.parcstats.is_some() && o.annot.is_none() {
        "ERROR: cannot specify --parcstats without --annot"
    } else {
        return Ok(());
    };
    Err(fail(r, text))
}
