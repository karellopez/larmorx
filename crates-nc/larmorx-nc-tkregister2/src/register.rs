// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! `tkregister2_cmdl`'s `main` and `Register` (`tkregister2.cpp`, the build without a window): the
//! program's entry point [`run`].
//!
//! The order of the original: the version options (`handleVersionOption`, FS-07); no argument: the
//! usage; `SUBJECTS_DIR` and `FREESURFER_HOME` must be set; the options and their checks
//! ([`crate::options`]); the settings, the version, the diagnostic level; the registration file read
//! when the registration comes from it; `--rot` and `--trans` (R = M R); the segmentation; the
//! `--fstal` files; the target and the movable found, identified and read, headers only; the
//! target's grid replaced by the 256^3, 1 mm coronal one when it has another (the matrix `Mtc`
//! between the two); the tkregister matrices printed; the registration computed (from the headers
//! with the matrix the options gave, from FSL's, through an intermediate volume), or the file's,
//! with the old tkregister's rounding corrected; the matrix, its determinant and the subject
//! printed; the files written ([`crate::write`]).
//!
//! All of it is on headers: neither volume's voxels are read.

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_1770, FS_1771, FS_1773, FS_1774, FS_1775, FS_1779, FS_1781, FS_1782, FS_1785,
};
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{
    matrix_determinant, matrix_identity, matrix_inverse, matrix_print,
};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_gca::regdat::transform_lta2_reg_dat;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::colortab::ctab_read_ascii;
use larmorx_freesurfer_io::fio::{fio_dir_is_writable, fio_file_exists_readable};
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, mri_identify};
use larmorx_freesurfer_io::mriio::{mri_read_header, mri_read_volume};
use larmorx_freesurfer_io::registerio::{
    FLT2INT_TKREG, Register, RegisterLta, regio_read_mincxfm, regio_read_register,
};
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_header};
use larmorx_freesurfer_mri::tkreg::{
    fix_tkreg, fsl2tkreg, tkreg_mtx, tkreg_mtx_from_vox2vox, xfm_crs2xyz_tkreg,
};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, xfm_crs2xyz};
use larmorx_freesurfer_volume::conform::mri_conformed_template;
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::orient::orientation_string_to_dircos;

use crate::options::{
    Options, check_options, dump_options, no_subjects_dir, parse_commandline, usage_exit,
};
use crate::write::write_reg;

/// The status of a crash (`SIGSEGV`) and of an abort (`SIGABRT`).
pub const SEGFAULT: i32 = 139;
pub const ABORT: i32 = 134;

/// The C library's buffer of a standard output that is not a terminal.
const STDOUT_BUFFER: usize = 4096;

/// Standard output as the C library buffers it: kept until the end, with what a crash would keep.
pub struct Stdout {
    buf: Vec<u8>,
    /// What was written out by the last flush (an explicit one, or a message of the C++ error
    /// stream, which is tied to the output).
    flushed: usize,
}

impl Write for Stdout {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.flushed = self.buf.len();
        Ok(())
    }
}

/// The program's name, streams, environment (its own copy: `--sd` sets a variable) and folder.
pub struct Run<'a, 'b> {
    /// `argv[0]`, as the usage prints it.
    pub name: &'a str,
    pub out: &'a mut Stdout,
    pub err: &'a mut dyn Write,
    pub env: Environment,
    pub dir: Option<&'b Path>,
    /// Whether the process's standard input may be read (`--fstal`'s question: FS-1785).
    pub stdin: bool,
}

/// The program's entry point: its original arguments (without the program's name), the settings, the
/// two streams; the exit status. The notices of the run follow on standard error (`larmorx: ...`).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_named(crate::NAME, args, settings, out, err)
}

/// [`run`] under the program's other name, `tkregister2`.
pub fn run_tkregister2(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    run_named("tkregister2", args, settings, out, err)
}

fn run_named(
    name: &str,
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut g = Globals::of(settings);
    g.stderr.read_write = system::stderr_read_write();
    let (env, dir) = (&settings.env, settings.dir.as_deref());
    let status = run_with(&mut g, name, args, env, dir, true, out, err);
    g.notices.print(err);
    status
}

