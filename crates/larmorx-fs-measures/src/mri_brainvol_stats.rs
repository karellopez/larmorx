// SPDX-License-Identifier: Apache-2.0
//! `mri_brainvol_stats` (`specs/mri_brainvol_stats.md`): a head's volumes, of the segmentation's voxels and of the insides of its surfaces, kept in
//! `stats/brainvol.stats` for the tables that quote them.

use larmorx_core::defects::FS_1639;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::{ColorTable, Mri};
use larmorx_fs_core::volume::cma::is_sub_cortical_gray;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::threads::each;
use larmorx_fs_volumes::argparse::{self, Flag, Kind as Text, Parsed, Takes};

use crate::held::Apart;
use crate::loading::{Files, Kind};
use crate::numbers::Numbers;

const FLAGS: [Flag; 2] = [
    Flag::new(Some(b"-s"), b"--subject", Takes::One(Text::Text)).required(),
    Flag::new(None, b"--sd", Takes::One(Text::Text)),
];

/// The subject, and the folder of the subjects when it is given.
type Asked = (Vec<u8>, Option<Vec<u8>>);

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (subject, folder) = match parsed(p, argv)? {
        Some(given) => given,
        None => return Ok(0),
    };
    run(p, &subject, folder)
}

/// The subject and the folder asked for; none when the parser has answered. FreeSurfer gives its parser no help here: `--help` is a word like
/// any other, and a line says so before the message about the missing subject.
fn parsed(p: &mut Process, argv: &[Vec<u8>]) -> Result<Option<Asked>, Stop> {
    // (such a word under a name that is no option's)
    let hidden = |w: &Vec<u8>| -> Vec<u8> {
        if matches!(&w[..], b"-h" | b"--help") {
            [b"\x01", &w[..]].concat()
        } else {
            w.clone()
        }
    };
    let shown = |t: &[u8]| -> Vec<u8> { t.iter().copied().filter(|&b| b != 1).collect() };
    let words: Vec<Vec<u8>> = argv.iter().map(hidden).collect();
    let mut apart = Apart::new(p);
    let end = argparse::parse(&mut apart.process, &words, &FLAGS, b"");
    let [out, err] = apart.said();
    p.put_out(&out);
    if err.windows(8).any(|w| w == b"required") {
        p.put_err(b"No xml string passed.\n");
    }
    p.put_err(&shown(&err));
    Ok(match end? {
        Parsed::Run(given) => Some((
            shown(given.text(0).unwrap_or_default()),
            given.text(1).map(shown),
        )),
        Parsed::Done => None,
    })
}

