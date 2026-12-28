// SPDX-License-Identifier: Apache-2.0
//! `mri_relabel_hypointensities` (`specs/mri_relabel_hypointensities.md`): what was labelled cortex deep inside the white surface is dark white
//! matter.
//!
//! FreeSurfer tests one voxel after the other. Here the voxels of a hemisphere's cortex are listed once and tested on all threads, each on its own;
//! the rounds in which dark voxels beside the cortex become cortex look only at the dark ones.

use larmorx_core::cscan::strtol10;
use larmorx_core::defects::{FS_608, FS_1643, FS_1644, FS_1645, FS_1647};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::nearest::Nearest;
use larmorx_fs_surf::read::read_shape;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::surface::Surface;
use larmorx_fs_surf::threads::{each, filled, pieces};
use larmorx_fs_volumes::input::Reader;
use larmorx_fs_volumes::interior;
use larmorx_fs_volumes::voxels::Reading;

use crate::CRASHED;

const PROGRAM: &str = "mri_relabel_hypointensities";
/// The label of dark white matter; those of each hemisphere's become it.
const DARK: f32 = 77.0;
const SIDED: [f32; 2] = [78.0, 79.0];
/// Each hemisphere's cortex.
const CORTEX: [(&str, f32); 2] = [("lh", 3.0), ("rh", 42.0)];
/// How far from a voxel its nearest vertex is looked for, mm.
const REACH: f32 = 8.0;
/// How deep a voxel lies inside that is no cortex, mm.
const DEEP: f32 = 1.0;

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = words.get(1..).unwrap_or_default();
    if versions > 0 {
        // (said before all that follows)
        p.flush();
        if args.is_empty() {
            return Ok(0);
        }
    }
    p.diag_init();
    let (sides, names) = parse(p, args)?;
    let (labels, surfaces, out) = match names {
        [labels, surfaces, out, ..] => (labels, surfaces, Some(out)),
        [labels, surfaces] if p.mode().reproduce() => {
            p.note(&FS_1643, "FreeSurfer's crash at the output");
            (labels, surfaces, None)
        }
        _ => {
            if names.len() == 2 {
                p.note(&FS_1643, "the usage");
            }
            return Err(usage(p));
        }
    };
    let Some(mut m) = Reader::default().read_named(p, labels)? else {
        return gone(p, "could not read input segmentation ", labels);
    };
    let mut head = Head::of(p, &m)?;
    for ((side, _), code) in CORTEX
        .iter()
        .zip(LEFT..)
        .filter(|(_, c)| sides[usize::from(c - LEFT)])
    {
        let file = [&surfaces[..], format!("/{side}.white").as_bytes()].concat();
        p.put_out(&[b"reading input surface ", &file[..], b"...\n"].concat());
        let threads = p.io_threads();
        let Some((surface, shape)) = read_shape(p, &file, true, threads)? else {
            return gone(p, "could not read surface file ", &file);
        };
        p.put_out(format!("relabeling {side} hypointensities...\n").as_bytes());
        let n = head.deep(p, &m, &surface, &shape, code)?;
        p.put_out(format!("{n} voxels changed to hypointensity...\n").as_bytes());
    }
    let n = head.beside_cortex() + head.beside_cortex();
    p.put_out(format!("{n} hypointense voxels neighboring cortex changed\n").as_bytes());
    head.into(p, &mut m)?;
    let Some(out) = out else {
        return Err(Stop::Exit(CRASHED));
    };
    if p.mri_write(&mut m, out, -1)? != 0 {
        let reproduce = p.mode().reproduce();
        let told = ["status 1", "status 0"];
        p.note(&FS_1644, told[usize::from(reproduce)]);
        return Ok(i32::from(!reproduce));
    }
    Ok(0)
}

