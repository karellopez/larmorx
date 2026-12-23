// SPDX-License-Identifier: Apache-2.0
//! The edits by the labels (`specs/mri_edit_wm_with_aseg.md` §3.2, §3.3).
//!
//! FreeSurfer asks its questions at every voxel in each of ten passes. Here what depends on the
//! labels alone (they do not change) is worked out for 64 voxels at a time, and only the few voxels
//! where a pass may act are looked at one by one, in FreeSurfer's order, with the white matter as
//! the edits before have left it.

use std::ops::Range;

use larmorx_core::defects::FS_1237;
use larmorx_fs_core::Process;

use super::head::{
    AMYGDALA, BACK, CORTEX, DOWN, FORWARD, HIPPOCAMPUS, INF_VENTRICLE, LATERAL_VENTRICLE, Labels,
    THALAMUS, UNKNOWN, UP, VENTRAL_DC, WHITE,
};
use super::white::{Bytes, FILLED, White};
use crate::bits::{Bits, Step, plus};

/// What the command line asks of the passes.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub fill_ventricles: bool,
    /// `-fcd`: hypointensities outside the white matter stay as they are.
    pub keep_dysplasia: bool,
    pub fill_white: bool,
    pub debug_voxel: Option<[i32; 3]>,
}

/// The voxels of the labels that decide where a pass may act.
struct Sets {
    named: Bits,
    cortex: [Bits; 2],
    /// The hippocampus and the amygdala.
    medial_lobe: [Bits; 2],
    inf_ventricle: [Bits; 2],
    white: Bits,
    /// Those whose value is the label exactly.
    hippocampus: [Bits; 2],
    amygdala: [Bits; 2],
    /// Of pass 1: cerebellum and optic chiasm; lesions; choroid plexus; what is always filled; what is
    /// looked at voxel by voxel.
    hind: Bits,
    lesion: Bits,
    choroid: Bits,
    deep: Bits,
    medial: Bits,
    /// The voxels with one of the labels in the window of 27 around them.
    near_cortex: [Bits; 2],
    near_inf_ventricle: Bits,
    near_white: Bits,
}

impl Sets {
    fn of(labels: &Labels, rules: Rules) -> Sets {
        let named: Vec<u8> = (1..=255).collect();
        let hypointensities: &[u8] = &[25, 57, 77, 78, 79, 80, 81, 82];
        let lesions = &hypointensities[..if rules.keep_dysplasia { 5 } else { 8 }];
        let [cl, cr] = CORTEX.map(|l| [l]);
        let [hl, hr] = HIPPOCAMPUS.map(|l| [l]);
        let [al, ar] = AMYGDALA.map(|l| [l]);
        let [vl, vr] = INF_VENTRICLE.map(|l| [l]);
        let medial = [LATERAL_VENTRICLE, INF_VENTRICLE, HIPPOCAMPUS].concat();
        let deep = [26, 58, 11, 50, 12, 51, 13, 52, 10, 49, 28, 60, 30, 62];
        let [
            named,
            cortex_l,
            cortex_r,
            under_l,
            under_r,
            inf_l,
            inf_r,
            white,
            hind,
            lesion,
            choroid,
            deep,
            medial,
        ] = labels.sets([
            &named,
            &cl,
            &cr,
            &[HIPPOCAMPUS[0], AMYGDALA[0]],
            &[HIPPOCAMPUS[1], AMYGDALA[1]],
            &vl,
            &vr,
            &WHITE,
            &[7, 8, 46, 47, 6, 45, 85],
            lesions,
            &[31, 63],
            &deep,
            &medial,
        ]);
        // (the same sets, unless some values are no whole numbers)
        let [
            exact_cortex_l,
            exact_cortex_r,
            exact_inf,
            exact_white,
            hippo_l,
            hippo_r,
            amygdala_l,
            amygdala_r,
        ] = labels.exact_sets([&cl, &cr, &INF_VENTRICLE, &WHITE, &hl, &hr, &al, &ar]);
        let near = |set: Bits| set.near(1);
        Sets {
            named,
            cortex: [cortex_l, cortex_r],
            medial_lobe: [under_l, under_r],
            hippocampus: [hippo_l, hippo_r],
            amygdala: [amygdala_l, amygdala_r],
            inf_ventricle: [inf_l, inf_r],
            white,
            hind,
            lesion,
            choroid,
            deep,
            medial,
            near_cortex: [exact_cortex_l, exact_cortex_r].map(near),
            near_inf_ventricle: near(exact_inf),
            near_white: near(exact_white),
        }
    }
}

