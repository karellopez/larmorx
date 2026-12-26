// SPDX-License-Identifier: Apache-2.0
//! The files of a subject that several of these programs read: a number per vertex and labels.

use larmorx_fs_core::files::{file_exists, has_folder};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::arith::Elem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format, name_to_read};

use crate::streams::spoken;

/// `EINVAL`.
const INVALID: i32 = 22;

/// The numbers of a volume's first frame, in the file's order.
pub(crate) fn first_frame(m: &Mri) -> Vec<f32> {
    let size = m.bytes_per_vox.max(1) as usize;
    let bytes = m.voxels.as_deref().unwrap_or_default();
    let one = |b: &[u8]| Elem::decode(m.kind, b).to_f32();
    let n = m.vox_per_vol as usize;
    bytes.chunks_exact(size).take(n).map(one).collect()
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
