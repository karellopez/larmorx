// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs_watershed_unit <mri_watershed's arguments>`: the port's `mri_watershed` with the unit
//! checks' hook, printing the skull strip's state at the points FreeSurfer's harness prints it
//! (`validation/probes/fs-watershed/ws_unit.cpp`: `UNIT <stage>` lines, FNV-1a 64 digests of the
//! bits) among the program's own standard output. The run stops where the port does; the exit
//! status and the port's stop go to standard error.
//! `LARMORX_UPSTREAM_DEFECTS=reproduce` picks the reproduce mode; `WS_OWN_MARKS` set averages
//! the sphere's own marks in that mode too (the harness `ws_unit_own`); `WS_CORRECTED` corrects the
//! defects it names in that mode (`FS-1661,FS-1663,FS-1664`: `corrections.py`); `WS_THREADS` the
//! thread count (1 without it); `WS_NOCONFORM` takes an input that is not conformed as it is; `WS_TIME` prints the stages' times on standard error instead.

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_classic::mri_watershed::atlas::{get_f32, prior_transform};
use larmorx_freesurfer_classic::mri_watershed::main::{Run, main as ws_main};
use larmorx_freesurfer_classic::mri_watershed::types::{MriVariables, Next, StripParms};
use larmorx_freesurfer_classic::mri_watershed::vox::idx;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_gca::transform::{Transform, Xform};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volumes::mri_mask::main::Cout;

struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(1469598103934665603)
    }
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= u64::from(x);
            self.0 = self.0.wrapping_mul(1099511628211);
        }
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
}

fn vol_u8(m: &Mri) -> u64 {
    let mut h = Fnv::new();
    let c = m.chunk.as_ref().expect("voxels");
    for z in 0..m.vg.depth {
        for y in 0..m.vg.height {
            for x in 0..m.vg.width {
                h.u8(c[idx(m, x, y, z)]);
            }
        }
    }
    h.0
}

fn vol_f32(m: &Mri) -> u64 {
    let mut h = Fnv::new();
    for z in 0..m.vg.depth {
        for y in 0..m.vg.height {
            for x in 0..m.vg.width {
                h.u32(get_f32(m, idx(m, x, y, z)).to_bits());
            }
        }
    }
    h.0
}

