// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_volsynth`'s command line: `parse_commandline`, `check_options`, `dump_options` and the usage
//! (`mri_volsynth.cpp` 556-1117). The options are read in order; a number that does not scan leaves
//! its setting (`sscanf`); `--hsynth` runs at once and ends the program.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use larmorx_core::cfmt;
use larmorx_core::cscan::sscanf_i64;
use larmorx_core::defects::{FS_1998, FS_1999, FS_2011, FS_2012};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::ctrpoints::{ControlInfo, MPoint, mri_read_control_points};
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, mri_identify, string_to_type};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_volume::synth::Box3;

use crate::cmdline::{scan_d, scan_f, scan_lf};
use crate::program::Run;

/// The usage after its first line (`print_usage`), and what `--help` prints after it.
const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// The settings (`mri_volsynth.cpp`'s file-scope variables, their initial values).
pub struct Options {
    pub volid: Option<String>,
    pub volfmt: Option<String>,
    pub tempid: Option<String>,
    pub tempfmtid: i32,
    pub dim: [i32; 4],
    pub res: [f32; 4],
    pub cras: [f32; 3],
    pub p0: Option<[f32; 3]>,
    pub cdircos: [f32; 3],
    pub rdircos: [f32; 3],
    pub sdircos: [f32; 3],
    pub pdfname: String,
    pub precision: Option<String>,
    pub mritype: i32,
    pub seed: i64,
    pub seedfile: Option<String>,
    pub fwhm: f32,
    pub gstd: f32,
    pub gmnnorm: i32,
    pub nframes: i32,
    pub tr: f64,
    pub delta_crsf: Option<[i32; 4]>,
    pub delta_value: f64,
    pub delta_off_value: f64,
    pub gausmean: f64,
    pub gausstd: f64,
    pub rescale: bool,
    pub numdof: i32,
    pub dendof: i32,
    pub add_offset: bool,
    pub offset_frame: i32,
    pub sum2file: Option<String>,
    pub no_output: bool,
    pub boundingbox: Box3,
    pub value_a: f64,
    pub value_b: f64,
    pub voxradius: f64,
    pub mmradius: f64,
    pub use_fft: bool,
    pub spike_tp: i32,
    /// `--curv`: the subject and the hemisphere.
    pub curv: Option<(String, String)>,
    pub res_speced: bool,
    pub dim_speced: bool,
    pub new_vox_size_speced: bool,
    pub hsc: Option<[f64; 2]>,
    pub do_abs: bool,
    /// `--cp`: the points, whether in scanner coordinates.
    pub ctrpoints: Vec<MPoint>,
    pub cp_use_real_ras: i32,
    pub gridspace: [i32; 3],
    pub spherecenter: Option<[i32; 3]>,
    pub cubeedgemm: f64,
    pub colortablefile: Option<String>,
    pub debug: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            volid: None,
            volfmt: None,
            tempid: None,
            tempfmtid: 0,
            dim: [0; 4],
            res: [1.0, 1.0, 1.0, 2.0],
            cras: [0.0; 3],
            p0: None,
            cdircos: [1.0, 0.0, 0.0],
            rdircos: [0.0, 1.0, 0.0],
            sdircos: [0.0, 0.0, 1.0],
            pdfname: "gaussian".to_owned(),
            precision: None,
            mritype: 0,
            seed: -1,
            seedfile: None,
            fwhm: 0.0,
            gstd: 0.0,
            gmnnorm: 1,
            nframes: -1,
            tr: -1.0,
            delta_crsf: None,
            delta_value: 1.0,
            delta_off_value: 0.0,
            gausmean: 0.0,
            gausstd: 1.0,
            rescale: false,
            numdof: 2,
            dendof: 20,
            add_offset: false,
            offset_frame: 0,
            sum2file: None,
            no_output: false,
            boundingbox: Box3::default(),
            value_a: 1.0,
            value_b: 0.0,
            voxradius: -1.0,
            mmradius: -1.0,
            use_fft: false,
            spike_tp: -1,
            curv: None,
            res_speced: false,
            dim_speced: false,
            new_vox_size_speced: false,
            hsc: None,
            do_abs: false,
            ctrpoints: Vec::new(),
            cp_use_real_ras: 0,
            gridspace: [8, 8, 2],
            spherecenter: None,
            cubeedgemm: -1.0,
            colortablefile: None,
            debug: false,
        }
    }
}

