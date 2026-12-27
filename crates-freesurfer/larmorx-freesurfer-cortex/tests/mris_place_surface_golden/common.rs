// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s golden cases: `mris_autodet_gwstats`' 32^3 volumes and closed surfaces
//! (`mris_autodet_gwstats_golden/common.rs`: a white block in gray matter, 866 vertices), with a
//! segmentation of every label the program looks for, two annotations, labels, an overlay, a
//! statistics file and a T1 with voxels of 255, all made with exact arithmetic (the same bytes on
//! every platform). [`cases`] are the program's runs (the three map modes, the preprocessed volume,
//! the help, the checks and the failures), compared with FreeSurfer's official program;
//! [`unit_cases`] the state before each positioning, compared with FreeSurfer's program built with
//! its positioning replaced (`validation/probes/fs-place-surface/place_unit.cpp`);
//! [`placed_cases`] whole placements, compared with the official program; [`step_cases`] the time
//! step alone with random gradients, compared with FreeSurfer's function (`step_unit.cpp`). Shared by the
//! test `mris_place_surface_golden` and the example `fs_place_surface_golden`, with which
//! `validation/probes/fs-place-surface/prog.py` runs both.
#![allow(dead_code)]

#[path = "../mris_autodet_gwstats_golden/common.rs"]
pub mod gw;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_cortex::autodet::AutoDetGwStats;
use larmorx_freesurfer_cortex::mris_place_surface::main::run_probed;
use larmorx_freesurfer_deform::asynch::{Counts, Motion, Stepper};
use larmorx_freesurfer_deform::layout::Layout;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::readwrite;
use sha2::{Digest, Sha256};

pub use gw::Case;

/// A file's digest ([`gw::digest`]); of a surface written in FreeSurfer's binary format without the
/// time in its first line (`created by <user> on <time>`).
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return gw::digest(path);
    };
    let end = b.iter().position(|&c| c == b'\n').unwrap_or(0);
    let on = b[..end].windows(4).position(|w| w == b" on ");
    match on {
        Some(on) if b.starts_with(b"\xff\xff\xfecreated by ") => {
            let mut h = Sha256::new();
            h.update(&b[..on]);
            h.update(&b[end..]);
            h.finalize().iter().map(|b| format!("{b:02x}")).collect()
        }
        _ => gw::digest(path),
    }
}

/// The environment of every run (the probe gives the official program the same values).
pub const ENV: [(&str, &str); 3] = [
    ("OMP_NUM_THREADS", "1"),
    ("USER", "golden"),
    ("SUBJECTS_DIR", "."),
];

/// A case from its arguments in one text and its outputs.
fn c(args: &str, outputs: &str) -> Case {
    let words = |s: &str| s.split_whitespace().map(str::to_owned).collect();
    Case {
        args: words(args),
        outputs: words(outputs),
    }
}

/// The white surface's common arguments.
const WHITE: &str = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white";
/// The pial surface's.
const PIAL: &str = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --pial \
                    --repulse-surf lh.cube --white-surf lh.cube";
/// The pial surface's with the volume's geometry in its surfaces and the segmentation.
const MMVOL: &str = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --pial \
                     --repulse-surf lh.vgcube --white-surf lh.vgcube --seg aseg.mgh";
/// The preprocessing and the segmentation.
const VOLS: &str = "--wm wm.mgh --seg aseg.mgh";

