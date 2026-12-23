// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! The files `tkregister2_cmdl` writes (`tkregister2.cpp`: `write_reg`, `write_fslreg`,
//! `write_freeviewreg`, `write_xfmreg`, `write_lta`, `make_backup`), in this order: the registration
//! file (`--reg`; an existing one is kept as `<name>~` first), FSL's matrix (`--fslregout`),
//! FreeView's (`--freeview`), the linear transform array (`--ltaout`), MNI's (`--xfmout`) or, with
//! `--fstal`, the subject's `talairach.xfm` and its touch file.
//!
//! An output that cannot be created: FreeSurfer prints its message, goes on and ends with status 0;
//! by default the program goes on and ends with status 1 (FS-1772).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1772, FS_1776, FS_1777, FS_1783, FS_1786, FS_1788, FS_1789};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal, strerror};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::utils::file_name_extension;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::fio_is_directory;
use larmorx_freesurfer_io::registerio::regio_write_mincxfm;
use larmorx_freesurfer_mri::lta::{
    LINEAR_RAS_TO_RAS, LINEAR_VOX_TO_VOX, Lta, REGISTER_DAT, lta_alloc,
};
use larmorx_freesurfer_mri::tkreg::{tkreg2fsl, tkreg2native, xfm_crs2xyz_tkreg};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, xfm_crs2xyz};
use larmorx_freesurfer_volume::ltaops::lta_change_type;
use larmorx_freesurfer_volume::ltawrite::lta_write;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;

use crate::options::Options;
use crate::register::{
    Run, State, fixed_buffer, inverse, mul, null_stream, print_matrix, same_matrix,
};

/// `%13.8f `.
fn f13(v: f32) -> String {
    format!("{:>13} ", cfmt::f(f64::from(v), 8))
}

/// An output FreeSurfer opens itself: `None` (with `errno`) when it cannot be created.
fn create(g: &mut Globals, r: &Run, name: &str) -> Option<CFile> {
    match CFile::open(r.dir, name, "w") {
        Ok(f) => Some(f),
        Err(e) => {
            g.errno = e;
            None
        }
    }
}

/// `write_reg(regfname)`, the program's end. `Ok` is status 0.
pub fn write_reg(g: &mut Globals, r: &mut Run, o: &mut Options, st: &State) -> Result<(), Fatal> {
    let mut failed: Vec<String> = Vec::new();
    let regmat = mul(g, r, Some(&st.reg), Some(&st.mtc))?.expect("a 4 x 4 product");
    let _ = writeln!(r.out, "RegMat ---------------------------");
    print_matrix(g, r, Some(&regmat));
    let (own, targ) = outputs(g, r, o, st, &regmat)?;
    if let Some(name) = o.regfname.clone() {
        if o.fscale_2 == 0.0 {
            o.fscale_2 = 0.1;
        }
        make_backup(g, r, &name);
        let mut lta = register_dat(g, r, o, &own, &st.mov, targ, false)?;
        // `LTAwrite` writes a tkregister matrix into no `.xfm`: the file has its head only
        if extension(g, &name) == "xfm" && ending(g, "--reg", &name, "an .xfm without its matrix") {
            let env = r.env.clone();
            lta_change_type(g, r.out, r.err, &env, &mut lta, LINEAR_RAS_TO_RAS)?;
        }
        write_lta_file(g, r, &lta, &name, &mut failed)?;
    }
    if let Some(name) = o.fslregoutfname.clone() {
        let env = r.env.clone();
        let m = tkreg2fsl(g, r.out, r.err, &env, targ, &st.mov, Some(&own))?;
        match create(g, r, &name) {
            None => {
                let _ = writeln!(r.out, "ERROR: cannot open {name} for writing");
                failed.push(name);
            }
            Some(mut fp) => {
                // the matrix without an inverse: a null pointer FreeSurfer reads
                let Some(m) = m else {
                    return Err(no_inverse(g, r));
                };
                let mut s = String::new();
                for i in 1..=4 {
                    for j in 1..=4 {
                        s.push_str(&f13(m.relt(i, j)));
                    }
                    s.push('\n');
                }
                fp.put_bytes(s.as_bytes());
                fp.close();
            }
        }
    }
    if let Some(name) = o.freeviewfname.clone() {
        freeview(g, r, o, st, &own, targ, &name, &mut failed)?;
    }
    if let Some(name) = o.ltaoutfname.clone() {
        ltaout(g, r, o, st, &own, targ, &name, &mut failed)?;
    }
    if let Some(name) = o.xfmoutfname.clone() {
        xfmout(g, r, st, &own, targ, &name, &mut failed)?;
    } else if o.fstal {
        talairach(g, r, o, st, &regmat, &mut failed)?;
    }
    if failed.is_empty() {
        return Ok(());
    }
    g.notices.add(
        &FS_1772,
        format!(
            "{} not written: FreeSurfer ends with status 0",
            failed.join(", ")
        ),
    );
    if g.notices.reproduce() {
        Ok(())
    } else {
        Err(Fatal::Exit(1))
    }
}

