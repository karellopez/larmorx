// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_concatenate_lta [options] <lta 1> <lta 2> <output>` (`mri_concatenate_lta.cpp`): the
//! transform that applies the first and then the second (`LTA2 * LTA1`, RAS to RAS), from the
//! first one's source to the second one's destination, written voxel to voxel or as `-out_type`
//! says (`LTAprint`'s text; a name ending in `.xfm`: MINC's form, always RAS to RAS). Each input
//! is any linear transform file (`TransformRead`); a second one ending in `.xfm` is read by the
//! program itself and takes its volumes from `-tal`. `identity.nofile` as the second input: the
//! first one alone, converted. `-invert1`, `-invert2`, `-invertout`; `-subject`; `-rmsdiff
//! <radius> <file>` (no output transform): the two transforms' distance (`RMSregDiffMJ`) printed
//! and written.
//!
//! recon-all: `mri_concatenate_lta -invert1 <tp>_to_<base>.lta identity.nofile <base>_to_<tp>.lta`
//! (`rca-base-init`, `mri_add_new_tp`), and `-long`'s joined transforms (`rca-long-tp-init`).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-longitudinal.md`): FS-2086 (an
//! input that cannot be read), FS-2087 (a morph as an input), FS-2088 (an unwritten `.xfm`),
//! FS-2089 (`-rmsdiff`'s crashes), FS-2090 (an option without its value), FS-859 (a file without
//! a transform), FS-1168 (a long subject).

use std::io::Write;

use larmorx_core::defects::{FS_859, FS_1168, FS_2086, FS_2087, FS_2088, FS_2089, FS_2090};
use larmorx_freesurfer_core::cname::STRLEN;
use larmorx_freesurfer_core::cstd::{atoi, fmt_f};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_copy, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_gca::transform::{GcaLtaIo, Xform, transform_read};
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN;
use larmorx_freesurfer_io::mriio::mri_read_header;
use larmorx_freesurfer_mri::lta::{
    LINEAR_RAS_TO_RAS, LINEAR_VOX_TO_VOX, LinearTransform, Lta, MNI_TRANSFORM_TYPE, REGISTER_DAT,
    lta_alloc,
};
use larmorx_freesurfer_mri::mri::{Mri, use_vol_geom_to_mri};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, extract_i_to_r, extract_r_to_i, vgprint};
use larmorx_freesurfer_volume::ltaapply::lta_modify_src_dst_geom;
use larmorx_freesurfer_volume::ltaops::{InvertInto, lta_change_type, lta_invert, lta_print};
use larmorx_freesurfer_volume::ltaread::{lta_mni_read_ex, transform_file_name_type};
use larmorx_freesurfer_volume::rotmat::rms_reg_diff_mj;
use larmorx_freesurfer_volume::vgeom::{vg_i_to_r, vg_is_equal, vg_r_to_i};

use crate::cmdline::scan_lf;
use crate::program::{self, Run, missing_value, start_plain};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_concatenate_lta";

/// The entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// What the options give.
#[derive(Default)]
struct Options {
    invert1: bool,
    invert2: bool,
    invertout: bool,
    out_type: i32,
    /// `-tal`'s two volumes (their headers).
    tal: Option<(Mri, Mri)>,
    /// `-rmsdiff`: the radius and the file.
    rmsdiff: Option<(f64, String)>,
    subject: Option<String>,
}

