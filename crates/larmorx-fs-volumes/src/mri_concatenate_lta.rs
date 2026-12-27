// SPDX-License-Identifier: Apache-2.0
//! `mri_concatenate_lta` (`specs/freesurfer-longitudinal.md` §1): the linear transform that applies one and then
//! another, one alone (inverted, of another type), or the distance between two.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_859, FS_1168, FS_2086, FS_2087, FS_2088, FS_2089, FS_2090};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::{LinearTransform, lta_type};
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::string_ends_with;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::file_type;
use larmorx_fs_core::volume::vgcopy::VG_IS_EQUAL_THRESHOLD;
use larmorx_fs_core::{Process, Stop};

use crate::ends::{crash, failed};
use crate::formats::AnyFormat;
use crate::text::doubles;
use crate::transform::{self, Kind, inverse};

const HELP: &[u8] = include_bytes!("mri_concatenate_lta.help.txt");
const IDENTITY: &[u8] = b"identity.nofile";

/// The command line's settings.
#[derive(Default)]
struct Options {
    invert: [bool; 2],
    invert_out: bool,
    kind: i32,
    /// `-tal`'s two volumes.
    talairach: Option<[Mri; 2]>,
    /// `-rmsdiff`'s radius and file.
    distance: Option<(f64, Vec<u8>)>,
    subject: Option<Vec<u8>>,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_concatenate_lta");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    let (o, names) = options(p, args)?;
    let [first, second, output @ ..] = names else {
        return Err(usage(p));
    };
    if output.len() != usize::from(o.distance.is_none()) {
        return Err(usage(p));
    }
    p.put_out(b"Read individual LTAs\n");
    let mut one = read(p, first)?;
    if o.invert[0] {
        turn_round(p, &mut one)?;
    }
    if second == IDENTITY {
        if o.distance.is_some() {
            return Err(crash(
                p,
                &FS_2089,
                &[b"ERROR: -rmsdiff needs two transforms, not identity.nofile"],
            ));
        }
        return write(p, &mut one, &output[0], o.kind, "Writing  LTA");
    }
    let two = if string_ends_with(&second.to_ascii_lowercase(), b".xfm") {
        talairach(p, second, &o)?
    } else {
        let mut two = read(p, second)?;
        if o.invert[1] {
            turn_round(p, &mut two)?;
        }
        two
    };
    if let Some((radius, name)) = &o.distance {
        return distance(p, one, two, *radius, name);
    }
    let mut both = combine(p, &one.xforms[0], &two.xforms[0], [one.kind, two.kind])?;
    both.fscale = one.fscale;
    let theirs = || {
        [&one.subject, &two.subject]
            .into_iter()
            .find(|s| known(s))
            .cloned()
    };
    both.subject = o.subject.or_else(theirs).unwrap_or_default();
    if both.subject.len() >= 1024 {
        p.note(&FS_1168, "the whole name kept");
    }
    if o.invert_out {
        p.put_out(b"Inverting output LTA\n");
        p.lta_invert(&mut both, LtaInto::Itself)?;
    }
    write(p, &mut both, &output[0], o.kind, "Writing combined LTA")
}

fn known(subject: &[u8]) -> bool {
    !subject.is_empty() && subject != b"subject-unknown"
}

fn usage(p: &mut Process) -> Stop {
    p.put_err(HELP);
    Stop::Exit(1)
}

fn name_of(p: &Process, rest: &[&[u8]]) -> Vec<u8> {
    [&p.progname[..], b": ", &rest.concat()].concat()
}

/// The library's error and the end with its status.
fn end<T>(p: &mut Process, code: i32, message: &[u8]) -> Result<T, Stop> {
    p.error_exit(code, message)?;
    Err(Stop::Exit(1))
}

