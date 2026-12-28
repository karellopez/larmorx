// SPDX-License-Identifier: Apache-2.0
//! GCA morphs (§142, §144, §145, §150, §154, §157, §158): a grid of nodes over an atlas, each with its place there and
//! its place in an image. A morph is read ([`read`]), shown as a volume ([`frames`]), inverted ([`inverse`]), asked for a
//! point ([`sample`]), used to resample a volume ([`apply`]), written ([`write`]) and composed ([`join`]).
//! FS-851 to FS-856, FS-862, FS-875, FS-929 to FS-936.
//!
//! FreeSurfer keeps 264 bytes a node and computes every node's volumes six times over; here a node takes 41 bytes,
//! and the volumes are computed once a set of positions, only when something needs them.

mod apply;
mod frames;
mod inverse;
mod join;
mod read;
mod sample;
mod write;

use std::sync::{Mutex, PoisonError};

use larmorx_core::defects::{FS_852, FS_853};

use super::fstags::StoredGeom;
use super::pargz::on_threads;
use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::maths::matrix::Matrix;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::lta::init_vol_geom;
use crate::mri::{Mri, VolGeom, types};
use crate::process::{BUILD_ROOT, DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{add32, add64, div32, div64, mul32, mul64, narrow, sub32, sub64, widen};

/// The morph's types: RAS and voxels.
pub(super) const TYPE_RAS: i32 = 1;
pub(super) const TYPE_VOX: i32 = 2;
/// The nodes' validity.
pub(super) const VALID: u8 = 0;
pub(super) const AREA_INVALID: u8 = 1;
pub(super) const POSITION_INVALID: u8 = 2;
const EPSILON: f64 = f32::EPSILON as f64;

/// A GCA morph.
#[derive(Clone, Debug, PartialEq)]
pub struct GcaMorph {
    size: [usize; 3],
    /// The sizes as the file gives them (0 and below too).
    asked: [i32; 3],
    /// The atlas voxels from a node to the next.
    pub spacing: i32,
    pub exp_k: f64,
    /// The determinant of the affine transform the morph started from (1 when none is known).
    pub det: f64,
    /// 2: the positions are voxels of the image; 1: RAS.
    pub kind: i32,
    /// The image's and the atlas's geometries, their name fields as a file holds them.
    pub image: StoredGeom,
    pub atlas: StoredGeom,
    pub affine: Option<Matrix>,
    /// The nodes, x outermost: their places in the atlas, their places in the image, their validity.
    orig: Vec<[f32; 3]>,
    now: Vec<[f64; 3]>,
    invalid: Vec<u8>,
    labels: Option<Vec<i32>>,
    /// The nodes' integer coordinates as the file gives them, when they are not their places in the grid.
    coordinates: Option<Vec<[i32; 3]>>,
    /// The inverse: for each voxel of the image its place in the grid, one volume an axis.
    inverse: Option<Box<[Mri; 3]>>,
    original: Original,
    volumes: Volumes,
}

/// The nodes' original volumes: one for all, or each node's own, its next side's and its previous side's.
#[derive(Clone, Debug, PartialEq)]
enum Original {
    All(f32),
    Each(Box<[Vec<f32>; 3]>),
}

impl Original {
    /// Node `i`'s: its own (0), its next side's (1), its previous side's (2).
    #[inline]
    fn at(&self, which: usize, i: usize) -> f32 {
        match self {
            Original::All(v) => *v,
            Original::Each(v) => v[which][i],
        }
    }
}

/// The nodes' volumes, as far as something asked for them.
#[derive(Clone, Debug, PartialEq)]
enum Volumes {
    /// Those a reading leaves, not computed: the positions have not changed since.
    OfReading,
    /// 0 for every node, as a morph is made.
    Zero,
    Held(Areas),
}

/// The nodes' volumes: each one's own, towards the next nodes and towards the previous ones.
#[derive(Clone, Debug, PartialEq)]
struct Areas {
    area: Vec<f32>,
    next: Vec<f32>,
    previous: Vec<f32>,
}

impl Areas {
    fn zero(n: usize) -> Areas {
        Areas {
            area: vec![0.0; n],
            next: vec![0.0; n],
            previous: vec![0.0; n],
        }
    }
}

/// A node as FreeSurfer keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Its place in the image and in the atlas.
    pub now: [f64; 3],
    pub orig: [f64; 3],
    pub coordinates: [i32; 3],
    pub label: i32,
    /// 0 valid, 1 without a volume, 2 without a position.
    pub invalid: u8,
}

