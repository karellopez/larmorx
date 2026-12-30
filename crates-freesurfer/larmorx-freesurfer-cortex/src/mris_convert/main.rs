// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert`'s program (`mris_convert/mris_convert.cpp`): the entry point [`run`] (registered as
//! `mris_convert` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mris_convert [options] <input> [<second input>] <output>`: the options (`options`; some do their work
//! and end there: `direct`), a paint file (`.w`) to or from text, else the surface (a patch, a GIFTI file's
//! surface and overlays) read as it is, mirrored, centred, made finer, moved to another space or
//! another surface's coordinates, transformed, scaled; then what is asked for written: its overlays, an
//! annotation, a label, a volume, a patch, its normals, its neighbours, its coordinates, its union
//! with another, or the surface.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_1963, FS_1964, FS_1965, FS_1966, FS_1967, FS_1968, FS_1969, FS_1971,
};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::utils::{file_name_only, file_name_path, resolve};
use larmorx_freesurfer_core::version::{argv2cmdline, get_all_info};
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::colortab::{
    ctab_entry_name_to_annotation, ctab_read_ascii, ctab_rgb2_annotation,
};
use larmorx_freesurfer_io::fio::{fread_float, fread2, fread3, fwrite_float, fwrite2, fwrite3};
use larmorx_freesurfer_io::gifti_common::{NIFTI_INTENT_LABEL, NIFTI_INTENT_SHAPE};
use larmorx_freesurfer_io::label::{fgetl, label_read};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::ctab::{ColorTable, ColorTableEntry};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc_sequence};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::{read_annotation, write_annotation};
use larmorx_freesurfer_surf::coords::{self, REVERSE_X};
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::curvio::write_ascii_curvature_file;
use larmorx_freesurfer_surf::gifti_write::{NIFTI_INTENT_UNIFORM, mris_write_gifti};
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisurf::add_command_line;
use larmorx_freesurfer_surf::names::{
    MRIS_ANNOT_FILE, MRIS_ASCII_FILE, MRIS_GIFTI_FILE, MRIS_STL_FILE, MRIS_VOLUME_FILE,
    mris_file_name_type,
};
use larmorx_freesurfer_surf::overlay;
use larmorx_freesurfer_surf::patchread::read_patch;
use larmorx_freesurfer_surf::props8::union;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::sfile::write_normals_ascii;
use larmorx_freesurfer_surf::surfmri::copy_mris;
use larmorx_freesurfer_surf::upsample::{copy_coords, shift_cras, upsample_split};
use larmorx_freesurfer_surf::valfile::{write_normals, write_patch};
use larmorx_freesurfer_surf::vpos::read_vertex_positions;
use larmorx_freesurfer_volume::ltaapply::devolve_xfm;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;

use super::options::{Options, check, fail, help, parse};
use crate::program::{self, Run};
use crate::stdout::Stdout;

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mris_convert";
/// `name[100]`: the room for a patch's name.
const PATCH_ROOM: usize = 100;

/// `mris_convert`'s entry point: its original arguments (without the program's name), the settings,
/// the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// The call's files and what was not written.
struct Call {
    infile: String,
    second: String,
    outfile: String,
    unwritten: Vec<String>,
}

impl Call {
    fn wrote(&mut self, status: i32, name: &str) {
        if status != NO_ERROR {
            self.unwritten.push(name.to_owned());
        }
    }
}

