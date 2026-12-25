// SPDX-License-Identifier: Apache-2.0
//! Where the time goes: `stages <threads> <sphere.surf.gii> <other.surf.gii> [<metric.func.gii>]`, each
//! step of the resampling commands by itself (the least of five runs, in ms).

use std::path::Path;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::parallel::with_threads;
use larmorx_workbench::metadata::Metadata;
use larmorx_workbench::metric::Metric;
use larmorx_workbench::nearest::{Flat, Nearest};
use larmorx_workbench::report::Report;
use larmorx_workbench::spheres::scaled;
use larmorx_workbench::surface::Surface;
use larmorx_workbench::{gifti, xml};

fn best<T>(what: &str, f: impl Fn() -> T) -> T {
    let mut least = f64::INFINITY;
    let mut out = None;
    for _ in 0..5 {
        let t = Instant::now();
        let made = f();
        least = least.min(t.elapsed().as_secs_f64());
        out = Some(made);
    }
    println!("{what:<40} {:8.1}", least * 1000.0);
    out.expect("a run")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads = args[0].parse().expect("a number of threads");
    let report = || Report::new(UpstreamDefects::Fix);
    let nowhere = Path::new("");
    with_threads(threads, || {
        let surface = |name: &str| {
            let bytes = best(&format!("bytes of {name}"), || {
                std::fs::read(name).expect("a file")
            });
            best("  as a document", || xml::document(bytes.clone()).is_ok());
            best("  read", || {
                Surface::from_gifti(
                    gifti::read(bytes.clone(), nowhere, &mut report()).expect("GIFTI"),
                )
                .expect("a surface")
            })
        };
        let (a, b) = (surface(&args[1]), surface(&args[2]));
        let (p, q) = (best("scaled", || scaled(&a.points)), scaled(&b.points));
        let tree = best("tree of the first", || {
            Nearest::new(&p, &a.triangles, Flat::Edges)
        });
        for w in larmorx_core::wide::widths() {
            larmorx_core::wide::limit(w);
            best(&format!("the second's vertices in it, {w:?}"), || {
                tree.all(&q)
            });
        }
        let tree = best("tree of the second", || {
            Nearest::new(&q, &b.triangles, Flat::Edges)
        });
        best("the first's vertices in it", || tree.all(&p));
        best("the first written", || {
            let mut out = Vec::new();
            a.write(&mut out, &Metadata::default(), &mut report())
                .expect("written");
            out.len()
        });
        if let Some(name) = args.get(3) {
            let bytes = std::fs::read(name).expect("a file");
            let m = best("the metric read", || {
                Metric::from_gifti(
                    gifti::read(bytes.clone(), nowhere, &mut report()).expect("GIFTI"),
                    name,
                    &mut report(),
                )
                .expect("a metric")
            });
            best("the metric written", || {
                let mut out = Vec::new();
                m.write(&mut out, &Metadata::default(), &mut report())
                    .expect("written");
                out.len()
            });
        }
    })
    .expect("threads");
}
