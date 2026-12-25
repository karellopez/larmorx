// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The slices of a PAR file in the image's order: each row tells its slice, echo, dynamic scan, cardiac
//! phase, kind and gradient, which together give its volume.

use std::collections::{BTreeMap, HashMap};

use larmorx_core::cfmt;
use larmorx_core::defects;

use super::Reader;
use super::text::{Counts, Row, Scan, Shape};
use crate::code::Manufacturer;
use crate::csa::whole;
use crate::header::MAX_FRAMES;
use crate::matrix::{nearly, same};
use crate::message::{G, text};
use crate::{DicomHeader, Volumes};

/// A volume's place among the others: what its rows tell, the first of these numbers the last to change, and,
/// where that is not enough, how often its rows came before.
type Place = ([i32; 10], u32);

/// The original counts volumes in one number, which the file's top must fit.
fn counted(at: i32) -> Place {
    ([at, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0)
}

/// What a volume's rows tell of it.
#[derive(Clone, Copy, Debug, Default)]
struct Volume {
    te: f32,
    trigger: f32,
    real: bool,
    imaginary: bool,
    phase: bool,
    /// The b-value and the gradient's direction.
    gradient: [f32; 4],
    /// As the file numbers them.
    kind: i32,
}

/// The rows of one image, as far as they are read.
pub(super) struct Table<'a> {
    scan: &'a Scan,
    counts: Counts,
    d: DicomHeader,
    /// A stack beside others of the file: the file's top does not tell how many slices it has.
    stack: bool,
    /// Slope, intercept and scale of each row.
    scales: Vec<[f32; 3]>,
    /// The row of each slice of each volume.
    placed: BTreeMap<(Place, i32), usize>,
    volumes: BTreeMap<Place, Volume>,
    /// How often a slice came in a place, and in the original's.
    came: HashMap<(Place, i32), u32>,
    /// The kinds without a name, and the sequences, in the order they came.
    unnamed: Vec<i32>,
    sequences: Vec<i32>,
    te: f32,
    slices: [i32; 2],
    dynamics: [i32; 2],
    begins: [f32; 2],
    echoes: i32,
    phases: i32,
    /// The least slice's own place.
    first: Option<(i32, [f32; 3])>,
    /// The greatest place of a slice.
    most: i32,
    before: i32,
    unordered: bool,
    computed: bool,
    scales_vary: bool,
    kind_told: bool,
    unnamed_told: bool,
}

