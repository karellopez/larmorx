// SPDX-License-Identifier: Apache-2.0
//! Another subject's sphere in the average brain's place (`-1`, `specs/mris_register.md` §2 item 4): its features as a map.

use larmorx_core::defects::{FS_1586, FS_1752};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::map::Map;
use larmorx_fs_surf::shape::{Shape, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::{Surface, positions, read, values};

use super::fields;
use super::literal::norm;
use super::options::Options;

/// The map of a sphere's three features, or the exit status after a message.
pub(super) fn map(
    p: &mut Process,
    name: &[u8],
    o: &Options,
    threads: usize,
) -> Result<Result<Map, i32>, Stop> {
    let cut = name.iter().rposition(|&c| c == b'/');
    let last = &name[cut.map_or(0, |i| i + 1)..];
    let Some(side) = last.iter().position(|&c| c == b'.') else {
        let t = [b"mris_register: could no scan hemi from ", name].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(Err(1));
    };
    let side = &last[side.saturating_sub(2)..side];
    let folder = cut.map_or(&b"."[..], |i| &name[..i]);
    p.put_err(&[b"reading spherical surface ", name, b"...\n"].concat());
    let Some(surface) = read::mris_read(p, name, true)? else {
        p.error_exit(codes::NO_FILE, b"")?;
        return Ok(Err(1));
    };
    let cols = p.nint(256.0 * f64::from(o.scale)).max(1) as usize;
    let mut s = Shape::measured(p, &surface, threads)?;
    if o.fields.iter().any(|f| f.overlay.is_some()) {
        let prefix = [side, b"."].concat();
        return Ok(
            fields::map_of(p, &surface, &mut s, o, folder, &prefix, cols)?.map(|frames| Map {
                cols,
                rows: 2 * cols,
                frames,
            }),
        );
    }
    let mut frames = Vec::new();
    for k in 0..3 {
        let named = o.curvature[k].as_deref();
        let file = [folder, b"/", side, b".", named.unwrap_or(&o.others[k])].concat();
        let mut own = if named.is_some() {
            let mut v = Values::none(surface.mesh.vertices());
            if values::read_values(p, &surface, &file, &mut v)? != 0 {
                let t = [
                    b"mris_register: could not read curvature file '",
                    &file[..],
                    b"'\n",
                ]
                .concat();
                p.error_printf(p.gerror, &t);
                return Ok(Err(unread(p)));
            }
            v.curvature
        } else {
            let mut other: Surface = surface.clone();
            if positions::read_vertex_positions(p, &mut other, &file)? != 0 {
                let t = [b"mris_register: could not read surface file ", &file[..]].concat();
                p.error_exit(codes::NO_FILE, &t)?;
                return Ok(Err(1));
            }
            let mut bent = Shape::new(s.mesh.clone(), fours(&other.position), threads);
            bent.measure(p)?;
            bent.set_hops(p, 3)?;
            bent.curvatures(p)?.map(|c| c.mean).unwrap_or_default()
        };
        norm(p, &s, o, &mut own);
        p.put_err(
            &[
                b"computing parameterization for surface ",
                &file[..],
                b"...\n",
            ]
            .concat(),
        );
        if o.nonmax {
            p.note(&FS_1586, "each number its own map's, nothing suppressed");
            // (the map is made already: nobody reads the numbers that replace the surface's)
            p.put_out(&[b"suppressing nonmaxima in ", &file[..], b"\n"].concat());
        }
        frames.push(Map::of_surface(p, &mut s, &own, cols, 2 * cols));
        frames.push(vec![1.0; 2 * cols * cols]);
        frames.push(vec![0.0; 2 * cols * cols]);
    }
    Ok(Ok(Map {
        cols,
        rows: 2 * cols,
        frames,
    }))
}

/// The exit status when a curvature file could not be read.
pub(super) fn unread(p: &mut Process) -> i32 {
    if p.gerror != 0 {
        return p.gerror & 0xff;
    }
    if p.mode().reproduce() {
        p.note(&FS_1752, "status 0 though nothing was registered");
        return 0;
    }
    p.note(
        &FS_1752,
        "status 1: a curvature file could not be read (FreeSurfer ends with 0)",
    );
    1
}