/// The cases whose `reproduce` run must equal the official program's (the ones that end before
/// the positioning).
pub fn cases() -> Vec<Case> {
    let mut v = vec![
        // the map modes
        c("--curv-map lh.bumpy 2 10 lh.o1", "lh.o1"),
        c("--curv-map rh.bumpy 1 0 rh.o2", "rh.o2"),
        c("--curv-map lh.cube 3 3 lh.o3 --bogus", "lh.o3"),
        c("--curv-map lh.cube x 3 lh.o4", "lh.o4"),
        c("--area-map lh.bumpy lh.o5", "lh.o5"),
        c("--area-map lh.cube lh.o6.mgh", "lh.o6.mgh"),
        c("--thickness lh.cube lh.bumpy 20 5 lh.o7", "lh.o7"),
        c("--thickness lh.bumpy lh.cube 3 .2 lh.o8", "lh.o8"),
        c("--THICKNESS rh.cube rh.bumpy 0 5 rh.o9", "rh.o9"),
        // their failures
        c("--curv-map lh.bumpy 2 10", ""),
        c("--curv-map lh.missing 2 10 lh.x", "lh.x"),
        c("--area-map lh.bumpy", ""),
        c("--area-map lh.missing lh.x", "lh.x"),
        c("--thickness lh.cube lh.bumpy 20 5", ""),
        c("--thickness lh.missing lh.bumpy 20 5 lh.x", "lh.x"),
        c("--thickness lh.cube lh.missing 20 5 lh.x", "lh.x"),
        c("--curv-map lh.bumpy 2 10 nodir/lh.x", "nodir/lh.x"),
        // the help, the version, no argument
        c("", ""),
        c("--help", ""),
        c("--HELP --i x", ""),
        c("--version", ""),
        c("--Version --i x", ""),
        // the checks
        c("--lh", ""),
        c("--white", ""),
        c("--white --i lh.cube", ""),
        c("--white --i a --o b --s subj lh orig out", ""),
        c("--white --o b --s subj lh orig out", ""),
        c("--pial --i a --o b", ""),
        c(
            "--pial --i a --o b --repulse-surf r --pin-medial-wall lh.cortex.label",
            "",
        ),
        c("--white --i a --o b --fill-lat-vents 1 1 0", ""),
        c("--white --i a --o b --checkopts", ""),
        c("--white --i a --o b --checkopts --nocheckopts --lh", ""),
        c("--white --i a --o b --pin-medial-wall missing.label", ""),
        c("--white --i a --o b --stopmask missing.mgh", ""),
        c("--white --i a --o b --cover-seg missing.mgh", ""),
        c("--mmvol t1.mgh pd", ""),
        c("--mmvol t1.mgh t2 --i a --o b", ""),
        c("--adgws-in missing.dat", ""),
        // the options' errors
        c("--i", ""),
        c("--s a b c", ""),
        c("--rip-projection 1 2", ""),
        c("--fit a b c", ""),
        c("--tps 1 2 3", ""),
        c("--bogus", ""),
        c("-white", ""),
        c("--WHITE", ""),
        c("--long", ""),
        c(
            "--debug --threads 2 --Intensity .3 --hinge 1 --spring_nzr 2 --spring 3 --tspring .4 --nspring .5 --curv 6 --surf-repulse 7 --repulse 8 --location 9 --location-mov-len .5 --max-threads --max-threads-1 --nope",
            "",
        ),
        c("--intensity abc --surf-repulse abc --nope", ""),
        // the inputs that do not read
        c(
            "--white --adgws-in gw.dat --i lh.missing --o lh.x --invol t1.mgh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol missing.mgh --lh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg missing.mgh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --wm missing.mgh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --aparc missing.annot",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --white-surf lh.missing",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --repulse-surf lh.missing",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --blend-surf .5 lh.missing",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg aseg.mgh --rip-label missing.label",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg aseg.mgh --rip-surf lh.missing",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg aseg.mgh --rip-overlay missing.mgh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg aseg.mgh --rip-overlay t1.mgh",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --seg aseg.mgh --rip-bg --no-rip-midline",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --lh --no-rip --alt-border-low missing.label .5",
            "lh.x",
        ),
        c(
            "--white --adgws-in gw.dat --adgws-out nodir/g.dat --i lh.cube --o lh.x --invol t1.mgh --lh",
            "nodir/g.dat",
        ),
        // the statistics detected (--s), written, and the preprocessed volume alone
        c(
            "--white --s subj lh orig out --adgws-out g1.dat --outvol-only v1.mgh",
            "g1.dat v1.mgh",
        ),
        c(
            "--white --s missing lh orig out --outvol-only x.mgh",
            "x.mgh",
        ),
        c(
            "--white --sd subj --s . lh orig out --outvol-only x.mgh",
            "x.mgh",
        ),
    ];
    // the preprocessed volume
    for (k, (base, more)) in [
        (WHITE, ""),
        (WHITE, "--restore-255"),
        (PIAL, "--restore-255"),
        (WHITE, "--invol t1f.mgh"),
        (WHITE, "--fill-lat-vents 0 1 0"),
        (PIAL, "--fill-lat-vents 2 1 0"),
        (WHITE, "--fill-lat-vents 1 1 1"),
        (WHITE, "--nsmooth 2 --blend-surf .25 lh.cube"),
    ]
    .into_iter()
    .enumerate()
    {
        let bins = if more.contains("lat-vents 0") {
            "bin0.mgz"
        } else if more.contains("lat-vents") {
            "bin0.mgz bin.mgz"
        } else {
            ""
        };
        v.push(c(
            &format!("{base} {VOLS} {more} --outvol-only w{k}.mgh"),
            &format!("w{k}.mgh {bins}"),
        ));
    }
    v
}

/// The cases of the state before each positioning (FreeSurfer gives one answer to each: `prog.py
/// --unit` runs every one several times).
pub fn unit_cases() -> Vec<Case> {
    [
        // recon-all's three calls (the v8 stream's options on the white ones)
        format!("{WHITE} {VOLS} --threads 1 --nsmooth 5 --rip-bg-no-annot --rip-bg --rip-bg-lof --restore-255"),
        format!("{WHITE} {VOLS} --nsmooth 0 --rip-label lh.cortex.label --rip-bg --rip-surf lh.cube --aparc lh.aparc.annot --rip-bg-lof"),
        format!("{PIAL} {VOLS} --nsmooth 0 --rip-label lh.cortex.label --pin-medial-wall lh.cortex.label --aparc lh.aparc.annot"),
        // the midline with an annotation, both surfaces, both hemispheres
        format!("{WHITE} {VOLS} --aparc lh.aparc.annot --rip-bg"),
        format!("{PIAL} {VOLS} --aparc lh.aparc.annot"),
        format!("{WHITE} {VOLS} --rh --i rh.bumpy"),
        format!("{WHITE} {VOLS} --i lh.cube --rip-wmsa --rip-lesion --no-rip-freeze"),
        format!("{WHITE} {VOLS} --rip-lesion --rip-projection -1 3 .25 --no-rip-midline"),
        format!("{PIAL} {VOLS} --rip-wmsa --rip-bg --rip-bg-no-annot"),
        // an annotation without entorhinal, unknown or the basal ganglia's regions
        format!("{WHITE} {VOLS} --aparc lh.plain.annot --no-rip-midline --rip-bg --rip-bg-lof"),
        format!("{WHITE} {VOLS} --rip-overlay over.mgh --no-rip-midline"),
        // no volume but the T1, no segmentation, a float T1
        format!("{WHITE} --no-rip"),
        format!("{WHITE} --invol t1f.mgh --no-rip"),
        format!("{PIAL} --invol t1f.mgh --no-rip"),
        // the target intensities' options
        format!("{WHITE} {VOLS} --first-peak-d1"),
        format!("{WHITE} --no-rip --first-peak-d2"),
        format!("{WHITE} --no-rip --first-peak-d1 --first-peak-d2 --max-cbv-dist 3"),
        format!("{PIAL} --no-rip --stopmask stop.mgh"),
        format!("{WHITE} --no-rip --alt-border-low lh.cortex.label .4"),
        format!("{WHITE} --no-rip --neg-sign"),
        format!("{WHITE} --no-rip --white_border_hi 100 --white_outside_low 30 --white_inside_hi 118.5 --white_outside_hi 90 --white_border_low_factor .75"),
        format!("{WHITE} --no-rip --white_border_low 60"),
        format!("{PIAL} --no-rip --pial_border_hi 74 --pial_border_low 20 --pial_outside_low 5 --pial_inside_hi 101 --pial_outside_hi 50"),
        format!("{WHITE} --no-rip --max-cbv-dist .7 --n_averages 9 --subiters 2"),
        format!("{WHITE} --no-rip --n_averages 1 --intensity .1 --repulse 2 --nspring 3 --spring 4 --location .2 --mm-weights"),
        format!("{PIAL} --no-rip --mm-weights --tspring 3 --surf-repulse 2"),
        // the surface's preparation
        format!("{WHITE} --no-rip --nsmooth 3 --smooth-after-rip"),
        format!("{WHITE} --no-rip --blend-surf .25 lh.cube"),
        // the distance maps, the shrunk triangles
        format!("{WHITE} --no-rip --cbv-zero"),
        format!("{PIAL} --no-rip --cbv-zero --invol t1f.mgh"),
        format!("{WHITE} --no-rip --cover-seg aseg.mgh"),
        format!("{PIAL} --no-rip --rh --i rh.bumpy --cover_seg aseg.mgh --cbv-zero"),
        format!("{WHITE} --no-rip --shrink .5"),
        format!("{WHITE} --no-rip --shrink 10"),
        // the statistics detected from --s
        "--white --s subj lh orig out".to_owned(),
        "--pial --s subj lh white out --repulse-surf lh.cube --use-aparc --white_border_low_factor .5".to_owned(),
    ]
    .iter()
    .map(|a| c(a, ""))
    .collect()
}

