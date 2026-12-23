// SPDX-License-Identifier: Apache-2.0
//! The edits that are programs of their own too (`specs/mri_edit_wm_with_aseg.md` §1, §3.4 to §3.9): the
//! subcortical mass, the entorhinal white matter, the junction of the amygdala with the cortex; and the
//! edits kept, one hemisphere, the medial structures, the lesions.

use larmorx_core::defects::FS_514;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::volume::{Dst, cma};
use larmorx_fs_core::{Process, Stop};

use super::extents;
use super::head::{AMYGDALA, CORTEX, HIPPOCAMPUS, INF_VENTRICLE, Labels, WHITE};
use super::white::FILLED;
use super::{PROGRAM, Sides};
use crate::bits::{Bits, plus};
use crate::input::{Reader, to_int};
use crate::text::doubles;
use crate::voxels::{Reading, encode, to_byte};

/// The bytes of a volume's first frame.
fn first_frame(m: &mut Mri) -> &mut [u8] {
    let bytes = m.vox_per_vol as usize * m.bytes_per_vox as usize;
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    let bytes = bytes.min(voxels.len());
    &mut voxels[..bytes]
}

/// `FixSubCortMassHA`: the subcortical mass without the amygdala, the inferior lateral ventricle and the
/// hippocampus further than `n` voxels from white matter, cortex and unknown.
pub fn subcortical_mass(
    p: &mut Process,
    mass: &mut Mri,
    labels: &Labels,
    n: i32,
) -> Result<(), Stop> {
    p.put_out(format!("Dilating {n} voxels in 3d\n").as_bytes());
    let named: Vec<u8> = (1..=255)
        .filter(|l| !(WHITE.contains(l) || CORTEX.contains(l)))
        .collect();
    let out = [AMYGDALA, INF_VENTRICLE].concat();
    let [others, out, hippocampus]: [Bits; 3] = labels.sets([&named, &out, &HIPPOCAMPUS]);
    let near = others.others().near(n.max(0) as usize);
    let size = mass.bytes_per_vox as usize;
    let same = extents(mass) == labels.size;
    let [w, h, _] = labels.size.map(|n| n as usize);
    let far = hippocampus.places().filter(|&k| !near.has(at(k, w, h)));
    for k in out.places().chain(far) {
        if same {
            first_frame(mass)[k * size..][..size].fill(0);
        } else {
            let [x, y, z] = at(k, w, h);
            p.mri_set_vox_val(mass, x, y, z, 0, 0.0, 0)?;
        }
    }
    Ok(())
}

fn at(k: usize, w: usize, h: usize) -> [i32; 3] {
    [k % w, k / w % h, k / w / h].map(|n| n as i32)
}

/// The voxels of 255, then those of 1, of the file `name` copied into the white matter; false after the
/// message when it cannot be read.
pub fn keep_edits(p: &mut Process, wm: &mut Mri, name: &[u8]) -> Result<bool, Stop> {
    let Some(mut kept) = Reader::default().read_named(p, name)? else {
        let text = [
            PROGRAM.as_bytes(),
            b": could not read file ",
            name,
            b" to preserve edits",
        ];
        p.error_printf(codes::NO_FILE, &text.concat());
        return Ok(false);
    };
    if kept.kind == types::UCHAR && extents(&kept) == extents(wm) {
        for (to, &v) in first_frame(wm)
            .iter_mut()
            .zip(first_frame(&mut kept).iter())
        {
            *to = if v == 255 || v == 1 { v } else { *to };
        }
        return Ok(true);
    }
    for edit in [255, 1] {
        p.mri_copy_label(&mut kept, Dst::Given(wm), edit)?;
    }
    Ok(true)
}

/// Each voxel of the white matter by its label: the value that `of` gives, if any.
fn by_label(p: &mut Process, wm: &mut Mri, labels: &Labels, of: impl Fn(u8) -> Option<u8>) {
    let table: Vec<Option<u8>> = (0..=255).map(of).collect();
    if extents(wm) == labels.size {
        for (v, &l) in first_frame(wm).iter_mut().zip(labels.codes()) {
            *v = table[usize::from(l)].unwrap_or(*v);
        }
        return;
    }
    let [w, h, _] = extents(wm).map(|n| n as usize);
    for k in 0..wm.vox_per_vol as usize {
        if let Some(v) = table[usize::from(labels.at(p, at(k, w, h)))] {
            first_frame(wm)[k] = v;
        }
    }
}