/// The options, and the names that follow them.
fn options<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        let name = name.to_ascii_lowercase();
        let takes = match &name[..] {
            b"out_type" | b"subject" => 1,
            b"tal" | b"rmsdiff" => 2,
            _ => 0,
        };
        if after.len() < takes {
            // (a missing name is met only when it is used, and by then the transforms are missing too)
            match (&name[..], after) {
                (b"subject", []) => return Err(usage(p)),
                (b"rmsdiff", [radius]) => {
                    let radius = sscanf_f64(radius).unwrap_or_default();
                    p.put_err(&doubles("Computing RMS diff Rad=%f\n", &[radius]));
                    return Err(usage(p));
                }
                _ => {}
            }
            let what = format!(" needs {takes} value{}", if takes > 1 { "s" } else { "" });
            return Err(crash(p, &FS_2090, &[b"ERROR: ", arg, what.as_bytes()]));
        }
        let (values, after) = after.split_at(takes);
        rest = after;
        match &name[..] {
            b"invert1" => {
                o.invert[0] = true;
                p.put_err(b"invert the first LTA before applying it \n");
            }
            b"invert2" => {
                o.invert[1] = true;
                p.put_err(b"invert the second LTA before applying it \n");
            }
            b"invertout" => {
                o.invert_out = true;
                p.put_err(b"invert the output LTA\n");
            }
            b"out_type" => {
                o.kind = atoi(&values[0]);
                p.put_err(format!("set final LTA type to {}\n", o.kind).as_bytes());
            }
            b"subject" => o.subject = Some(values[0].clone()),
            b"tal" => {
                for (what, name) in [&b"src"[..], b"dst"].into_iter().zip(values) {
                    p.put_err(&[b"Talairach xfrm ", what, b" file is ", name, b"\n"].concat());
                }
                let mut header = |name: &[u8]| -> Result<Mri, Stop> {
                    match p.read_header(name, ftype::UNKNOWN)? {
                        Some(m) => Ok(m),
                        None => end(
                            p,
                            codes::BAD_PARM,
                            &[b"Could not read file ", name, b"\n"].concat(),
                        ),
                    }
                };
                o.talairach = Some([header(&values[0])?, header(&values[1])?]);
            }
            b"rmsdiff" => {
                let radius = sscanf_f64(&values[0]).unwrap_or_default();
                p.put_err(&doubles("Computing RMS diff Rad=%f\n", &[radius]));
                o.distance = Some((radius, values[1].clone()));
            }
            b"help" => {
                p.put_out(HELP);
                return Err(Stop::Exit(0));
            }
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(usage(p));
            }
        }
    }
    Ok((o, rest))
}

/// A transform's file.
fn read(p: &mut Process, name: &[u8]) -> Result<Lta, Stop> {
    if name != IDENTITY && p.transform_file_name_type(name) == file_type::MORPH {
        return Err(crash(
            p,
            &FS_2087,
            &[b"ERROR: ", name, b" is not a linear transform"],
        ));
    }
    let Some(lta) = transform::read(p, name, Kind::Named, true)? else {
        return Err(crash(
            p,
            &FS_2086,
            &[b"ERROR: could not read the transform ", name],
        ));
    };
    if lta.xforms.first().is_none_or(|t| t.m_l.is_none()) {
        p.note(
            &FS_859,
            "an error (FreeSurfer reads past the file's transforms)",
        );
        return Err(failed(p, &[b"ERROR: ", name, b" holds no transform"]));
    }
    Ok(lta)
}

/// A transform inverted, its volumes exchanged.
fn turn_round(p: &mut Process, lta: &mut Lta) -> Result<(), Stop> {
    let lt = &mut lta.xforms[0];
    if lt.src.valid == 0 || lt.dst.valid == 0 {
        let line = "WARNING:********************************************************\n";
        let what = "WARNING:dst or src volume is invalid.  Inverse likely wrong.\n";
        p.put_err([line, what, line].concat().as_bytes());
    }
    lt.m_l = inverse(p, lt.m_l.as_ref())?;
    std::mem::swap(&mut lt.src, &mut lt.dst);
    Ok(())
}

/// The second transform from an `.xfm`: between scanner coordinates, whatever the file says.
fn talairach(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    if o.invert[1] {
        let what = name_of(p, &[b"LTA2 is talairach.xfm, and shouldn't be inverted "]);
        return end(p, codes::BAD_FILE, &what);
    }
    let mut lta = read(p, name)?;
    lta.kind = lta_type::LINEAR_RAS_TO_RAS;
    if let Some([src, dst]) = &o.talairach {
        p.lta_modify_src_dst_geom(&mut lta, Some(src), Some(dst), VG_IS_EQUAL_THRESHOLD)?;
    }
    if lta.xforms[0].src.valid == 0 || lta.xforms[0].dst.valid == 0 {
        let what = b"pls use -tal option to give talairach src and template filenames";
        let what = name_of(p, &[what]);
        return end(p, codes::BAD_FILE, &what);
    }
    Ok(lta)
}

/// `-rmsdiff`: the distance between two transforms.
fn distance(
    p: &mut Process,
    mut one: Lta,
    mut two: Lta,
    radius: f64,
    name: &[u8],
) -> Result<i32, Stop> {
    for lta in [&mut one, &mut two] {
        p.lta_change_type(lta, lta_type::REGISTER_DAT)?;
    }
    let [Some(a), Some(b)] = [&one, &two].map(|l| l.xforms[0].m_l.as_ref()) else {
        return Err(crash(
            p,
            &FS_2089,
            &[b"ERROR: a transform without a matrix"],
        ));
    };
    let rms = p.rms_reg_diff_mj(a, b, radius)?;
    if name != b"nofile" {
        let Ok(mut file) = CFile::open(name, b"w") else {
            return Err(crash(p, &FS_2089, &[b"ERROR: could not create ", name]));
        };
        file.write_bytes(&doubles("%20.10f\n", &[rms]));
        let _ = file.close();
    }
    p.put_out(&doubles("rms %20.10f\n", &[rms]));
    Ok(0)
}

