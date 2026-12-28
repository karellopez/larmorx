// SPDX-License-Identifier: Apache-2.0
//! A number per vertex in a file: curvature, sulcal depth, area, thickness (`specs/freesurfer-surfio.md` §57, §58, §80, §122).

use larmorx_core::defects::{FS_126, FS_136, FS_137, FS_148, FS_356, FS_620, FS_621};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::{DIAG_VERBOSE, Process, Stop, codes};

use crate::forms::{Text, gifti, vtk};
use crate::names::{self, c_str, folder, format, last_part, text};
use crate::surface::{Hemisphere, Surface, Values};
use crate::write::put;

/// The first three bytes of the new binary format.
const MAGIC: [u8; 3] = [0xff; 3];
/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;
/// A volume's version when it holds one number per vertex.
const SHAPE_VERSION: i32 = 2 << 8 | 1;

/// The file a name means for writing values (`MRISwriteCurvature_getfilename`, §80), and its type.
pub fn name_of_values(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Vec<u8>, i32), Stop> {
    let name = c_str(name);
    let has_folder = larmorx_fs_core::files::has_folder(name);
    let (dir, last) = if has_folder {
        let mut last = last_part(name);
        for c in *b"#@" {
            if let Some(i) = last.iter().rposition(|&b| b == c) {
                last = &last[..i];
            }
        }
        (folder(name).to_vec(), last)
    } else if p.env.is_set("FS_POSIX") {
        (b".".to_vec(), name)
    } else {
        (folder(&s.name).to_vec(), name)
    };
    if [&dir[..], last, &s.name].iter().any(|n| n.len() >= BUFFER) {
        p.note(
            &FS_356,
            "a name's part of 1,024 bytes or more taken whole (FreeSurfer writes past its buffer)",
        );
    }
    let sided =
        last.iter().position(|&b| b == b'.') == Some(2) && matches!(&last[..2], b"lh" | b"rh");
    let side: &[u8] = match s.hemisphere {
        _ if sided => b"",
        Hemisphere::Neither => b"unknown.",
        h => h.prefix(),
    };
    let mut file = text(&[&dir, b"/", side, last]);
    if file.len() >= BUFFER {
        if p.mode().reproduce() {
            let line = match (has_folder, p.env.is_set("FS_POSIX"), sided) {
                (true, _, false) => 6753,
                (true, _, true) => 6759,
                (false, true, false) => 6720,
                (false, true, true) => 6735,
                (false, false, false) => 6726,
                (false, false, true) => 6741,
            };
            p.note(&FS_126, "a name of 1,024 bytes or more cut to 1,023");
            p.put_err(
                format!("MRISwriteCurvature_getfilename: Truncation on line {line}\n").as_bytes(),
            );
            file.truncate(BUFFER - 1);
        } else {
            p.note(
                &FS_126,
                "a name of 1,024 bytes or more taken whole (FreeSurfer cuts it to 1,023)",
            );
        }
    }
    let mut kind = p.mri_identify(&file);
    if names::file_name_type(p, &file) == format::ASCII {
        kind = ftype::ASCII;
    }
    if !matches!(
        kind,
        ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ASCII | ftype::VTK
    ) {
        kind = -1;
        let to = names::name_to_write(p, &file)?;
        if to != file {
            (file, kind) = (to, ftype::GIFTI);
        }
    }
    Ok((file, kind))
}

/// `MRISwriteCurvature(surface, name)` of the values `v`: 0, or the error's code after a message.
pub fn write_values(p: &mut Process, s: &Surface, v: &[f32], name: &[u8]) -> Result<i32, Stop> {
    write_values_called(p, s, v, name, None)
}

