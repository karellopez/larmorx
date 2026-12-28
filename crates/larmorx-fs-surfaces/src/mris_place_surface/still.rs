// SPDX-License-Identifier: Apache-2.0
//! The vertices that keep their places: outside a label, beside the midline or the basal ganglia, at frozen voxels
//! (`specs/freesurfer-mris-place-surface.md` §8.2, `specs/mris_place_surface.md` §4).

use larmorx_core::defects::{FS_1549, FS_1550};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::threads::{each, filled_by, pieces, team_size};

use super::annotation::Annotation;
use super::grid::{Grid, Voxel, Way};
use super::options::{Kind, Options};
use super::targets::Target;
use super::{refuse, text};

/// The labels FreeSurfer's segmentations number, by what the placement asks of them.
pub(crate) mod tissue {
    /// This side's own number of two: `side` 0 left, 1 right.
    const fn of(side: i32, left: i32, right: i32) -> i32 {
        if side == 0 { left } else { right }
    }

    pub fn is_cortex(l: i32, side: i32) -> bool {
        l == of(side, 3, 42)
    }

    pub fn is_white_matter(l: i32, side: i32) -> bool {
        l == of(side, 2, 41)
    }

    pub fn is_putamen(l: i32) -> bool {
        matches!(l, 12 | 51)
    }

    pub fn is_accumbens(l: i32) -> bool {
        matches!(l, 26 | 58)
    }

    pub fn is_claustrum(l: i32) -> bool {
        matches!(l, 138 | 139)
    }

    pub fn is_lateral_ventricle(l: i32) -> bool {
        matches!(l, 4 | 43)
    }

    /// The basal ganglia a surface must keep off: putamen, caudate, claustrum, accumbens.
    pub fn is_basal_ganglia(l: i32) -> bool {
        is_putamen(l) || is_claustrum(l) || is_accumbens(l) || matches!(l, 11 | 50)
    }

    /// A lesion or a hypointensity, looked for outside (and inside: `deep`).
    pub fn is_lesion(l: i32, deep: bool) -> bool {
        matches!(l, 25 | 57 | 77..=79) || (deep && matches!(l, 87..=89))
    }

    /// What lies beside the midline: a vertex there has no cortex. `white`: for the white surface, the accumbens too.
    pub fn is_midline(l: i32, side: i32, white: bool) -> bool {
        is_white_matter(l, 1 - side)
            || is_lateral_ventricle(l)
            // third ventricle, vessels, optic chiasm, choroid plexus, caudate, pallidum, thalamus, ventral diencephalon, brain stem
            || matches!(l, 14 | 30 | 62 | 85 | 31 | 63 | 11 | 50 | 13 | 52 | 10 | 49 | 28 | 60 | 16)
            || matches!(l, 251..=255)
            || (white && is_accumbens(l))
    }

    /// The other hemisphere's tissue, where the search for a target ends.
    pub fn is_other_side(l: i32, side: i32) -> bool {
        // white matter, cortex, lateral and inferior lateral ventricle, cerebellum's white matter and cortex, thalamus, caudate, putamen,
        // pallidum, hippocampus, amygdala, accumbens, ventral diencephalon, vessel, choroid plexus
        if side == 0 {
            matches!(
                l,
                41 | 42 | 43 | 44 | 46 | 47 | 49 | 50 | 51 | 52 | 53 | 54 | 58 | 60 | 62 | 63
            )
        } else {
            matches!(
                l,
                2 | 3 | 4 | 5 | 7 | 8 | 10 | 11 | 12 | 13 | 17 | 18 | 26 | 28 | 30 | 31
            )
        }
    }
}

/// The segmentation beside a surface.
pub(crate) struct Segmentation {
    pub grid: Grid<f32>,
    pub way: Way,
    /// For each block of voxels, whether the other hemisphere's tissue may be met from there.
    near_other_side: Grid<u8>,
}

/// The side of a block, voxels.
const BLOCK: usize = 8;