impl<'a> Table<'a> {
    pub fn new(scan: &'a Scan, stack: bool) -> Table<'a> {
        Table {
            scan,
            counts: scan.counts,
            d: scan.header.clone(),
            stack,
            scales: Vec::new(),
            placed: BTreeMap::new(),
            volumes: BTreeMap::new(),
            came: HashMap::new(),
            unnamed: Vec::new(),
            sequences: Vec::new(),
            te: 0.0,
            slices: [32767, 0],
            dynamics: [32767, 0],
            begins: [999_999.0, 0.0],
            echoes: 1,
            phases: 1,
            first: None,
            most: 0,
            before: -1,
            unordered: false,
            computed: false,
            scales_vary: false,
            kind_told: false,
            unnamed_told: false,
        }
    }

    /// The first row's size, place and values stand for the image's.
    fn begin(&mut self, row: &Row) {
        let int = |v: f32| whole(f64::from(v));
        let d = &mut self.d;
        d.xyz_mm = [d.xyz_mm[0], row.size[0], row.size[1], row.step];
        (d.xyz_dim[1], d.xyz_dim[2]) = (int(row.columns), int(row.lines));
        (d.bits_allocated, d.bits_stored) = (int(row.bits), int(row.bits));
        d.patient_position[1..].copy_from_slice(&row.position);
        let [ap, fh, rl] = row.angulation;
        d.angulation = [d.angulation[0], rl, ap, fh];
        d.slice_orient = row.orient;
        d.te = row.te;
        d.echo_num = int(row.echo);
        d.ti = row.inversion;
        (d.inten_intercept, d.inten_scale) = (row.intercept, row.slope);
        d.inten_scale_philips = row.scale;
    }
}

impl Reader<'_> {
    /// Takes a row; `None`: the file cannot be used.
    pub(super) fn add(&mut self, t: &mut Table, row: &Row) -> Option<()> {
        let int = |v: f32| whole(f64::from(v));
        let (version, fix) = (t.scan.version, self.notices.fix());
        let slice = int(row.slice);
        let n = t.scales.len();
        if n < 1 {
            t.begin(row);
        } else {
            let d = &t.d;
            let same_size = [d.xyz_dim[1], d.xyz_dim[2], d.bits_allocated].map(|v| v as f32)
                == [row.columns, row.lines, row.bits];
            if version >= 40 && !same_size {
                let pair = |a: i32, b: f32| format!("{a}v{}", int(b));
                self.log.error(text![
                    "Slice dimensions or bit depth varies ",
                    self.name,
                    "\n"
                ]);
                self.log.error(text![
                    "xDim ",
                    pair(d.xyz_dim[1], row.columns),
                    " yDim ",
                    pair(d.xyz_dim[2], row.lines),
                    " bits  ",
                    pair(d.bits_allocated, row.bits),
                    "\n"
                ]);
                return None;
            }
            t.scales_vary |= d.inten_scale != row.slope || d.inten_intercept != row.intercept;
        }
        if same(row.kind, 18.0) {
            t.d.is_real_phase_map_hz = true;
        } else if !(0.0..=4.0).contains(&row.kind) && !row.kind.is_nan() && !t.kind_told {
            t.kind_told = true;
            self.log.error(text![
                "Unknown type ",
                G(f64::from(row.kind)),
                ": not magnitude[0], real[1], imaginary[2] or phase[3].\n"
            ]);
        }
        t.times(row);
        let first = [row.echo, row.dynamic, row.cardiac, row.gradient] == [1.0; 4];
        if first && row.slice == 1.0 {
            t.d.patient_position[1..].copy_from_slice(&row.position);
        }
        if t.first.is_none_or(|(least, _)| slice < least) {
            t.first = Some((slice, row.position));
        }
        t.slices[0] = t.slices[0].min(slice);
        if slice > t.slices[1] {
            t.slices[1] = slice;
            t.d.patient_position_last[1..].copy_from_slice(&row.position);
        }
        let (at, mut told) = self.volume(t, row);
        let (rank, kind) = self.kind(t, row);
        told[0] = rank;
        let shape = self.shape_of(t, row);
        let at = rank.min(4).wrapping_mul(shape.volumes).wrapping_add(at);
        let mut place = (told, 0);
        if !fix {
            place = counted(at);
            if at >= MAX_FRAMES as i32 {
                let all = shape.slices.wrapping_mul(shape.volumes);
                self.log.error(text![
                    "Use dicm2nii or increase kMaxDTI4D (currently ",
                    MAX_FRAMES,
                    ")to be more than ",
                    all.wrapping_mul(4),
                    "\n"
                ]);
                self.shape("label", &shape.counts, shape.slices);
                return None;
            }
        }
        let theirs = t.came.entry((([-1; 10], at as u32), slice)).or_default();
        if *theirs > 0 {
            self.notices.add(
                &defects::DCM_108,
                "slices of a PAR file that get the same place",
            );
        }
        *theirs += 1;
        if fix {
            let came = t.came.entry((place, slice)).or_default();
            place.1 = *came;
            *came += 1;
        }
        // An echo time of 0 (a field map's) is the one before it.
        if !nearly(row.te, 0.0) {
            t.te = row.te;
        }
        let its = Volume {
            te: if t.te < 0.0 { 0.0 } else { t.te },
            trigger: if self.prefs.ignore_trigger_times {
                self.trigger(row.trigger)
            } else {
                row.trigger
            },
            gradient: [row.b, row.direction[0], row.direction[1], row.direction[2]],
            ..kind
        };
        if fix {
            t.volumes.insert(place, its);
            t.placed.insert((place, slice), n);
        } else {
            // One table of places for all volumes, each with room for the slices the top tells.
            if at >= 0 {
                t.volumes.insert(place, its);
            }
            let at = at.wrapping_mul(shape.slices).wrapping_add(slice);
            t.most = t.most.max(at);
            if (1..MAX_FRAMES as i32).contains(&at) && n < MAX_FRAMES {
                t.placed.insert((counted(0), at), n);
            }
        }
        t.scales.push([row.slope, row.intercept, row.scale]);
        Some(())
    }