/// `(vj x vk) . vi` in single precision, in the original's order.
fn triple(vj: [f32; 3], vk: [f32; 3], vi: [f32; 3]) -> f32 {
    let [x1, y1, z1] = vj;
    let [x2, y2, z2] = vk;
    let [x3, y3, z3] = vi;
    let v = x3 * (y1 * z2 - z1 * y2) + y3 * (z1 * x2 - x1 * z2) + z3 * (x1 * y2 - y1 * x2);
    if !v.is_nan() {
        return v;
    }
    // which NaN it is, by x86-64's rules
    let a = mul32(x3, sub32(mul32(y1, z2), mul32(z1, y2)));
    let b = mul32(y3, sub32(mul32(z1, x2), mul32(x1, z2)));
    let c = mul32(z3, sub32(mul32(x1, y2), mul32(y1, x2)));
    add32(add32(a, b), c)
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| {
        let v = (a[k] - b[k]) as f32;
        if v.is_nan() {
            narrow(sub64(a[k], b[k]))
        } else {
            v
        }
    })
}

impl GcaMorph {
    fn new(asked: [i32; 3], spacing: i32) -> GcaMorph {
        let own = StoredGeom::from_vol_geom(&init_vol_geom());
        // a size of 0 or below makes no node
        let size = asked.map(|n| n.max(0) as usize);
        GcaMorph {
            size,
            asked,
            spacing,
            exp_k: 0.0,
            det: 1.0,
            kind: TYPE_VOX,
            image: own.clone(),
            atlas: own,
            affine: None,
            orig: Vec::new(),
            now: Vec::new(),
            invalid: Vec::new(),
            labels: None,
            coordinates: None,
            inverse: None,
            original: Original::All(0.0),
            volumes: Volumes::Zero,
        }
    }

    /// A morph in voxels of nodes given one by one (x outermost): where they start, where they are, their labels. Its
    /// geometries, its affine and its constants are the caller's to set.
    pub fn of_nodes(
        grid: [i32; 3],
        spacing: i32,
        orig: Vec<[f32; 3]>,
        now: Vec<[f64; 3]>,
        labels: Vec<i32>,
    ) -> GcaMorph {
        let mut g = GcaMorph::new(grid, spacing);
        let n = g.size.iter().product::<usize>();
        assert!(orig.len() == n && now.len() == n && labels.len() == n);
        (g.orig, g.now, g.labels) = (orig, now, Some(labels));
        g.invalid = vec![0; n];
        g
    }

    /// The grid's extent.
    pub fn grid(&self) -> [i32; 3] {
        self.asked
    }

    /// The count of nodes.
    pub fn len(&self) -> usize {
        self.now.len()
    }

    /// Whether the morph holds a label for each node.
    pub fn is_labelled(&self) -> bool {
        self.labels.is_some()
    }

    /// Whether the grid has no node.
    pub fn is_empty(&self) -> bool {
        self.now.is_empty()
    }

    /// Node `i`, the nodes counted with x outermost.
    pub fn node(&self, i: usize) -> Node {
        let [_, h, d] = self.size;
        Node {
            now: self.now[i],
            orig: self.orig[i].map(widen),
            coordinates: self.node_coordinates(i, [i / (h * d), i / d % h, i % d]),
            label: self.labels.as_ref().map_or(0, |l| l[i]),
            invalid: self.invalid[i],
        }
    }

