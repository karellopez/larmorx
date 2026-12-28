// SPDX-License-Identifier: Apache-2.0
//! The surfaces that the strip writes (`specs/mri_watershed.md` §5.9).

use larmorx_core::defects::{FS_1665, FS_1666};
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read;
use larmorx_fs_surf::shape::columns;
use larmorx_fs_surf::write::mris_write;

use super::balloon::{Around, Balloon, Grid, Until, pulled, three};
use super::error;
use super::fitted::Samples;
use super::options::Options;
use super::template::smoothed;
use super::tissues::Tissue;
use super::white::White;
use crate::text::doubles;

/// FreeSurfer's buffer for a name.
const BUFFER: usize = 512;

/// A surface as a file of a name with an ending, in the volume's space.
pub fn write(
    p: &mut Process,
    o: &Options,
    b: &Balloon,
    g: &VolGeom,
    name: &[u8],
    ending: &str,
) -> Result<(), Stop> {
    let file = [name, ending.as_bytes()].concat();
    if file.len() >= BUFFER {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1666,
            if reproduce {
                "FreeSurfer's stop"
            } else {
                "the whole name"
            },
        );
        if reproduce {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
    }
    let mut s = b.surface.clone();
    s.position = columns(&b.shape.at);
    s.geometry = g.clone();
    s.geometry.valid = 1;
    s.real_ras = i32::from(!o.surface_ras);
    s.file_real_ras = s.real_ras;
    s.face_normal = None;
    mris_write(p, &s, &file)?;
    Ok(())
}

/// What the other surfaces are looked for with.
pub struct Head<'a> {
    pub input: &'a [u8],
    pub geometry: &'a VolGeom,
    pub radius: i32,
    /// The brain's middle in the surface's coordinates.
    pub middle: [f64; 3],
    /// What the second fit measures: nothing where the first was the only one.
    pub tissue: Option<Tissue>,
    pub white: White,
}

/// A surface smoothed so many times, then moved along its normals.
fn moved(p: &mut Process, b: &mut Balloon, times: usize, by: f32) {
    smoothed(p, b, times);
    if by != 0.0 {
        for (at, n) in b.shape.at.iter_mut().zip(&b.shape.normal) {
            (0..3).for_each(|a| at[a] += by * n[a]);
        }
        b.normals(p);
    }
}

/// The surfaces that the options ask for, drawn into `on` when there is one; with `-LABEL` the volume of the tissues between
/// them.
pub fn save(
    p: &mut Process,
    o: &Options,
    brain: &Balloon,
    head: &Head,
    mut on: Option<&mut [u8]>,
) -> Result<Option<Vec<u8>>, Stop> {
    let g = head.geometry;
    // (one name for all of them: the last that was given)
    let Some(name) = &o.name else {
        return Ok(None);
    };
    if o.brain_surface {
        write(p, o, brain, g, name, SURFACES[3])?;
    }
    let mut b = brain.clone();
    if o.shrunk.is_some() || o.surfaces {
        moved(p, &mut b, 5, 0.0);
    }
    if let Some(by) = o.shrunk {
        moved(p, &mut b, 0, -by);
        write(p, o, &b, g, name, SURFACES[3])?;
    }
    if !o.surfaces {
        return Ok(None);
    }
    let mut done = |p: &mut Process, b: &Balloon, which: usize| {
        write(p, o, b, g, name, SURFACES[which])?;
        // (the brain's was drawn before it was smoothed)
        if let (Some(on), true) = (&mut on, which != 3) {
            b.draw(on);
        }
        Ok::<_, Stop>(())
    };
    done(p, &b, 3)?;
    moved(p, &mut b, 0, 3.0);
    moved(p, &mut b, 5, 0.0);
    done(p, &b, 2)?;
    // (without the second fit FreeSurfer has neither a place nor values for the skin's sphere, and always fails)
    let Some(tissue) = head.tissue else {
        p.put_out(MATCHING);
        return Err(error(p, "\n Problem in find normal "));
    };
    let mut skin = skin(p, brain, head, &tissue)?;
    moved(p, &mut skin, 3, 0.0);
    done(p, &skin, 0)?;
    moved(p, &mut skin, 3, -3.0);
    moved(p, &mut skin, 5, 0.0);
    done(p, &skin, 1)?;
    if o.labels {
        return labels(p, o, brain, head, &tissue, name).map(Some);
    }
    Ok(None)
}