/// The placements run whole: every case of [`unit_cases`] with its surface, then the weights, the
/// second outputs and the output formats the recorded calls of recon-all do not use (relay 79 of
/// track D).
pub fn placed_cases() -> Vec<Case> {
    // (`--cover-seg` with one volume for the targets and the positioning frees it: FS-1865)
    let covers = |c: &Case| c.args.iter().any(|a| a.starts_with("--cover"));
    let mut v: Vec<Case> = unit_cases().into_iter().filter(|c| !covers(c)).collect();
    for c in &mut v {
        let subj = c.args.iter().any(|a| a == "--s");
        let out = if subj { "subj/surf/lh.out" } else { "lh.out" };
        c.outputs = vec![out.to_owned()];
    }
    let more = [
        // the weights
        (WHITE, "--no-rip --intensity 0 --location .5", "lh.out"),
        (
            PIAL,
            "--no-rip --location .3 --location-mov-len .25",
            "lh.out",
        ),
        (WHITE, "--no-rip --spring .4", "lh.out"),
        (
            WHITE,
            "--no-rip --spring 2 --tspring 0 --nspring 0 --curv 0",
            "lh.out",
        ),
        (WHITE, "--no-rip --intensity 0", "lh.out"),
        (
            WHITE,
            "--no-rip --surf-repulse 3 --repulse-surf lh.cube",
            "lh.out",
        ),
        (PIAL, "--no-rip --repulse 2 --surf-repulse 9", "lh.out"),
        (
            PIAL,
            "--no-rip --repulse .5 --mm-weights --intensity .3",
            "lh.out",
        ),
        (
            WHITE,
            "--no-rip --intensity 1 --tspring .01 --nspring .01 --curv .1",
            "lh.out",
        ),
        // a surface that pushes through itself
        (
            WHITE,
            "--no-rip --i lh.cube --intensity 3 --repulse 0 --curv 0 --nspring 0",
            "lh.out",
        ),
        (
            PIAL,
            "--no-rip --intensity 2 --surf-repulse .1 --curv 0 --nsmooth 1",
            "lh.out",
        ),
        // the distance map of a segmentation
        (
            PIAL,
            "--wm wm.mgh --seg aseg.mgh --cover-seg aseg.mgh",
            "lh.out",
        ),
        (
            PIAL,
            "--wm wm.mgh --no-rip --rh --i rh.bumpy --cover_seg aseg.mgh",
            "lh.out",
        ),
        // the second outputs, the formats
        (
            PIAL,
            "--seg aseg.mgh --wm wm.mgh --rip-label lh.cortex.label --pin-medial-wall lh.cortex.label --ripflag-out rip.mgh --local-max lmax.mgh --target lh.targ",
            "lh.out rip.mgh lmax.mgh lh.targ",
        ),
        (
            WHITE,
            "--no-rip --o lh.other.gii --target lh.targ.asc",
            "lh.targ.asc",
        ),
        (WHITE, "--no-rip --o lh.out.asc", "lh.out.asc"),
        (WHITE, "--no-rip --o lh.out.vtk", "lh.out.vtk"),
        // the writing's failures
        (WHITE, "--no-rip --o nodir/lh.out", "nodir/lh.out"),
        (WHITE, "--no-rip --o lh.out.stl", "lh.out.stl"),
        (
            WHITE,
            "--no-rip --ripflag-out nodir/r.mgh --local-max nodir/l.mgh --target nodir/lh.t",
            "lh.out",
        ),
    ];
    v.extend(more.map(|(base, args, outs)| c(&format!("{base} {args}"), outs)));
    v.extend(edge_cases());
    v.extend(point_cases());
    v.extend(multimodal_cases());
    v.extend(refine_cases());
    v
}

/// The forces from the edges and faces (`--hinge`, `--spring_nzr`), alone in `--fit`.
fn edge_cases() -> Vec<Case> {
    let fit = |args: &str| {
        let out = args.split(' ').next_back().expect("a name");
        c(&format!("--fit {args}"), out)
    };
    vec![
        c(&format!("{WHITE} --no-rip --hinge 10"), "lh.out"),
        c(
            &format!("{WHITE} {VOLS} --rip-label lh.cortex.label --spring_nzr 1"),
            "lh.out",
        ),
        c(
            &format!("{PIAL} --no-rip --hinge 4 --spring_nzr 3 --spring .3"),
            "lh.out",
        ),
        c(
            &format!("{WHITE} --no-rip --hinge -4 --spring_nzr -3"),
            "lh.out",
        ),
        fit("lh.bumpy t1b.mgh lh.cube .1 1 1 1 2 lh.out"),
        // (an edge without length: FS-1867)
        fit("lh.short t1b.mgh lh.cube 0 1 5 2 3 lh.out"),
        fit("lh.cube t1.mgh lh.cube x 1 -5 2 1 lh.out.stl"),
        fit("lh.cube t1.mgh lh.cube 0 1 5 2 1 nodir/lh.out"),
    ]
}