/// `print_usage`, `exit(1)`.
pub fn usage_exit(g: &Globals, r: &mut Run) -> Fatal {
    print_usage(g, r);
    Fatal::Exit(1)
}

fn print_usage(g: &Globals, r: &mut Run) {
    let _ = write!(r.out, "USAGE: {} \n{USAGE}", g.progname);
}

/// An error of the program's own: its line on standard output, status 1.
pub fn fail(r: &mut Run, line: &str) -> Fatal {
    let _ = writeln!(r.out, "{line}");
    Fatal::Exit(1)
}

/// Something an option needs is missing (FS-1999): FreeSurfer's crash with `reproduce`, else
/// `ERROR: <what>` on standard error and status 1.
pub fn needs(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    g.notices.add(
        &FS_1999,
        format!("mri_volsynth: {what}: FreeSurfer crashes (status 139)"),
    );
    if g.notices.reproduce() {
        return r.crash();
    }
    let _ = writeln!(r.err, "ERROR: {what}");
    Fatal::Exit(1)
}

/// The numbers of an option's arguments: each that scans replaces its setting.
macro_rules! numbers {
    ($scan:ident, $g:expr, $to:expr, $v:expr) => {
        for (to, s) in $to.iter_mut().zip($v) {
            if let Some(x) = $scan($g, s) {
                *to = x;
            }
        }
    };
}

/// `isflag`: two dashes first.
fn is_flag(s: &str) -> bool {
    s.starts_with("--")
}

/// `parse_commandline`.
pub fn parse(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some(option) = rest.first().map(String::as_str) {
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", rest.len());
        }
        let v = &rest[1..];
        let used = one(g, r, &mut o, option, v)?;
        rest = v.get(used..).unwrap_or(&[]);
    }
    Ok(o)
}

/// How many arguments an option takes; 0 for an unknown one.
fn needed(option: &str) -> usize {
    match option {
        "--hsynth" | "--c_ras" | "--p0" | "--cdircos" | "--rdircos" | "--sdircos"
        | "--vox-size" | "--sphere-center" | "--grid" => 3,
        "--hsc" | "--curv" => 2,
        "--dim" | "--res" | "--delta-crsf" => 4,
        "--bb" => 6,
        "--sum2" | "--vol" | "--o" | "--temp" | "--template" | "--dim-surf" | "--nframes"
        | "--TR" | "--tr" | "--fwhm" | "--precision" | "--seed" | "--seedfile" | "--pdf"
        | "--dof-num" | "--val-a" | "--val-b" | "--radius" | "--vox-radius" | "--mm-radius"
        | "--dof-den" | "--dof" | "--gmean" | "--gstd" | "--cube" | "--delta-val"
        | "--delta-val-off" | "--spike" | "--cp" | "--ctab" => 1,
        _ => 0,
    }
}

/// One option with the arguments after it; how many it took.
fn one(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    option: &str,
    v: &[String],
) -> Result<usize, Fatal> {
    match option.to_ascii_lowercase().as_str() {
        "--help" => {
            print_usage(g, r);
            let _ = r.out.write_all(HELP.as_bytes());
            return Err(Fatal::Exit(1));
        }
        "--version" => {
            let _ = writeln!(r.out, "{}", get_version());
            return Err(Fatal::Exit(1));
        }
        "--debug" => o.debug = true,
        "--abs" => o.do_abs = true,
        "--nogmnnorm" => o.gmnnorm = 0,
        "--rescale" => o.rescale = true,
        "--norescale" => o.rescale = false,
        "--no-output" => o.no_output = true,
        "--fft" => o.use_fft = true,
        "--offset" => o.add_offset = true,
        "--offset-mid" => {
            o.add_offset = true;
            o.offset_frame = -1;
        }
        "--checker" => o.pdfname = "checker".to_owned(),
        _ => return with_values(g, r, o, option, v),
    }
    Ok(0)
}