impl Segmentation {
    /// `reach`: how far from a vertex the other hemisphere is looked for, voxels.
    pub fn new(grid: Grid<f32>, way: Way, side: i32, reach: f64) -> Segmentation {
        let size = grid.size.map(|n| n.div_ceil(BLOCK));
        let mut found = Grid {
            outside: 0.0,
            size,
            voxels: vec![0u8; size.iter().product()],
        };
        let (nx, ny) = (grid.size[0].max(1), grid.size[1].max(1));
        let slab = (size[0] * size[1]).max(1);
        each(
            team_size(),
            pieces(&mut found.voxels, slab),
            |(first, to)| {
                // (few labels, long runs of each: the last one's answer is kept)
                let mut last = (f32::NAN, false);
                let from = first / slab * BLOCK * nx * ny;
                let rows = grid.voxels[from..].chunks(nx).take(BLOCK * ny);
                for (i, row) in rows.enumerate() {
                    let y = i % ny;
                    for (x, row) in row.chunks(BLOCK).enumerate() {
                        let any = row.iter().any(|&l| {
                            if l != last.0 {
                                last = (l, tissue::is_other_side(l as i32, side));
                            }
                            last.1
                        });
                        if any {
                            to[y / BLOCK * size[0] + x] = 1;
                        }
                    }
                }
            },
        );
        // widened by as many blocks as the reach touches, one axis after the other
        let by = (reach / BLOCK as f64).ceil() as usize;
        let mut near = found;
        let mut step = 1;
        for n in size {
            let from = near.voxels.clone();
            for (i, to) in near.voxels.iter_mut().enumerate() {
                let at = i / step % n;
                let first = i - at * step;
                let side = at.saturating_sub(by)..=(at + by).min(n - 1);
                *to = u8::from(side.into_iter().any(|c| from[first + c * step] != 0));
            }
            step *= n;
        }
        Segmentation {
            grid,
            way,
            near_other_side: near,
        }
    }

    /// Whether the other hemisphere's tissue may be met from a vertex.
    pub fn is_near_other_side(&self, p: &[f32; 3]) -> bool {
        let q = self
            .way
            .single(*p)
            .map(|c| f64::from(c) / BLOCK as f64 - 0.5);
        self.near_other_side.nearest(q) != 0
    }

    /// The label nearest to a point; none beyond the volume (observed: a surface at a volume's end).
    fn at(&self, q: [f64; 3]) -> i32 {
        let q = self.way.of(q);
        if self.grid.holds(q) {
            self.grid.nearest(q) as i32
        } else {
            0
        }
    }

    /// The axis a label's border faces around a point, when it faces one more than the others.
    fn border(&self, q: [f64; 3], label: i32) -> Option<usize> {
        let c = self.way.of(q).map(|c| c as i64);
        let size = self.grid.size.map(|s| s as i64);
        let range = |k: usize| (c[k] - 3).max(0)..=(c[k] + 3).min(size[k] - 1);
        let label = label as f32;
        let holds = |v: [i64; 3]| {
            let [x, y, z] = std::array::from_fn(|k| v[k].clamp(0, size[k] - 1) as usize);
            self.grid.voxels[(z * self.grid.size[1] + y) * self.grid.size[0] + x] == label
        };
        let mut faces = [0u32; 3];
        for z in range(2) {
            for y in range(1) {
                for x in range(0) {
                    if !holds([x, y, z]) {
                        continue;
                    }
                    for (k, n) in faces.iter_mut().enumerate() {
                        for step in [-1, 1] {
                            let mut v = [x, y, z];
                            v[k] += step;
                            *n += u32::from(!holds(v));
                        }
                    }
                }
            }
        }
        (0..3).find(|&k| (0..3).all(|m| m == k || faces[k] > faces[m]))
    }
}

/// A vertex's place and normal in double precision.
fn line(s: &Shape, v: usize) -> impl Fn(f64) -> [f64; 3] {
    let (p, n) = (s.at[v], s.normal[v]);
    move |d| std::array::from_fn(|k| f64::from(p[k]) + d * f64::from(n[k]))
}

/// The vertices of the shape that may still move.
fn free(s: &Shape) -> impl Iterator<Item = usize> + '_ {
    (0..s.vertices()).filter(|&v| !s.is_ripped(v))
}

/// Those of them that `test` finds, each by itself.
fn those(s: &Shape, test: impl Fn(usize) -> bool + Sync) -> Vec<usize> {
    let found = filled_by(s.threads, s.vertices(), 1024, |v| {
        !s.is_ripped(v) && test(v)
    });
    (0..found.len()).filter(|&v| found[v]).collect()
}