/// `mrisWriteAsciiCurvatureFile` (§57): a vertex's number, position and value a line.
fn text_values(p: &mut Process, s: &Surface, v: &[f32], file: &[u8]) -> Result<i32, Stop> {
    let fp = match CFile::open(file, b"w") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[
                b"mrisWriteAsciiCurvatureFile() could not open output file ",
                file,
                b".\n",
            ]);
            p.error_exit(codes::BAD_FILE, &msg)?;
            return Ok(codes::BAD_FILE);
        }
    };
    let mut b = Vec::with_capacity(48 * v.len());
    for (k, (at, v)) in s.position.triples().zip(v).enumerate() {
        if s.ripped.as_ref().is_some_and(|r| r.vertices[k] != 0) {
            continue;
        }
        b.extend(format!("{k:03}").as_bytes());
        for x in at.iter().chain([v]) {
            b.extend(sprintf_f64(b" %2.5f", f64::from(*x)));
        }
        b.push(b'\n');
    }
    put(p, fp, &b);
    Ok(codes::NONE)
}

/// [`write_values`] with the values' own name, which a GIFTI file keeps.
pub fn write_values_called(
    p: &mut Process,
    s: &Surface,
    v: &[f32],
    name: &[u8],
    called: Option<&[u8]>,
) -> Result<i32, Stop> {
    assert_eq!(v.len(), s.mesh.vertices(), "a value per vertex");
    let (file, kind) = name_of_values(p, s, name)?;
    if p.gdiag & DIAG_SHOW != 0 {
        p.put_out(&text(&[
            b"writing curvature file ",
            &file,
            format!(" type {kind}\n").as_bytes(),
        ]));
    }
    match kind {
        ftype::MGH | ftype::NII => {
            let mut m = p.mri_alloc_sequence(v.len() as i32, 1, 1, types::FLOAT, 1)?;
            m.version = SHAPE_VERSION;
            m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
            return p.mri_write(&mut m, &file, -1);
        }
        -1 => {}
        ftype::ASCII => return text_values(p, s, v, &file),
        ftype::VTK => {
            vtk::write(p, s, &file)?;
            vtk::append_values(p, v, &file);
            return Ok(codes::NONE);
        }
        _ => return Ok(gifti::write_shape(p, v, &file, called)),
    }
    let mut b = Vec::with_capacity(15 + 4 * v.len());
    b.extend(MAGIC);
    for n in [v.len() as i32, s.mesh.faces().len() as i32, 1] {
        b.extend(n.to_be_bytes());
    }
    b.extend(v.iter().flat_map(|v| v.to_be_bytes()));
    let mut fp = match CFile::open(&file, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::NO_FILE,
                &text(&[b"MRISwriteCurvature: could not open ", &file]),
            );
            return Ok(codes::NO_FILE);
        }
    };
    let (_, e) = fp.write_bytes(&b);
    if let Some(e) = e.or(fp.close().err()) {
        p.errno = e;
    }
    Ok(codes::NONE)
}

/// The file a name means for reading values (`MRISreadCurvatureFile_getfilename`, §80), and its type.
fn name_to_read(p: &mut Process, s: &Surface, name: &[u8]) -> Result<(Vec<u8>, i32), Stop> {
    let name = c_str(name);
    let mut file = if larmorx_fs_core::files::has_folder(name) {
        names::fits(p, name.len())?;
        name.to_vec()
    } else if p.env.is_set("FS_POSIX") {
        let whole = text(&[b"./", name]);
        names::cut(p, whole, "MRISreadCurvatureFile_getfilename", 6795)
    } else {
        let dot = name.iter().position(|&b| b == b'.');
        let sided = match dot {
            Some(i @ (0 | 1)) => {
                p.note(
                    &FS_148,
                    format!("a name whose first dot is its byte {i} says no side (FreeSurfer looks at bytes before the name)"),
                );
                false
            }
            Some(i) => matches!(&name[i - 2..i], b"lh" | b"rh"),
            None => false,
        };
        let side: &[u8] = match s.hemisphere {
            _ if sided => b"",
            Hemisphere::Left => b"lh.",
            _ => b"rh.",
        };
        let whole = text(&[folder(&s.name), b"/", side, name]);
        let line = if sided { 6804 } else { 6812 };
        names::cut(p, whole, "MRISreadCurvatureFile_getfilename", line)
    };
    let mut kind = p.mri_identify(&file);
    if names::file_name_type(p, &file) == format::ASCII {
        kind = ftype::ASCII;
    }
    if !matches!(
        kind,
        ftype::MGH | ftype::NII | ftype::GIFTI | ftype::ASCII | ftype::VTK | ftype::CURV
    ) {
        kind = -1;
    }
    if matches!(kind, -1 | ftype::CURV) {
        let (to, gifti) = names::name_to_read(p, &file)?;
        file = to;
        if gifti {
            kind = ftype::GIFTI;
        }
    }
    Ok((file, kind))
}

