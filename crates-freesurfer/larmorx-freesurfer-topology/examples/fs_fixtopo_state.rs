// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s state after its first part (relay 72 of track C), for the probe
//! `validation/probes/fs-fix-topology/`: `fs_fixtopo_state <dump> <mris_fix_topology's
//! arguments...>` runs the program's head and `MRIScorrectTopology` to its three defect files
//! (written as the program writes them) and dumps the state into `<dump>` in the probe's format
//! (`fsfixtopo.cpp`'s `dump`): every vertex's positions, values, curvature, mark and rip flag, the
//! defects, the face lists, the three histograms and the 100 x 100 curvature image, as 32-bit
//! little-endian words.

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_defect::correct::{Correction, correct_topology};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_topology::mris_fix_topology::main::{Run, prepare};

fn wi(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn wf(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_bits().to_le_bytes());
}

fn histo(b: &mut Vec<u8>, h: &Histogram) {
    wi(b, h.nbins);
    wf(b, h.bin_size);
    wf(b, h.min);
    wf(b, h.max);
    let n = h.nbins.max(0) as usize;
    for i in 0..n {
        wf(b, h.bins[i]);
    }
    for i in 0..n {
        wf(b, h.counts[i]);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: fs_fixtopo_state <dump> <mris_fix_topology's arguments...>");
        std::process::exit(2);
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::of_process();
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let mut r = Run {
        out: &mut out,
        err: &mut err,
        env: &env,
        dir: None,
    };
    let Ok(mut p) = prepare(&mut g, &mut r, &a[2..]) else {
        eprintln!("prepare failed");
        std::process::exit(1);
    };
    let parms = p.parms().clone();
    let base = p.defectbase().to_owned();
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let Ok(Correction::Segmented(st)) = correct_topology(
        &mut g,
        &mut p.sg,
        &mut io,
        None,
        &mut p.mris,
        &p.mri,
        &parms,
        Some(&base),
        false,
    ) else {
        eprintln!("correct_topology failed");
        std::process::exit(1);
    };
    let mris = &p.mris;
    let mut b = Vec::new();
    b.extend_from_slice(b"FIXTOPO1");
    wi(&mut b, mris.nvertices);
    wi(&mut b, mris.nfaces);
    wi(&mut b, st.dl.ndefects() as i32);
    for vno in 0..mris.nvertices as usize {
        let v = mris.vertex(vno);
        for f in [
            v.x, v.y, v.z, v.origx, v.origy, v.origz, v.cx, v.cy, v.cz, v.tx, v.ty, v.tz, v.nx,
            v.ny, v.nz, v.val, v.val2, v.val2bak, v.curv, v.area, v.origarea,
        ] {
            wf(&mut b, f);
        }
        wi(&mut b, i32::from(v.marked));
        wi(&mut b, i32::from(v.ripflag));
    }
    for d in &st.dl.defects {
        wi(&mut b, d.defect_number);
        wi(&mut b, d.nvertices() as i32);
        for &v in &d.vertices {
            wi(&mut b, v);
        }
        for &s in &d.status {
            wi(&mut b, i32::from(s));
        }
        wi(&mut b, d.nborder() as i32);
        for &v in &d.border {
            wi(&mut b, v);
        }
        wi(&mut b, d.nchull() as i32);
        for &v in &d.chull {
            wi(&mut b, v);
        }
        for f in [d.area, d.cx, d.cy, d.cz, d.nx, d.ny, d.nz] {
            wf(&mut b, f);
        }
    }
    wi(&mut b, st.ninitialfaces);
    for fno in 0..st.ninitialfaces as usize {
        let l = &st.fdl.faces[fno];
        wi(&mut b, l.len() as i32);
        for &f in l {
            wi(&mut b, f);
        }
    }
    histo(&mut b, &st.h_k1);
    histo(&mut b, &st.h_k2);
    histo(&mut b, &st.h_dot);
    for y in 0..100 {
        for x in 0..100 {
            let v = mri_get_vox_val(&mut g, &mut err, &st.mri_k1_k2, x, y, 0, 0, 0).expect("a voxel");
            wf(&mut b, v);
        }
    }
    let mut f = std::fs::File::create(&a[1]).expect("the dump");
    f.write_all(&b).expect("the dump written");
}