/// Where the line through a vertex along its normal is looked at, mm: from, to, a step.
fn depths([from, to, step]: [f64; 3]) -> Vec<f64> {
    let next = |d: &f64| Some(d + step).filter(|d| *d <= to);
    std::iter::successors(Some(from).filter(|d| *d <= to), next).collect()
}

/// The vertices near the basal ganglia in the regions of the cortex that lie there, or in any.
pub(crate) fn beside_basal_ganglia(
    p: &mut Process,
    s: &Shape,
    regions: Option<&Annotation>,
    o: &Options,
    seg: &Segmentation,
) -> Result<Vec<usize>, Stop> {
    let [from, to, step] = o.depths.map(|d| text("%g", d));
    let head = format!(
        "MRISripBasalGanglia(): {} {from} {to} {step}",
        i32::from(!o.any_region)
    );
    p.put_out(format!("{head}\n").as_bytes());
    let mut near = None;
    if !o.any_region {
        let Some(regions) = regions else {
            return Err(refuse(
                p,
                "MRISripBasalGanglia(): surface must have annotation",
            ));
        };
        let mut names: Vec<&[u8]> = vec![
            b"medialorbitofrontal",
            b"rostralanteriorcingulate",
            b"insula",
        ];
        if o.lateral_frontal {
            p.put_out(b"Ripping lateralorbitofrontal\n");
            names.push(b"lateralorbitofrontal");
        }
        near = Some((&regions.of, regions.named(&names)));
    }
    let depths = depths(o.depths);
    let found = those(s, |v| {
        let along = line(s, v);
        near.as_ref()
            .is_none_or(|(of, names)| names.contains(&of[v]))
            && depths
                .iter()
                .any(|&d| tissue::is_basal_ganglia(seg.at(along(d))))
    });
    p.put_out(format!("{head} ripped {}\n", found.len()).as_bytes());
    Ok(found)
}

/// The vertices near the voxels numbered `labels`.
pub(crate) fn at_labels(
    p: &mut Process,
    s: &Shape,
    labels: &[i32],
    along: [f64; 3],
    seg: &Segmentation,
) -> Vec<usize> {
    let names: String = labels.iter().map(|l| format!("{l} ")).collect();
    let [from, to, step] = along.map(|d| text("%g", d));
    p.put_out(
        format!("Starting MRISripSegs() d = ({from} {to} {step}) segnos: {names}\n").as_bytes(),
    );
    let depths = depths(along);
    let found = those(s, |v| {
        let along = line(s, v);
        depths.iter().any(|&d| labels.contains(&seg.at(along(d))))
    });
    p.put_out(format!("MRISripSegs(): {from} {to} {step} ripped {}\n", found.len()).as_bytes());
    found
}

/// Where the midline is looked for.
pub(crate) struct Place<'a> {
    pub side: i32,
    pub kind: Kind,
    pub regions: Option<&'a Annotation>,
    pub seg: &'a Segmentation,
}

/// `errno` for a file that is not there.
const NO_ENTRY: i32 = 2;
/// The least part of a group beside the midline that a parcellation leaves unknown, percent.
const UNKNOWN: f64 = 60.0;

/// What a parcellation says of the vertices beside the midline.
struct Known<'a> {
    of: &'a [i32],
    /// The colours of the regions with a name; the entorhinal one's, the unknown one's.
    colours: Vec<i32>,
    entorhinal: Option<i32>,
    unknown: Option<i32>,
    /// FreeSurfer takes a vertex without a region for an entorhinal one when the table has none of that name (FS-1549).
    mistaken: bool,
}

