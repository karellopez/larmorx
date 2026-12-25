// SPDX-License-Identifier: Apache-2.0
//! `mris_smooth -g` (`specs/mris_smooth.md` §5): the vertices where the surface bends most drawn towards their neighbours, again and again,
//! with ever shorter averages of the pull.

use larmorx_core::defects::{FS_1136, FS_1137};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns};
use larmorx_fs_surf::threads::filled;
use larmorx_fs_surf::{Surface, values, write};

use crate::mris_curvature::fit::{Curvatures, curvatures};
use crate::mris_curvature::lists::Lists;

/// What the option and those beside it say.
#[derive(Clone, Copy, Debug)]
pub(super) struct Path {
    /// The averages of the pull to begin with.
    pub averages: i32,
    pub momentum: f32,
    /// The times over the whole at one count of averages.
    pub times: i32,
}

/// The passes with two averages after which it starts again, and the one that ends it all.
const ROUNDS: i32 = 6;
/// The steps each time over the whole.
const STEPS: usize = 11;
const DT: f64 = 0.5;
/// The longest step of a vertex, mm.
const LONGEST: f64 = 1.0;
const BINS: usize = 1000;

/// A vertex bends most (1), stands beside one that does (2), or neither (0).
struct Marks<'a> {
    s: &'a Shape,
    of: Vec<u8>,
}

impl Marks<'_> {
    fn near(&self, v: usize) -> &[u32] {
        self.s.rings.within(v, self.s.rings.used(v))
    }

    /// The neighbours of those that bend most.
    fn spread(&mut self) {
        for v in 0..self.of.len() {
            if self.of[v] == 1 && !self.s.is_ripped(v) {
                for &w in self.s.rings.within(v, self.s.rings.used(v)) {
                    let to = &mut self.of[w as usize];
                    *to = if *to == 0 { 2 } else { *to };
                }
            }
        }
    }

    /// The twenty or so whose Gaussian curvature is the largest, by a histogram of them all.
    fn largest(&mut self, p: &mut Process, gauss: &[f32]) {
        let n = self.of.len();
        let there = |v: &usize| !self.s.is_ripped(*v);
        let share = f64::from((n as i32 - 20) as f32 / n as f32);
        let far = self.s.distance.values().unwrap_or_default();
        let mean = |v: usize| {
            let own = self.s.rings.places(v, self.s.rings.used(v));
            let count = own.len() as f32;
            own.fold(0f32, |sum, i| sum + far[i]) / count
        };
        let apart: Vec<f32> = (0..n)
            .map(|v| if there(&v) { mean(v) } else { 0.0 })
            .collect();
        let count = (0..n).filter(there).count() as f64;
        let usual = (0..n)
            .filter(there)
            .map(|v| f64::from(apart[v]))
            .sum::<f64>()
            / count;
        // (vertices on top of each other do not count)
        let counts = |v: &usize| there(v) && f64::from(apart[*v]) >= 0.01 * usual;
        let size = |v: usize| f64::from(gauss[v].abs());
        let (mut low, mut high) = (1e8f64, -1e8f64);
        for v in (0..n).filter(counts) {
            low = if size(v) < low { size(v) } else { low };
            high = if size(v) > high { size(v) } else { high };
        }
        high = if high < 1000.0 { high } else { 1000.0 };
        let left = (0..n).filter(there).filter(|v| !counts(v)).count();
        let width = ((high - low) / (BINS - 1) as f64) as f32;
        let bin = |v: usize| (size(v) - low) as f32 / width;
        let mut bins = [0u32; BINS];
        for v in (0..n).filter(counts) {
            // (cut towards 0; what has no place counts to the last)
            let b = bin(v);
            let inside = b > -1.0 && b < BINS as f32;
            bins[if inside { b as usize } else { BINS - 1 }] += 1;
        }
        let whole = (n - left) as f64;
        let mut sum = 0.0;
        let first = bins[..BINS - 1].iter().position(|&c| {
            sum += f64::from(c);
            sum / whole >= share
        });
        let Some(first) = first else { return };
        let least = first as f32 + 1.0;
        let mut lost = false;
        for v in (0..n).filter(there) {
            let b = bin(v);
            // (too large for a whole number of FreeSurfer's: it is none of the largest there)
            let beyond = b >= 2_147_483_648.0 || b.is_nan();
            lost |= beyond;
            if b.trunc() >= least && !(beyond && p.mode().reproduce()) {
                self.of[v] = 1;
            }
        }
        if lost {
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "such a vertex left"
            } else {
                "such a vertex marked"
            };
            p.note(&FS_1136, how);
        }
        self.spread();
    }

    /// Those that bend little are none of them, whatever stands beside them; those that bend a lot are.
    fn sort(&mut self, c: &Curvatures) {
        const LITTLE: f64 = 10.0;
        const LOT: f64 = 50.0;
        for v in 0..self.of.len() {
            if self.s.is_ripped(v) || self.of[v] == 2 {
                continue;
            }
            let k = f64::from((c.first[v] * c.second[v]).abs());
            if k < LITTLE {
                self.of[v] = 0;
                for i in 0..self.near(v).len() {
                    let w = self.near(v)[i] as usize;
                    self.of[w] = if self.of[w] == 2 { 0 } else { self.of[w] };
                }
            } else if k > LOT {
                self.of[v] = 1;
            }
        }
        self.spread();
    }
}