/// `ErrorExit(ERROR_NOFILE, "%s: <what>")`.
fn no_file(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    let m = format!("{}: {what}", g.progname);
    match log::error_exit(g, r.err, ERROR_NOFILE, &m) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// `mris_convert`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let cmdline = get_all_info(g, r.env, &argv, NAME);
    // (the version options are looked at after this line, which a crash loses)
    let mut said = Stdout::default();
    let mut first = Run {
        out: &mut said,
        err: &mut *r.err,
        env: r.env,
        dir: r.dir,
        lost: false,
    };
    let args = program::start(g, &mut first, NAME, args);
    let _ = writeln!(r.out, "{}", argv2cmdline(&argv));
    let _ = r.out.write_all(said.whole());
    let args = args?;
    let mut sg = SurfGlobals::default();
    let (mut o, rest) = parse(g, &mut sg, r, &args)?;
    let required = if o.combine { 3 } else { 2 };
    if rest.is_empty() {
        return Err(help(g, r));
    }
    if rest.len() != required {
        return Err(required_files(r, o.combine));
    }
    let mut call = Call {
        infile: rest[0].clone(),
        second: if o.combine {
            rest[1].clone()
        } else {
            String::new()
        },
        outfile: rest[required - 1].clone(),
        unwritten: Vec::new(),
    };
    check(g, r, &o, &call.infile, &call.outfile)?;
    if paint(&call.outfile) {
        to_paint(g, r, &call)?;
        return Ok(());
    }
    if paint(&call.infile) {
        from_paint(g, r, &call)?;
        return Ok(());
    }
    let mris = input(g, &mut sg, r, &o, &mut call)?;
    let mris = shape(g, &mut sg, r, &mut o, mris, &cmdline)?;
    output(g, &mut sg, r, &mut o, mris, &mut call)?;
    if call.unwritten.is_empty() {
        return Ok(());
    }
    // FS-1964: FreeSurfer ends with status 0
    g.notices.add(
        &FS_1964,
        format!("{NAME}: could not write {}", call.unwritten.join(", ")),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(Fatal::Exit(1))
}

/// The call without its files: status 1.
pub fn required_files(r: &mut Run, combine: bool) -> Fatal {
    if combine {
        let _ = writeln!(r.out, "--combinesurfs option is specified.");
        return fail(r, "ERROR in-file in2-file out-file are required!!!");
    }
    fail(r, "ERROR in-file out-file are required!!!")
}

/// Whether a name's last extension is `w`: a paint file.
fn paint(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| e.eq_ignore_ascii_case("w"))
}

/// A line's `%d %f`: how many were read, and them.
fn number_and_value(g: &mut Globals, line: &[u8]) -> (i32, Option<i32>, Option<f32>) {
    let mut b = Bytes::new(line);
    let mut sc = Scanf::new(&mut b);
    let v = sc.d(&mut g.errno, true);
    let x = sc.f(&mut g.errno, true);
    (sc.finish(&mut g.errno), v, x)
}