/// A transform's matrix between scanner coordinates.
fn between_scanners(
    p: &mut Process,
    lt: &LinearTransform,
    kind: i32,
) -> Result<Option<Matrix>, Stop> {
    match kind {
        lta_type::LINEAR_RAS_TO_RAS => Ok(lt.m_l.clone()),
        lta_type::LINEAR_VOX_TO_VOX => {
            let (to, from) = (p.vg_i_to_r(&lt.dst)?, p.vg_r_to_i(&lt.src)?);
            let right = product(p, lt.m_l.as_ref(), from.as_ref())?;
            product(p, Some(&to), right.as_ref())
        }
        _ => {
            let what = name_of(p, &[b"unknown transform type for LTA1"]);
            end(p, codes::BAD_FILE, &what)
        }
    }
}

/// `MatrixMultiply` into a new matrix.
fn product(
    p: &mut Process,
    a: Option<&Matrix>,
    b: Option<&Matrix>,
) -> Result<Option<Matrix>, Stop> {
    Ok(match p.matrix_multiply(a, b, None)? {
        Returned::New(m) => Some(m),
        _ => None,
    })
}

/// The first transform and then the second, between scanner coordinates.
fn combine(
    p: &mut Process,
    one: &LinearTransform,
    two: &LinearTransform,
    kinds: [i32; 2],
) -> Result<Lta, Stop> {
    if p.vg_is_equal(&one.dst, &two.src, VG_IS_EQUAL_THRESHOLD) == 0 {
        p.put_out(b"Warning: dst volume of lta1 doesn't match src volume of lta2\nVolume geometry for lta1-dst: \n");
        p.vg_print(&one.dst, false);
        p.put_out(b"Volume geometry for lta2-src:\n");
        p.vg_print(&two.src, false);
    }
    p.put_out(b"Combining the two LTAs to get a RAS-to-RAS from src of LTA1 to dst of LTA2...\n");
    let first = between_scanners(p, one, kinds[0])?;
    let second = between_scanners(p, two, kinds[1])?;
    let mut both = p.lta_alloc(1, None)?;
    both.kind = lta_type::LINEAR_RAS_TO_RAS;
    let lt = &mut both.xforms[0];
    lt.m_l = product(p, second.as_ref(), first.as_ref())?;
    (lt.x0, lt.y0, lt.z0, lt.sigma) = (0.0, 0.0, 0.0, 1.0);
    lt.src = one.src.clone();
    lt.dst = two.dst.clone();
    Ok(both)
}

/// The output: MINC's text by an `.xfm`'s name, else the array changed to the type asked for.
fn write(
    p: &mut Process,
    lta: &mut Lta,
    name: &[u8],
    kind: i32,
    saying: &str,
) -> Result<i32, Stop> {
    if string_ends_with(&name.to_ascii_lowercase(), b".xfm") {
        minc(p, lta, name)?;
    } else {
        p.lta_change_type(lta, kind)?;
        p.put_out(&[saying.as_bytes(), b" to file ", name, b"...\n"].concat());
        let Ok(text) = p.lta_print_text(lta) else {
            return Err(crash(p, &FS_859, &[b"ERROR: a transform without a matrix"]));
        };
        match CFile::open(name, b"w") {
            Ok(mut file) => {
                file.write_bytes(&text);
                let _ = file.close();
            }
            Err(e) => {
                p.errno = e;
                let what = name_of(p, &[b"can't create file ", name]);
                return end(p, codes::BAD_FILE, &what);
            }
        }
    }
    let done = [&p.progname[..], b" successful.\n"].concat();
    p.put_out(&done);
    Ok(0)
}

/// MINC's text of the transform.
fn minc(p: &mut Process, lta: &Lta, name: &[u8]) -> Result<(), Stop> {
    let lt = &lta.xforms[0];
    let mut text = b"MNI Transform File\n%Generated by ".to_vec();
    text.extend_from_slice(&p.progname);
    text.extend_from_slice(&[b" src ", &lt.src.fname[..], b" dst ", &lt.dst.fname].concat());
    text.extend_from_slice(b"\n\nTransform_Type = Linear;\nLinear_Transform =\n");
    let m = match lta.kind {
        lta_type::LINEAR_RAS_TO_RAS | lta_type::LINEAR_VOX_TO_VOX => {
            between_scanners(p, lt, lta.kind)?
        }
        _ => None,
    };
    if let Some(m) = m {
        for r in 1..=3 {
            let row = [1, 2, 3, 4].map(|c| m.at(r, c));
            text.extend_from_slice(&crate::text::floats(
                "      %f       %f       %f       %f",
                &row,
            ));
            text.extend_from_slice(if r == 3 { b";\n" } else { b"\n" });
        }
    }
    match CFile::open(name, b"w") {
        Ok(mut file) => {
            file.write_bytes(&text);
            let _ = file.close();
            Ok(())
        }
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &[b"ltMNIwrite: could not open file ", name].concat(),
            );
            if p.mode().fix() {
                p.note(&FS_2088, "status 1");
                return Err(Stop::Exit(1));
            }
            p.note(&FS_2088, "status 0");
            Ok(())
        }
    }
}