const USAGE: &str = "Short description: concatenates two consecutive LTA transformations \n\
\x20                  into one overall transformation, Out = LTA2*LTA1\n\
Required arguments\n\n\
\x20 lta_1              maps some src1 to dst1 \n\
\x20 lta_2              maps dst1(src2) to dst2 \n\
\x20 lta_final          the combined LTA maps: src1 to dst2 = LTA2*LTA1\n\n\
Optional arguments\n\n\
\x20 -tal file1 file2   if lta2 is talairach.xfm specify src (file1) and\n\
\x20                       template (file2) for the talairach xfm.\n\
\x20 -invert1           invert lta_1 before applying it\n\
\x20 -invert2           invert lta_2 before applying it\n\
\x20 -invertout         invert output lta\n\
\x20 -out_type          set final LTA type: 0 VOX2VOX (default)\n\
\x20                                        1 RAS2RAS\n\n\
\x20 -subject subject : set subject in output lta\n\
\n\
\x20 -rmsdiff radius outputfile : computes RMS diff between transforms using MJ's formula\n\
\x20  a radius of 70 is suggested. RMS will be saved in outputfile unless outputfile = nofile\n\
\x20  Eg, mri_concatenate_lta -rmsdiff 70 rms.dat lta1 lta2, note: no output lta\n\
\n\
You can use 'identity.nofile' as the filename for lta2\n";

/// `usage(exit_val)`: on standard error, or on standard output for status 0.
fn usage(g: &Globals, r: &mut Run, status: i32) -> Fatal {
    let p = &g.progname;
    let text = format!(
        "\nUsage: {p} <options> lta_1 lta_2 lta_final \n\n{USAGE}  e.g.: {p} -invert1 lta1.lta identity.nofile inv1.lta\n\n\nSee Also\n  mri_concatenate_gcam, mri_convert, lta_convert, mri_warp_convert\n\n"
    );
    let to: &mut dyn Write = if status == 0 { r.out } else { r.err };
    let _ = to.write_all(text.as_bytes());
    Fatal::Exit(status)
}

/// `ErrorExit(code, message)`.
fn stop(g: &mut Globals, r: &mut Run, code: i32, message: &str) -> Fatal {
    log::error_exit(g, r.err, code, message)
        .err()
        .unwrap_or(Fatal::Exit(0))
}