/// The tkregister matrix and the target's geometry the files are written from. With `--fstal` the
/// matrix is the `talairach.xfm`'s, between the volumes' own coordinates, and the target's centre was
/// set to 0. For a conformed target and an atlas like it, centred at 0, that matrix is the tkregister
/// one, so `--reg` is right (`reg-mni305.2mm`'s call), but the geometry (`--ltaout`, `--xfmout`,
/// `--freeview`) holds the wrong centre; for another target or atlas, or with `--no-zero-cras`, the
/// matrix is wrong too (FS-1776, `reproduce`). By default the registration is the one the `.xfm`
/// stands for, and the geometry the target's own.
fn outputs<'s>(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &'s State,
    regmat: &Matrix,
) -> Result<(Matrix, &'s VolGeom), Fatal> {
    let others = o.regfname.is_some()
        || o.fslregoutfname.is_some()
        || o.freeviewfname.is_some()
        || o.ltaoutfname.is_some()
        || o.xfmoutfname.is_some();
    if !o.fstal || !others {
        return Ok((regmat.clone(), &st.targ0));
    }
    // R = Kmov inv(Tmov) X Ttarg inv(Ktarg)
    let (mv, tg) = (&st.mov, &st.targ_read);
    let kmov = xfm_crs2xyz_tkreg(g, r.out, r.err, mv)?;
    let tmov = xfm_crs2xyz(g, r.out, r.err, mv, 0, false)?;
    let ttarg = xfm_crs2xyz(g, r.out, r.err, tg, 0, false)?;
    let ktarg = xfm_crs2xyz_tkreg(g, r.out, r.err, tg)?;
    let inv_tmov = inverse(g, r, Some(&tmov))?;
    let inv_ktarg = inverse(g, r, Some(&ktarg))?;
    let m = mul(g, r, Some(&kmov), inv_tmov.as_ref())?;
    let m = mul(g, r, m.as_ref(), st.talxfm.as_ref())?;
    let m = mul(g, r, m.as_ref(), Some(&ttarg))?;
    let m = mul(g, r, m.as_ref(), inv_ktarg.as_ref())?;
    let m = m.expect("4 x 4 matrices");
    let matrix = !same_matrix(&m, Some(regmat));
    let centre = |v: &VolGeom| (v.c_r, v.c_a, v.c_s);
    let lta = |f: &Option<String>| {
        f.as_ref()
            .is_some_and(|f| f.to_ascii_lowercase().ends_with(".lta"))
    };
    let geometry = centre(&st.targ0) != centre(tg)
        && (o.ltaoutfname.is_some()
            || o.xfmoutfname.is_some()
            || o.freeviewfname.is_some()
            || lta(&o.regfname));
    if matrix || geometry {
        g.notices.add(
            &FS_1776,
            if matrix {
                "--fstal with another output than the talairach.xfm: FreeSurfer writes the .xfm's matrix as a tkregister one"
            } else {
                "--fstal with an output that holds the target's geometry: FreeSurfer writes the target's centre as 0"
            },
        );
    }
    if g.notices.reproduce() {
        return Ok((regmat.clone(), &st.targ0));
    }
    Ok((if matrix { m } else { regmat.clone() }, tg))
}