/// `MRISreadCurvatureFile(surface, name)` (§122.2): the numbers of a file into `to`, one per vertex, and their range where FreeSurfer keeps
/// it; 0, or the error's code after a message.
pub fn read_values(
    p: &mut Process,
    s: &Surface,
    name: &[u8],
    to: &mut Values,
) -> Result<i32, Stop> {
    assert_eq!(to.curvature.len(), s.mesh.vertices(), "a value per vertex");
    let (file, kind) = name_to_read(p, s, name)?;
    let whole = |done: bool| if done { codes::NONE } else { codes::BAD_FILE };
    match kind {
        ftype::VTK => vtk::read_values(p, &file, s, to).map(whole),
        ftype::GIFTI => gifti::read_values(p, &file, to).map(whole),
        ftype::ASCII => text_read(p, s, &file, to),
        ftype::MGH | ftype::NII | ftype::CURV => volume_read(p, s, &file, kind, to),
        _ => old_read(p, &file, to),
    }
}

/// The least and the greatest of the numbers: the first starts both, one that is none replaces neither.
fn range(v: &[f32]) -> [f32; 2] {
    let Some(&first) = v.first() else {
        return [10_000.0, -10_000.0];
    };
    v.iter().fold([first; 2], |[low, high], &x| {
        [
            if x < low { x } else { low },
            if x > high { x } else { high },
        ]
    })
}

/// A volume of values (§122.3).
fn volume_read(
    p: &mut Process,
    s: &Surface,
    file: &[u8],
    kind: i32,
    to: &mut Values,
) -> Result<i32, Stop> {
    let frame = p.values_frame();
    let volume = if kind == ftype::CURV {
        p.curv_read(file, true)?
    } else {
        p.mri_read_whole(file)?
    };
    let Some(m) = volume else {
        return Ok(codes::BAD_FILE);
    };
    if frame >= m.nframes {
        let t = format!("  but this file only has {} frames.\n", m.nframes);
        p.put_out(&text(&[
            format!("ERROR: attempted to read frame {frame} from ").as_bytes(),
            file,
            b"\n",
            t.as_bytes(),
        ]));
        return Ok(codes::BAD_FILE);
    }
    let n = s.mesh.vertices();
    let count = voxels(&m);
    if count != n as i32 {
        let t = format!(" does not match surface ({count},{n})\n");
        p.put_out(&text(&[
            b"ERROR: number of vertices in ",
            file,
            t.as_bytes(),
        ]));
        return Ok(1);
    }
    to.curvature = numbers(p, &m, frame, n)?;
    to.range = range(&to.curvature);
    Ok(codes::NONE)
}

/// How many voxels a volume has, as a 32-bit product.
fn voxels(m: &Mri) -> i32 {
    (m.geom.width)
        .wrapping_mul(m.geom.height)
        .wrapping_mul(m.geom.depth)
}