fn with_values(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    option: &str,
    v: &[String],
) -> Result<usize, Fatal> {
    if matches!(option, "--temp" | "--template") && o.curv.is_some()
        || option == "--curv" && o.tempid.is_some()
    {
        return Err(fail(r, "ERROR: cannot use --temp and --curv"));
    }
    let n = needed(option);
    if v.len() < n {
        let s = if n == 1 { "" } else { "s" };
        let _ = writeln!(r.err, "ERROR: {option} flag needs {n} argument{s}");
        return Err(Fatal::Exit(-1));
    }
    let text = || v[0].clone();
    match option {
        "--hsc" => {
            let mut x = o.hsc.unwrap_or([0.0; 2]);
            numbers!(scan_lf, g, x, v);
            o.hsc = Some(x);
        }
        "--sum2" => {
            o.sum2file = Some(text());
            o.pdfname = "delta".to_owned();
            o.nframes = 1;
        }
        "--hsynth" => return Err(super::main::hsynth(g, r, v)?),
        "--vol" | "--o" => {
            o.volid = Some(text());
            if let Some(f) = v.get(1).filter(|s| !is_flag(s)) {
                o.volfmt = Some(f.clone());
                check_format(g, r, f)?;
                return Ok(2);
            }
        }
        "--temp" | "--template" => {
            o.tempid = Some(text());
            if let Some(f) = v.get(1).filter(|s| !is_flag(s)) {
                o.tempfmtid = check_format(g, r, f)?;
                return Ok(2);
            }
            o.tempfmtid = format_of(g, r, &v[0])?;
        }
        "--curv" => {
            let (subject, hemi) = (v[0].clone(), v[1].clone());
            let name = surface_file(g, r, &subject, &hemi, "thickness")?;
            o.curv = Some((subject, hemi));
            o.tempid = Some(name);
        }
        "--dim" => {
            numbers!(scan_d, g, o.dim, v);
            o.dim_speced = true;
        }
        "--dim-surf" => {
            let Some(surf) = read_surface(g, r, &v[0])? else {
                return Err(Fatal::Exit(1));
            };
            o.dim[..3].copy_from_slice(&[surf.nvertices, 1, 1]);
            if o.dim[3] == 0 {
                o.dim[3] = 1;
            }
            o.dim_speced = true;
        }
        "--nframes" => {
            if let Some(x) = scan_d(g, &v[0]) {
                o.nframes = x;
            }
            o.dim[3] = o.nframes;
        }
        "--TR" | "--tr" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.tr), v),
        "--res" => {
            numbers!(scan_f, g, o.res, v);
            o.res_speced = true;
        }
        "--vox-size" => {
            numbers!(scan_f, g, o.res[..3], v);
            o.res_speced = true;
            o.new_vox_size_speced = true;
            return Ok(vox_size_takes(g, v));
        }
        "--c_ras" => numbers!(scan_f, g, o.cras, v),
        "--p0" => {
            let mut p = o.p0.unwrap_or([0.0; 3]);
            numbers!(scan_f, g, p, v);
            o.p0 = Some(p);
        }
        "--cdircos" => numbers!(scan_f, g, o.cdircos, v),
        "--rdircos" => numbers!(scan_f, g, o.rdircos, v),
        "--sdircos" => numbers!(scan_f, g, o.sdircos, v),
        "--fwhm" => {
            if let Some(x) = scan_f(g, &v[0]) {
                o.fwhm = x;
            }
            // (log(256), the same double from glibc and correctly rounded)
            o.gstd = (f64::from(o.fwhm) / larmorx_core::math::log(256.0).sqrt()) as f32;
        }
        "--precision" => o.precision = Some(text()),
        "--seed" => {
            if let Some(x) = sscanf_i64(v[0].as_bytes()) {
                o.seed = x;
            }
        }
        "--seedfile" => o.seedfile = Some(text()),
        "--pdf" => o.pdfname = text(),
        "--bb" => {
            numbers!(scan_d, g, o.boundingbox.at, v);
            numbers!(scan_d, g, o.boundingbox.size, &v[3..]);
            o.pdfname = "boundingbox".to_owned();
        }
        "--dof-num" => numbers!(scan_d, g, std::slice::from_mut(&mut o.numdof), v),
        "--dof-den" | "--dof" => numbers!(scan_d, g, std::slice::from_mut(&mut o.dendof), v),
        "--val-a" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.value_a), v),
        "--val-b" => {
            if !v[0].starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
                return Err(fail(r, "ERROR: --val-b must be a number"));
            }
            numbers!(scan_lf, g, std::slice::from_mut(&mut o.value_b), v);
        }
        "--radius" | "--vox-radius" => {
            numbers!(scan_lf, g, std::slice::from_mut(&mut o.voxradius), v);
        }
        "--mm-radius" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.mmradius), v),
        "--sphere-center" => {
            let mut c = o.spherecenter.unwrap_or([0; 3]);
            numbers!(scan_d, g, c, v);
            o.spherecenter = Some(c);
        }
        "--gmean" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.gausmean), v),
        "--gstd" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.gausstd), v),
        "--grid" => {
            numbers!(scan_d, g, o.gridspace, v);
            o.pdfname = "grid".to_owned();
        }
        "--cube" => {
            numbers!(scan_lf, g, std::slice::from_mut(&mut o.cubeedgemm), v);
            o.pdfname = "cube".to_owned();
        }
        "--delta-crsf" => {
            let mut c = o.delta_crsf.unwrap_or([0; 4]);
            numbers!(scan_d, g, c, v);
            o.delta_crsf = Some(c);
        }
        "--delta-val" => numbers!(scan_lf, g, std::slice::from_mut(&mut o.delta_value), v),
        "--delta-val-off" => {
            numbers!(scan_lf, g, std::slice::from_mut(&mut o.delta_off_value), v);
        }
        "--spike" => numbers!(scan_d, g, std::slice::from_mut(&mut o.spike_tp), v),
        "--cp" => control_points(g, r, o, &v[0])?,
        "--ctab" => o.colortablefile = Some(text()),
        _ => {
            let _ = writeln!(r.err, "ERROR: Option {option} unknown");
            if option.len() >= 2 && option.starts_with('-') && !option.starts_with("--") {
                let _ = writeln!(r.err, "       Did you really mean -{option} ?");
            }
            return Err(Fatal::Exit(-1));
        }
    }
    Ok(n)
}