/// [`run`] with the caller's state (`g`: its mode; its notices kept for the caller), the program's
/// name, the environment, the folder relative names start in and whether standard input may be read.
#[allow(clippy::too_many_arguments)]
pub fn run_with(
    g: &mut Globals,
    name: &str,
    args: &[String],
    env: &Environment,
    dir: Option<&Path>,
    stdin: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    // the conversions fs.io's readers and writers call in the crates above it
    larmorx_freesurfer_volume::image::register_io();
    larmorx_freesurfer_gca::register_io();
    let mut stdout = Stdout {
        buf: Vec::new(),
        flushed: 0,
    };
    let status = {
        let mut terr = log::TrackedErr::new(g, &mut *err);
        let mut r = Run {
            name,
            out: &mut stdout,
            err: &mut terr,
            env: env.clone(),
            dir,
            stdin,
        };
        match main(g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let crash = i32::from(status) == SEGFAULT || i32::from(status) == ABORT;
    let keep = if crash && g.notices.reproduce() {
        let more = (stdout.buf.len() - stdout.flushed) / STDOUT_BUFFER * STDOUT_BUFFER;
        stdout.flushed + more
    } else {
        stdout.buf.len()
    };
    let _ = out.write_all(&stdout.buf[..keep]);
    let _ = out.flush();
    status
}

/// FS-1782: a text of `len` bytes built into a buffer of `room` bytes: the official build checks the
/// copy and aborts (`*** buffer overflow detected ***: terminated`, status 134: `reproduce`); by
/// default the whole text is used.
pub fn fixed_buffer(
    g: &mut Globals,
    r: &mut Run,
    len: usize,
    room: usize,
    what: &str,
) -> Result<(), Fatal> {
    if len < room {
        return Ok(());
    }
    g.notices.add(
        &FS_1782,
        format!(
            "{what} of {len} bytes: FreeSurfer's buffer holds {}",
            room - 1
        ),
    );
    if g.notices.reproduce() {
        let _ = r
            .err
            .write_all(b"*** buffer overflow detected ***: terminated\n");
        return Err(Fatal::Exit(ABORT));
    }
    Ok(())
}

/// `snprintf` into a buffer of `room` bytes, which cuts a longer text and says so on the C++ error
/// stream (`Register: Truncation on line <n>`): with `reproduce`; by default the whole text (FS-1782).
fn cut(g: &mut Globals, r: &mut Run, text: String, room: usize, line: u32) -> String {
    if text.len() < room {
        return text;
    }
    g.notices.add(
        &FS_1782,
        format!(
            "a name of {} bytes: FreeSurfer cuts it to {}",
            text.len(),
            room - 1
        ),
    );
    if !g.notices.reproduce() {
        return text;
    }
    let _ = r.out.flush();
    let _ = writeln!(r.err, "Register: Truncation on line {line}");
    String::from_utf8_lossy(&text.as_bytes()[..room - 1]).into_owned()
}

/// `MatrixPrint(stdout, m)` (`% 2.5f`), which ends with `fflush`.
pub fn print_matrix(g: &mut Globals, r: &mut Run, m: Option<&Matrix>) {
    let mut buf = Vec::new();
    matrix_print(g, Some(&mut buf), &mut std::io::sink(), r.err, m, 5);
    let _ = r.out.write_all(&buf);
    if m.is_some() {
        let _ = r.out.flush();
    }
}

/// `MatrixMultiply(a, b, NULL)`: the product, `None` for a null pointer (a null input ends the
/// program as `MatrixMultiply` does). FreeSurfer's products into one of their own inputs copy it
/// first: the same numbers.
pub fn mul(
    g: &mut Globals,
    r: &mut Run,
    a: Option<&Matrix>,
    b: Option<&Matrix>,
) -> Result<Option<Matrix>, Fatal> {
    Ok(matrix_multiply(g, r.out, r.err, a, b, None)?.into_new())
}

/// `MatrixInverse(m, NULL)`.
pub fn inverse(g: &mut Globals, r: &mut Run, m: Option<&Matrix>) -> Result<Option<Matrix>, Fatal> {
    Ok(matrix_inverse(g, r.out, r.err, m, None)?.into_new())
}

/// The `.lta` registrations of `--reg` (`LTAread`, `TransformLTA2RegDat`).
struct RegLta<'e>(&'e Environment);

impl RegisterLta for RegLta<'_> {
    fn lta_read(
        &mut self,
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        dir: Option<&Path>,
        name: &str,
    ) -> Result<Option<Lta>, Fatal> {
        let mut io = GcaLtaIo { env: self.0 };
        lta_read(g, out, err, dir, name, &mut io)
    }

    fn lta_to_reg_dat(
        &mut self,
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        lta: &mut Lta,
    ) -> Result<Option<Matrix>, Fatal> {
        transform_lta2_reg_dat(g, out, err, lta)
    }
}

/// A registration file: its status, and what it held.
fn read_register(g: &mut Globals, r: &mut Run, name: &str) -> Result<(i32, Register), Fatal> {
    let env = r.env.clone();
    let mut reg = Register::default();
    let st = regio_read_register(g, r.out, r.err, r.dir, name, &mut reg, &mut RegLta(&env))?;
    Ok((st, reg))
}

/// A volume's header (`MRIreadHeader(name, fmt)`).
fn header(g: &mut Globals, r: &mut Run, name: &str, fmt: i32) -> Result<Option<Mri>, Fatal> {
    let env = r.env.clone();
    mri_read_header(g, r.out, r.err, &env, r.dir, name, fmt)
}

/// What the reader of a header printed and left in `errno`, for the times FreeSurfer reads the same
/// file again (for a compressed volume each time is the whole file: its last lines stand behind the
/// voxels).
struct Said {
    out: Vec<u8>,
    err: Vec<u8>,
    errno: i32,
}

/// Writes to the run's stream and keeps a copy.
struct Tee<'a>(&'a mut dyn Write, Vec<u8>);