/// The first `n` voxels of a volume's frame, the columns innermost.
fn numbers(p: &mut Process, m: &Mri, frame: i32, n: usize) -> Result<Vec<f32>, Stop> {
    let (w, h, d) = (m.geom.width, m.geom.height, m.geom.depth);
    let floats = (m.kind == types::FLOAT && frame == 0)
        .then_some(m.voxels.as_deref())
        .flatten()
        .filter(|v| v.len() >= 4 * n);
    if let Some(v) = floats {
        let words = v.as_chunks::<4>().0.iter().take(n);
        return Ok(words.map(|b| f32::from_le_bytes(*b)).collect());
    }
    let mut out = Vec::with_capacity(n);
    let rows = (0..d).flat_map(|z| (0..h).map(move |y| (y, z)));
    for (x, (y, z)) in rows.flat_map(|r| (0..w).map(move |x| (x, r))).take(n) {
        out.push(p.mri_get_vox_val(m, x, y, z, frame, 0)?);
    }
    Ok(out)
}

/// One frame of a volume (§124.5 item 1): its header first, whose size is looked at, then the volume.
fn frame_read(p: &mut Process, file: &[u8], kind: i32, n: usize) -> Result<Option<Vec<f32>>, Stop> {
    let frame = p.values_frame();
    let shape = match kind {
        ftype::GIFTI => gifti::as_volume(p, file)?.map(|g| (g.values.len() as i32, g.vertices)),
        _ => (p.mri_read_header(file, kind)?).map(|m| (m.nframes, voxels(&m))),
    };
    let Some((frames, count)) = shape else {
        return Ok(None);
    };
    if frame >= frames {
        if p.mode().reproduce() {
            p.note(&FS_620, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_620, "an error (FreeSurfer crashes)");
        let t = [
            format!("ERROR: attempted to read frame {frame} from ").as_bytes(),
            file,
            format!("\nbut this file only has {frames} frames.\n").as_bytes(),
        ]
        .concat();
        p.error_printf(codes::BAD_FILE, &t);
        return Ok(None);
    }
    if count != n as i32 {
        let t = format!(
            " as volume encoded scalar file, but size doesn't match expected size of {n}\n"
        );
        p.error_printf(
            codes::BAD_FILE,
            &text(&[b"ERROR: Reading ", file, t.as_bytes()]),
        );
        return Ok(None);
    }
    if kind == ftype::GIFTI {
        let again = gifti::as_volume(p, file)?;
        return Ok(again.and_then(|mut g| g.values.drain(frame.max(0) as usize..).next()));
    }
    let volume = if kind == ftype::CURV {
        p.curv_read(file, true)?
    } else {
        p.mri_read_whole(file)?
    };
    volume.map(|m| numbers(p, &m, frame, n)).transpose()
}

/// `MRISreadValuesIntoArray(name, n)` (§124.5): the numbers of a volume, of a binary curvature file or of a w file, whichever the name is;
/// the error's code after a message.
pub fn read_array(
    p: &mut Process,
    s: &Surface,
    name: &[u8],
) -> Result<Result<Vec<f32>, i32>, Stop> {
    let n = s.mesh.vertices();
    let kind = p.mri_identify(name);
    if kind != ftype::UNKNOWN {
        return Ok(frame_read(p, name, kind, n)?.ok_or(codes::BAD_FILE));
    }
    match CFile::open_whole(name) {
        Ok(f) => {
            let bytes = f.rest();
            if let Some(v) = binary(bytes, n) {
                p.put_out(b"reading values from curvature-format file...\n");
                return Ok(Ok(v));
            }
            let b = bytes.get(..15).unwrap_or_default();
            if b.starts_with(&[0xff; 3]) && b.len() == 15 {
                let count = u32::from_be_bytes([b[3], b[4], b[5], b[6]]) as i32;
                let what = if count as usize == n {
                    "vals_per_vertex was not 1".to_owned()
                } else {
                    format!("number of vertices ({count}) doesn't match what was expected ({n})")
                };
                let t = format!("): {what}");
                p.error_printf(
                    codes::BAD_FILE,
                    &text(&[b"MRISreadNewCurvatureIntoArray(", name, t.as_bytes()]),
                );
            }
        }
        Err(e) => {
            p.errno = e;
            p.error_printf(
                codes::BAD_FILE,
                &text(&[
                    b"MRISreadCurvatureVectorIntoArray(",
                    name,
                    b"): fopen failed",
                ]),
            );
        }
    }
    let dot = name.iter().rposition(|&c| c == b'.');
    let is_w = dot.is_some_and(|i| name.get(i + 1) == Some(&b'w'));
    let file = if is_w {
        name.to_vec()
    } else {
        text(&[name, b".w"])
    };
    let f = match CFile::open_whole(&file) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let t = text(&[b"MRISreadValuesIntoArray: File ", &file, b" not found\n"]);
            p.error_printf(codes::NO_FILE, &t);
            return Ok(Err(codes::NO_FILE));
        }
    };
    w_file(p, &file, f.rest(), n)
}

