// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of the probe `validation/probes/fs-register` (relay 78 of track C): the pieces
//! `mris_register` is made of, called as `fsregister.cpp` calls FreeSurfer's, each result
//! written in the same bytes.
//!
//! ```text
//! fs_register_pieces <dump> <sphere> <curvature file> <template> <frame> <min> <max> <angles> [threads]
//! ```

use std::fs::File;
use std::io::{BufWriter, Write};

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::corr::{correlation_error, correlation_term};
use larmorx_freesurfer_deform::parms::IntegrationParms;
use larmorx_freesurfer_deform::rigid::find_min_sse;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::mrisp::{MrisP, from_parameterization, mrisp_read};
use larmorx_freesurfer_surf::mrisp_make::{
    BlurTables, Map, blur, mrisp_alloc, to_parameterization,
};
use larmorx_freesurfer_surf::{curvfile, metric, mp, nbhd, project, readwrite, valmarks};

struct Dump(BufWriter<File>);

impl Dump {
    fn bytes(&mut self, name: &str, b: &[u8]) {
        let mut tag = [0u8; 32];
        tag[..name.len()].copy_from_slice(name.as_bytes());
        self.0.write_all(&tag).unwrap();
        self.0.write_all(&(b.len() as i64).to_le_bytes()).unwrap();
        self.0.write_all(b).unwrap();
    }

    fn floats(&mut self, name: &str, v: impl Iterator<Item = f32>) {
        let b: Vec<u8> = v.flat_map(f32::to_le_bytes).collect();
        self.bytes(name, &b);
    }

    fn frame(&mut self, name: &str, m: &MrisP, f: i32) {
        let n = (m.ip.rows * m.ip.cols * 4) as usize;
        let o = n * f as usize;
        self.bytes(name, &m.ip.image.as_ref().unwrap()[o..o + n]);
    }
}

fn verts(m: &Mris) -> impl Iterator<Item = &Vertex> {
    (0..m.nvertices as usize).map(|v| m.vertex(v))
}

fn work(g: &mut Globals, io: &mut Io, a: &[String]) -> Result<(), Fatal> {
    let mut d = Dump(BufWriter::new(File::create(&a[0]).unwrap()));
    let mut sg = SurfGlobals::default();
    let sg = &mut sg;
    let mut mris = readwrite::read(g, sg, io, None, &a[1], true)?.expect("a sphere");
    let mris = &mut mris;
    if let Ok(rip) = std::fs::read_to_string(format!("{}.rip", a[1])) {
        for v in rip.split_whitespace() {
            mris.vertex_mut(v.parse().unwrap()).ripflag = 1;
        }
    }
    let fno: i32 = a[4].parse().unwrap();
    let rad = |s: &str| {
        let deg: f32 = s.parse().unwrap();
        ((2.0 * std::f64::consts::PI * f64::from(deg)) / 360.0) as f32
    };
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    project::project_onto_sphere_src_dst(g, io, mris, true, 100.0)?;
    mris.status = MrisStatus::PARAMETERIZED_SPHERE;
    mp::compute_metric_properties(g, sg, io, mris)?;
    curvfile::read_curvature_file(g, sg, io, None, mris, &a[2], None, None)?;
    metric::normalize_curvature(io, mris, 0);
    let atlas = mrisp_read(g, io, None, &a[3])?.expect("a template");

    let mut map = mrisp_alloc(g, io, 1.0, 1)?;
    to_parameterization(g, io, mris, &mut map, 0)?;
    d.frame("map", &map, 0);
    d.floats("angles", verts(mris).flat_map(|v| [v.phi, v.theta]));
    let mut t = BlurTables::default();
    for s in [4.0f32, 2.0, 2.05, 1.0, 0.5, 0.0] {
        let b = blur(g, io, &mut t, &map, None, s, 0)?;
        d.frame(&format!("blur{s}"), &b, 0);
    }
    let b = blur(g, io, &mut t, &atlas, None, 2.0, fno)?;
    let b = blur(g, io, &mut t, &atlas, Some(b), 2.0, fno + 1)?;
    d.frame("mean", &b, fno);
    d.frame("variance", &b, fno + 1);
    let curv: Vec<f32> = verts(mris).map(|v| v.curv).collect();
    from_parameterization(g, io, &b, mris, fno)?;
    d.floats("back", verts(mris).map(|v| v.curv));
    for (vno, c) in curv.into_iter().enumerate() {
        mris.vertex_mut(vno).curv = c;
    }

    let mut p = IntegrationParms {
        mrisp_template: Some(Map(b)),
        frame_no: fno,
        l_corr: 1.0,
        ..IntegrationParms::default()
    };
    let e = correlation_error(g, io, mris, &mut p)?;
    d.bytes("squares", &e.to_le_bytes());
    p.abs_norm = 1;
    let e = correlation_error(g, io, mris, &mut p)?;
    d.bytes("magnitudes", &e.to_le_bytes());
    p.abs_norm = 0;
    p.l_corr = 0.05;
    valmarks::clear_gradient(mris);
    correlation_term(g, io, mris, &p)?;
    d.floats("gradient", verts(mris).flat_map(|v| [v.dx, v.dy, v.dz]));
    p.l_corr = 1.0;
    p.abs_norm = 1;
    let best = find_min_sse(
        g,
        io,
        mris,
        &mut p,
        rad(&a[5]),
        rad(&a[6]),
        a[7].parse().unwrap(),
    )?;
    let b: Vec<u8> = [
        f64::from(best.alpha),
        f64::from(best.beta),
        f64::from(best.gamma),
        best.sse,
    ]
    .into_iter()
    .flat_map(f64::to_le_bytes)
    .collect();
    d.bytes("rotation", &b);
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = a.get(8).map_or(1, |t| t.parse().unwrap());
    let env = Environment::of_process();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let r = work(&mut g, &mut io, &a);
    g.notices.print(&mut std::io::stderr());
    std::process::exit(match r {
        Ok(()) => 0,
        Err(f) => i32::from(f.status()),
    });
}