impl Write for Tee<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.1.extend_from_slice(b);
        self.0.write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Said {
    /// [`header`], with what it said.
    fn read(
        g: &mut Globals,
        r: &mut Run,
        name: &str,
        fmt: i32,
    ) -> Result<Option<(Mri, Said)>, Fatal> {
        let env = r.env.clone();
        let mut out = Tee(&mut *r.out, Vec::new());
        let mut err = Tee(&mut *r.err, Vec::new());
        let m = mri_read_header(g, &mut out, &mut err, &env, r.dir, name, fmt)?;
        let (out, err) = (out.1, err.1);
        let errno = g.errno;
        Ok(m.map(|m| (m, Said { out, err, errno })))
    }

    /// What reading the file again prints.
    fn again(&self, g: &mut Globals, r: &mut Run) {
        let _ = r.out.write_all(&self.out);
        let _ = r.err.write_all(&self.err);
        g.errno = self.errno;
    }
}

/// `MRIisConformant(vol)`: 256^3 voxels of 1 mm, columns to the left, rows down, slices forward (each
/// number within 0.001).
fn is_conformant(v: &VolGeom) -> bool {
    // the original asks for each number whether it is too far: a NaN is not
    let far = |x: f32, to: f64| (f64::from(x) - to).abs() > 0.001;
    let ok = |x: f32, to: f64| !far(x, to);
    ok(v.xsize, 1.0)
        && ok(v.ysize, 1.0)
        && ok(v.zsize, 1.0)
        && ok(v.x_r, -1.0)
        && ok(v.x_a, 0.0)
        && ok(v.x_s, 0.0)
        && ok(v.y_r, 0.0)
        && ok(v.y_a, 0.0)
        && ok(v.y_s, -1.0)
        && ok(v.z_r, 0.0)
        && ok(v.z_a, 1.0)
        && ok(v.z_s, 0.0)
        && (v.width, v.depth, v.height) == (256, 256, 256)
}

/// What the files are written from: the globals `Register` leaves.
pub struct State {
    pub mov: VolGeom,
    /// `targ_vol0`: the target with its own grid, the outputs' destination.
    pub targ0: VolGeom,
    /// The target as it was read, before `--fstal` moved its centre (FS-1776).
    pub targ_read: VolGeom,
    /// `RegMat`, on the conformed grid; `Mtc`, from the target's own tkregister coordinates to it.
    pub reg: Matrix,
    pub mtc: Matrix,
    /// `ps_2`, `st_2`: the movable's voxel sizes in the registration's file.
    pub ps_2: f64,
    pub st_2: f64,
    /// `--fstal`: the `talairach.xfm`, and `invMcras0`.
    pub tal: Talairach,
    pub inv_mcras0: Option<Matrix>,
}

/// The subject's `talairach.xfm`: its path (`talxfmfile`), its second line (`xfmfileinfo`), its
/// matrix (nothing but with `--fstal`).
#[derive(Default)]
pub struct Talairach {
    pub file: String,
    pub info: Option<Vec<u8>>,
    pub m: Option<Matrix>,
}

/// `--rot`, `--trans`: `R = M R`, printed.
fn rotate_translate(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    reg: Option<Matrix>,
) -> Result<Option<Matrix>, Fatal> {
    let mut reg = reg;
    let lf = |x: f64| cfmt::f(x, 6);
    if let Some(m) = &o.mrot {
        let _ = writeln!(r.out, "Applying rotation matrix (R=M*R)");
        let _ = writeln!(r.out, "Current Reg Matrix is:");
        print_matrix(g, r, reg.as_ref());
        let deg = o.angles.map(|a| lf(a * 180.0 / std::f64::consts::PI));
        let _ = writeln!(r.out, "  Angles (deg): {} {} {}", deg[0], deg[1], deg[2]);
        let rad = o.angles.map(lf);
        let _ = writeln!(r.out, "  Angles (rad): {} {} {}", rad[0], rad[1], rad[2]);
        let _ = writeln!(r.out, "  Rotation matrix:");
        print_matrix(g, r, Some(m));
        reg = mul(g, r, Some(m), reg.as_ref())?;
    }
    if let Some(m) = &o.mtrans {
        let _ = writeln!(r.out, "Applying translation matrix (R=M*R)");
        let _ = writeln!(r.out, "Current Reg Matrix is:");
        print_matrix(g, r, reg.as_ref());
        let t = o.xyztrans.map(lf);
        let _ = writeln!(r.out, "  Trans (mm): {} {} {}", t[0], t[1], t[2]);
        let _ = writeln!(r.out, "  Translation matrix:");
        print_matrix(g, r, Some(m));
        reg = mul(g, r, Some(m), reg.as_ref())?;
    }
    Ok(reg)
}