fn dump(out: &mut dyn Write, stage: &str, ret: i32, p: &StripParms, v: &MriVariables, orig: &Mri) {
    let _ = writeln!(out, "\nUNIT {stage} ret={ret}");
    let _ = writeln!(
        out,
        "UNIT parms hpf={} T1={} noT1={} seedprior={:08x} preweight={:08x} preweightemp={:08x} \
         basinprior={:08x} Tregion={} cx={} cy={} cz={} rb={} nseeds={}",
        p.hpf,
        p.t1,
        p.no_t1_analysis,
        p.seedprior.to_bits(),
        p.preweight.to_bits(),
        p.preweightemp.to_bits(),
        p.basinprior.to_bits(),
        p.tregion,
        p.cx,
        p.cy,
        p.cz,
        p.rb,
        p.nb_seed_points
    );
    for n in 0..p.nb_seed_points.clamp(0, 30) as usize {
        let s = p.seed_coord[n];
        let _ = writeln!(out, "UNIT seed {n} {} {} {} {}", s[0], s[1], s[2], s[3]);
    }
    if let Some(Transform {
        ttype,
        xform: Xform::Lta(lta),
        ..
    }) = p.transform.as_ref()
    {
        let mut h = Fnv::new();
        if let Some(m) = lta.xforms[0].m_l.as_ref() {
            for &x in m.data().iter().take(16) {
                h.u32(x.to_bits());
            }
        }
        let _ = writeln!(out, "UNIT lta type={ttype} m_L={:016x}", h.0);
        let t = prior_transform(&mut std::io::sink(), p).expect("the transform");
        let mut h = Fnv::new();
        for x in t.mat {
            h.u32(x.to_bits());
        }
        let _ = writeln!(out, "UNIT myTrans={:016x}", h.0);
    }
    if let (Some(b), Some(c), Some(cg)) = (
        p.mri_atlas_brain.as_ref(),
        p.mri_atlas_cerebellum.as_ref(),
        p.mri_atlas_cerebellumgw.as_ref(),
    ) {
        let _ = writeln!(
            out,
            "UNIT atlas brain={:016x} cer={:016x} cergw={:016x}",
            vol_f32(b),
            vol_f32(c),
            vol_f32(cg)
        );
    }
    let _ = writeln!(
        out,
        "UNIT src={:016x} orig={:016x} dims={},{},{}",
        vol_u8(v.src()),
        vol_u8(orig),
        v.width,
        v.height,
        v.depth
    );
    let _ = writeln!(
        out,
        "UNIT var CSF={} Imax={} WM={},{},{},{},{},{} decision={} scale={:08x}",
        v.csf_intensity,
        v.imax,
        v.wm_intensity,
        v.wm_variance,
        v.wm_half_max,
        v.wm_half_min,
        v.wm_max,
        v.wm_min,
        v.decision,
        v.scale.to_bits()
    );
    let _ = writeln!(
        out,
        "UNIT cog {:016x} {:016x} {:016x} rad={:016x} est={} gmin={},{},{},{} T1nbr={}",
        v.x_cog.to_bits(),
        v.y_cog.to_bits(),
        v.z_cog.to_bits(),
        v.rad_brain.to_bits(),
        v.estimated_size,
        v.i_global_min,
        v.j_global_min,
        v.k_global_min,
        v.int_global_min,
        v.t1nbr
    );
    let mut h = Fnv::new();
    for k in 0..256 {
        h.u64(v.tabdim[k]);
        h.u64(v.sqrdim[k]);
        h.u64(v.count[k]);
        h.u8(v.intbasin[k]);
        h.u64(v.gmnumber[k]);
    }
    let _ = writeln!(out, "UNIT tables={:016x}", h.0);
    if let Some(t) = v.t1_table.as_ref() {
        let mut h = Fnv::new();
        for c in t.iter().take(v.t1nbr.max(0) as usize) {
            for x in c {
                h.bytes(&x.to_le_bytes());
            }
        }
        let _ = writeln!(out, "UNIT T1Table={:016x}", h.0);
    }
    if !v.basin.is_empty() {
        let mut ntype = [0i64; 256];
        let mut h = Fnv::new();
        for (n, c) in v.basin.iter().enumerate() {
            ntype[c.typ as usize] += 1;
            if c.typ == 0 && c.next == Next::Null {
                continue;
            }
            h.u64(n as u64);
            h.u8(c.typ);
            match c.next {
                Next::Null => h.u8(0),
                Next::Cell(t) => {
                    h.u8(1);
                    h.u64(u64::from(t));
                }
                Next::Value(x) => {
                    h.u8(3);
                    h.u8(x);
                }
                // after PostAnalyze FreeSurfer has freed the records: the link alone
                Next::Basin(_) if stage == "post" => h.u8(2),
                Next::Basin(b) => {
                    let b = &v.basins[b as usize];
                    h.u8(2);
                    h.u8(b.depth);
                    h.u64(b.size);
                    h.u64(b.ambiguous);
                    h.u64(b.prior.to_bits());
                }
            }
        }
        let _ = write!(out, "UNIT basin={:016x}", h.0);
        for (t, &n) in ntype.iter().enumerate().take(16) {
            if n != 0 {
                let _ = write!(out, " t{t}={n}");
            }
        }
        let _ = writeln!(out);
    }
    let _ = out.flush();
}

