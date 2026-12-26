// SPDX-License-Identifier: Apache-2.0
//! What the programs that read or write transforms share: a file read as the kind of transform the
//! program says, whatever its name ends in, with the headers of the volumes an `.xfm` names; and
//! the text of a call kept apart from the program's streams.

use crate::formats::AnyFormat;
use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::FS_1165;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::io::{errno_of, ftype};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, VolGeom};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::ltaread::{Found, RegisterRead, TransformInputs};
use larmorx_fs_core::{Process, Stop};

/// The kinds of transform files a program asks for by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// What the file's name says.
    Named,
    Minc,
    Fsl,
    RegisterDat,
}

impl Kind {
    /// What the library reads the kind from: an ending of the name after an `@`.
    fn mark(self) -> &'static [u8] {
        match self {
            Kind::Named => b"",
            Kind::Minc => b"@XFM",
            Kind::Fsl => b"@FSLMAT",
            Kind::RegisterDat => b"@DAT",
        }
    }
}

/// The transforms' files, and the volumes they name.
struct Files {
    mark: &'static [u8],
}

impl Files {
    fn plain<'a>(&self, name: &'a [u8]) -> &'a [u8] {
        name.strip_suffix(self.mark).unwrap_or(name)
    }
}

impl TransformInputs for Files {
    fn read_file(&mut self, name: &[u8]) -> Result<Vec<u8>, i32> {
        read_file(self.plain(name))
    }

    fn volume_geometry(&mut self, p: &mut Process, name: &[u8]) -> Result<Found, Stop> {
        if let Err(e) = std::fs::metadata(larmorx_fs_core::files::path_of(name)) {
            return Ok(Err(errno_of(&e)));
        }
        let header = p.read_header(name, ftype::UNKNOWN)?;
        Ok(Ok(header.map(|m| VolGeom { valid: 1, ..m.geom })))
    }

    fn is_dir(&mut self, name: &[u8]) -> bool {
        larmorx_fs_core::files::path_of(self.plain(name)).is_dir()
    }
}

/// `EISDIR` and `EINVAL`.
const IS_A_FOLDER: i32 = 21;
const INVALID: i32 = 22;

/// A file's bytes, or `errno`. A folder opens in C and C++ and gives nothing.
pub fn read_file(name: &[u8]) -> Result<Vec<u8>, i32> {
    let path = larmorx_fs_core::files::path_of(name);
    if path.is_dir() {
        return Ok(Vec::new());
    }
    std::fs::read(path).map_err(|e| errno_of(&e))
}

/// [`read_file`] of a file read at once: reading a folder sets `errno`.
pub fn read_now(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, i32> {
    let read = read_file(name);
    if larmorx_fs_core::files::path_of(name).is_dir() {
        p.errno = IS_A_FOLDER;
    }
    read
}

/// `LTAreadExType(name, kind)`: the transform array, or none after the reader's messages.
/// `quiet`: the program has written nothing on standard error yet.
pub fn read(p: &mut Process, name: &[u8], kind: Kind, quiet: bool) -> Result<Option<Lta>, Stop> {
    let is_lta = extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"lta"));
    if kind == Kind::RegisterDat && is_lta {
        return read_lta_as_register(p, name);
    }
    let named = p.transform_file_name_type(name);
    let register = p.transform_file_name_type(b"x.dat");
    // (reading a folder sets `errno`)
    let _ = read_now(p, name);
    let mark = if kind == Kind::Named || named == p.transform_file_name_type(kind.mark()) {
        b""
    } else {
        kind.mark()
    };
    let perror = quiet && (kind == Kind::RegisterDat || (kind, named) == (Kind::Named, register));
    if mark.is_empty() && !perror {
        return p.lta_read_ex(name, &mut Files { mark });
    }
    let marked = [name, mark].concat();
    let (read, out, mut err) = apart(p, |q| q.lta_read_ex(&marked, &mut Files { mark }));
    if perror && matches!(read, Ok(None)) {
        // the C library's `perror`, the first to write on standard error, leaves another `errno`
        // (observed), which the reader's last message shows
        let last = b"error: ltaReadRegisterDat";
        if let Some(at) = err.windows(last.len()).position(|w| w == last) {
            let mut head = err[..at].to_vec();
            let shown = format!("error: {}\n", strerror(p.errno)).into_bytes();
            if p.errno != 0 && head.ends_with(&shown) {
                head.truncate(at - shown.len());
            }
            head.extend_from_slice(format!("error: {}\n", strerror(INVALID)).as_bytes());
            err.splice(..at, head);
        }
        p.errno = INVALID;
    }
    let unmark = |text: Vec<u8>| replace(&text, &marked, name);
    p.put_out(&unmark(out));
    p.put_err(&unmark(err));
    read
}

