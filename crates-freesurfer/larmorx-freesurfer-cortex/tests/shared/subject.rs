// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A small subject's files for the golden cases of the programs that read a subject's folder: an
//! annotation with its colour table, a label, an 8-bit MGH volume, a Talairach transform, a cached
//! `brainvol.stats`: the same bytes on every platform.
#![allow(dead_code)]

/// An annotation file: vertex `k`'s structure `of(k)` in `table` (name, red, green, blue), 0 (no
/// structure) for `None`; without its colour table when `with_table` is false.
pub fn annotation(
    n: usize,
    table: &[(&str, i32, i32, i32)],
    of: impl Fn(usize) -> Option<usize>,
    with_table: bool,
) -> Vec<u8> {
    let mut b = Vec::new();
    let int = |b: &mut Vec<u8>, x: i32| b.extend_from_slice(&x.to_be_bytes());
    int(&mut b, n as i32);
    for k in 0..n {
        let value = of(k).map_or(0, |s| {
            let (_, r, g, bl) = table[s];
            r + (g << 8) + (bl << 16)
        });
        int(&mut b, k as i32);
        int(&mut b, value);
    }
    if !with_table {
        return b;
    }
    let text = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as i32 + 1).to_be_bytes());
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    };
    // `TAG_OLD_COLORTABLE`, the version, the structures' number, the table's file
    for x in [1, -2, table.len() as i32] {
        int(&mut b, x);
    }
    text(&mut b, "table.txt");
    int(&mut b, table.len() as i32);
    for (k, (name, r, g, bl)) in table.iter().enumerate() {
        int(&mut b, k as i32);
        text(&mut b, name);
        for x in [*r, *g, *bl, 0] {
            int(&mut b, x);
        }
    }
    b
}

/// A label file of the vertices `vno`.
pub fn label(vno: &[i32]) -> Vec<u8> {
    let mut t = format!(
        "#!ascii label  , from subject subj vox2ras=TkReg\n{}\n",
        vno.len()
    );
    for v in vno {
        t.push_str(&format!("{v}  1.000  2.000  3.000 0.0000000000\n"));
    }
    t.into_bytes()
}

/// An MGH volume of 8-bit voxels (columns, rows, slices; `size` mm a voxel along the columns, 1
/// along the others), oriented as a conformed volume; voxel `(c, r, s)` is `value(c, r, s)`.
pub fn mgh_u8(dims: [i32; 3], size: f32, value: impl Fn(i32, i32, i32) -> u8) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, dims[0], dims[1], dims[2], 1, 0, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        size, 1.0f32, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    for s in 0..dims[2] {
        for r in 0..dims[1] {
            for c in 0..dims[0] {
                b.push(value(c, r, s));
            }
        }
    }
    b
}

/// A Talairach transform: scaled and moved in quarters.
pub const TALAIRACH: &str = "MNI Transform File
% made for a test

Transform_Type = Linear;
Linear_Transform =
 1.25 0.0 0.25 2.5
 0.0 1.5 0.0 -1.0
 0.0 -0.25 1.25 3.0;
";

/// `stats/brainvol.stats`: quarters of whole numbers.
pub fn brainvol() -> String {
    let names = [
        "BrainSeg, BrainSegVol, Brain Segmentation Volume",
        "BrainSegNotVent, BrainSegVolNotVent, Brain Segmentation Volume Without Ventricles",
        "SupraTentorial, SupraTentorialVol, Supratentorial volume",
        "SupraTentorialNotVent, SupraTentorialVolNotVent, Supratentorial volume",
        "SubCortGray, SubCortGrayVol, Subcortical gray matter volume",
        "lhCortex, lhCortexVol, Left hemisphere cortical gray matter volume",
        "rhCortex, rhCortexVol, Right hemisphere cortical gray matter volume",
        "Cortex, CortexVol, Total cortical gray matter volume",
        "TotalGray, TotalGrayVol, Total gray matter volume",
        "lhCerebralWhiteMatter, lhCerebralWhiteMatterVol, Left hemisphere cerebral white matter volume",
        "rhCerebralWhiteMatter, rhCerebralWhiteMatterVol, Right hemisphere cerebral white matter volume",
        "CerebralWhiteMatter, CerebralWhiteMatterVol, Total cerebral white matter volume",
        "Mask, MaskVol, Mask Volume",
        "SupraTentorialNotVentVox, SupraTentorialVolNotVentVox, Supratentorial volume voxel count",
        "BrainSegNotVentSurf, BrainSegVolNotVentSurf, Brain Segmentation Volume Without Ventricles from Surf",
        "VentricleChoroidVol, VentricleChoroidVol, Volume of ventricles and choroid plexus",
    ];
    names
        .iter()
        .enumerate()
        .map(|(k, n)| format!("# Measure {n}, {}.250000000000, mm^3\n", 1000 + 37 * k))
        .collect()
}

/// The labels of the test's segmentation: every kind the brain volume statistics tell apart.
pub const LABELS: [u8; 32] = [
    0, 2, 3, 4, 5, 7, 8, 10, 11, 14, 15, 16, 17, 24, 28, 30, 31, 41, 42, 43, 46, 47, 49, 62, 72,
    77, 78, 79, 85, 251, 255, 1,
];

/// Whether FreeSurfer's `ASegStatsLUT.txt` names label `l` of [`LABELS`] (all but 1).
pub fn in_stats_table(l: u8) -> bool {
    l != 1
}

/// An MGH volume of floats, the header of [`mgh_u8`]'s volumes of 1 mm.
pub fn mgh_f32(dims: [i32; 3], value: impl Fn(i32, i32, i32) -> f32) -> Vec<u8> {
    let mut b = mgh_u8(dims, 1.0, |_, _, _| 0);
    b.truncate(284);
    b[20..24].copy_from_slice(&3i32.to_be_bytes());
    for s in 0..dims[2] {
        for r in 0..dims[1] {
            for c in 0..dims[0] {
                b.extend_from_slice(&value(c, r, s).to_be_bytes());
            }
        }
    }
    b
}
