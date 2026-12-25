// SPDX-License-Identifier: Apache-2.0
//! `--mm-refine`: the pial surface's targets on several volumes at once (`specs/freesurfer-mris-place-surface.md` §16,
//! `specs/mris_place_surface.md` §10.6). Along each vertex's normal the search keeps the steepest place that is still as bright as the
//! cortex around the vertex in every volume, and ends where another structure or the other hemisphere begins.
//!
//! What depends on the vertices before a vertex (which of them move, what their lines left behind) is done in order and costs next to
//! nothing; the samples along the lines, and the means over nine rings, are taken on threads.

use larmorx_core::defects::{FS_1558, FS_1877, FS_1878, FS_1879};
use larmorx_core::math;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::nearest::Nearest;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_surf::{Columns, Surface, write};

use super::grid::{Grid, Way, Weights};
use super::targets::Target;
use super::{crash, text};

/// The places before and behind the vertex, and how far apart they are, voxels.
const STEPS: i32 = 12;
const STEP: f32 = 0.4;
/// The places a line has at least, and at most.
const LEAST: usize = 25;
const ROOM: usize = 61;
/// The slopes' smoothing, voxels.
const SIGMA: f32 = 0.3;
/// How many links away the cortex around a vertex goes.
const RINGS: usize = 9;
/// The width of the cubes FreeSurfer looks for the nearest vertex in, mm.
const CUBE: f32 = 10.0;
/// The intensities a place in the cortex may have, and how much white matter there may be.
const DARK: f64 = 30.0;
const BRIGHT: f64 = 300.0;
const WHITE: f64 = 0.3;

fn is_white_matter(l: i32) -> bool {
    matches!(l, 2 | 41)
}

/// Brain stem, the cerebellum's cortex, the hippocampus.
fn is_structure(l: i32) -> bool {
    matches!(l, 8 | 16 | 17 | 47 | 53)
}

/// One volume, and the way to it.
struct Contrast {
    kind: usize,
    grid: Grid<f32>,
    way: Way,
}

pub(crate) struct Refine {
    volumes: Vec<Contrast>,
    /// Where white matter and where vessels are.
    white: Grid<u8>,
    vessels: Grid<u8>,
    labels: Grid<f32>,
    /// From the first volume's voxels to its own surface coordinates.
    back: [[f32; 4]; 3],
    /// How unlikely cortex may be at a place, and at one its end is looked for from.
    least: [f64; 2],
    power: f64,
    /// The number of the contrast `--mmvol` named beside this, which a line shows.
    second: i32,
    /// The surface as it is written with the targets for places, and where to.
    surface: Surface,
    out: Vec<u8>,
    /// A file could not be written.
    pub failed: bool,
}

/// What the volumes hold along one line.
struct Line {
    count: usize,
    slope: [f32; ROOM],
    like: [f32; ROOM],
    seen: Seen,
}

/// What a line leaves for the next one (FS-1878).
#[derive(Clone)]
struct Seen {
    vessel: [f32; ROOM + 1],
    white: [f32; ROOM + 1],
    label: [i32; ROOM + 1],
}

impl Seen {
    const NOTHING: Seen = Seen {
        vessel: [0.0; ROOM + 1],
        white: [0.0; ROOM + 1],
        label: [0; ROOM + 1],
    };
}

/// The cortex's mean and spread around a vertex, in each volume.
type Cortex = [[f32; 2]; 3];

