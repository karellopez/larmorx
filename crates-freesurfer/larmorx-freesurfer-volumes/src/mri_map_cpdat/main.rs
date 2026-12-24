// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_map_cpdat -in <points> -out <points> -lta <transform>` (`mri_map_cpdat.cpp`): a control-point
//! file (`control.dat`, the points a user adds by hand for the intensity normalization) mapped to
//! another space by a linear transform; `-tomni305 <subject>` and `-frommni305 <subject>` take the
//! subject's `talairach.xfm`; `-slf <list>` gathers the points of every subject in a list in
//! `fsaverage`'s space. The options are read while the next argument starts with `-` and another
//! follows it (`argc > 1`): what comes after is not looked at.
//!
//! recon-all: `-long`, and `-base` with control points (`mri_map_cpdat -in <tp>/tmp/control.dat -out
//! ... -lta <tp>_to_<base>.lta`).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-longitudinal.md`): FS-2088 (an
//! output that is not written), FS-2091 (long names), FS-2092 (`-slf` with scanner coordinates).

use std::io::Write;

use larmorx_core::defects::{FS_859, FS_2088};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::ctrpoints::{
    ControlInfo, MPoint, mri_read_control_points, mri_write_control_points,
};
use larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN;
use larmorx_freesurfer_io::mriio::mri_read_header;
use larmorx_freesurfer_mri::lta::Lta;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::ltaconv::lta_set_vol_geom;
use larmorx_freesurfer_volume::ltaops::lta_print;
use larmorx_freesurfer_volume::ltawrite::lta_read;

use super::points::{map_control_points, subjects_dir, tal_control_points};
use crate::program::{self, Run, start_plain};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_map_cpdat";

/// The entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// What the options give.
#[derive(Default)]
struct Options {
    cpin: String,
    cpout: String,
    lta: String,
    list: String,
    subject: String,
    to_mni305: bool,
    from_mni305: bool,
}

const USAGE: &str = " <Required Arguments>\n\n\
\x20 Maps a control.dat file to a different space using an LTA\n\n\
\x20 -in  <file>      input  control point txt file\n\
\x20 -out <file>      output control point txt file\n\
\x20 -lta <file>      lta transform file to be applied\n\
\x20 -tomni305 <subject>  get lta from talairach.xfm\n\
\x20 -frommni305 <subject>  get lta from talairach.xfm\n\
\x20 -slf subjectlistfile : maps all control points from all subjects listed in the text/ascii subjectlistfile to mni305 (talairach) space\n\
\x20 \n";

/// What is missing, then the usage, status 1.
fn missing(g: &Globals, r: &mut Run, what: &str) -> Fatal {
    let _ = write!(
        r.out,
        "ERROR: need to specify an {what} file\n\n{}{USAGE}",
        g.progname
    );
    Fatal::Exit(1)
}

fn options(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut i = 0;
    while i + 1 < args.len() && args[i].starts_with('-') {
        let arg = &args[i];
        let dashes = if arg[1..].starts_with('-') { 2 } else { 1 };
        // (`StrUpper` changes the argument itself, which the message prints)
        let option = arg[dashes..].to_ascii_uppercase();
        let value = args[i + 1].clone();
        match option.as_str() {
            "IN" => {
                let _ = writeln!(r.out, "--in:  Using {value} as input file.");
                o.cpin = value;
            }
            "OUT" => {
                let _ = writeln!(r.out, "--out: Using {value} as output file.");
                o.cpout = value;
            }
            "LTA" => {
                let _ = writeln!(r.out, "--lta: Using {value} as transform.");
                o.lta = value;
            }
            "SLF" => {
                let _ = writeln!(r.out, "--slf: Using {value} as subjectlist.");
                o.list = value;
            }
            "TOMNI305" => {
                o.subject = value;
                o.to_mni305 = true;
            }
            "FROMMNI305" => {
                o.subject = value;
                o.from_mni305 = true;
            }
            _ => {
                g.stderr.mark_cxx_message();
                let _ = write!(
                    r.err,
                    "\n\nERROR: Option: {}{option} unknown !! \n\n",
                    &arg[..dashes]
                );
                return Err(Fatal::Exit(1));
            }
        }
        i += 2;
    }
    Ok(o)
}