/// `convertToWFile(in, out)`: a paint file from a text of a line passed over, the number of vertices and
/// a vertex and a value on each line.
fn to_paint(g: &mut Globals, r: &mut Run, call: &Call) -> Result<(), Fatal> {
    let (infile, outfile) = (&call.infile, &call.outfile);
    let _ = writeln!(r.err, "writing w file {outfile}...");
    let mut out = match CFile::open(r.dir, outfile, "wb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            return Err(no_file(g, r, &format!("Can't create file {outfile}\n")));
        }
    };
    let mut fp = match CFile::open(r.dir, infile, "rb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            return Err(no_file(g, r, &format!("Can't create file {infile}\n")));
        }
    };
    let head = fgetl(g, &mut fp, 299).and_then(|_| fgetl(g, &mut fp, 299));
    let Some(head) = head else {
        // FS-1969: `atoi(NULL)`
        g.notices.add(
            &FS_1969,
            format!("{NAME}: {infile} holds fewer than two lines"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        return Err(no_file(g, r, &format!("{infile} holds no values\n")));
    };
    fwrite2(&mut out, 0);
    fwrite3(&mut out, atoi(&head));
    let (mut l, mut vno) = (0, 0);
    while let Some(line) = fgetl(g, &mut fp, 299) {
        l += 1;
        let (n, v, x) = number_and_value(g, &line);
        vno = v.unwrap_or(vno);
        let mut value = x.unwrap_or(0.0);
        if n != 2 {
            if n < 1 {
                g.notices.add(
                    &FS_1969,
                    format!("{NAME}: line {l} of {infile} holds no vertex: FreeSurfer writes the one before (memory contents for the first; 0 here)"),
                );
            }
            let m = format!(
                "{}: could not scan parms from line {l}: {}.\n",
                g.progname,
                String::from_utf8_lossy(&line)
            );
            log::error_printf(g, r.err, ERROR_BADFILE, &m);
            value = 0.0;
        }
        fwrite3(&mut out, vno);
        fwrite_float(&mut out, value);
    }
    fp.close();
    out.close();
    Ok(())
}

/// `convertFromWFile(in, out)`: a paint file as text.
fn from_paint(g: &mut Globals, r: &mut Run, call: &Call) -> Result<(), Fatal> {
    let (infile, outfile) = (&call.infile, &call.outfile);
    let _ = writeln!(r.err, "writing ascii w file {outfile}...");
    let mut out = match CFile::open(r.dir, outfile, "wb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            return Err(no_file(g, r, &format!("Can't create file {outfile}\n")));
        }
    };
    let mut fp = match CFile::open(r.dir, infile, "rb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            return Err(no_file(g, r, &format!("Can't create file {infile}\n")));
        }
    };
    let (_, lat) = fread2(g, &mut fp);
    let lat = (f64::from(lat as f32) / 10.0) as f32;
    let (_, num) = fread3(&mut fp);
    out.put_bytes(format!("{}\n{num}\n", cfmt::f(f64::from(lat), 3)).as_bytes());
    for _ in 0..num {
        let (_, vno) = fread3(&mut fp);
        let value = fread_float(g, r.err, &mut fp);
        out.put_bytes(format!("{vno}  {}\n", cfmt::f(f64::from(value), 6)).as_bytes());
    }
    out.close();
    fp.close();
    Ok(())
}

/// The surface: a patch (`-p`) on the `.orig` surface beside it, a GIFTI file's surface with its overlays
/// written one by one (`--splitgifti`), or the input's.
fn input(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    call: &mut Call,
) -> Result<Mris, Fatal> {
    let dir = r.dir;
    let infile = call.infile.clone();
    if o.patch {
        return patch(g, sg, r, o, &infile);
    }
    if o.split {
        let read = overlay::read_combined(g, sg, &mut r.io(), dir, &infile)?;
        let Some((mut mris, info)) = read else {
            // FS-1967: the surface that was not read gets the command line
            g.notices.add(
                &FS_1967,
                format!("{NAME}: --splitgifti: {infile} holds no surface that can be read"),
            );
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            return Err(no_file(
                g,
                r,
                &format!("could not read surface file {infile}"),
            ));
        };
        let folder = o.gifti_dir.clone().unwrap_or_default();
        let (status, name) = overlay::separate(g, &mut r.io(), dir, &mut mris, &info, &folder)?;
        call.wrote(status, &name);
        return Ok(mris);
    }
    let _ = writeln!(r.out, "Reading in {infile}");
    // (an STL file holds the faces' own normals)
    let stl = mris_file_name_type(g, &call.outfile) == MRIS_STL_FILE;
    let read = if o.only_written() && !stl {
        read_to_look(g, sg, &mut r.io(), dir, &infile, false)?
    } else {
        readwrite::read(g, sg, &mut r.io(), dir, &infile, false)?
    };
    let Some(mut mris) = read else {
        return Err(no_file(
            g,
            r,
            &format!("could not read surface file {infile}"),
        ));
    };
    if o.reverse {
        let _ = writeln!(r.out, "Reversing faces");
        coords::reverse(g, &mut r.io(), &mut mris, REVERSE_X, 1)?;
    }
    if o.center {
        coords::center(&mut mris);
    }
    Ok(mris)
}