/// The points a user sets (`--tps`) and their files.
fn point_cases() -> Vec<Case> {
    let files = "--tps-targetpointset t.json --tps-vertexpointset v.json --tps-mask m.mgh";
    let outs = "lh.out t.json v.json m.mgh";
    let vg = WHITE.replace("lh.bumpy", "lh.vgbumpy");
    vec![
        c(
            &format!("{WHITE} --no-rip --tps 1 points.json 2 1 1 60 1 1 {files}"),
            outs,
        ),
        c(
            &format!("{WHITE} --no-rip --tps-debug --tps .5 points.json 3 1 0 60 0 1 {files}"),
            outs,
        ),
        c(
            &format!(
                "{PIAL} --no-rip --tps-debug --tps 3 ring.json 1 1 1 80 1 .1 {files} --hinge 1"
            ),
            outs,
        ),
        c(
            &format!(
                "{vg} --no-rip --tps-debug --tps 2 scanner.json 4 1 1 40 1 .5 {files} --tps-vector p.trk --tps-patch lh.patch"
            ),
            &format!("{outs} p.trk lh.patch"),
        ),
        c(
            &format!(
                "{WHITE} --no-rip --tps 1 points.json 2 1 1 60 1 1 --tps-mask nodir/a.mgh --tps-targetpointset nodir/a.json --tps-patch nodir/lh.p"
            ),
            "lh.out",
        ),
        c(
            &format!("{WHITE} --no-rip --tps 0 points.json 2 1 1 60 1 1"),
            "lh.out",
        ),
        c("--tps-debug --area-map lh.cube lh.area", "lh.area"),
    ]
}

/// The targets on a T2 or FLAIR volume (`--mmvol`: recon-all's `-T2pial`, `-FLAIRpial`).
fn multimodal_cases() -> Vec<Case> {
    [
        "--mmvol t2.mgh T2 --wm wm.mgh --rip-label lh.cortex.label --pin-medial-wall lh.cortex.label --aparc lh.aparc.annot",
        "--no-rip --mmvol t2.mgh T2 --hinge 1 --tps 1 points.json 2 1 1 60 1 1",
        "--no-rip --mmvol t2.mgh t2 --mm_min_inside 60 --mm_max_inside 160 --mm_min_outside 90 --mm_max_outside 200",
        "--no-rip --mmvol flair.mgh FLAIR",
        "--no-rip --rh --mmvol flair.mgh flair --mm_min_inside 20 --mm_max_inside 90 --mm_min_outside 0 --mm_max_outside 120 --location 1",
    ]
    .iter()
    .map(|a| {
        c(
            &format!("{MMVOL} {a} --target lh.targ"),
            "lh.out lh.targ",
        )
    })
    .collect()
}

/// The targets on several volumes (`--mm-refine`).
fn refine_cases() -> Vec<Case> {
    [
        "--no-rip --white-surf lh.vgsmall --mm-refine 1 T2 t2.mgh",
        "--no-rip --white-surf lh.vgsmall --mm-refine 2 t1 t1b.mgh flair flair.mgh --mm-min-p-grey 5 --seg aparc.mgh",
        "--no-rip --white-surf lh.vgsmall --mm-refine 1 t1 t1b.mgh --mm-min-p-grey 9.5",
        "--white-surf lh.vgsmall --mm-refine 3 flair flair.mgh t2 t2.mgh t1 t1b.mgh --seg aparc.mgh --rip-label lh.cortex.label --pin-medial-wall lh.cortex.label --aparc lh.aparc.annot",
        "--no-rip --i lh.vgfold --mm-refine 1 t2 t2.mgh --location .1 --seg aparc.mgh",
    ]
    .iter()
    .map(|a| {
        c(
            &format!("{MMVOL} {a} --target lh.targ"),
            "lh.out lh.targ lh.out.target",
        )
    })
    .collect()
}

/// A few of them, for the builds without optimization: recon-all's pial call, a target location,
/// the second outputs.
pub fn few_placed_cases() -> Vec<Case> {
    let all = placed_cases();
    let wanted = |c: &Case| {
        let has = |x: &str| c.args.iter().any(|a| a == x);
        (has("--pial") && has("--aparc") && has("--pin-medial-wall"))
            || (has("--location") && has("--intensity") && !has("--mm-weights"))
            || has("--ripflag-out")
            || (has("--mmvol") && has("--hinge"))
            || (has("--mm-refine") && has("--pin-medial-wall"))
    };
    all.into_iter().filter(wanted).collect()
}

/// The placements the default is hashed on: recon-all's first call and the cases of the
/// positioning's own corrections (FS-1558, FS-1863, FS-1865, FS-1866, FS-1871, FS-1878).
pub fn fix_placed_cases() -> Vec<Case> {
    let mut v: Vec<Case> = placed_cases()
        .into_iter()
        .enumerate()
        .filter(|(k, c)| {
            let has = |x: &str| c.args.iter().any(|a| a == x);
            *k == 0 || has("nodir/r.mgh") || (has("--mm-refine") && has("lh.vgfold"))
        })
        .map(|(_, c)| c)
        .collect();
    for args in [
        "--intensity 0 --location 1 --location-mov-len 1.5",
        "--cover-seg aseg.mgh",
        "--repulse 2 --surf-repulse 3 --repulse-surf lh.cube",
        "--tps 1 points.json 2 1 1 60 1 1",
    ] {
        v.push(c(&format!("{WHITE} --no-rip {args}"), "lh.out"));
    }
    v.push(tracks_case());
    v
}

/// The track file of `--tps-vector` (FS-2196), for points in the scanner's coordinates.
pub fn tracks_case() -> Case {
    let vg = WHITE.replace("lh.bumpy", "lh.vgbumpy");
    c(
        &format!("{vg} --no-rip --tps 2 scanner.json 4 0 0 40 0 .5 --tps-vector p.trk"),
        "lh.out p.trk",
    )
}