fn run(p: &mut Process, subject: &[u8], folder: Option<Vec<u8>>) -> Result<i32, Stop> {
    p.progname = b"no name".to_vec();
    let folder = folder.or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
    let Some(folder) = folder else {
        p.fatal(
            1,
            b"must set SUBJECTS_DIR or specify path with the --sd flag",
        )?;
        return Ok(1);
    };
    let of = |name: &str| [&folder[..], b"/", subject, b"/", name.as_bytes()].concat();
    let list = [
        ("mri/aseg.mgz", Kind::Volume),
        ("surf/lh.white", Kind::Surface),
        ("surf/rh.white", Kind::Surface),
        ("surf/lh.pial", Kind::Surface),
        ("surf/rh.pial", Kind::Surface),
        ("mri/brainmask.mgz", Kind::Volume),
    ];
    let list = list.map(|(name, kind)| (of(name), kind)).to_vec();
    let threads = p.io_threads();
    let mut files = Files::new(p, list, threads);
    let lacking = |p: &mut Process, name: &[u8]| -> Stop {
        match p.fatal(1, &[b"cannot compute vol stats without ", name].concat()) {
            Err(stop) => stop,
            Ok(_) => Stop::Exit(1),
        }
    };
    let name = files.name();
    let Some(aseg) = files.volume(p)? else {
        return Err(lacking(p, &name));
    };
    let g = &aseg.geom;
    let size = f64::from(g.xsize * g.ysize * g.zsize);
    let shown = String::from_utf8_lossy(&sprintf_f64(b"%g", size)).into_owned();
    p.put_out(format!("ComputeBrainVolumeStats2 VoxelVol={shown}, KeepCSF=1\n").as_bytes());
    let mut inside = [0.0; 4];
    for to in &mut inside {
        let name = files.name();
        let Some((s, _)) = files.surface(p)? else {
            return Err(lacking(p, &name));
        };
        *to = volume_inside(p, &s)?;
    }
    let name = files.name();
    let Some(mask) = files.volume(p)? else {
        return Err(lacking(p, &name));
    };
    let name = of("mri/transforms/talairach.xfm");
    let lta = p.lta_read_ex(&name, &mut FileSystem)?;
    let Some(to_tal) = lta.and_then(|l| l.xforms.into_iter().next()?.m_l) else {
        return Err(lacking(p, &name));
    };
    let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
    let file = [&home[..], b"/ASegStatsLUT.txt"].concat();
    let Some(table) = p.ctab_read_ascii(&file) else {
        p.put_out(&[b"ERROR: reading ", &file[..], b"\n"].concat());
        return Ok(1);
    };
    // the first MNI305 coordinate of a voxel: single-precision numbers, summed in double
    let to_ras = p.vox2ras_scanner(&aseg.geom, 0, false)?;
    let across = [1, 2, 3, 4].map(|c| {
        let sum: f64 = (1..=4)
            .map(|k| f64::from(to_tal.at(1, k)) * f64::from(to_ras.at(k, c)))
            .sum();
        sum as f32
    });
    let counts = count(p, &aseg, &mask, &table, across, threads);
    let v = |n: u64| n as f64 * size;
    let [lh_white, rh_white, lh_pial, rh_pial] = inside;
    let (lh_cortex, rh_cortex) = (lh_pial - lh_white, rh_pial - rh_white);
    let callosum = v(counts[CALLOSUM]);
    let white = [LEFT_WHITE, RIGHT_WHITE].map(|k| v(counts[k]) + callosum / 2.0);
    let (brain, ventricles, fluid) = (v(counts[BRAIN]), v(counts[VENTRICLES]), v(counts[FLUID]));
    let (gray, cerebellum, cerebellar) = (
        v(counts[GRAY]),
        v(counts[CEREBELLUM]),
        v(counts[CEREBELLAR]),
    );
    let above = brain - cerebellum;
    let above_solid = above - ventricles - fluid;
    let brain_solid = brain - ventricles - fluid;
    let total = gray + lh_cortex + rh_cortex + cerebellar;
    let masked = v(counts[MASK]);
    for (name, value) in [
        ("MaskVol", masked),
        ("BrainSegVol", brain),
        ("BrainSegVolNotVent", brain_solid),
        ("SupraTentVol", above),
        ("SupraTentVolNotVent", above_solid),
        ("lhWhiteVol", lh_white),
        ("lhPialVol", lh_pial),
        ("lhCtxGM", lh_cortex),
        ("rhWhiteVol", rh_white),
        ("rhPialVol", rh_pial),
        ("rhCtxGM", rh_cortex),
        ("lhCerebralWM", white[0]),
        ("rhCerebralWM", white[1]),
        ("SubCortGMVol", gray),
        ("CerebellumVol", cerebellum),
        ("CerebellumGMVol", cerebellar),
        ("VentChorVol", ventricles),
        ("3rd4th5thCSF", fluid),
        ("AllCSF", ventricles + fluid),
        ("CCVol", callosum),
    ] {
        let shown = String::from_utf8_lossy(&sprintf_f64(b"%10.1f", value)).into_owned();
        p.put_out(format!("  #CBVS2 {name:19} {shown}\n").as_bytes());
    }
    let stats = [
        brain,
        brain_solid,
        above,
        above_solid,
        gray,
        lh_cortex,
        rh_cortex,
        lh_cortex + rh_cortex,
        total,
        white[0],
        white[1],
        white[0] + white[1],
        masked,
        above_solid / size,
        brain_solid,
        ventricles,
    ];
    p.cache_brain_volume_stats(&stats, subject, &folder)?;
    Ok(0)
}

// What is counted.
const MASK: usize = 0;
const BRAIN: usize = 1;
const VENTRICLES: usize = 2;
const FLUID: usize = 3;
const GRAY: usize = 4;
const CALLOSUM: usize = 5;
const LEFT_WHITE: usize = 6;
const RIGHT_WHITE: usize = 7;
const CEREBELLAR: usize = 8;
const CEREBELLUM: usize = 9;
const KINDS: usize = 10;
/// Hypointensities without a side.
const NO_SIDE: i32 = 77;