/// §1: which hemispheres are done, and the names after the options.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<([bool; 2], &'a [Vec<u8>]), Stop> {
    let mut sides = [true; 2];
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        match &name.to_ascii_lowercase()[..] {
            b"lh" | b"lh-only" => {
                p.put_out(b"only processing left hemisphere\n");
                sides[1] = false;
            }
            b"rh" | b"rh-only" => {
                p.put_out(b"only processing right hemisphere\n");
                sides[0] = false;
            }
            b"debug_voxel" => {
                let Some((at, after)) = rest.split_at_checked(3) else {
                    if p.mode().reproduce() {
                        p.note(&FS_1645, "FreeSurfer's crash");
                        return Err(Stop::Exit(CRASHED));
                    }
                    p.note(&FS_1645, "an error");
                    let what = b" needs a column, a row and a slice\n";
                    let text = [PROGRAM.as_bytes(), b": option ", arg, what];
                    p.put_err(&text.concat());
                    return Err(Stop::Exit(1));
                };
                rest = after;
                let [x, y, z] = [0, 1, 2].map(|k| strtol10(&at[k]).0 as i32);
                p.put_out(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
            }
            b"-version" => {
                p.put_err(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"-help" => return Err(usage(p)),
            n if matches!(n.first(), Some(b'?' | b'u')) => return Err(usage(p)),
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((sides, rest))
}

fn usage(p: &mut Process) -> Stop {
    let what = "[options] <input aseg> <surface  directory> <output aseg>";
    p.put_err(format!("usage: {PROGRAM} {what}\n").as_bytes());
    Stop::Exit(1)
}

/// The end at a file that does not read.
fn gone<T>(p: &mut Process, what: &str, name: &[u8]) -> Result<T, Stop> {
    let text = [PROGRAM.as_bytes(), b": ", what.as_bytes(), name].concat();
    p.error_exit(codes::NO_FILE, &text)?;
    Err(Stop::Exit(255))
}

/// The edges of faces that are not wide are shorter than this, mm: a point 8 mm from every vertex is then farther than 1 mm from every face
/// (nothing on a triangle is farther from its nearest corner than its longest edge over the root of 3).
const WIDE: f32 = 12.0;

/// The first three rows of a matrix.
type Rows = [[f32; 4]; 3];

/// The labels that the program knows, as codes.
const OTHER: u8 = 0;
const HYPO: u8 = 1;
const SIDE: u8 = 2;
const LEFT: u8 = 3;

/// A segmentation's labels as codes, and the voxels whose label is another now.
struct Head {
    size: [usize; 3],
    codes: Vec<u8>,
    changed: Vec<usize>,
}

impl Head {
    fn of(p: &mut Process, m: &Mri) -> Result<Head, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let mut codes = vec![OTHER; size.iter().product()];
        let values = Reading::of(p, m, 0)?;
        each(
            p.io_threads(),
            pieces(&mut codes, 1 << 16),
            |(first, to)| {
                let mut v = [0f32; 1024];
                for (k, to) in to.chunks_mut(1024).enumerate() {
                    let v = &mut v[..to.len()];
                    values.read(first + k * 1024, v);
                    for (to, v) in to.iter_mut().zip(&*v) {
                        // (a label is C's `int` of a voxel)
                        *to = match v.trunc() {
                            v if v == DARK => HYPO,
                            v if SIDED.contains(&v) => SIDE,
                            v if v == CORTEX[0].1 => LEFT,
                            v if v == CORTEX[1].1 => LEFT + 1,
                            _ => OTHER,
                        };
                    }
                }
            },
        );
        Ok(Head {
            size,
            codes,
            changed: Vec::new(),
        })
    }

    fn set(&mut self, k: usize, code: u8) {
        self.codes[k] = code;
        self.changed.push(k);
    }

    /// A hemisphere's cortex deeper inside its surface than 1 mm becomes dark (§2, step 2): how many voxels.
    fn deep(
        &mut self,
        p: &mut Process,
        m: &Mri,
        surface: &Surface,
        s: &Shape,
        cortex: u8,
    ) -> Result<usize, Stop> {
        let sided: Vec<usize> = self.places(SIDE);
        sided.into_iter().for_each(|k| self.set(k, HYPO));
        let to_space = p.surface_ras_from_voxel(&mut m.geom.clone())?;
        let to_space: Rows = std::array::from_fn(|r| {
            std::array::from_fn(|c| to_space.at(r as i32 + 1, c as i32 + 1))
        });
        let near = Nearest::new(&s.at, |v| !s.is_ripped(v));
        let listed = self.places(cortex);
        let threads = p.io_threads();
        let found = filled(threads, listed.len(), |i| {
            let q = self.point(&to_space, listed[i]);
            let Some((v, _)) = near.find(&s.at, q, REACH, |_| true) else {
                return Place::Far;
            };
            let (v, n) = (&s.at[v as usize], &s.normal[v as usize]);
            let [x, y, z] = std::array::from_fn(|k| (f64::from(q[k]) - f64::from(v[k])) as f32);
            let inside = n[0] * x + n[1] * y + n[2] * z < 0.0;
            if inside && (x * x + y * y + z * z).sqrt() > DEEP {
                Place::Deep
            } else {
                Place::Cortex
            }
        });
        let mut count = 0;
        let mut far = Vec::new();
        for (k, place) in listed.into_iter().zip(found) {
            match place {
                Place::Deep => {
                    self.set(k, HYPO);
                    count += 1;
                }
                Place::Far => far.push(k),
                Place::Cortex => {}
            }
        }
        let crosses = crossed(p, surface, s, m)?;
        if !crosses {
            // (FreeSurfer works out the distance for every hemisphere, looked at or not)
            if p.mode().reproduce() {
                interior::interior(p, surface, m, threads)?;
            }
            p.note(&FS_608, "the labels, which need no voxel of the surface");
        }
        let far = Far {
            voxels: far,
            crosses,
        };
        Ok(count + self.far(p, m, surface, s, &to_space, far)?)
    }

    /// Voxels far from every vertex (FS-1647): FreeSurfer never changes them. Each is asked whether it lies inside, which is deep enough
    /// where no face is wide; else the distance of every voxel is worked out (it is the same answer where the volume holds the whole
    /// surface; where it cuts it, the distance's inside runs out through the cut).
    fn far(
        &mut self,
        p: &mut Process,
        m: &Mri,
        surface: &Surface,
        s: &Shape,
        to_space: &Rows,
        Far {
            voxels: far,
            crosses,
        }: Far,
    ) -> Result<usize, Stop> {
        if far.is_empty() {
            return Ok(0);
        }
        let threads = p.io_threads();
        let deep: Vec<usize> = if longest_edge(s) < WIDE {
            let shadow = Shadow::new(s);
            let point = |i: usize| self.point(to_space, far[i]);
            let inside = filled(threads, far.len(), |i| shadow.holds(point(i)));
            let all = far.into_iter().zip(inside);
            all.filter(|(_, inside)| *inside).map(|(k, _)| k).collect()
        } else if !crosses {
            Vec::new()
        } else {
            let away = interior::distance(p, surface, m, threads)?;
            let values = Reading::of(p, &away, 0)?;
            far.into_iter().filter(|&k| values.at(k) < -DEEP).collect()
        };
        if deep.is_empty() {
            return Ok(0);
        }
        let n = deep.len();
        if p.mode().reproduce() {
            p.note(&FS_1647, format!("{n} voxels stay cortex"));
            return Ok(0);
        }
        p.note(&FS_1647, format!("{n} voxels become hypointensities"));
        deep.into_iter().for_each(|k| self.set(k, HYPO));
        Ok(n)
    }

    /// A voxel's position beside the surface, mm.
    fn point(&self, to_space: &Rows, k: usize) -> [f32; 3] {
        let [w, h, _] = self.size;
        let at = [k % w, k / w % h, k / w / h].map(|c| c as f32);
        to_space.map(|[a, b, c, d]| a * at[0] + b * at[1] + c * at[2] + d)
    }

    fn places(&self, code: u8) -> Vec<usize> {
        let all = self.codes.iter().enumerate();
        all.filter(|(_, c)| **c == code).map(|(k, _)| k).collect()
    }

    /// A round in which the dark voxels at a face of the cortex become cortex, the left hemisphere's first (§2, step 3): how many.
    fn beside_cortex(&mut self) -> usize {
        let [w, h, d] = self.size;
        let codes = &self.codes;
        let beside = |k: usize, code: u8| {
            let [x, y, z] = [k % w, k / w % h, k / w / h];
            (x > 0 && codes[k - 1] == code)
                || (x + 1 < w && codes[k + 1] == code)
                || (y > 0 && codes[k - w] == code)
                || (y + 1 < h && codes[k + w] == code)
                || (z > 0 && codes[k - w * h] == code)
                || (z + 1 < d && codes[k + w * h] == code)
        };
        let found: Vec<(usize, u8)> = (self.places(HYPO).into_iter())
            .filter_map(|k| {
                let mut sides = [LEFT, LEFT + 1].into_iter();
                sides.find(|&c| beside(k, c)).map(|c| (k, c))
            })
            .collect();
        found.iter().for_each(|&(k, c)| self.set(k, c));
        found.len()
    }

    /// The labels put into the volume.
    fn into(self, p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
        let [w, h, _] = self.size;
        for k in self.changed {
            let label = match self.codes[k] {
                LEFT => CORTEX[0].1,
                HYPO => DARK,
                _ => CORTEX[1].1,
            };
            let [x, y, z] = [k % w, k / w % h, k / w / h].map(|v| v as i32);
            p.mri_set_vox_val(m, x, y, z, 0, label, 0)?;
        }
        Ok(())
    }
}

/// The longest edge of a surface, mm.
fn longest_edge(s: &Shape) -> f32 {
    let long = |a: u32, b: u32| {
        let (a, b) = (&s.at[a as usize], &s.at[b as usize]);
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>()
    };
    let faces = s.mesh.faces().iter();
    let all = faces.map(|&[a, b, c]| long(a, b).max(long(b, c)).max(long(c, a)));
    all.fold(0.0, f32::max).sqrt()
}

/// A closed surface's faces by the squares of 2 mm that they lie over, seen along the first axis.
struct Shadow<'a> {
    s: &'a Shape,
    low: [f64; 2],
    size: [usize; 2],
    first: Vec<u32>,
    faces: Vec<u32>,
}

impl<'a> Shadow<'a> {
    const SQUARE: f64 = 2.0;

    fn new(s: &'a Shape) -> Shadow<'a> {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for v in &s.at {
            for k in 0..2 {
                let c = f64::from(v[k + 1]);
                (low[k], high[k]) = (low[k].min(c), high[k].max(c));
            }
        }
        let size = [0, 1].map(|k| ((high[k] - low[k]) / Self::SQUARE).max(0.0) as usize + 1);
        let mut shadow = Shadow {
            s,
            low,
            size,
            first: vec![0; size[0] * size[1] + 1],
            faces: Vec::new(),
        };
        // (counted, then listed)
        for f in s.mesh.faces() {
            shadow.over(f).for_each(|c| shadow.first[c + 1] += 1);
        }
        for c in 1..shadow.first.len() {
            shadow.first[c] += shadow.first[c - 1];
        }
        let mut next = shadow.first.clone();
        shadow.faces = vec![0; *next.last().unwrap_or(&0) as usize];
        for (k, f) in s.mesh.faces().iter().enumerate() {
            for c in shadow.over(f) {
                shadow.faces[next[c] as usize] = k as u32;
                next[c] += 1;
            }
        }
        shadow
    }

    /// The squares under a face's box.
    fn over(&self, f: &[u32; 3]) -> impl Iterator<Item = usize> + use<> {
        let [rows, columns] = [0, 1].map(|k| {
            let at = f.map(|v| f64::from(self.s.at[v as usize][k + 1]));
            let cell = |c: f64| ((c - self.low[k]) / Self::SQUARE) as usize;
            let (low, high) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
            cell(low)..=cell(high).min(self.size[k] - 1)
        });
        let wide = self.size[1];
        rows.flat_map(move |r| columns.clone().map(move |c| r * wide + c))
    }

    /// Whether a point lies inside: a line from it along the first axis leaves the surface once more than it enters it. (The point is
    /// moved by less than a thousandth of a mm, so that the line meets no edge.)
    fn holds(&self, q: [f32; 3]) -> bool {
        let q = [
            f64::from(q[0]),
            f64::from(q[1]) + 1.37e-4,
            f64::from(q[2]) + 2.11e-4,
        ];
        let cell = [0, 1].map(|k| (q[k + 1] - self.low[k]) / Self::SQUARE);
        if (0..2).any(|k| !(0.0..self.size[k] as f64).contains(&cell[k])) {
            return false;
        }
        let c = cell[0] as usize * self.size[1] + cell[1] as usize;
        let mut crossings = 0usize;
        for &f in &self.faces[self.first[c] as usize..self.first[c + 1] as usize] {
            let v = self.s.mesh.faces()[f as usize].map(|v| {
                let v = &self.s.at[v as usize];
                [0, 1, 2].map(|k| f64::from(v[k]) - q[k])
            });
            let turn = |a: &[f64; 3], b: &[f64; 3]| a[1] * b[2] - a[2] * b[1];
            let part = [turn(&v[1], &v[2]), turn(&v[2], &v[0]), turn(&v[0], &v[1])];
            if part.iter().all(|&t| t > 0.0) || part.iter().all(|&t| t < 0.0) {
                let whole: f64 = part.iter().sum();
                let at = (0..3).map(|k| part[k] / whole * v[k][0]).sum::<f64>();
                crossings += usize::from(at > 0.0);
            }
        }
        crossings % 2 == 1
    }
}

/// Whether a surface crosses the volume: a vertex lies in it, or a voxel does on one of its faces.
fn crossed(p: &mut Process, surface: &Surface, s: &Shape, m: &Mri) -> Result<bool, Stop> {
    let to_scanner = if surface.geometry.valid == 1 {
        p.vg_tkreg_to_ras(&surface.geometry)?
    } else {
        p.vg_tkreg_to_ras(&m.geom)?
    };
    let to_voxel = p.extract_r_to_i(&m.geom)?;
    let to_voxel = p.matrix_multiply(to_voxel.as_ref(), to_scanner.as_ref(), None)?;
    if let Returned::New(to_voxel) = to_voxel {
        let last = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n as f32 - 2.0);
        let inside = |v: &[f32; 4]| {
            (0..3).all(|k| {
                let row = [1, 2, 3, 4].map(|c| to_voxel.at(k as i32 + 1, c));
                let at = row[0] * v[0] + row[1] * v[1] + row[2] * v[2] + row[3];
                (1.0..=last[k]).contains(&at)
            })
        };
        if s.at.iter().any(inside) {
            return Ok(true);
        }
    }
    let mut quiet = Process::new(
        p.env.clone(),
        p.mode(),
        Box::new(std::io::sink()),
        Box::new(std::io::sink()),
    );
    Ok(interior::interior(&mut quiet, surface, m, p.io_threads()).is_ok())
}

/// Voxels of the cortex far from every vertex, of a surface that crosses the volume or does not.
struct Far {
    voxels: Vec<usize>,
    crosses: bool,
}

/// Where a voxel of the cortex lies.
#[derive(Clone, Copy, Default)]
enum Place {
    #[default]
    Cortex,
    /// Inside the white surface, more than 1 mm from it.
    Deep,
    /// No vertex is near.
    Far,
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_fs_surf::mesh::Mesh;

    use super::*;

    /// Beside a point's place in a box with a dent, whose sides lie along the line that is followed.
    #[test]
    fn inside_a_box() {
        let corner = |k: u32| [k & 1, k >> 1 & 1, k >> 2 & 1].map(|b| b as f32 * 10.0);
        let at: Vec<[f32; 4]> = (0..8)
            .map(corner)
            .map(|[x, y, z]| [x, y, z, 0.0])
            .chain([[5.0, 5.0, 4.0, 0.0]])
            .collect();
        // (the upper side dented down to 4 by a fifth point)
        let faces = vec![
            [0, 2, 3],
            [0, 3, 1],
            [0, 1, 5],
            [0, 5, 4],
            [2, 6, 7],
            [2, 7, 3],
            [0, 4, 6],
            [0, 6, 2],
            [1, 3, 7],
            [1, 7, 5],
            [4, 5, 8],
            [5, 7, 8],
            [7, 6, 8],
            [6, 4, 8],
        ];
        let mesh = Mesh::new(at.len(), faces);
        let s = Shape::bare(Arc::new(mesh), at);
        let shadow = Shadow::new(&s);
        for (q, inside) in [
            ([5.0, 5.0, 3.0], true),
            ([5.0, 5.0, 5.0], false),
            ([1.0, 5.0, 8.5], true),
            ([5.0, 1.0, 8.5], true),
            ([5.0, 1.0, 9.0], false),
            ([-1.0, 5.0, 5.0], false),
            ([11.0, 5.0, 5.0], false),
            ([5.0, 11.0, 5.0], false),
            ([5.0, 5.0, -3.0], false),
        ] {
            assert_eq!(shadow.holds(q), inside, "{q:?}");
        }
    }
}
