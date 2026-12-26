// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2vol`'s registration (`specs/mri_vol2vol.md` §1.1, §4): the files it is read from, and what
//! it becomes once the two volumes are known. It leads from the target's tkregister coordinates to the
//! moving volume's.

use larmorx_core::cscan::{is_c_space, strtof};
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::io::regfile::RegisterInfo;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div64, mul64, narrow};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop};

use super::options::{Change, Options};
use super::{checked_path, error, print, say, say_all};
use crate::input::contents;
use crate::text::doubles;
use crate::transform::{self, Kind, inverse};

/// `ENOENT`.
const NO_FILE: i32 = 2;
/// `EINVAL`.
const INVALID: i32 = 22;

/// `MatrixMultiply(a, b)`: the product in single precision; a matrix that is missing ends the program.
pub fn times(
    p: &mut Process,
    a: Option<&Matrix>,
    b: Option<&Matrix>,
) -> Result<Option<Matrix>, Stop> {
    Ok(match p.matrix_multiply(a, b, None)? {
        Returned::New(m) => Some(m),
        _ => None,
    })
}

pub fn identity(p: &mut Process) -> Result<Matrix, Stop> {
    match p.matrix_identity(4, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// A transform's file as an array.
pub fn read_array(p: &mut Process, name: &[u8]) -> Result<Option<Lta>, Stop> {
    transform::read(p, name, Kind::Named, true)
}

fn known_array(p: &mut Process, name: &[u8]) -> Result<Lta, Stop> {
    let read = read_array(p, name)?;
    read.ok_or_else(|| error(p, &[b"ERROR reading LTA ", name, b" !"]))
}

/// `--reg`: the file as a registration, then as an array.
pub fn from_file(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<(), Stop> {
    let mut got = RegisterRead::default();
    let status = p.read_register(name, &mut got)?;
    let is_lta = extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"lta"));
    if status != 0 && !is_lta {
        // (the C library's `perror`, the first to write on standard error, leaves this one: observed)
        p.errno = INVALID;
    }
    say(p, "\nMatrix from regfile:");
    print(p, got.matrix.as_ref());
    say(p, "");
    if status != 0 {
        return Err(Stop::Exit(1));
    }
    o.subject = got.subject;
    o.registration = got.matrix;
    o.register_file = Some(name.to_vec());
    o.array = Some(known_array(p, name)?);
    Ok(())
}

/// `--lta` and `--lta-inv`.
pub fn from_array(
    p: &mut Process,
    o: &mut Options,
    name: &[u8],
    inverted: bool,
) -> Result<(), Stop> {
    let ends = name
        .iter()
        .rposition(|&c| c == b'.')
        .map(|k| &name[k + 1..]);
    if !ends.is_some_and(|e| e.eq_ignore_ascii_case(b"lta")) {
        let text = b"LTA registration file needs to have .lta extension!";
        return Err(error(p, &[text]));
    }
    let mut lta = known_array(p, name)?;
    let valid = |v: i32| v == 1;
    let ends = lta.xforms.first().map(|t| (t.src.valid, t.dst.valid));
    for (is, side) in [
        (ends.is_some_and(|e| valid(e.0)), &b"src"[..]),
        (ends.is_some_and(|e| valid(e.1)), b"dst"),
    ] {
        if !is {
            let text = [b" has no valid ", side, b" geometry!"].concat();
            return Err(error(p, &[b"ERROR LTA ", name, &text]));
        }
    }
    if larmorx_fs_core::strings::c_str(&lta.subject).is_empty() {
        lta.subject = b"subject-unknown".to_vec();
    }
    o.subject = Some(larmorx_fs_core::strings::c_str(&lta.subject).to_vec());
    if inverted {
        say(p, "Inverting LTA");
        p.lta_invert(&mut lta, LtaInto::Itself)?;
    }
    p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
    let matrix = lta.xforms.first().and_then(|t| t.m_l.clone());
    say(p, "\nMatrix from LTA:");
    print(p, matrix.as_ref());
    say(p, "");
    o.registration = matrix;
    o.register_file = Some(name.to_vec());
    o.array = Some(lta);
    Ok(())
}

/// A transform between the scanners' coordinates as a registration between tkregister's: `(T_src inv(V))
/// inv(T_dst)`, `V` its matrix between voxels (`specs/freesurfer-io.md` §46).
pub fn of_scanners(p: &mut Process, lta: &Lta) -> Result<Option<Matrix>, Stop> {
    let Some(t) = lta.xforms.first() else {
        return Ok(None);
    };
    let [src, dst] = [&t.src, &t.dst].map(|g| p.vox2ras_scanner(g, 0, false));
    let to_voxels = inverse(p, Some(&dst?))?;
    let v = times(p, to_voxels.as_ref(), t.m_l.as_ref())?;
    let v = times(p, v.as_ref(), Some(&src?))?;
    let back = inverse(p, v.as_ref())?;
    let [src, dst] = [&t.src, &t.dst].map(|g| p.vox2ras_tkreg(g));
    let from = times(p, Some(&src?), back.as_ref())?;
    let to = inverse(p, Some(&dst?))?;
    times(p, from.as_ref(), to.as_ref())
}

/// `--fsl`: a matrix, and another that is taken off the registration.
pub struct Fsl {
    pub first: Matrix,
    pub second: Option<Matrix>,
}

impl Fsl {
    pub fn read(p: &mut Process, first: &[u8], second: Option<&[u8]>) -> Result<Fsl, Stop> {
        Ok(Fsl {
            first: fsl_matrix(p, first)?,
            second: second.map(|name| fsl_matrix(p, name)).transpose()?,
        })
    }
}

/// Sixteen numbers, row by row.
fn fsl_matrix(p: &mut Process, name: &[u8]) -> Result<Matrix, Stop> {
    let text = match contents(name) {
        Ok(text) => text,
        Err(e) => {
            p.errno = e;
            return Err(error(p, &[b"ERROR: cannot open ", name]));
        }
    };
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    let mut rest = &text[..];
    for k in 0..16 {
        let start = rest.iter().position(|&c| !is_c_space(c));
        rest = &rest[start.unwrap_or(rest.len())..];
        let (v, used) = strtof(rest);
        if used == 0 {
            let place = format!(", row {}, col {}", k / 4, k % 4);
            let text = b"ERROR: reading ";
            return Err(error(p, &[text, name, place.as_bytes()]));
        }
        rest = &rest[used..];
        m.set(k / 4 + 1, k % 4 + 1, v);
    }
    Ok(m)
}

/// `--mni152reg` (§3.11).
pub fn mni152(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let mut got = RegisterRead::default();
    // (without `--reg`, whatever other registration there is)
    let now = o.registration.take().filter(|_| o.register_file.is_some());
    let Some(now) = now else {
        let home = package_folder(p)?;
        let name = checked_path(p, &[&home, b"/average/mni152.register.dat"])?;
        if p.read_register(&name, &mut got)? != 0 {
            return Err(Stop::Exit(1));
        }
        o.subject = got.subject;
        o.registration = got.matrix;
        o.register_file = Some(name);
        return Ok(());
    };
    let folder = subject_folder(p, o)?;
    let name = checked_path(p, &[&folder, b"/mri/transforms/reg.mni152.2mm.dat"])?;
    if p.read_register(&name, &mut got)? != 0 {
        let subject = o.subject.as_deref().unwrap_or(b"(null)").to_vec();
        let end = b" to create reg.mni152.2mm.dat";
        return Err(error(p, &[b"Run mni152reg --s ", &subject, end]));
    }
    let back = inverse(p, got.matrix.as_ref())?;
    o.registration = times(p, Some(&now), back.as_ref())?;
    say(p, "New MNI152 R");
    print(p, o.registration.as_ref());
    Ok(())
}

/// `$SUBJECTS_DIR/<subject>`.
pub fn subject_folder(p: &mut Process, o: &Options) -> Result<Vec<u8>, Stop> {
    let folder = subjects(p)?;
    let subject = o.subject.as_deref().unwrap_or(b"(null)");
    Ok([&folder, &b"/"[..], subject].concat())
}

/// `SUBJECTS_DIR`, or the end of the program.
pub fn subjects(p: &mut Process) -> Result<Vec<u8>, Stop> {
    let folder = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    folder.ok_or_else(|| error(p, &[b"ERROR: SUBJECTS_DIR undefined."]))
}

/// `FREESURFER_HOME`, or the end of the program.
pub fn package_folder(p: &mut Process) -> Result<Vec<u8>, Stop> {
    let folder = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    folder.ok_or_else(|| error(p, &[b"ERROR: FREESURFER_HOME undefined."]))
}

/// `--tal` (§4.1): the registration to the atlas's small field of view, whose matrix is given back.
pub fn talairach(p: &mut Process, o: &mut Options) -> Result<Option<Matrix>, Stop> {
    subjects(p)?;
    say(p, "\nCompute R for talairach space");
    let subject = o.subject.clone().unwrap_or(b"(null)".to_vec());
    let xtal = match p.devolve_xfm(&subject, None, Some(&o.talairach_file))? {
        Returned::New(m) => Some(m),
        _ => None,
    };
    if xtal.is_none() {
        p.errno = NO_FILE; // (the file that was not there)
    }
    let from_atlas = inverse(p, xtal.as_ref())?;
    let home = package_folder(p)?;
    let end = format!("/average/mni305.cor.subfov{}.reg", o.talairach_size);
    let name = checked_path(p, &[&home, end.as_bytes()])?;
    let mut got = RegisterRead::default();
    if p.read_register(&name, &mut got)? != 0 {
        return Err(Stop::Exit(1));
    }
    o.subject = got.subject;
    let rtal = got.matrix;
    let from_field = inverse(p, rtal.as_ref())?;
    for (title, m) in [
        ("matrix from regfile", &o.registration),
        ("Xtal", &xtal),
        ("Rtal", &rtal),
    ] {
        say(p, &format!("{title} ---------------------- "));
        print(p, m.as_ref());
    }
    let to_atlas = times(p, o.registration.as_ref(), from_atlas.as_ref())?;
    o.registration = times(p, to_atlas.as_ref(), from_field.as_ref())?;
    Ok(rtal)
}

/// §4.5 to §4.10: the registration of `input` to `template`.
pub fn finish(p: &mut Process, o: &Options, input: &Mri, template: &Mri) -> Result<Matrix, Stop> {
    // (from the target to the moving volume, whichever of them is resampled)
    let (target, moving) = if o.inverted {
        (&input.geom, &template.geom)
    } else {
        (&template.geom, &input.geom)
    };
    let mut r = o.registration.clone();
    if o.by_headers {
        say(p, "\nComputing registration based on scanner-to-scanner");
        r = p.tkreg_from_native(target, moving, o.xfm.as_ref().map(|x| &x.1))?;
    }
    if let Some(fsl) = &o.fsl {
        say(p, "\nComputing registration based on fsl registration");
        r = p.fsl_to_tkreg(target, moving, Some(&fsl.first))?;
        if let Some(second) = &fsl.second {
            let second = p.fsl_to_tkreg(target, moving, Some(second))?;
            r = r.zip(second).map(|(mut r, s)| {
                for (i, j) in (1..=4).flat_map(|i| (1..=4).map(move |j| (i, j))) {
                    let v = larmorx_fs_core::sse::sub32(r.at(i, j), s.at(i, j));
                    let one = f32::from(i == j && i < 4);
                    r.set(i, j, larmorx_fs_core::sse::add32(v, one));
                }
                r
            });
        }
    }
    let Some(mut r) = r else {
        p.error_exit(
            codes::BAD_PARM,
            b"ERROR: no registration (R) is specified\n",
        )?;
        return Err(Stop::Exit(1));
    };
    for (change, what) in [
        (&o.rotation, "rotation"),
        (&o.shift, "translation"),
        (&o.shear, "shear"),
    ] {
        if change.asked {
            r = changed(p, change, what, &r)?;
        }
    }
    if let Some(name) = &o.final_registration {
        say_all(p, &[b"Writing final tkRAS-to-tkRAS Matrix to ", name]);
        write(p, name, o.subject.as_deref(), input, &r);
    }
    if o.inverted {
        say(p, "Inverting registration");
        r = inverse(p, Some(&r))?.ok_or(Stop::Exit(1))?;
    }
    say(p, "\nFinal tkRAS-to-tkRAS Matrix is:");
    print(p, Some(&r));
    say(p, "");
    Ok(r)
}

/// A `register.dat` of a volume's voxel sizes.
pub fn write(p: &mut Process, name: &[u8], subject: Option<&[u8]>, m: &Mri, r: &Matrix) {
    let info = RegisterInfo {
        subject,
        inplane: m.geom.xsize,
        betplane: m.geom.zsize,
        intensity: 1.0,
        method: 0,
    };
    p.regio_write_register(name, &info, r);
}

/// `--rot`, `--trans` or `--shear`: `M R`.
fn changed(p: &mut Process, change: &Change, what: &str, r: &Matrix) -> Result<Matrix, Stop> {
    let v = change.numbers;
    let mut m = identity(p)?;
    let small = v.map(narrow);
    let (name, lines) = match what {
        "rotation" => {
            m = p.mri_angles2_rot_mat(v)?;
            let degrees = v.map(|a| div64(mul64(a, 180.0), std::f64::consts::PI));
            let mut lines = doubles("  Angles (deg): %f %f %f\n", &degrees);
            lines.extend(doubles("  Angles (rad): %f %f %f\n", &v));
            ("Rotation", lines)
        }
        "translation" => {
            (1..).zip(small).for_each(|(row, v)| m.set(row, 4, v));
            let lines = doubles("  Trans (mm): %f %f %f\n", &v);
            ("Translation", lines)
        }
        _ => {
            let places = [(1, 2), (1, 3), (2, 3)];
            places
                .iter()
                .zip(small)
                .for_each(|(&(row, col), v)| m.set(row, col, v));
            ("Shear", doubles("  Shear: %f %f %f\n", &v))
        }
    };
    say(p, &format!("Applying {what} matrix (R=M*R)"));
    say(p, "Current Reg Matrix is:");
    print(p, Some(r));
    p.put_out(&lines);
    say(p, &format!("  {name} matrix:"));
    print(p, Some(&m));
    times(p, Some(&m), Some(r))?.ok_or(Stop::Exit(1))
}