/// `-p`: the patch read onto `<folder>/<hemi>.orig`, the hemisphere the two letters before the name's
/// first dot (`lh` without a dot). FS-1968: a name FreeSurfer's buffer does not hold, or whose dot
/// has no two letters before it.
fn patch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    infile: &str,
) -> Result<Mris, Fatal> {
    let dir = r.dir;
    let name = file_name_only(infile);
    if name.len() >= PATCH_ROOM {
        g.notices.add(
            &FS_1968,
            format!("{NAME}: -p: a patch's name of {} bytes, {PATCH_ROOM} or more, does not fit FreeSurfer's buffer", name.len()),
        );
    }
    let hemi = match name.find('.') {
        None => "lh".to_owned(),
        Some(k) if k >= 2 && name.is_char_boundary(k - 2) => name[k - 2..k].to_owned(),
        Some(k) => {
            g.notices.add(
                &FS_1968,
                format!("{NAME}: -p: no two letters before the first dot of {name}: FreeSurfer reads memory before the name for the hemisphere"),
            );
            name[..k].to_owned()
        }
    };
    let orig = format!("{}/{hemi}.orig", file_name_path(infile));
    let Some(mut mris) = readwrite::read(g, sg, &mut r.io(), dir, &orig, false)? else {
        return Err(no_file(
            g,
            r,
            &format!("could not read surface file {orig}"),
        ));
    };
    if read_patch(g, sg, &mut r.io(), dir, &mut mris, infile, false)? != NO_ERROR {
        return Err(no_file(
            g,
            r,
            &format!("could not read patch file {infile}"),
        ));
    }
    if let Some(name) = &o.orig
        && read_vertex_positions(g, sg, &mut r.io(), dir, &mut mris, name)? != NO_ERROR
    {
        return Err(no_file(
            g,
            r,
            &format!("could not read surface file {name}"),
        ));
    }
    Ok(mris)
}