impl<'a> Known<'a> {
    fn new(p: &mut Process, a: &'a Annotation) -> Known<'a> {
        let mut named = |name: &[u8]| {
            let table = a.table.as_ref()?;
            let i = p.ctab_name_to_index(table, name);
            (i >= 0).then(|| p.ctab_annotation_at_index(table, i).ok())?
        };
        let (entorhinal, unknown) = (named(b"entorhinal"), named(b"unknown"));
        let colours = a.colours();
        let without = a.of.iter().any(|c| !colours.contains(c));
        let mistaken = entorhinal.is_none() && without && p.mode().reproduce();
        if entorhinal.is_none() && without {
            p.note(&FS_1549, "a parcellation without an entorhinal region: vertices without a region frozen as others are (reproduce: never)");
        }
        if unknown.is_none() {
            p.note(&FS_1550, "a parcellation without an unknown region: only vertices without a region are unknown");
        }
        Known {
            of: &a.of,
            colours,
            entorhinal,
            unknown,
            mistaken,
        }
    }

    fn is_entorhinal(&self, v: usize) -> bool {
        self.entorhinal == Some(self.of[v])
            || (self.mistaken && !self.colours.contains(&self.of[v]))
    }

    fn is_unknown(&self, v: usize) -> bool {
        self.unknown == Some(self.of[v]) || !self.colours.contains(&self.of[v])
    }
}

/// What the search along the midline leaves beside the still vertices.
#[derive(Clone, Debug, Default)]
pub(crate) struct Midline {
    /// The vertices that met a lesion, kept from one search to the next for those that are still.
    lesion: Vec<bool>,
}

impl Midline {
    /// The vertices beside the midline, which have no cortex to follow; `targets`: a vertex taken gets the volume's own intensity there as
    /// its target, though it may be let go again. `volume` is the targets' one.
    pub fn search<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &Shape,
        place: &Place,
        volume: (&Grid<T>, &Way),
        targets: &mut [Target],
    ) -> Result<Vec<usize>, Stop> {
        let n = s.vertices();
        self.lesion.resize(n, false);
        p.put_out(b"Entering: MRISripMidline(): inhibiting deformation at non-cortical midline structures...\n");
        let which = if place.kind == Kind::White { 1 } else { 2 };
        let with = i32::from(place.regions.is_some());
        p.put_out(format!("  which={which}, fix_mtl=0, using annot = {with}\n").as_bytes());
        let before = n - free(s).count();
        p.put_out(format!("#FML0# MRISripMidline(): nripped={before}\n").as_bytes());
        if p.env.get("SUBJECTS_DIR").is_none() {
            // (what the library's last look for a file left, whatever was read since: observed)
            p.errno = NO_ENTRY;
            let name = p.progname.clone();
            let m = [
                &name[..],
                b": no subject's directory specified in environment (SUBJECTS_DIR)",
            ]
            .concat();
            p.error_exit(codes::BAD_PARM, &m)?;
        }
        let known = place.regions.map(|a| Known::new(p, a));
        let mut marked: Vec<bool> = (0..n).map(|v| s.is_ripped(v)).collect();
        let met = filled_by(s.threads, n, 1024, |v| {
            let passed = s.is_ripped(v) || known.as_ref().is_some_and(|k| k.is_entorhinal(v));
            (!passed).then(|| beside(s, v, place))
        });
        for (v, met) in met.into_iter().enumerate() {
            let Some((taken, seen, lesion)) = met else {
                continue;
            };
            marked[v] = taken || seen;
            self.lesion[v] = lesion;
            if marked[v] {
                targets[v].distance = 0.0;
            }
            if taken {
                let q = volume.1.single([s.at[v][0], s.at[v][1], s.at[v][2]]);
                targets[v].value = volume.0.at(q.map(f64::from)) as f32;
            }
        }
        // small gaps closed: three times wider, three times narrower
        for grow in [true, true, true, false, false, false] {
            let was = std::mem::take(&mut marked);
            marked = filled_by(s.threads, n, 1024, |v| {
                let mut all = s.rings.within(v, 1).iter().map(|&w| was[w as usize]);
                if s.is_ripped(v) {
                    was[v]
                } else if grow {
                    was[v] || all.any(|m| m)
                } else {
                    was[v] && all.all(|m| m)
                }
            });
        }
        // small groups let go
        let mut seen = vec![false; n];
        let mut number = 0;
        for first in 0..n {
            if !marked[first] || seen[first] || s.is_ripped(first) {
                continue;
            }
            seen[first] = true;
            let mut group = vec![first as u32];
            let mut at = 0;
            while at < group.len() {
                for &w in s.rings.within(group[at] as usize, 1) {
                    let u = w as usize;
                    if marked[u] && !seen[u] && !s.is_ripped(u) {
                        seen[u] = true;
                        group.push(w);
                    }
                }
                at += 1;
            }
            group.sort_unstable();
            let area: f64 = group.iter().map(|&v| f64::from(s.area[v as usize])).sum();
            // (a group of less than 1 mm² is let alone, and has no number)
            if area < 1.0 {
                continue;
            }
            let this = number;
            number += 1;
            if group.len() < 5 {
                p.put_out(
                    format!(
                        "removing {} vertices from ripped group in thread:0\n",
                        group.len()
                    )
                    .as_bytes(),
                );
                for &v in &group {
                    marked[v as usize] = false;
                }
            }
            if let Some(known) = &known {
                // (those that met a lesion do not count as unknown, and stay marked)
                let is_unknown =
                    |&&v: &&u32| known.is_unknown(v as usize) && !self.lesion[v as usize];
                let unknown = group.iter().filter(is_unknown).count();
                let share = 100.0 * unknown as f64 / group.len() as f64;
                if share < UNKNOWN {
                    p.put_out(
                        format!(
                            "deleting segment {this} with {} points - only {}% unknown, v={first}\n",
                            group.len(),
                            text("%2.2f", share)
                        )
                        .as_bytes(),
                    );
                    for &v in &group {
                        marked[v as usize] &= self.lesion[v as usize];
                    }
                }
            }
        }
        let marks = marked.iter().filter(|m| **m).count();
        let lesions = self.lesion.iter().filter(|m| **m).count();
        p.put_out(
            format!(
                "#FML# MRISripMidline(): nmarked={marks}, nmarked2={lesions}, nripped={marks}\n"
            )
            .as_bytes(),
        );
        let found: Vec<usize> = (0..n).filter(|&v| marked[v] && !s.is_ripped(v)).collect();
        for &v in &found {
            targets[v].distance = 0.0;
        }
        Ok(found)
    }
}