    /// The scan's shape: the original takes what the file has told up to the row.
    fn shape_of(&self, t: &Table, row: &Row) -> Shape {
        if self.notices.fix() {
            t.scan.shape()
        } else {
            row.shape
        }
    }

    /// `--ignore_trigger_times`, which the original forgets here.
    fn trigger(&mut self, told: f32) -> f32 {
        if told == 0.0 {
            return told;
        }
        self.notices.add(
            &defects::DCM_114,
            "--ignore_trigger_times and a PAR file with trigger times",
        );
        if self.notices.fix() { 0.0 } else { told }
    }

    /// The place of a row's kind among the kinds, and what its volume shows.
    fn kind(&mut self, t: &mut Table, row: &Row) -> (i32, Volume) {
        let kind = whole(f64::from(row.kind));
        let d = &mut t.d;
        d.has_magnitude |= kind == 0;
        d.has_real |= [1, 18].contains(&kind);
        d.has_imaginary |= kind == 2;
        d.has_phase |= kind == 3;
        let fourth = row.kind == 4.0;
        let unnamed = row.kind != 18.0 && (row.kind < 0.0 || row.kind > 3.0);
        if (fourth || unnamed) && !t.unnamed_told {
            t.unnamed_told = true;
            let shown = cfmt::g(f64::from(row.kind).round(), 6);
            self.log.warning(text![
                "Unknown image type (",
                shown,
                "). Be aware the 'phase' image is of an unknown type.\n"
            ]);
        }
        let its = Volume {
            real: unnamed || [1, 18].contains(&kind),
            imaginary: kind == 2,
            phase: fourth || kind == 3,
            kind,
            ..Volume::default()
        };
        let mut rank =
            i32::from(its.real) + 2 * i32::from(its.imaginary) + 3 * i32::from(its.phase);
        if unnamed && !fourth {
            if !t.unnamed.contains(&kind) {
                t.unnamed.push(kind);
            }
            let k = t.unnamed.iter().position(|&k| k == kind).unwrap_or(0);
            if k > 0 || d.has_real {
                // (The original puts them all where real images go.)
                self.notices.add(
                    &defects::DCM_112,
                    "several kinds of image without a name in a PAR file",
                );
                if self.notices.fix() {
                    rank = 5 + k as i32;
                }
            }
        }
        (rank, its)
    }

    /// The volume of a row among those of its kind: the original's count, and larmorx's place (its kind
    /// comes first).
    fn volume(&mut self, t: &mut Table, row: &Row) -> (i32, [i32; 10]) {
        let int = |v: f32| whole(f64::from(v));
        let from_1 = |v: f32| int(v).wrapping_sub(1);
        let counts = &self.shape_of(t, row).counts;
        // Version 4.0 and before tell no directions, so 0 says nothing there.
        let directed = t.scan.version > 40 || self.notices.reproduce();
        let computed = directed
            && counts.gradients >= 2
            && row.b > 50.0
            && row.direction.iter().all(|&v| same(0.0, v));
        t.computed |= computed;
        let mut step = counts.dynamics;
        let mut at = from_1(row.dynamic);
        let put = |at: &mut i32, step: i32, n: i32| {
            *at = at.wrapping_add(step.wrapping_mul(n));
        };
        let (gradient, b) = (from_1(row.gradient).max(0), from_1(row.b_number).max(0));
        if counts.b_values > 1 {
            let all = counts.b_values.wrapping_mul(counts.gradients);
            if computed {
                put(&mut at, step, all);
                put(&mut at, b, 1);
            } else {
                put(&mut at, step, gradient);
                put(&mut at, b, counts.gradients);
            }
            step = step
                .wrapping_mul(counts.b_values.wrapping_add(1))
                .wrapping_mul(counts.gradients);
        }
        let [echo, cardiac] = [row.echo, row.cardiac].map(from_1);
        let label = int(row.label).max(1) - 1;
        for (n, of) in [
            (echo, counts.echoes),
            (cardiac, counts.cardiac),
            (label, counts.labels),
        ] {
            put(&mut at, step, n);
            step = step.wrapping_mul(of);
        }
        let sequence = int(row.sequence);
        if !t.sequences.contains(&sequence) {
            t.sequences.push(sequence);
            if t.sequences.len() == 2 {
                self.log.warning(text![
                    "'scanning sequence' column varies within a single file. This behavior is not described at the top of the header.\n"
                ]);
            }
        }
        let k = t.sequences.iter().position(|&s| s == sequence).unwrap_or(0) as i32;
        put(&mut at, step, k.min(1));
        let computed = i32::from(computed);
        let dynamic = from_1(row.dynamic);
        let kind = int(row.kind);
        let told = [
            0, kind, k, label, cardiac, echo, computed, b, gradient, dynamic,
        ];
        (at, told)
    }
}

