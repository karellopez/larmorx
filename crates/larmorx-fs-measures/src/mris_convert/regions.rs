// SPDX-License-Identifier: Apache-2.0
//! What `mris_convert` writes of a surface's regions (`specs/mris_convert.md` §2, step 4): an annotation in another format or with another
//! table, a number for each region, a label as an annotation of one region.

use std::collections::HashMap;

use larmorx_core::cscan::{is_c_space, strtof};
use larmorx_core::defects::{FS_1965, FS_1966, FS_2438, FS_2443};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{errno_of, ftype};
use larmorx_fs_core::mri::{ColorTable, ColorTableEntry};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::gifti_parts::{Overlay, UNIFORM_INTENT, write_numbers, write_overlay};
use larmorx_fs_surf::values::{write_gifti_labels, write_values};

use super::options::Options;
use super::{ended, said};
use crate::annotation::{self, Annotation};
use crate::on_surface;

/// `--annot`: the annotation as the output's name says, or `--parcstats`'s numbers.
pub(super) fn annotation(
    p: &mut Process,
    s: &Surface,
    o: &Options,
    name: &[u8],
    output: &[u8],
) -> Result<i32, Stop> {
    let mut table = None;
    if let Some(file) = &o.table {
        table = p.ctab_read_ascii(file);
        if table.is_none() {
            if p.mode().fix() {
                p.note(&FS_2438, "an error");
                return Ok(1);
            }
            p.note(&FS_2438, "the annotation's own table");
        }
    }
    let Some(a) = annotation::read_as(p, s, name, o.array, table.as_ref())? else {
        p.put_out(&[b"ERROR: failed to read annotation ", name, b"\n"].concat());
        return Ok(1);
    };
    if let Some(file) = &o.statistics {
        return numbers(p, s, &a, file, output);
    }
    if annotation::write_as(p, s, &a, output, !o.no_table)? != 0 {
        p.put_out(&[b"ERROR: failed to write annotation ", output, b"\n"].concat());
        return Ok(1);
    }
    Ok(0)
}

/// A region's number: its colour's.
fn number_of(e: &ColorTableEntry) -> i32 {
    e.rgbai[0] | e.rgbai[1] << 8 | e.rgbai[2] << 16
}