/// The registration as an array of one transform: from the movable to the target by FreeSurfer's
/// convention (the matrix itself maps the target's coordinates to the movable's), or with `inv` its
/// inverse with the two volumes exchanged.
fn register_dat(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    m: &Matrix,
    mov: &VolGeom,
    targ: &VolGeom,
    inv: bool,
) -> Result<Lta, Fatal> {
    let mut lta = lta_alloc(g, r.out, r.err, 1, None)?;
    lta.subject.strcpy_bytes(&o.subjectid);
    lta.fscale = o.fscale_2 as f32;
    let x = &mut lta.xforms[0];
    if inv {
        get_vol_geom(mov, &mut x.dst);
        get_vol_geom(targ, &mut x.src);
        x.m_l = inverse(g, r, Some(m))?;
    } else {
        get_vol_geom(mov, &mut x.src);
        get_vol_geom(targ, &mut x.dst);
        x.m_l = Some(m.clone());
    }
    lta.ltype = REGISTER_DAT;
    Ok(lta)
}

/// `LTAwrite(lta, name)`, and `register: ### can't create file <name>` when it fails.
fn write_lta_file(
    g: &mut Globals,
    r: &mut Run,
    lta: &Lta,
    name: &str,
    failed: &mut Vec<String>,
) -> Result<(), Fatal> {
    let env = r.env.clone();
    if lta_write(g, r.out, r.err, &env, r.dir, lta, name)? != log::NO_ERROR {
        let _ = writeln!(r.out, "register: ### can't create file {name}");
        failed.push(name.to_owned());
    }
    Ok(())
}

/// The name's ending, in lower case.
fn extension(g: &mut Globals, name: &str) -> String {
    file_name_extension(g, name).to_ascii_lowercase()
}

/// FS-1789: a name whose ending asks `LTAwrite` for a file it does not make from the matrix at hand:
/// noted; whether the default corrects it.
fn ending(g: &mut Globals, option: &str, name: &str, what: &str) -> bool {
    g.notices.add(
        &FS_1789,
        format!("{option} {name}: FreeSurfer writes {what}"),
    );
    g.notices.fix()
}

/// FS-1786: `--fslregout` of a registration without an inverse: FreeSurfer reads a null pointer
/// (status 139: `reproduce`); by default an error, status 1.
fn no_inverse(g: &mut Globals, r: &mut Run) -> Fatal {
    g.notices.add(
        &FS_1786,
        "--fslregout of a registration that has no inverse: FreeSurfer reads a null pointer",
    );
    if g.notices.reproduce() {
        return Fatal::Exit(crate::register::SEGFAULT);
    }
    let _ = writeln!(r.err, "ERROR: --fslregout: the registration has no inverse");
    Fatal::Exit(1)
}

/// `write_lta(ltaoutfname)`: the voxel to voxel transform from the movable to the target, or with
/// `--ltaout-inv` from the target to the movable. FS-1777: `--gca-skull` writes over the subject's own
/// `talairach_with_skull.lta`, the transform from the subject's volume (its target) to the atlas: its
/// inverse as FreeSurfer writes it (`reproduce`); by default the file keeps its direction.
#[allow(clippy::too_many_arguments)]
fn ltaout(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &State,
    own: &Matrix,
    targ: &VolGeom,
    name: &str,
    failed: &mut Vec<String>,
) -> Result<(), Fatal> {
    let mut inv = o.inv_lta_out;
    if o.lta_is_subjects {
        g.notices.add(
            &FS_1777,
            format!("--gca-skull: FreeSurfer writes the inverse of the registration over {name}"),
        );
        inv ^= g.notices.fix();
    }
    // (the inverse of a matrix that has none: LTAchangeType's error ends the program)
    let mut lta = register_dat(g, r, o, own, &st.mov, targ, inv)?;
    // a register.dat holds a tkregister matrix: `LTAwrite` writes the voxels' one into it
    let ext = extension(g, name);
    let dat = ext == "dat" || ext == "reg";
    if !(dat
        && ending(
            g,
            "--ltaout",
            name,
            "the matrix between voxels into a register.dat",
        ))
    {
        let env = r.env.clone();
        lta_change_type(g, r.out, r.err, &env, &mut lta, LINEAR_VOX_TO_VOX)?;
    }
    write_lta_file(g, r, &lta, name, failed)
}

