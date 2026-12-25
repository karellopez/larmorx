// SPDX-License-Identifier: Apache-2.0
//! A number per vertex in a paint file (`.w`), or in a volume where the name is a volume's (`MRISwriteValues`,
//! `specs/freesurfer-surfio.md` §130.2).

use larmorx_core::defects::FS_126;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add64, div64, mul32, mul64, sqrt64, sub64, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;

/// The values written, with FreeSurfer's lines about them: the writer's status.
pub(crate) fn write(p: &mut Process, v: &[f32], name: &[u8]) -> Result<i32, Stop> {
    if p.mri_identify(name) != ftype::UNKNOWN {
        let mut m = p.mri_alloc_sequence(v.len() as i32, 1, 1, types::FLOAT, 1)?;
        m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
        return p.write_named(&mut m, name);
    }
    let dot = name.iter().rposition(|&c| c == b'.');
    let file = match dot.and_then(|k| name.get(k + 1)) {
        Some(b'w') => name.to_vec(),
        _ => [name, b".w"].concat(),
    };
    if file.len() >= BUFFER {
        let what = format!("a name of {} bytes", file.len());
        p.note(&FS_126, what);
        if p.mode().reproduce() {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
    }
    let mut out = match CFile::open(&file, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let text = [b"Can't create file ", &file[..], b"\n"].concat();
            p.error_exit(codes::NO_FILE, &text)?;
            return Ok(codes::NO_FILE);
        }
    };
    let kept: Vec<(usize, f32)> = v
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, v)| *v != 0.0)
        .collect();
    let mut bytes = Vec::with_capacity(5 + 7 * kept.len());
    let three = |n: usize| [(n >> 16) as u8, (n >> 8) as u8, n as u8];
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend(three(kept.len()));
    for &(k, v) in &kept {
        bytes.extend(three(k));
        bytes.extend(v.to_be_bytes());
        if !v.is_finite() {
            let tail = format!("): val at vertex {k} is not finite");
            let text = [b"MRISwriteValues(", &file[..], tail.as_bytes()].concat();
            p.error_printf(codes::BAD_PARM, &text);
        }
    }
    out.write_bytes(&bytes);
    drop(out);
    if kept.is_empty() {
        p.put_out(b"Warning: all vertex values are zero\n");
        return Ok(codes::NONE);
    }
    let n = kept.len() as f64;
    let (mut sum, mut squares, mut least, mut most) = (0.0, 0.0, 1000.0f64, -1000.0f64);
    for &(_, v) in &kept {
        sum = add64(sum, widen(v));
        squares = add64(widen(mul32(v, v)), squares);
        least = least.min(f64::from(v));
        most = most.max(f64::from(v));
    }
    let mean = div64(sum, n);
    let variance = sub64(div64(squares, n), mul64(mean, mean));
    let deviation = if variance > 0.0 {
        sqrt64(variance)
    } else {
        0.0
    };
    let mut line = Vec::new();
    for (what, v) in [
        ("avg", mean),
        (", stdev", deviation),
        (", min", least),
        (", max", most),
    ] {
        line.extend_from_slice(what.as_bytes());
        line.extend_from_slice(&sprintf_f64(b" = %2.3f", v));
    }
    line.push(b'\n');
    p.put_out(&line);
    Ok(codes::NONE)
}