/// What changes the surface, in FreeSurfer's order: the finer surface, the command lines, the spaces, the
/// Talairach transform, the scale.
fn shape(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &mut Options,
    mut mris: Mris,
    cmdline: &str,
) -> Result<Mris, Fatal> {
    let dir = r.dir;
    if o.upsample.0 > 0 {
        let (n, sort) = o.upsample;
        let _ = writeln!(r.out, "Upsampling {n} times, SortType {sort}");
        let (name, hemisphere) = (mris.fname.clone(), mris.hemisphere);
        let up = upsample_split(g, sg, &mut r.io(), dir, &mut mris, n, sort)?;
        mris = up.ok_or(Fatal::Exit(1))?;
        // FS-1971: the temporary file's name, another in every run, and no hemisphere
        g.notices.add(
            &FS_1971,
            format!("{NAME}: --upsample: the finer surface has the name of FreeSurfer's temporary file and no hemisphere"),
        );
        if !g.notices.reproduce() {
            (mris.fname, mris.hemisphere) = (name, hemisphere);
        }
    }
    if o.delete_commands {
        let _ = writeln!(
            r.err,
            "Deleting {} commands from surface header",
            mris.ncmds
        );
        mris.cmdlines.fill(None);
        mris.ncmds = 0;
    }
    add_command_line(g, r.err, &mut mris, cmdline.as_bytes());
    if o.cras_add {
        let _ = writeln!(r.out, "Adding scanner CRAS to surface xyz");
        shift_cras(&mut mris, true);
    }
    if o.cras_subtract {
        let _ = writeln!(r.out, "Subtracting scanner CRAS from surface xyz");
        shift_cras(&mut mris, false);
    }
    if let Some(from) = o.coords.take() {
        let _ = writeln!(r.out, "Converting to coords of --to-surf surface");
        if copy_coords(&mut r.io(), &mut mris, &from) != 0 {
            return Err(Fatal::Exit(1));
        }
    }
    for (asked, scanner, from, to) in [
        (o.to_scanner || o.real_ras, true, "tkr", "scanner"),
        (o.to_tkr || o.surf_ras, false, "scanner", "tkr"),
    ] {
        if !asked {
            continue;
        }
        if (mris.useRealRAS != 0) == scanner {
            let _ = writeln!(
                r.out,
                "Surface XYZ coordinates are already in {to} space. No conversion needed."
            );
        } else if mris.vg.valid != 0 {
            let _ = writeln!(
                r.out,
                "Converting surface XYZ coordinates from {from} to {to} space."
            );
            if scanner {
                coords::tkr2scanner(g, &mut r.io(), &mut mris)?;
            } else {
                coords::scanner2tkr(g, &mut r.io(), &mut mris)?;
            }
            compute_metric_properties(g, sg, &mut r.io(), &mut mris)?;
        } else {
            let _ = writeln!(
                r.out,
                "Invalid volume geometry. Cannot convert surface XYZ coordinates from {from} to {to} space."
            );
        }
    }
    if let Some(subject) = &o.talairach {
        let mut lta_io = GcaLtaIo { env: r.env };
        let xfm = devolve_xfm(g, r.out, r.err, dir, subject, None, None, &mut lta_io)?;
        let xfm = xfm.into_new().ok_or(Fatal::Exit(1))?;
        let _ = writeln!(r.out, "Applying talairach transform");
        let mut text: Vec<u8> = Vec::new();
        matrix_print(
            g,
            Some(&mut text),
            &mut std::io::sink(),
            r.err,
            Some(&xfm),
            5,
        );
        let _ = r.out.write_all(&text);
        coords::matrix_multiply(g, &mut r.io(), &mut mris, Some(&xfm))?;
    }
    let mut scale = o.scale;
    if o.rescale {
        if mris.group_avg_surface_area == 0.0 {
            return Err(fail(r, "ERROR: cannot rescale a non-group surface"));
        }
        scale = (f64::from(mris.group_avg_surface_area) / f64::from(mris.total_area)).sqrt();
    }
    if scale > 0.0 {
        let _ = writeln!(r.out, "scale = {}", cfmt::f(scale, 6));
        coords::scale(g, &mut mris, scale);
        compute_metric_properties(g, sg, &mut r.io(), &mut mris)?;
    }
    Ok(mris)
}