/// The segmentation (`--seg`, `--aseg`, `--aparc+aseg`, `--wmparc`), which only the window would show:
/// its colour table and its voxels are read (a file that does not read ends the program); its
/// boundary, which FreeSurfer computes here and never uses, is left out.
fn segmentation(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    for (on, name) in [
        (o.do_aseg, "aseg"),
        (o.do_aparc_aseg, "aparc+aseg"),
        (o.do_wmparc, "wmparc"),
    ] {
        if on {
            let f = format!("{}/{}/mri/{name}.mgz", o.subjects_dir(r)?, o.subject());
            fixed_buffer(g, r, f.len(), 2000, "the segmentation's name")?;
            o.seg_vol_id = Some(f);
        }
    }
    let Some(seg) = o.seg_vol_id.clone() else {
        return Ok(());
    };
    // the table's colours are used by the window alone
    if let Some(home) = &o.freesurferhome {
        let ctab = format!("{home}/FreeSurferColorLUT.txt");
        fixed_buffer(g, r, ctab.len(), 1000, "the colour table's name")?;
        ctab_read_ascii(g, r.out, r.err, r.dir, &ctab);
    }
    let env = r.env.clone();
    if mri_read_volume(g, r.out, r.err, &env, r.dir, &seg)?.is_none() {
        return Err(Fatal::Exit(1));
    }
    let _ = r
        .out
        .write_all(b" \n \n \nComputing seg boundary  ...  done\n \n \n \n");
    o.fscale_2 = 1.0;
    Ok(())
}

/// The full path of the target: `SUBJECTS_DIR/<subject>/mri/<name>.mgz`, else without the ending; or
/// the name as given.
fn target_path(g: &mut Globals, r: &mut Run, o: &Options) -> Result<String, Fatal> {
    let id = o.targ_vol_id.clone().unwrap_or_default();
    if !o.fstarg {
        fixed_buffer(g, r, id.len(), 1001, "the target's name")?;
        // a name that fills the buffer, without room for its end: FreeSurfer reads on into the
        // memory behind it, and finds no such file
        let unended = id.len() == 1000;
        if unended {
            g.notices.add(
                &FS_1782,
                "the target's name of 1000 bytes: FreeSurfer's buffer holds 999",
            );
        }
        if (unended && g.notices.reproduce()) || fio_file_exists_readable(g, r.dir, &id) == 0 {
            let _ = writeln!(r.out, "ERROR: could not find {id}");
            return Err(Fatal::Exit(1));
        }
        return Ok(id);
    }
    let base = format!("{}/{}/mri/{id}", o.subjects_dir(r)?, o.subject());
    let mut path = cut(g, r, format!("{base}.mgz"), 1000, 612);
    if fio_file_exists_readable(g, r.dir, &path) == 0 {
        path = cut(g, r, base, 1000, 618);
        if fio_file_exists_readable(g, r.dir, &path) == 0 {
            let _ = writeln!(
                r.out,
                "ERROR: could not find {id} as either mgz or COR\n{path}"
            );
            return Err(Fatal::Exit(1));
        }
    }
    Ok(path)
}

