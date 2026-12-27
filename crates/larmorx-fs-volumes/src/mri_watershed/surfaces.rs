// SPDX-License-Identifier: Apache-2.0
//! The surfaces that the strip writes (`specs/mri_watershed.md` §5.9).

use larmorx_core::defects::FS_1666;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::columns;
use larmorx_fs_surf::write::mris_write;

use super::balloon::{Balloon, Until, V3, displaced, three};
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
    if let Some(name) = &o.brain_surface {
        write(p, o, brain, g, name, "_brain_surface")?;
    }
    if let Some((by, name)) = &o.shrunk {
        let mut b = copy(brain);
        moved(p, &mut b, 5, -by);
        write(p, o, &b, g, name, "_brain_surface")?;
    }
    let Some(name) = &o.surfaces else {
        return Ok(());
    };
    let mut b = copy(brain);
    moved(p, &mut b, 5, 0.0);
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
    let k = super::balloon::mode();
    let vox = brain.grid.at(head.middle.map(|v| v as f32));
    let middle = if k == 0 || k == 33 || k >= 40 {
        head.middle
    } else if k == 34 {
        head.middle.map(|v| f64::from(v as f32))
    } else if k == 35 {
        let c = vox.map(f64::from);
        brain.grid.to_surface.map(|r| {
            f64::from(r[0]) * c[0]
                + f64::from(r[1]) * c[1]
                + f64::from(r[2]) * c[2]
                + f64::from(r[3])
        })
    } else if k == 32 {
        let v = [0, 1, 2].map(|r| {
            let m = &brain.grid.inverse()[r];
            f64::from(m[0]) * head.middle[0]
                + f64::from(m[1]) * head.middle[1]
                + f64::from(m[2]) * head.middle[2]
                + f64::from(m[3])
        });
        super::fitted::to_surface(&brain.grid, v)
    } else {
        super::fitted::to_surface(&brain.grid, vox.map(f64::from))
    };
    let scale = if k == 33 {
        1.8 * f64::from(head.radius)
    } else {
        scale
    };
    if (120..132).contains(&k) {
        let q = k - 120;
        let r = f64::from(head.radius);
        let c = head.middle;
        for at in &mut b.shape.at {
            for a in 0..3 {
                let x: f32 = at[a];
                at[a] = match q {
                    0 => x * (1.8f32 * head.radius as f32) + c[a] as f32,
                    1 => x * (1.8 * r) as f32 + c[a] as f32,
                    2 => (f64::from(x * (1.8 * r) as f32) + c[a]) as f32,
                    3 => (f64::from(x) * (1.8 * r) + c[a]) as f32,
                    4 => (f64::from(x) * f64::from(1.8f32 * head.radius as f32) + c[a]) as f32,
                    5 => (1.8 * f64::from(x * head.radius as f32) + c[a]) as f32,
                    6 => (1.8 * f64::from(x) * r + c[a]) as f32,
                    7 => (1.8 * f64::from(x) * r + f64::from(c[a] as f32)) as f32,
                    8 => ((1.8 * r * f64::from(x)) as f32) + c[a] as f32,
                    9 => (f64::from((1.8 * r * f64::from(x)) as f32) + c[a]) as f32,
                    10 => ((1.8 * r).trunc() * f64::from(x) + c[a]) as f32,
                    _ => (1.8 * r.trunc() * f64::from(x) + c[a]) as f32,
                };
            }
        }
    } else {
        b.place([scale; 3], middle);
    }
    if std::env::var("LX_D").is_ok() {
        eprintln!("  start {:?} {:?}", head.middle, head.radius);
    }
    p.put_out(b"\n      outer skin surface matching...");
    let bone = (head.white / 3).min(head.tissue.max);
    let transition = head.tissue.transition;
    let until = Until {
        measure: 1.0,
        least: 20,
        most: 200,
        more: 0,
    };
    let planes = std::cell::RefCell::new(Vec::new());
    let passes = b.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n): (V3, V3) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let samples = Samples::of(b, head.input, x, n, planes.borrow()[v]);
            let f = samples.skin(bone, transition);
            samples.log(v, bone, transition);
            let (t, s) = (
                if super::balloon::mode() == 69 {
                    super::balloon::held(around.tangent)
                } else {
                    around.tangent
                },
                around.normal,
            );
            displaced(t, s, 0.5, n, f as f32)
        },
        |b, _, _| {
            *planes.borrow_mut() = tissues::planes(b);
            Ok(())
        },
    )?;
    p.put_out(format!("{passes} iterations").as_bytes());
    Ok(b)
}