/// `ltaReadRegisterDat` of an `.lta`: its matrix between the coordinates tkregister uses.
fn read_lta_as_register(p: &mut Process, name: &[u8]) -> Result<Option<Lta>, Stop> {
    p.put_out(
        b"INFO: This REGISTER_DAT transform is valid only for volumes between  \
          COR types with c_(r,a,s) = 0.\n",
    );
    let mut got = RegisterRead::default();
    if p.read_register(name, &mut got)? != 0 {
        let what = [b"ltaReadRegisterDat: could not read ", name].concat();
        p.error_printf(codes::BAD_FILE, &what);
        return Ok(None);
    }
    if got.matrix.is_none() {
        // an array without transforms, or of a type without such a matrix
        p.note(
            &FS_1165,
            "an .lta that gives no register.dat's matrix (FreeSurfer uses memory it does not own)",
        );
        return Ok(None);
    }
    let mut lta = p.lta_alloc(1, None)?;
    lta.kind = lta_type::REGISTER_DAT;
    lta.subject = got.subject.unwrap_or_default();
    lta.fscale = got.intensity.unwrap_or_default();
    let lt = &mut lta.xforms[0];
    lt.sigma = 1.0;
    lt.m_l = got.matrix;
    let (inplane, betplane) = (got.inplane.unwrap_or(1.0), got.betplane.unwrap_or(1.0));
    (lt.src.xsize, lt.src.ysize, lt.src.zsize) = (inplane, inplane, betplane);
    Ok(Some(lta))
}

fn replace(text: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.windows(old.len()).position(|w| w == old) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(new);
        rest = &rest[at + old.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// Runs `f` in a process like `p` whose streams are kept: what `f` gives, and what it wrote on
/// standard output and standard error. Its notices, `errno` and counters are `p`'s afterwards.
pub fn apart<T>(p: &mut Process, f: impl FnOnce(&mut Process) -> T) -> (T, Vec<u8>, Vec<u8>) {
    let (out, err) = (Kept::default(), Kept::default());
    let streams = (Box::new(out.clone()), Box::new(err.clone()));
    let mut q = Process::new(p.env.clone(), p.mode(), streams.0, streams.1);
    q.progname.clone_from(&p.progname);
    (q.gdiag, q.gdiag_no, q.gvoxel) = (p.gdiag, p.gdiag_no, p.gvoxel);
    (q.errno, q.mnc_count) = (p.errno, p.mnc_count);
    q.set_io_threads(thread_count(q.env.get("OMP_NUM_THREADS")));
    let given = f(&mut q);
    (p.errno, p.gerror, p.mnc_count) = (q.errno, q.gerror, q.mnc_count);
    for n in q.take_notices().into_vec() {
        p.note(n.defect, n.detail);
    }
    (given, out.take(), err.take())
}

/// A matrix's inverse, `None` for a matrix without one (or for no matrix, after the library's
/// message).
pub fn inverse(p: &mut Process, m: Option<&Matrix>) -> Result<Option<Matrix>, Stop> {
    Ok(match p.matrix_inverse(m, None)? {
        Returned::New(i) => Some(i),
        _ => None,
    })
}

/// `MatrixMultiplyD(a, b)`: the product, summed in double precision.
pub fn product(p: &mut Process, a: Option<&Matrix>, b: Option<&Matrix>) -> Result<Matrix, Stop> {
    match p.matrix_multiply_d(a, b, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// Bytes kept in memory.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Kept {
    fn take(&self) -> Vec<u8> {
        self.0
            .lock()
            .map(|mut b| std::mem::take(&mut *b))
            .unwrap_or_default()
    }
}

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut v) = self.0.lock() {
            v.extend_from_slice(b);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