/// The vertices of a surface written in FreeSurfer's binary format, in the scanner's coordinates: its own, for the
/// inputs' volume lies in the scanner as a conformed one whose middle is the origin.
pub fn scanner_vertices(path: &Path) -> Vec<[f32; 3]> {
    let b = std::fs::read(path).expect("a surface");
    let text = b.windows(2).position(|w| w == b"\n\n").expect("a text") + 2;
    let n = i32::from_be_bytes(b[text..text + 4].try_into().expect("4 bytes"));
    b[text + 8..text + 8 + 12 * n as usize]
        .as_chunks::<12>()
        .0
        .iter()
        .map(|v| {
            std::array::from_fn(|k| {
                f32::from_be_bytes(v[4 * k..4 * k + 4].try_into().expect("4 bytes"))
            })
        })
        .collect()
}

/// A case FreeSurfer has no single answer to (FS-1552): at the first scale one vertex is compared
/// with a sample no vertex has written yet, and 20 identical runs on one thread gave two answers
/// (15 and 5). Hashed with the default only.
pub fn varying_case() -> Case {
    c(
        &format!("{WHITE} --no-rip --i lh.cube --first-peak-d2 --stopmask stop.mgh"),
        "",
    )
}

/// The unit cases the default is hashed on: recon-all's white call, those a correction can
/// reach (FS-1549, FS-1550, FS-1552, FS-1555) and [`varying_case`].
pub fn fix_unit_cases() -> Vec<Case> {
    let mut all: Vec<Option<Case>> = unit_cases().into_iter().map(Some).collect();
    let mut take = |k: usize| all[k].take().expect("each once");
    vec![
        take(0),
        take(9),
        take(15),
        varying_case(),
        take(21),
        take(34),
        take(35),
    ]
}

/// An MGH file of `w` x 1 x 1 floats (an overlay).
fn overlay(vals: &[f32]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, vals.len() as i32, 1, 1, 1, 3, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&0i16.to_be_bytes());
    b.resize(284, 0);
    for v in vals {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b
}

/// The segmentation's label of a voxel of `gw`'s block (voxels 10 to 21 on every axis): this
/// hemisphere's white matter and, around the block, its cortex, with a region of each other label
/// the program looks for on the block's sides.
fn aseg(c: i32, r: i32, s: i32) -> u8 {
    let inside = |x: i32| (10..22).contains(&x);
    let near = |x: i32| (7..25).contains(&x);
    if !(near(c) && near(r) && near(s)) {
        return 0;
    }
    let block = inside(c) && inside(r) && inside(s);
    match (c / 4, r / 4, s / 4) {
        // the sides' corners of the block: cells of 4 voxels
        (2, 2, 2) => 41,
        (2, 2, 3) => 4,
        (2, 3, 2) => 12,
        (2, 3, 3) if block => 12,
        (2, 4, 2) => 26,
        (2, 5, 4) => 138,
        (3, 2, 2) => 251,
        (3, 2, 4) => 25,
        (3, 5, 2) => 77,
        (3, 5, 4) => 247,
        (4, 2, 3) => 10,
        (4, 5, 3) => 81,
        (5, 2, 2) => 30,
        (5, 3, 3) if block => 12,
        (5, 3, 3) => 0,
        (5, 4, 4) => 16,
        (5, 5, 2) => 43,
        (5, 5, 5) => 17,
        (4, 4, 5) => 42,
        _ if block => 2,
        _ => 3,
    }
}

/// An annotation file: every vertex's colour (by its number) and the table of `names`.
fn annot(n: i32, names: &[&str], outside: bool) -> Vec<u8> {
    let colour = |k: i32| {
        [
            (20 + 9 * k) & 0xff,
            (200 - 7 * k) & 0xff,
            (3 * k + 1) & 0xff,
        ]
    };
    let mut b = Vec::new();
    b.extend_from_slice(&n.to_be_bytes());
    for v in 0..n {
        // runs of 60 vertices a region; some vertices without a colour, some with one the table
        // does not hold
        let k = (v / 60) % names.len() as i32;
        let [r, g, bl] = colour(k);
        let a = if v % 97 == 0 {
            0
        } else if outside && v % 5 == 0 {
            0x00ff_ffff
        } else {
            r + (g << 8) + (bl << 16)
        };
        b.extend_from_slice(&v.to_be_bytes());
        b.extend_from_slice(&a.to_be_bytes());
    }
    let mut int = |x: i32| b.extend_from_slice(&x.to_be_bytes());
    int(1);
    int(-2);
    int(names.len() as i32);
    let text = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as i32 + 1).to_be_bytes());
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    };
    text(&mut b, "golden.ctab");
    b.extend_from_slice(&(names.len() as i32).to_be_bytes());
    for (k, name) in names.iter().enumerate() {
        b.extend_from_slice(&(k as i32).to_be_bytes());
        text(&mut b, name);
        for x in colour(k as i32) {
            b.extend_from_slice(&x.to_be_bytes());
        }
        b.extend_from_slice(&0i32.to_be_bytes());
    }
    b
}