/// The normals averaged with the neighbours', `n` times (`specs/freesurfer-surfio.md` §102.1).
fn soften(s: &mut Shape, n: i32) {
    for _ in 0..n {
        let was = std::mem::take(&mut s.normal);
        s.normal = filled(s.threads, was.len(), |v| {
            if s.is_ripped(v) {
                return was[v];
            }
            let (mut sum, mut count) = (was[v], 1f32);
            for &w in s.rings.within(v, 1) {
                if !s.is_ripped(w as usize) {
                    let q = &was[w as usize];
                    sum = [sum[0] + q[0], sum[1] + q[1], sum[2] + q[2], sum[3]];
                    count += 1.0;
                }
            }
            let [x, y, z] = [sum[0] / count, sum[1] / count, sum[2] / count];
            let long = ((x * x + y * y) + z * z).sqrt();
            let long = if long < f32::EPSILON { 1.0 } else { long };
            [x / long, y / long, z / long, sum[3]]
        });
    }
}

/// Where and how often the surface is written on the way.
pub(super) struct Snapshots<'a> {
    pub every: i32,
    pub surface: &'a mut Surface,
    pub output: &'a [u8],
}

impl Snapshots<'_> {
    /// The surface, its Gaussian curvature and the marks at iteration `i`.
    fn write(
        &mut self,
        p: &mut Process,
        s: &Shape,
        gauss: &[f32],
        marks: &[u8],
        i: i32,
    ) -> Result<(), Stop> {
        let name = |what: &str| [self.output, format!("{what}{i:04}").as_bytes()].concat();
        let [file, bends, marked] = ["", "_K", "_marked"].map(name);
        let tell = |p: &mut Process, what: &str, file: &[u8]| {
            p.put_out(&[b"writing ", what.as_bytes(), b" to ", file, b"...\n"].concat());
        };
        tell(p, "snapshot", &file);
        self.surface.position = columns(&s.at);
        write::mris_write(p, self.surface, &file)?;
        tell(p, "curvature", &bends);
        values::write_values(p, self.surface, gauss, &bends)?;
        tell(p, "marks", &marked);
        let marks: Vec<f32> = marks.iter().map(|&m| f32::from(m)).collect();
        values::write_values(p, self.surface, &marks, &marked)?;
        Ok(())
    }
}

