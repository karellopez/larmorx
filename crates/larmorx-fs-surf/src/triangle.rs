// SPDX-License-Identifier: Apache-2.0
//! The binary triangle file: its head, positions and faces (`specs/freesurfer-surfio.md` §74, §68).

use std::borrow::Cow;
use std::sync::Arc;

use larmorx_core::cscan::is_c_space;
use larmorx_core::defects::{Defect, FS_49, FS_147, FS_167, FS_354};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::errno::ENOMEM;
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::process::{BUILD_ROOT, DIAG_VERBOSE, Process, Stop, codes};

use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::text;
use crate::surface::{Surface, kind};
use crate::tags::{self, Reader};

/// The bytes of the head's line FreeSurfer reads at once.
const LINE: usize = 200;
/// The memory a file that ends early may ask for beyond what it holds.
const MISSING: usize = 1 << 30;
/// The largest coordinate (mm) a triangle file may hold.
const FARTHEST: f32 = 10000.0;

/// Whether the diagnostics ask for the readers' lines.
pub(crate) fn verbose(p: &Process) -> bool {
    p.gdiag & DIAG_SHOW != 0 && p.gdiag & DIAG_VERBOSE != 0
}

/// The stream's next `n` bytes; where the file ends before them the rest are 0 (memory contents in FreeSurfer: `defect`).
pub(crate) fn next_bytes<'a>(
    p: &mut Process,
    fp: &'a CFile,
    n: usize,
    name: &[u8],
    defect: &'static Defect,
) -> Result<Cow<'a, [u8]>, Stop> {
    let rest = fp.rest();
    if rest.len() >= n {
        return Ok(Cow::Borrowed(&rest[..n]));
    }
    if n - rest.len() > MISSING {
        p.errno = ENOMEM;
        let msg = text(&[
            name,
            format!(
                ": its counts ask for {n} bytes where it holds {}",
                rest.len()
            )
            .as_bytes(),
        ]);
        p.error_exit(codes::NO_MEMORY, &msg)?;
    }
    p.note(
        defect,
        format!(
            "a surface file ended {} bytes before its numbers did: the missing ones read as 0 (FreeSurfer's are memory contents)",
            n - rest.len()
        ),
    );
    let mut all = Vec::with_capacity(n);
    all.extend_from_slice(rest);
    all.resize(n, 0);
    Ok(Cow::Owned(all))
}

/// Big-endian floats, three a vertex.
pub(crate) fn positions(bytes: &[u8]) -> Columns {
    let one = |b: &[u8]| f32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    Columns::from_triples(
        bytes
            .as_chunks::<12>()
            .0
            .iter()
            .map(|t| [one(t), one(&t[4..]), one(&t[8..])]),
    )
}

/// The counts at the head of a triangle file, its first 3 bytes already read.
pub(crate) fn head(p: &mut Process, fp: &mut CFile) -> [i32; 2] {
    if !p.env.is_set("TRIANGULARSURFACE_NOEXTRA_READ") {
        creator(p, fp);
    }
    [p.fread_int(fp), p.fread_int(fp)]
}

/// The creator's line and the white space after it.
fn creator(p: &mut Process, fp: &mut CFile) {
    let rest = fp.rest();
    let first = rest.len().min(LINE - 1);
    let mut n = rest[..first]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(first, |i| i + 1);
    if n == LINE - 1 && rest[n - 1] != b'\n' {
        let more = rest[n..]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(rest.len() - n);
        if rest[n..n + more].iter().any(|&b| !is_c_space(b)) {
            if p.mode().reproduce() {
                p.note(
                    &FS_354,
                    "a creator's line of more than 199 bytes: its rest read as the surface's counts",
                );
            } else {
                p.note(
                    &FS_354,
                    "a creator's line of more than 199 bytes read to its end (FreeSurfer reads its rest as the surface's counts)",
                );
                n += more;
            }
        }
    }
    n += rest[n..].iter().take_while(|&&b| is_c_space(b)).count();
    fp.skip(n);
}

