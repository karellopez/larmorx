// SPDX-License-Identifier: Apache-2.0
//! The rules about single structures: cortex against white matter, the hippocampus, the amygdala
//! (`specs/mri_ca_label.md` §4.7 to §4.9).

use rayon::prelude::*;

use super::field::Field;
use crate::renorm::NONE;

/// A side of the brain: its labels.
#[derive(Clone, Copy)]
struct Side {
    white: u16,
    cortex: u16,
    hippocampus: u16,
    amygdala: u16,
    ventricles: [u16; 2],
    /// The step along x towards the middle.
    medial: isize,
    /// How far below the hippocampus white matter is looked for.
    white_below: usize,
}

const LEFT: Side = Side {
    white: 2,
    cortex: 3,
    hippocampus: 17,
    amygdala: 18,
    ventricles: [4, 5],
    medial: -1,
    white_below: 2,
};
const RIGHT: Side = Side {
    white: 41,
    cortex: 42,
    hippocampus: 53,
    amygdala: 54,
    ventricles: [43, 44],
    medial: 1,
    white_below: 3,
};
const SIDES: [Side; 2] = [LEFT, RIGHT];

fn side_of(l: u16, of: impl Fn(&Side) -> u16) -> Option<Side> {
    SIDES.into_iter().find(|s| of(s) == l)
}

/// The prior with which a label is not given up to its neighbour tissue (compared in double: a prior
/// stored as 0.9 in single precision lies below it).
const SURE: f64 = 0.9;

/// Cortex and white matter by the nearer class mean (§4.7). Returns how many voxels became grey and
/// how many white.
pub fn grey_and_white(f: &Field<'_>, labels: &mut [u16]) -> [u64; 2] {
    // no voxel looks at another: one pass settles all, a second would change none
    labels
        .par_chunks_mut(4096)
        .enumerate()
        .map(|(k, labels)| {
            let mut n = [0u64; 2];
            for (i, label) in labels.iter_mut().enumerate() {
                let Some(s) = SIDES
                    .into_iter()
                    .find(|s| *label == s.white || *label == s.cortex)
                else {
                    continue;
                };
                let o = 4096 * k + i;
                let p = f.point[o];
                if p == NONE {
                    continue;
                }
                let node = f.table.node[p as usize] as usize;
                let (Some(white), Some(grey)) = (
                    f.atlas.class_of(node, s.white),
                    f.atlas.class_of(node, s.cortex),
                ) else {
                    continue;
                };
                let (pw, pg) = (
                    f.atlas.prior_of(p as usize, s.white),
                    f.atlas.prior_of(p as usize, s.cortex),
                );
                if pw <= 0.0 || pg <= 0.0 {
                    continue;
                }
                let v = f64::from(f.image[o]);
                let far = |c: usize| (v - f.forms[c].mean).abs();
                if far(white) <= far(grey) {
                    if f64::from(pg) < SURE && *label != s.white {
                        *label = s.white;
                        n[1] += 1;
                    }
                } else if f64::from(pw) < SURE && *label != s.cortex {
                    *label = s.cortex;
                    n[0] += 1;
                }
            }
            n
        })
        .reduce(|| [0; 2], |a, b| [a[0] + b[0], a[1] + b[1]])
}

/// A part of the volume as the rules below read it: the box of the structures they are about, with
/// room for every distance they look (or up to the volume's end).
struct Look<'a, 'b> {
    f: &'a Field<'b>,
    low: [usize; 3],
    dims: [usize; 3],
}

/// The farthest a rule looks from a voxel, and one more for what it changes beside it.
const ROOM: usize = 12;

