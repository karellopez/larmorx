// SPDX-License-Identifier: Apache-2.0
//! The names of surface files (`specs/freesurfer-surfio.md` §79, §60): the format a name says, the GIFTI form a name may
//! have beside it, and a short name's folder and side.

use larmorx_core::defects::{FS_126, FS_148, FS_149, FS_356};
use larmorx_fs_core::files::{has_folder, last_separator};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop};

use crate::surface::Surface;

/// The formats a surface file's name says (`MRISfileNameType`).
pub mod format {
    /// A binary quadrangle or triangle file, which its first bytes tell apart.
    pub const BINARY: i32 = 0;
    pub const ASCII: i32 = 1;
    pub const GEO: i32 = 2;
    pub const SURFACE_VOLUME: i32 = 3;
    pub const ICO: i32 = 4;
    pub const VTK: i32 = 5;
    pub const STL: i32 = 6;
    pub const GIFTI: i32 = 7;
    pub const ANNOT: i32 = 8;
    /// A name the volume formats take by its ending.
    pub const VOLUME: i32 = 9;
    pub const LABEL: i32 = 10;
}

/// The size of FreeSurfer's buffers for a name.
const BUFFER: usize = 1024;

/// The part of a name after its last separator.
pub fn last_part(name: &[u8]) -> &[u8] {
    &name[last_separator(name).map_or(0, |i| i + 1)..]
}

/// The folder of a name (before its last separator), `.` without one.
pub fn folder(name: &[u8]) -> &[u8] {
    last_separator(name).map_or(b".", |i| &name[..i])
}

/// A name's text up to its first NUL.
pub(crate) fn c_str(name: &[u8]) -> &[u8] {
    &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())]
}

