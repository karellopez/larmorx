// SPDX-License-Identifier: Apache-2.0
//! The label of the cortex (`specs/mri_label2label.md` §6.2, §7.1): the vertices of a surface that a segmentation does not take for the
//! medial wall.
//!
//! FreeSurfer looks at 1,331 voxels for each vertex to know whether cortex is near. Here the cortex's voxels are spread by five voxels once, a row of
//! voxels at a time, and a vertex asks for one bit.

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{FS_1451, FS_1452, FS_1455};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::{Mesh, Surface};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::bits::Bits;
use crate::on_surface::{self, Around};

const LEFT: usize = 0;
const VENTRICLE: [i32; 2] = [4, 43];
const THALAMUS: [i32; 2] = [10, 49];
const CORTEX: [i32; 2] = [3, 42];
const WHITE: [i32; 2] = [2, 41];
const PUTAMEN: [i32; 2] = [12, 51];
const HIPPOCAMPUS_AMYGDALA: [i32; 4] = [17, 53, 18, 54];
const ACCUMBENS: [i32; 2] = [26, 58];
const LESION: [i32; 2] = [25, 57];
/// Ventricles (the inferior horns too: observed), caudate, pallidum, corpus callosum, thalamus, brain stem, ventral diencephalon.
const WALL: [i32; 19] = [
    4, 43, 5, 44, 14, 11, 50, 13, 52, 251, 252, 253, 254, 255, 10, 49, 16, 28, 60,
];

/// The labels of a segmentation's voxels, and those that a ventricle lost.
struct Labels<'a> {
    m: &'a Mri,
    dims: [usize; 3],
    bytes: &'a [u8],
    /// For each side, the slices at the ventricle's end.
    lost: [[i32; 2]; 2],
}

/// `nint`.
fn nint(v: f64) -> i32 {
    (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32
}

impl Labels<'_> {
    fn raw(&self, at: usize) -> i32 {
        let b = self.bytes;
        let four = |k: usize| [b[k], b[k + 1], b[k + 2], b[k + 3]];
        match self.m.kind {
            types::UCHAR => b[at].into(),
            types::SHORT => i16::from_le_bytes([b[2 * at], b[2 * at + 1]]).into(),
            types::USHRT => u16::from_le_bytes([b[2 * at], b[2 * at + 1]]).into(),
            types::INT => i32::from_le_bytes(four(4 * at)),
            types::FLOAT => nint(f32::from_le_bytes(four(4 * at)).into()),
            _ => 0,
        }
    }

    /// A label without its fraction, as the ventricles are looked for.
    fn cut(&self, at: usize) -> i32 {
        match self.m.kind {
            types::FLOAT => self
                .bytes
                .as_chunks::<4>()
                .0
                .get(at)
                .map_or(0, |&b| f32::from_le_bytes(b) as i32),
            _ => self.raw(at),
        }
    }

    fn of(&self, x: usize, y: usize, z: usize) -> i32 {
        let at = (z * self.dims[1] + y) * self.dims[0] + x;
        let v = self.raw(at);
        let side = VENTRICLE.iter().position(|&l| l == self.cut(at));
        if side.is_some_and(|s| (self.lost[s][0]..=self.lost[s][1]).contains(&(z as i32))) {
            0
        } else {
            v
        }
    }

    /// The label of the voxel nearest to a place, 0 outside the volume.
    fn near(&self, place: [f32; 3]) -> i32 {
        let v = place.map(|c| nint(c.into()));
        let inside = (0..3).all(|k| v[k] >= 0 && v[k] < self.dims[k] as i32);
        if inside {
            self.of(v[0] as usize, v[1] as usize, v[2] as usize)
        } else {
            0
        }
    }

    /// One look at every voxel: those of the cortex, those of the thalamus, and each lateral ventricle's last slice.
    fn marked(&self) -> ([Bits; 2], [Option<i32>; 2]) {
        const CORTEX_BIT: u8 = 1;
        const THALAMUS_BIT: u8 = 2;
        let what = |l: i32| {
            u8::from(CORTEX.contains(&l)) * CORTEX_BIT
                + u8::from(THALAMUS.contains(&l)) * THALAMUS_BIT
        };
        let of_byte: [u8; 256] = std::array::from_fn(|l| what(l as i32));
        let ventricle: [u8; 256] = std::array::from_fn(|l| {
            (0..2)
                .map(|k| u8::from(VENTRICLE[k] == l as i32) << k)
                .sum()
        });
        let mut marks = [Bits::new(self.dims, false), Bits::new(self.dims, false)];
        let mut ends = [None; 2];
        let [w, h, d] = self.dims;
        let mut row = vec![[0u8; 2]; w];
        for z in 0..d {
            let mut met = 0;
            for y in 0..h {
                let at = (z * h + y) * w;
                if self.m.kind == types::UCHAR {
                    for (to, &l) in row.iter_mut().zip(&self.bytes[at..at + w]) {
                        *to = [of_byte[l as usize], ventricle[l as usize]];
                    }
                } else {
                    for (x, to) in row.iter_mut().enumerate() {
                        let cut =
                            u8::try_from(self.cut(at + x)).map_or(0, |l| ventricle[l as usize]);
                        *to = [what(self.raw(at + x)), cut];
                    }
                }
                for (k, part) in row.chunks(64).enumerate() {
                    let mut words = [0u64; 2];
                    for (x, &[kind, side]) in part.iter().enumerate() {
                        words[0] |= u64::from(kind & CORTEX_BIT) << x;
                        words[1] |= u64::from(kind >> 1) << x;
                        met |= side;
                    }
                    for (m, word) in marks.iter_mut().zip(words) {
                        m.data[(z * h + y) * m.words + k] = word;
                    }
                }
            }
            for (k, end) in ends.iter_mut().enumerate() {
                if met >> k & 1 == 1 {
                    *end = Some(z as i32);
                }
            }
        }
        (marks, ends)
    }

    /// How many voxels of each label lie within `by` voxels along every axis (a voxel beyond the volume is its edge's).
    fn count(&self, labels: [i32; 2], at: [i32; 3], by: i32) -> [i32; 2] {
        let mut n = [0; 2];
        let edge = |v: i32, k: usize| v.clamp(0, self.dims[k] as i32 - 1) as usize;
        for z in at[2] - by..=at[2] + by {
            for y in at[1] - by..=at[1] + by {
                for x in at[0] - by..=at[0] + by {
                    let l = self.of(edge(x, 0), edge(y, 1), edge(z, 2));
                    for (n, want) in n.iter_mut().zip(labels) {
                        *n += i32::from(l == want);
                    }
                }
            }
        }
        n
    }
}