/// `-lh`, `-rh`: the other hemisphere's labels taken out.
pub fn one_hemisphere(p: &mut Process, wm: &mut Mri, labels: &Labels, only: [bool; 2]) {
    if only != [false; 2] {
        by_label(p, wm, labels, |l| {
            let l = f64::from(l);
            let out = only[0] && cma::is_rh_class(l) || only[1] && cma::is_lh_class(l);
            out.then_some(0)
        });
    }
}

/// `-keep-hailvcp`: the medial structures' labels set to a value for each side.
pub fn medial_structures(p: &mut Process, wm: &mut Mri, labels: &Labels, sides: Sides) {
    let values = sides.map(|v| to_byte(narrow(v)));
    by_label(p, wm, labels, |l| match l {
        17 | 18 | 5 | 31 => Some(values[0]),
        53 | 54 | 44 | 63 => Some(values[1]),
        _ => None,
    });
}

/// `-wmsa`: a file's lesions turned on.
pub fn lesions(p: &mut Process, wm: &mut Mri, from: &Mri) -> Result<(), Stop> {
    let is_lesion = |l: i32| matches!(l, 77 | 78 | 79 | 99);
    if extents(wm) == extents(from) {
        let from = Reading::of(p, from, 0)?;
        let mut values = [0f32; 1024];
        for (piece, to) in first_frame(wm).chunks_mut(1024).enumerate() {
            let values = &mut values[..to.len()];
            from.read(piece * 1024, values);
            for (to, &v) in to.iter_mut().zip(values.iter()) {
                *to = if is_lesion(v as i32) { FILLED } else { *to };
            }
        }
        return Ok(());
    }
    let [w, h, _] = extents(wm).map(|n| n as usize);
    for k in 0..wm.vox_per_vol as usize {
        let [x, y, z] = at(k, w, h);
        let v = p.mri_get_vox_val(from, x, y, z, 0, 0)?;
        if is_lesion(to_int(p, f64::from(v))) {
            first_frame(wm)[k] = FILLED;
        }
    }
    Ok(())
}

/// `MRIfixEntoWM`: the voxels of the entorhinal white matter's labels set to a value for each side.
pub fn entorhinal(
    p: &mut Process,
    m: &mut Mri,
    labels: &Mri,
    level: i32,
    sides: Sides,
) -> Result<(), Stop> {
    let values = sides.map(|v| encode(m.kind, narrow(v)));
    let (true, [Some(left), Some(right)]) = (extents(m) == extents(labels), values) else {
        p.mri_fix_ento_wm(m, labels, level, sides[0], sides[1], 0)?;
        return Ok(());
    };
    fixing(p, level, sides);
    let from = Reading::of(p, labels, 0)?;
    let size = m.bytes_per_vox as usize;
    let (first, second) = (level == 1 || level == 3, level == 2 || level == 3);
    let mut count = 0;
    let mut values = [0f32; 1024];
    let bytes = first_frame(m);
    let whole = bytes.len() / size;
    for start in (0..whole).step_by(1024) {
        let values = &mut values[..(whole - start).min(1024)];
        from.read(start, values);
        if !values.iter().fold(false, |any, &v| any | (v >= 3006.0)) {
            continue;
        }
        for (k, &v) in values.iter().enumerate() {
            let to = match v as i32 {
                3006 if first => left,
                4006 if first => right,
                3201 if second => left,
                4201 if second => right,
                _ => continue,
            };
            bytes[(start + k) * size..][..size].copy_from_slice(&to[..size]);
            count += 1;
        }
    }
    fixed(p, count);
    Ok(())
}

fn fixing(p: &mut Process, level: i32, sides: Sides) {
    let line = format!("MRIfixEntoWM(): %g %g Level={level}\n");
    p.put_out(&doubles(&line, &sides));
}

fn fixed(p: &mut Process, count: usize) {
    p.put_out(format!("MRIfixEntoWM(): nchanged = {count}\n").as_bytes());
}

/// The labels of the junction, left and right.
const JUNCTION: [i32; 2] = [7030, 7031];
const NAMES: [&[u8]; 2] = [
    b"Left-Amygdala-Cortical-Junction",
    b"Right-Amygdala-Cortical-Junction",
];

