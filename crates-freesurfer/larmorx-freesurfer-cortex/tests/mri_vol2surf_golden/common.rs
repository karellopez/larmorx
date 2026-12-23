// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_vol2surf`'s golden cases: a subject whose white surface is the ball of `tests/shared/ball.rs`
//! moved to a sphere (partly outside the volumes), its thickness, registration sphere and cortex
//! label; a second subject whose sphere has the axes turned; a volume of three frames in another
//! orientation and voxel size, with a NaN and an infinite voxel, one of bytes with a colour table's
//! labels, registrations of every kind (tkregister's, a transform in either direction, one of another
//! volume), a voxel-shift map, volume fractions. The program run on them: every option, the options
//! that are programs of their own, the failures. The icosahedra (FreeSurfer's own files) and the
//! missing volumes (whose messages hold the whole path) are in the probe's `--extra`.
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/maps.rs"]
mod maps;
#[path = "../shared/subject.rs"]
mod subject;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mri_vol2surf::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    port_env: &[("FREESURFER_HOME", "home")],
    volatile: &[],
    inputs: write_inputs,
    cases,
    fix_cases,
};

const HEADER: &str = "--mov bold.mgh --regheader subj --ref orig.mgh --hemi lh";
const REG: &str = "--mov bold.mgh --reg reg.dat --hemi lh";