/// How many arguments `--vox-size` takes: FreeSurfer four (FS-1998); by default the three sizes,
/// and a fourth number for command lines written around it.
fn vox_size_takes(g: &mut Globals, v: &[String]) -> usize {
    let Some(next) = v.get(3) else {
        return 3;
    };
    if scan_f(g, next).is_some() && !is_flag(next) {
        return 4;
    }
    g.notices.add(
        &FS_1998,
        format!(
            "mri_volsynth --vox-size: FreeSurfer drops the argument after the three sizes ({next})"
        ),
    );
    if g.notices.reproduce() { 4 } else { 3 }
}

/// `--cp`: `MRIreadControlPoints` between its two lines (FS-2011).
fn control_points(g: &mut Globals, r: &mut Run, o: &mut Options, name: &str) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Reading control points from {name}");
    let mut info = ControlInfo {
        count: o.ctrpoints.len() as i32,
        use_real_ras: o.cp_use_real_ras,
    };
    let points = mri_read_control_points(g, r.env, r.out, r.err, r.dir, name, &mut info)?;
    let _ = writeln!(
        r.out,
        "nctrpoints = {}, UseRealRAS={}",
        info.count, info.use_real_ras
    );
    if points.is_none() {
        g.notices.add(
            &FS_2011,
            format!("mri_volsynth: the control points {name} did not read"),
        );
        if !g.notices.reproduce() {
            return Err(fail(
                r,
                &format!("ERROR: could not read control points from {name}"),
            ));
        }
    }
    o.ctrpoints = points.unwrap_or_default();
    o.cp_use_real_ras = info.use_real_ras;
    o.pdfname = "cp".to_owned();
    Ok(())
}

/// `sprintf(tmpstr, "%s/%s/surf/%s.<what>", getenv("SUBJECTS_DIR"), subject, hemi)`, a buffer of
/// 1,000 bytes (FS-2012).
fn surface_file(
    g: &mut Globals,
    r: &mut Run,
    subject: &str,
    hemi: &str,
    what: &str,
) -> Result<String, Fatal> {
    let sd = r
        .env
        .get("SUBJECTS_DIR")
        .map_or("(null)".to_owned(), |s| s.to_string_lossy().into_owned());
    let name = format!("{sd}/{subject}/surf/{hemi}.{what}");
    if name.len() >= 1000 {
        g.notices.add(
            &FS_2012,
            format!("mri_volsynth --curv: a name of {} bytes", name.len()),
        );
        if g.notices.reproduce() {
            return Err(r.overflow());
        }
    }
    Ok(name)
}

