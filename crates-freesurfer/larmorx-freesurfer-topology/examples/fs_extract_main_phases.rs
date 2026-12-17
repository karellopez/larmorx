// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_extract_main_component`'s phases timed one by one (relay 64 of track C, for its speed and
//! memory figures): `fs_extract_main_phases <surface> <read|extract|owned|all> [threads]` reads
//! the surface (`MRISread`), then with `extract` or `all` takes its main component as FreeSurfer's
//! copy (`owned`: in the input's arrays, as the program does), then with `all` writes it to
//! `<surface>.phases` (`MRISwrite`); prints each phase's wall time on standard error.
//! The peak memory of each stopping point is `/usr/bin/time -v`'s, run by run. `sizes` prints the
//! sizes of the surface's vertex, topology, face and face-normal cache records.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::extract::{
    Extracted, extract_main_component, extract_main_component_owned,
};
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::readwrite;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("sizes") {
        use larmorx_freesurfer_surf::aaa::{FaceNormCacheEntry, FaceNormDeferredEntry};
        use larmorx_freesurfer_surf::mris::{Face, Vertex, VertexTopology};
        println!(
            "Vertex {} VertexTopology {} Face {} FaceNormCacheEntry {} FaceNormDeferredEntry {}",
            size_of::<Vertex>(),
            size_of::<VertexTopology>(),
            size_of::<Face>(),
            size_of::<FaceNormCacheEntry>(),
            size_of::<FaceNormDeferredEntry>()
        );
        return;
    }
    if a.len() < 3 {
        eprintln!("usage: fs_extract_main_phases <surface> <read|extract|owned|all> [threads]");
        std::process::exit(2);
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = a.get(3).and_then(|t| t.parse().ok()).unwrap_or(1);
    let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
    let mut sg = SurfGlobals::default();
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let t = Instant::now();
    let mut mris = readwrite::read(&mut g, &mut sg, &mut io, None, &a[1], true)
        .expect("no fatal error")
        .expect("a surface");
    eprintln!("read {:.3} s", t.elapsed().as_secs_f64());
    if a[2] == "read" {
        return;
    }
    let t = Instant::now();
    if a[2] == "owned" {
        let main = extract_main_component_owned(&mut g, &mut sg, &mut io, mris, false, None)
            .expect("no fatal error");
        eprintln!("owned {:.3} s", t.elapsed().as_secs_f64());
        drop(main);
        return;
    }
    let Ok(Extracted::New(mut main)) =
        extract_main_component(&mut g, &mut sg, &mut io, &mut mris, false, false, None)
    else {
        panic!("no component");
    };
    eprintln!("extract {:.3} s", t.elapsed().as_secs_f64());
    if a[2] == "extract" {
        return;
    }
    let t = Instant::now();
    readwrite::write(
        &mut g,
        &mut io,
        None,
        &mut main,
        &format!("{}.phases", a[1]),
    )
    .expect("written");
    eprintln!("write {:.3} s", t.elapsed().as_secs_f64());
}
