// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The seconds of each step of `MRIclipBrightWM` and `MRIfindBrightNonWM` on two volumes:
//! `fs_bright_time <T1> <wm>` (relay 81 of track D), and of the versions for volumes of bytes
//! (`brightwm`), whose labels must be the same.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_replace_values};
use larmorx_freesurfer_volume::brightwm::{clip_bright_wm, find_bright_non_wm};
use larmorx_freesurfer_volume::labels::mri_clip_bright_wm;
use larmorx_freesurfer_volume::mri2ops::mri_find_bright_non_wm;
use larmorx_freesurfer_volume::mriset::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let env = Environment::of_process();
    let mut read = |g: &mut Globals, p: &str| {
        mri_read_volume(g, &mut out, &mut err, &env, None, p)
            .ok()
            .flatten()
            .expect("a volume")
    };
    let (mut t1, wm) = (read(&mut g, &a[1]), read(&mut g, &a[2]));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut t = Instant::now();
    let mut say = |what: &str| {
        println!("{what:14} {:7.3} s", t.elapsed().as_secs_f64());
        t = Instant::now();
    };
    mri_clip_bright_wm(&mut g, &mut out, &mut err, &mut t1, &wm).ok();
    say("clip");
    // (clipped already: the second one's work is the same)
    clip_bright_wm(&mut g, &mut out, &mut err, &mut t1, &wm).ok();
    say("clip, bytes");
    let quick = find_bright_non_wm(&mut g, &mut out, &mut err, &t1, &wm);
    let quick = quick.ok().flatten().expect("labels");
    say("bright, bytes");
    let l = mri_find_bright_non_wm(&mut g, &mut out, &mut err, &t1, &wm);
    let mut l = l.ok().flatten().expect("labels");
    say("bright");
    println!(
        "{}",
        if quick.chunk == l.chunk {
            "the same labels"
        } else {
            "OTHER LABELS"
        }
    );
    mri_close(&mut g, &mut out, &mut err, Pair::Same(&mut l)).ok();
    say("  close");
    let tmp = mri_dilate_thresh_label(&mut g, &mut out, &mut err, Pair::New(&l), &t1, 130, 1, 100);
    let mut tmp = tmp.ok().and_then(|t| t.into_new()).expect("a copy");
    say("  dilate");
    mri_xor(
        &mut g,
        &mut out,
        &mut err,
        Tri::Second(&l, &mut tmp),
        1,
        255,
    )
    .ok();
    say("  xor");
    mri_replace_values(&mut g, &mut out, &mut err, Pair::Same(&mut tmp), 1.0, 100.0).ok();
    say("  replace");
    mri_union(&mut g, &mut out, &mut err, Tri::Second(&tmp, &mut l)).ok();
    say("  union");
    mri_voxels_in_label(&mut g, &mut err, &l, 130).ok();
    say("  count");
    mri_dilate_inv_thresh_label(
        &mut g,
        &mut out,
        &mut err,
        Pair::Same(&mut l),
        &t1,
        130,
        3,
        0,
    )
    .ok();
    say("  dilate inv");
}
