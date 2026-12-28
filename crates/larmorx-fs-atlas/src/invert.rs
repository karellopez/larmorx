// SPDX-License-Identifier: Apache-2.0
//! `-invert-and-save <morph> <inverse>` (spec §2.5 with §4.10's last paragraph): a morph read, its inverse computed on
//! the grid of its image geometry and written as a morph.

use larmorx_core::defects::FS_2326;
use larmorx_fs_core::io::fstags::StoredGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::em::program::{file_name, line, named};
use crate::mgh::{Geometry, Place};
use crate::morph::{self, Ends, NodesOf, Written};
use crate::reg::P3;

/// A morph read: its grid, positions and geometries.
pub struct MorphFile {
    pub dims: [usize; 3],
    pub pos: Vec<P3>,
    pub orig: Vec<P3>,
    pub image: (Geometry, Vec<u8>),
    pub atlas: (Geometry, Vec<u8>),
}

fn geometry_of(g: &StoredGeom) -> (Geometry, Vec<u8>) {
    let geometry = Geometry {
        width: g.width,
        height: g.height,
        depth: g.depth,
        sizes: [g.xsize, g.ysize, g.zsize],
        cosines: [g.x, g.y, g.z],
        centre: g.c,
    };
    (geometry, g.name.cstr().to_vec())
}

/// Reads a morph or a warp volume with the lines that tells; `None` when it does not read.
pub fn read_morph(p: &mut Process, name: &[u8], place: &Place) -> Result<Option<MorphFile>, Stop> {
    let Some(m) = p.gcam_read(&file_name(name, place))? else {
        return Ok(None);
    };
    let (mut pos, mut orig) = (Vec::with_capacity(m.len()), Vec::with_capacity(m.len()));
    for i in 0..m.len() {
        let node = m.node(i);
        pos.push(node.now);
        orig.push(node.orig);
    }
    Ok(Some(MorphFile {
        dims: m.grid().map(|v| v.max(0) as usize),
        pos,
        orig,
        image: geometry_of(&m.image),
        atlas: geometry_of(&m.atlas),
    }))
}

/// `-invert-and-save` (§2.5): returns the exit status.
pub fn invert_and_save(
    p: &mut Process,
    morph: &[u8],
    inverse: &[u8],
    place: &Place,
) -> Result<i32, Stop> {
    line(p, "Loading gcam");
    let Some(m) = read_morph(p, morph, place)? else {
        return Ok(1);
    };
    line(p, "Computing inverse of GCAM");
    let img = [m.image.0.width, m.image.0.height, m.image.0.depth].map(|v| v.max(1) as usize);
    let vals = crate::ca::map::indices(&(&m).into(), img);
    line(p, "Filling inverse of GCAM");
    let [w, h, d] = img;
    line(p, format!("Allocating inv_gcam...({w}, {h}, {d})"));
    named(p, "Saving inverse to ", inverse, "");
    // (nodes x outermost; in the volumes x runs fastest)
    let at = |i: usize| {
        let (x, y, z) = (i / (h * d), i / d % h, i % d);
        let o = x + w * (y + h * z);
        [0, 1, 2].map(|a: usize| vals[a][o])
    };
    let written = Written::of(p, &file_name(inverse, place));
    let status = if written == Written::Nothing {
        named(p, "GCAMwrite(", inverse, ")");
        p.note(
            &FS_2326,
            "-invert-and-save: the inverse's name is no morph's, nothing is written",
        );
        if !p.mode().reproduce() {
            let text = [&b"mri_ca_register: "[..], inverse, morph::NAMES].concat();
            p.error_printf(codes::BAD_PARM, &text);
        }
        codes::BAD_PARM
    } else {
        let nodes = NodesOf {
            dims: img,
            spacing: 1,
            exp_k: 0.0,
            node: &|i| [at(i).map(f64::from); 2],
            label: &|_| 0,
        };
        let ends = Ends {
            image: (&m.atlas.0, &m.atlas.1),
            atlas: (&m.image.0, &m.image.1),
            kind: 2,
            affine: None,
            before: [morph::UNNAMED; 2],
            truncated: true,
        };
        morph::write(p, inverse, &nodes, &ends, written, place)?
    };
    Ok(match status {
        0 => 0,
        status => larmorx_fs_core::messages::exit_status(status),
    })
}