    /// The inverse's three index volumes, when it was made.
    pub fn index(&self) -> Option<&[Mri; 3]> {
        self.inverse.as_deref()
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.size[1] + y) * self.size[2] + z
    }

    /// Node `i`'s integer coordinates, `p` its place.
    fn node_coordinates(&self, i: usize, p: [usize; 3]) -> [i32; 3] {
        self.coordinates
            .as_ref()
            .map_or(p.map(|c| c as i32), |c| c[i])
    }

    fn border(&self, p: [usize; 3]) -> bool {
        (0..3).any(|k| p[k] == 0 || p[k] + 1 == self.size[k])
    }

    /// Each node's number and place, in the file's order.
    fn walk(&self) -> impl Iterator<Item = (usize, [usize; 3])> + use<> {
        let [w, h, d] = self.size;
        (0..w * h * d).map(move |i| (i, [i / (h * d), i / d % h, i % d]))
    }

    /// The nodes' volumes at the positions `pos` (§142 item 7), over what `a` holds of them: one plane of x at a
    /// time, on any thread (a node reads its neighbours' positions only).
    fn areas(&mut self, pos: &(dyn Fn(usize) -> [f64; 3] + Sync), a: &mut Areas, threads: usize) {
        let [_, h, d] = self.size;
        let plane = h * d;
        if plane == 0 {
            return;
        }
        let mut alone = vec![false; self.invalid.len()];
        let planes = a
            .area
            .chunks_exact_mut(plane)
            .zip(a.next.chunks_exact_mut(plane))
            .zip(a.previous.chunks_exact_mut(plane))
            .zip(alone.chunks_exact_mut(plane))
            .enumerate();
        let left = Mutex::new(planes);
        let invalid = &self.invalid;
        on_threads(threads, &|| {
            loop {
                let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((x, (((area, next), previous), alone))) = next else {
                    return;
                };
                for k in 0..plane {
                    let i = x * plane + k;
                    if invalid[i] == POSITION_INVALID {
                        continue;
                    }
                    let v = self.sides(pos, i, [x, k / d, k % d]);
                    let (mut sum, mut count) = (0.0f32, 0);
                    for (v, to) in v.into_iter().zip([&mut next[k], &mut previous[k]]) {
                        match v {
                            Side::Border => *to = 0.0,
                            Side::Left => {}
                            Side::Volume(v) => {
                                *to = v;
                                sum = narrow(add64(widen(sum), widen(v)));
                                count += 1;
                            }
                        }
                    }
                    alone[k] = count == 0;
                    area[k] = if count == 0 {
                        0.0
                    } else {
                        div32(sum, count as f32)
                    };
                }
            }
        });
        for (v, alone) in self.invalid.iter_mut().zip(alone) {
            if alone {
                *v = AREA_INVALID;
            }
        }
    }

    /// A node's volumes towards the next nodes and towards the previous ones.
    fn sides(&self, pos: &dyn Fn(usize) -> [f64; 3], i: usize, p: [usize; 3]) -> [Side; 2] {
        let [_, h, d] = self.size;
        let steps = [h * d, d, 1];
        let usable = |n: usize| self.invalid[n] != POSITION_INVALID;
        let own = pos(i);
        let next = if (0..3).any(|k| p[k] + 1 == self.size[k]) {
            Side::Border
        } else if steps.iter().all(|s| usable(i + s)) {
            let [vi, vj, vk] = steps.map(|s| minus(pos(i + s), own));
            Side::Volume(triple(vj, vk, vi))
        } else {
            Side::Left
        };
        let previous = if p.contains(&0) {
            Side::Border
        } else if steps.iter().all(|s| usable(i - s)) {
            let vi = minus(own, pos(i - steps[0]));
            let vj = minus(pos(i - steps[1]), own);
            let vk = minus(pos(i - steps[2]), own);
            Side::Volume(triple(vj, vk, vi))
        } else {
            Side::Left
        };
        [next, previous]
    }

    /// The nodes' volumes at the original or the current positions, over those held.
    fn compute(&mut self, at_original: bool, threads: usize) {
        let Volumes::Held(mut a) = std::mem::replace(&mut self.volumes, Volumes::Zero) else {
            unreachable!("the volumes are held before they are computed");
        };
        let (orig, now) = (
            std::mem::take(&mut self.orig),
            std::mem::take(&mut self.now),
        );
        if at_original {
            self.areas(&|i| orig[i].map(widen), &mut a, threads);
        } else {
            self.areas(&|i| now[i], &mut a, threads);
        }
        (self.orig, self.now) = (orig, now);
        self.volumes = Volumes::Held(a);
    }

    /// The current and the original positions times a matrix, in single precision.
    fn move_through(&mut self, m: &Matrix) {
        let e: [[f32; 4]; 3] = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
        let point = |p: [f32; 3]| {
            e.map(|r| {
                // the float product's order of operands (`specs/freesurfer-maths.md` §16)
                let t = mul32(p[0], r[0]);
                let t = add32(mul32(p[1], r[1]), add32(0.0, t));
                let t = add32(mul32(p[2], r[2]), t);
                add32(t, mul32(1.0, r[3]))
            })
        };
        for p in &mut self.now {
            *p = point(p.map(narrow)).map(widen);
        }
        for p in &mut self.orig {
            *p = point(*p);
        }
    }

    /// The nodes that have no side to compute (item 7's last rule) made area-invalid, their volumes not computed.
    fn mark_alone(&mut self) {
        let [_, h, d] = self.size;
        let steps = [h * d, d, 1];
        let whole = !self.invalid.contains(&POSITION_INVALID);
        for (i, p) in self.walk() {
            if self.invalid[i] != VALID {
                continue;
            }
            let usable = |n: usize| whole || self.invalid[n] != POSITION_INVALID;
            let last = (0..3).any(|k| p[k] + 1 == self.size[k]);
            let first = p.contains(&0);
            let next = !last && steps.iter().all(|s| usable(i + s));
            let previous = !first && steps.iter().all(|s| usable(i - s));
            if !next && !previous {
                self.invalid[i] = AREA_INVALID;
            }
        }
    }
}

