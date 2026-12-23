// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Real surfaces read by `MRISread`'s port and by `look::read_to_look` (relay 3 of track F): whether the
//! second gives the first's vertices, normals, faces, neighbours and geometry, and each one's time.
//! `fs_look_check [--threads <n>] <surface> ...` prints `SAME` or `DIFF` for each; status 1 for a `DIFF`.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::{look, readwrite};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut threads = 1;
    if args.first().map(String::as_str) == Some("--threads") {
        threads = args[1].parse().expect("a number");
        args.drain(..2);
    }
    let env = Environment::of_process();
    let mut bad = 0;
    for name in &args {
        let read = |light: bool| {
            let mut g = Globals::new(UpstreamDefects::Reproduce);
            g.threads = threads;
            let mut sg = SurfGlobals::default();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut io = Io {
                out: &mut out,
                err: &mut err,
                env: &env,
            };
            let t = Instant::now();
            let m = if light {
                look::read_to_look(&mut g, &mut sg, &mut io, None, name, true)
            } else {
                readwrite::read(&mut g, &mut sg, &mut io, None, name, true)
            };
            let m = m.expect("read").expect("a surface");
            (m, t.elapsed().as_secs_f64(), g.errno, out, err)
        };
        let (a, b) = (read(false), read(true));
        let d = look::differs(&a.0, &b.0).or_else(|| {
            ((a.2, &a.3, &a.4) != (b.2, &b.3, &b.4)).then(|| "errno or messages".into())
        });
        bad += i32::from(d.is_some());
        println!(
            "{name}: {} ({:.3} s, {:.3} s)",
            d.map_or_else(|| "SAME".to_owned(), |d| format!("DIFF {d}")),
            a.1,
            b.1
        );
    }
    std::process::exit(i32::from(bad > 0));
}
