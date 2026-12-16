// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The phases of `mris_defects_pointset` timed (relay 65 of track C): `fs_defects_pointset_phases
//! <surface> <defects> <label> [threads]` prints the seconds of the surface read, the overlay
//! read, the label read, the mask and the surface's release (the rest of the program is a pass
//! over the vertices and a small file).

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::labelsurf::mris_label2mask;
use larmorx_freesurfer_surf::readwrite;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: fs_defects_pointset_phases <surface> <defects> <label> [threads]");
        std::process::exit(2);
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = a.get(4).and_then(|t| t.parse().ok()).unwrap_or(1);
    let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
    let mut sg = SurfGlobals::default();
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let t = Instant::now();
    let surf = {
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        readwrite::read(&mut g, &mut sg, &mut io, None, &a[1], true)
            .expect("no fatal error")
            .expect("a surface")
    };
    eprintln!("surface {:.3} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let _overlay = mri_read_volume(&mut g, &mut out, &mut err, &env, None, &a[2])
        .expect("no fatal error")
        .expect("a volume");
    eprintln!("overlay {:.3} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let label = label_read(&mut g, &env, &mut out, &mut err, None, None, &a[3])
        .expect("no fatal error")
        .expect("a label");
    eprintln!("label {:.3} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let _mask = mris_label2mask(&mut g, &mut io, &surf, &label, None, 0, false).expect("a mask");
    eprintln!("mask {:.3} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let mut surf = Some(surf);
    larmorx_freesurfer_surf::alloc::free(&mut g, io.err, &mut surf);
    eprintln!("free {:.3} s", t.elapsed().as_secs_f64());
}