/// What one side of a node gives.
enum Side {
    /// The grid's border: 0.
    Border,
    /// A neighbour without a position: what was there stays.
    Left,
    Volume(f32),
}

impl Process {
    /// A morph read, its original volumes and its nodes' volumes as `GCAMread` leaves them (§142, items 5 to 7): the
    /// volumes themselves only when `needed`, the validity they give always.
    fn morph_settle(&mut self, g: &mut GcaMorph, needed: bool) {
        g.original = Original::All(0.0);
        g.volumes = Volumes::Zero;
        if g.det > 0.0 {
            let own = i64::from(g.spacing).pow(3) as f64;
            let wrapped = f64::from(g.spacing.wrapping_mul(g.spacing).wrapping_mul(g.spacing));
            let mut cube = own;
            if own != wrapped {
                if self.mode().reproduce() {
                    self.note(
                        &FS_853,
                        "the spacing's cube computed in 32 bits, which wrap, as in FreeSurfer",
                    );
                    cube = wrapped;
                } else {
                    self.note(
                        &FS_853,
                        "the spacing's cube exact (FreeSurfer's wraps in 32 bits)",
                    );
                }
            }
            let area = div64(cube, g.det);
            let mut b = b"setting orig areas to linear transform determinant scaled ".to_vec();
            b.extend_from_slice(&sprintf_f64(b"%2.2f", area));
            b.push(b'\n');
            self.put_out(&b);
            g.original = Original::All(narrow(area));
        }
        let shown = self.env.is_set("SHOW_NEG");
        self.morph_original(g, needed, shown);
        let needed = matches!(g.volumes, Volumes::Held(_));
        // once more at the same positions, which gives the same volumes: only its lines are wanted
        self.morph_metric(g, false, needed && shown, shown);
        if !matches!(g.volumes, Volumes::Held(_)) {
            g.volumes = Volumes::OfReading;
        }
    }

