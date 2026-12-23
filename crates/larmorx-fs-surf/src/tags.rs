// SPDX-License-Identifier: Apache-2.0
//! What a binary surface file holds after its faces (`specs/freesurfer-surfio.md` §73): the real-RAS flag, the volume's
//! geometry, a group's area and the command lines.

use larmorx_core::defects::{FS_177, FS_346, FS_347, FS_348};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::errno::ENOMEM;
use larmorx_fs_core::io::tags::tag;
use larmorx_fs_core::maths::mfiles::CStream;
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_fs_core::sse;

use crate::names::{c_str, text};
use crate::surface::Surface;

/// The command lines FreeSurfer's surface has room for.
const COMMANDS: usize = 1000;
/// A length no machine holds (as fs.io's skips take it).
const NO_MEMORY_HOLDS: i64 = 1 << 40;
/// A geometry's block is within this many bytes, but for one with lines that are none of its own.
const BLOCK: usize = 16 * 1024;

/// Which reader reads the tags: the messages name it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reader {
    Triangle,
    Quadrangle,
}

/// The tags from the stream's place to its end, into the surface.
pub(crate) fn read(
    p: &mut Process,
    fp: &mut CFile,
    s: &mut Surface,
    reader: Reader,
) -> Result<(), Stop> {
    if p.env.is_set("FS_SKIP_TAGS") {
        return Ok(());
    }
    let mut len = 0i64;
    loop {
        match p.tag_read_start(fp, &mut len) {
            0 => return Ok(()),
            tag::GROUP_AVG_SURFACE_AREA => {
                s.group_area = p.fread_float(fp);
                if reader == Reader::Quadrangle {
                    let cm2 = sse::widen(sse::div32(s.group_area, 100.0));
                    p.put_out(&text(&[
                        b"reading group avg surface area ",
                        &sprintf_f64(b"%2.0f", cm2),
                        b" cm^2 from file\n",
                    ]));
                }
            }
            tag::OLD_SURF_GEOM => geometry(p, fp, s),
            tag::OLD_USEREALRAS => {
                let mut v = 0;
                p.fread_int_ex(&mut v, fp);
                s.real_ras = v;
            }
            tag::CMDLINE => command(p, fp, s, reader, len)?,
            t => {
                p.tag_skip(fp, t, len)?;
            }
        }
    }
}

/// The geometry's block. Its reader works on a text in memory: a piece of what is left, all of it when that was short.
fn geometry(p: &mut Process, fp: &mut CFile, s: &mut Surface) {
    let mut take = BLOCK;
    loop {
        let rest = fp.rest();
        let all = rest.len() <= take;
        let mut stream = CStream::new(rest[..rest.len().min(take)].to_vec());
        if !all && !holds_block(&stream.bytes) {
            take = rest.len();
            continue;
        }
        p.read_vol_geom(&mut stream, &mut s.geometry);
        fp.skip(stream.pos);
        return;
    }
}

/// Whether a piece holds a whole block surely: nine lines.
fn holds_block(piece: &[u8]) -> bool {
    piece.iter().filter(|&&b| b == b'\n').take(9).count() == 9 && !piece.contains(&0)
        || piece
            .iter()
            .position(|&b| b == 0)
            .is_some_and(|nul| piece[..nul].contains(&b'\n'))
}

/// A command line.
fn command(
    p: &mut Process,
    fp: &mut CFile,
    s: &mut Surface,
    reader: Reader,
    len: i64,
) -> Result<(), Stop> {
    let who: &[u8] = match reader {
        Reader::Triangle => b"MRISread",
        Reader::Quadrangle => b"__MRISreadQuadrangleFile",
    };
    let file = s.name.clone();
    if s.commands.len() >= COMMANDS {
        p.note(
            &FS_347,
            "a 1,001st command line ended the program (FreeSurfer stores it over the surface's own numbers)",
        );
        let msg = text(&[who, b"(", &file, b"): too many commands (1000) in file"]);
        p.error_exit(codes::NO_MEMORY, &msg)?;
        return Ok(());
    }
    let mut len = len;
    if len == -1 {
        if !p.mode().reproduce() {
            p.note(
                &FS_346,
                "a command line of length -1 ended the program (FreeSurfer reads the rest of the file into no memory)",
            );
            let msg = text(&[who, b"(", &file, b"): a command line of length -1"]);
            p.error_exit(codes::BAD_FILE, &msg)?;
            return Ok(());
        }
        p.note(
            &FS_346,
            "a command line of length -1 read as the rest of the file",
        );
        len = fp.rest().len() as i64;
    }
    if !(0..NO_MEMORY_HOLDS).contains(&len) {
        return no_memory(p, reader, &file, len);
    }
    let mut line = vec![0u8; fp.rest().len().min(len as usize)];
    p.tag_read(fp, &mut line, len);
    s.commands.push(c_str(&line).to_vec());
    Ok(())
}

/// A command line of a length no memory holds.
fn no_memory(p: &mut Process, reader: Reader, file: &[u8], len: i64) -> Result<(), Stop> {
    let reproduce = p.mode().reproduce();
    if reader == Reader::Quadrangle {
        if reproduce {
            p.note(
                &FS_348,
                "a command line that cannot be held ended the program with a segmentation fault",
            );
            p.flush();
            return Err(Stop::Exit(139));
        }
        p.note(
            &FS_348,
            "a command line that cannot be held ended the program with a message (FreeSurfer: a segmentation fault)",
        );
    }
    let low = len as i32;
    let shown = if i64::from(low) != len && reproduce {
        p.note(&FS_177, "a command line's length shown as its low 32 bits");
        i64::from(low)
    } else {
        if i64::from(low) != len {
            p.note(
                &FS_177,
                format!(
                    "a command line's length shown as it is (FreeSurfer: its low 32 bits, {low})"
                ),
            );
        }
        len
    };
    p.errno = ENOMEM;
    let msg = text(&[
        b"MRISread(",
        file,
        format!("): could not allocate {shown} byte cmdline").as_bytes(),
    ]);
    p.error_exit(codes::NO_MEMORY, &msg)
}