/// `--parcstats`: the number that a text gives each region, at the region's vertices.
fn numbers(
    p: &mut Process,
    s: &Surface,
    a: &Annotation,
    file: &[u8],
    output: &[u8],
) -> Result<i32, Stop> {
    let text = match std::fs::read(path_of(file)) {
        Ok(t) => t,
        Err(e) => {
            p.errno = errno_of(&e);
            // (the message comes without the system's words: FreeSurfer's number of an error is 0 by then)
            p.errno = 0;
            p.error_exit(
                codes::BAD_FILE,
                &[b"ERROR: can't open file ", file].concat(),
            )?;
            return Err(Stop::Exit(251));
        }
    };
    let Some(table) = &a.table else {
        if p.mode().reproduce() {
            p.note(&FS_2443, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_2443, "an error");
        return Ok(said(
            p,
            "the annotation has no colour table: its regions have no names",
        ));
    };
    let mut there: HashMap<i32, bool> = a.of.iter().map(|&r| (r, false)).collect();
    let mut values: HashMap<i32, f32> = HashMap::new();
    let (mut name, mut value): (Vec<u8>, f32) = (Vec::new(), 0.0);
    for line in text.split_inclusive(|&b| b == b'\n') {
        let mut words = (line.split(|&b| is_c_space(b))).filter(|w| !w.is_empty());
        let (n, v) = (words.next(), words.next());
        let v = v.map(strtof).filter(|v| v.1 > 0).map(|v| v.0);
        if n.is_none() || v.is_none() {
            if p.mode().fix() {
                p.note(&FS_1966, "passed over");
                continue;
            }
            p.note(&FS_1966, "what the line before gave");
        }
        if let Some(n) = n {
            name = n.to_vec();
        }
        value = v.unwrap_or(value);
        let of = (table.entries.iter().flatten()).find(|e| e.name.eq_ignore_ascii_case(&name));
        let Some(region) = of.map(number_of) else {
            continue;
        };
        if let Some(seen) = there.get_mut(&region) {
            *seen = true;
            values.insert(region, value);
            let v = sprintf_f64(b"%9.9f", value.into());
            p.put_out(&[b"label: ", &name[..], b", val: ", &v, b"\n"].concat());
        }
    }
    let of = |r: &i32| values.get(r).copied().unwrap_or(0.0);
    let v: Vec<f32> = a.of.iter().map(of).collect();
    let low = output.to_ascii_lowercase();
    // (a GIFTI file and a text have the name as it is given, any other the surface's side before it)
    let code = if low.ends_with(b".gii") {
        write_numbers(p, &v, output)
    } else if low.ends_with(b".asc") {
        as_text(p, s, &v, output)?
    } else {
        write_values(p, s, &v, output)?
    };
    Ok(ended(p, code))
}

/// A vertex's number, place and value a line.
fn as_text(p: &mut Process, s: &Surface, v: &[f32], output: &[u8]) -> Result<i32, Stop> {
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
    if let Err(e) = std::fs::write(path_of(output), &b) {
        p.errno = errno_of(&e);
        let what = b"mrisWriteAsciiCurvatureFile() could not open output file ";
        p.error_exit(codes::BAD_FILE, &[&what[..], output, b".\n"].concat())?;
        return Ok(codes::BAD_FILE);
    }
    Ok(codes::NONE)
}

/// The colours of a table's entry from 0 to 1.
fn entry(name: &[u8], colour: [i32; 4], shares: [f32; 4]) -> Option<ColorTableEntry> {
    Some(ColorTableEntry {
        name: name.to_vec(),
        rgbai: colour,
        rgbaf: shares,
        ..ColorTableEntry::default()
    })
}

/// `--label`: the label as an annotation of one region, and `--labelstats`: its values.
pub(super) fn label(
    p: &mut Process,
    s: &Surface,
    o: &Options,
    (file, name): (&[u8], &[u8]),
    output: &[u8],
) -> Result<i32, Stop> {
    let reproduce = p.mode().reproduce();
    let Some(label) = on_surface::label_of(p, file)? else {
        if reproduce {
            p.note(&FS_1965, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1965, "an error");
        return Ok(1);
    };
    let n = s.mesh.vertices();
    let mut of = vec![0; n];
    let mut values = vec![0f32; n];
    // its colour: that of its name in FreeSurfer's own table
    let home = p.env.get("FREESURFER_HOME").unwrap_or_default().to_vec();
    let theirs = p.ctab_read_ascii(&[&home[..], b"/FreeSurferColorLUT.txt"].concat());
    let own = theirs.and_then(|t| {
        let mut named = t.entries.into_iter().flatten();
        named.find(|e| e.name.eq_ignore_ascii_case(name))
    });
    let own = match own {
        Some(e) => entry(name, e.rgbai, e.rgbaf),
        None => entry(name, [220, 20, 20, 255], [0.8, 0.08, 0.08, 1.0]),
    };
    let region = own.as_ref().map_or(0, number_of);
    for q in label.points() {
        let Some(v) = usize::try_from(q.vno).ok().filter(|&v| v < n) else {
            if reproduce {
                p.note(&FS_1965, "a vertex the surface does not have left out");
                continue;
            }
            p.note(&FS_1965, "an error");
            let t = format!(
                "the label's vertex {} is not one of the surface's {n}",
                q.vno
            );
            return Ok(said(p, &t));
        };
        (of[v], values[v]) = (region, q.stat);
    }
    let kind = p.mri_identify(output);
    if !matches!(kind, ftype::ANNOT | ftype::GIFTI) {
        let what = b"ERROR: unknown file annot file type specified for output: ";
        p.put_out(&[&what[..], output, b"\n"].concat());
        return Ok(1);
    }
    let a = Annotation {
        of,
        table: Some(ColorTable {
            entries: vec![entry(b"unknown", [0; 4], [0.0; 4]), own],
            fname: b"miniColorTable".to_vec(),
            version: 2,
            ..ColorTable::default()
        }),
    };
    // (a GIFTI file has the name as it is given)
    let code = if kind == ftype::GIFTI {
        write_gifti_labels(p, &a.of, a.table.as_ref(), output)?
    } else {
        annotation::write(p, s, &a, output)?
    };
    if code != 0 {
        return Ok(1);
    }
    let Some(file) = &o.label_values else {
        return Ok(0);
    };
    if p.mri_identify(file) != ftype::GIFTI {
        let what = b"ERROR: unknown file file type specified for --labelstats: ";
        p.put_out(&[&what[..], file, b"\n"].concat());
        return Ok(1);
    }
    let v = Overlay {
        intent: UNIFORM_INTENT,
        frames: vec![values],
        ..Overlay::default()
    };
    Ok(i32::from(write_overlay(p, &v, file) != 0))
}