    /// The nodes' volumes held, as the last computation left them.
    fn morph_volumes(&mut self, g: &mut GcaMorph) {
        match g.volumes {
            Volumes::Held(_) => {}
            Volumes::Zero => g.volumes = Volumes::Held(Areas::zero(g.len())),
            Volumes::OfReading => {
                g.volumes = Volumes::Held(Areas::zero(g.len()));
                let threads = self.io.threads;
                if g.invalid.contains(&POSITION_INVALID) {
                    g.compute(true, threads);
                }
                g.compute(false, threads);
            }
        }
    }

    /// The metric properties (item 7) at the original or the current positions.
    fn morph_metric(&mut self, g: &mut GcaMorph, at_original: bool, needed: bool, shown: bool) {
        if g.size[0] < 4 && !self.io.morph_said {
            self.io.morph_said = true;
            let t = format!(
                "{BUILD_ROOT}/utils/gcamorph.cpp:3513 width:{} too small for parallelism\n",
                g.size[0]
            );
            self.put_err(t.as_bytes());
        }
        if !needed {
            g.mark_alone();
            return;
        }
        g.compute(at_original, self.io.threads);
        if shown {
            self.morph_negatives(g);
        }
    }

    /// `SHOW_NEG`'s lines: the valid nodes whose volume turned negative (FS-852: in the nodes' order).
    fn morph_negatives(&mut self, g: &GcaMorph) {
        let Volumes::Held(a) = &g.volumes else { return };
        let mut b = Vec::new();
        let [_, h, d] = g.size;
        let steps = [h * d, d, 1];
        for (i, p) in g.walk() {
            if g.invalid[i] != VALID
                || g.original.at(0, i).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            {
                continue;
            }
            let usable = |n: usize| g.invalid[n] != POSITION_INVALID;
            let next = (0..3).all(|k| p[k] + 1 < g.size[k]) && steps.iter().all(|s| usable(i + s));
            let previous = !p.contains(&0) && steps.iter().all(|s| usable(i - s));
            if (next && a.next[i] <= 0.0) || (previous && a.previous[i] <= 0.0) {
                let label = g.labels.as_ref().map_or(0, |l| l[i]);
                let name = crate::volume::cma_names::cma_label_to_name(label);
                b.extend_from_slice(
                    format!(
                        "node ({}, {}, {}), label {name} ({label}) - NEGATIVE!\n",
                        p[0], p[1], p[2]
                    )
                    .as_bytes(),
                );
            }
        }
        if !b.is_empty() {
            self.note(
                &FS_852,
                "the nodes turned negative named in the order x, y, z (FreeSurfer: its threads' order)",
            );
            self.put_out(&b);
        }
    }

    /// The original properties (item 6).
    fn morph_original(&mut self, g: &mut GcaMorph, needed: bool, shown: bool) {
        // the volumes at the original positions stay only where the determinant is 0, or beside a node without
        // a position
        let singular = g.det.abs() < EPSILON;
        let needed = needed || shown || singular;
        if needed {
            self.morph_volumes(g);
        }
        let kept = shown || singular || g.invalid.contains(&POSITION_INVALID);
        for _ in 0..if shown { 2 } else { 1 } {
            self.morph_metric(g, true, needed && kept, shown);
        }
        if singular && let Volumes::Held(a) = &g.volumes {
            g.original = Original::Each(Box::new([
                a.area.clone(),
                a.next.clone(),
                a.previous.clone(),
            ]));
        }
        let no_volume = |o: f32| widen(o).abs() < EPSILON || o < 0.0;
        if !matches!(g.original, Original::All(o) if !no_volume(o)) {
            for (i, v) in g.invalid.iter_mut().enumerate() {
                if *v == VALID && no_volume(g.original.at(0, i)) {
                    *v = AREA_INVALID;
                }
            }
        }
        self.morph_metric(g, false, needed, shown);
    }