/// What is asked for, written.
fn output(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &mut Options,
    mut mris: Mris,
    call: &mut Call,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let out = call.outfile.clone();
    if !o.curvatures.is_empty() {
        return curvatures(g, sg, r, o, &mut mris, call);
    }
    if o.annot.is_some() {
        return annotation(g, sg, r, o, &mut mris, call);
    }
    if o.label.is_some() {
        return label(g, sg, r, o, &mut mris, call);
    }
    if let Some(func) = &o.func {
        let m = mri_read_volume(g, r.out, r.err, r.env, dir, func)?;
        let Some(mut m) = m else {
            return Err(fail(r, &format!("ERROR: unable to to read {func}")));
        };
        let s = mri_write(g, r.out, r.err, r.env, dir, &mut m, &out, None, 0)?;
        call.wrote(s, &out);
        return Ok(());
    }
    let kind = mris_file_name_type(g, &out);
    if mris.patch != 0 {
        let s = if kind == MRIS_GIFTI_FILE {
            readwrite::write(g, &mut r.io(), dir, &mut mris, &out)?
        } else {
            write_patch(g, &mut r.io(), dir, &mut mris, &out)
        };
        call.wrote(s, &out);
    } else if o.normals {
        let _ = writeln!(r.out, "Outputting normals {out}");
        let s = if kind == MRIS_ASCII_FILE {
            write_normals_ascii(g, &mut r.io(), dir, &mris, &out)
        } else {
            write_normals(g, &mut r.io(), dir, &mris, &out)?
        };
        call.wrote(s, &out);
    } else if o.neighbors {
        let mut text = String::new();
        for v in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
            let t = mris.topology(v);
            let n = usize::try_from(t.vnum).unwrap_or(0);
            text += &format!("{v:6} {:2}   ", t.vnum);
            for w in t.v.as_deref().unwrap_or(&[]).iter().take(n) {
                text += &format!("{w:6} ");
            }
            text.push('\n');
        }
        if std::fs::write(resolve(dir, &out), text).is_err() {
            return Err(fail(r, &format!("ERROR: opening {out}")));
        }
    } else if o.xyz_only {
        let file = std::fs::File::create(resolve(dir, &out));
        let _ = writeln!(r.out, "Printing only XYZ to ascii file {out}");
        let Ok(mut file) = file else {
            // FS-1964: FreeSurfer writes to the file it could not open
            g.notices
                .add(&FS_1964, format!("{NAME}: could not write {out}"));
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            return Err(fail(r, &format!("ERROR: opening {out}")));
        };
        let mut text = String::new();
        for v in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
            let v = mris.vertex(v);
            let c = [v.x, v.y, v.z].map(|x| cfmt::pad(&cfmt::f(f64::from(x), 4), 9));
            text += &format!("{}\n", c.join(" "));
        }
        let _ = file.write_all(text.as_bytes());
    } else if o.combine {
        let second = readwrite::read(g, sg, &mut r.io(), dir, &call.second, false)?;
        let Some(second) = second else {
            let what = format!("could not read surface file {}", call.second);
            return Err(no_file(g, r, &what));
        };
        if let Some(mut both) = union(g, sg, &mut r.io(), &mris, &second)? {
            let s = readwrite::write(g, &mut r.io(), dir, &mut both, &out)?;
            call.wrote(s, &out);
        }
    } else {
        if o.remove_vol_geom {
            let _ = writeln!(r.out, "Removing Vol Geom");
            mris.vg.valid = 0;
        }
        if kind == MRIS_VOLUME_FILE {
            let _ = writeln!(r.out, "Saving surface xyz {out} as a volume format");
            let mut m = mri_alloc_sequence(g, r.out, r.err, mris.nvertices, 1, 1, MRI_FLOAT, 3)?;
            for (f, field) in ["x", "y", "z"].into_iter().enumerate() {
                copy_mris(g, &mut r.io(), Some(&mut m), &mris, f as i32, field)?;
            }
            let s = mri_write(g, r.out, r.err, r.env, dir, &mut m, &out, None, 0)?;
            call.wrote(s, &out);
        } else {
            let space = if mris.useRealRAS != 0 {
                "SCANNER"
            } else {
                "TKREGISTER"
            };
            let _ = writeln!(r.out, "Saving {out} as a surface in {space} space");
            if let Some(vg) = &o.vol_geom {
                let _ = writeln!(r.out, "Adding Vol Geom");
                get_vol_geom(vg, &mut mris.vg);
            }
            let s = readwrite::write(g, &mut r.io(), dir, &mut mris, &out)?;
            call.wrote(s, &out);
        }
    }
    // (the memory goes with the process)
    larmorx_freesurfer_core::leave::leave(mris);
    Ok(())
}

/// `__convertCurvatureFile`: the overlays (`-c`) written as one file. FS-1963: FreeSurfer goes on with an
/// overlay it could not read (its values 0), status 0.
fn curvatures(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    mris: &mut Mris,
    call: &mut Call,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let all = overlay::read(g, sg, &mut r.io(), dir, mris, &o.curvatures, o.merge)?;
    if !all.unread.is_empty() {
        g.notices.add(
            &FS_1963,
            format!(
                "{NAME}: -c: {} could not be read: FreeSurfer writes zeros in its place, status 0",
                all.unread.join(", ")
            ),
        );
        if !g.notices.reproduce() {
            return Err(fail(
                r,
                &format!("ERROR: could not read overlay {}", all.unread.join(", ")),
            ));
        }
    }
    let out = call.outfile.clone();
    let s = overlay::write(g, &mut r.io(), dir, mris, &all, &out, o.merge)?;
    call.wrote(s, &out);
    Ok(())
}