/// A pass's voxels: slices outermost, then rows, then columns.
struct Walk {
    columns: Range<i32>,
    rows: Range<i32>,
    /// From the last row to the first.
    upward: bool,
    slices: Range<i32>,
}

pub struct Edits<'a> {
    labels: &'a Labels,
    t1: &'a Bytes<'a>,
    pub white: White<'a>,
    rules: Rules,
    sets: Sets,
    /// What the passes turned on that the sweeps after them start from.
    filled: Bits,
    /// The rows and slices where a pass may act: near a label, or where the white matter is on.
    rows: [[i32; 2]; 2],
    on: i32,
    off: i32,
}

impl<'a> Edits<'a> {
    pub fn new(labels: &'a Labels, t1: &'a Bytes<'a>, white: White<'a>, rules: Rules) -> Self {
        let filled = Bits::none(white.bytes.size);
        let sets = Sets::of(labels, rules);
        let mut rows = [[i32::MAX, i32::MIN]; 2];
        for bounds in [sets.named.rows(), white.on.rows()].into_iter().flatten() {
            for (all, [first, last]) in rows.iter_mut().zip(bounds) {
                *all = [all[0].min(first - 1), all[1].max(last + 1)];
            }
        }
        Edits {
            labels,
            t1,
            sets,
            rows,
            white,
            rules,
            filled,
            on: 0,
            off: 0,
        }
    }

    /// §3.2: the passes and their lines.
    pub fn run(&mut self, p: &mut Process) {
        self.by_label(p);
        self.around_ventricles(p);
        self.sweep(p);
        self.above_amygdala(p);
        self.under_hippocampus(p);
        self.above_amygdala_again(p);
        self.beside_diagonal(p, FORWARD);
        self.beside_diagonal(p, BACK);
        self.lateral_of_hippocampus(p);
        self.under_hippocampus_in_white(p);
        let line = format!(
            "SEG EDIT: {} voxels turned on, {} voxels turned off.\n",
            self.on, self.off
        );
        p.put_out(line.as_bytes());
    }

    /// Every voxel of `walk` in its order that is `among` those looked at when its turn comes: a word of a
    /// row's voxels, the row and the slice given.
    fn walk(
        &mut self,
        p: &mut Process,
        walk: Walk,
        among: impl Fn(&Self, usize, i32, i32) -> u64,
        mut each: impl FnMut(&mut Self, &mut Process, [i32; 3]),
    ) {
        let words = self.white.on.words_of_row();
        let columns: Vec<u64> = (0..words as i32)
            .map(|k| {
                let bits = (0..64).filter(|b| walk.columns.contains(&(64 * k + b)));
                bits.fold(0, |w, b| w | 1 << b)
            })
            .collect();
        let rows = |y: i32| {
            if walk.upward {
                walk.rows.end - 1 - (y - walk.rows.start)
            } else {
                y
            }
        };
        let [near_rows, near_slices] = self.rows.map(|[first, last]| first..=last);
        for z in walk.slices.filter(|z| near_slices.contains(z)) {
            for y in walk.rows.clone().map(rows) {
                if !near_rows.contains(&y) {
                    continue;
                }
                for (k, &column) in columns.iter().enumerate() {
                    let mut left = column;
                    while left != 0 {
                        let next = among(self, k, y, z) & left;
                        if next == 0 {
                            break;
                        }
                        let bit = next.trailing_zeros();
                        each(self, p, [64 * k as i32 + bit as i32, y, z]);
                        left &= !(u64::MAX >> (63 - bit));
                    }
                }
            }
        }
    }

    /// A voxel turned on and marked for the sweeps.
    fn fill(&mut self, p: &mut Process, at: [i32; 3]) {
        self.white.put(p, at, FILLED);
        if self.white.bytes.inside(at) == at {
            self.filled.set(at);
        }
        self.on += 1;
    }

    /// A voxel turned on.
    fn turn_on(&mut self, p: &mut Process, at: [i32; 3]) {
        self.white.put(p, at, FILLED);
        self.on += 1;
    }

    fn fill_if_off(&mut self, p: &mut Process, at: [i32; 3]) -> bool {
        let off = !self.white.is_on(p, at);
        if off {
            self.fill(p, at);
        }
        off
    }