impl<'a, 'b> Look<'a, 'b> {
    /// The box around the voxels with one of the labels `of`; `None` without such a voxel.
    fn around(f: &'a Field<'b>, labels: &[u16], of: &[u16]) -> Option<Look<'a, 'b>> {
        let [w, h, d] = f.dims;
        let boxes: Vec<[[usize; 2]; 3]> = labels
            .par_chunks(w * h)
            .enumerate()
            .filter_map(|(z, s)| {
                let mut r: Option<[[usize; 2]; 3]> = None;
                for (y, row) in s.chunks_exact(w).enumerate() {
                    for (x, l) in row.iter().enumerate() {
                        if of.contains(l) {
                            let r = r.get_or_insert([[x, x], [y, y], [z, z]]);
                            r[0] = [r[0][0].min(x), r[0][1].max(x)];
                            r[1][1] = y;
                        }
                    }
                }
                r
            })
            .collect();
        let all = boxes
            .into_iter()
            .reduce(|a, b| [0, 1, 2].map(|k| [a[k][0].min(b[k][0]), a[k][1].max(b[k][1])]))?;
        let low = all.map(|r| r[0].saturating_sub(ROOM));
        let end = [w, h, d];
        Some(Look {
            f,
            low,
            dims: [0, 1, 2].map(|a| (all[a][1] + ROOM).min(end[a] - 1) - low[a] + 1),
        })
    }

    /// The box's rows: where each begins in the volume.
    fn rows(&self) -> impl Iterator<Item = usize> + use<'_> {
        let [w, h, _] = self.f.dims;
        let [x, y, z] = self.low;
        (0..self.dims[2])
            .flat_map(move |dz| (0..self.dims[1]).map(move |dy| x + w * (y + dy + h * (z + dz))))
    }

    fn cut(&self, labels: &[u16]) -> Vec<u16> {
        self.rows()
            .flat_map(|o| &labels[o..o + self.dims[0]])
            .copied()
            .collect()
    }

    fn put(&self, part: &[u16], labels: &mut [u16]) {
        for (o, row) in self.rows().zip(part.chunks_exact(self.dims[0])) {
            labels[o..o + self.dims[0]].copy_from_slice(row);
        }
    }

    /// The box's voxel `o` in the volume.
    fn of_volume(&self, o: usize) -> usize {
        let [w, h, _] = self.f.dims;
        let [bw, bh, _] = self.dims;
        let at = [o % bw, (o / bw) % bh, o / (bw * bh)];
        let [x, y, z] = [0, 1, 2].map(|a| self.low[a] + at[a]);
        x + w * (y + h * z)
    }

    /// Whether the voxel's prior point lists `l`.
    fn can_be(&self, o: usize, l: u16) -> bool {
        match self.f.point[self.of_volume(o)] {
            NONE => false,
            p => self.f.listed(p).any(|e| self.f.atlas.prior_label[e] == l),
        }
    }

    /// The voxel `by` steps away along axis `a`, held inside the volume.
    fn off(&self, o: usize, a: usize, by: isize) -> usize {
        let [w, h, d] = self.dims;
        let (n, stride) = [(w, 1), (h, w), (d, w * h)][a];
        let at = (o / stride) % n;
        let to = (at as isize + by).clamp(0, n as isize - 1) as usize;
        o - at * stride + to * stride
    }

    /// The steps to the first voxel with one of `of` along an axis, `most + 1` without one.
    fn steps(
        &self,
        labels: &[u16],
        o: usize,
        a: usize,
        way: isize,
        most: usize,
        of: &[u16],
    ) -> usize {
        (1..=most)
            .find(|&k| of.contains(&labels[self.off(o, a, way * k as isize)]))
            .unwrap_or(most + 1)
    }

    /// Going up from the voxel, among 10: a run of 3 of `first`, after it a run of 2 of `then`.
    fn runs_above(&self, labels: &[u16], o: usize, first: u16, then: u16) -> bool {
        let (mut run, mut found) = (0, false);
        for k in 1..=10 {
            let l = labels[self.off(o, 1, -k)];
            run = if l == if found { then } else { first } {
                run + 1
            } else {
                0
            };
            if found && run >= 2 {
                return true;
            }
            if !found && run >= 3 {
                (found, run) = (true, 0);
            }
        }
        false
    }
}