/// Whether a vertex lies beside the midline (taken), or, of the white surface, has a lesion just below it (marked), and whether it met one.
fn beside(s: &Shape, v: usize, place: &Place) -> (bool, bool, bool) {
    let (side, seg) = (place.side, place.seg);
    let white = place.kind == Kind::White;
    let along = line(s, v);
    let steps = || (0..=4).map(|i| 0.5 * f64::from(i));
    let (mut taken, mut marked, mut lesion) = (false, false, false);
    // outwards
    for d in steps() {
        let l = seg.at(along(d));
        if d > 0.0 && tissue::is_cortex(l, side) {
            break;
        }
        // (81 and 82: hypointensities that do not count as lesions)
        let damaged = tissue::is_lesion(l, false) || matches!(l, 81 | 82);
        if tissue::is_midline(l, side, white) || (white && damaged) {
            taken = true;
        }
        lesion |= white && tissue::is_lesion(l, false);
    }
    // inwards: a lesion, or the side of the basal ganglia
    for d in steps().filter(|_| white) {
        let q = along(-d);
        let l = seg.at(q);
        if d < 1.0 && tissue::is_lesion(l, true) {
            marked = true;
            lesion = true;
        }
        if (tissue::is_putamen(l) || tissue::is_accumbens(l) || tissue::is_claustrum(l))
            && seg.border(q, l) == Some(0)
        {
            if tissue::is_accumbens(l) {
                marked = true;
            } else {
                taken = true;
            }
            break;
        }
    }
    // inwards: the midline
    for d in steps() {
        let l = seg.at(along(-d));
        if d < 1.1 && (tissue::is_white_matter(l, side) || tissue::is_cortex(l, side)) {
            break;
        }
        if d > 1.0 && tissue::is_lateral_ventricle(l) {
            break;
        }
        if tissue::is_midline(l, side, white) || (white && d < 1.1 && tissue::is_putamen(l)) {
            taken = true;
        }
    }
    if !white {
        return (taken, marked, lesion);
    }
    // the putamen above
    let p = s.at[v];
    let above = |d: f64| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2]) + d];
    let (mut putamen, mut near) = (0, false);
    for i in 0..=20 {
        let d = 0.5 * f64::from(i);
        if tissue::is_putamen(seg.at(above(d))) {
            putamen += 1;
            near |= d < 1.5;
        }
    }
    if near && 2 * putamen > 21 {
        let q = above(0.0);
        taken |= seg.border(q, seg.at(q)) == Some(1);
    }
    (taken, marked, lesion)
}