    /// A RAS morph's positions taken to the image's voxels (item 8), as FreeSurfer takes them: through the image's
    /// voxel-to-RAS matrix.
    fn morph_to_voxels(&mut self, g: &mut GcaMorph) {
        let m = self.vg_vox2ras_base(&g.image.to_vol_geom(), 0);
        if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            self.put_out(b"ras 2 vox matrix:\n");
            self.matrix_print(Some(false), Some(&m), 5);
        }
        g.move_through(&m);
        self.morph_in_voxels(g);
    }

    /// What follows the positions taken to voxels: the nodes without a volume valid again, the original properties.
    fn morph_in_voxels(&mut self, g: &mut GcaMorph) {
        for v in g.invalid.iter_mut().filter(|v| **v == AREA_INVALID) {
            *v = VALID;
        }
        let shown = self.env.is_set("SHOW_NEG");
        self.morph_original(g, matches!(g.volumes, Volumes::Held(_)), shown);
        g.kind = TYPE_VOX;
    }

    /// `TransformRas2Vox` of a morph (§154, item 2): whatever its type says, its positions through the source's
    /// RAS-to-voxel matrix, whose geometry becomes the image's; without a source as [`Process::morph_to_voxels`].
    pub(super) fn morph_ras_to_vox(
        &mut self,
        g: &mut GcaMorph,
        src: Option<&Mri>,
    ) -> Result<(), Stop> {
        // (the volumes beside a node without a position stay what they were)
        self.morph_volumes(g);
        let Some(src) = src else {
            self.morph_to_voxels(g);
            return Ok(());
        };
        let m = self.extract_r_to_i(&src.geom)?;
        if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            self.put_out(b"ras 2 vox matrix:\n");
            self.matrix_print(Some(false), m.as_ref(), 5);
        }
        match &m {
            Some(m) => g.move_through(m),
            None if g.is_empty() => {}
            None => {
                // a geometry without an inverse: the product's own end, at the first node
                let v = Matrix::zeros(4, 1, crate::maths::matrix::MATRIX_REAL);
                self.matrix_multiply(None, Some(&v), None)?;
            }
        }
        self.morph_in_voxels(g);
        g.image.take(&src.geom, 1);
        Ok(())
    }

    /// `TransformVox2Ras` of a morph (§154, item 3).
    pub(super) fn morph_vox_to_ras(&mut self, g: &mut GcaMorph) -> Result<(), Stop> {
        if g.kind == TYPE_RAS {
            return Ok(());
        }
        self.morph_volumes(g);
        let m = self.extract_i_to_r(&g.image.to_vol_geom())?;
        if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            self.put_out(b"vox 2 ras matrix:\n");
            self.matrix_print(Some(false), Some(&m), 5);
        }
        g.move_through(&m);
        g.kind = TYPE_RAS;
        Ok(())
    }

    /// `GCAMcopy` (§150, item 2): FS-875, FreeSurfer's copy holds neither the inverse nor the affine.
    pub(super) fn morph_copy(&mut self, g: &GcaMorph) -> GcaMorph {
        let mut c = g.clone();
        // (assigned onto a new morph's geometries: the bytes after a name are those of its first name)
        let own = StoredGeom::from_vol_geom(&init_vol_geom());
        (c.image, c.atlas) = (own.clone(), own);
        c.image.assign(&g.image);
        c.atlas.assign(&g.atlas);
        if g.inverse.is_some() || g.affine.is_some() {
            let what = "a morph's copy";
            if self.mode().reproduce() {
                self.note(
                    &larmorx_core::defects::FS_875,
                    format!("{what} without its inverse and its affine, as in FreeSurfer"),
                );
                (c.inverse, c.affine) = (None, None);
            } else {
                self.note(
                    &larmorx_core::defects::FS_875,
                    format!("{what} with its inverse and its affine (FreeSurfer leaves them out)"),
                );
            }
        }
        c
    }
}
