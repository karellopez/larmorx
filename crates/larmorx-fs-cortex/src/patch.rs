// SPDX-License-Identifier: Apache-2.0
//! A patch: the vertices of a surface that are left when it was cut (`specs/freesurfer-surfio.md` §83, §124.1, §156).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1006, FS_1007, FS_1008, FS_1010};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{CFile, errno_of};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format};
use larmorx_fs_surf::{Surface, read as surfaces, write};

use crate::files;
use crate::speech::{refuse, told};

/// The mark of the new binary form.
const NEW: i32 = -1;

/// What the reader says of a file, as an error.
fn wrong(p: &mut Process, code: i32, file: &[u8], what: &str) {
    let text = [b"MRISreadPatchNoRemove(", file, b"): ", what.as_bytes()].concat();
    p.error_printf(code, &text);
}

/// What a patch's file keeps of a surface.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cut {
    pub kept: Vec<bool>,
    /// The places the file gives vertices.
    pub places: Vec<(u32, [f32; 3])>,
}

impl Cut {
    fn none(n: usize) -> Cut {
        Cut {
            kept: vec![false; n],
            places: Vec::new(),
        }
    }

    /// The surface's faces that are left: those whose three vertices are.
    pub fn faces(&self, s: &Surface) -> Vec<[u32; 3]> {
        let whole = |f: &&[u32; 3]| f.iter().all(|&v| self.kept[v as usize]);
        s.mesh.faces().iter().filter(whole).copied().collect()
    }
}

/// The vertices a patch's file keeps, of a surface; none after a message.
pub(crate) fn read(p: &mut Process, s: &Surface, file: &[u8]) -> Result<Option<Cut>, Stop> {
    let n = s.position.len();
    let kept = match file_name_type(p, file) {
        format::ASCII => from_text(p, file, n)?,
        format::LABEL => from_label(p, file, n).map(Some)?,
        format::VOLUME | format::SURFACE_VOLUME => from_volume(p, file, n).map(Some)?,
        format::GIFTI => return whole(p, file, n),
        _ => from_bytes(p, file, n)?,
    };
    Ok(kept.map(|mut cut| {
        // (a vertex without a whole face goes too)
        let mut kept = vec![false; n];
        for v in cut.faces(s).into_iter().flatten() {
            kept[v as usize] = true;
        }
        cut.kept = kept;
        cut
    }))
}

/// Marks the vertex of a point's number (1 and up; below 0 one of the border).
fn keep(p: &mut Process, cut: &mut Cut, number: i32, place: [f32; 3]) -> Result<(), Stop> {
    let v = if number < 0 {
        number.wrapping_neg().wrapping_sub(1)
    } else {
        number.wrapping_sub(1)
    };
    if let Some(k) = usize::try_from(v).ok().and_then(|v| cut.kept.get_mut(v)) {
        *k = true;
        cut.places.push((v as u32, place));
        return Ok(());
    }
    let text = format!("MRISreadPatch: bad vertex # ({v}) found in patch file");
    p.error_exit(codes::BAD_FILE, text.as_bytes())?;
    Err(Stop::Exit(codes::BAD_FILE & 0xff))
}

fn opened(p: &mut Process, file: &[u8]) -> Option<Vec<u8>> {
    match std::fs::read(path_of(file)) {
        Ok(b) => Some(b),
        Err(e) => {
            p.errno = errno_of(&e);
            wrong(p, codes::NO_FILE, file, "could not open file");
            None
        }
    }
}