/// `MRISread`.
pub fn read_surface(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mris>, Fatal> {
    let dir = r.dir;
    let mut sg = SurfGlobals::default();
    readwrite::read(g, &mut sg, &mut r.io(), dir, name, true)
}

/// `checkfmt`: the format's number; an unknown one ends the program.
fn check_format(g: &mut Globals, r: &mut Run, f: &str) -> Result<i32, Fatal> {
    let id = string_to_type(g, f);
    if id == MRI_VOLUME_TYPE_UNKNOWN {
        return Err(fail(r, &format!("ERROR: format string {f} unrecognized")));
    }
    Ok(id)
}

/// `getfmtid`: the format a name says; an unknown one ends the program.
fn format_of(g: &mut Globals, r: &mut Run, name: &str) -> Result<i32, Fatal> {
    let id = mri_identify(g, r.dir, r.env, r.out, r.err, name)?;
    if id == MRI_VOLUME_TYPE_UNKNOWN {
        return Err(fail(
            r,
            &format!("ERROR: cannot determine format of {name}"),
        ));
    }
    Ok(id)
}

/// `check_options`; the surface `--curv` writes on.
pub fn check(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<Option<Mris>, Fatal> {
    if o.volid.is_none() && !o.no_output {
        return Err(fail(r, "A volume path must be supplied unless --no-output"));
    }
    if o.seed < 0 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        o.seed = now.as_secs() as i64 + i64::from(now.subsec_micros());
    }
    if let Some(f) = &o.seedfile {
        if let Err(e) = std::fs::write(resolve(r.dir, f), format!("{}\n", o.seed)) {
            if let Some(n) = log::errno_of(&e) {
                g.errno = n;
            }
            return Err(fail(r, &format!("ERROR: cannot open seed file {f}")));
        }
    }
    let mut surf = None;
    if let Some((subject, hemi)) = o.curv.clone() {
        if o.nframes > 1 {
            return Err(fail(
                r,
                "ERROR: cannot have more than 1 frame with curv output",
            ));
        }
        let name = surface_file(g, r, &subject, &hemi, "orig")?;
        let _ = writeln!(r.out, "Loading {name}");
        surf = read_surface(g, r, &name)?;
        if surf.is_none() {
            return Err(Fatal::Exit(1));
        }
    } else {
        match o.volid.clone() {
            Some(v) => {
                format_of(g, r, &v)?;
            }
            None => return Err(needs(g, r, "--no-output needs a volume path (--o) too")),
        }
    }
    if let Some(p) = &mut o.precision {
        p.make_ascii_lowercase();
        o.mritype = match p.as_str() {
            "uchar" => MRI_UCHAR,
            "short" => MRI_SHORT,
            "int" => MRI_INT,
            "float" => MRI_FLOAT,
            _ => return Err(fail(r, &format!("ERROR: precision {p} not supported"))),
        };
    }
    Ok(surf)
}

/// `dump_options`.
pub fn dump(g: &Globals, r: &mut Run, o: &Options) {
    let null = |s: &Option<String>| s.clone().unwrap_or_else(|| "(null)".to_owned());
    let f4 = |x: f32| cfmt::pad(&cfmt::f(f64::from(x), 4), 6);
    let floats = |x: &[f32]| x.iter().map(|&v| f4(v)).collect::<Vec<_>>().join(" ");
    let mut t = format!(
        "volid    {}\nvolfmt   {}\n",
        null(&o.volid),
        null(&o.volfmt)
    );
    match &o.tempid {
        None => {
            let [a, b, c, d] = o.dim;
            t += &format!("dim    {a:>3} {b:>3} {c:>3} {d:>3}\n");
            t += &format!("res      {}\n", floats(&o.res));
            t += &format!("c_ras    {}\n", floats(&o.cras));
            t += &format!("col   dircos  {}\n", floats(&o.cdircos));
            t += &format!("row   dircos  {}\n", floats(&o.rdircos));
            t += &format!("slice dircos  {}\n", floats(&o.sdircos));
        }
        Some(name) => {
            t += &format!("Using {name} as template\n");
            if o.nframes > 0 {
                t += &format!("nframes = {}\n", o.nframes);
            }
        }
    }
    let g6 = |x: f32| cfmt::g(f64::from(x), 6);
    t += &format!("fwhm = {}, gstd  = {}\n", g6(o.fwhm), g6(o.gstd));
    t += &format!(
        "seed {}\npdf   {}\nSpikeTP {}\n",
        o.seed, o.pdfname, o.spike_tp
    );
    t += &format!(
        "DoCurv {}\nDoAbs  {}\nDiagnostic Level {}\n",
        i32::from(o.curv.is_some()),
        i32::from(o.do_abs),
        g.gdiag_no
    );
    let _ = r.out.write_all(t.as_bytes());
}
