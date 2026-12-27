// SPDX-License-Identifier: Apache-2.0
//! `mri_map_cpdat` (`specs/freesurfer-longitudinal.md` §2): a file of control points brought to another volume's space by a
//! linear transform, or many subjects' files to the MNI305 space.

use larmorx_core::defects::{Defect, FS_859, FS_2088, FS_2091, FS_2092};
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::ControlPoints;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{narrow, widen};
use larmorx_fs_core::{Process, Stop};

use crate::ends::failed;
use crate::formats::AnyFormat;
use crate::input::contents;
use crate::transform::{self, Kind, inverse};

const HELP: &[u8] = include_bytes!("mri_map_cpdat.help.txt");
/// The room FreeSurfer has for a file's name with `-slf`.
const NAME: usize = 2000;

/// The command line's settings.
#[derive(Default)]
struct Options {
    input: Vec<u8>,
    output: Vec<u8>,
    transform: Vec<u8>,
    list: Vec<u8>,
    /// The subject of `-tomni305` or `-frommni305`, and whether it is the second.
    subject: Option<(Vec<u8>, bool)>,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_map_cpdat");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    let o = options(p, args)?;
    let lacking = if o.output.is_empty() {
        Some("an output control file")
    } else if !o.list.is_empty() {
        None
    } else if o.input.is_empty() {
        Some("an input control file")
    } else if o.transform.is_empty() && o.subject.is_none() {
        Some("an LTA file")
    } else {
        None
    };
    if let Some(what) = lacking {
        p.put_out(format!("ERROR: need to specify {what}\n").as_bytes());
        p.put_out(HELP);
        return Ok(1);
    }
    if !o.list.is_empty() {
        let points = subjects_points(p, &o.list)?;
        p.put_out(format!("Found {} control points total\n", points.len()).as_bytes());
        return write(p, &points, 0, &o.output);
    }
    let Some(got) = p.mri_read_control_points(&o.input)? else {
        return Ok(1);
    };
    p.put_out(b"Reading LTA\n");
    let mut lta = match &o.subject {
        Some((subject, back)) => subjects_transform(p, subject, *back)?,
        None => transform::read(p, &o.transform, Kind::Named, false)?.ok_or(Stop::Exit(1))?,
    };
    if lta.xforms.first().is_none_or(|t| t.m_l.is_none()) {
        p.note(
            &FS_859,
            "an error (FreeSurfer reads past the file's transforms)",
        );
        return Err(failed(
            p,
            &[b"ERROR: ", &o.transform, b" holds no transform"],
        ));
    }
    p.lta_print(&lta)?;
    p.put_out(b"Mapping control points...\n");
    let m = between(p, &mut lta, got.use_real_ras)?;
    let points = mapped(p, &m, &got.points)?;
    p.put_out(b"Writing control points...\n");
    write(p, &points, got.use_real_ras, &o.output)
}

/// The options: read while a word with a dash has another after it.
fn options(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let [arg, value, after @ ..] = rest {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        let name = name.strip_prefix(b"-").unwrap_or(name).to_ascii_lowercase();
        rest = after;
        let (to, before, end) = match &name[..] {
            b"in" => (&mut o.input, "--in:  Using ", " as input file."),
            b"out" => (&mut o.output, "--out: Using ", " as output file."),
            b"lta" => (&mut o.transform, "--lta: Using ", " as transform."),
            b"slf" => (&mut o.list, "--slf: Using ", " as subjectlist."),
            b"tomni305" | b"frommni305" => {
                o.subject = Some((value.clone(), name[0] == b'f'));
                continue;
            }
            _ => {
                let arg = arg.to_ascii_uppercase();
                p.put_err(&[b"\n\nERROR: Option: ", &arg[..], b" unknown !! \n\n"].concat());
                return Err(Stop::Exit(1));
            }
        };
        to.clone_from(value);
        p.put_out(&[before.as_bytes(), value, end.as_bytes(), b"\n"].concat());
    }
    Ok(o)
}