/// `__convertAnnotFile`: an annotation (`--annot`) in the output's format, or with `--parcstats` each
/// structure's number of a text file at its vertices as an overlay.
fn annotation(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    mris: &mut Mris,
    call: &mut Call,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let out = call.outfile.clone();
    let name = o.annot.clone().unwrap_or_default();
    let ctab = match &o.ctab {
        Some(f) => ctab_read_ascii(g, r.out, r.err, dir, f),
        None => None,
    };
    let s = read_annotation(
        g,
        sg,
        &mut r.io(),
        dir,
        mris,
        &name,
        o.da_num,
        ctab.as_ref(),
    )?;
    if s != NO_ERROR {
        return Err(fail(r, &format!("ERROR: failed to read annotation {name}")));
    }
    let Some(stats) = &o.parcstats else {
        if write_annotation(g, sg, &mut r.io(), dir, mris, &out, o.write_ctab)? != NO_ERROR {
            return Err(fail(r, &format!("ERROR: failed to write annotation {out}")));
        }
        return Ok(());
    };
    let Ok(text) = std::fs::read(resolve(dir, stats)) else {
        g.errno = 0;
        let m = format!("ERROR: can't open file {stats}");
        log::error_exit(g, r.err, ERROR_BADFILE, &m)?;
        return Err(Fatal::Exit(1));
    };
    let mut last: Option<(Vec<u8>, f32)> = None;
    // (`fgets` of 1,023 bytes)
    for line in text
        .split_inclusive(|&c| c == b'\n')
        .flat_map(|l| l.chunks(1023))
    {
        let mut b = Bytes::new(line);
        let mut sc = Scanf::new(&mut b);
        let word = sc.s(&mut g.errno, 1023, true);
        let value = sc.f(&mut g.errno, true);
        if sc.finish(&mut g.errno) < 2 {
            // FS-1966: what is missing is the line's before, or memory contents
            g.notices.add(
                &FS_1966,
                format!("{NAME}: --parcstats: a line of {stats} without a name and a number: FreeSurfer uses the line's before"),
            );
            if !g.notices.reproduce() || last.is_none() && word.is_none() {
                continue;
            }
        }
        let old = last.take().unwrap_or_default();
        let word = word.filter(|w| !w.is_empty()).unwrap_or(old.0);
        let value = value.unwrap_or(old.1);
        let annot = match &mris.ct {
            Some(ct) => ctab_entry_name_to_annotation(g, &word, ct),
            None => -1,
        };
        let mut said = false;
        for v in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
            let v = mris.vertex_mut(v);
            if v.annotation != annot {
                continue;
            }
            v.curv = value;
            if !said {
                said = true;
                let _ = writeln!(
                    r.out,
                    "label: {}, val: {}",
                    String::from_utf8_lossy(&word),
                    cfmt::pad(&cfmt::f(f64::from(value), 9), 9)
                );
            }
        }
        last = Some((word, value));
    }
    let s = match mris_file_name_type(g, &out) {
        MRIS_ASCII_FILE => write_ascii_curvature_file(g, &mut r.io(), dir, mris, &out)?,
        MRIS_GIFTI_FILE => {
            mris_write_gifti(g, &mut r.io(), dir, mris, NIFTI_INTENT_SHAPE, &out, None)?
        }
        _ => write_curvature(g, &mut r.io(), dir, mris, &out, None)?,
    };
    call.wrote(s, &out);
    Ok(())
}