/// The surfaces' endings, from the outside in.
const SURFACES: [&str; 4] = [
    "_outer_skin_surface",
    "_outer_skull_surface",
    "_inner_skull_surface",
    "_brain_surface",
];

/// The labels of what lies within each of them, and of what is found by its value.
const SKIN: u8 = 1;
const BONE: u8 = 2;
const FLUID: u8 = 3;
const GREY: u8 = 4;
const WHITE: u8 = 5;
const FAT: u8 = 6;

/// `-LABEL` (§5.10): what lies between the surfaces' files.
fn labels(
    p: &mut Process,
    o: &Options,
    brain: &Balloon,
    head: &Head,
    t: &Tissue,
    name: &[u8],
) -> Result<Vec<u8>, Stop> {
    p.put_out(b"\n      tissue label process");
    let mut to = vec![0u8; head.input.len()];
    for (ending, label) in SURFACES.iter().zip([SKIN, BONE, FLUID, GREY]) {
        let file = [name, ending.as_bytes()].concat();
        let read = read::read_shape(p, &file, true, brain.threads)?;
        let (surface, shape) = read.ok_or(Stop::Exit(1))?;
        let mut b = Balloon {
            shape,
            surface,
            ..brain.clone()
        };
        let c = head.geometry.c;
        if c != [0.0; 3] && !o.surface_ras {
            let reproduce = p.mode().reproduce();
            let what = if reproduce {
                "shifted by the volume's centre"
            } else {
                "in the volume's own space"
            };
            p.note(&FS_1665, what);
            if !reproduce {
                b.grid = Grid::of(p, head.geometry, true)?;
            }
        }
        let mut within = vec![true; to.len()];
        let outside = b.outside(-1.0);
        outside.places().for_each(|k| within[k] = false);
        p.put_out(b"\n      mri_strip_skull: done peeling brain");
        let mut n = 0u64;
        for (to, within) in to.iter_mut().zip(within) {
            if within {
                *to = label;
                n += 1;
            }
        }
        if label == BONE {
            let g = head.geometry;
            let voxel = f64::from(g.xsize * g.ysize * g.zsize);
            p.put_out(&doubles(
                &format!("\n\nSkull Size = {n} voxels, voxel volume = %2.3f mm3\n           = %2.0f mmm3 = %2.3f cm3\n"),
                &[voxel, n as f64 * voxel, f64::from(n as f32 / 1000.0) * voxel],
            ));
        }
    }
    let dark = (2 * t.max + t.transition) / 3;
    let bright = (t.grey + head.white.min - 10) / 2;
    for (to, &v) in to.iter_mut().zip(head.input) {
        let v = i32::from(v);
        *to = match *to {
            GREY if v < dark => FLUID,
            GREY if v > bright => WHITE,
            BONE if v > bright => FAT,
            label => label,
        };
    }
    Ok(to)
}

const MATCHING: &[u8] = b"\n      outer skin surface matching...";

/// A sphere fitted to the skin.
fn skin(p: &mut Process, brain: &Balloon, head: &Head, tissue: &Tissue) -> Result<Balloon, Stop> {
    let mut b = Balloon::read(p, "ic5.tri", brain.grid.clone(), brain.threads)?;
    let scale = f64::from((1.8 * f64::from(head.radius)) as f32);
    b.place([scale; 3], head.middle);
    p.put_out(MATCHING);
    let bone = (head.white.value / 3).min(tissue.max);
    let transition = tissue.transition;
    let until = Until {
        measure: 1.0,
        least: 20,
        most: 200,
        more: 0,
    };
    let pull = |_: &(), b: &Balloon, v: usize, around: &Around| {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let f = Samples::of(b, head.input, x, n).skin(bone, transition);
        pulled(around.tangent, around.normal, n, f as f32)
    };
    let passes = b.fit(
        p,
        &until,
        &mut (),
        |_, _, _| Ok(()),
        pull,
        |_, _, _, _| Ok(()),
    )?;
    p.put_out(format!("{passes} iterations").as_bytes());
    Ok(b)
}
