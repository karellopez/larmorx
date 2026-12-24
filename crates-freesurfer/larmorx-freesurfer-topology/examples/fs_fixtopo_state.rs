// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s state after its first part (relay 72 of track C), for the probe
//! `validation/probes/fs-fix-topology/`: `fs_fixtopo_state <dump> <mris_fix_topology's
//! arguments...>` runs the program's head and `MRIScorrectTopology` to its three defect files
//! (written as the program writes them) and dumps the state into `<dump>` in the probe's format
//! (`fsfixtopo.cpp`'s `dump`): every vertex's positions, values, curvature, mark and rip flag, the
//! defects, the face lists, the three histograms and the 100 x 100 curvature image, as 32-bit
//! little-endian words. `FIXTOPO_MODE=fix` runs larmorx's default mode (else `reproduce`).

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_defect::correct::{
    Correction, State, correct_topology, defect_distributions, retessellate_defects,
};
use larmorx_freesurfer_defect::fitness::{Stage, defect_patch_fitness, end_defect_context};
use larmorx_freesurfer_defect::optimal::{GaStatics, Setup, ga_head, ga_setup, initial_orderings};
use larmorx_freesurfer_defect::patch::{DefectPatch, RandomPatch};
use larmorx_freesurfer_defect::segmentation::Segmentation;
use larmorx_freesurfer_defect::tessellate::Es;
use larmorx_freesurfer_defect::tessellate::{Inputs, tessellate_defect_head};
use larmorx_freesurfer_defect::types::DISCARD_VERTEX;
use larmorx_freesurfer_defect::unlikelihood::DefectContext;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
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
    // `FIXTOPO_MODE=fix`: larmorx's default mode (with `LARMORX_ROUNDING=exact` the correctly
    // rounded `log`, `logf`); otherwise `reproduce`
    let mode = match std::env::var("FIXTOPO_MODE").as_deref() {
        Ok("fix") => UpstreamDefects::Fix,
        _ => UpstreamDefects::Reproduce,
    };
    let mut g = Globals::of_original_rounding(&Settings::of_process(1, mode));
    // `FIXTOPO_THREADS`: the fitness's thread count (1 by default)
    let n_threads: usize = std::env::var("FIXTOPO_THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(1);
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
    let mut parms = p.parms().clone();
    let base = p.defectbase().to_owned();
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let Ok(Correction::Segmented(mut st)) = correct_topology(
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
    // part 6 (relay 75): `FIXTOPO_SEARCH` retessellates every defect in turn
    // (`retessellate_defects`: the genetic search and the patch kept), recording each defect and at
    // the end the whole corrected surface (fsfixtopo's `search` mode); `FIXTOPO_VERBOSE` sets the
    // verbose mode
    if std::env::var_os("FIXTOPO_SEARCH").is_some() {
        if let Some(v) = std::env::var("FIXTOPO_VERBOSE")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            parms.verbose = v;
        }
        let mut b = Vec::new();
        b.extend_from_slice(b"FIXTOPO7");
        wi(&mut b, st.dl.ndefects() as i32);
        let mut nf0 = st.corrected.mris.nfaces;
        let mut watch = |i: usize, st: &State, gst: &GaStatics, nums: [i32; 4]| {
            let d = &st.dl.defects[i];
            let mc = &st.corrected.mris;
            let vt = &st.corrected.vertex_trans;
            wi(&mut b, 0x7A7A_0000 | i as i32);
            wi(&mut b, d.defect_number);
            wf(&mut b, d.fitness);
            wi(&mut b, d.intersect);
            wi(&mut b, d.nvertices() as i32);
            for &s in &d.status {
                wi(&mut b, i32::from(s));
            }
            for x in nums {
                wi(&mut b, x);
            }
            wi(&mut b, mc.nvertices);
            wi(&mut b, nf0);
            for f in nf0..mc.nfaces {
                for k in mc.face(f as usize).v {
                    wi(&mut b, k);
                }
            }
            nf0 = mc.nfaces;
            for &dv in &d.vertices {
                let vno = vt[dv as usize];
                wi(&mut b, vno);
                if vno < 0 {
                    continue;
                }
                let v = mc.vertex(vno as usize);
                wi(&mut b, i32::from(v.ripflag));
                wi(&mut b, i32::from(v.marked));
                wi(&mut b, i32::from(mc.topology(vno as usize).vnum));
                for x in [v.origx, v.origy, v.origz, v.x, v.y, v.z] {
                    wf(&mut b, x);
                }
            }
            wi(&mut b, gst.ncross as i32);
            wi(&mut b, gst.nmut as i32);
            wi(&mut b, gst.nkilled as i32);
        };
        let mut gst = GaStatics::default();
        let r = retessellate_defects(
            &mut g,
            &mut p.sg,
            &mut io,
            None,
            &mut p.mris,
            &p.mri,
            &mut st,
            &mut parms,
            &mut gst,
            n_threads,
            Some(&mut watch),
        );
        if let Err(e) = r {
            eprintln!("retessellate_defects failed: {e:?}");
            std::process::exit(1);
        }
        let mc = &st.corrected.mris;
        wi(&mut b, 0x7B7B_7B7B);
        wi(&mut b, mc.nvertices);
        wi(&mut b, mc.nfaces);
        for vno in 0..mc.nvertices as usize {
            let v = mc.vertex(vno);
            let t = mc.topology(vno);
            wi(&mut b, i32::from(v.ripflag));
            wi(&mut b, i32::from(v.marked));
            wi(&mut b, i32::from(t.vnum));
            let nb = t.v.as_deref().unwrap_or(&[]);
            for &x in &nb[..t.vnum.max(0) as usize] {
                wi(&mut b, x);
            }
            wi(&mut b, i32::from(t.num));
            let fl = t.f.as_deref().unwrap_or(&[]);
            for &x in &fl[..usize::from(t.num)] {
                wi(&mut b, x);
            }
            for x in [v.x, v.y, v.z, v.origx, v.origy, v.origz] {
                wf(&mut b, x);
            }
        }
        for f in 0..mc.nfaces as usize {
            for k in mc.face(f).v {
                wi(&mut b, k);
            }
        }
        std::fs::write(&a[1], &b).expect("the dump");
        return;
    }
    // the per-defect distributions, every defect in turn
    let mut hd = Vec::new();
    let mut tabs = Vec::new();
    // parts 3b and 3c: per defect the search's limits, setup, clusters and first orders
    let mut gst = GaStatics::default();
    type Ga = (
        (i32, i32, i32),
        Setup,
        Vec<Es>,
        Option<Segmentation>,
        Vec<DefectPatch>,
        Vec<Vec<i32>>,
        i32,
    );
    let mut gas: Vec<Ga> = Vec::new();
    for i in 0..st.dl.ndefects() {
        defect_distributions(&mut g, None, &mut p.mris, &mut st, i);
        for h in [&st.h_white, &st.h_gray, &st.h_border, &st.h_grad] {
            hd.push(h.clone());
        }
        let inp = Inputs {
            mri: &p.mri,
            h_k1: &st.h_k1,
            h_k2: &st.h_k2,
            mri_k1_k2: &st.mri_k1_k2,
            mri_gray_white: &st.mri_gray_white,
            h_dot: &st.h_dot,
        };
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let t = tessellate_defect_head(
            &mut g,
            &mut p.sg,
            &mut io,
            &p.mris,
            &st.corrected.mris,
            &mut st.dl.defects[i],
            &st.corrected.vertex_trans,
            &inp,
            &st.h_white,
            &st.h_gray,
            &parms,
        )
        .expect("the edge table");
        let t = t.unwrap_or_default();
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let l = ga_head(&mut g, &mut io, &mut gst, &mut parms, t.et.len() as i32)
            .expect("max_patches above 0");
        let mut setup = ga_setup(
            &mut g,
            &mut p.sg,
            &mut io,
            &mut gst,
            &parms,
            &st.corrected.mris,
            &p.mri,
            &st.dl.defects[i],
            &st.corrected.vertex_trans,
            &t.et,
            &st.h_white,
            &st.h_gray,
        )
        .expect("the search's setup");
        let mut es2 = t.es.clone();
        let (seg, mut dps) = initial_orderings(
            &mut g,
            &mut io,
            &parms,
            &mut st.corrected.mris,
            &st.dl.defects[i],
            &st.corrected.vertex_trans,
            &setup.etable,
            &mut es2,
            l.max_patches,
        )
        .expect("the first orders");
        // parts 4 and 5: each first patch's fitness (`defect_patch_fitness`), its retessellation
        // recorded when its faces are oriented and its terms before the state is put back, one
        // defect context per defect
        let mut recs = Vec::new();
        let mut ctx = DefectContext::default();
        for dp in dps.iter_mut() {
            let defect = &st.dl.defects[i];
            let mc = &mut st.corrected.mris;
            let vt = &st.corrected.vertex_trans;
            let mut r: Vec<i32> = Vec::new();
            let mut watch = |stage: Stage, mc: &Mris, dp: &DefectPatch, rp: &RandomPatch| {
                let tp = &dp.tp;
                match stage {
                    Stage::Oriented(euler) => {
                        r.extend_from_slice(&[
                            euler,
                            tp.nedges,
                            tp.nvertices,
                            tp.ninside,
                            tp.ndiscarded,
                            tp.nfaces,
                            mc.nfaces,
                        ]);
                        r.extend_from_slice(&tp.edges[..tp.nedges as usize]);
                        for &v in &tp.vertices[..tp.nvertices as usize] {
                            r.push(v);
                            r.push(mc.vertex(v as usize).undefval);
                        }
                        for &f in &tp.faces[..tp.nfaces as usize] {
                            r.extend_from_slice(&mc.face(f as usize).v);
                        }
                    }
                    Stage::Scored => {
                        let bits = dp.fitness.to_bits();
                        r.push(bits as u32 as i32);
                        r.push((bits >> 32) as u32 as i32);
                        let w = |x: f32| x.to_bits() as i32;
                        for x in [
                            tp.face_ll,
                            tp.vertex_ll,
                            tp.curv_ll,
                            tp.qcurv_ll,
                            tp.unmri_ll,
                            tp.fll,
                            tp.vll,
                            tp.cll,
                            tp.qcll,
                        ] {
                            r.push(w(x));
                        }
                        for &v in &tp.vertices[..tp.nvertices as usize] {
                            let v = mc.vertex(v as usize);
                            for x in [v.origx, v.origy, v.origz, v.nx, v.ny, v.nz, v.k1, v.k2] {
                                r.push(w(x));
                            }
                        }
                        r.push(defect.nvertices() as i32);
                        for (k, &dv) in defect.vertices.iter().enumerate() {
                            if defect.status[k] == DISCARD_VERTEX {
                                r.extend_from_slice(&[0; 4]);
                                continue;
                            }
                            let v = mc.vertex(vt[dv as usize] as usize);
                            for x in [v.curvbak, v.fx, v.fy, v.fz] {
                                r.push(w(x));
                            }
                        }
                        r.extend_from_slice(&rp.nused);
                        for &x in &rp.vertex_fitness {
                            r.push(w(x));
                        }
                    }
                }
            };
            defect_patch_fitness(
                &mut g,
                &mut p.sg,
                &mut io,
                &mut gst.ist,
                &mut gst.ll,
                &mut ctx,
                mc,
                &inp,
                defect,
                vt,
                dp,
                &mut setup,
                &parms,
                n_threads,
                Some(&mut watch),
            )
            .expect("the patch's fitness");
            recs.push(r);
        }
        end_defect_context(&mut st.corrected.mris, &mut ctx);
        let nfaces_after = st.corrected.mris.nfaces;
        gas.push((
            (l.max_patches, l.max_unchanged, l.max_edges),
            setup,
            es2,
            seg,
            dps,
            recs,
            nfaces_after,
        ));
        tabs.push(t);
    }
    let mris = &p.mris;
    let mut b = Vec::new();
    b.extend_from_slice(b"FIXTOPO6");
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
            let v =
                mri_get_vox_val(&mut g, &mut err, &st.mri_k1_k2, x, y, 0, 0, 0).expect("a voxel");
            wf(&mut b, v);
        }
    }
    let mc = &st.corrected.mris;
    wi(&mut b, mc.nvertices);
    wi(&mut b, mc.nfaces);
    for vno in 0..mc.nvertices as usize {
        let v = mc.vertex(vno);
        let vt = mc.topology(vno);
        for f in [
            v.x, v.y, v.z, v.origx, v.origy, v.origz, v.cx, v.cy, v.cz, v.tx, v.ty, v.tz, v.nx,
            v.ny, v.nz, v.val, v.val2, v.val2bak, v.curv, v.k1, v.k2,
        ] {
            wf(&mut b, f);
        }
        wi(&mut b, i32::from(v.ripflag));
        wi(&mut b, i32::from(vt.num));
        wi(&mut b, i32::from(vt.vnum));
        wi(&mut b, i32::from(vt.vtotal));
        wi(&mut b, i32::from(vt.nsizeMax));
        wi(&mut b, i32::from(vt.nsizeCur));
        let num = usize::from(vt.num);
        for &f in &vt.f.as_deref().unwrap_or(&[])[..num] {
            wi(&mut b, f);
        }
        for &n in &vt.n.as_deref().unwrap_or(&[])[..num] {
            wi(&mut b, i32::from(n));
        }
        let vnum = vt.vnum.max(0) as usize;
        for &n in &vt.v.as_deref().unwrap_or(&[])[..vnum] {
            wi(&mut b, n);
        }
    }
    for fno in 0..mc.nfaces as usize {
        for n in 0..3 {
            wi(&mut b, mc.face(fno).v[n]);
        }
    }
    for &t in &st.corrected.vertex_trans {
        wi(&mut b, t);
    }
    for &t in &st.corrected.face_trans {
        wi(&mut b, t);
    }
    for y in 0..256 {
        for x in 0..256 {
            let v = mri_get_vox_val(&mut g, &mut err, &st.mri_gray_white, x, y, 0, 0, 0)
                .expect("a voxel");
            wf(&mut b, v);
        }
    }
    let tp = st.tp0.as_ref().expect("the genetic search's statistics");
    wi(&mut b, tp.nvertices);
    wi(&mut b, tp.nfaces);
    for f in [
        tp.face_ll,
        tp.vertex_ll,
        tp.curv_ll,
        tp.qcurv_ll,
        tp.fll,
        tp.vll,
        tp.cll,
        tp.qcll,
    ] {
        wf(&mut b, f);
    }
    for h in &hd {
        histo(&mut b, h);
    }
    for (d, t) in st.dl.defects.iter().zip(&tabs) {
        for f in [
            d.white_mean,
            d.gray_mean,
            d.white_mean_ll,
            d.gray_mean_ll,
            d.k1_mean,
            d.k2_mean,
        ] {
            wf(&mut b, f);
        }
        wi(&mut b, t.et.len() as i32);
        wi(&mut b, t.npairs);
        wi(&mut b, t.ndiscarded);
        for e in &t.et {
            wi(&mut b, e.vno1);
            wi(&mut b, e.vno2);
            wf(&mut b, e.len);
            wi(&mut b, i32::from(e.used));
        }
        wi(&mut b, t.es.len() as i32);
        for e in &t.es {
            wi(&mut b, e.n);
            wi(&mut b, e.vno1);
            wi(&mut b, e.vno2);
            wi(&mut b, e.segment);
        }
    }
    for vno in 0..mris.nvertices as usize {
        let v = mris.vertex(vno);
        for f in [
            v.x, v.y, v.z, v.nx, v.ny, v.nz, v.k1, v.k2, v.area, v.val, v.val2, v.val2bak,
        ] {
            wf(&mut b, f);
        }
        wi(&mut b, i32::from(v.marked));
    }
    for ((mp, mu, me), setup, es2, seg, dps, recs, nfaces_after) in &gas {
        wi(&mut b, *mp);
        wi(&mut b, *mu);
        wi(&mut b, *me);
        let vols = setup.vols.as_ref().expect("the defect volumes");
        let md = &vols.defect;
        wi(&mut b, md.width);
        wi(&mut b, md.height);
        wi(&mut b, md.depth);
        for f in [
            md.xstart, md.ystart, md.zstart, md.xsize, md.ysize, md.zsize,
        ] {
            wf(&mut b, f);
        }
        for &v in &md.data {
            wi(&mut b, i32::from(v));
        }
        for &v in &vols.white.data {
            wf(&mut b, v);
        }
        for &v in &vols.gray.data {
            wf(&mut b, v);
        }
        wi(&mut b, setup.dvs.vs.len() as i32);
        wi(&mut b, setup.dvs.nfaces);
        for vs in &setup.dvs.vs {
            wi(&mut b, vs.vno);
            wi(&mut b, i32::from(vs.vtotal));
            if vs.vno < 0 || vs.vtotal < 0 {
                continue;
            }
            for x in [vs.nsize_max, vs.nsize_cur] {
                wi(&mut b, i32::from(x));
            }
            for x in [vs.vnum, vs.v2num, vs.v3num] {
                wi(&mut b, i32::from(x));
            }
            wi(&mut b, i32::from(vs.num));
            for &x in &vs.f {
                wi(&mut b, x);
            }
            for &x in &vs.n {
                wi(&mut b, i32::from(x));
            }
            wi(&mut b, vs.v.len() as i32);
            for &x in &vs.v {
                wi(&mut b, x);
            }
            for f in [vs.origx, vs.origy, vs.origz, vs.nx, vs.ny, vs.nz] {
                wf(&mut b, f);
            }
        }
        wi(&mut b, es2.len() as i32);
        for e in es2 {
            for x in [e.n, e.vno1, e.vno2, e.segment] {
                wi(&mut b, x);
            }
        }
        match seg {
            Some(s) => {
                wi(&mut b, s.nsegments);
                wi(&mut b, s.max_segments() as i32);
                for sg in &s.segments {
                    wi(&mut b, sg.nedges());
                    for &x in &sg.edges {
                        wi(&mut b, x);
                    }
                }
            }
            None => {
                wi(&mut b, -1);
                wi(&mut b, 0);
            }
        }
        for dp in dps {
            for &x in &dp.ordering {
                wi(&mut b, x);
            }
        }
        for r in recs {
            wi(&mut b, r.len() as i32);
            for &x in r {
                wi(&mut b, x);
            }
        }
        // part 5: the signed distance volume after the last first patch's fitness
        match &setup.vols {
            Some(v) => {
                wi(&mut b, v.sign.data.len() as i32);
                for &x in &v.sign.data {
                    wf(&mut b, x);
                }
            }
            None => wi(&mut b, 0),
        }
        wi(&mut b, *nfaces_after);
    }
    let mut f = std::fs::File::create(&a[1]).expect("the dump");
    f.write_all(&b).expect("the dump written");
}
