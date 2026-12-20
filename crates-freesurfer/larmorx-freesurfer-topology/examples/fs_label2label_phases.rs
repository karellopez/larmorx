// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The phases of `mri_label2label`'s two recorded calls timed (relay 66 of track C):
//!
//! - `fs_label2label_phases map <src sphere.reg> <src white> <src label> <trg white> <trg
//!   sphere.reg> [threads]`: the reads, `LabelFillUnassignedVertices` (its spacing statistics),
//!   the rescaling, the two hash tables, the forward and reverse loops, the duplicates;
//! - `fs_label2label_phases cortex <surface> <aseg> [threads]`: the reads, the metric properties,
//!   `MRIScortexLabel`, then `MRIScortexLabelDECC`'s erosion, dilation and segments.
//!
//! Seconds on standard error, one line per phase.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::label::{label_has_vertex, label_read, label_remove_duplicates};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::cortexlabel::{cortex_label, segment_marked};
use larmorx_freesurfer_surf::discrete::clear_marks;
use larmorx_freesurfer_surf::labelmap::label_fill_unassigned_vertices;
use larmorx_freesurfer_surf::labelsurf::{label_dilate, label_erode, label_mark};
use larmorx_freesurfer_surf::metric::average_radius;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mp::{compute_metric_properties, scale_brain};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::{CURRENT_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_surf::vpos::read_white_coordinates;

fn lap(t: &mut Instant, what: &str) {
    eprintln!("{what} {:.3} s", t.elapsed().as_secs_f64());
    *t = Instant::now();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let usage = "usage: fs_label2label_phases map <src reg> <src white> <label> <trg white> <trg reg> [threads] | cortex <surface> <aseg> [threads]";
    if a.len() < 4 {
        eprintln!("{usage}");
        std::process::exit(2);
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::from_pairs([("OMP_NUM_THREADS", "1"), ("SUBJECTS_DIR", "/")]);
    let mut sg = SurfGlobals::default();
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut t = Instant::now();
    let read = |g: &mut Globals, sg: &mut SurfGlobals, io: &mut Io, name: &str| {
        readwrite::read(g, sg, io, None, name, true)
            .expect("no fatal error")
            .expect("a surface")
    };
    if a[1] == "cortex" {
        g.threads = a.get(4).and_then(|t| t.parse().ok()).unwrap_or(1);
        let mut s = read(&mut g, &mut sg, &mut io, &a[2]);
        lap(&mut t, "surface");
        let aseg = mri_read_volume(&mut g, io.out, io.err, &env, None, &a[3])
            .expect("no fatal error")
            .expect("a volume");
        lap(&mut t, "aseg");
        compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("no fatal error");
        lap(&mut t, "metric");
        let mut lc = cortex_label(&mut g, &mut sg, &mut io, &mut s, &aseg, -1, 1)
            .expect("no fatal error")
            .expect("a label");
        lap(&mut t, "MRIScortexLabel");
        label_erode(&mut g, &mut io, &mut lc, &mut s, 4).expect("no fatal error");
        lap(&mut t, "erode 4");
        label_dilate(&mut g, &mut io, &mut lc, &mut s, 4, CURRENT_VERTICES, None)
            .expect("no fatal error");
        lap(&mut t, "dilate 4");
        clear_marks(&mut s);
        label_mark(&mut g, &lc, &mut s);
        let segs = segment_marked(&mut g, &mut io, &mut s, 1.0).expect("no fatal error");
        lap(&mut t, &format!("segments ({})", segs.len()));
        return;
    }
    g.threads = a.get(7).and_then(|t| t.parse().ok()).unwrap_or(1);
    let mut src = read(&mut g, &mut sg, &mut io, &a[2]);
    lap(&mut t, "source reg");
    read_white_coordinates(&mut g, &mut sg, &mut io, None, &mut src, Some(&a[3]))
        .expect("no fatal error");
    lap(&mut t, "source white");
    let mut lb = label_read(&mut g, &env, io.out, io.err, None, None, &a[4])
        .expect("no fatal error")
        .expect("a label");
    lap(&mut t, "label");
    label_fill_unassigned_vertices(
        &mut g,
        &mut sg,
        &mut io,
        &mut src,
        &mut lb,
        WHITE_VERTICES,
        None,
    )
    .expect("no fatal error");
    lap(&mut t, "fill unassigned");
    let r = average_radius(&src) as f32;
    scale_brain(&mut src, 100.0 / r);
    lap(&mut t, "rescale");
    let ts = read(&mut g, &mut sg, &mut io, &a[5]);
    lap(&mut t, "target white");
    let mut treg = read(&mut g, &mut sg, &mut io, &a[6]);
    lap(&mut t, "target reg");
    let r = average_radius(&treg) as f32;
    scale_brain(&mut treg, 100.0 / r);
    let th = Mht::create_vertex_table_resolution(&mut g, io.err, &treg, CURRENT_VERTICES, 16.0)
        .expect("a table");
    let sh = Mht::create_vertex_table_resolution(&mut g, io.err, &src, CURRENT_VERTICES, 16.0)
        .expect("a table");
    lap(&mut t, "rescale + hashes");
    let n = lb.n_points as usize;
    let mut tv = Vec::with_capacity(n);
    for k in 0..n {
        let (v, _) = th
            .find_closest_vertex_no2(&mut g, io.out, io.err, &treg, &src, lb.lv[k].vno)
            .expect("found");
        tv.push(v);
    }
    lap(&mut t, &format!("forward ({n})"));
    let mut found = Vec::with_capacity(ts.nvertices as usize);
    for v in 0..ts.nvertices {
        let (s, _) = sh
            .find_closest_vertex_no2(&mut g, io.out, io.err, &src, &treg, v)
            .expect("found");
        found.push(s);
    }
    lap(&mut t, &format!("reverse lookups ({})", found.len()));
    let pos = sh.vertex_positions(&src).expect("positions");
    let mut same = 0;
    for v in 0..ts.nvertices {
        let q = treg.vertex(v as usize);
        let (s, _) = sh
            .find_closest_vertex_no_xyz_at(&mut g, io.err, &src, &pos, [q.x, q.y, q.z])
            .expect("found");
        same += usize::from(s == found[v as usize]);
    }
    lap(
        &mut t,
        &format!("reverse lookups at positions ({same} same)"),
    );
    let hits = found
        .iter()
        .take(2000)
        .filter(|&&s| label_has_vertex(s, &lb) >= 0)
        .count();
    lap(&mut t, &format!("2000 LabelHasVertex scans ({hits})"));
    label_remove_duplicates(&mut g, io.err, &mut lb);
    lap(&mut t, "duplicates (source)");
}
