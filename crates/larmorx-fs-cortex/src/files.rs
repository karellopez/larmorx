// SPDX-License-Identifier: Apache-2.0
//! The files of a subject that several of these programs read: a number per vertex and labels.

use larmorx_core::defects::FS_621;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::{file_exists, has_folder, path_of};
use larmorx_fs_core::io::{CFile, errno_of, ftype};
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::arith::Elem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format, name_to_read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::streams::spoken;

/// `EINVAL`.
const INVALID: i32 = 22;

/// The numbers of a volume's first frame, in the file's order.
pub(crate) fn first_frame(m: &Mri) -> Vec<f32> {
    frame(m, 0)
}

/// The numbers of one of a volume's frames.
pub(crate) fn frame(m: &Mri, frame: usize) -> Vec<f32> {
    let size = m.bytes_per_vox.max(1) as usize;
    let bytes = m.voxels.as_deref().unwrap_or_default();
    let one = |b: &[u8]| Elem::decode(m.kind, b).to_f32();
    let n = m.vox_per_vol as usize;
    let bytes = bytes.get(frame * n * size..).unwrap_or_default();
    bytes.chunks_exact(size).take(n).map(one).collect()
}

/// `mri_read(name, kind)`: an annotation as a volume too; none after the messages.
pub(crate) fn of_kind(p: &mut Process, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
    match kind {
        ftype::ANNOT => crate::annotation::as_volume(p, name),
        ftype::GCA | ftype::VTK | ftype::LABEL => {
            p.put_err(format!("mri_read(): type = {kind}\n").as_bytes());
            p.errno = 0;
            let text = b"mri_read(): code inconsistency (file type recognized but not caught)";
            p.error_printf(codes::BAD_PARM, text);
            Ok(None)
        }
        _ => p.read_volume(name, kind, true),
    }
}

/// `MRIread(name)`: a volume of any format, its values that are no numbers told and made 0.
pub(crate) fn whole(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    match p.mri_identify(name) {
        ftype::BRIK | ftype::GDF | ftype::NRRD | ftype::GIFTI | ftype::MINC => {
            p.read_volume(name, ftype::UNKNOWN, true)
        }
        _ => p.mri_read_whole(name),
    }
}

/// The file `name` as readers take it: its GIFTI form when it is not there. None after the messages when that is not there either.
pub(crate) fn found(p: &mut Process, name: &[u8]) -> Result<Option<(Vec<u8>, bool)>, Stop> {
    let (file, gifti) = name_to_read(p, name)?;
    if gifti && !file_exists(&file) {
        p.put_err(&[b"** failed to open GIFTI XML file '", &file[..], b"'\n"].concat());
        let t = [
            b"mrisReadGIFTIdanum: ERROR reading gifti ",
            &file[..],
            b"\n",
        ];
        p.put_err(&t.concat());
        return Ok(None);
    }
    Ok(Some((file, gifti)))
}

/// A number per vertex by a file's name (`MRISreadCurvatureFile`, `specs/freesurfer-surfio.md` §122.2, §122.3) for a surface of `n`
/// vertices; none after the messages. A count that is not the surface's ends the program with status 1.
pub(crate) fn values(p: &mut Process, name: &[u8], n: usize) -> Result<Option<Vec<f32>>, Stop> {
    let Some((file, gifti)) = found(p, name)? else {
        return Ok(None);
    };
    let kind = file_name_type(p, &file);
    let volume = file.ends_with(b".nii") || file.ends_with(b".nii.gz");
    let read = if gifti || volume || kind == format::SURFACE_VOLUME || kind == format::GIFTI {
        p.mri_read_whole(&file)?
    } else if is_old(&file) {
        return Ok(old_values(p, &file, n));
    } else {
        p.curv_read(&file, true)?
    };
    let Some(m) = read else {
        return Ok(None);
    };
    let v = first_frame(&m);
    if v.len() != n {
        let t = format!(" does not match surface ({},{n})\n", v.len());
        p.put_out(&[b"ERROR: number of vertices in ", &file[..], t.as_bytes()].concat());
        return Err(Stop::Exit(1));
    }
    Ok(Some(v))
}

/// Whether a file of values is of the older format, without the newer one's mark.
fn is_old(file: &[u8]) -> bool {
    let mut mark = [0; 3];
    CFile::open(file, b"r").is_ok_and(|mut f| f.read_bytes(&mut mark).0 == 3) && mark != [0xff; 3]
}

/// The older format (§58): hundredths in 16 bits.
fn old_values(p: &mut Process, file: &[u8], n: usize) -> Option<Vec<f32>> {
    let mut f = CFile::open(file, b"r").ok()?;
    let mut head = [0; 6];
    f.read_bytes(&mut head);
    let count = u32::from_be_bytes([0, head[0], head[1], head[2]]);
    if count as usize != n {
        let t = b"__mrisreadoldcurvaturefile(): incompatible vertex number in file ";
        p.error_printf(codes::NO_FILE, &[&t[..], file].concat());
        return None;
    }
    let mut b = vec![0; 2 * n];
    f.read_bytes(&mut b);
    let pairs = b.as_chunks::<2>().0.iter();
    Some(
        pairs
            .map(|&b| (f64::from(i16::from_be_bytes(b)) / 100.0) as f32)
            .collect(),
    )
}

