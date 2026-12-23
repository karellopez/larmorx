// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_diff [options] <volume 1> <volume 2>` (`mri_diff.cpp`): whether two volumes differ, by the
//! first of these that does: extent (status 101), voxel size (102), acquisition parameters (103),
//! geometry (104), precision (105), values (106), orientation (107); with `--no-exit-on-diff` all
//! of them, the last one's status; with `--diff-ctab` the colour tables too (202). Two morphs
//! (`.m3z`): their nodes and headers (201; [`super::morphs`]). `--log <file>`: the difference and
//! the run in a text file, which is not there when nothing differs.
//!
//! recon-all: `mri_diff --pix-only --ssd` (`mri_add_new_tp`).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-longitudinal.md`): FS-2088 (an
//! unwritten output: status 1 at the end), FS-2098 and FS-2100 ([`super::voxels`]), FS-2101 (a morph
//! that cannot be read).

use std::io::Write;

use larmorx_core::defects::FS_2088;
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::DIAG_INFO;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::{get_version, ver_cur_time_stamp, ver_user};
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::identify::{MGH_MORPH, mri_identify};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::ctab::ColorTable;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};
use larmorx_freesurfer_mri::vol_geom::{checkgeom, geomprint, xfm_crs2xyz};
use larmorx_freesurfer_volume::coords::dircos_to_orientation_string;

use super::options::{Options, parse, print_usage};
use super::{morphs, voxels};
use crate::cmdline::command_line;
use crate::program::{self, Run, print_matrix, start};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_diff";

/// The entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `%f`.
pub(super) fn pf(x: f64) -> String {
    fmt_f(x, 0, 6)
}

/// `%f` of a `float`.
pub(super) fn f32s(v: &[f32]) -> String {
    let v: Vec<String> = v.iter().map(|&x| pf(f64::from(x))).collect();
    v.join(" ")
}