fn three_bytes(b: &[u8], at: usize) -> Option<usize> {
    let b = b.get(at..at + 3)?;
    Some(usize::from(b[0]) << 16 | usize::from(b[1]) << 8 | usize::from(b[2]))
}

/// A binary curvature file, new or old, of `n` vertices.
fn binary(b: &[u8], n: usize) -> Option<Vec<f32>> {
    let int = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
    if three_bytes(b, 0)? == 0xff_ffff {
        if (int(3)?, int(11)?) != (n, 1) {
            return None;
        }
        let v = b.get(15..15 + 4 * n)?.as_chunks::<4>().0;
        return Some(v.iter().map(|b| f32::from_be_bytes(*b)).collect());
    }
    if three_bytes(b, 0)? != n {
        return None;
    }
    let v = b.get(6..6 + 2 * n)?.as_chunks::<2>().0;
    Some(
        v.iter()
            .map(|b| (f64::from(i16::from_be_bytes(*b)) / 100.0) as f32)
            .collect(),
    )
}

/// A w file: vertices by their numbers, each with its value; 0 for the others.
fn w_file(p: &mut Process, file: &[u8], b: &[u8], n: usize) -> Result<Result<Vec<f32>, i32>, Stop> {
    let mut refuse = |t: String| {
        p.error_printf(
            codes::BAD_FILE,
            &text(&[b"MRISreadValues(", file, t.as_bytes()]),
        );
        Ok(Err(codes::BAD_FILE))
    };
    let Some(count) = three_bytes(b, 2) else {
        return refuse("): could not read # of vertices".into());
    };
    let mut v = vec![0f32; n];
    let mut odd = Vec::new();
    for i in 0..count {
        let at = 5 + 7 * i;
        let Some(k) = three_bytes(b, at) else {
            return refuse(format!("): could not read {i}th vno"));
        };
        let x = b.get(at + 3..at + 7).and_then(|b| b.try_into().ok());
        let x = x.map_or(0.0, f32::from_be_bytes);
        match v.get_mut(k) {
            Some(to) => *to = x,
            None => odd.push((k, x)),
        }
    }
    for (k, x) in odd {
        p.note(
            &FS_621,
            "a vertex the surface does not have passed over (FreeSurfer reads what follows out of step)",
        );
        let x = String::from_utf8_lossy(&sprintf_f64(b"%f", x.into())).into_owned();
        p.put_out(format!("MRISreadValues: vertex index out of range: {k} f={x}\n").as_bytes());
    }
    Ok(Ok(v))
}