/// The options, up to the first argument without a dash; the arguments left.
fn options(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(Options, Vec<String>), Fatal> {
    let mut o = Options::default();
    let mut i = 0;
    while let Some(arg) = args.get(i).filter(|a| a.starts_with('-')) {
        let option = arg[1..].to_owned();
        let rest = &args[i + 1..];
        let mut is = |name: &str| stricmp(g, &option, name) == 0;
        let mut used = 0;
        if is("help") {
            return Err(usage(g, r, 0));
        } else if is("invert1") {
            o.invert1 = true;
            let _ = r
                .err
                .write_all(b"invert the first LTA before applying it \n");
        } else if is("out_type") {
            let Some(v) = rest.first() else {
                return Err(missing_value(g, r, &FS_2090, NAME, arg, "a type (0 or 1)"));
            };
            o.out_type = atoi(v.as_bytes());
            used = 1;
            let _ = writeln!(r.err, "set final LTA type to {}", o.out_type);
        } else if is("tal") {
            let [src, dst, ..] = rest else {
                if let (Some(src), true) = (rest.first(), g.notices.reproduce()) {
                    let _ = writeln!(
                        r.err,
                        "Talairach xfrm src file is {src}\nTalairach xfrm dst file is (null)"
                    );
                }
                return Err(missing_value(g, r, &FS_2090, NAME, arg, "two volumes"));
            };
            used = 2;
            let _ = writeln!(
                r.err,
                "Talairach xfrm src file is {src}\nTalairach xfrm dst file is {dst}"
            );
            let mut header = |name: &String| match mri_read_header(
                g,
                r.out,
                r.err,
                r.env,
                r.dir,
                name,
                MRI_VOLUME_TYPE_UNKNOWN,
            )? {
                Some(m) => Ok(m),
                None => Err(stop(
                    g,
                    r,
                    ERROR_BADPARM,
                    &format!("Could not read file {name}\n"),
                )),
            };
            o.tal = Some((header(src)?, header(dst)?));
        } else if is("invert2") {
            o.invert2 = true;
            let _ = r
                .err
                .write_all(b"invert the second LTA before applying it \n");
        } else if is("invertout") {
            o.invertout = true;
            let _ = r.err.write_all(b"invert the output LTA\n");
        } else if is("rmsdiff") {
            let Some(v) = rest.first() else {
                return Err(missing_value(
                    g,
                    r,
                    &FS_2090,
                    NAME,
                    arg,
                    "a radius and a file",
                ));
            };
            let radius = scan_lf(g, v)
                .or(o.rmsdiff.as_ref().map(|x| x.0))
                .unwrap_or(0.0);
            // (without the file's name nothing is left for the transforms: the usage follows)
            o.rmsdiff = Some((radius, rest.get(1).cloned().unwrap_or_default()));
            let _ = writeln!(r.err, "Computing RMS diff Rad={}", fmt_f(radius, 0, 6));
            used = 2;
        } else if is("subject") {
            o.subject = rest.first().cloned();
            used = 1;
        } else {
            let _ = writeln!(r.err, "unknown option {arg}");
            return Err(usage(g, r, 1));
        }
        i += 1 + used;
    }
    Ok((o, args[i.min(args.len())..].to_vec()))
}

/// An input that gives no transform: FreeSurfer reads through the missing one (FS-2086).
fn unreadable(g: &mut Globals, r: &mut Run, name: &str) -> Fatal {
    g.notices.add(
        &FS_2086,
        format!("{NAME}: {name} cannot be read: FreeSurfer crashes there (status 139)"),
    );
    if g.notices.reproduce() {
        return r.crash();
    }
    let m = format!("{}: can't read file {name}", g.progname);
    g.errno = 0;
    stop(g, r, ERROR_BADFILE, &m)
}

/// `(LTA *)TransformRead(name)->xform`, with its first transform there.
fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Lta, Fatal> {
    let Some(t) = transform_read(g, r.out, r.err, r.env, r.dir, name)? else {
        return Err(unreadable(g, r, name));
    };
    let Xform::Lta(lta) = t.xform else {
        g.notices.add(
            &FS_2087,
            format!("{NAME}: {name} is a morph, not a linear transform: FreeSurfer reads it as one (memory contents or a crash)"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        let m = format!("{}: {name} is not a linear transform", g.progname);
        return Err(stop(g, r, ERROR_BADFILE, &m));
    };
    with_first(g, r, lta, name)
}

/// The array, when it holds a transform (FS-859 otherwise, an error in both modes).
fn with_first(g: &mut Globals, r: &mut Run, lta: Lta, name: &str) -> Result<Lta, Fatal> {
    if lta.xforms.is_empty() {
        g.notices.add(
            &FS_859,
            format!("{NAME}: {name} holds no transform: FreeSurfer reads past its array"),
        );
        let m = format!("{}: {name} holds no transform", g.progname);
        return Err(stop(g, r, ERROR_BADFILE, &m));
    }
    Ok(lta)
}

/// `-invert1`, `-invert2`: the first matrix's inverse, and the two geometries exchanged.
fn invert(g: &mut Globals, r: &mut Run, lt: &mut LinearTransform) -> Result<(), Fatal> {
    lt.m_l = matrix_inverse(g, r.out, r.err, lt.m_l.as_ref(), None)?.into_new();
    if lt.dst.valid == 0 || lt.src.valid == 0 {
        let line = b"WARNING:********************************************************\n";
        let _ = r.err.write_all(line);
        let _ = r
            .err
            .write_all(b"WARNING:dst or src volume is invalid.  Inverse likely wrong.\n");
        let _ = r.err.write_all(line);
    }
    let mut tmp = VolGeom::default();
    tmp.assign(g, &lt.dst);
    let src = lt.src.clone();
    lt.dst.assign(g, &src);
    lt.src.assign(g, &tmp);
    Ok(())
}

/// A transform's RAS-to-RAS matrix (for LTA 1 and LTA 2 alike the messages name LTA1).
fn ras_to_ras(g: &mut Globals, r: &mut Run, lta: &Lta) -> Result<Option<Matrix>, Fatal> {
    let lt = &lta.xforms[0];
    match lta.ltype {
        LINEAR_RAS_TO_RAS => Ok(matrix_copy(g, r.out, r.err, lt.m_l.as_ref(), None)?.into_new()),
        LINEAR_VOX_TO_VOX => {
            let r_to_i = vg_r_to_i(g, r.out, r.err, &lt.src)?;
            let i_to_r = vg_i_to_r(g, r.out, r.err, &lt.dst)?;
            let Some(r_to_i) = r_to_i else {
                let m = format!("{}: failed to convert LTA1 to RAS_to_RAS", g.progname);
                return Err(stop(g, r, ERROR_BADFILE, &m));
            };
            let tmp =
                matrix_multiply(g, r.out, r.err, lt.m_l.as_ref(), Some(&r_to_i), None)?.into_new();
            Ok(matrix_multiply(g, r.out, r.err, Some(&i_to_r), tmp.as_ref(), None)?.into_new())
        }
        _ => {
            let m = format!("{}: unknown transform type for LTA1", g.progname);
            Err(stop(g, r, ERROR_BADFILE, &m))
        }
    }
}

/// `ltaMNIwrite(lta, fname)`, the program's own: MINC's `.xfm` with `%f` numbers.
fn mni_write(g: &mut Globals, r: &mut Run, lta: &Lta, fname: &str) -> Result<(), Fatal> {
    let mut fp = match CFile::open(r.dir, fname, "w") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            let m = format!("ltMNIwrite: could not open file {fname}");
            log::error_printf(g, r.err, ERROR_NOFILE, &m);
            g.notices.add(
                &FS_2088,
                format!(
                    "{NAME}: {fname} is not written, and FreeSurfer ends as if it were (status 0)"
                ),
            );
            return if g.notices.reproduce() {
                Ok(())
            } else {
                Err(Fatal::Exit(1))
            };
        }
    };
    let lt = &lta.xforms[0];
    let mut s: Vec<u8> = b"MNI Transform File\n%Generated by ".to_vec();
    s.extend_from_slice(g.progname.as_bytes());
    s.extend_from_slice(b" src ");
    s.extend_from_slice(lt.src.fname.c_bytes());
    s.extend_from_slice(b" dst ");
    s.extend_from_slice(lt.dst.fname.c_bytes());
    s.extend_from_slice(b"\n\nTransform_Type = Linear;\nLinear_Transform =\n");
    let m = match lta.ltype {
        LINEAR_RAS_TO_RAS => lt.m_l.clone(),
        LINEAR_VOX_TO_VOX => {
            let (mut src, mut dst) = (VolGeom::default(), VolGeom::default());
            use_vol_geom_to_mri(g, r.out, r.err, &lt.src, &mut src)?;
            use_vol_geom_to_mri(g, r.out, r.err, &lt.dst, &mut dst)?;
            let to_vox = extract_r_to_i(g, r.out, r.err, &src)?;
            let tmp = matrix_multiply(g, r.out, r.err, lt.m_l.as_ref(), to_vox.as_ref(), None)?
                .into_new();
            let to_ras = extract_i_to_r(g, r.out, r.err, &dst)?;
            matrix_multiply(g, r.out, r.err, Some(&to_ras), tmp.as_ref(), None)?.into_new()
        }
        _ => {
            fp.put_bytes(&s);
            fp.close();
            return Ok(());
        }
    };
    let Some(m) = m else {
        fp.put_bytes(&s);
        fp.close();
        return Err(r.crash());
    };
    for row in 1..=3 {
        for col in 1..=4 {
            let gap = if col == 1 { "      " } else { "       " };
            s.extend_from_slice(gap.as_bytes());
            s.extend_from_slice(fmt_f(f64::from(m.relt(row, col)), 0, 6).as_bytes());
        }
        if row == 3 {
            s.push(b';');
        }
        s.push(b'\n');
    }
    fp.put_bytes(&s);
    fp.close();
    Ok(())
}

/// The result written: `.xfm` through [`mni_write`], anything else as `LTAprint`'s text of the
/// type asked for, after `Writing <what> LTA to file <name>...`.
fn write(
    g: &mut Globals,
    r: &mut Run,
    lta: &mut Lta,
    out_type: i32,
    fname: &str,
    what: &str,
) -> Result<(), Fatal> {
    if transform_file_name_type(g, fname.as_bytes()) == MNI_TRANSFORM_TYPE {
        return mni_write(g, r, lta, fname);
    }
    if lta.ltype != out_type {
        lta_change_type(g, r.out, r.err, r.env, lta, out_type)?;
    }
    let _ = writeln!(r.out, "Writing {what} LTA to file {fname}...");
    match CFile::open(r.dir, fname, "w") {
        Ok(mut fp) => {
            lta_print(g, r.err, &mut fp, lta)?;
            fp.close();
            Ok(())
        }
        Err(e) => {
            g.errno = e;
            let m = format!("{}: can't create file {fname}", g.progname);
            Err(stop(g, r, ERROR_BADFILE, &m))
        }
    }
}

/// `-rmsdiff`: the distance between two transforms made `register.dat` ones.
fn rms(
    g: &mut Globals,
    r: &mut Run,
    lta1: &mut Lta,
    lta2: &mut Lta,
    radius: f64,
    file: &str,
) -> Result<(), Fatal> {
    lta_change_type(g, r.out, r.err, r.env, lta1, REGISTER_DAT)?;
    lta_change_type(g, r.out, r.err, r.env, lta2, REGISTER_DAT)?;
    let (Some(a), Some(b)) = (&lta1.xforms[0].m_l, &lta2.xforms[0].m_l) else {
        return Err(r.crash());
    };
    let rms = rms_reg_diff_mj(g, r.out, r.err, a, b, radius)?;
    let text = fmt_f(rms, 20, 10);
    if file != "nofile" {
        match CFile::open(r.dir, file, "w") {
            Ok(mut fp) => {
                fp.put_bytes(format!("{text}\n").as_bytes());
                fp.close();
            }
            Err(_) => {
                g.notices.add(
                    &FS_2089,
                    format!("{NAME}: -rmsdiff cannot write {file}: FreeSurfer crashes there (status 139)"),
                );
                if g.notices.reproduce() {
                    return Err(r.crash());
                }
                let _ = writeln!(r.err, "{NAME}: could not write {file}");
                let _ = writeln!(r.out, "rms {text}");
                return Err(Fatal::Exit(1));
            }
        }
    }
    let _ = writeln!(r.out, "rms {text}");
    Ok(())
}

/// The second transform when its name ends in `.xfm`: the program's own reader, its volumes from
/// `-tal`.
fn read_talairach(g: &mut Globals, r: &mut Run, o: &Options, name: &str) -> Result<Lta, Fatal> {
    if o.invert2 {
        let m = format!(
            "{}: LTA2 is talairach.xfm, and shouldn't be inverted ",
            g.progname
        );
        return Err(stop(g, r, ERROR_BADFILE, &m));
    }
    let mut io = GcaLtaIo { env: r.env };
    let Some(mut lta) = lta_mni_read_ex(g, r.out, r.err, r.dir, name, &mut io)? else {
        return Err(unreadable(g, r, name));
    };
    lta.ltype = LINEAR_RAS_TO_RAS;
    match &o.tal {
        None => {
            if lta.xforms[0].src.valid == 0 || lta.xforms[0].dst.valid == 0 {
                let m = format!(
                    "{}: pls use -tal option to give talairach src and template filenames",
                    g.progname
                );
                return Err(stop(g, r, ERROR_BADFILE, &m));
            }
        }
        Some((src, dst)) => {
            lta_modify_src_dst_geom(g, r.out, r.err, &mut lta, Some(src), None);
            lta_modify_src_dst_geom(g, r.out, r.err, &mut lta, None, Some(dst));
        }
    }
    Ok(lta)
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = start_plain(g, r, NAME, args)?;
    let (o, names) = options(g, r, &args)?;
    if names.len() != if o.rmsdiff.is_some() { 2 } else { 3 } {
        return Err(usage(g, r, 1));
    }
    let _ = r.out.write_all(b"Read individual LTAs\n");
    let mut lta1 = read(g, r, &names[0])?;
    if o.invert1 {
        invert(g, r, &mut lta1.xforms[0])?;
    }
    if names[1] == "identity.nofile" {
        let Some(output) = names.get(2) else {
            g.notices.add(
                &FS_2089,
                format!(
                    "{NAME}: -rmsdiff with identity.nofile: FreeSurfer crashes there (status 139)"
                ),
            );
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            let _ = writeln!(
                r.err,
                "{NAME}: -rmsdiff needs two transform files (identity.nofile has no volumes)"
            );
            return Err(Fatal::Exit(1));
        };
        write(g, r, &mut lta1, o.out_type, output, "")?;
        let _ = writeln!(r.out, "{} successful.", g.progname);
        return Ok(());
    }
    let mut lta2 = if transform_file_name_type(g, names[1].as_bytes()) == MNI_TRANSFORM_TYPE {
        read_talairach(g, r, &o, &names[1])?
    } else {
        read(g, r, &names[1])?
    };
    if o.invert2 {
        invert(g, r, &mut lta2.xforms[0])?;
    }
    if let Some((radius, file)) = &o.rmsdiff {
        return rms(g, r, &mut lta1, &mut lta2, *radius, file);
    }
    if vg_is_equal(g, &lta1.xforms[0].dst, &lta2.xforms[0].src) == 0 {
        let _ = r.out.write_all(
            b"Warning: dst volume of lta1 doesn't match src volume of lta2\nVolume geometry for lta1-dst: \n",
        );
        vgprint(r.out, &lta1.xforms[0].dst, false);
        let _ = r.out.write_all(b"Volume geometry for lta2-src:\n");
        vgprint(r.out, &lta2.xforms[0].src, false);
    }
    let _ = r.out.write_all(
        b"Combining the two LTAs to get a RAS-to-RAS from src of LTA1 to dst of LTA2...\n",
    );
    let first = ras_to_ras(g, r, &lta1)?;
    let second = ras_to_ras(g, r, &lta2)?;
    let mut total = lta_alloc(g, r.out, r.err, 1, None)?;
    total.ltype = LINEAR_RAS_TO_RAS;
    let joined = matrix_multiply(
        g,
        r.out,
        r.err,
        second.as_ref(),
        first.as_ref(),
        total.xforms[0].m_l.as_mut(),
    )?;
    if let Some(m) = joined.into_new() {
        total.xforms[0].m_l = Some(m);
    }
    let lt = &mut total.xforms[0];
    lt.src.assign(g, &lta1.xforms[0].src);
    lt.dst.assign(g, &lta2.xforms[0].dst);
    (lt.x0, lt.y0, lt.z0, lt.sigma) = (0.0, 0.0, 0.0, 1.0);
    for l in [&lta1, &lta2] {
        if !l.subject.is_empty() && l.subject.c_bytes() != b"subject-unknown" {
            total.subject.strcpy(&l.subject);
            break;
        }
    }
    if let Some(s) = &o.subject {
        if s.len() >= STRLEN {
            g.notices.add(
                &FS_1168,
                format!("{NAME}: a subject of {} bytes is copied past the transform array's room (1,024 bytes; memory corruption in FreeSurfer, long ones crash): kept whole", s.len()),
            );
        }
        total.subject.strcpy_bytes(s.as_bytes());
    }
    total.fscale = lta1.fscale;
    if o.invertout {
        let _ = r.out.write_all(b"Inverting output LTA\n");
        let Some(l) = lta_invert(g, r.out, r.err, InvertInto::New(&total))?.into_new() else {
            return Err(r.crash());
        };
        total = l;
    }
    write(g, r, &mut total, o.out_type, &names[2], "combined")?;
    let _ = writeln!(r.out, "{} successful.", g.progname);
    Ok(())
}