/// The path whole; where it would never end in FreeSurfer, an error with `reproduce`.
pub(super) fn smooth(
    p: &mut Process,
    s: &mut Shape,
    path: Path,
    mut snapshots: Snapshots,
    threads: usize,
) -> Result<(), Stop> {
    let mut last = path.averages;
    while last > 2 {
        last /= 2;
    }
    if last != 2 {
        if p.mode().reproduce() {
            p.note(&FS_1137, "refused");
            let t = format!(
                "mris_smooth: -g with {} smoothing steps: FreeSurfer's passes never end (they halve the steps to {last} without reaching 2)",
                path.averages
            );
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        p.note(&FS_1137, "fewer than two averages taken for the last ones");
    }
    let lists = Lists::of_rings(s, s.rings.used(0));
    let bends = |p: &mut Process, s: &Shape| curvatures(p, s, &lists, -1.0, threads);
    let mut made = vec![[0f32; 4]; s.vertices()];
    let mut averages = path.averages;
    let mut round = 0;
    let mut now = Curvatures::default();
    let mut i = 0;
    loop {
        for _ in 0..path.times {
            s.measure(p)?;
            // a smoother surface's curvatures come first
            let at = s.at.clone();
            for _ in 0..5 {
                s.average_positions(2);
                s.measure(p)?;
            }
            now = bends(p, s)?;
            s.place(at);
            s.measure(p)?;
            soften(s, averages);
            let mut marks = Marks {
                of: vec![0; s.vertices()],
                s,
            };
            marks.sort(&now);
            now = bends(p, s)?;
            marks.largest(p, &now.gauss);
            marks.sort(&now);
            let marks = marks.of;
            if snapshots.every > 0 && i % snapshots.every == 0 {
                snapshots.write(p, s, &now.gauss, &marks, i)?;
            }
            i += 1;
            for _ in 0..STEPS {
                let mut pull: Vec<Four> = filled(threads, marks.len(), |v| {
                    if marks[v] == 0 || s.is_ripped(v) {
                        return [0.0; 4];
                    }
                    let (at, mut sum, mut n) = (&s.at[v], [0f32; 3], 0f32);
                    for &w in s.rings.within(v, 1) {
                        if !s.is_ripped(w as usize) {
                            let q = &s.at[w as usize];
                            sum = std::array::from_fn(|k| sum[k] + (q[k] - at[k]));
                            n += 1.0;
                        }
                    }
                    let n = if n > 0.0 { n } else { 1.0 };
                    [sum[0] / n, sum[1] / n, sum[2] / n, 0.0]
                });
                s.average_steps(&mut pull, averages);
                let by = DT * f64::from(averages + 1).sqrt();
                made = filled(threads, marks.len(), |v| {
                    if s.is_ripped(v) {
                        return made[v];
                    }
                    let o: [f32; 3] = std::array::from_fn(|k| {
                        let before = path.momentum * made[v][k];
                        (by * f64::from(pull[v][k]) + f64::from(before)) as f32
                    });
                    let long = f64::from(((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt());
                    let cut = 1.0 / long;
                    let o = if long > LONGEST {
                        o.map(|c| (f64::from(c) * cut) as f32)
                    } else {
                        o
                    };
                    [o[0], o[1], o[2], 0.0]
                });
                let at = filled(threads, marks.len(), |v| {
                    let (q, o) = (&s.at[v], &made[v]);
                    if s.is_ripped(v) {
                        *q
                    } else {
                        [q[0] + o[0], q[1] + o[1], q[2] + o[2], q[3]]
                    }
                });
                s.place(at);
                s.measure(p)?;
                soften(s, averages);
            }
        }
        if averages <= 2 {
            round += 1;
            if round == ROUNDS {
                return Ok(());
            }
            let sharp = now.first.iter().zip(&now.second);
            let n = sharp
                .filter(|(a, b)| a.abs() > 2.0 && b.abs() > 2.0)
                .count();
            const RULE: &str = "------------------------------------------------------\n";
            p.put_out(
                format!("{RULE}{RULE}------------------ pass {round} (num={n}) ------------------\n{RULE}{RULE}").as_bytes(),
            );
            averages = path.averages;
        } else {
            averages /= 2;
            p.put_out(
                format!("----------------- setting avgs to {averages} -----------------\n")
                    .as_bytes(),
            );
        }
    }
}
