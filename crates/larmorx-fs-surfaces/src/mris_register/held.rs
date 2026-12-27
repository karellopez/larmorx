// SPDX-License-Identifier: Apache-2.0
//! What a surface's regions say (`specs/mris_register.md` §2 item 2, §3d): the medial wall left out (`-annot`), labels that have to stay
//! where a classifier knows their region (`-L`).

use std::sync::Arc;

use larmorx_core::defects::{FS_1588, FS_2020, FS_2021, FS_2022};
use larmorx_core::math::{cosf, sinf};
use larmorx_fs_atlas::cortex::files::Annotation;
use larmorx_fs_atlas::cortex::gcs::Gcs;
use larmorx_fs_atlas::cortex::nodes::Sphere;
use larmorx_fs_atlas::em::program::End;
use larmorx_fs_core::labels::ctabops::{find_annotation, rgb_to_annotation};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::nearest::Nearest;
use larmorx_fs_surf::shape::{Four, Shape};

/// The most labels a command line may give.
pub(super) const MOST: usize = 99;
/// What is said when the medial wall is left out.
pub(super) const SAID: &[u8] = b"ripping medial wall...\n";

/// The vertices of the medial wall, by an annotation's names for it.
pub(super) struct Wall {
    vertices: Vec<usize>,
}

impl Wall {
    /// The wall of an annotation file, or none after a message.
    pub fn read(p: &mut Process, surface: &Surface, name: &[u8]) -> Result<Option<Wall>, Stop> {
        let (a, status) = Annotation::read(p, surface, name)?;
        if status != 0 {
            let t = [b"mris_register: could not read annot file ", name].concat();
            p.error_exit(codes::BAD_PARM, &t)?;
            return Ok(None);
        }
        let Some(table) = &a.table else {
            p.note(&FS_1588, "an error (FreeSurfer reads entries never set)");
            let t = [b"mris_register: the annotation has no colour table: ", name].concat();
            p.error_exit(codes::BAD_FILE, &t)?;
            return Ok(None);
        };
        let walls = [&b"Unknown"[..], b"Medial_wall"].map(|n| p.ctab_name_to_index(table, n));
        // (a colour the table does not have is the region of a name it does not have)
        let of = a.of.iter().enumerate();
        let vertices = of
            .filter(|&(_, &a)| walls.contains(&find_annotation(table, a)))
            .map(|(v, _)| v)
            .collect();
        Ok(Some(Wall { vertices }))
    }

    /// The wall's vertices and every face that has one left out of `s` (its vertices in the file's order).
    pub fn leave_out(&self, s: &mut Shape) {
        for &v in &self.vertices {
            s.rip(v);
        }
        let mesh = s.mesh.clone();
        for (f, corners) in mesh.faces().iter().enumerate() {
            if corners.iter().any(|&v| s.is_ripped(v as usize)) {
                s.rip_face(f);
            }
        }
    }
}

/// A label's vertices, which have to lie where a classifier has seen their region.
pub(super) struct Held {
    vertices: Vec<i32>,
    /// The classifier's places, and whether each of them knows the region.
    at: Vec<Four>,
    knows: Vec<bool>,
    near: Nearest,
    /// The width of a cube of FreeSurfer's table: nothing further away is found.
    reach: f32,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({} vertices)", self.vertices.len())
    }
}

/// The end another crate's reader came to, as this one's.
fn stop(e: End) -> Stop {
    match e {
        End::Status(status) => Stop::Exit(status),
        End::Stop(stop) => stop,
    }
}