fn cases() -> Vec<Case> {
    let o = |s: &str| c(&format!("{s} --o o.mgh"), "o.mgh");
    let h = |s: &str| c(&format!("{HEADER} {s} --o o.mgh"), "o.mgh");
    let r = |s: &str| c(&format!("{REG} {s} --o o.mgh"), "o.mgh");
    let alone = |s: &str| c(&format!("--vol2surf {s} o.mgh"), "o.mgh");
    let mut v = vec![
        // recon-all's calls (pctsurfcon's, label-cortex's), fMRIPrep's
        h("--noreshape --interp trilinear --projdist -1 --cortex"),
        h("--noreshape --interp trilinear --projfrac 0.3 --cortex"),
        h("--surf white --projdist-max -1 0 .1"),
        c(
            "--mov bold.mgh --reg to.lta --hemi lh --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject other --srcsubject subj --out_type gii --o o.gii",
            "o.gii",
        ),
        // the registrations
        h(""),
        r(""),
        r("--interp trilinear"),
        o("--mov bold.mgh --reg to.lta --srcsubject subj --hemi lh"),
        o("--mov bold.mgh --srcreg from.lta --srcsubject subj --hemi lh --interp trilinear"),
        o("--mov byte.mgh --reg to.lta --srcsubject subj --hemi lh"),
        o("--mov byte.mgh --reg reg.dat --hemi lh"),
        o("--mov byte.mgh --reg reg.dat --hemi lh --fixtkreg"),
        o("--mov byte.mgh --regheader subj --ref orig.mgh --hemi lh --copy-ctab"),
        r("--rot 10 -20.5 30 --trans 1 2.25 -3"),
        r("--rot x 5 y"),
        r("--float2int floor"),
        r("--float2int tkreg --interp trilinear"),
        r("--float2int tkregister --fixtkreg"),
        r("--fixtkreg --nofixtkreg --float2int rint"),
        r("--srcoldreg --srcwarp w.mgh --debug"),
        o("--mov bold.mgh --reg to.lta --srcsubject subj --hemi lh --debug"),
        r("--v 0 --projfrac-avg 0 1 .5"),
        r("--v 0 --interp trilinear"),
        // the sampling points
        r("--projfrac 0.5"),
        r("--projfrac -0.25 --thickness curv"),
        r("--projdist 1.5 --interp trilinear"),
        r("--projfrac-int 0 1 0.25"),
        r("--projfrac-max 0 1 0.25 --interp trilinear"),
        r("--projdist-avg -1 2 .5 --interp trilinear"),
        r("--projdist-int 0 2 1"),
        r("--projfrac-max 0 0.1 .2"),
        r("--projdist-max 0 .5 1"),
        r("--projfrac-avg 0 1 nan"),
        r("--projfrac-avg 2 1 1"),
        r("--projfrac x"),
        // the ways to interpolate
        r("--interp sinc"),
        r("--interp cubic"),
        r("--interp nea"),
        r("--interp tli --surf pial"),
        r("--inflated"),
        r("--use-new --interp trilinear"),
        r("--use-new --interp sinc"),
        r("--use-new --interp cubic"),
        r("--use-new --projfrac 0.5"),
        r("--use-new --projdist 1"),
        r("--use-new --projdist-avg 0 2 1"),
        r("--vsm vsm.mgh"),
        r("--vsm vsm.mgh -1 --interp trilinear"),
        r("--vsm vsm.mgh 3 --projdist 0.5"),
        r("--vsm vsm.mgh --vsm-pedir -3"),
        r("--vsm vsm.mgh 1 --vsm-reg shift.lta --interp trilinear"),
        r("--vsm vsm.mgh 4"),
        r("--vsm byte.mgh"),
        r("--use-new --vsm-reg shift.lta"),
        // the volume made up or smoothed
        r("--srcsynth 12 --seedfile seed.txt --interp trilinear"),
        r("--srcsynth-index"),
        r("--srcsynth-index --interp trilinear --frame 2"),
        r("--srcsynth 3 --srcsynth-index"),
        r("--fwhm 3 --interp trilinear"),
        // the mask, the frames, the scale
        r("--cortex"),
        r("--mask subj/label/lh.part.label"),
        r("--mask beyond.label"),
        r("--frame 1 --scale 2.5"),
        r("--frame 0"),
        r("--scale -0.1 --projfrac-avg 0 1 .5"),
        r("--surf-fwhm 2 --interp trilinear"),
        // the voxels hit
        c(
            &format!("{REG} --srchit hits.mgh --nvox n.txt --o o.mgh"),
            "o.mgh hits.mgh n.txt",
        ),
        c(
            &format!(
                "{REG} --projfrac-avg 0 1 .5 --srchitvol h --srchit_type mgh --nvox n.txt --o o.mgh"
            ),
            "o.mgh h.mgh h n.txt",
        ),
        // another subject
        r("--trgsubject other --interp trilinear"),
        r("--trgsubject other --mapmethod nnf"),
        r("--trgsubject other --mapmethod nnfr --nohash --cortex --surfreg sphere.reg"),
        r("--trgsubject other --dontusehash --surf-fwhm 2"),
        r("--trgsubject other --hash --usehash"),
        r("--trgsubject subj"),
        c(
            &format!("{REG} --trgsubject other --srchits lh.s.w --o o.mgh"),
            "o.mgh lh.s.w",
        ),
        c(
            &format!("{REG} --trgsubject other --trghits lh.t.w --o o.mgh"),
            "o.mgh lh.t.w",
        ),
        r("--trgsubject other --reshape3d"),
        r("--trgsubject nobody"),
        // the output
        c(&format!("{REG} --o o.w --out_type w"), "o.w"),
        c(
            &format!("{REG} --o lh.o --out_type paint --frame 2 --cortex"),
            "lh.o lh.o.w",
        ),
        c(
            &format!(
                "{REG} --trgsubject other --mask subj/label/lh.part.label --o o.w --ofmt paint"
            ),
            "o.w",
        ),
        c(&format!("{REG} --o o.nii"), "o.nii"),
        c(&format!("{REG} --o o.nii --reshape"), "o.nii"),
        c(&format!("{REG} --o o.gii"), "o.gii"),
        c(&format!("{REG} --o o.func.gii --frame 1"), "o.func.gii"),
        c(&format!("{REG} --o o --out_type mgh"), "o"),
        c(&format!("{REG} --o o --default_type mgh"), "o"),
        r("--reshape"),
        r("--rf 2"),
        r("--rf 7"),
        r("--rf 0 --rft 2"),
        r("--rft 5 --noreshape"),
        r("--rft 5 --no-reshape --reshape"),
        r("--reshape3d"),
        c(&format!("{REG} --o no/o.mgh"), ""),
        // the grey matter by least squares
        o("--mov wide.mgh --reg wide.dat --hemi lh --projopt wide"),
        o("--mov wide.mgh --reg wide.dat --hemi lh --projopt few --thickness curv"),
        // the options that are programs of their own
        c(
            "--v2slabel byte.mgh subj/surf/lh.white 1 2 .5 ignore o.mgh p.mgh",
            "o.mgh p.mgh",
        ),
        c(
            "--v2slabel byte.mgh subj/surf/lh.white .5 1 .25 thick.mgh o.mgh ignore",
            "o.mgh",
        ),
        // (no point at all: the profile, a volume without frames, is not compared)
        c(
            "--v2slabel byte.mgh subj/surf/lh.white -1 .5 .25 ignore o.mgh p.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white byte.mgh 2 .5 -1 nearest o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 2 0 -1 trilinear o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 1 .5 -1 cubic o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 1 .5 -1 sinc o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 1 .5 1.5 nearest o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 1 .5 0 cubic0 o.mgh",
            "o.mgh",
        ),
        c(
            "--profile subj/surf/lh.white orig.mgh 1 .5 0 near o.mgh",
            "o.mgh",
        ),
        c("--profile subj/surf/lh.white orig.mgh 1 .5 0 x o.mgh", ""),
        c("--profile subj/surf/lh.white orig.mgh 1 .5 0", ""),
        alone("bold.mgh subj/surf/lh.white 0 1 none regheader novsm 1"),
        alone("bold.mgh subj/surf/lh.white 1 .5 subj/surf/lh.thickness regheader novsm 0"),
        alone("bold.mgh subj/surf/lh.white 0 0 none to.lta novsm 5"),
        alone("bold.mgh subj/surf/lh.white 0 0 none from.lta novsm 2"),
        alone("bold.mgh subj/surf/lh.white 0 0 none else.lta novsm 0"),
        alone("bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1"),
        alone("bold.mgh subj/surf/lh.white 0 0 none regheader novsm 3"),
        alone("bold.mgh plain 0 0 none regheader novsm 0"),
        alone("bold.mgh subj/surf/lh.white 1 0 gone regheader novsm 0"),
        c(
            "--vsm-pedir -1 --vsm-reg shift.lta --vol2surf bold.mgh subj/surf/lh.white 0 0 none regheader vsm.mgh 1 o.mgh",
            "o.mgh",
        ),
        c("--vol2surf bold.mgh subj/surf/lh.white 0 0 none", ""),
        c(
            "--norm-pointset subj/surf/lh.white 17 1 .25 points.txt",
            "points.txt",
        ),
        c("--norm-pointset subj/surf/lh.white 17 1 .25 no/p.txt", ""),
        c("--norm-pointset subj/surf/lh.white 17 1", ""),
        c(
            "--closest-vertex 1 2 -3 1 nofile subj/surf/lh.white near.txt",
            "near.txt",
        ),
        c(
            "--closest-vertex 1.5 2 -3 2 nofile subj/surf/lh.white nofile",
            "",
        ),
        c(
            "--closest-vertex 1 2 -3 1 to.lta subj/surf/lh.white near.txt",
            "near.txt",
        ),
        c(
            "--closest-vertex 1 2 -3 2 from.lta subj/surf/lh.white near.txt",
            "near.txt",
        ),
        c(
            "--closest-vertex 1 2 -3 2 else.lta subj/surf/lh.white near.txt",
            "near.txt",
        ),
        c(
            "--closest-vertex 1 2 -3 3 nofile subj/surf/lh.white near.txt",
            "near.txt",
        ),
        c("--closest-vertex 1 2 -3 1 nofile", ""),
        c(
            "--closest-vertex 1 2 -3 1 nofile subj/surf/lh.white no/n.txt",
            "",
        ),
        // what is missing, does not go together, is wrong
        o("--mov bold.mgh --reg else.lta --srcsubject subj --hemi lh"),
        o("--mov byte.mgh --reg reg.dat --srcsubject nobody --hemi lh"),
        c("--reg reg.dat --hemi lh --o o.mgh", ""),
        c("--mov bold.mgh --hemi lh --o o.mgh", ""),
        c("--mov bold.mgh --reg reg.dat --hemi lh", ""),
        c("--mov bold.mgh --reg reg.dat --o o.mgh", ""),
        c("--mov bold --reg reg.dat --hemi lh --o o.mgh", ""),
        c("--mov bold.mgh --reg reg.dat --hemi lh --o o", ""),
        r("--srchit h"),
        r("--trgsubject ico"),
        r("--trgsubject other --icoorder 3"),
        r("--icoorder 2 --trgsubject other"),
        r("--frame 3"),
        r("--scale 0"),
        r("--surf inflated"),
        r("--surf gone"),
        r("--thickness gone --projfrac 1"),
        r("--mask gone/l.label"),
        r("--interp x"),
        r("--float2int x"),
        r("--mapmethod x"),
        r("--seedfile no/s.txt --srcsynth 1"),
        r("--foo"),
        r("-foo"),
        // (`-` alone; a number with text after it)
        r("-"),
        r("--projfrac .5x --frame 1y"),
        // the help, the version, options without their values
        c("", ""),
        c("--help", ""),
        c("--HELP", ""),
        c("--version", ""),
        c("--Version --x", ""),
        c("--v", ""),
        c("--vg-thresh", ""),
        r("--vg-thresh .5"),
        r("--ref"),
        c(
            "--mov bold.mgh --hemi lh --o o.mgh --regheader subj --ref",
            "",
        ),
        c("--v2slabel byte.mgh subj/surf/lh.white 1", ""),
    ];
    for one in [
        "--sd",
        "--default_type",
        "--mov",
        "--src_type",
        "--srchit",
        "--srchit_type",
        "--reg",
        "--regheader",
        "--vsm-reg",
        "--rot 1 2",
        "--trans 1",
        "--srcwarp",
        "--frame",
        "--surf",
        "--hemi",
        "--mapmethod",
        "--trgsubject",
        "--srcsubject",
        "--icoorder",
        "--surfreg",
        "--projfrac",
        "--projopt",
        "--projfrac-avg 1 2",
        "--projfrac-max 1",
        "--projdist",
        "--projdist-avg",
        "--projdist-max 1 2",
        "--mask",
        "--scale",
        "--thickness",
        "--interp",
        "--float2int",
        "--o",
        "--vsm",
        "--vsm-pedir",
        "--out_type",
        "--nvox",
        "--rf",
        "--rft",
        "--srchits",
        "--trghits",
        "--fwhm",
        "--surf-fwhm",
        "--srcsynth",
        "--seedfile",
    ] {
        v.push(c(one, ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a seed from the clock (FS-29), a step without end
/// (FS-1985, FS-1994), memory (FS-1989, FS-1992).
fn fix_cases() -> Vec<Case> {
    let r = |s: &str| c(&format!("{REG} {s} --o o.mgh"), "o.mgh");
    vec![
        c(
            &format!("{REG} --srcsynth -1 --seedfile seed.txt --o o.mgh"),
            "o.mgh seed.txt",
        ),
        r("--projopt part"),
        c(
            "--mov whole.mgh --reg reg.dat --hemi lh --projopt part --o o.mgh",
            "o.mgh",
        ),
        r("--projfrac-avg 0 1 0"),
        r("--projdist-max 0 1 -1"),
        c(
            "--profile subj/surf/lh.white orig.mgh 1e30 .5 0 near o.mgh",
            "",
        ),
        c(
            "--v2slabel byte.mgh subj/surf/lh.white 1 2 0 ignore o.mgh p.mgh",
            "",
        ),
        c(
            "--norm-pointset subj/surf/lh.white 17 1 -1 points.txt",
            "points.txt",
        ),
        c(
            "--norm-pointset subj/surf/lh.white 100000 1 .25 points.txt",
            "points.txt",
        ),
    ]
}

/// A volume's place in the world: its voxels' sizes, its axes, its centre.
struct Geometry {
    dims: [i32; 3],
    size: [f32; 3],
    axes: [f32; 9],
    centre: [f32; 3],
}

const BOLD: Geometry = Geometry {
    dims: [8, 7, 5],
    size: [2.0, 2.0, 2.5],
    axes: [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    centre: [0.5, -1.25, 2.0],
};
/// A volume that holds the surface and the cortex around it.
const WIDE: Geometry = Geometry {
    dims: [20, 19, 20],
    size: [1.25, 1.25, 1.25],
    axes: [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
    centre: [0.0, 0.0, 0.0],
};
const ORIG: Geometry = Geometry {
    dims: [12, 11, 12],
    size: [1.0, 1.0, 1.0],
    axes: [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
    centre: [0.0, 0.5, -0.25],
};

/// An MGH volume (`kind` 0 bytes, 3 floats) of `frames` frames; voxel `(c, r, s)` of frame `f` is
/// `value(c, r, s, f)`.
fn mgh(g: &Geometry, frames: i32, kind: i32, value: impl Fn(i32, i32, i32, i32) -> f32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, g.dims[0], g.dims[1], g.dims[2], frames, kind, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in g.size.iter().chain(&g.axes).chain(&g.centre) {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    for f in 0..frames {
        for s in 0..g.dims[2] {
            for r in 0..g.dims[1] {
                for c in 0..g.dims[0] {
                    let v = value(c, r, s, f);
                    match kind {
                        0 => b.push(v as u8),
                        _ => b.extend_from_slice(&v.to_be_bytes()),
                    }
                }
            }
        }
    }
    // the repetition time, the flip angle, the echo and the inversion time
    for v in [2000.0f32, 0.5, 30.0, 0.0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b
}

/// A volume's geometry as a transform's or a surface's file writes it.
fn info(g: &Geometry, name: &str) -> String {
    let three = |v: &[f32]| {
        v.iter()
            .map(|x| format!("{x:.15e}").replace('e', "e+").replace("e+-", "e-"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "valid = 1  # volume info valid\nfilename = {name}\nvolume = {} {} {}\nvoxelsize = {}\nxras   = {}\nyras   = {}\nzras   = {}\ncras   = {}\n",
        g.dims[0],
        g.dims[1],
        g.dims[2],
        three(&g.size),
        three(&g.axes[..3]),
        three(&g.axes[3..6]),
        three(&g.axes[6..]),
        three(&g.centre)
    )
}

/// A transform in scanner coordinates from `src` to `dst`: a turn by quarters of the unit and a move.
fn lta(src: (&Geometry, &str), dst: (&Geometry, &str), back: bool, subject: &str) -> String {
    let m = if back {
        [
            0.96, 0.0, -0.28, -0.75, 0.0, 1.0, 0.0, 0.5, 0.28, 0.0, 0.96, 0.25,
        ]
    } else {
        [
            0.96, 0.0, 0.28, 0.5, 0.0, 1.0, 0.0, -0.5, -0.28, 0.0, 0.96, 0.75,
        ]
    };
    let row = |k: usize| {
        m[4 * k..4 * k + 4]
            .iter()
            .map(|x| format!("{x:.15e}").replace('e', "e+"))
            .map(|x| x.replace("e+-", "e-"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n{}\n{}\n{}\n0 0 0 1\nsrc volume info\n{}dst volume info\n{}{subject}",
        row(0),
        row(1),
        row(2),
        info(src.0, src.1),
        info(dst.0, dst.1),
    )
}

fn write_inputs(dir: &Path) {
    let (v, f) = ball::boundary(&ball::ball());
    let round = ball::corners(&v, true);
    let n = v.len();
    let w = |file: &str, b: &[u8]| {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, b).expect("written");
    };
    // the surfaces, with the geometry of the subject's volume
    let whole = |p: &[[f32; 3]]| {
        let mut b = ball::triangle_file(p, &f);
        for x in [2, 0, 20] {
            b.extend_from_slice(&i32::to_be_bytes(x));
        }
        b.extend(info(&ORIG, "../mri/orig.mgh").into_bytes());
        b
    };
    let scaled = |by: f32| -> Vec<[f32; 3]> { round.iter().map(|p| p.map(|x| x * by)).collect() };
    w("subj/surf/lh.white", &whole(&round));
    w("subj/surf/lh.pial", &whole(&scaled(1.25)));
    w("subj/surf/lh.inflated", &whole(&scaled(1.5)));
    w("subj/surf/lh.sphere.reg", &whole(&round));
    // the same vertices with their axes turned: another order on the sphere
    let turned: Vec<[f32; 3]> = round.iter().map(|p| [p[1], -p[0], p[2]]).collect();
    w("other/surf/lh.sphere.reg", &whole(&turned));
    w("other/surf/lh.white", &whole(&turned));
    w("plain", &ball::triangle_file(&round, &f));
    for (name, by) in [("thickness", 0.5f32), ("curv", 0.25)] {
        w(
            &format!("subj/surf/lh.{name}"),
            &maps::curvature(n, f.len(), by),
        );
    }
    let part: Vec<i32> = (1..n as i32).filter(|k| k % 3 != 0).collect();
    for name in [
        "subj/label/lh.cortex.label",
        "subj/label/lh.part.label",
        "other/label/lh.cortex.label",
    ] {
        w(name, &subject::label(&part));
    }
    w(
        "beyond.label",
        &subject::label(&[3, 7, n as i32 + 5, 11, 20]),
    );
    // the volumes
    let bold = |c: i32, r: i32, s: i32, f: i32| match (c, r, s, f) {
        (2, 3, 2, 1) => f32::from_bits(0x7fc0_0000),
        (5, 2, 1, 2) => f32::INFINITY,
        _ => ((c * 31 + r * 17 + s * 53 + f * 7) % 97) as f32 / 4.0 - 6.0,
    };
    w("bold.mgh", &mgh(&BOLD, 3, 3, bold));
    let labels = |c: i32, r: i32, s: i32, _: i32| ((c + r * 3 + s * 5) % 7 * ((c + s) % 2)) as f32;
    w("byte.mgh", &mgh(&ORIG, 1, 0, labels));
    let orig = |c: i32, r: i32, s: i32, _: i32| ((c * 13 + r * 29 + s * 7) % 251) as f32;
    w("orig.mgh", &mgh(&ORIG, 1, 0, orig));
    w("subj/mri/orig.mgh", &mgh(&ORIG, 1, 0, orig));
    w(
        "vsm.mgh",
        &mgh(&BOLD, 1, 3, |c, r, s, _| {
            ((c * 5 + r * 3 + s * 7) % 9) as f32 / 4.0 - 1.0
        }),
    );
    w(
        "thick.mgh",
        &mgh(
            &Geometry {
                dims: [n as i32, 1, 1],
                ..ORIG
            },
            1,
            3,
            |k, _, _, _| (k % 5) as f32 / 2.0,
        ),
    );
    w(
        "whole.mgh",
        &mgh(&BOLD, 1, 3, |c, r, s, _| {
            ((c * 31 + r * 17 + s * 53) % 97) as f32
        }),
    );
    // the volume's parts: grey matter, white matter, fluid (quarters that sum to 1)
    let at = |k: i32| {
        move |c: i32, r: i32, s: i32, _: i32| {
            let g = (c + 2 * r + s) % 5;
            let w = (c * r + s) % (5 - g);
            [g, w, 4 - g - w][k as usize].max(0) as f32 / 4.0
        }
    };
    for (k, name) in ["gm", "wm", "csf"].iter().enumerate() {
        w(&format!("part.{name}.mgz"), &mgh(&BOLD, 1, 3, at(k as i32)));
    }
    w(
        "wide.mgh",
        &mgh(&WIDE, 1, 3, |c, r, s, _| {
            ((c * 31 + r * 17 + s * 53) % 97) as f32 + 0.25
        }),
    );
    for (k, name) in ["gm", "wm", "csf"].iter().enumerate() {
        w(&format!("wide.{name}.mgz"), &mgh(&WIDE, 1, 3, at(k as i32)));
        // grey matter in a few voxels only
        let few = |c: i32, r: i32, s: i32, f: i32| match (k, (c * 7 + r * 5 + s) % 11) {
            (0, 0) => 1.0,
            (0, _) => 0.0,
            _ => at(k as i32)(c, r, s, f) / 2.0,
        };
        w(&format!("few.{name}.mgz"), &mgh(&WIDE, 1, 3, few));
    }
    // the registrations
    w(
        "wide.dat",
        b"subj\n1.250000\n1.250000\n0.150000\n1 0 0 0.25\n0 1 0 0\n0 0 1 -0.25\n0 0 0 1\nround\n",
    );
    w(
        "reg.dat",
        b"subj\n2.000000\n2.500000\n0.150000\n9.600000e-01 2.800000e-01 0.000000e+00 5.000000e-01\n0.000000e+00 0.000000e+00 1.000000e+00 -2.500000e-01\n-2.800000e-01 9.600000e-01 0.000000e+00 7.500000e-01\n0 0 0 1\nround\n",
    );
    let (b, a) = ((&BOLD, "bold.mgh"), (&ORIG, "orig.mgh"));
    w(
        "to.lta",
        lta(b, a, false, "subject subj\nfscale 0.1\n").as_bytes(),
    );
    w("from.lta", lta(a, b, true, "").as_bytes());
    let c = Geometry {
        dims: [9, 9, 9],
        ..BOLD
    };
    w(
        "else.lta",
        lta((&c, "x.mgh"), (&c, "y.mgh"), false, "").as_bytes(),
    );
    w("shift.lta", lta(b, b, true, "").as_bytes());
    std::fs::create_dir_all(dir.join("home")).expect("a folder");
}