/// The names of the inputs written beside `gw`'s.
pub const MORE_INPUTS: [&str; 13] = [
    "t1b.mgh",
    "aseg.mgh",
    "stop.mgh",
    "over.mgh",
    "gw.dat",
    "lh.cortex.label",
    "lh.aparc.annot",
    "lh.plain.annot",
    "rh.aparc.annot",
    "subj/mri/aseg.presurf.mgz",
    "subj/surf/lh.white",
    "subj/label/lh.aparc.annot",
    "subj/surf/rh.orig",
];

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    gw::write_inputs(dir);
    std::fs::create_dir_all(dir.join("subj/label")).expect("a folder");
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    let t1 = std::fs::read(dir.join("t1.mgh")).expect("written before");
    let place = |c: i32, r: i32, s: i32| 284 + ((s * 32 + r) * 32 + c) as usize;
    let volume = |f: &dyn Fn(i32, i32, i32) -> u8| {
        let mut b = t1.clone();
        for s in 0..32 {
            for r in 0..32 {
                for c in 0..32 {
                    b[place(c, r, s)] = f(c, r, s);
                }
            }
        }
        b
    };
    // the T1 with a bright patch outside the block and voxels of 255 inside and beside it
    let t1b = volume(&|c, r, s| {
        let v = t1[place(c, r, s)];
        if (23..26).contains(&c) && (12..17).contains(&r) && (12..17).contains(&s) {
            150
        } else if (c + 2 * r + 3 * s) % 61 == 0 && (8..24).contains(&c) && (8..24).contains(&r) {
            255
        } else {
            v
        }
    });
    let seg = volume(&aseg);
    w("t1b.mgh", &t1b);
    w("aseg.mgh", &seg);
    w(
        "stop.mgh",
        &volume(&|c, r, s| u8::from((c + r) % 7 < 2 && s > 15)),
    );
    let n = 866;
    let vals: Vec<f32> = (0..n).map(|v| (v % 11) as f32 / 8.0).collect();
    w("over.mgh", &overlay(&vals));
    let stats = AutoDetGwStats {
        hemicode: 1,
        white_border_hi: 112.0,
        white_border_low: 82.25,
        white_outside_low: 52.0,
        white_inside_hi: 120.0,
        white_outside_hi: 112.0,
        pial_border_hi: 62.5,
        pial_border_low: 24.0,
        pial_outside_low: 10.0,
        pial_inside_hi: 82.0,
        pial_outside_hi: 55.75,
        mid_gray: 50.5,
        white_mean: 104.5,
        gray_mean: 66.25,
        ..Default::default()
    };
    w("gw.dat", stats.print().as_bytes());
    let mut label = String::from("#!ascii label  , from subject  vox2ras=TkReg\n");
    let inside: Vec<i32> = (0..n).filter(|v| v % 9 != 0 && *v > 120).collect();
    label.push_str(&format!("{}\n", inside.len()));
    for v in inside {
        label.push_str(&format!("{v}  0.000  0.000  0.000 0.0000000000\n"));
    }
    w("lh.cortex.label", label.as_bytes());
    let dk = [
        "unknown",
        "entorhinal",
        "medialorbitofrontal",
        "insula",
        "rostralanteriorcingulate",
        "lateralorbitofrontal",
        "precentral",
    ];
    let aparc = annot(n, &dk, false);
    w("lh.aparc.annot", &aparc);
    w("rh.aparc.annot", &aparc);
    w(
        "lh.plain.annot",
        &annot(n, &["one", "insula", "three"], true),
    );
    w("subj/mri/aseg.presurf.mgz", &seg);
    w("subj/label/lh.aparc.annot", &aparc);
    let cube = std::fs::read(dir.join("lh.cube")).expect("written before");
    // (lh.bumpy pressed flat, its two sides within 0.6 mm: the time step's cases)
    let mut thin = std::fs::read(dir.join("lh.bumpy")).expect("written before");
    let text = thin.windows(2).position(|w| w == b"\n\n").expect("a text") + 2;
    let faces = i32::from_be_bytes(thin[text + 4..text + 8].try_into().expect("four")) as usize;
    for v in 0..n as usize {
        let at = text + 8 + 12 * v + 8;
        let z = f32::from_be_bytes(thin[at..at + 4].try_into().expect("four bytes"));
        thin[at..at + 4].copy_from_slice(&(z * 0.046875).to_be_bytes());
    }
    w("lh.thin", &thin);
    // (the volume's geometry in a surface's last block: `lh.bumpy` and `lh.cube` have none)
    let mut tag = vec![0u8, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 20];
    tag.extend(
        b"valid = 1  # volume info valid\nfilename = t1.mgh\nvolume = 32 32 32\n\
          voxelsize = 1.0 1.0 1.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\n\
          zras   = 0.0 1.0 0.0\ncras   = 0.0 0.0 0.0\n",
    );
    for (name, from) in [("lh.vgbumpy", "lh.bumpy"), ("lh.vgcube", "lh.cube")] {
        let mut b = std::fs::read(dir.join(from)).expect("written before");
        b.truncate(text + 8 + 12 * n as usize + 12 * faces);
        b.extend(&tag);
        w(name, &b);
    }
    // (pressed to within 0.6 mm and turned inside out: each side ahead of the other)
    let mut b = std::fs::read(dir.join("lh.vgbumpy")).expect("written above");
    for v in 0..n as usize {
        let at = text + 8 + 12 * v + 8;
        let z = f32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"));
        b[at..at + 4].copy_from_slice(&(z * -0.078125).to_be_bytes());
    }
    w("lh.vgfold", &b);
    // (the cube, smaller: a white surface more than 1 mm from every vertex)
    let mut b = std::fs::read(dir.join("lh.vgcube")).expect("written above");
    for k in 0..3 * n as usize {
        let at = text + 8 + 4 * k;
        let x = f32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"));
        b[at..at + 4].copy_from_slice(&(x * 0.625).to_be_bytes());
    }
    w("lh.vgsmall", &b);
    // a T2 and a FLAIR of the same head: outside it bright in the one, dark in the other
    let noise = |c: i32, r: i32, s: i32| (c * 7 + r * 13 + s * 29) % 13 - 6;
    let of_t1 = |outside: i32, k: i32, f: &dyn Fn(i32) -> i32| {
        volume(&|c, r, s| {
            let v = if aseg(c, r, s) == 0 {
                outside
            } else {
                f(i32::from(t1b[place(c, r, s)]))
            };
            (v + k * noise(c, r, s)).clamp(0, 255) as u8
        })
    };
    w("t2.mgh", &of_t1(235, 1, &|v| 250 - v * 27 / 20));
    w("flair.mgh", &of_t1(22, 2, &|v| 20 + v));
    // the segmentation with its cortex numbered by hemisphere and region, 16 bits a voxel
    let parts = |c: i32, r: i32, s: i32| match aseg(c, r, s) {
        3 => 1000 + (c + r) / 8,
        42 => 2030,
        l => i32::from(l),
    };
    let mut wide = t1[..284].to_vec();
    wide[23] = 4;
    for s in 0..32 {
        for r in 0..32 {
            for c in 0..32 {
                let l = if c + r + s > 60 && aseg(c, r, s) == 3 {
                    2010
                } else {
                    parts(c, r, s)
                };
                wide.extend_from_slice(&(l as i16).to_be_bytes());
            }
        }
    }
    w("aparc.mgh", &wide);
    // points beside the surface: four (two of them nearest to one vertex), and a ring whose middle
    // is a hole among the vertices it pulls
    let bumpy = std::fs::read(dir.join("lh.bumpy")).expect("written before");
    let vertex = |v: usize| -> [f32; 3] {
        std::array::from_fn(|k| {
            let at = text + 8 + 12 * v + 4 * k;
            f32::from_be_bytes(bumpy[at..at + 4].try_into().expect("four bytes"))
        })
    };
    let set = |name: &str, space: &str, points: &[[f32; 3]]| {
        let points: Vec<String> = points
            .iter()
            .map(|p| {
                format!(
                    "{{\"coordinates\": {{\"x\": {}, \"y\": {}, \"z\": {}}}, \"legacy_stat\": 1}}",
                    p[0], p[1], p[2]
                )
            })
            .collect();
        let t = format!(
            "{{\"data_type\": \"fs_pointset\", \"points\": [{}], \"vox2ras\": \"{space}\"}}\n",
            points.join(", ")
        );
        w(name, t.as_bytes());
    };
    let out = |v: usize, d: f32| vertex(v).map(|x| x * d);
    let four = [
        out(100, 1.25),
        out(400, 0.75),
        out(400, 0.734_375),
        out(700, 1.1875),
    ];
    set("points.json", "tkreg", &four);
    set("scanner.json", "scanner_ras", &four[..2]);
    let middle = vertex(300);
    let ring: Vec<[f32; 3]> = (0..n as usize)
        .filter(|&v| {
            let p = vertex(v);
            let d: f32 = (0..3)
                .map(|k| (p[k] - middle[k]) * (p[k] - middle[k]))
                .sum();
            (6.75..13.0).contains(&d)
        })
        .map(|v| out(v, 1.1875))
        .collect();
    set("ring.json", "tkreg", &ring);
    w(
        "nopoint.json",
        b"{\"points\": [{\"coordinates\": {\"x\": 1}}], \"vox2ras\": \"tkreg\"}",
    );
    // `lh.bumpy` with an edge of no length
    let mut b = bumpy.clone();
    let from = text + 8 + 12 * 526;
    b[from..from + 12].copy_from_slice(&bumpy[text + 8 + 12 * 476..text + 8 + 12 * 477]);
    w("lh.short", &b);
    w("subj/surf/lh.white", &cube);
}