/// `LTAloadTalairachXFM(subject)`, or its inverse: the subject's `talairach.xfm` between its
/// `orig.mgz` and `fsaverage`'s.
fn talairach(
    g: &mut Globals,
    r: &mut Run,
    subject: &str,
    inverse: bool,
) -> Result<Option<Lta>, Fatal> {
    let sd = subjects_dir(r);
    let name = format!("{sd}/{subject}/mri/transforms/talairach.xfm");
    let mut io = GcaLtaIo { env: r.env };
    let Some(mut lta) = lta_read(g, r.out, r.err, r.dir, &name, &mut io)? else {
        return Ok(None);
    };
    if inverse {
        // in place: an inverse that fails keeps what it wrote
        let m = lta.xforms[0].m_l.clone();
        matrix_inverse(g, r.out, r.err, m.as_ref(), lta.xforms[0].m_l.as_mut())?;
    }
    let mut header = |name: String| -> Result<Option<Mri>, Fatal> {
        mri_read_header(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &name,
            MRI_VOLUME_TYPE_UNKNOWN,
        )
    };
    let Some(orig) = header(format!("{sd}/{subject}/mri/orig.mgz"))? else {
        return Ok(None);
    };
    let Some(fsa) = header(format!("{sd}/fsaverage/mri/orig.mgz"))? else {
        return Ok(None);
    };
    if inverse {
        lta_set_vol_geom(&mut lta, &fsa, &orig);
    } else {
        lta_set_vol_geom(&mut lta, &orig, &fsa);
    }
    Ok(Some(lta))
}

/// `MRIwriteControlPoints`, whose error FreeSurfer's program does not look at (FS-2088).
fn write(
    g: &mut Globals,
    r: &mut Run,
    points: &[MPoint],
    count: i32,
    use_real_ras: i32,
    name: &str,
) -> Result<(), Fatal> {
    if mri_write_control_points(g, r.env, r.err, r.dir, points, count, use_real_ras, name) != 0 {
        g.notices.add(
            &FS_2088,
            format!("{NAME}: {name} is not written, and FreeSurfer ends as if it were (status 0)"),
        );
        if g.notices.fix() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = start_plain(g, r, NAME, args)?;
    let o = options(g, r, &args)?;
    if o.cpout.is_empty() {
        return Err(missing(g, r, "output control"));
    }
    if !o.list.is_empty() {
        let Some(points) = tal_control_points(g, r, &o.list)? else {
            return Err(Fatal::Exit(1));
        };
        let n = i32::try_from(points.len()).unwrap_or(i32::MAX);
        let _ = writeln!(r.out, "Found {n} control points total");
        return write(g, r, &points, n, 0, &o.cpout);
    }
    if o.cpin.is_empty() {
        return Err(missing(g, r, "input control"));
    }
    if o.lta.is_empty() && o.subject.is_empty() {
        return Err(missing(g, r, "LTA"));
    }
    let mut info = ControlInfo::default();
    let read = mri_read_control_points(g, r.env, r.out, r.err, r.dir, &o.cpin, &mut info)?;
    let Some(points) = read else {
        return Err(Fatal::Exit(1));
    };
    let _ = r.out.write_all(b"Reading LTA\n");
    let _ = r.out.flush();
    let mut lta = None;
    if o.subject.is_empty() {
        let mut io = GcaLtaIo { env: r.env };
        lta = lta_read(g, r.out, r.err, r.dir, &o.lta, &mut io)?;
    } else {
        if o.to_mni305 {
            lta = talairach(g, r, &o.subject, false)?;
        }
        if o.from_mni305 {
            lta = talairach(g, r, &o.subject, true)?;
        }
    }
    let Some(mut lta) = lta else {
        return Err(Fatal::Exit(1));
    };
    lta_print(g, r.err, r.out, &lta)?;
    let _ = r.out.write_all(b"Mapping control points...\n");
    let _ = r.out.flush();
    if lta.xforms.is_empty() {
        g.notices.add(
            &FS_859,
            format!(
                "{NAME}: {} holds no transform: FreeSurfer reads past its array",
                o.lta
            ),
        );
        let _ = writeln!(r.err, "{NAME}: {} holds no transform", o.lta);
        return Err(Fatal::Exit(1));
    }
    let mapped = map_control_points(g, r, &points, info.use_real_ras, &mut lta)?;
    let _ = r.out.write_all(b"Writing control points...\n");
    let _ = r.out.flush();
    write(g, r, &mapped, info.count, info.use_real_ras, &o.cpout)
}