/// The hippocampus's rules (§4.8). Returns how many voxels changed.
pub fn hippocampus(f: &Field<'_>, volume: &mut [u16]) -> u64 {
    let Some(look) = Look::around(f, volume, &[4, 5, 17, 43, 44, 53]) else {
        return 0;
    };
    let mut cut = look.cut(volume);
    let n = hippocampus_in(&look, &mut cut);
    look.put(&cut, volume);
    n
}

fn hippocampus_in(look: &Look<'_, '_>, labels: &mut [u16]) -> u64 {
    let f = look.f;
    let hippo = |l: u16| side_of(l, |s| s.hippocampus);
    let ventricle = |l: u16| SIDES.into_iter().find(|s| s.ventricles.contains(&l));
    let mut n = 0u64;
    // the voxels with some labels, in the scan's order
    let list = |labels: &[u16], keep: &(dyn Fn(u16) -> bool + Sync)| -> Vec<usize> {
        (0..)
            .zip(labels)
            .filter(|&(_, &l)| keep(l))
            .map(|(o, _)| o)
            .collect()
    };
    let known = |o: usize| {
        let p = f.point[look.of_volume(o)];
        p != NONE && {
            let node = f.table.node[p as usize] as usize;
            SIDES
                .iter()
                .any(|s| f.atlas.class_of(node, s.hippocampus).is_some())
        }
    };

    // 1. beside the ventricles; white matter in the hippocampus
    let before = labels.to_vec();
    for o in list(&before, &|l| hippo(l).is_some() || ventricle(l).is_some()) {
        if !known(o) {
            continue;
        }
        let l = before[o];
        if let Some(s) = ventricle(l) {
            let m = look.off(o, 0, s.medial);
            if before[m] == s.cortex && look.can_be(m, s.hippocampus) {
                labels[m] = s.hippocampus;
                n += 1;
            }
        } else if let Some(s) = hippo(l) {
            // (here a class without training is none: the nearest trained one stands for it)
            let v = look.of_volume(o);
            let node = f.table.node[f.point[v] as usize] as usize;
            let density = |l: u16| {
                f.atlas
                    .class_of(node, l)
                    .filter(|&c| f.atlas.class_ntrain[c] >= 1)
                    .or_else(|| {
                        let [_, ny, nz] = f.atlas.node_dims;
                        let at = [node / (ny * nz), (node / nz) % ny, node % nz];
                        crate::model::nearest_class(f.atlas, at, l)
                    })
                    .map_or(0.0, |c| {
                        larmorx_core::math::exp(f.forms[c].log_density(f64::from(f.image[v])))
                    })
            };
            let near = |a: usize, way: isize| look.steps(&before, o, a, way, 2, &[s.white]) <= 2;
            let above = before[look.off(o, 1, -1)] == s.white;
            let beside = [-1, 1]
                .into_iter()
                .any(|by| before[look.off(o, 0, by)] == s.white);
            if look.can_be(o, s.white)
                && ((near(2, -1) && near(2, 1)) || (near(0, -1) && near(0, 1)) || (above && beside))
                && 2.0 * density(s.white) >= density(l)
            {
                labels[o] = s.white;
                n += 1;
            }
        }
    }

    // 2. cortex under white matter
    for _ in 0..2 {
        for o in list(labels, &|l| hippo(l).is_some()) {
            let Some(s) = hippo(labels[o]) else { continue };
            if !look.can_be(o, s.cortex) {
                continue;
            }
            let up = |of: &[u16]| look.steps(labels, o, 1, -1, 3, of);
            let down = |most: usize, of: &[u16]| look.steps(labels, o, 1, 1, most, of);
            let cortex = down(3, &[s.cortex]);
            if up(&[s.white]) < up(&[s.hippocampus])
                && cortex < down(s.white_below, &[s.white])
                && cortex <= down(3, &s.ventricles)
            {
                labels[o] = s.cortex;
                n += 1;
            }
        }
    }

    // 3. cortex between hippocampus and white matter
    let cortex_near = |labels: &[u16], up: usize| -> Vec<usize> {
        // the cortex below a hippocampal voxel, in the scan's order
        let mut out: Vec<usize> = list(labels, &|l| hippo(l).is_some())
            .into_iter()
            .flat_map(|o| (1..=up as isize).map(move |k| (o, k)))
            .map(|(o, k)| look.off(o, 1, k))
            .filter(|&q| side_of(labels[q], |s| s.cortex).is_some())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    };
    for _ in 0..3 {
        let before = labels.to_vec();
        for o in cortex_near(&before, 2) {
            let Some(s) = side_of(before[o], |s| s.cortex) else {
                continue;
            };
            if look.can_be(o, s.hippocampus)
                && look.steps(&before, o, 1, -1, 2, &[s.hippocampus]) <= 2
                && look.steps(&before, o, 1, 1, 3, &[s.white]) <= 3
            {
                labels[o] = s.hippocampus;
                n += 1;
            }
        }
    }

    // 4. over unknown voxels
    let start = labels.to_vec();
    let either = |o: usize| SIDES.iter().any(|s| look.can_be(o, s.cortex));
    for o in list(labels, &|l| hippo(l).is_some()) {
        let Some(s) = hippo(labels[o]) else { continue };
        let mut run = 0;
        for k in 1..=8 {
            match labels[look.off(o, 1, k)] {
                0 => run += 1,
                l if hippo(l).is_some() => run = 0,
                _ => break,
            }
            if run == 5 {
                break;
            }
        }
        if run == 5 && either(o) {
            labels[o] = s.cortex;
            n += 1;
        }
    }

    // 5. under white matter with hippocampus above it
    for o in list(labels, &|l| hippo(l).is_some()) {
        let Some(s) = hippo(labels[o]) else { continue };
        if look.runs_above(labels, o, s.white, s.hippocampus) && either(o) {
            labels[o] = s.cortex;
            n += 1;
        }
    }

    // 6. cortex inside the hippocampus
    let mut before = start;
    loop {
        let mut near: Vec<usize> = Vec::new();
        for o in list(&before, &|l| hippo(l).is_some()) {
            near.extend(
                super::gibbs::around(look.dims, o)
                    .filter(|&q| side_of(before[q], |s| s.cortex).is_some()),
            );
        }
        near.sort_unstable();
        near.dedup();
        let mut changed = 0;
        for o in near {
            let Some(s) = side_of(before[o], |s| s.cortex) else {
                continue;
            };
            if look.can_be(o, s.hippocampus)
                && super::gibbs::around(look.dims, o)
                    .filter(|&q| before[q] == s.hippocampus)
                    .count()
                    >= 20
            {
                labels[o] = s.hippocampus;
                changed += 1;
            }
        }
        n += changed;
        if changed == 0 {
            break;
        }
        before = labels.to_vec();
    }

    // 7. cortex beside a run of the left hippocampus
    loop {
        let mut changed = 0;
        for o in list(labels, &|l| l == LEFT.cortex) {
            if labels[o] == LEFT.cortex
                && (1..=8).all(|k| labels[look.off(o, 0, -k)] == LEFT.hippocampus)
                && look.can_be(o, LEFT.hippocampus)
            {
                labels[o] = LEFT.hippocampus;
                changed += 1;
            }
        }
        n += changed;
        if changed == 0 {
            break;
        }
    }
    n
}

/// The amygdala's rule (§4.9). Returns how many voxels changed.
pub fn amygdala(f: &Field<'_>, volume: &mut [u16]) -> u64 {
    let Some(look) = Look::around(f, volume, &[18, 54]) else {
        return 0;
    };
    let mut labels = look.cut(volume);
    let mut n = 0;
    for o in 0..labels.len() {
        let Some(s) = side_of(labels[o], |s| s.amygdala) else {
            continue;
        };
        if look.runs_above(&labels, o, s.white, s.amygdala) && look.can_be(o, s.cortex) {
            labels[o] = s.cortex;
            n += 1;
        }
    }
    look.put(&labels, volume);
    n
}