/// `mrisReadAsciiCurvatureFile` (§57): the fifth number of every line.
fn text_read(p: &mut Process, s: &Surface, file: &[u8], to: &mut Values) -> Result<i32, Stop> {
    /// What FreeSurfer prints where its own name was meant.
    const CODE: [u8; 25] = [
        0xf3, 0x0f, 0x1e, 0xfa, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x55, 0x53, 0x48,
        0x89, 0xfb, 0x48, 0x89, 0xf7, 0x48, 0x81, 0xec, 0x38, 0x04,
    ];
    const NAME: &[u8] = b"mrisReadAsciiCurvatureFile";
    let fp = match CFile::open_whole(file) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let who = if p.mode().reproduce() {
                p.note(&FS_136, "25 bytes of the program in place of a name");
                &CODE[..]
            } else {
                p.note(
                    &FS_136,
                    "the function's name in a message (FreeSurfer prints 25 bytes of the program)",
                );
                NAME
            };
            p.error_printf(
                codes::BAD_FILE,
                &text(&[who, b" could not open file ", file, b".\n"]),
            );
            return Ok(codes::BAD_FILE);
        }
    };
    let mut t = Text(fp.rest());
    for v in 0..to.curvature.len() {
        if s.ripped.as_ref().is_some_and(|r| r.vertices[v] != 0) {
            continue;
        }
        let Some(line) = t.line(100) else {
            if p.mode().reproduce() {
                p.note(
                    &FS_137,
                    format!("the file ends before vertex {v}: the rest as they were"),
                );
                return Ok(codes::NONE);
            }
            p.note(
                &FS_137,
                format!(
                    "a file that ends before vertex {v} refused (FreeSurfer goes on without a word)"
                ),
            );
            let after = format!("): the file ends before vertex {v}");
            p.error_printf(
                codes::BAD_FILE,
                &text(&[NAME, b"(", file, after.as_bytes()]),
            );
            return Ok(codes::BAD_FILE);
        };
        let mut l = Text(&line);
        let fifth = (l.int().is_some() && (0..3).all(|_| l.float().is_some()))
            .then(|| l.float())
            .flatten();
        let Some(x) = fifth else {
            let msg = text(&[
                NAME,
                b"(",
                file,
                b"): could not scan curvature from line '",
                &line,
                b"'",
            ]);
            p.error_printf(codes::BAD_FILE, &msg);
            return Ok(codes::BAD_FILE);
        };
        to.curvature[v] = x;
    }
    Ok(codes::NONE)
}

/// The old binary format (§58): hundredths in two bytes.
fn old_read(p: &mut Process, file: &[u8], to: &mut Values) -> Result<i32, Stop> {
    const NAME: &[u8] = b"__mrisreadoldcurvaturefile(): ";
    let verbose = p.gdiag & DIAG_VERBOSE != 0 && p.gdiag & DIAG_SHOW != 0;
    if verbose {
        p.put_out(b"reading curvature file (old format) ...");
    }
    let mut fp = match CFile::open_whole(file) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(codes::NO_FILE, &text(&[NAME, b"could not open ", file]));
            return Ok(codes::NO_FILE);
        }
    };
    let (mut n, mut faces) = (0, 0);
    p.fread3(&mut n, &mut fp);
    p.fread3(&mut faces, &mut fp);
    if n as usize != to.curvature.len() {
        let msg = text(&[NAME, b"incompatible vertex number in file ", file]);
        p.error_printf(codes::NO_FILE, &msg);
        return Ok(codes::NO_FILE);
    }
    for to in &mut to.curvature {
        let mut i = 0;
        p.fread2(&mut i, &mut fp);
        *to = (f64::from(i) / 100.0) as f32;
    }
    to.range = range(&to.curvature);
    if verbose {
        let [low, high] = to.range.map(|v| sprintf_f64(b"%2.3f", f64::from(v)));
        p.put_out(&text(&[b"done. min=", &low, b" max=", &high, b"\n"]));
    }
    Ok(codes::NONE)
}

/// What a GIFTI file says of each vertex of a surface that has `vertices` of them: its curvature (a shape), its region and
/// the colours that name them (labels); nothing after a message.
pub fn read_gifti(
    p: &mut Process,
    name: &[u8],
    vertices: usize,
) -> Result<Option<crate::surface::Values>, Stop> {
    gifti::read_onto(p, name, vertices)
}

/// A region a vertex as a GIFTI file of labels: 0, or the error's code after a message.
pub fn write_gifti_labels(
    p: &mut Process,
    regions: &[i32],
    table: Option<&larmorx_fs_core::mri::ColorTable>,
    name: &[u8],
) -> Result<i32, Stop> {
    gifti::write_labels(p, regions, table, name)
}
