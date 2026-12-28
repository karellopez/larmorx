// SPDX-License-Identifier: Apache-2.0
//! The surfaces that the strip writes (`specs/mri_watershed.md` §5.9).

use larmorx_core::defects::FS_1666;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::columns;
use larmorx_fs_surf::write::mris_write;

use super::balloon::{Balloon, Until, V3, pulled, three};
use super::fitted::Samples;
use super::options::Options;
use super::template::smoothed;
use super::tissues::{self, Tissue};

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

/// What the skin is looked for with.
pub struct Head<'a> {
    pub input: &'a [u8],
    pub geometry: &'a VolGeom,
    pub radius: i32,
    /// The brain's middle in the surface's coordinates.
    pub middle: [f64; 3],
    pub tissue: Tissue,
    pub white: i32,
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

fn copy(b: &Balloon) -> Balloon {
    Balloon {
        shape: b.shape.clone(),
        surface: b.surface.clone(),
        grid: b.grid.clone(),
    }
}

/// The surfaces that the options ask for.
pub fn save(p: &mut Process, o: &Options, brain: &Balloon, head: &Head) -> Result<(), Stop> {
    let g = head.geometry;
    // (one name for all of them: the last that was given)
    let Some(name) = &o.name else {
        return Ok(());
    };
    if o.brain_surface {
        write(p, o, brain, g, name, "_brain_surface")?;
    }
    let mut b = copy(brain);
    if o.shrunk.is_some() || o.surfaces {
        moved(p, &mut b, 5, 0.0);
    }
    if let Some(by) = o.shrunk {
        moved(p, &mut b, 0, -by);
        write(p, o, &b, g, name, "_brain_surface")?;
    }
    if !o.surfaces {
        return Ok(());
    }
    write(p, o, &b, g, name, "_brain_surface")?;
    moved(p, &mut b, 0, 3.0);
    moved(p, &mut b, 5, 0.0);
    write(p, o, &b, g, name, "_inner_skull_surface")?;
    let mut skin = skin(p, brain, head)?;
    moved(p, &mut skin, 3, 0.0);
    write(p, o, &skin, g, name, "_outer_skin_surface")?;
    moved(p, &mut skin, 3, -3.0);
    moved(p, &mut skin, 5, 0.0);
    write(p, o, &skin, g, name, "_outer_skull_surface")
}

/// A sphere fitted to the skin.
fn skin(p: &mut Process, brain: &Balloon, head: &Head) -> Result<Balloon, Stop> {
    let mut b = Balloon::read(p, "ic5.tri", brain.grid.clone())?;
    let scale = f64::from((1.8 * f64::from(head.radius)) as f32);
    b.place([scale; 3], head.middle);
    p.put_out(b"\n      outer skin surface matching...");
    let bone = (head.white / 3).min(head.tissue.max);
    let transition = head.tissue.transition;
    let until = Until {
        measure: 1.0,
        least: 20,
        most: 200,
        more: 0,
        longest: 1.0,
    };
    let planes = std::cell::RefCell::new(Vec::new());
    let passes = b.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n): (V3, V3) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let samples = Samples::of(b, head.input, x, n, planes.borrow()[v]);
            let f = samples.skin(bone, transition);
            pulled(around.tangent, around.normal, n, f as f32)
        },
        |b, _, _| {
            *planes.borrow_mut() = tissues::planes(b);
            Ok(())
        },
    )?;
    p.put_out(format!("{passes} iterations").as_bytes());
    Ok(b)
}