impl Table<'_> {
    /// The dynamic scans, their times, echoes and cardiac phases.
    fn times(&mut self, row: &Row) {
        let int = |v: f32| whole(f64::from(v));
        if row.dynamic > self.dynamics[1] as f32 {
            self.dynamics[1] = int(row.dynamic);
        }
        if row.dynamic < self.dynamics[0] as f32 {
            self.dynamics[0] = int(row.dynamic);
        }
        self.unordered |= row.dynamic < self.before as f32;
        self.before = int(row.dynamic);
        if row.begins > self.begins[1] {
            self.begins[1] = row.begins;
        }
        if row.begins < self.begins[0] {
            self.begins[0] = row.begins;
        }
        if row.echo > self.echoes as f32 {
            self.echoes = int(row.echo);
        }
        if row.cardiac > self.phases as f32 {
            self.phases = int(row.cardiac);
        }
    }
}

impl Reader<'_> {
    /// Puts the rows in order. `None`: they are no image; why was said.
    pub(super) fn finish(&mut self, t: Table) -> Option<(DicomHeader, Volumes)> {
        let fix = self.notices.fix();
        let version = t.scan.version;
        let mut counts = t.counts;
        let n = t.scales.len() as i32;
        if version <= 0 || n < 1 {
            self.log.error(text![
                "Invalid PAR format header (unable to detect version or slices) ",
                self.name,
                "\n"
            ]);
            return None;
        }
        if n > MAX_FRAMES as i32 {
            self.log.error(text![
                "Increase kMaxSlice2D from ",
                MAX_FRAMES,
                " to at least ",
                n,
                " (or use dicm2nii).\n"
            ]);
            return None;
        }
        let mut valid = true;
        let mut d = t.d.clone();
        d.manufacturer = Manufacturer::Philips;
        d.is_signed = true;
        // (A volume whose echo time is no number is none.)
        let its: Vec<&Volume> = t.volumes.values().filter(|v| v.te > -1.0).collect();
        if t.most >= MAX_FRAMES as i32 {
            self.log.error(text![
                "Use dicm2nii or increase kMaxSlice2D (issue 659) ",
                t.most,
                "\n"
            ]);
            valid = false;
        }
        let order: Vec<usize> = t.placed.values().copied().collect();
        let found = order.len() as i32;
        if found != n {
            self.log.error(text![
                "Catastrophic error: found ",
                found,
                " but expected ",
                n,
                " slices. ",
                self.name,
                "\n"
            ]);
            let kinds = [d.has_magnitude, d.has_imaginary, d.has_phase, d.has_real];
            let kinds = kinds.iter().filter(|&&k| k).count().max(1);
            self.log.out(text![
                "  slices*grad*bval*cardiac*echo*dynamic*mix*labels*types = ",
                counts.shown(d.xyz_dim[3]),
                "*",
                kinds,
                "\n"
            ]);
            valid = false;
        }
        d.is_scale_varies_enh = t.scales.iter().any(|s| *s != t.scales[0]);
        if d.is_scale_varies_enh {
            self.log.warning(text![
                "PAR/REC intensity scaling varies between slices (please validate output).\n"
            ]);
        }
        d.is_scale_or_te_varies = true;
        let mut expected = d.xyz_dim[3].wrapping_mul(t.scan.volumes);
        let [least, most] = t.slices;
        let slices = most.wrapping_sub(least).wrapping_add(1);
        if slices != d.xyz_dim[3] {
            if !t.stack {
                self.log.warning(text![
                    "Expected ",
                    d.xyz_dim[3],
                    " slices, but found ",
                    slices,
                    " (",
                    least,
                    "..",
                    most,
                    "). ",
                    self.name,
                    "\n"
                ]);
            }
            d.xyz_dim[3] = slices;
            expected = slices.wrapping_mul(t.scan.volumes);
        }
        self.repetition(&t, &mut d, &mut counts, &mut expected);
        valid &= self.divisible(&t, &mut expected, slices, &counts);
        if t.unordered {
            self.log.warning(text![
                "PAR file volumes not saved in ascending temporal order (please check re-ordering)\n"
            ]);
        }
        if found % slices != 0 {
            self.log.error(text![
                "Total number of slices (",
                found,
                ") not divisible by slices per 3D volume (",
                slices,
                ") [acquisition aborted]. Try dicm2nii or R2AGUI: ",
                self.name,
                "\n"
            ]);
            return None;
        }
        d.xyz_dim[4] = found / slices;
        if valid && self.unlike(&t, slices, its.len()) {
            return None;
        }
        d.locations_in_acquisition = slices;
        if t.computed {
            self.log.warning(text![
                "PAR/REC dataset includes derived (isotropic, ADC, etc) map(s) that could disrupt analysis. Please remove volume and ensure vectors are reported correctly\n"
            ]);
        }
        if t.scales_vary {
            self.log.warning(text![
                "Intensity slope/intercept varies between slices! [check resulting images]\n"
            ]);
        }
        if self.prefs.verbose != 0 && valid {
            self.shape("labels", &counts, slices);
        }
        self.first_place(&t, &mut d);
        if slices > 1 && (least == 1 || t.stack) && most > least {
            self.distance(&mut d, most - least);
        }
        let shown = cfmt::f(f64::from(version as f32 / 10.0), 1);
        self.log.out(text![
            "Done reading PAR header version ",
            shown,
            ", with ",
            n,
            " slices\n"
        ]);
        self.place(&mut d, version);
        let volumes = self.volumes(&t, &its, &order, &mut d);
        if t.echoes > 1 || t.phases > 1 {
            self.log.warning(text![
                "Multiple Echo (",
                t.echoes,
                ") or Cardiac (",
                t.phases,
                "). Carefully inspect output\n"
            ]);
        }
        if fix && its.len() as i32 != d.xyz_dim[4] {
            return None; // (a damaged file: said above)
        }
        valid.then_some((d, volumes))
    }

    /// The time between dynamic scans, as they were measured.
    fn repetition(
        &mut self,
        t: &Table,
        d: &mut DicomHeader,
        counts: &mut Counts,
        expected: &mut i32,
    ) {
        let ([first, last], [begins, ends]) = (t.dynamics, t.begins);
        if last <= first || ends <= begins || ends.is_nan() || begins.is_nan() {
            return;
        }
        let n = last.wrapping_sub(first).wrapping_add(1);
        if n != counts.dynamics {
            self.log.warning(text![
                "Expected ",
                counts.dynamics,
                " dynamics, but found ",
                n,
                " (",
                first,
                "..",
                last,
                ").\n"
            ]);
            counts.dynamics = n;
            *expected = d.xyz_dim[3].wrapping_mul(counts.volumes());
        }
        let ms = 1000.0 * (ends - begins) / (n - 1) as f32;
        if (ms - d.tr).abs() > 0.005 {
            self.log.warning(text![
                "Reported TR=",
                G(f64::from(d.tr)),
                "ms, measured TR=",
                G(f64::from(ms)),
                "ms (prospect. motion corr.?)\n"
            ]);
        }
        d.tr = ms;
    }

    /// Whether there are as many slices as the top tells, or whole volumes more.
    fn divisible(&mut self, t: &Table, expected: &mut i32, slices: i32, counts: &Counts) -> bool {
        let n = t.scales.len() as i32;
        if *expected == 0 {
            // (The original divides by it and crashes.)
            self.notices.add(
                &defects::DCM_113,
                "a PAR file that tells no number of volumes",
            );
            *expected = n;
        }
        let whole = n.wrapping_rem(slices) == 0;
        if t.kind_told && n.wrapping_rem(*expected) != 0 && whole {
            *expected = n;
        }
        if n.wrapping_rem(*expected) != 0 && whole {
            *expected = slices.wrapping_mul(n / slices);
            if !t.computed {
                self.log.warning(text![
                    "More volumes than described in header (ADC or isotropic?)\n"
                ]);
            }
        }
        if n.wrapping_rem(*expected) == 0 {
            return true;
        }
        self.log.out(text![
            "Found ",
            n,
            " slices, but expected divisible by ",
            *expected,
            ": slices*grad*bval*cardiac*echo*dynamic*mix*labels = ",
            counts.shown(slices),
            " ",
            self.name,
            "\n"
        ]);
        false
    }

    /// Whether volumes lack slices though all together would fill whole ones: the original mixes them.
    fn unlike(&mut self, t: &Table, slices: i32, volumes: usize) -> bool {
        let mut had: BTreeMap<Place, i32> = BTreeMap::new();
        if self.notices.fix() {
            for (place, _) in t.placed.keys() {
                *had.entry(*place).or_default() += 1;
            }
        } else {
            let each = t.d.xyz_dim[3].max(1);
            for (_, at) in t.placed.keys() {
                *had.entry(counted((at - 1) / each)).or_default() += 1;
            }
        }
        if had.len() == volumes && had.values().all(|&n| n == slices) {
            return false;
        }
        self.notices
            .add(&defects::DCM_116, "volumes of a PAR file that lack slices");
        if self.notices.reproduce() {
            return false;
        }
        let lacking = had.values().filter(|&&n| n != slices).count();
        self.log.error(text![
            lacking,
            " of ",
            had.len(),
            " volumes lack slices [acquisition aborted]: ",
            self.name,
            "\n"
        ]);
        true
    }

    /// The first slice's own place, where the file does not begin with it.
    fn first_place(&mut self, t: &Table, d: &mut DicomHeader) {
        let Some((_, first)) = t.first else {
            return;
        };
        let known = &d.patient_position[1..];
        if known.iter().zip(first).all(|(&a, b)| (a - b).abs() <= 0.01) {
            return;
        }
        self.notices.add(
            &defects::DCM_115,
            "a PAR file that does not begin with the first slice",
        );
        if self.notices.fix() {
            d.patient_position[1..].copy_from_slice(&first);
        }
    }

    /// What differs between the volumes.
    fn volumes(
        &mut self,
        t: &Table,
        its: &[&Volume],
        order: &[usize],
        d: &mut DicomHeader,
    ) -> Volumes {
        let fix = self.notices.fix();
        let mut out = Volumes {
            slice_order: order.iter().map(|&row| row as i32).collect(),
            te: its.iter().map(|v| v.te).collect(),
            trigger_delay_time: its.iter().map(|v| v.trigger).collect(),
            is_real: its.iter().map(|v| v.real).collect(),
            is_imaginary: its.iter().map(|v| v.imaginary).collect(),
            is_phase: its.iter().map(|v| v.phase).collect(),
            kind: its.iter().map(|v| if fix { v.kind } else { 0 }).collect(),
            ..Volumes::default()
        };
        let scale = |k: usize| order.iter().map(move |&row| t.scales[row][k]).collect();
        out.inten_scale = scale(0);
        out.inten_intercept = scale(1);
        out.inten_scale_philips = scale(2);
        if its.len() > 1 && d.tr != 0.0 {
            // (The original tells the image a time from memory it never set.)
            self.notices
                .add(&defects::DCM_104, "a PAR file of several volumes");
            if self.notices.fix() {
                out.tr = vec![d.tr; its.len()];
            }
        }
        if t.counts.gradients > 1 && t.scan.version > 40 {
            out.directions = its.iter().map(|v| v.gradient).collect();
            d.csa.num_dti = its.len() as i32;
            let first = its.first().map_or([0.0; 4], |v| v.gradient);
            let still = |k: usize| its.iter().all(|v| v.gradient[k] == first[k]);
            if its.len() > 1 && (1..4).any(still) {
                self.log
                    .error(text!["Bizarre b-vectors ", self.voxels, "\n"]);
            }
        }
        out
    }
}