/// `prefix`, `name` and `suffix` as one message.
pub(crate) fn text(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// Whether a file opens for reading; `errno` set when it does not.
pub(crate) fn opens(p: &mut Process, name: &[u8]) -> bool {
    match CFile::open(name, b"r") {
        Ok(_) => true,
        Err(e) => {
            p.errno = e;
            false
        }
    }
}

/// FS-126: a name FreeSurfer writes into a 1,024-byte buffer. Taken whole; with `reproduce` 1,024 bytes or more end the
/// program as its C library does.
pub(crate) fn fits(p: &mut Process, bytes: usize) -> Result<(), Stop> {
    if bytes < BUFFER {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(
            &FS_126,
            format!("a name of {bytes} bytes ended the program with a buffer-overflow abort"),
        );
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        p.flush();
        return Err(Stop::Exit(134));
    }
    p.note(
        &FS_126,
        format!("a name of {bytes} bytes taken whole (FreeSurfer ends in a buffer-overflow abort)"),
    );
    Ok(())
}

/// `MRISfileNameType(name)` (§79): the format a name says ([`format`]).
pub fn file_name_type(p: &mut Process, name: &[u8]) -> i32 {
    let name = c_str(name);
    if p.id_extension_from_name(name).is_some() {
        return format::VOLUME;
    }
    let last = last_part(name);
    if last.len() >= BUFFER {
        p.note(
            &FS_356,
            "a name's last part of 1,024 bytes or more taken whole (FreeSurfer writes past its buffer)",
        );
    }
    let cut = |s: &[u8], c: u8| s.iter().rposition(|&b| b == c);
    let mut part = last;
    for c in [b'#', b'@'] {
        if let Some(i) = cut(part, c) {
            part = &part[..i];
        }
    }
    let ending = match cut(part, b'@').or_else(|| cut(part, b'.')) {
        Some(i) => part[i + 1..].to_ascii_uppercase(),
        None => Vec::new(),
    };
    match &ending[..] {
        b"ASC" => format::ASCII,
        b"GEO" => format::GEO,
        b"TRI" | b"ICO" => format::ICO,
        b"VTK" => format::VTK,
        b"STL" => format::STL,
        b"GII" => format::GIFTI,
        b"MGH" | b"MGZ" => format::SURFACE_VOLUME,
        b"ANNOT" => format::ANNOT,
        b"LABEL" => format::LABEL,
        _ => format::BINARY,
    }
}

/// Whether a format is one of the surfaces' own (the GIFTI rules leave its name alone).
pub(crate) fn own_format(t: i32) -> bool {
    matches!(
        t,
        format::ASCII | format::ICO | format::GEO | format::STL | format::VTK | format::GIFTI
    )
}

/// Whether `FS_GII` asks for GIFTI names (`.gii`, nothing else).
fn wants_gifti(p: &Process) -> bool {
    p.env.get("FS_GII") == Some(b".gii")
}

/// A name with `.gii` after it.
fn gifti_name(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    fits(p, name.len() + 4)?;
    Ok(text(&[name, b".gii"]))
}

/// The GIFTI rule for readers (`__MRISapplyFSGIIread`, §60): the file to read, and whether it is the GIFTI form.
pub fn name_to_read(p: &mut Process, name: &[u8]) -> Result<(Vec<u8>, bool), Stop> {
    let name = c_str(name);
    let gii = gifti_name(p, name)?;
    if opens(p, name) && opens(p, &gii) {
        p.put_out(&text(&[
            b"[ERROR] both ",
            name,
            b" and ",
            &gii,
            b" exist. Check FS_GII setting, remove unused files\n",
        ]));
        return Err(Stop::Exit(1));
    }
    if wants_gifti(p) {
        if opens(p, &gii) {
            p.put_out(&text(&[
                b"[INFO] read, FS_GII set, read as ",
                &gii,
                b" (",
                name,
                b")\n",
            ]));
            return Ok((gii, true));
        }
        p.put_out(&text(&[
            b"[INFO] read, FS_GII set, cannot find ",
            &gii,
            b", trying ",
            name,
            b" ...\n",
        ]));
    } else if !opens(p, name) {
        p.put_out(&text(&[
            b"[INFO] read, cannot find ",
            name,
            b", trying ",
            &gii,
            b" ...\n",
        ]));
        return Ok((gii, true));
    }
    Ok((name.to_vec(), false))
}

/// The GIFTI rule for writers (`__MRISapplyFSGIIwrite`, §60): the file to write. The other form of the name there already
/// ends the program.
pub fn name_to_write(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    let name = c_str(name);
    if wants_gifti(p) {
        let gii = text(&[name, b".gii"]);
        if gii.len() >= BUFFER {
            p.note(
                &FS_149,
                "a GIFTI name of 1,024 bytes or more taken whole (FreeSurfer writes past its caller's buffer)",
            );
        }
        p.put_out(&text(&[
            b"[WARN] write, FS_GII set, write as ",
            &gii,
            b" (",
            name,
            b")\n",
        ]));
        if opens(p, name) {
            p.put_out(&text(&[
                b"[ERROR] attemp to write GIFTI ",
                &gii,
                b", its regular form ",
                name,
                b" exists\n",
            ]));
            return Err(Stop::Exit(1));
        }
        return Ok(gii);
    }
    let gii = gifti_name(p, name)?;
    if opens(p, &gii) {
        p.put_out(&text(&[
            b"[ERROR] attemp to write ",
            name,
            b", its GIFTI form ",
            &gii,
            b" exists\n",
        ]));
        return Err(Stop::Exit(1));
    }
    Ok(name.to_vec())
}

/// The file a short name means beside a surface (`MRISbuildFileName_read`, §60): a name with a folder as it is; else in the
/// surface's folder (the working folder with `FS_POSIX`), with the surface's side before it when the name says none.
pub fn beside(p: &mut Process, surface: &Surface, name: &[u8]) -> Vec<u8> {
    let name = c_str(name);
    if has_folder(name) {
        return whole(p, name.to_vec());
    }
    let dot = name.iter().position(|&b| b == b'.');
    let sided = match dot {
        Some(i) if i >= 2 => name[i - 1] == b'h' && matches!(name[i - 2], b'l' | b'r'),
        Some(i) => {
            if i == 0 || name[0] == b'h' {
                p.note(
                    &FS_148,
                    "a name whose first dot is its first or second byte says no side (FreeSurfer looks at bytes before the name)",
                );
            }
            false
        }
        None => false,
    };
    let here = p.env.is_set("FS_POSIX");
    let dir: &[u8] = if here { b"." } else { folder(&surface.name) };
    let side = if sided {
        &b""[..]
    } else {
        surface.hemisphere.prefix()
    };
    let full = text(&[dir, b"/", side, name]);
    if sided || here {
        // FreeSurfer cuts these names at its buffer's end, with a message (FS-126)
        let line = match (sided, here) {
            (true, true) => 5675,
            (true, false) => 5682,
            _ => 5696,
        };
        return cut(p, full, "MRISbuildFileName_read", line);
    }
    whole(p, full)
}

/// FS-149: a name FreeSurfer writes past its caller's buffer, taken whole.
fn whole(p: &mut Process, name: Vec<u8>) -> Vec<u8> {
    if name.len() >= BUFFER {
        p.note(
            &FS_149,
            "a name of 1,024 bytes or more taken whole (FreeSurfer writes past its caller's buffer)",
        );
    }
    name
}

/// FS-126 where FreeSurfer cuts a name to 1,023 bytes with a message: whole by default.
fn cut(p: &mut Process, mut name: Vec<u8>, who: &str, line: u32) -> Vec<u8> {
    if name.len() < BUFFER {
        return name;
    }
    if p.mode().reproduce() {
        p.note(&FS_126, "a name of 1,024 bytes or more cut to 1,023");
        p.put_err(format!("{who}: Truncation on line {line}\n").as_bytes());
        name.truncate(BUFFER - 1);
    } else {
        p.note(
            &FS_126,
            "a name of 1,024 bytes or more taken whole (FreeSurfer cuts it to 1,023)",
        );
    }
    name
}