impl Refine {
    /// `brain`: the intensity volume as `--outvol` writes it, for a T1 that was not given.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        p: &mut Process,
        given: &[Option<Mri>; 3],
        power: f64,
        second: Option<i32>,
        brain: &Mri,
        labels: Option<&Mri>,
        surface: &Surface,
        out: &[u8],
    ) -> Result<Refine, Stop> {
        let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
        let of_size = |m: &Mri| size(m) == size(brain);
        let wrong = if given.iter().all(Option::is_none) {
            Some("--mm-refine needs a volume")
        } else if labels.is_none() {
            Some("--mm-refine needs a segmentation (--seg)")
        } else if !(given.iter().flatten().all(of_size) && labels.is_some_and(of_size)) {
            Some("--mm-refine needs volumes of the input volume's size")
        } else {
            None
        };
        let (Some(labels), None) = (labels, wrong) else {
            p.note(&FS_1877, "refused");
            return Err(crash(p, wrong.unwrap_or_default()));
        };
        let labels = Grid::new(p, labels, |v| v)?;
        let mut volumes = Vec::new();
        for (kind, m) in given.iter().enumerate() {
            if let Some(m) = m {
                volumes.push(Contrast {
                    kind,
                    grid: Grid::new(p, m, |v| v)?,
                    way: Way::new(p, &surface.geometry, m)?,
                });
            }
        }
        // white matter and vessels: by a T2 (else a FLAIR) beside the T1, or by the segmentation alone
        let n = labels.voxels.len();
        let empty = |voxels| Grid {
            size: labels.size,
            voxels,
            outside: 0.0,
        };
        let (mut white, mut vessels) = (empty(vec![0u8; n]), empty(vec![0u8; n]));
        if let Some(second) = volumes.iter().find(|v| v.kind > 0) {
            let own = match volumes.iter().find(|v| v.kind == 0) {
                None => Some(Grid::new(p, brain, |v| v)?),
                Some(_) => None,
            };
            let first = own.as_ref().unwrap_or(&volumes[0].grid);
            let (share, dark) = if second.kind == 1 {
                (1.4f32, 80.0)
            } else {
                (1.0, 50.0)
            };
            for (i, (&a, &b)) in first.voxels.iter().zip(&second.grid.voxels).enumerate() {
                let bright = 1.3 * f64::from(a) > f64::from(b) && a + b >= 180.0;
                white.voxels[i] = u8::from(bright && a > 80.0 && b > 80.0);
                let vessel = (share * a > b && a + b < 180.0)
                    || (a < dark && b < dark)
                    || (a > 110.0 && b > 110.0);
                vessels.voxels[i] = u8::from(vessel);
            }
        } else {
            for (w, l) in white.voxels.iter_mut().zip(&labels.voxels) {
                *w = u8::from(is_white_matter(*l as i32));
            }
        }
        let first = given.iter().flatten().next().unwrap_or(brain);
        let back = p.vox2ras_tkreg(&first.geom)?;
        let ten = |p: &mut Process, g: f64| {
            1.0 / if p.mode().reproduce() {
                math::pow_glibc(10.0, g)
            } else {
                math::pow(10.0, g)
            }
        };
        Ok(Refine {
            volumes,
            white,
            vessels,
            labels,
            back: std::array::from_fn(|r| {
                std::array::from_fn(|c| back.at(r as i32 + 1, c as i32 + 1))
            }),
            // (the power's third in single precision: observed)
            least: [ten(p, power), ten(p, (power as f32 / 3.0).into())],
            power,
            second: second.unwrap_or(-1),
            // (the file holds none of the commands that made the surface: observed)
            surface: Surface {
                commands: Vec::new(),
                ..surface.clone()
            },
            out: [out, b".target"].concat(),
            failed: false,
        })
    }

    fn tell(&self, p: &mut Process) {
        let n = self.volumes.len();
        let has = |kind: usize| self.volumes.iter().any(|v| v.kind == kind);
        let which = if has(1) {
            1
        } else if has(2) {
            2
        } else {
            -1
        };
        let kinds: String = self
            .volumes
            .iter()
            .map(|v| format!("{}\n", v.kind))
            .collect();
        // (the number before a list, by which FreeSurfer's lists are as long as their size says: FS-1880)
        let room = (4 * self.surface.mesh.vertices() as u32 + 23) & !15 | 1;
        let each = format!(" hi \n ah {} 0\n", text("%g", f32::from_bits(room).into())).repeat(n);
        p.put_out(
            format!(
                "Computing pial target locations using multimodal ({})\nUseMMRefine, num vols{n}\n{which} 2 flair\n{kinds} getTarget \n number of steps {STEPS}\n step 0.4\n gradient sigma 0.3\n Min P Grey  {}\n min p {} {}\n ps size {ROOM} images size {n}\n holi \n{each}",
                self.second,
                text("%g", self.power),
                text("%g", self.least[0]),
                text("%g", self.least[1]),
            )
            .as_bytes(),
        );
    }

    /// The targets of one scale; the vertices that have none keep their places through it.
    #[allow(clippy::too_many_arguments)]
    pub fn find(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        white: &[Four],
        targets: &mut [Target],
    ) -> Result<(), Stop> {
        self.tell(p);
        let moving = self.moving(p, s, white);
        let exact = p.mode().reproduce();
        // (FreeSurfer reads the lines of the vertices that stay too, for the values they leave behind alone: observed on a whole surface)
        let read = if exact {
            (0..s.vertices() as u32).collect()
        } else {
            moving.clone()
        };
        let cortex = self.cortex(s, white, &read);
        let weights = Weights::new(p, SIGMA.into());
        for (v, t) in targets.iter_mut().enumerate() {
            let [x, y, z, _] = s.at[v];
            *t = Target {
                at: [x, y, z],
                ..Target::NONE
            };
            s.rip(v);
        }
        for &v in &moving {
            s.release(v as usize);
        }
        // the lines on threads, some thousand at a time; what is looked for along them in the vertices' order
        let mut left = Seen::NOTHING;
        let mut met = false;
        for (some, cortex) in read.chunks(8192).zip(cortex.chunks(8192)) {
            let mut lines: Vec<Option<Line>> = Vec::new();
            lines.resize_with(some.len(), || None);
            let (this, shape) = (&*self, &*s);
            each(s.threads, pieces(&mut lines, 64), |(first, lines)| {
                for (i, line) in lines.iter_mut().enumerate() {
                    let v = some[first + i] as usize;
                    *line = Some(this.line(shape, v, &cortex[first + i], &weights, exact));
                }
            });
            for (&v, line) in some.iter().zip(&lines) {
                let Some(line) = line else { continue };
                // (what lies past the places read: nothing, or for `reproduce` what the lines before it left there)
                if !exact {
                    left = Seen::NOTHING;
                }
                let n = line.count;
                left.vessel[..n].copy_from_slice(&line.seen.vessel[..n]);
                left.white[..n].copy_from_slice(&line.seen.white[..n]);
                left.label[..n].copy_from_slice(&line.seen.label[..n]);
                let v = v as usize;
                if s.is_ripped(v) {
                    continue;
                }
                let (place, further) = self.search(line, &left);
                met |= further;
                if let Some(i) = place {
                    let q = self.place(&s.at[v], &s.normal[v], i as i32);
                    targets[v].at = self
                        .back
                        .map(|m| ((m[0] * q[0] + m[1] * q[1]) + m[2] * q[2]) + m[3]);
                }
            }
        }
        if met {
            let how = if exact {
                "what the vertices before left there"
            } else {
                "nothing there"
            };
            p.note(&FS_1878, how);
        }
        self.surface.position = Columns::from_triples(targets.iter().map(|t| t.at));
        if write::mris_write(p, &self.surface, &self.out)? != 0 {
            let how = if exact { "status 0" } else { "status 1" };
            p.note(&FS_1558, how);
            self.failed = true;
        }
        Ok(())
    }

    /// The vertices that move, by number: those away from the white surface with no other fold just ahead.
    fn moving(&self, p: &mut Process, s: &Shape, white: &[Four]) -> Vec<u32> {
        let near = Nearest::new(&s.at, |v| !s.is_ripped(v));
        let mut free: Vec<bool> = (0..s.vertices()).map(|v| !s.is_ripped(v)).collect();
        let mut moving = Vec::new();
        let mut held = false;
        for v in 0..s.vertices() {
            // (at its turn it counts as still, whatever it was)
            let was = std::mem::take(&mut free[v]);
            let (at, q, n) = (&s.at[v], &white[v], &s.normal[v]);
            let d = [at[0] - q[0], at[1] - q[1], at[2] - q[2]];
            if (d[0] * d[0] + d[1] * d[1]) + d[2] * d[2] <= 1.0 {
                continue;
            }
            let n = [n[0], n[1], n[2]].map(f64::from);
            let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let around = s.rings.within(v, 1);
            let another = |k: i32| {
                let far = f64::from(k) / 2.0;
                let q = std::array::from_fn(|c| (f64::from(at[c]) + far * n[c] / long) as f32);
                near.find(&s.at, q, CUBE, |w| free[w as usize])
                    .is_some_and(|(w, _)| w > 0 && !around.contains(&w))
            };
            if (1..=4).all(another) {
                held = true;
                continue;
            }
            // (only a vertex that could move before the scale is one others can stand before)
            free[v] = was;
            moving.push(v as u32);
        }
        if held {
            p.note(
                &FS_1879,
                "of two folds that touch the one with the later vertices moves",
            );
        }
        moving
    }

    /// The mean and the spread of the cortex's intensities up to nine links around each of some vertices.
    fn cortex(&self, s: &Shape, white: &[Four], of: &[u32]) -> Vec<Cortex> {
        // three places on the way to the white surface, those in the cortex
        let mut own = vec![[([0f64; 3], 0u8); 3]; s.vertices()];
        each(s.threads, pieces(&mut own, 1024), |(first, own)| {
            for (i, own) in own.iter_mut().enumerate() {
                let v = first + i;
                let (at, q) = (&s.at[v], &white[v]);
                let d: [f32; 3] = std::array::from_fn(|k| at[k] - q[k]);
                for (volume, (values, count)) in self.volumes.iter().zip(own) {
                    for part in [2.0f32, 4.0, 6.0] {
                        let x: [f32; 3] = std::array::from_fn(|k| at[k] - d[k] / part);
                        let q = volume.way.single(x).map(f64::from);
                        if self.white.at(q) >= WHITE {
                            continue;
                        }
                        let v = volume.grid.at(q);
                        if v > DARK && v < BRIGHT {
                            values[usize::from(*count)] = v;
                            *count += 1;
                        }
                    }
                }
            }
        });
        let mut found = vec![[[0f32; 2]; 3]; of.len()];
        each(s.threads, pieces(&mut found, 512), |(first, found)| {
            let mut met = vec![u32::MAX; s.vertices()];
            let mut near: Vec<u32> = Vec::new();
            for (i, found) in found.iter_mut().enumerate() {
                let v = of[first + i];
                near.clear();
                near.push(v);
                met[v as usize] = i as u32;
                let mut ring = 0;
                for _ in 0..RINGS {
                    let last = near.len();
                    for k in ring..last {
                        for &w in s.rings.within(near[k] as usize, 1) {
                            if met[w as usize] != i as u32 {
                                met[w as usize] = i as u32;
                                near.push(w);
                            }
                        }
                    }
                    ring = last;
                }
                for k in 0..self.volumes.len() {
                    let values = || {
                        near.iter().flat_map(|&w| {
                            let (values, count) = &own[w as usize][k];
                            &values[..usize::from(*count)]
                        })
                    };
                    let (mut sum, mut count) = (0f64, 0f64);
                    for v in values() {
                        sum += v;
                        count += 1.0;
                    }
                    let mean = sum / count;
                    let mut squares = 0f64;
                    for &v in values() {
                        let d = f64::from(v as f32) - mean;
                        squares += d * d;
                    }
                    found[k] = [mean as f32, (squares / count).sqrt() as f32];
                }
            }
        });
        found
    }

    /// The way of a vertex's line in the first volume: where it goes through the vertex, and its direction.
    #[inline(always)]
    fn ray(&self, at: &Four, normal: &Four) -> ([f64; 3], [f64; 3]) {
        let way = &self.volumes[0].way;
        let c = way.single([at[0], at[1], at[2]]).map(f64::from);
        let q = std::array::from_fn(|k| at[k] + normal[k]);
        let next = way.single(q).map(f64::from);
        let d: [f64; 3] = std::array::from_fn(|k| next[k] - c[k]);
        let long = f64::from((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() as f32);
        (c, d.map(|d| d / long))
    }

    /// Place `i` of a vertex's line, in voxels.
    #[inline(always)]
    fn place(&self, at: &Four, normal: &Four, i: i32) -> [f32; 3] {
        let (c, u) = self.ray(at, normal);
        on(&c, &u, i)
    }

    /// The volumes along one vertex's line.
    fn line(&self, s: &Shape, v: usize, cortex: &Cortex, w: &Weights, exact: bool) -> Line {
        let (c, u) = self.ray(&s.at[v], &s.normal[v]);
        let mut line = Line {
            count: 0,
            slope: [0.0; ROOM],
            like: [0.0; ROOM],
            seen: Seen::NOTHING,
        };
        let (mut likely, mut empty) = (false, 0);
        while line.count < LEAST
            || (line.count < ROOM && f64::from(line.like[line.count - 1]) > self.least[0])
        {
            let i = line.count;
            let x = on(&c, &u, i as i32).map(f64::from);
            let white = self.white.at(x);
            line.seen.vessel[i] = self.vessels.at(x) as f32;
            line.seen.white[i] = white as f32;
            line.seen.label[i] = self.labels.nearest(x) as i32;
            let (mut slope, mut like) = (0f32, 0f32);
            for (volume, [mean, spread]) in self.volumes.iter().zip(cortex) {
                let d = volume.grid.slope(x, u, w).abs();
                slope = (f64::from(slope) + d / self.volumes.len() as f64) as f32;
                let off = volume.grid.at(x) - f64::from(*mean);
                let power = -(off * off) / f64::from(2.0 * spread);
                let e = if exact {
                    math::exp_glibc(power)
                } else {
                    math::exp(power)
                };
                like = (f64::from(like) + (1.0 - white) * f64::from(e as f32)) as f32;
            }
            (line.slope[i], line.like[i]) = (slope, like);
            line.count += 1;
            likely |= like > 0.5;
            if likely && like == 0.0 {
                empty += 1;
                if empty == 2 {
                    break;
                }
            } else {
                empty = 0;
            }
        }
        line
    }

    /// The place of a line the vertex is drawn to, none where it stays; and whether something past the places read was asked for.
    fn search(&self, line: &Line, seen: &Seen) -> (Option<usize>, bool) {
        let [least, sure] = self.least;
        let like = |i: usize| f64::from(line.like[i]);
        let (mut best, mut to) = (0f32, None);
        let (mut last, mut empty) = (0, 0);
        let mut further = false;
        let mut i = 1;
        while i <= STEPS as usize || (i < ROOM - 1 && like(i - 1) > least) {
            further |= i + 1 >= line.count;
            let (l, next) = (seen.label[i], seen.label[i + 1]);
            let ends = !is_white_matter(l)
                && f64::from(seen.white[i]) < 0.1
                && f64::from(seen.vessel[i + 1]) > 0.1
                && f64::from(seen.white[i + 1]) < 0.01;
            let met = is_structure(l) || ends;
            let far = next > 1000 && last > 1000 && (next - last).abs() > 900;
            let crossed = !met && (far || matches!((next, last), (3, 42) | (42, 3)));
            if l == 0 {
                empty += 1;
            }
            let slope = line.slope[i];
            let steep = slope > best && like(i) > least;
            let beyond =
                crossed && (1.5 * f64::from(slope) > f64::from(best) || (empty < 3 && best < 5.0));
            if steep || met || beyond {
                let mut j = i;
                let mut falls;
                loop {
                    falls = like(j - 1) >= like(j) && f64::from(seen.vessel[j]) < 0.1;
                    j -= 1;
                    if !(j > 0 && falls && like(j - 1) < sure) {
                        break;
                    }
                }
                let ahead = if j > 0 { like(j - 1) } else { 0.0 };
                let taken = ahead > sure || falls || (met && like(i - 1) > 0.0001);
                if taken && !is_white_matter(l) {
                    (best, to) = (slope, Some(i));
                }
            }
            if met || crossed {
                break;
            }
            if l != 0 {
                (last, empty) = (l, 0);
            }
            i += 1;
        }
        (to, further)
    }
}

/// Place `i` of the line through `c` along `u`.
#[inline(always)]
fn on(c: &[f64; 3], u: &[f64; 3], i: i32) -> [f32; 3] {
    std::array::from_fn(|k| (c[k] + u[k] * f64::from(i - STEPS) * f64::from(STEP)) as f32)
}