/// `write_freeviewreg(freeviewfname)`: `Ktarg inv(Ttarg) Tmov inv(Kmov) R` as a `register.dat`, with
/// `%e` numbers. FS-1788: with `--int` its two voxel sizes were never set (0); by default the
/// movable's.
#[allow(clippy::too_many_arguments)]
fn freeview(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    st: &State,
    own: &Matrix,
    targ: &VolGeom,
    name: &str,
    failed: &mut Vec<String>,
) -> Result<(), Fatal> {
    let kmov = xfm_crs2xyz_tkreg(g, r.out, r.err, &st.mov)?;
    let ktarg = xfm_crs2xyz_tkreg(g, r.out, r.err, &targ)?;
    let tmov = xfm_crs2xyz(g, r.out, r.err, &st.mov, 0, false)?;
    let ttarg = xfm_crs2xyz(g, r.out, r.err, targ, 0, false)?;
    let inv_ttarg = inverse(g, r, Some(&ttarg))?;
    let inv_kmov = inverse(g, r, Some(&kmov))?;
    let m = mul(g, r, Some(&ktarg), inv_ttarg.as_ref())?;
    let m = mul(g, r, m.as_ref(), Some(&tmov))?;
    let m = mul(g, r, m.as_ref(), inv_kmov.as_ref())?;
    let m = mul(g, r, m.as_ref(), Some(own))?.expect("4 x 4 matrices");
    let _ = writeln!(r.out, "FreeView Matrix ---------------------------");
    print_matrix(g, r, Some(&m));
    let Some(mut fp) = create(g, r, name) else {
        let _ = writeln!(r.out, "register: ### can't create file {name}");
        failed.push(name.to_owned());
        return Ok(());
    };
    let (mut ps_2, mut st_2) = (st.ps_2, st.st_2);
    if o.int_vol_id.is_some() && !o.identityreg && o.fslregfname.is_none() {
        g.notices.add(
            &FS_1788,
            "--freeview with --int: FreeSurfer writes 0 for the movable's voxel sizes",
        );
        if g.notices.fix() {
            (ps_2, st_2) = (f64::from(st.mov.xsize), f64::from(st.mov.zsize));
        }
    }
    if o.fscale_2 == 0.0 {
        o.fscale_2 = 0.1;
    }
    let mut s = o.subjectid.clone();
    let mut text = format!(
        "\n{}\n{}\n{}\n",
        cfmt::f(ps_2, 6),
        cfmt::f(st_2, 6),
        cfmt::f(o.fscale_2, 6)
    );
    for i in 1..=4 {
        for j in 1..=4 {
            text.push_str(&cfmt::e(f64::from(m.relt(i, j)), 6));
            text.push(' ');
        }
        text.push('\n');
    }
    text.push_str("round\n");
    s.extend_from_slice(text.as_bytes());
    fp.put_bytes(&s);
    fp.close();
    let _ = writeln!(r.out, "register: file {name} written");
    Ok(())
}

/// `write_xfmreg(xfmoutfname)`: the native registration from the movable to the target
/// (`MRItkReg2Native`) as an MNI transform.
fn xfmout(
    g: &mut Globals,
    r: &mut Run,
    st: &State,
    own: &Matrix,
    targ: &VolGeom,
    name: &str,
    failed: &mut Vec<String>,
) -> Result<(), Fatal> {
    let m = tkreg2native(g, r.out, r.err, targ, &st.mov, Some(own))?;
    let Some(mut fp) = create(g, r, name) else {
        let _ = writeln!(r.out, "ERROR: cannot open {name} for writing");
        failed.push(name.to_owned());
        return Ok(());
    };
    let mut s = String::from(
        "MNI Transform File\n% tkregister2\n\nTransform_Type = Linear;\nLinear_Transform =\n",
    );
    for i in 1..=3 {
        for j in 1..=4 {
            s.push_str(&f13(m.relt(i, j)));
        }
        s.push_str(if i == 3 { ";\n" } else { "\n" });
    }
    fp.put_bytes(s.as_bytes());
    fp.close();
    Ok(())
}