/// `--label-cortex surf aseg keep label [entowm]`.
pub(super) fn run(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [surface, aseg, keep, out, more @ ..] = args else {
        p.put_out(b"ERROR: when using --label-cortex, the usage is:\n  --label-cortex surf aseg KeepHipAmyg01 outlabel <entowm.mgz>\n");
        return Ok(1);
    };
    let Some(s) = mris_read(p, surface, true)? else {
        return Ok(1);
    };
    let Some(mut aseg) = p.read_volume(aseg, ftype::UNKNOWN, true)? else {
        return Ok(1);
    };
    let keep = match sscanf_i32(keep) {
        Some(k) => k,
        None if p.mode().reproduce() => {
            p.note(&FS_1455, "0");
            0
        }
        None => {
            p.note(&FS_1455, "an error");
            p.put_err(
                &[
                    b"ERROR: --label-cortex: KeepHipAmyg01 '",
                    &keep[..],
                    b"' is not a number\n",
                ]
                .concat(),
            );
            return Ok(1);
        }
    };
    if let Some(file) = more.first() {
        p.put_out(&[b"Reading in entowm seg ", &file[..], b"\n"].concat());
        let Some(ento) = p.read_volume(file, ftype::UNKNOWN, true)? else {
            return Ok(1);
        };
        p.mri_fix_ento_wm(&mut aseg, &ento, 3, WHITE[0].into(), WHITE[1].into(), 0)?;
    }
    let threads = p.io_threads();
    let shape = on_surface::measured(p, &s, threads)?;
    let mut label = cortex(p, &s, &shape, &mut aseg, keep != 0)?;
    let around = Around::of(&s);
    around.erode(p, &mut label, 4)?;
    around.dilate(p, &mut label, 4)?;
    let Some(kept) = largest(&s.mesh, &shape.area, &label, 1.0) else {
        return Err(none(p, &FS_1452, "no cortex segment of area 1 or more"));
    };
    let mut written = p.label_alloc(kept.len() as i32, Some(&label.subject), None)?;
    written.n_points = kept.len() as i32;
    written.places = points(&s, kept.into_iter());
    p.label_write(&written, out)
}

