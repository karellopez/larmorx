// SPDX-License-Identifier: Apache-2.0
//! The source mask (`specs/mri_label2label.md` §3.4a, §7.4, §7.5): a label's points kept where a surface's values pass a threshold.

use larmorx_core::defects::{FS_1495, FS_1496, FS_1497, FS_1498};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::{Mask, Options};
use super::shown;
use crate::on_surface;

/// One value a vertex and frame.
struct Values {
    vertices: usize,
    frames: usize,
    values: Vec<f32>,
}

/// The label's points whose vertex passes the mask.
pub(super) fn masked(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    m: &Mask,
    label: &Label,
    s: &Surface,
) -> Result<Label, Stop> {
    p.put_out(b"INFO: masking label\n");
    let v = load(p, o, folder, m, s)?;
    let frame = o.mask_frame;
    if frame >= v.frames as i32 {
        p.put_out(
            format!(
                "ERROR:  MaskSurfLabel: specified frame {frame} is greater than the number of frame {}\n",
                v.frames
            )
            .as_bytes(),
        );
        return Err(Stop::Exit(1));
    }
    if label.points().iter().all(|q| q.vno == 0) {
        p.put_out(b"ERROR: MaskSurfLabel: all label vertices are 0, proably\n       not a label created from a surface\n");
        return Err(Stop::Exit(1));
    }
    let points = label.points();
    let mut out = p.label_alloc(points.len() as i32, Some(&label.subject), None)?;
    let mut kept = 0usize;
    let mut own = true;
    for (k, q) in points.iter().enumerate() {
        if q.vno >= v.vertices as i32 {
            p.put_out(
                format!(
                    "ERROR: MaskSurfLabel: label vertex {k} has vno {} which is larger than the number of vertices {} in mask\n",
                    q.vno, v.vertices
                )
                .as_bytes(),
            );
            return Err(Stop::Exit(1));
        }
        let at = usize::try_from(q.vno).ok().zip(usize::try_from(frame).ok());
        let value = at.map_or(0.0, |(v_, f)| v.values[f * v.vertices + v_]);
        let value = match &o.mask_sign[..] {
            b"abs" => value.abs(),
            b"neg" => -value,
            _ => value,
        };
        if value < m.threshold {
            continue;
        }
        own &= kept == k;
        let from = if p.mode().reproduce() {
            points[kept]
        } else {
            *q
        };
        let to = &mut out.places[kept];
        (to.x, to.y, to.z, to.stat) = (from.x, from.y, from.z, from.stat);
        to.vno = q.vno;
        kept += 1;
    }
    if !own {
        p.note(
            &FS_1498,
            if p.mode().reproduce() {
                "each kept point with another point's place"
            } else {
                "each kept point with its own place"
            },
        );
    }
    if kept == 0 {
        p.put_out(b"WARNING: MaskSurfLabel: no overlap between label and mask\n");
        return Err(Stop::Exit(1));
    }
    out.n_points = kept as i32;
    p.put_out(format!("Found {kept} points in source label after masking.\n").as_bytes());
    Ok(out)
}

fn load(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    m: &Mask,
    s: &Surface,
) -> Result<Values, Stop> {
    let n = s.position.len();
    p.put_out(
        &[
            b"Loading surface source data ",
            &m.file[..],
            b" as ",
            shown(&m.format),
            b"\n",
        ]
        .concat(),
    );
    let format = match &m.format {
        Some(f) => f.clone(),
        None if p.mode().reproduce() => {
            p.note(&FS_1495, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        None => {
            p.note(&FS_1495, "the format of the file's name");
            Vec::new()
        }
    };
    let one = |values: Vec<f32>| Values {
        vertices: n,
        frames: 1,
        values,
    };
    let got = match &format[..] {
        b"curv" => {
            let folder: &[u8] = if p.mode().reproduce() {
                b"(null)"
            } else {
                folder
            };
            p.note(&FS_1496, String::from_utf8_lossy(folder).into_owned());
            let hemi = o.source_hemisphere.clone().unwrap_or_default();
            // (the surface knows no subject's name: FreeSurfer's file has none; observed)
            let subject = if p.mode().reproduce() {
                b""
            } else {
                shown(&o.source)
            };
            let file = [folder, b"/", subject, b"/surf/", &hemi, b".", &m.file].concat();
            p.put_out(&[b"Reading curvature file ", &file[..], b"\n"].concat());
            let Some(v) = on_surface::curvature(p, &file, n)? else {
                p.put_out(b"ERROR: reading curvature\n");
                return Err(Stop::Exit(1));
            };
            one(v)
        }
        b"paint" | b"w" => match on_surface::values(p, &m.file, n)? {
            Some(v) => one(v),
            None if p.mode().reproduce() => {
                p.note(&FS_1497, "zeros");
                one(vec![0.0; n])
            }
            None => {
                p.note(&FS_1497, "an error");
                p.put_out(&[b"ERROR: could not read ", &m.file[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        },
        _ => volume(p, m, &format, n)?,
    };
    p.put_out(&[b"Done Loading ", &m.file[..], b"\n"].concat());
    Ok(got)
}

/// Values of any volume format, a vertex a voxel.
fn volume(p: &mut Process, m: &Mask, format: &[u8], n: usize) -> Result<Values, Stop> {
    let kind = if m.format.is_none() {
        ftype::UNKNOWN
    } else {
        let k = p.string_to_type(format);
        if k == ftype::UNKNOWN {
            p.put_out(&[b"ERROR: typestring ", format, b" unrecognized\n"].concat());
            return Err(Stop::Exit(1));
        }
        k
    };
    let Some(v) = p.read_volume(&m.file, kind, true)? else {
        p.put_out(
            &[
                b"ERROR: could not read ",
                &m.file[..],
                format!(" as type {kind}\n").as_bytes(),
            ]
            .concat(),
        );
        return Err(Stop::Exit(1));
    };
    let g = &v.geom;
    let rows = i64::from(g.height) * i64::from(g.depth);
    let wide = i64::from(g.width) * rows;
    if g.height != 1 || g.depth != 1 {
        p.put_out(format!("Reshaping {rows}\n").as_bytes());
    }
    if wide != n as i64 {
        p.put_out(
            format!(
                "ERROR: dimension inconsistency in source data\n       Number of surface vertices = {n}\n       Number of value vertices = {wide}\n"
            )
            .as_bytes(),
        );
        return Err(Stop::Exit(1));
    }
    let frames = v.nframes.max(0) as usize;
    let values = all_values(p, &v, n * frames)?;
    Ok(Values {
        vertices: n,
        frames,
        values,
    })
}

/// A volume's voxels as FreeSurfer reads them, in the order of the file.
fn all_values(p: &mut Process, v: &Mri, count: usize) -> Result<Vec<f32>, Stop> {
    let g = &v.geom;
    let mut out = Vec::with_capacity(count);
    for f in 0..v.nframes {
        for s in 0..g.depth {
            for r in 0..g.height {
                for c in 0..g.width {
                    out.push(p.mri_get_vox_val(v, c, r, s, f, 0)?);
                }
            }
        }
    }
    Ok(out)
}