/// `__convertLabelFile`: a label as an annotation of one structure, its name's colour in FreeSurfer's own
/// table (else 220, 20, 20), and with `--labelstats` its values as an overlay. FS-1965: a label that
/// cannot be read crashes FreeSurfer, a vertex outside the surface is written outside its memory.
fn label(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    mris: &mut Mris,
    call: &mut Call,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let (file, name) = o.label.clone().unwrap_or_default();
    let out = call.outfile.clone();
    let label = label_read(g, r.env, r.out, r.err, dir, None, &file)?;
    let mut entry = ColorTableEntry {
        name: name.clone().into_bytes(),
        ri: 220,
        gi: 20,
        bi: 20,
        ai: 255,
        rf: 0.8,
        gf: 0.08,
        bf: 0.08,
        af: 1.0,
        tissue_type: 0,
        count: 0,
    };
    let home = r
        .env
        .get("FREESURFER_HOME")
        .map_or_else(|| "(null)".into(), |h| h.to_string_lossy());
    let lut = format!("{home}/FreeSurferColorLUT.txt");
    if let Some(ct) = ctab_read_ascii(g, r.out, r.err, dir, &lut) {
        let named = ct
            .entries
            .iter()
            .flatten()
            .find(|e| e.name == name.as_bytes());
        if let Some(e) = named {
            entry = (**e).clone();
        }
    }
    let annot = ctab_rgb2_annotation(entry.ri, entry.gi, entry.bi);
    let Some(label) = label else {
        g.notices.add(
            &FS_1965,
            format!("{NAME}: --label: {file} could not be read"),
        );
        if g.notices.reproduce() {
            let _ = r.out.flush();
            return Err(r.crash());
        }
        return Err(fail(
            r,
            &format!("ERROR: reading .label file specified for --label: {file}"),
        ));
    };
    let unknown = ColorTableEntry {
        name: b"unknown".to_vec(),
        ri: 0,
        gi: 0,
        bi: 0,
        ai: 0,
        rf: 0.0,
        gf: 0.0,
        bf: 0.0,
        af: 0.0,
        tissue_type: 0,
        count: 0,
    };
    mris.ct = Some(ColorTable {
        entries: vec![Some(Box::new(unknown)), Some(Box::new(entry))],
        fname: b"miniColorTable".to_vec(),
        version: 2,
        ..ColorTable::default()
    });
    let n = usize::try_from(label.n_points).unwrap_or(0);
    for lv in label.lv.iter().take(n) {
        if !(0..mris.nvertices).contains(&lv.vno) {
            g.notices.add(
                &FS_1965,
                format!("{NAME}: --label: vertex {} of a surface of {} vertices: FreeSurfer writes outside its memory", lv.vno, mris.nvertices),
            );
            if g.notices.reproduce() {
                continue;
            }
            return Err(fail(
                r,
                &format!(
                    "ERROR: {file} holds vertex {}, but the surface has {} vertices",
                    lv.vno, mris.nvertices
                ),
            ));
        }
        let v = mris.vertex_mut(lv.vno as usize);
        v.annotation = annot;
        v.stat = lv.stat;
    }
    let s = match mris_file_name_type(g, &out) {
        MRIS_ANNOT_FILE => write_annotation(g, sg, &mut r.io(), dir, mris, &out, true)?,
        MRIS_GIFTI_FILE => {
            mris_write_gifti(g, &mut r.io(), dir, mris, NIFTI_INTENT_LABEL, &out, None)?
        }
        _ => {
            return Err(fail(
                r,
                &format!("ERROR: unknown file annot file type specified for output: {out}"),
            ));
        }
    };
    if s != NO_ERROR {
        return Err(Fatal::Exit(1));
    }
    mris.ct = None;
    let Some(stats) = &o.labelstats else {
        return Ok(());
    };
    if mris_file_name_type(g, stats) != MRIS_GIFTI_FILE {
        return Err(fail(
            r,
            &format!("ERROR: unknown file file type specified for --labelstats: {stats}"),
        ));
    }
    let s = mris_write_gifti(g, &mut r.io(), dir, mris, NIFTI_INTENT_UNIFORM, stats, None)?;
    if s != NO_ERROR {
        return Err(Fatal::Exit(1));
    }
    Ok(())
}