    /// `at` filled when it is cortex and off.
    fn fill_cortex(&mut self, p: &mut Process, at: [i32; 3]) -> bool {
        CORTEX.contains(&self.labels.at(p, at)) && self.fill_if_off(p, at)
    }

    /// The debug voxel's lines.
    fn say(&self, p: &mut Process, at: [i32; 3], line: impl Fn(&str) -> String) {
        if self.rules.debug_voxel == Some(at) {
            let [x, y, z] = at;
            p.put_out(line(&format!("({x}, {y}, {z})")).as_bytes());
        }
    }

    /// Pass 1: what each voxel's own label asks for.
    fn by_label(&mut self, p: &mut Process) {
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 1..w - 1,
            rows: 1..h - 1,
            upward: true,
            slices: 0..d,
        };
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let s = &e.sets;
            let is = |set: &Bits| set.word(k, [0, y, z]);
            let on = is(&e.white.on);
            let away = !(is(&s.near_cortex[0]) | is(&s.near_cortex[1]));
            let clear = on & away & (is(&s.hind) | !is(&s.named));
            let above = [0, 1].map(|i| s.inf_ventricle[i].word(k, [0, y - 1, z]));
            let fill = !on
                & (is(&s.lesion) & away
                    | is(&s.choroid) & !is(&s.near_inf_ventricle)
                    | is(&s.deep)
                    | is(&s.white) & (above[0] | above[1]));
            let white = if e.rules.fill_white {
                is(&s.white) & away
            } else {
                0
            };
            clear | fill | white | is(&s.medial)
        };
        self.walk(p, walk, among, |e, p, at| match e.labels.at(p, at) {
            UNKNOWN => {
                if e.labels.almost_all_unknown(at, 2) {
                    e.turn_off(p, at);
                }
            }
            7 | 8 | 46 | 47 | 6 | 45 | 85 => e.turn_off(p, at),
            31 | 63 => {
                let what = "filling choroid adjacent to ventricle at ";
                e.say(p, at, |at| format!("{what}{at}\n"));
                e.fill(p, at);
            }
            2 | 41 => {
                if INF_VENTRICLE.contains(&e.labels.near(plus(at, UP))) {
                    e.fill_if_off(p, at);
                }
                let far = |s: &Bits| !s.has(at);
                if e.rules.fill_white && e.sets.near_cortex.iter().all(far) {
                    e.fill(p, at);
                }
            }
            4 | 43 => e.lateral_ventricle(p, at),
            5 | 44 => e.inferior_ventricle(p, at),
            17 | 53 => e.hippocampus(p, at),
            _ => e.fill(p, at),
        });
    }

    fn turn_off(&mut self, p: &mut Process, at: [i32; 3]) {
        self.white.put(p, at, 0);
        self.off += 1;
    }

    fn lateral_ventricle(&mut self, p: &mut Process, at: [i32; 3]) {
        if self.sets.near_white.has(at) && !self.white.is_on(p, at) {
            let what = "filling ventricle adjacent to wm at ";
            self.say(p, at, |at| format!("{what}{at}\n"));
            self.fill(p, at);
        } else if self.rules.fill_ventricles {
            self.fill_if_off(p, at);
            self.inferior_ventricle(p, at);
        }
    }

    fn inferior_ventricle(&mut self, p: &mut Process, at: [i32; 3]) {
        let label = self.labels.at(p, at);
        let lateral = if label == INF_VENTRICLE[0] { 1 } else { -1 };
        let table = |e: &Self, by: Step| e.white.bytes.inside(plus(at, by));
        let say = |e: &Self, p: &mut Process, at: [i32; 3]| {
            e.say(p, at, |at| {
                format!("changing label {at} to wm (gm lateral to inf-lat-vent)\n")
            });
        };
        for by in [[lateral, 0, 0], [lateral, 1, 0]] {
            let to = table(self, by);
            if self.fill_cortex(p, to) {
                say(self, p, to);
            }
        }
        if self.white.on_within(at, UP, 3) {
            return;
        }
        for dz in [-1, 1] {
            let to = table(self, [0, 1, dz]);
            if self.fill_cortex(p, to) {
                say(self, p, to);
            }
        }
        let right = usize::from(!matches!(label, 4 | 5));
        if self.labels.within(&[HIPPOCAMPUS[right]], at, DOWN, 9) {
            return;
        }
        if self.sets.near_cortex.iter().all(|s| s.has(at)) {
            self.fill_if_off(p, at);
        }
        let below = table(self, DOWN);
        let label = self.labels.at(p, below);
        if CORTEX.contains(&label) || WHITE.contains(&label) || label == UNKNOWN {
            self.fill_if_off(p, below);
        }
    }

    fn hippocampus(&mut self, p: &mut Process, at: [i32; 3]) {
        let right = usize::from(self.labels.at(p, at) == HIPPOCAMPUS[1]);
        if self.labels.at_medial_edge(at, right)
            || self.white.on_within(at, UP, 3)
            || self.white_or_thalamus_above(at, right)
        {
            return;
        }
        let lateral = if right == 1 { -1 } else { 1 };
        let table = |e: &Self, by: Step| e.white.bytes.inside(plus(at, by));
        self.fill_cortex(p, table(self, [lateral, 1, 0]));
        let below = table(self, DOWN);
        let label = self.labels.at(p, below);
        if (CORTEX.contains(&label) || WHITE.contains(&label)) && self.fill_if_off(p, below) {
            self.fill_if_off(p, table(self, [0, 2, 0]));
        }
    }

    /// The side's white matter, thalamus or ventral diencephalon within 2 above.
    fn white_or_thalamus_above(&self, at: [i32; 3], right: usize) -> bool {
        let above = [WHITE[right], THALAMUS[right], VENTRAL_DC[right]];
        self.labels.within(&above, at, UP, 2)
    }

    /// Pass 2: what lies between the lateral ventricles and the white matter.
    fn around_ventricles(&mut self, p: &mut Process) {
        let [vl, vr] = LATERAL_VENTRICLE.map(|l| [l]);
        let [wl, wr] = WHITE.map(|l| [l]);
        let ventricles: [Bits; 2] = self.labels.sets([&vl, &vr]);
        let exact: [Bits; 4] = self.labels.exact_sets([&vl, &vr, &wl, &wr]);
        let wide = [exact[2].near(2), exact[3].near(2)];
        let near = exact.map(|set| set.near(1));
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 0..w,
            rows: 0..h,
            upward: false,
            slices: 0..d,
        };
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let is = |set: &Bits| set.word(k, [0, y, z]);
            let between = is(&near[0]) & is(&near[2]) | is(&near[1]) & is(&near[3]);
            let ventricle = is(&ventricles[0]) & is(&wide[0]) | is(&ventricles[1]) & is(&wide[1]);
            !is(&e.sets.named) & between | ventricle
        };
        self.walk(p, walk, among, |e, p, at| e.fill(p, at));
    }

    /// Pass 3: the white matter's labels around what was filled.
    fn sweep(&mut self, p: &mut Process) {
        let [white]: [Bits; 1] = self
            .labels
            .sets([&[2, 41, 186, 187, 28, 60, 251, 252, 253, 254, 255, 7, 46]]);
        let near = self.filled.near(1);
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 0..w,
            rows: 0..h,
            upward: false,
            slices: 0..d,
        };
        let before = self.on;
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let is = |set: &Bits| set.word(k, [0, y, z]);
            is(&near) & is(&white) & !is(&e.white.on)
        };
        self.walk(p, walk, among, |e, p, at| e.turn_on(p, at));
        // (what is marked does not change: a second sweep finds nothing)
        let added = self.on - before;
        for n in [added, 0].into_iter().take(1 + usize::from(added > 0)) {
            p.put_out(format!("{n} additional wm voxels added\n").as_bytes());
        }
    }

    /// The voxels whose side's amygdala is beside them, off and with white matter above; `right` gives the
    /// labels that count on the right.
    fn beside_amygdala(&self, k: usize, y: i32, z: i32, unknown_too: bool) -> u64 {
        let s = &self.sets;
        let on = |y: i32| self.white.on.word(k, [0, y, z]);
        let is = |set: &Bits| set.word(k, [0, y, z]);
        let mut right = is(&s.cortex[1]);
        if unknown_too {
            right |= !is(&s.named);
        }
        let left = is(&s.cortex[0]) & s.amygdala[0].word(k, [-1, y, z]);
        (left | right & s.amygdala[1].word(k, [1, y, z])) & !on(y) & on(y - 1)
    }

    /// Passes 4 and 6 at one of these voxels.
    fn over_amygdala(&mut self, p: &mut Process, at: [i32; 3], edge: bool) {
        let right = usize::from(self.labels.at(p, at) != CORTEX[0]);
        if edge && self.labels.at_medial_edge(at, right)
            || self.labels.within(&[AMYGDALA[right]], at, DOWN, 7)
        {
            return;
        }
        self.turn_on(p, at);
    }

    fn above_amygdala(&mut self, p: &mut Process) {
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 2..w - 2,
            rows: 1..h - 1,
            upward: true,
            slices: 1..d - 1,
        };
        let among = |e: &Self, k: usize, y: i32, z: i32| e.beside_amygdala(k, y, z, true);
        self.walk(p, walk, among, |e, p, at| e.over_amygdala(p, at, false));
    }

    fn above_amygdala_again(&mut self, p: &mut Process) {
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 2..w - 2,
            rows: 1..h - 1,
            upward: false,
            slices: 0..d,
        };
        let among = |e: &Self, k: usize, y: i32, z: i32| e.beside_amygdala(k, y, z, false);
        self.walk(p, walk, among, |e, p, at| e.over_amygdala(p, at, true));
    }

    /// Pass 5: a thin layer of white matter under the hippocampus made to touch what is beside it below.
    fn under_hippocampus(&mut self, p: &mut Process) {
        let [w, h, d] = self.white.bytes.size;
        let walk = Walk {
            columns: 2..w - 2,
            rows: 1..h - 1,
            upward: true,
            slices: 0..d,
        };
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let s = &e.sets;
            let on = |y: i32| e.white.on.word(k, [0, y, z]);
            let sides = [&s.inf_ventricle, &s.medial_lobe];
            let any = sides.iter().flat_map(|set| set.iter());
            let any = any.fold(0, |w, set| w | set.word(k, [0, y, z]));
            any & !on(y) & on(y + 1)
        };
        self.walk(p, walk, among, |e, p, at| {
            let label = e.labels.at(p, at);
            let right = usize::from(!matches!(label, 5 | 17 | 18));
            let outside = [UNKNOWN, CORTEX[right]];
            if e.white.steps(at, DOWN, 4, false) > 2
                || !e.labels.within(&outside, at, DOWN, 5)
                || e.white.on_within(at, UP, 3)
                || e.white_or_thalamus_above(at, right)
                || e.labels.at_medial_edge(at, right)
            {
                return;
            }
            for by in [[0, 1, -1], [0, 1, 1], [-1, 1, 0], [1, 1, 0]] {
                let beside = plus(at, by);
                if e.white.is_on(p, beside) {
                    continue;
                }
                let brighter = e.t1.at(p, at) > e.t1.at(p, beside);
                let mut to = if brighter { at } else { beside };
                if by[0] == 1 && !brighter {
                    if p.mode().reproduce() {
                        p.note(&FS_1237, "the voxel on the other side is turned on");
                        to = plus(at, [-1, 1, 0]);
                    } else {
                        p.note(&FS_1237, "the brighter neighbour itself is turned on");
                    }
                }
                e.turn_on(p, to);
            }
        });
    }

    /// The side whose cortex is at a voxel, when the voxel above it in the next slice is that side's
    /// amygdala or hippocampus and off.
    fn under_diagonal(&self, k: usize, y: i32, z: i32, by: Step) -> u64 {
        let s = &self.sets;
        let there = [0, y - 1, z + by[2]];
        let of = |i: usize| {
            let above = s.hippocampus[i].word(k, there) | s.amygdala[i].word(k, there);
            s.cortex[i].word(k, [0, y, z]) & above
        };
        (of(0) | of(1)) & !self.white.on.word(k, there)
    }

    /// What passes 7 to 9 do at one of these voxels.
    fn close_diagonal(&mut self, p: &mut Process, at: [i32; 3], by: Step, front: bool) {
        let right = usize::from(self.labels.at(p, at) != CORTEX[0]);
        let above = plus(at, [0, -1, by[2]]);
        if self.labels.at_medial_edge(at, right)
            || front && self.labels.at_anterior_edge_of_amygdala(above)
            || self
                .labels
                .within(&[AMYGDALA[right], HIPPOCAMPUS[right]], at, DOWN, 7)
            || self.white.on_before_around(at) < 2
        {
            return;
        }
        self.turn_on(p, at);
    }

    /// Passes 7 and 8.
    fn beside_diagonal(&mut self, p: &mut Process, by: Step) {
        let among = move |e: &Self, k: usize, y: i32, z: i32| e.under_diagonal(k, y, z, by);
        let walk = self.inner(1);
        self.walk(p, walk, among, |e, p, at| {
            e.close_diagonal(p, at, by, by == BACK);
        });
    }

    /// The voxels off the volume's borders, but for the last slices when `slices` is 0.
    fn inner(&self, slices: i32) -> Walk {
        let [w, h, d] = self.white.bytes.size;
        Walk {
            columns: 2..w - 2,
            rows: 1..h - 1,
            upward: false,
            slices: 1..d - slices,
        }
    }

    /// Pass 9: the hippocampus' lateral edge where nothing is under it; and pass 7 on the right again.
    fn lateral_of_hippocampus(&mut self, p: &mut Process) {
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let s = &e.sets;
            let beside =
                s.hippocampus[0].word(k, [-1, y - 1, z]) | s.hippocampus[1].word(k, [1, y - 1, z]);
            let right = s.cortex[1].word(k, [0, y, z]);
            !s.named.word(k, [0, y, z]) & beside | right & e.under_diagonal(k, y, z, FORWARD)
        };
        let walk = self.inner(1);
        self.walk(p, walk, among, |e, p, at| {
            if e.labels.at(p, at) != UNKNOWN {
                return e.close_diagonal(p, at, FORWARD, true);
            }
            let left = e.labels.is_exactly(HIPPOCAMPUS[0], plus(at, [-1, -1, 0]));
            let (right, dx) = if left { (0, -1) } else { (1, 1) };
            let gap = e.labels.steps(at, [dx, 0, 0], 10, |l| l == UNKNOWN);
            if gap <= 9 && !e.white.is_on(p, plus(at, [dx * gap, 0, 0]))
                || e.labels.within(&[HIPPOCAMPUS[right]], at, DOWN, 7)
                || e.white.on_within(at, DOWN, 6)
            {
                return;
            }
            e.turn_on(p, plus(at, [dx, -1, 0]));
        });
    }

    /// Pass 10: the white matter's labels just under the hippocampus.
    fn under_hippocampus_in_white(&mut self, p: &mut Process) {
        let [white]: [Bits; 1] = self.labels.exact_sets([&WHITE]);
        let among = |e: &Self, k: usize, y: i32, z: i32| {
            let is = |set: &Bits| set.word(k, [0, y, z]);
            is(&white) & !is(&e.white.on)
        };
        let walk = self.inner(0);
        self.walk(p, walk, among, |e, p, at| {
            let right = usize::from(e.labels.at(p, at) != WHITE[0]);
            let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| [dx, -1, dz]));
            for by in around {
                let to = plus(at, by);
                e.labels.at(p, to);
                if e.labels.is_exactly(HIPPOCAMPUS[right], to) {
                    return e.turn_on(p, at);
                }
            }
        });
    }

    /// §3.3: the cortex on top of the hippocampus and the amygdala.
    pub fn above_medial_temporal_lobe(&mut self, p: &mut Process) {
        let [w, h, _] = self.labels.size;
        let mut places: Vec<usize> = Vec::new();
        places.extend(self.sets.medial_lobe.iter().flat_map(|set| set.places()));
        // (each voxel's edit is its own: any order)
        for k in places {
            let k = k as i32;
            let at = [k % w, k / w % h, k / w / h];
            if at[1] < 1 || self.white.bytes.inside(at) != at {
                continue;
            }
            let label = self.labels.at(p, at);
            if self.labels.to_superior_edge(label, at) > 1
                || [at, plus(at, DOWN)]
                    .into_iter()
                    .all(|at| self.labels.to_anterior_edge(label, at) < 2)
            {
                continue;
            }
            let medial = if label == AMYGDALA[0] { 1 } else { -1 };
            let to = [[0, -1, 0], [medial, 0, 0], [medial, -1, 0]];
            let count = if AMYGDALA.contains(&label) { 3 } else { 1 };
            for by in to.into_iter().take(count) {
                let to = plus(at, by);
                let label = self.labels.at(p, to);
                // (the voxel above counts by its label, the two others by their value)
                let cortex =
                    CORTEX.contains(&label) && (by[0] == 0 || self.labels.is_exactly(label, to));
                if cortex && !self.white.is_on(p, to) {
                    self.white.put(p, to, FILLED);
                }
            }
        }
    }
}