fn from_bytes(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Cut>, Stop> {
    let Some(b) = opened(p, file) else {
        return Ok(None);
    };
    let mut cut = Cut::none(n);
    let int = |at: usize| {
        let b = b.get(at..at + 4)?;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    // (a file cut short: its missing numbers are 0)
    let first = int(0).unwrap_or(0);
    let (count, begin, size) = if first < 0 {
        (int(4).unwrap_or(0), 8, 16)
    } else {
        (first, 4, 10)
    };
    let _ = NEW;
    for k in 0..count.max(0) as usize {
        let number = int(begin + k * size).unwrap_or(0);
        let at = begin + k * size + 4;
        let place = std::array::from_fn(|k| match first < 0 {
            true => f32::from_bits(int(at + 4 * k).unwrap_or(0) as u32),
            false => {
                let two = b.get(at + 2 * k..at + 2 * k + 2);
                let two = two.map_or(0, |b| i16::from_be_bytes([b[0], b[1]]));
                (f64::from(two) / 100.0) as f32
            }
        });
        keep(p, &mut cut, number, place)?;
    }
    Ok(Some(cut))
}

fn from_text(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Cut>, Stop> {
    let Some(b) = opened(p, file) else {
        return Ok(None);
    };
    let clean = |line: &'_ [u8]| {
        let end = line.iter().position(|&c| c == b'#').unwrap_or(line.len());
        line[..end].trim_ascii().to_vec()
    };
    let lines: Vec<Vec<u8>> = b
        .split(|&c| c == b'\n')
        .map(clean)
        .filter(|l| !l.is_empty())
        .collect();
    let mut lines = lines.iter();
    let Some(first) = lines.next() else {
        if told(p, &FS_1007, "FreeSurfer's crash", "an error") {
            return Err(crate::speech::CRASHED);
        }
        let what = "the file holds no line (FreeSurfer reads through a null pointer)";
        wrong(p, codes::BAD_FILE, file, what);
        return Ok(None);
    };
    let count = match sscanf_i32(first) {
        Some(n) => n,
        None if told(p, &FS_1010, "no vertex", "an error") => 0,
        None => {
            wrong(
                p,
                codes::BAD_FILE,
                file,
                "the first line holds no vertex count",
            );
            return Ok(None);
        }
    };
    let mut cut = Cut::none(n);
    let mut number = 0;
    let mut place = [0f32; 3];
    for point in 0..count {
        let Some(line) = lines.next() else {
            let what = format!("could not read line for point {point}\n");
            wrong(p, codes::BAD_PARM, file, &what);
            return Ok(None);
        };
        match sscanf_i32(line) {
            Some(n) => number = n,
            None if told(p, &FS_1008, "the point before once more", "an error") => {}
            None => {
                let what = format!("point {point} holds no vertex number");
                wrong(p, codes::BAD_FILE, file, &what);
                return Ok(None);
            }
        }
        let Some(line) = lines.next() else {
            let what = format!(
                "MRISreadPatch({}): could not read 3 floating values line for point {point}\n",
                String::from_utf8_lossy(file)
            );
            p.error_printf(codes::BAD_PARM, what.as_bytes());
            return Ok(None);
        };
        let numbers: Vec<f64> = line
            .split(|c| c.is_ascii_whitespace())
            .filter(|w| !w.is_empty())
            .map_while(sscanf_f64)
            .take(3)
            .collect();
        for (to, v) in place.iter_mut().zip(&numbers) {
            *to = *v as f32;
        }
        if numbers.len() < 3 && !told(p, &FS_1008, "the point's old place", "an error") {
            let what = format!("point {point} holds fewer than 3 coordinates");
            wrong(p, codes::BAD_FILE, file, &what);
            return Ok(None);
        }
        keep(p, &mut cut, number, place)?;
    }
    Ok(Some(cut))
}

fn from_label(p: &mut Process, file: &[u8], n: usize) -> Result<Cut, Stop> {
    p.put_out(&[b"Reading label ", file, b" as a patch\n"].concat());
    let label = files::label(p, None, file)?.ok_or(Stop::Exit(1))?;
    let mut cut = Cut::none(n);
    for point in label.points() {
        let v = point.vno;
        if let Some(k) = usize::try_from(v).ok().and_then(|v| cut.kept.get_mut(v)) {
            *k = true;
            continue;
        }
        let text = if v < 0 {
            format!("ERROR: MRISreadPatch(): vno={v} < 0")
        } else {
            format!("ERROR: MRISreadPatch(): vno={v} > nvertices={n}")
        };
        return Err(refuse(p, &[text.as_bytes()]));
    }
    Ok(cut)
}

fn from_volume(p: &mut Process, file: &[u8], n: usize) -> Result<Cut, Stop> {
    p.put_out(&[b"Reading volume ", file, b" as a patch, thresh=0.5\n"].concat());
    let m = files::whole(p, file)?.ok_or(Stop::Exit(1))?;
    let have = m.geom.width;
    if have as usize != n {
        let text =
            format!("ERROR: MRISreadPatch(): dimension mismatch, width={have}, nvertices={n}");
        return Err(refuse(p, &[text.as_bytes()]));
    }
    let first = files::first_frame(&m);
    let mut cut = Cut::none(n);
    for (k, &v) in cut.kept.iter_mut().zip(&first) {
        *k = f64::from(v) > 0.5;
    }
    Ok(cut)
}

/// A GIFTI file (FS-1006): FreeSurfer reads it into a surface nobody gets, and nothing is cut.
fn whole(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Cut>, Stop> {
    if told(p, &FS_1006, "nothing cut", "an error") {
        return Ok(match surfaces::mris_read(p, file, true)? {
            Some(_) => Some(Cut {
                kept: vec![true; n],
                places: Vec::new(),
            }),
            None => return Err(crate::speech::CRASHED),
        });
    }
    let what = "a GIFTI patch is read into a new surface FreeSurfer does not return (the surface given stays whole): refused";
    wrong(p, codes::UNSUPPORTED, file, what);
    Ok(None)
}

/// `MRISwritePatch`: the vertices kept, with their places; the writer's status.
pub(crate) fn write(p: &mut Process, s: &Surface, kept: &[bool], file: &[u8]) -> Result<i32, Stop> {
    let kind = file_name_type(p, file);
    if matches!(kind, format::GEO | format::STL) {
        return write::mris_write(p, s, file);
    }
    let mut to = match CFile::open(file, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let text: [&[u8]; 3] = match kind {
                format::ASCII => [b"MRISwritePatchAscii: could not open file ", file, b""],
                _ => [b"MRISwritePatch: can't create file ", file, b"\n"],
            };
            p.error_printf(codes::NO_FILE, &text.concat());
            return Ok(codes::NO_FILE);
        }
    };
    let near = s.mesh.neighbours();
    // (a vertex beside one that is gone is on the border: its number is below 0)
    let number = |v: usize| {
        let inside = near.of(v).iter().all(|&u| kept[u as usize]);
        if inside {
            v as i32 + 1
        } else {
            -(v as i32 + 1)
        }
    };
    let there = || (0..kept.len()).filter(|&v| kept[v]);
    let count = there().count();
    let mut b: Vec<u8> = Vec::with_capacity(16 * count + 64);
    if kind == format::ASCII {
        let whole = |f: &&[u32; 3]| f.iter().all(|&v| kept[v as usize]);
        let faces: Vec<_> = s.mesh.faces().iter().enumerate().collect();
        let faces: Vec<_> = faces.into_iter().filter(|(_, f)| whole(f)).collect();
        let m = faces.len();
        b.extend_from_slice(b"#!ascii version of patch ");
        b.extend_from_slice(&s.name);
        b.extend_from_slice(b". The 1st index is not a vertex number\n");
        b.extend_from_slice(format!("{count} {m}\n").as_bytes());
        let text = format!("nvertices={count} (valid={count}) nfaces={m}\n");
        p.put_out(text.as_bytes());
        for v in there() {
            b.extend_from_slice(format!("{} vno={v}\n", number(v)).as_bytes());
            let [x, y, z] = s.position.at(v).map(|c| sprintf_f64(b"%f", f64::from(c)));
            b.extend_from_slice(&[&x[..], b"  ", &y, b"  ", &z, b"\n"].concat());
        }
        for (k, f) in faces {
            b.extend_from_slice(format!("{k}\n{} {} {} \n", f[0], f[1], f[2]).as_bytes());
        }
    } else {
        b.extend(NEW.to_be_bytes());
        b.extend((count as i32).to_be_bytes());
        for v in there() {
            b.extend(number(v).to_be_bytes());
            b.extend(s.position.at(v).iter().flat_map(|c| c.to_be_bytes()));
        }
    }
    to.write_bytes(&b);
    Ok(codes::NONE)
}