/// `LabelRead(subject, name)`, with the `errno` that the C library's `perror` leaves when it is the first to write on standard error.
pub(crate) fn label(
    p: &mut Process,
    subject: Option<&[u8]>,
    name: &[u8],
) -> Result<Option<Label>, Stop> {
    if spoken() || p.env.get("SUBJECTS_DIR").is_none() && subject.is_some() {
        return p.label_read(subject, name);
    }
    let stem = name.strip_suffix(b".label").unwrap_or(name);
    let file = match (subject, p.env.get("SUBJECTS_DIR")) {
        (Some(s), Some(d)) if !has_folder(name) => {
            [d, b"/", s, b"/label/", stem, b".label"].concat()
        }
        _ if name.windows(6).any(|w| w == b".label") => name.to_vec(),
        _ => [name, b".label"].concat(),
    };
    if file_exists(&file) || file_exists(name) {
        return p.label_read(subject, name);
    }
    p.put_err(b"No such file or directory\n");
    p.errno = INVALID;
    let program = p.progname.clone();
    let t = [&program[..], b": could not open label file ", &file].concat();
    p.error_printf(codes::NO_FILE, &t);
    Ok(None)
}

/// `MRISreadValuesIntoArray` (`specs/freesurfer-surfio.md` §124.5): a number a vertex from a volume, a curvature file or a `.w` file,
/// whatever its name; none after a message.
pub(crate) fn vertex_values(
    p: &mut Process,
    name: &[u8],
    n: usize,
) -> Result<Option<Vec<f32>>, Stop> {
    if p.mri_identify(name) != ftype::UNKNOWN {
        let Some(m) = whole(p, name)? else {
            return Ok(None);
        };
        let v = first_frame(&m);
        if v.len() != n {
            let end = format!(
                " as volume encoded scalar file, but size doesn't match expected size of {n}\n"
            );
            let text = [b"ERROR: Reading ", name, end.as_bytes()].concat();
            p.error_printf(codes::BAD_FILE, &text);
            return Ok(None);
        }
        return Ok(Some(v));
    }
    match CFile::open(name, b"r") {
        Err(e) => {
            p.errno = e;
            let t = b"MRISreadCurvatureVectorIntoArray(";
            p.error_printf(codes::NO_FILE, &[t, name, b"): fopen failed"].concat());
        }
        Ok(_) => {
            let read = if is_old(name) {
                counted_as(name, n)
                    .then(|| old_values(p, name, n))
                    .flatten()
            } else {
                p.curv_read(name, true)?.map(|m| first_frame(&m))
            };
            if let Some(v) = read.filter(|v| v.len() == n) {
                p.put_out(b"reading values from curvature-format file...\n");
                return Ok(Some(v));
            }
        }
    }
    let dot = name.iter().rposition(|&c| c == b'.');
    let file = match dot.and_then(|k| name.get(k + 1)) {
        Some(b'w') => name.to_vec(),
        _ => [name, b".w"].concat(),
    };
    painted(p, &file, n)
}

/// Whether a file of the older format is for `n` vertices.
fn counted_as(file: &[u8], n: usize) -> bool {
    let mut head = [0; 3];
    CFile::open(file, b"r").is_ok_and(|mut f| f.read_bytes(&mut head).0 == 3)
        && u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize == n
}

/// A `.w` file: 0 where it names no vertex.
fn painted(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Vec<f32>>, Stop> {
    let bytes = match std::fs::read(path_of(file)) {
        Ok(b) => b,
        Err(e) => {
            p.errno = errno_of(&e);
            let t = [b"MRISreadValuesIntoArray: File ", file, b" not found\n"].concat();
            p.error_printf(codes::NO_FILE, &t);
            return Ok(None);
        }
    };
    let short = |p: &mut Process, what: &str| {
        let t = [
            b"MRISreadValues(",
            file,
            b"): could not read ",
            what.as_bytes(),
        ]
        .concat();
        p.error_printf(codes::BAD_FILE, &t);
        Ok(None)
    };
    let three = |b: &[u8]| u32::from_be_bytes([0, b[0], b[1], b[2]]) as usize;
    let Some((head, mut rest)) = bytes.split_at_checked(5) else {
        return short(p, "# of vertices");
    };
    let mut to = vec![0f32; n];
    let mut before = 0f32;
    for entry in 0..three(&head[2..]) {
        let Some((v, more)) = rest.split_at_checked(3) else {
            return short(p, &format!("{entry}th vno"));
        };
        let v = three(v);
        let value = more.first_chunk().map_or(0.0, |b| f32::from_be_bytes(*b));
        if let Some(to) = to.get_mut(v) {
            *to = value;
        } else {
            let kept = p.mode().reproduce();
            p.note(&FS_621, "a vertex that the surface does not have");
            let shown = sprintf_f64(b"%f", f64::from(if kept { before } else { value }));
            let text = format!("MRISreadValues: vertex index out of range: {v} f=");
            p.put_out(&[text.as_bytes(), &shown, b"\n"].concat());
            if kept {
                rest = more;
                continue;
            }
        }
        before = value;
        rest = more.get(4..).unwrap_or_default();
    }
    Ok(Some(to))
}