/// `MRIwrite(m, name)`.
pub(super) fn write(
    g: &mut Globals,
    r: &mut Run,
    m: &mut Mri,
    name: &str,
) -> Result<i32, Fatal> {
    mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

/// `MRIwrite` whose error FreeSurfer's program does not look at (FS-2088): the comparison goes on,
/// and by default the program ends with status 1 ("errors encountered").
pub(super) fn output(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    m: &mut Mri,
    name: &str,
) -> Result<(), Fatal> {
    if write(g, r, m, name)? != 0 {
        g.notices.add(
            &FS_2088,
            format!("{NAME}: {name} is not written, and FreeSurfer's exit status does not say so"),
        );
        o.unwritten.set(true);
    }
    Ok(())
}

/// A small text file written (`fopen`, `fprintf`): FreeSurfer crashes when it does not open.
pub(super) fn text_file(
    g: &mut Globals,
    r: &mut Run,
    name: &str,
    text: &str,
) -> Result<(), Fatal> {
    if let Ok(mut fp) = CFile::open(r.dir, name, "w") {
        fp.put_bytes(text.as_bytes());
        fp.close();
        return Ok(());
    }
    g.notices.add(
        &FS_2088,
        format!("{NAME}: {name} cannot be written: FreeSurfer crashes there (status 139)"),
    );
    if g.notices.reproduce() {
        return Err(r.crash());
    }
    let _ = writeln!(r.out, "ERROR: could not open {name}");
    Err(Fatal::Exit(1))
}

/// What a run says of itself in the log.
struct Report {
    cwd: String,
    cmdline: String,
}

/// `dump_options(fp)`.
fn dump(g: &mut Globals, r: &Run, o: &Options, rep: &Report) -> String {
    let null = || "(null)".to_owned();
    let uts = system::uname(r.env);
    let (sysname, nodename, machine) =
        uts.map_or_else(Default::default, |u| (u.sysname, u.nodename, u.machine));
    let home = r
        .env
        .get("FREESURFER_HOME")
        .map_or_else(null, |v| v.to_string_lossy().into_owned());
    let stamp = ver_cur_time_stamp(g, r.env);
    let user = ver_user(g, r.env);
    let name = |n: &Option<String>| n.clone().unwrap_or_else(null);
    let on = i32::from;
    format!(
        "\n{}\n{}\nFREESURFER_HOME {home}\ncwd       {}\ncmdline   {}\ntimestamp {stamp}\nsysname   {sysname}\n\
         hostname  {nodename}\nmachine   {machine}\nuser      {user}\nv1        {}\nv2        {}\n\
         pixthresh {}\nresthresh {}\ngeothresh {}\ncheckres  {}\ncheckacq  {}\ncheckpix  {}\ncheckgeo  {}\n\
         checkori  {}\ncheckprec {}\nabsdiff   {}\ndiffabs   {}\ndiffpct   {}\nrss       {}\nssd       {}\n\
         rms       {}\nlogfile   {}\n",
        get_version(),
        g.progname,
        rep.cwd,
        rep.cmdline,
        name(&o.vol1),
        name(&o.vol2),
        pf(o.pixthresh),
        pf(o.resthresh),
        pf(o.geothresh),
        on(o.res),
        on(o.acq),
        on(o.pix),
        on(o.geo),
        on(o.ori),
        on(o.prec),
        on(o.abs_diff),
        on(o.diff_abs),
        on(o.diff_pct),
        on(o.rss),
        on(o.ssd),
        on(o.rms),
        name(&o.log),
    )
}

/// The difference in the log (`--log`): the run's description, then `text`.
fn log(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    rep: &Report,
    text: &[u8],
) -> Result<(), Fatal> {
    let Some(name) = &o.log else {
        return Ok(());
    };
    let Ok(mut fp) = CFile::open(r.dir, name, "w") else {
        let _ = writeln!(r.out, "ERROR: could not open {name}");
        return Err(Fatal::Exit(1));
    };
    fp.put_bytes(dump(g, r, o, rep).as_bytes());
    fp.put_bytes(text);
    fp.close();
    Ok(())
}

/// The status so far; `exit(status)` at a difference unless `--no-exit-on-diff`.
fn differs(o: &Options, status: &mut i32, code: i32) -> Result<(), Fatal> {
    *status = code;
    if o.exit_on_diff {
        return Err(Fatal::Exit(code));
    }
    Ok(())
}

/// `CheckGeo`: the vox2ras matrices, element by element (each one past the threshold reported, and
/// the log written again).
fn geometry(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    rep: &Report,
    a: &Mri,
    b: &Mri,
    status: &mut i32,
) -> Result<(), Fatal> {
    let m1 = xfm_crs2xyz(g, r.out, r.err, &a.vg, 0, false)?;
    let m2 = xfm_crs2xyz(g, r.out, r.err, &b.vg, 0, false)?;
    let pg = |x: f64| format_double("%g", x).unwrap_or_default();
    let debug = g.gdiag & DIAG_INFO != 0;
    if debug {
        let _ = writeln!(
            r.out,
            "[DEBUG] mri_diff CheckGeo: geometry check, thresh={} ...",
            pg(o.geothresh)
        );
        if checkgeom(g, r.out, r.err, &a.vg, &b.vg, o.geothresh, true)? {
            geomprint(r.out, &a.vg, Some("vol 1 xform:\n"));
            geomprint(r.out, &b.vg, Some("vol 2 xform:\n"));
        }
    }
    for row in 1..=4 {
        for col in 1..=4 {
            let diff = (f64::from(m1.relt(row, col)) - f64::from(m2.relt(row, col))).abs();
            if diff > o.geothresh {
                let _ = writeln!(
                    r.out,
                    "Volumes differ in geometry row={row} col={col} diff={} ({})",
                    pf(diff),
                    pg(diff)
                );
                if o.log.is_some() {
                    let mut t: Vec<u8> = b"v1 vox2ras ----------\n".to_vec();
                    matrix_print(g, Some(&mut t), &mut std::io::sink(), r.err, Some(&m1), 5);
                    t.extend_from_slice(b"v2 vox2ras ---------\n");
                    matrix_print(g, Some(&mut t), &mut std::io::sink(), r.err, Some(&m2), 5);
                    let _ = r.out.flush();
                    let _ = writeln!(
                        t,
                        "Volumes differ in geometry vox2ras r={row} c={col} {}",
                        pf(diff)
                    );
                    log(g, r, o, rep, &t)?;
                }
                *status = 104;
                if o.exit_on_diff {
                    if debug {
                        let _ = r.out.write_all(b"[DEBUG] mri_diff CheckGeo vox2ras1:\n");
                        print_matrix(g, r, Some(&m1), 10);
                        let _ = r.out.write_all(b"[DEBUG] mri_diff CheckGeo vox2ras2:\n");
                        print_matrix(g, r, Some(&m2), 10);
                    }
                    return Err(Fatal::Exit(104));
                }
            }
        }
    }
    Ok(())
}

/// `diff_colortable(ctab1, ctab2)`: how many entries differ in name or colour, or are in one only.
fn colour_tables(
    r: &mut Run,
    o: &Options,
    a: Option<&ColorTable>,
    b: Option<&ColorTable>,
) -> i32 {
    let (Some(a), Some(b)) = (a, b) else {
        let _ = r.out.write_all(b"[INFO] No colortables to diff\n");
        return 0;
    };
    let n = a.entries.len().min(b.entries.len());
    if a.entries.len() != b.entries.len() {
        let _ = writeln!(
            r.out,
            "[WARN] colortab number of entries ({} and {}) do not match. First {n} entries will be compared.",
            a.entries.len(),
            b.entries.len()
        );
    }
    let mut count = 0;
    for (k, (x, y)) in a.entries.iter().zip(&b.entries).enumerate() {
        match (x, y) {
            (None, None) => {}
            (Some(x), Some(y)) => {
                if x.name != y.name {
                    count += 1;
                    if o.verbose {
                        let _ = write!(
                            r.out,
                            "[INFO] differ at entry {k:5}, label name ("
                        );
                        let _ = r.out.write_all(&x.name);
                        let _ = r.out.write_all(b") vs (");
                        let _ = r.out.write_all(&y.name);
                        let _ = r.out.write_all(b")\n");
                    }
                } else if (x.ri, x.gi, x.bi, x.ai) != (y.ri, y.gi, y.bi, y.ai) {
                    count += 1;
                    if o.verbose {
                        let _ = write!(
                            r.out,
                            "[INFO] differ at entry {k:5}, RGBi ({}, {}, {}, {})\n{:35}({}, {}, {}, {})\n",
                            x.ri, x.gi, x.bi, x.ai, "", y.ri, y.gi, y.bi, y.ai
                        );
                    }
                }
            }
            (x, _) => {
                count += 1;
                if o.verbose {
                    let which = if x.is_none() { "1" } else { "2" };
                    let _ = writeln!(
                        r.out,
                        "[INFO] differ at entry {k:5}, colortable #{which} has no entry"
                    );
                }
            }
        }
    }
    count
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = start(g, r, NAME, args)?;
    let rep = Report {
        cwd: system::cwd(r.dir)
            .filter(|d| d.len() < 2000)
            .unwrap_or_default(),
        cmdline: command_line(g, &args),
    };
    if args.is_empty() {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    let o = parse(g, r, &args)?;
    let (Some(name1), Some(name2)) = (&o.vol1, &o.vol2) else {
        let k = if o.vol1.is_none() { 1 } else { 2 };
        let _ = writeln!(r.out, "ERROR: need to spec volume {k}");
        return Err(Fatal::Exit(1));
    };
    if o.check_opts_only {
        return Ok(());
    }
    let end = compare(g, r, &o, &rep, name1, name2);
    if o.unwritten.get() && g.notices.fix() {
        return Err(Fatal::Exit(1));
    }
    end
}

/// The comparison (`main` from its first line of output on).
fn compare(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    rep: &Report,
    name1: &str,
    name2: &str,
) -> Result<(), Fatal> {
    if o.debug {
        let text = dump(g, r, o, rep);
        let _ = r.out.write_all(text.as_bytes());
    }
    let _ = writeln!(r.out, "{}", rep.cmdline);
    if let Some(name) = &o.log {
        if fio_file_exists_readable(g, r.dir, name) != 0 {
            // (`unlink`, which leaves a folder)
            let _ = std::fs::remove_file(resolve(r.dir, name));
        }
        if fio_file_exists_readable(g, r.dir, name) != 0 {
            let _ = writeln!(r.out, "ERROR: could not delete {name}");
            return Err(Fatal::Exit(1));
        }
    }
    if mri_identify(g, r.dir, r.env, r.out, r.err, name1)? == MGH_MORPH {
        if mri_identify(g, r.dir, r.env, r.out, r.err, name2)? != MGH_MORPH {
            let _ = writeln!(
                r.out,
                "Input files {name1} and {name2} are different types"
            );
            return Err(Fatal::Exit(1));
        }
        let status = morphs::compare(g, r, o, name1, name2)?;
        return Err(Fatal::Exit(status));
    }
    let Some(a) = mri_read_volume(g, r.out, r.err, r.env, r.dir, name1)? else {
        return Err(Fatal::Exit(1));
    };
    let Some(b) = mri_read_volume(g, r.out, r.err, r.env, r.dir, name2)? else {
        return Err(Fatal::Exit(1));
    };
    let mut status = 0;
    let dims = |m: &Mri| [m.vg.width, m.vg.height, m.vg.depth, m.nframes];
    if dims(&a) != dims(&b) {
        let line = |k: i32, m: &Mri| {
            let [w, h, d, f] = dims(m);
            format!("v{k}dim {w} {h} {d} {f}\n")
        };
        let both = format!("{}{}", line(1, &a), line(2, &b));
        let _ = write!(r.out, "Volumes differ in dimension\n{both}");
        let text = format!("{both}Volumes differ in dimension\n");
        log(g, r, o, rep, text.as_bytes())?;
        return Err(Fatal::Exit(101));
    }
    if o.res {
        let size = |m: &Mri| [m.vg.xsize, m.vg.ysize, m.vg.zsize];
        let (x, y) = (size(&a), size(&b));
        let diff = [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
        if diff.iter().any(|d| f64::from(d.abs()) > o.resthresh) {
            let both = format!("v1res {}\nv2res {}\n", f32s(&x), f32s(&y));
            let _ = write!(
                r.out,
                "Volumes differ in resolution\n{both}diff {}\n",
                f32s(&diff)
            );
            let text = format!("{both}Volumes differ in resolution\n");
            log(g, r, o, rep, text.as_bytes())?;
            differs(o, &mut status, 102)?;
        }
    }
    #[allow(clippy::float_cmp)]
    if o.acq
        && (a.flip_angle != b.flip_angle || a.tr != b.tr || a.te != b.te || a.ti != b.ti)
    {
        let line = |k: i32, m: &Mri| {
            format!(
                "v{k}acq fa={} tr={} te={} ti={}\n",
                pf(m.flip_angle),
                f32s(&[m.tr]),
                f32s(&[m.te]),
                f32s(&[m.ti])
            )
        };
        let both = format!("{}{}", line(1, &a), line(2, &b));
        let _ = write!(r.out, "Volumes differ in acquisition parameters\n{both}");
        let text = format!("{both}Volumes differ in acquisition parameters\n");
        log(g, r, o, rep, text.as_bytes())?;
        differs(o, &mut status, 103)?;
    }
    if o.geo {
        geometry(g, r, o, rep, &a, &b, &mut status)?;
    }
    if o.prec && a.mtype != b.mtype {
        let text = format!("Volumes differ in precision {} {}\n", a.mtype, b.mtype);
        let _ = r.out.write_all(text.as_bytes());
        log(g, r, o, rep, text.as_bytes())?;
        differs(o, &mut status, 105)?;
    }
    if o.pix {
        let found = voxels::compare(g, r, o, &a, &b)?;
        if found.differ {
            let line = format!("maxdiff {}\n", found.largest);
            let _ = write!(r.out, "Volumes differ in pixel data\n{line}");
            let text = format!(
                "{line}Volumes differ in pixel value\ndiffcount {}\n",
                found.count
            );
            log(g, r, o, rep, text.as_bytes())?;
            if found.count > o.countthresh {
                differs(o, &mut status, 106)?;
            } else {
                let _ = writeln!(
                    r.out,
                    "But diff count does not exceed diff count thresh {}",
                    o.countthresh
                );
            }
        }
    }
    if o.seg >= -1 {
        voxels::segmentation(g, r, o, &a, &b)?;
    }
    if o.ori {
        let [x, y] = [&a, &b].map(|m| {
            String::from_utf8_lossy(&dircos_to_orientation_string(&m.vg).1).into_owned()
        });
        if x != y {
            let text = format!("Volumes differ in orientation {x} {y}\n");
            let _ = r.out.write_all(text.as_bytes());
            log(g, r, o, rep, text.as_bytes())?;
            differs(o, &mut status, 107)?;
        }
    }
    if o.colortable {
        let _ = r.out.write_all(b"\nDiff embedded colortables ...\n");
        let n = colour_tables(r, o, a.ct.as_ref(), b.ct.as_ref());
        if n > 0 {
            status = 202;
            let _ = writeln!(
                r.out,
                "****** Found {n} differences between color tables"
            );
        } else {
            let _ = r.out.write_all(b"****** No difference found!\n");
        }
    }
    Err(Fatal::Exit(status))
}