/// A point through a matrix, in single precision.
fn through(m: &Matrix) -> impl Fn([f64; 3]) -> [f32; 3] + use<> {
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    move |at| {
        let [x, y, z] = at.map(|c| c as f32);
        rows.map(|r| 0.0 + r[0] * x + r[1] * y + r[2] * z + r[3])
    }
}

/// FS-1451, FS-1452: no cortex left.
fn none(p: &mut Process, d: &'static larmorx_core::defects::Defect, what: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(d, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(d, "an error");
    p.error(format!("MRIScortexLabelDECC: {what}").as_bytes());
    Stop::Exit(1)
}

fn points(s: &Surface, vertices: impl Iterator<Item = u32>) -> Vec<LabelPoint> {
    vertices
        .map(|v| {
            let [x, y, z] = s.position.at(v as usize);
            LabelPoint {
                vno: v as i32,
                x,
                y,
                z,
                ..LabelPoint::default()
            }
        })
        .collect()
}

/// `MRIScortexLabel`: the vertices that are cortex.
fn cortex(
    p: &mut Process,
    s: &Surface,
    shape: &Shape,
    aseg: &mut Mri,
    keep: bool,
) -> Result<Label, Stop> {
    let accumbens = p
        .env
        .get("FS_NUCACC_IS_MEDIAL_WALL")
        .and_then(sscanf_i32)
        .unwrap_or(0);
    p.put_out(
        format!(
            " Generating cortex label... RemoveHipAmgy={}\n NucAccIsMedialWall={accumbens}\n mris->useRealRAS={}\n",
            i32::from(keep),
            s.real_ras
        )
        .as_bytes(),
    );
    let m: Matrix = if s.real_ras != 0 {
        let to_ras = p.vox2ras_scanner(&aseg.geom, 0, false)?;
        p.inverse_of(&to_ras)?
    } else {
        p.voxel_from_surface_ras(&mut aseg.geom)?
    }
    .ok_or(Stop::Exit(1))?;
    let place = through(&m);
    // a vertex's own voxel is found another way: by the geometry of the volume that the surface was made from
    let own = {
        let from = if s.geometry.valid != 0 {
            s.geometry.clone()
        } else {
            aseg.geom.clone()
        };
        let to_scanner = p.vg_tkreg_to_ras(&from)?;
        let to_ras = p.vox2ras_scanner(&aseg.geom, 0, false)?;
        let to_voxels = p.inverse_of(&to_ras)?;
        match p.matrix_multiply(to_voxels.as_ref(), to_scanner.as_ref(), None)? {
            Returned::New(m) => through(&m),
            _ => return Err(Stop::Exit(1)),
        }
    };
    let g = &aseg.geom;
    let dims = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let mut labels = Labels {
        m: aseg,
        dims,
        bytes: aseg.voxels.as_deref().unwrap_or_default(),
        lost: [[1, 0]; 2],
    };
    let ([mut near_cortex, mut near_thalamus], ends) = labels.marked();
    // the last four slices of each ventricle
    labels.lost = ends.map(|e| e.map_or([1, 0], |last| [last - 3, last]));
    near_cortex.spread(5);
    near_thalamus.spread(2);

    let n = s.position.len();
    // (a volume of no voxels has cortex nowhere)
    let empty = dims.contains(&0);
    let mut is_cortex = vec![!empty; n];
    let mut lesion = vec![false; n];
    for v in (0..n).filter(|_| !empty) {
        let at = s.position.at(v).map(f64::from);
        let normal = shape.normal[v];
        let mut base = 0;
        for step in 0..5 {
            let d = f64::from(step) * 0.5;
            let q = [0, 1, 2].map(|k| at[k] + d * f64::from(normal[k]));
            let l = labels.near(place(q));
            if step == 0 {
                base = l;
            }
            let other_white = WHITE.contains(&l) && WHITE.contains(&base) && l != base;
            if WALL.contains(&l)
                || (!keep && HIPPOCAMPUS_AMYGDALA.contains(&l))
                || (accumbens != 0 && ACCUMBENS.contains(&l))
                || other_white
            {
                is_cortex[v] = false;
            }
            if LESION.contains(&l) {
                is_cortex[v] = false;
                lesion[v] = true;
            }
        }
        let voxel = own(at);
        let there = voxel.map(|c| nint(c.into()));
        let inside = |v: [i32; 3]| [0, 1, 2].map(|k| v[k].clamp(0, dims[k] as i32 - 1) as usize);
        let [x, y, z] = inside(there);
        if near_thalamus.has(x, y, z) {
            let [left, right] = labels.count(THALAMUS, there, 2);
            let side = if left >= right { LEFT } else { 1 };
            if labels.count([VENTRICLE[side], -1], there, 2)[0] > 0 {
                is_cortex[v] = false;
            }
        }
        // putamen above
        let mut above = 0;
        let mut first = f64::INFINITY;
        for step in 0..21 {
            let d = f64::from(step) * 0.5;
            let l = labels.near(place([at[0], at[1], at[2] + d]));
            if PUTAMEN.contains(&l) {
                above += 1;
                first = first.min(d);
            }
        }
        if above > 10 && first < 1.5 {
            is_cortex[v] = false;
        }
        if is_cortex[v] {
            let [x, y, z] = inside(voxel.map(|c| c as i32));
            is_cortex[v] = near_cortex.has(x, y, z);
        }
    }
    // the other vertices, a ring more and a ring less: small holes in them closed
    let mesh = &s.mesh;
    let not: Vec<bool> = is_cortex.iter().map(|c| !c).collect();
    let any = |marks: &[bool], v: usize, want: bool| {
        mesh.neighbours()
            .of(v)
            .iter()
            .any(|&u| marks[u as usize] == want)
    };
    let wide: Vec<bool> = (0..n).map(|v| not[v] || any(&not, v, true)).collect();
    let mut not: Vec<bool> = (0..n).map(|v| wide[v] && !any(&wide, v, false)).collect();
    let segments = connected(mesh, &not);
    p.put_out(format!("{} non-cortical segments detected\n", segments.len()).as_bytes());
    let most = segments.iter().map(Vec::len).max().unwrap_or(0);
    // (the size that FreeSurfer begins with is -1, and stays without a segment)
    let shown = if segments.is_empty() { -1 } else { most as i64 };
    p.put_out(format!("only using segment with {shown} vertices\n").as_bytes());
    for (k, list) in segments.iter().enumerate() {
        if list.len() < most {
            p.put_out(format!("erasing segment {k} (vno[0] = {})\n", list[0]).as_bytes());
            for &v in list {
                if !lesion[v as usize] {
                    not[v as usize] = false;
                }
            }
        }
    }
    let left = (0..n as u32).filter(|&v| !not[v as usize]);
    let places = points(s, left);
    if places.is_empty() {
        return Err(none(p, &FS_1451, "no vertex of the surface is cortex"));
    }
    let mut label = p.label_alloc(places.len() as i32, None, None)?;
    label.n_points = places.len() as i32;
    label.places = places;
    let _ = codes::NONE;
    Ok(label)
}