/// The inputs written the first time a case runs in `dir` (no case writes over one).
fn inputs_once(dir: &Path) {
    if !dir.join("subj/surf/lh.white").exists() {
        write_inputs(dir);
    }
}

/// The two streams as the golden hash takes them: [`gw::mask`], then the lines a run's time,
/// memory or folder changes.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    for l in gw::mask(out, err).split_inclusive('\n') {
        if let Some(p) = l.find("VMPeak = ") {
            t.push_str(&l[..p]);
            t.push_str("VMPeak = <kB>\n");
        } else if l.contains("finished in ") && l.ends_with(" min\n") {
            let p = l.find("finished in ").expect("found");
            t.push_str(&l[..p]);
            t.push_str("finished in <t> min\n");
        } else if let Some(name) = ["#ET# mris_place_surface ", "positioning took "]
            .iter()
            .find(|n| l.starts_with(**n))
        {
            t.push_str(name);
            t.push_str("<t> minutes\n");
        } else if let Some(p) = ["distance volumes t=", "t = "].iter().find_map(|n| {
            // (the multimodal targets' clock)
            let p = l.find(n)?;
            let own = p == 0 || l.starts_with("   vno = ") || l.starts_with("CPTL: ");
            (own || n.starts_with('d')).then_some(p + n.len())
        }) {
            t.push_str(&l[..p]);
            t.push_str("<t>\n");
        } else if l.starts_with("writing curvature file ") {
            t.push_str("writing curvature file <name>\n");
        } else if l.starts_with(" ah ") {
            // (`--mm-refine`: what the memory before a list holds, FS-1880)
            t.push_str(" ah <memory>\n");
        } else {
            t.push_str(l);
        }
    }
    t
}

fn settings(dir: &Path, mode: UpstreamDefects) -> Settings {
    Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs(ENV),
        dir: Some(dir.to_path_buf()),
    }
}