/// §2.4: the voxels of each kind.
fn count(
    p: &mut Process,
    aseg: &Mri,
    mask: &Mri,
    table: &ColorTable,
    across: [f32; 4],
    threads: usize,
) -> [u64; KINDS] {
    let (own, brain) = (Numbers::of(aseg), Numbers::of(mask));
    if own.dims != brain.dims {
        p.note(&FS_1639, "what a smaller volume lacks taken as 0");
    }
    // (a label's kinds, a bit each)
    let kinds: Vec<u16> = (0..table.entries.len() as i32)
        .map(|l| {
            let known = table.entries[l as usize].is_some() || matches!(l, 2 | 3 | 41 | 42);
            if !known || matches!(l, 0 | 16 | 85) {
                return 0;
            }
            [
                (true, BRAIN),
                (matches!(l, 4 | 5 | 31 | 43 | 44 | 63), VENTRICLES),
                (matches!(l, 14 | 15 | 72 | 24), FLUID),
                (is_sub_cortical_gray(l) != 0, GRAY),
                (matches!(l, 251..=255), CALLOSUM),
                (matches!(l, 2 | 78), LEFT_WHITE),
                (matches!(l, 41 | 79), RIGHT_WHITE),
                (matches!(l, 8 | 47), CEREBELLAR),
                (matches!(l, 7 | 8 | 46 | 47), CEREBELLUM),
            ]
            .iter()
            .map(|&(is, k)| u16::from(is) << k)
            .sum()
        })
        .collect();
    let [w, h, d] = own.dims;
    let mut parts = vec![[0u64; KINDS]; d];
    let jobs = parts.iter_mut().enumerate().collect();
    each(threads, jobs, |(s, part): (usize, &mut [u64; KINDS])| {
        let (mut row, mut masks) = (vec![0i32; w], vec![0f32; w]);
        // (how often each label comes, then its kinds)
        let mut of = vec![0u64; kinds.len()];
        for r in 0..h {
            own.row(r, s, &mut row);
            brain.values(r, s, &mut masks);
            part[MASK] += masks.iter().filter(|&&m| m > 0.0).count() as u64;
            for (c, &l) in row.iter().enumerate() {
                let Some(n) = usize::try_from(l).ok().and_then(|l| of.get_mut(l)) else {
                    continue;
                };
                *n += 1;
                if l == NO_SIDE && kinds[l as usize] != 0 {
                    let at = [c as f64, r as f64, s as f64];
                    let x = (0..3).map(|k| f64::from(across[k]) * at[k]).sum::<f64>()
                        + f64::from(across[3]);
                    part[if x <= 0.0 { LEFT_WHITE } else { RIGHT_WHITE }] += 1;
                }
            }
        }
        for (n, bits) in of.iter().zip(&kinds) {
            for (k, to) in part.iter_mut().enumerate() {
                *to += n * u64::from(bits >> k & 1);
            }
        }
    });
    parts
        .iter()
        .fold([0; KINDS], |a, b| std::array::from_fn(|k| a[k] + b[k]))
}

/// §3: the volume inside a surface.
fn volume_inside(p: &mut Process, s: &Surface) -> Result<f64, Stop> {
    let less = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut total = 0.0;
    for f in s.mesh.faces() {
        let [a, b, c] = f.map(|v| s.position.at(v as usize));
        let (u, v) = (less(b, a), less(c, a));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let unit = if f64::from(long) < f64::from(f32::EPSILON) {
            n
        } else {
            let one = 1.0 / long;
            n.map(|c| c * one)
        };
        let centre: [f32; 3] =
            std::array::from_fn(|k| (f64::from(a[k] + b[k] + c[k]) / 3.0) as f32);
        let dot = centre[0] * unit[0] + centre[1] * unit[1] + centre[2] * unit[2];
        let area = 0.5 * long;
        total += f64::from(dot) * f64::from(area);
    }
    total /= 3.0;
    let turned = if s.geometry.valid != 0 {
        let m = p.vox2ras_scanner(&s.geometry, 0, false)?;
        let e = |r: i32, c: i32| f64::from(m.at(r, c));
        let minor = |a, b, c, d| e(2, a) * e(3, b) - e(2, c) * e(3, d);
        let det =
            e(1, 1) * minor(2, 3, 3, 2) - e(1, 2) * minor(1, 3, 3, 1) + e(1, 3) * minor(1, 2, 2, 1);
        det > 0.0
    } else {
        false
    };
    Ok(if turned { -total } else { total })
}