/// `--fstal`'s own output: the `talairach.xfm` written back (its centre's shift undone), the old one
/// kept as `<name>~`, and `<subject>/touch/talairach.tkregister2.touch`.
fn talairach(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &State,
    regmat: &Matrix,
    failed: &mut Vec<String>,
) -> Result<(), Fatal> {
    let mut m = regmat.clone();
    if o.zero_cras {
        let _ = writeln!(r.out, "UnZeroing CRAS for fstal output xfm");
        m = mul(g, r, Some(&m), st.inv_mcras0.as_ref())?.expect("4 x 4 matrices");
    }
    let name = &st.talxfmfile;
    make_backup(g, r, name);
    let env = r.env.clone();
    let info = st.xfmfileinfo.as_deref();
    if regio_write_mincxfm(g, &env, r.out, r.err, r.dir, name, &m, info) != 0 {
        failed.push(name.clone());
    }
    let dir = format!("{}/{}/touch", o.subjects_dir(r)?, o.subject());
    fixed_buffer(g, r, dir.len(), 1000, "the touch folder's name")?;
    if fio_is_directory(g, r.dir, &dir) == 0 {
        // mkdir's answer is not looked at: the file below says it
        let _ = std::fs::create_dir(r.dir.map_or_else(|| dir.clone().into(), |d| d.join(&dir)));
    }
    let touch = format!("{dir}/talairach.tkregister2.touch");
    fixed_buffer(g, r, touch.len(), 1000, "the touch file's name")?;
    let Some(mut fp) = create(g, r, &touch) else {
        return Err(null_stream(g, r, &touch));
    };
    fp.put_bytes(format!("talairach registration {name} edited by tkregister2\n").as_bytes());
    fp.close();
    Ok(())
}

/// `make_backup(name)`: an existing file copied to `<name>~`, through the shell's `cp <name> <name>~`
/// in FreeSurfer: a name with blanks or signs the shell reads makes another command, and no copy
/// (FS-1783, `reproduce`: no copy, nothing else run); by default every name is copied. A copy that
/// cannot be made is `cp`'s message; the program goes on.
fn make_backup(g: &mut Globals, r: &mut Run, name: &str) {
    let path = |n: &str| {
        r.dir
            .map_or_else(|| std::path::PathBuf::from(n), |d| d.join(n))
    };
    let from = path(name);
    let mut src = match std::fs::File::open(&from) {
        Ok(f) => f,
        Err(_) => return,
    };
    let plain =
        |c: char| c.is_ascii_alphanumeric() || "/._-+,:=@%^{}]!~".contains(c) || !c.is_ascii();
    // on Windows a name's own backslashes separate folders; no shell of FreeSurfer's exists there
    let safe = name
        .chars()
        .all(|c| plain(c) || (cfg!(windows) && c == '\\'))
        && !name.starts_with('-')
        && !(name.starts_with('~') && name.contains('/'));
    if !safe {
        g.notices.add(
            &FS_1783,
            format!("the backup of {name}: FreeSurfer gives the name to the shell as it is, which reads it otherwise"),
        );
        if g.notices.reproduce() {
            return;
        }
    }
    if from.is_dir() {
        let _ = writeln!(r.err, "cp: -r not specified; omitting directory '{name}'");
        return;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        if let Ok(m) = src.metadata() {
            options.mode(m.permissions().mode() & 0o7777);
        }
    }
    let copied = options
        .open(path(&format!("{name}~")))
        .and_then(|mut to| std::io::copy(&mut src, &mut to));
    if let Err(e) = copied {
        let e = strerror(log::errno_of(&e).unwrap_or(0));
        let _ = writeln!(r.err, "cp: cannot create regular file '{name}~': {e}");
    }
}