/// `LabelAmygalaCortalJunction`: the cortex' voxels beside the amygdala.
pub struct Junction {
    size: [i32; 3],
    /// Their places and sides (0 left), each once.
    voxels: Vec<(usize, usize)>,
    colours: Option<ColorTable>,
}

impl Junction {
    /// `shown`: whether the volume of the labels is written. FreeSurfer draws colours for them in any case;
    /// by default they are drawn only where they are kept.
    pub fn of(p: &mut Process, segmentation: &Mri, shown: bool) -> Result<Junction, Stop> {
        let mut colours = if shown || p.mode().reproduce() {
            p.ctab_alloc(JUNCTION[1] + 1)?
        } else {
            None
        };
        for (l, entry) in colours
            .iter_mut()
            .flat_map(|c| c.entries.iter_mut().enumerate())
        {
            match (JUNCTION.iter().position(|&j| j as usize == l), &mut *entry) {
                (Some(side), Some(entry)) => {
                    entry.name = NAMES[side].to_vec();
                    entry.rgbai[..3].copy_from_slice(&[255 - side as i32, 85, 255]);
                }
                _ => *entry = None,
            }
        }
        let labels = Labels::of(p, segmentation)?;
        let [w, h, d] = labels.size;
        let place = |[x, y, z]: [i32; 3]| (x + w * (y + h * z)) as usize;
        let [amygdala]: [Bits; 1] = labels.sets([&AMYGDALA]);
        let inner = |[x, y, z]: [i32; 3]| {
            (1..w - 1).contains(&x) && (1..h - 1).contains(&y) && (1..d - 1).contains(&z)
        };
        let places = amygdala.places().map(|k| at(k, w as usize, h as usize));
        let mut from: Vec<[i32; 3]> = places.filter(|&at| inner(at)).collect();
        // (the order in which FreeSurfer writes: the last one stays)
        from.sort_unstable();
        let mut writes = Vec::new();
        for at in from {
            let side = usize::from(labels.near(at) == AMYGDALA[1]);
            for step in (0..27).map(|n| [n / 9 - 1, n / 3 % 3 - 1, n % 3 - 1]) {
                let to = plus(at, step);
                if CORTEX.contains(&labels.near(to)) {
                    writes.push((place(to), side));
                }
            }
        }
        let count = writes.len();
        writes.sort_by_key(|&(k, _)| k);
        let mut voxels: Vec<(usize, usize)> = Vec::new();
        let mut both = false;
        for (k, side) in writes {
            match voxels.last_mut() {
                Some(last) if last.0 == k => {
                    both |= last.1 != side;
                    last.1 = side;
                }
                _ => voxels.push((k, side)),
            }
        }
        if both {
            p.note(&FS_514, "one thread's order, in both modes");
        }
        p.put_out(format!("LabelAmygalaCortalJunction((): nhits = {count}\n").as_bytes());
        Ok(Junction {
            size: labels.size,
            voxels,
            colours,
        })
    }

    /// The labels as a volume like the segmentation.
    pub fn volume(self, p: &mut Process, segmentation: &Mri) -> Result<Mri, Stop> {
        let [w, h, d] = self.size;
        let mut m = p.mri_alloc_sequence(w, h, d, types::INT, 1)?;
        p.mri_copy_header(segmentation, Some(&mut m))?;
        p.copy_pulse_parameters(segmentation, &mut m);
        m.ct = self.colours;
        let bytes = first_frame(&mut m);
        for (k, side) in self.voxels {
            bytes[4 * k..][..4].copy_from_slice(&JUNCTION[side].to_le_bytes());
        }
        Ok(m)
    }

    /// `MRIfixEntoWM` with the junction: its voxels set to a value for each side.
    pub fn fill(&self, p: &mut Process, m: &mut Mri, sides: Sides) -> Result<(), Stop> {
        fixing(p, 3, sides);
        let [w, h, _] = self.size.map(|n| n as usize);
        for &(k, side) in &self.voxels {
            let [x, y, z] = at(k, w, h);
            p.mri_set_vox_val(m, x, y, z, 0, narrow(sides[side]), 0)?;
        }
        fixed(p, self.voxels.len());
        Ok(())
    }
}