impl Held {
    /// `-L label classes name`.
    pub fn read(p: &mut Process, [label, classes, name]: [&[u8]; 3]) -> Result<Held, Stop> {
        let wrong = |p: &mut Process, t: &[&[u8]]| -> Stop {
            match p.error_exit(codes::NO_FILE, &t.concat()) {
                Err(stop) => stop,
                Ok(()) => Stop::Exit(255),
            }
        };
        let Some(points) = p.label_read(None, label)? else {
            return Err(wrong(
                p,
                &[b"mris_register: could not read label file ", label],
            ));
        };
        let vertices = points.points().iter().map(|q| q.vno).collect();
        let Some(mut atlas) = Gcs::read(p, classes).map_err(stop)? else {
            return Err(wrong(
                p,
                &[b"mris_register: could not read GCSA file ", classes],
            ));
        };
        // (its lines are what is left of it: only the places' regions are used here)
        atlas.regularize(p).map_err(stop)?;
        let region = match &atlas.table {
            Some(table) => {
                let i = p.ctab_name_to_index(table, name);
                let found = usize::try_from(i).ok().and_then(|i| table.entries.get(i));
                let Some(Some(e)) = found else {
                    if p.mode().reproduce() {
                        p.note(&FS_2020, "the classifier's file named, as FreeSurfer does");
                        let t = [b"mris_register: could not map name ", classes, b" to index"];
                        return Err(wrong(p, &t));
                    }
                    p.note(
                        &FS_2020,
                        "the name and the file (FreeSurfer names the file)",
                    );
                    let t = [
                        &b"mris_register: could not map name "[..],
                        name,
                        b" to index in ",
                        classes,
                    ];
                    return Err(wrong(p, &t));
                };
                rgb_to_annotation(e.rgbai[0], e.rgbai[1], e.rgbai[2])
            }
            None if p.mode().reproduce() => {
                p.note(&FS_2021, "the region 0, as FreeSurfer has it");
                p.error_printf(codes::BAD_PARM, b"CTABfindName: ct was NULL");
                p.error_printf(codes::BAD_PARM, b"CTABannotationAtIndex: ct was NULL");
                0
            }
            None => {
                p.note(&FS_2021, "an error (FreeSurfer goes on with the region 0)");
                let t = [
                    &b"mris_register: the classifier "[..],
                    classes,
                    b" has no colour table",
                ];
                return Err(wrong(p, &t));
            }
        };
        let Some(sphere) = Sphere::read(p, atlas.prior_order).map_err(stop)? else {
            return Err(wrong(
                p,
                &[b"mris_register: could not read GCSA file ", classes],
            ));
        };
        let at: Vec<Four> = sphere.at.iter().map(|&[x, y, z]| [x, y, z, 0.0]).collect();
        let knows = (0..at.len())
            .map(|place| atlas.region[atlas.regions(place)].contains(&region))
            .collect();
        Ok(Held {
            vertices,
            near: Nearest::new(&at, |_| true),
            at,
            knows,
            reach: (2.0 * sphere.longest) as f32,
        })
    }

    /// How many of the label's vertices, each moved by `to`, lie where their region was never seen.
    fn astray(
        &self,
        p: &mut Process,
        s: &Shape,
        to: impl Fn([f32; 3]) -> [f32; 3],
    ) -> Result<usize, Stop> {
        let mut astray = 0;
        for &v in self.vertices.iter().filter(|&&v| v >= 0) {
            let there = (v as usize) < s.vertices();
            let place = there.then(|| {
                let [x, y, z, _] = s.at[s.place_of(v as usize)];
                self.near
                    .find(&self.at, to([x, y, z]), self.reach, |_| true)
            });
            let Some((place, _)) = place.flatten() else {
                if p.mode().reproduce() {
                    p.note(&FS_2022, "FreeSurfer's crash");
                    return Err(Stop::Exit(139));
                }
                p.note(&FS_2022, "an error (FreeSurfer reads outside its tables)");
                let what = if there {
                    "is far from the classifier's sphere"
                } else {
                    "is none of the surface's"
                };
                let t = format!("mris_register: vertex {v} of a label held in place {what}");
                p.error_exit(codes::NO_FILE, t.as_bytes())?;
                return Err(Stop::Exit(255));
            };
            astray += usize::from(!self.knows[place as usize]);
        }
        Ok(astray)
    }
}

/// The labels of a command line, and what each vertex weighs that is not where it belongs (`-E`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Labels {
    pub(super) held: Vec<Arc<Held>>,
    pub(super) weight: f64,
}

impl Labels {
    /// The error every sum of errors begins with.
    pub fn error(&self, p: &mut Process, s: &Shape) -> Result<f64, Stop> {
        self.error_moved(p, s, |at| at)
    }

    /// That error with every vertex moved by `to` first.
    fn error_moved(
        &self,
        p: &mut Process,
        s: &Shape,
        to: impl Fn([f32; 3]) -> [f32; 3],
    ) -> Result<f64, Stop> {
        let mut sum = 0.0;
        for h in &self.held {
            // (each vertex added by itself, as a weight need not be a whole number)
            for _ in 0..h.astray(p, s, &to)? {
                sum += self.weight;
            }
        }
        Ok(sum)
    }

    /// That error for the surface turned about x, y and z as the first rotation's search turns it, by `[a, b, g]` (radians) each.
    pub fn errors_turned(
        &self,
        p: &mut Process,
        s: &Shape,
        [b, g]: [f32; 2],
        a: &[f32],
    ) -> Result<Vec<f64>, Stop> {
        let (sg, cg, sb, cb) = (sinf(-g), cosf(-g), sinf(-b), cosf(-b));
        a.iter()
            .map(|&a| {
                let (sa, ca) = (sinf(a), cosf(a));
                self.error_moved(p, s, |[x, y, z]| {
                    let by = 100.0 / (x * x + y * y + z * z).sqrt();
                    let [x, y, z] = [x * by, y * by, z * by];
                    let (y, z) = (y * cg + z * sg, z * cg - y * sg);
                    let (x, z) = (x * cb + z * sb, z * cb - x * sb);
                    [x * ca + y * sa, y * ca - x * sa, z]
                })
            })
            .collect()
    }

    pub fn any(&self) -> bool {
        !self.held.is_empty()
    }
}