/// The template deformation's state at a stage (`ws_unit_surf`).
fn dump_surf(out: &mut dyn Write, stage: &str, _p: &StripParms, v: &MriVariables) {
    let m = v.mris();
    let vs = &m.vertices.as_deref().expect("vertices")[..m.nvertices as usize];
    let hash = |f: &dyn Fn(&mut Fnv)| {
        let mut h = Fnv::new();
        f(&mut h);
        h.0
    };
    let xyz = hash(&|h| {
        for x in vs {
            for c in [x.x, x.y, x.z] {
                h.u32(c.to_bits());
            }
        }
    });
    let n = hash(&|h| {
        for x in vs {
            for c in [x.nx, x.ny, x.nz] {
                h.u32(c.to_bits());
            }
        }
    });
    let annot = hash(&|h| {
        if stage == "local" || stage == "fit2" {
            for x in vs {
                h.u32(x.annotation as u32);
            }
        }
    });
    let _ = writeln!(
        out,
        "\nUNIT S {stage} nv={} xyz={xyz:016x} n={n:016x} annot={annot:016x} src={:016x}",
        m.nvertices,
        vol_u8(v.src())
    );
    let _ = writeln!(
        out,
        "UNIT S cog {:016x} {:016x} {:016x} rad={:016x} CSF={} WM={},{} val={}",
        v.x_cog.to_bits(),
        v.y_cog.to_bits(),
        v.z_cog.to_bits(),
        v.rad_brain.to_bits(),
        v.csf_intensity,
        v.wm_min,
        v.wm_max,
        v.validation
    );
    for j in 0..6 {
        let _ = writeln!(
            out,
            "UNIT S region {j} {} {} {} {} {} {} {}",
            v.csf_intens[j],
            v.csf_half_max[j],
            v.csf_max[j],
            v.csf_min[j],
            v.gm_min[j],
            v.gm_intensity[j],
            v.transition_intensity[j]
        );
    }
    let gm = hash(&|h| {
        for &c in &v.gmnumber {
            h.u64(c);
        }
    });
    let _ = writeln!(out, "UNIT S gmnumber={gm:016x}");
    let s = &v.sphere.vertices;
    if !s.is_empty() {
        let marks = hash(&|h| {
            for x in s {
                h.u32(x.val.to_bits());
                h.u32(x.curv.to_bits());
            }
        });
        let values = hash(&|h| {
            for x in s {
                h.u32(x.marked as u32);
                for c in [x.x, x.y, x.z, x.odx, x.odz, x.mean] {
                    h.u32(c.to_bits());
                }
            }
        });
        let _ = writeln!(out, "UNIT S sphere={marks:016x} values={values:016x}");
    }
    let f = &v.fields;
    if !f.curv.is_empty() {
        let _ = write!(out, "UNIT S fields");
        for t in [&f.curv, &f.var_curv, &f.dcog, &f.var_dcog] {
            let x = hash(&|h| {
                for c in t {
                    h.u32(c.to_bits());
                }
            });
            let _ = write!(out, " {x:016x}");
        }
        let _ = writeln!(out);
    }
    let _ = out.flush();
}

/// The seconds since the first call, on standard error (`WS_TIME`: the stages' times, no dumps).
fn tick(stage: &str) {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(std::time::Instant::now).elapsed();
    eprintln!("TIME {:7.3} {stage}", t.as_secs_f64());
}

fn time(_: &mut dyn Write, stage: &str, _: i32, _: &StripParms, _: &MriVariables, _: &Mri) {
    tick(stage);
}

fn time_surf(_: &mut dyn Write, stage: &str, _: &StripParms, _: &MriVariables) {
    tick(stage);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match std::env::var("LARMORX_UPSTREAM_DEFECTS").as_deref() {
        Ok("reproduce") => UpstreamDefects::Reproduce,
        _ => UpstreamDefects::Fix,
    };
    let mut g = Globals::of_original_rounding(&Settings::of_process(1, mode));
    g.threads = std::env::var("WS_THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(1);
    let mut cout = Cout::new(&g);
    let env = Environment::of_process();
    let mut err = std::io::stderr();
    let timed = std::env::var_os("WS_TIME").is_some();
    let mut corrected: Vec<String> = std::env::var("WS_CORRECTED")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    if std::env::var_os("WS_OWN_MARKS").is_some() {
        corrected.push("FS-1664".to_owned());
    }
    if timed {
        tick("begin");
    }
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &env,
            dir: None,
            hook: Some(if timed { time } else { dump }),
            surf_hook: Some(if timed { time_surf } else { dump_surf }),
            corrected,
            no_conform: std::env::var_os("WS_NOCONFORM").is_some(),
        };
        match ws_main(&mut g, &mut r, &args) {
            Ok(code) => i32::from(code),
            Err(f) => f.code(),
        }
    };
    if timed {
        tick("end");
    }
    let mut so = std::io::stdout();
    let _ = so.write_all(&cout.buf);
    let _ = so.flush();
    g.notices.print(&mut std::io::stderr());
    eprintln!("fs_watershed_unit: status {status}");
}