/// The first position beyond 10,000 mm, or not a number, ends the program.
pub(crate) fn check_positions(p: &mut Process, c: &Columns) -> Result<(), Stop> {
    let far = |v: &f32| !matches!(v.abs(), a if a <= FARTHEST);
    let any = |column: &[f32]| {
        column
            .chunks(1024)
            .any(|b| b.iter().fold(false, |bad, v| bad | far(v)))
    };
    if !any(&c.x) && !any(&c.y) && !any(&c.z) {
        return Ok(());
    }
    for (v, t) in c.triples().enumerate() {
        if let Some(k) = t.iter().position(far) {
            let msg = text(&[
                &p.progname.clone(),
                format!(": vertex {v} {} coordinate ", ["x", "y", "z"][k]).as_bytes(),
                &sprintf_f64(b"%f", larmorx_fs_core::sse::widen(t[k])),
                b"!",
            ]);
            p.error_exit(codes::BAD_FILE, &msg)?;
            return Ok(());
        }
    }
    Ok(())
}

/// The line of the verbose diagnostics.
pub(crate) fn show_counts(p: &mut Process, name: &[u8], n: [i32; 2]) {
    if verbose(p) {
        p.put_out(&text(&[
            b"surface ",
            name,
            format!(": {} vertices and {} faces.\n", n[0], n[1]).as_bytes(),
        ]));
    }
}

/// `mrisReadTriangleFile` (§74) on an open file, its first 3 bytes read.
pub(crate) fn read(p: &mut Process, mut fp: CFile, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let n = head(p, &mut fp);
    if n[0] < 0 || n[1] < 0 {
        for (line, what, v) in [(5520, "nvertices", n[0]), (5521, "nfaces", n[1])] {
            p.put_err(&text(&[
                format!("{BUILD_ROOT}/utils/mrisurf_io.cpp:{line} ").as_bytes(),
                name,
                format!(" freadInt returned {what}:{v} \n").as_bytes(),
            ]));
        }
        return Err(Stop::Exit(1));
    }
    show_counts(p, name, n);
    let [nv, nf] = n.map(|n| n as usize);
    let position = positions(&next_bytes(p, &fp, 12 * nv, name, &FS_167)?);
    fp.skip(12 * nv);
    check_positions(p, &position)?;
    let one = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    let faces: Vec<[u32; 3]> = next_bytes(p, &fp, 12 * nf, name, &FS_49)?
        .as_chunks::<12>()
        .0
        .iter()
        .map(|t| [one(t), one(&t[4..]), one(&t[8..])])
        .collect();
    fp.skip(12 * nf);
    if let Some((f, k)) = Mesh::outside(nv, &faces) {
        let msg = format!("f[{f}]->v[{k}] = {} - out of range!\n", faces[f][k] as i32);
        p.error_exit(codes::BAD_FILE, msg.as_bytes())?;
        return Ok(None);
    }
    let mesh = Mesh::new(nv, faces);
    if !few_faces(p, &mesh, "mrisReadTriangleFile", name) {
        return Ok(None);
    }
    let mut s = Surface::new(Arc::new(mesh), position);
    s.kind = kind::TRIANGLE;
    s.name = name.to_vec();
    tags::read(p, &mut fp, &mut s, Reader::Triangle)?;
    Ok(Some(s))
}

/// FS-147: FreeSurfer counts a vertex's faces in one byte. A surface with a vertex of more than 255 faces is refused; with
/// `reproduce` it is kept (its lists here hold every face).
pub(crate) fn few_faces(p: &mut Process, mesh: &Mesh, who: &str, name: &[u8]) -> bool {
    if mesh.corners().longest() <= 255 {
        return true;
    }
    if p.mode().reproduce() {
        p.note(
            &FS_147,
            "a vertex of more than 255 faces: every face kept in its list (FreeSurfer counts them modulo 256)",
        );
        return true;
    }
    p.note(
        &FS_147,
        "a surface with a vertex of more than 255 faces refused (FreeSurfer counts them modulo 256)",
    );
    // the vertex whose 256th face comes first in the file
    let mut count = vec![0u16; mesh.vertices()];
    let v = mesh
        .faces()
        .as_flattened()
        .iter()
        .find(|&&v| {
            count[v as usize] += 1;
            count[v as usize] > 255
        })
        .copied()
        .unwrap_or(0);
    let msg = text(&[
        who.as_bytes(),
        b"(",
        name,
        format!("): vertex {v} is in more than 255 faces").as_bytes(),
    ]);
    p.error_printf(codes::BAD_FILE, &msg);
    false
}