/// Runs `args` in `dir` (with the inputs, the outputs `outs` removed first) with `mode`: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
) -> (u8, String) {
    for name in outs {
        let _ = std::fs::remove_file(dir.join(name));
    }
    inputs_once(dir);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_cortex::mris_place_surface::main::run(
        args,
        &settings(dir, mode),
        &mut out,
        &mut err,
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// The fields of a vertex the unit probe digests, in its order.
type Get = fn(&Vertex) -> f32;
pub const FIELDS: [(&str, Get); 24] = [
    ("x", |v| v.x),
    ("y", |v| v.y),
    ("z", |v| v.z),
    ("nx", |v| v.nx),
    ("ny", |v| v.ny),
    ("nz", |v| v.nz),
    ("val", |v| v.val),
    ("val2", |v| v.val2),
    ("d", |v| v.d),
    ("mean", |v| v.mean),
    ("curv", |v| v.curv),
    ("targx", |v| v.targx),
    ("targy", |v| v.targy),
    ("targz", |v| v.targz),
    ("origx", |v| v.origx),
    ("origy", |v| v.origy),
    ("origz", |v| v.origz),
    ("whitex", |v| v.whitex),
    ("whitey", |v| v.whitey),
    ("whitez", |v| v.whitez),
    ("marked", |v| f32::from(v.marked)),
    ("marked2", |v| f32::from(v.marked2)),
    ("ripflag", |v| f32::from(v.ripflag)),
    ("annotation", |v| v.annotation as f32),
];

/// The probe's lines for one positioning: `<k> <field> <FNV-1a of the field over the vertices>`.
pub fn probe_lines(m: &Mris, k: usize) -> String {
    let mut text = String::new();
    for (name, get) in FIELDS {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for vno in 0..m.nvertices as usize {
            for b in get(m.vertex(vno)).to_bits().to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
        text.push_str(&format!("{k} {name} {h:016x}\n"));
    }
    text
}

/// The streams up to the last positioning (what follows is the positioning's and the writing's).
pub fn until_placed(text: &str) -> String {
    const END: &str = "  done positioning surface\n";
    let (out, err) = text.split_once("--\n").unwrap_or((text, ""));
    let out = out.rfind(END).map_or(out, |p| &out[..p + END.len()]);
    format!("{out}--\n{err}")
}

/// Runs `args` in `dir` (as [`run_args`]) with each positioning replaced by the probe's digests:
/// the digests and the masked streams up to the last positioning.
pub fn probe_args(dir: &Path, args: &[String], mode: UpstreamDefects) -> (String, String) {
    inputs_once(dir);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut lines, mut k) = (String::new(), 0);
    let mut hook = |m: &Mris, _: i32| {
        lines.push_str(&probe_lines(m, k));
        k += 1;
    };
    run_probed(
        args,
        &settings(dir, mode),
        &mut out,
        &mut err,
        Some(&mut hook),
        Default::default(),
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (lines, until_placed(&text))
}

/// The digest of `cases` run in `dir` with `mode`: each case's status, masked streams (without
/// their last new lines) and outputs' digests.
pub fn cases_digest(dir: &Path, cases: &[Case], mode: UpstreamDefects) -> String {
    let mut h = Sha256::new();
    for (k, case) in cases.iter().enumerate() {
        let (status, text) = run_args(dir, &case.args, &case.outputs, mode);
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in &case.outputs {
            h.update(format!("{name} {}\n", digest(&dir.join(name))));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest of the unit cases: the probe's lines and the streams of each.
pub fn unit_digest(dir: &Path, cases: &[Case], mode: UpstreamDefects) -> String {
    let mut h = Sha256::new();
    for (k, case) in cases.iter().enumerate() {
        let (lines, text) = probe_args(dir, &case.args, mode);
        h.update(format!(
            "case {k}\n{lines}{}\n",
            text.trim_end_matches('\n')
        ));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The random steps' numbers (`step_unit.cpp`'s generator).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A whole number of 1/1024ths in [-1, 1).
    fn fraction(&mut self) -> f32 {
        ((self.next() >> 53) as i32 - 1024) as f32 / 1024.0
    }

    fn point(&mut self) -> [f32; 3] {
        [0; 3].map(|_: i32| self.fraction())
    }
}

/// The time step's cases: `<surface> <seed> <pinch> <tries> <step>`.
pub fn step_cases() -> Vec<Case> {
    let mut v = Vec::new();
    for seed in 1..=4 {
        for (name, pinch, step) in [
            ("lh.cube", 0, ".5"),
            ("lh.bumpy", 20, ".5"),
            ("lh.bumpy", 5, ".5"),
            ("lh.cube", 3, ".4"),
        ] {
            v.push(c(&format!("{name} {seed}{pinch} {pinch} 4 {step}"), ""));
        }
    }
    // (a vertex turned aside out of its part of the surface: FS-1861)
    v.push(c("lh.bumpy 22 20 4 .5", ""));
    // (faces that meet where the rejected try's voxels do not show it: FS-1862)
    for args in ["lh.thin 7 5 4 .3", "lh.thin 30 5 4 .8", "lh.thin 17 5 4 .8"] {
        v.push(c(args, ""));
    }
    v
}

/// The placement's time step alone, with random gradients: one line per try as `validation/
/// probes/fs-place-surface/step_unit.cpp` prints FreeSurfer's, and the steps' counts. One in
/// `pinch` vertices (0: none) is first put within 0.008 mm of its first neighbour; each try after
/// the first starts from the same positions with half the step, the table of faces kept (`s`: how
/// the step is taken).
pub fn step_lines(
    dir: &Path,
    args: &[String],
    mode: UpstreamDefects,
    threads: usize,
    mut s: Stepper,
) -> (String, Counts) {
    let mut g = Globals::new(mode);
    g.threads = threads;
    let env = Environment::from_pairs(ENV);
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut sg = SurfGlobals::default();
    let mut mris = readwrite::read(&mut g, &mut sg, &mut io, Some(dir), &args[0], true)
        .ok()
        .flatten()
        .expect("a surface");
    let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ args[1].parse::<u64>().expect("a seed"));
    let pinch: u64 = args[2].parse().expect("a number");
    let tries: usize = args[3].parse().expect("a number");
    let mut step: f32 = args[4].parse().expect("a step");
    let n = mris.nvertices as usize;
    for v in 0..if pinch > 0 { n } else { 0 } {
        if !r.next().is_multiple_of(pinch) {
            continue;
        }
        let b = mris.topology(v).v.as_deref().expect("neighbours")[0] as usize;
        let d = r.point().map(|x| x / 256.0);
        let b = mris.vertex(b);
        let p = [b.x + d[0], b.y + d[1], b.z + d[2]];
        let a = mris.vertex_mut(v);
        [a.x, a.y, a.z] = p;
    }
    for v in 0..n {
        let a = mris.vertex_mut(v);
        [a.dx, a.dy, a.dz] = r.point();
        (a.odx, a.ody, a.odz) = (0.0, 0.0, 0.0);
        a.cropped = 0;
    }
    let lay = Layout::of(&mris).expect("the surface's lists");
    let mut m = Motion::of(&mris, &lay);
    let back = m.pos.clone();
    s.begin();
    let mut text = String::new();
    for t in 0..tries {
        m.pos.clone_from(&back);
        s.step(&mut g, &mut io, &mut mris, &lay, &mut m, 0.0, step, 0.3)
            .expect("a step");
        step *= 0.5;
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut refused = 0;
        let mut word = |w: u32| {
            for b in w.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        };
        for &i in &lay.at {
            let i = i as usize;
            for p in [m.pos[i], m.od[i], m.grad[i]] {
                p.iter().for_each(|x| word(x.to_bits()));
            }
            word(m.cropped[i] as u32);
            refused += i32::from(m.cropped[i] > 0);
        }
        text.push_str(&format!("try {t} {h:016x} refused {refused}\n"));
    }
    (text, s.counts)
}

/// The digest of the time step's cases.
pub fn step_digest(dir: &Path, mode: UpstreamDefects, how: fn() -> Stepper) -> String {
    inputs_once(dir);
    let mut h = Sha256::new();
    for (k, case) in step_cases().iter().enumerate() {
        h.update(format!(
            "case {k}\n{}",
            step_lines(dir, &case.args, mode, 1, how()).0
        ));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