/// `--fstal`: the subject's `talairach.xfm` read, the atlas as the movable. The registration matrix.
fn read_talairach(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<Talairach, Fatal> {
    let base = format!("{}/{}/mri/transforms", o.subjects_dir(r)?, o.subject());
    let dir = cut(g, r, base, 2000, 567);
    let file = cut(g, r, format!("{dir}/{}", o.talxfmname), 2000, 571);
    if fio_dir_is_writable(g, r.dir, &dir, 0) == 0 {
        let _ = write!(
            r.out,
            "\n\nWARNING: cannot write to {dir}.\nYou will not be able to save any edits.\nHit \
             Enter to continue: "
        );
        g.notices.add(
            &FS_1785,
            "--fstal with a folder that cannot be written: FreeSurfer waits for a character of standard input",
        );
        if g.notices.reproduce() && r.stdin {
            let _ = std::io::Read::read(&mut std::io::stdin().lock(), &mut [0u8; 1]);
        }
        let _ = writeln!(r.out, " ... continuing\n");
    }
    let x = regio_read_mincxfm(g, r.out, r.err, r.dir, &file, true)?;
    if x.status != 0 {
        return Err(Fatal::Exit(1));
    }
    let _ = writeln!(r.out, "{} ---------------------", o.talxfmname);
    print_matrix(g, r, x.r.as_ref());
    let atlas = o.installed(r, &format!("average/{}", o.fstaltarg))?;
    fixed_buffer(g, r, atlas.len(), 2000, "the atlas's name")?;
    o.mov_vol_id = Some(atlas);
    Ok(Talairach {
        file,
        info: x.fileinfo,
        m: x.r,
    })
}

/// The type `MRIreadHeader` is given: `--targ`'s and `--mov`'s second argument, else `mri_identify`'s.
fn identify(g: &mut Globals, r: &mut Run, name: &str, fmt: i32) -> Result<i32, Fatal> {
    if fmt != MRI_VOLUME_TYPE_UNKNOWN {
        return Ok(fmt);
    }
    let env = r.env.clone();
    let id = mri_identify(g, r.dir, &env, r.out, r.err, name)?;
    if id == MRI_VOLUME_TYPE_UNKNOWN {
        let _ = writeln!(r.out, "ERROR: cannot determine type of {name}");
        return Err(Fatal::Exit(1));
    }
    Ok(id)
}

/// The 256^3, 1 mm coronal grid at the target's centre (`mritmp` of `MRIallocSequence`: FreeSurfer
/// allocates its voxels too, and never uses them).
fn cor_grid(g: &mut Globals, r: &mut Run, targ: &VolGeom) -> Result<Mri, Fatal> {
    let mut m = mri_alloc_header(g, r.out, r.err, 256, 256, 256, MRI_FLOAT, 1)?;
    let v = &mut m.vg;
    (v.xsize, v.ysize, v.zsize) = (1.0, 1.0, 1.0);
    (v.x_r, v.x_a, v.x_s) = (-1.0, 0.0, 0.0);
    (v.y_r, v.y_a, v.y_s) = (0.0, 0.0, -1.0);
    (v.z_r, v.z_a, v.z_s) = (0.0, 1.0, 0.0);
    (v.c_r, v.c_a, v.c_s) = (targ.c_r, targ.c_a, targ.c_s);
    Ok(m)
}

/// `--targ-orientation`, `--mov-orientation`: the volume's direction cosines replaced.
fn set_orientation(g: &mut Globals, r: &mut Run, m: &mut Mri, what: &str, ostr: &str) {
    let _ = writeln!(r.out, "Setting {what} orientation to {ostr}");
    orientation_string_to_dircos(g, r.out, m, ostr.as_bytes());
}

/// `main` and `Register`. `Ok` is status 0.
fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(r.name.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env = r.env.clone();
    let (nargs, argv) = handle_version_option(g, &env, r.out, &argv, "tkregister2");
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = r.name.to_owned();
    diag_init(g, &env, r.out);
    let args = &argv[1..];
    if args.is_empty() {
        return Err(usage_exit(r));
    }
    let var = |r: &Run, n: &str| r.env.get(n).map(|v| v.to_string_lossy().into_owned());
    let subjectsdir = var(r, "SUBJECTS_DIR");
    if subjectsdir.is_none() {
        // by default --sd may give it
        let given = args.iter().any(|a| a == "--sd");
        if given {
            g.notices.add(
                &FS_1770,
                "--sd without SUBJECTS_DIR in the environment: FreeSurfer stops before it reads the option",
            );
        }
        if !given || g.notices.reproduce() {
            return Err(no_subjects_dir(r));
        }
    }
    // FS-2023: by default only the options that read a file of FreeSurfer's installation need it
    let home = var(r, "FREESURFER_HOME");
    if home.is_none() && g.notices.reproduce() {
        let _ = writeln!(r.out, "ERROR: FREESURFER_HOME undefined. ");
        return Err(Fatal::Exit(1));
    }
    let mut o = Options::new(subjectsdir, home);
    parse_commandline(g, r, &mut o, args)?;
    if o.subjectsdir.is_none() {
        return Err(no_subjects_dir(r));
    }
    check_options(r, &mut o)?;
    dump_options(r, &o);
    let _ = writeln!(r.out, "{}", get_version());
    let _ = writeln!(r.out, "Diagnostic Level {}", g.gdiag_no);
    let st = register(g, r, &mut o)?;
    write_reg(g, r, &mut o, &st)
}

/// `Register` after its options: the registration.
fn register(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<State, Fatal> {
    let (mut ps_2, mut st_2) = (0.0, 0.0);
    let mut float2int = 0;
    let mut reg: Option<Matrix> = None;
    let from_file = !o.mkheaderreg
        && o.fslregfname.is_none()
        && !o.fstal
        && o.int_vol_id.is_none()
        && !o.identityreg
        && !o.ltafname;
    if from_file {
        let name = o.regfname.clone().unwrap_or_default();
        let (st, file) = read_register(g, r, &name)?;
        if st != 0 {
            let _ = writeln!(r.out, "ERROR: reading {name}");
            return Err(Fatal::Exit(1));
        }
        ps_2 = f64::from(file.inplaneres);
        st_2 = f64::from(file.betplaneres);
        if o.fscale_2 == 0.0 {
            o.fscale_2 = f64::from(file.intensity);
        }
        if !o.subjectid_override {
            let s = file.subject.unwrap_or_default();
            fixed_buffer(g, r, s.len(), 1000, "the subject's name")?;
            o.subjectid = s;
        }
        float2int = file.float2int;
        reg = file.r;
        let _ = writeln!(r.out, "---- Input registration matrix --------");
        print_matrix(g, r, reg.as_ref());
        let _ = writeln!(r.out, "float2int = {float2int}");
        let _ = writeln!(r.out, "---------------------------------------");
    }
    if o.identityreg {
        reg = matrix_identity(g, r.out, r.err, 4, None)?.into_new();
    }
    // FS-1771: FreeSurfer applies --rot and --trans here, before the registration exists unless it
    // comes from a file or is the identity, and then ends with an error (or, with --identity and
    // another source, turns the identity, which the other source then replaces)
    let mut late = o.mrot.is_some() || o.mtrans.is_some();
    if late {
        let other = o.mkheaderreg || o.fslregfname.is_some() || o.int_vol_id.is_some() || o.fstal;
        let used = reg.is_some() && !other;
        if !used {
            g.notices.add(
                &FS_1771,
                "--rot, --trans with a registration computed later: FreeSurfer applies them before it exists",
            );
        }
        if used || g.notices.reproduce() {
            reg = rotate_translate(g, r, o, reg)?;
            late = false;
        }
    }
    segmentation(g, r, o)?;
    let mut tal = Talairach::default();
    if o.fstal {
        tal = read_talairach(g, r, o)?;
        reg = tal.m.clone();
        (ps_2, st_2) = (1.0, 1.0);
    }
    let targ_path = target_path(g, r, o)?;
    let targ_fmt = identify(g, r, &targ_path, o.targ_vol_fmt)?;
    let mov_name = o.mov_vol_id.clone().unwrap_or_default();
    let mov_fmt = identify(g, r, &mov_name, o.mov_vol_fmt)?;
    // both volumes must read; FreeSurfer reads the headers again below (the readers' messages come
    // twice)
    let held = |g: &mut Globals, r: &mut Run, name: &str, fmt: i32| {
        Said::read(g, r, name, fmt)?.ok_or_else(|| {
            let _ = writeln!(r.out, "ERROR: could not read {name} as {fmt}");
            Fatal::Exit(1)
        })
    };
    let (mut targ, targ_said) = held(g, r, &targ_path, targ_fmt)?;
    let (mut mov, mov_said) = held(g, r, &mov_name, mov_fmt)?;
    let _ = writeln!(r.out, "INFO: loading target {targ_path}");
    targ_said.again(g, r);
    let as_read = targ.vg.clone();
    if o.conform_target {
        conform_target(g, r, &mut targ)?;
    }
    let centre = (targ.vg.c_r, targ.vg.c_a, targ.vg.c_s);
    let mut inv_mcras0 = None;
    if o.fstal && o.zero_cras {
        let _ = writeln!(r.out, "Zeroing CRAS of target");
        let starg = xfm_crs2xyz(g, r.out, r.err, &targ.vg, 0, false)?;
        (targ.vg.c_r, targ.vg.c_a, targ.vg.c_s) = (0.0, 0.0, 0.0);
        let ctarg = xfm_crs2xyz(g, r.out, r.err, &targ.vg, 0, false)?;
        let inv_ctarg = inverse(g, r, Some(&ctarg))?;
        let mcras0 = mul(g, r, Some(&starg), inv_ctarg.as_ref())?;
        inv_mcras0 = inverse(g, r, mcras0.as_ref())?;
        reg = mul(g, r, reg.as_ref(), mcras0.as_ref())?;
        let _ = writeln!(r.out, "new xfm -----------------");
        print_matrix(g, r, reg.as_ref());
        let _ = writeln!(r.out, "---------------------");
    }
    if let Some(ostr) = o.targ_ostr.clone() {
        set_orientation(g, r, &mut targ, "targ", &ostr);
    }
    let mut targ_read = targ.vg.clone();
    (targ_read.c_r, targ_read.c_a, targ_read.c_s) = centre;
    let conformant = is_conformant(&targ.vg);
    let (targ0, mtc);
    if conformant {
        mtc = matrix_identity(g, r.out, r.err, 4, None)?.unwrap_new();
        targ0 = targ.vg.clone();
    } else {
        let _ = writeln!(
            r.out,
            "INFO: target does not conform to COR format, so I'm going to\nreslice to COR. This \
             will not affect the final registration."
        );
        let cor = cor_grid(g, r, &targ.vg)?;
        mtc = to_cor(g, r, &targ.vg, &cor.vg)?;
        let oriented = targ.vg.clone();
        targ = cor;
        targ_said.again(g, r);
        targ0 = own_geometry(g, o, as_read, &oriented);
    }
    let inv_mtc = inverse(g, r, Some(&mtc))?;

    // the matrices of the window's display: the tkregister ones, or with --fstal the volumes' own
    let shown = |g: &mut Globals, r: &mut Run, v: &VolGeom| {
        if !o.fstal || !o.fixxfm {
            xfm_crs2xyz_tkreg(g, r.out, r.err, v)
        } else {
            xfm_crs2xyz(g, r.out, r.err, v, 0, false)
        }
    };
    let ttarg = shown(g, r, &targ.vg)?;
    inverse(g, r, Some(&ttarg))?;
    let _ = writeln!(r.out, "Ttarg: --------------------");
    print_matrix(g, r, Some(&ttarg));
    let _ = writeln!(r.out, "INFO: loading movable {mov_name}");
    mov_said.again(g, r);
    if let Some(ostr) = &o.mov_ostr {
        set_orientation(g, r, &mut mov, "mov", ostr);
    }
    let tmov = shown(g, r, &mov.vg)?;
    inverse(g, r, Some(&tmov))?;
    let _ = writeln!(r.out, "Tmov: --------------------");
    print_matrix(g, r, Some(&tmov));

    let _ = writeln!(
        r.out,
        "mkheaderreg = {}, float2int = {float2int}",
        i32::from(o.mkheaderreg)
    );
    // a matrix on the target's own grid, brought to the conformed one (a conformed target: as it is)
    if o.mkheaderreg {
        let _ = writeln!(
            r.out,
            "Computing reg from header (and possibly input matrix)"
        );
        reg = match &o.vox2vox {
            None => {
                let mut m = tkreg_mtx(g, r.out, r.err, &targ.vg, &mov.vg, o.xfm.as_ref())?;
                if o.mkheaderreg_center {
                    for i in 1..=3 {
                        m.set_relt(i, 4, 0.0);
                    }
                }
                Some(m)
            }
            Some(v) => {
                let own = !conformant
                    && corrected(
                        g,
                        &FS_1774,
                        "--vox2vox with a target of another grid than 256^3 of 1 mm: FreeSurfer takes the matrix as one of the resliced target's voxels",
                    );
                let from = if own { &targ0 } else { &targ.vg };
                let m = tkreg_mtx_from_vox2vox(g, r.out, r.err, from, &mov.vg, Some(v))?;
                if own {
                    mul(g, r, m.as_ref(), inv_mtc.as_ref())?
                } else {
                    m
                }
            }
        };
    } else if o.fslregfname.is_some() {
        let env = r.env.clone();
        let fsl = o.fsl_reg_mat.as_ref();
        let m = fsl2tkreg(g, r.out, r.err, &env, &targ0, &mov.vg, fsl)?;
        reg = mul(g, r, m.as_ref(), inv_mtc.as_ref())?;
    } else if let Some(int_vol) = o.int_vol_id.clone() {
        let _ = writeln!(r.out, "Creating reg from intermediate");
        let Some(int) = header(g, r, &int_vol, MRI_VOLUME_TYPE_UNKNOWN)? else {
            let _ = writeln!(r.out, "ERROR: reading intermediate volume {int_vol}");
            return Err(Fatal::Exit(1));
        };
        let name = o.int_regfname.clone().unwrap_or_default();
        let (st, file) = read_register(g, r, &name)?;
        if st != 0 {
            let _ = writeln!(r.out, "ERROR: reading intermediate registration {name}");
            return Err(Fatal::Exit(1));
        }
        let int2mov = tkreg_mtx(g, r.out, r.err, &int.vg, &mov.vg, None)?;
        reg = mul(g, r, Some(&int2mov), file.r.as_ref())?;
        if o.fscale_2 == 0.0 {
            o.fscale_2 = f64::from(file.intensity);
        }
        if !same_matrix(&mtc, None)
            && corrected(
                g,
                &FS_1773,
                "--int with a target of another orientation than a conformed one: FreeSurfer takes the registration as one of the resliced target",
            )
        {
            reg = mul(g, r, reg.as_ref(), inv_mtc.as_ref())?;
        }
    } else {
        reg = mul(g, r, reg.as_ref(), inv_mtc.as_ref())?;
        if float2int == FLT2INT_TKREG {
            if o.fixtkreg {
                let _ = writeln!(r.out, "INFO: making tkreg matrix compatible with round");
                reg = fix_tkreg(g, r.out, r.err, &mov.vg, reg.as_ref())?;
                let _ = writeln!(r.out, "---- New registration matrix --------");
                print_matrix(g, r, reg.as_ref());
                let _ = writeln!(r.out, "---------------------------------------");
            } else {
                let _ = r.out.write_all(
                    b"INFO: this registration matrix was created using\n      the old float2int truncation method and you\n      have chosen not to fix it (--nofix), so\n      the registration may be shifted.\n",
                );
            }
        }
    }
    if late {
        reg = rotate_translate(g, r, o, reg)?;
    }
    if o.mkheaderreg || o.fslregfname.is_some() || o.identityreg || o.ltafname {
        let _ = writeln!(r.out, "---- Input registration matrix (computed) --------");
        print_matrix(g, r, reg.as_ref());
        let _ = writeln!(r.out, "---------------------------------------");
        (ps_2, st_2) = (f64::from(mov.vg.xsize), f64::from(mov.vg.zsize));
        if o.fscale_2 == 0.0 {
            o.fscale_2 = 0.15;
        }
    }
    let Some(reg) = reg else {
        // no path leads here: every product of 4 x 4 matrices is one
        log::error_exit(g, r.err, log::ERROR_BADPARM, "no registration matrix")?;
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "---- Input registration matrix --------");
    print_matrix(g, r, Some(&reg));
    let det = matrix_determinant(g, r.err, &reg);
    let _ = writeln!(r.out, "Determinant {}", cfmt::g(f64::from(det), 6));
    if let Some(f) = o.det_file.clone() {
        det_file(g, r, &f, &reg)?;
    }
    let _ = r.out.write_all(b"subject = ");
    let _ = r.out.write_all(&o.subjectid);
    let _ = writeln!(r.out);
    Ok(State {
        mov: mov.vg.clone(),
        targ0,
        targ_read,
        reg,
        mtc,
        ps_2,
        st_2,
        tal,
        inv_mcras0,
    })
}

/// Whether two registrations are the same but for the rounding of the products that made them (each
/// number within 0.001; `None`: the identity): where FreeSurfer's is right its own bits are kept.
pub fn same_matrix(a: &Matrix, b: Option<&Matrix>) -> bool {
    (1..=4).all(|i| {
        (1..=4).all(|j| {
            let to = b.map_or(if i == j { 1.0 } else { 0.0 }, |b| b.relt(i, j));
            (f64::from(a.relt(i, j)) - f64::from(to)).abs() < 0.001
        })
    })
}

/// FS-1773, FS-1774: noted; whether the default corrects it.
fn corrected(g: &mut Globals, d: &'static larmorx_core::defects::Defect, what: &str) -> bool {
    g.notices.add(d, what);
    g.notices.fix()
}

/// `--conf-targ` (FS-1779): the build without a window reads headers only and never conforms the
/// target; by default its geometry becomes the conformed one (`MRIconform`'s: 256^3, 1 mm).
fn conform_target(g: &mut Globals, r: &mut Run, targ: &mut Mri) -> Result<(), Fatal> {
    if is_conformant(&targ.vg) {
        return Ok(());
    }
    g.notices.add(
        &FS_1779,
        "--conf-targ: FreeSurfer's build without a window does not conform the target",
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.out, "Conforming target");
    let mut m = mri_conformed_template(g, r.out, r.err, targ, 256, 1.0, false)?;
    m.vg.fname = targ.vg.fname.clone();
    *targ = m;
    Ok(())
}

/// `Mtc = Ttargcor inv(Dtargcor) Dtarg inv(Ttarg)`: the target's own tkregister coordinates to those
/// of the conformed grid.
fn to_cor(g: &mut Globals, r: &mut Run, targ: &VolGeom, cor: &VolGeom) -> Result<Matrix, Fatal> {
    let ttarg = xfm_crs2xyz_tkreg(g, r.out, r.err, targ)?;
    let inv_ttarg = inverse(g, r, Some(&ttarg))?;
    let ttargcor = xfm_crs2xyz_tkreg(g, r.out, r.err, cor)?;
    let dtargcor = xfm_crs2xyz(g, r.out, r.err, cor, 0, false)?;
    let dtarg = xfm_crs2xyz(g, r.out, r.err, targ, 0, false)?;
    let inv_dtarg = inverse(g, r, Some(&dtarg))?;
    // Vt2s, for the reslicing of the voxels (not read here); it ends the program for a target whose
    // matrix has no inverse
    mul(g, r, inv_dtarg.as_ref(), Some(&dtargcor))?;
    inverse(g, r, Some(&ttargcor))?;
    let inv_dtargcor = inverse(g, r, Some(&dtargcor))?;
    let m = mul(g, r, Some(&ttargcor), inv_dtargcor.as_ref())?;
    let m = mul(g, r, m.as_ref(), Some(&dtarg))?;
    let m = mul(g, r, m.as_ref(), inv_ttarg.as_ref())?;
    Ok(m.expect("4 x 4 matrices"))
}

/// `targ_vol0`: the geometry of a target that is not conformed, which FreeSurfer reads from its file
/// once more. FS-1775: what was changed since (`--targ-orientation`; `--fstal`'s centre, undone when
/// the files are written) is lost; by default the orientation is kept.
fn own_geometry(g: &mut Globals, o: &Options, as_read: VolGeom, oriented: &VolGeom) -> VolGeom {
    let mut own = as_read;
    if let Some(ostr) = &o.targ_ostr {
        g.notices.add(
            &FS_1775,
            format!("--targ-orientation {ostr}: FreeSurfer forgets it in the outputs' geometry of the target"),
        );
        if g.notices.fix() {
            let v = oriented;
            (own.x_r, own.x_a, own.x_s) = (v.x_r, v.x_a, v.x_s);
            (own.y_r, own.y_a, own.y_s) = (v.y_r, v.y_a, v.y_s);
            (own.z_r, own.z_a, own.z_s) = (v.z_r, v.z_a, v.z_s);
        }
    }
    own
}

/// `--det <file>`: the determinant (`%lf`). FS-1781: a file that cannot be created: FreeSurfer writes
/// to a null stream and crashes; by default an error, status 1.
fn det_file(g: &mut Globals, r: &mut Run, f: &str, reg: &Matrix) -> Result<(), Fatal> {
    match CFile::open(r.dir, f, "w") {
        Ok(mut fp) => {
            let det = matrix_determinant(g, r.err, reg);
            fp.put_bytes(format!("{}\n", cfmt::f(f64::from(det), 6)).as_bytes());
            fp.close();
            Ok(())
        }
        Err(e) => {
            g.errno = e;
            Err(null_stream(g, r, f))
        }
    }
}

/// FS-1781: an output `fopen` could not create, written to all the same.
pub fn null_stream(g: &mut Globals, r: &mut Run, f: &str) -> Fatal {
    g.notices.add(
        &FS_1781,
        format!("{f} cannot be created: FreeSurfer writes to a null stream and crashes"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "ERROR: cannot open {f} for writing");
    Fatal::Exit(1)
}