/// The points written; FS-2088 for a file that cannot be made.
fn write(p: &mut Process, points: &[[f64; 3]], real: i32, name: &[u8]) -> Result<i32, Stop> {
    let done = p.mri_write_control_points(points, real, name) == codes::NONE;
    if !done {
        let fix = p.mode().fix();
        p.note(&FS_2088, if fix { "status 1" } else { "status 0" });
        return Ok(i32::from(fix));
    }
    Ok(0)
}

/// `MatrixMultiply` into a new matrix.
fn product(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_multiply(Some(a), Some(b), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// Points brought through a matrix, in single precision.
fn mapped(p: &mut Process, m: &Matrix, points: &[[f64; 3]]) -> Result<Vec<[f64; 3]>, Stop> {
    let mut at = Matrix::zeros(4, 1, MATRIX_REAL);
    at.set(4, 1, 1.0);
    let mut out = Vec::with_capacity(points.len());
    for q in points {
        for (r, &v) in (1..).zip(q) {
            at.set(r, 1, narrow(v));
        }
        let to = product(p, m, &at)?;
        out.push([1, 2, 3].map(|r| widen(to.at(r, 1))));
    }
    Ok(out)
}

/// The matrix between the two volumes' coordinates of the kind that the points are in.
fn between(p: &mut Process, lta: &mut Lta, real: i32) -> Result<Matrix, Stop> {
    let lt = &lta.xforms[0];
    for (valid, side) in [(lt.src.valid, "src"), (lt.dst.valid, "dst")] {
        if valid == 0 {
            let what = format!("MRImapControlPoints LTA {side} geometry not valid!\n");
            return end(p, what.as_bytes());
        }
    }
    if !(0..=1).contains(&real) {
        let what = format!("MRImapControlPoints has bad useRealRAS flag {real}\n");
        return end(p, what.as_bytes());
    }
    let (src, dst) = (lt.src.clone(), lt.dst.clone());
    let (from, to) = if real == 0 {
        (p.vox2ras_tkreg(&src)?, p.vox2ras_tkreg(&dst)?)
    } else {
        (p.vg_i_to_r(&src)?, p.vg_i_to_r(&dst)?)
    };
    p.lta_change_type(lta, lta_type::LINEAR_VOX_TO_VOX)?;
    let back = inverted(p, &from)?;
    let v = lta.xforms[0].m_l.clone().ok_or(Stop::Exit(1))?;
    let right = product(p, &v, &back)?;
    product(p, &to, &right)
}

fn inverted(p: &mut Process, m: &Matrix) -> Result<Matrix, Stop> {
    match inverse(p, Some(m))? {
        Some(i) => Ok(i),
        None => Err(failed(p, &[b"ERROR: a volume's matrix cannot be inverted"])),
    }
}

/// The library's error and the end with status 252.
fn end<T>(p: &mut Process, message: &[u8]) -> Result<T, Stop> {
    p.error_exit(codes::BAD_PARM, message)?;
    Err(Stop::Exit(1))
}

/// A file in a subject's folder.
fn file_of(p: &mut Process, subject: &[u8], file: &str) -> Vec<u8> {
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    [&folder[..], b"/", subject, b"/", file.as_bytes()].concat()
}

fn header(p: &mut Process, name: &[u8]) -> Result<Mri, Stop> {
    p.read_header(name, ftype::UNKNOWN)?.ok_or(Stop::Exit(1))
}

const ORIG: &str = "mri/orig.mgz";
const XFM: &str = "mri/transforms/talairach.xfm";
const AVERAGE: &[u8] = b"fsaverage";

/// A subject's `talairach.xfm` with its volumes (`back`: from MNI305 to the subject).
fn subjects_transform(p: &mut Process, subject: &[u8], back: bool) -> Result<Lta, Stop> {
    let xfm = file_of(p, subject, XFM);
    let mut lta = transform::read(p, &xfm, Kind::Named, false)?.ok_or(Stop::Exit(1))?;
    let names = [file_of(p, subject, ORIG), file_of(p, AVERAGE, ORIG)];
    let src = header(p, &names[0])?;
    let dst = header(p, &names[1])?;
    lta.kind = lta_type::LINEAR_RAS_TO_RAS;
    if let Some(lt) = lta.xforms.first_mut() {
        p.get_vol_geom(&src.geom, &mut lt.src);
        p.get_vol_geom(&dst.geom, &mut lt.dst);
        if back {
            lt.m_l = inverse(p, lt.m_l.as_ref())?;
            std::mem::swap(&mut lt.src, &mut lt.dst);
        }
    }
    Ok(lta)
}

/// `-slf`: every subject's points in `fsaverage`'s surface coordinates.
fn subjects_points(p: &mut Process, list: &[u8]) -> Result<Vec<[f64; 3]>, Stop> {
    p.put_out(&[b"  GetTalControlPointsSFile(): opening ", list, b"\n"].concat());
    let Ok(text) = contents(list) else {
        p.put_out(&[b"ERROR: cannot open ", list, b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    let subjects = crate::script::words(&text);
    let found = format!(
        "   GetTalControlPointsSFile(): Found {} subjects\n",
        subjects.len()
    );
    p.put_out(found.as_bytes());
    if subjects.is_empty() {
        p.put_out(&[b" ERROR: no subjects found in ", list, b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    // (the files are read twice, as their messages tell)
    let read = |p: &mut Process, s: &[u8]| -> Result<Option<ControlPoints>, Stop> {
        let name = file_of(p, s, "tmp/control.dat");
        long(p, &name, &FS_2091);
        if !file_exists(&name) {
            return Ok(None);
        }
        p.mri_read_control_points(&name)
    };
    let mut total = 0;
    for s in &subjects {
        total += read(p, s)?.map_or(0, |g| g.points.len());
    }
    let counted = format!(
        "  GetTalControlPoints(): nsubjects = {}, nctot = {total}\n",
        subjects.len()
    );
    p.put_out(counted.as_bytes());
    let mut out = Vec::with_capacity(total);
    for s in &subjects {
        let Some(got) = read(p, s)? else {
            continue;
        };
        let m = to_average(p, s, got.use_real_ras)?;
        out.extend(mapped(p, &m, &got.points)?);
    }
    Ok(out)
}

/// FS-2091: a name that FreeSurfer has no room for.
fn long(p: &mut Process, name: &[u8], defect: &'static Defect) {
    if name.len() >= NAME {
        p.note(defect, "the whole name kept");
    }
}

/// The matrix from a subject's surface coordinates (or the scanner's: FS-2092) to `fsaverage`'s surface coordinates.
fn to_average(p: &mut Process, subject: &[u8], real: i32) -> Result<Matrix, Stop> {
    let read = |p: &mut Process, s: &[u8]| -> Result<Option<Mri>, Stop> {
        let name = file_of(p, s, ORIG);
        p.put_out(&[&name[..], b"\n"].concat());
        p.read_header(&name, ftype::UNKNOWN)
    };
    let Some(average) = read(p, AVERAGE)? else {
        return lacking(p);
    };
    let Some(own) = read(p, subject)? else {
        return lacking(p);
    };
    let name = file_of(p, subject, XFM);
    p.put_out(&[&name[..], b"\n"].concat());
    let lta = transform::read(p, &name, Kind::Named, false)?;
    let Some(x) = lta.and_then(|l| l.xforms.into_iter().next()?.m_l) else {
        p.put_out(&[b"ERROR: reading ", &name[..], b"\n"].concat());
        return lacking(p);
    };
    let (tf, nf) = (p.vox2ras_tkreg(&average.geom)?, p.vg_i_to_r(&average.geom)?);
    let (ts, ns) = (p.vox2ras_tkreg(&own.geom)?, p.vg_i_to_r(&own.geom)?);
    let nf = inverted(p, &nf)?;
    let m = product(p, &tf, &nf)?;
    let m = product(p, &m, &x)?;
    if real != 0 {
        if p.mode().fix() {
            p.note(&FS_2092, "scanner coordinates taken as such");
            return Ok(m);
        }
        p.note(&FS_2092, "scanner coordinates taken for the surfaces'");
    }
    let ts = inverted(p, &ts)?;
    let m = product(p, &m, &ns)?;
    product(p, &m, &ts)
}

/// A matrix that a missing file leaves out: the library's message about it, and its end.
fn lacking(p: &mut Process) -> Result<Matrix, Stop> {
    p.matrix_multiply(None, None, None)?;
    Err(Stop::Exit(1))
}