/// The connected pieces of the marked vertices, by their first vertex; each piece's vertices from the first on, a ring after the other.
pub(super) fn connected(mesh: &Mesh, marks: &[bool]) -> Vec<Vec<u32>> {
    let mut seen = vec![false; marks.len()];
    let mut out = Vec::new();
    for v in 0..marks.len() {
        if !marks[v] || seen[v] {
            continue;
        }
        let mut list = vec![v as u32];
        seen[v] = true;
        let mut at = 0;
        while at < list.len() {
            for &u in mesh.neighbours().of(list[at] as usize) {
                if marks[u as usize] && !seen[u as usize] {
                    seen[u as usize] = true;
                    list.push(u);
                }
            }
            at += 1;
        }
        out.push(list);
    }
    out
}

/// The label's vertices, in order, without its connected pieces of `least` mm² or more but the one with the most vertices (a smaller piece is not
/// looked at and stays); none when no piece has that area.
fn largest(mesh: &Mesh, area: &[f32], label: &Label, least: f32) -> Option<Vec<u32>> {
    let mut marks = vec![false; area.len()];
    for q in label.points().iter().filter(|q| q.deleted == 0) {
        if let Some(m) = usize::try_from(q.vno).ok().and_then(|v| marks.get_mut(v)) {
            *m = true;
        }
    }
    let mut kept: Vec<u32> = Vec::new();
    let mut most: Option<Vec<u32>> = None;
    for mut list in connected(mesh, &marks) {
        list.sort_unstable();
        let a: f32 = list.iter().map(|&v| area[v as usize]).sum();
        if a < least {
            kept.append(&mut list);
        } else if most.as_ref().is_none_or(|m| list.len() > m.len()) {
            most = Some(list);
        }
    }
    kept.append(&mut most?);
    kept.sort_unstable();
    Some(kept)
}
