// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The two surfaces of each hemisphere (`mri_segreg/mri_segreg.cpp` 1882-2081, `MRISbbrSurfs`, and `main`'s
//! cortex labels): the surface moved into the white matter and into the cortex along its normals, and
//! the vertices that count (the cortex label, the masks, a label). Only the positions are kept.

use std::io::Write;

use larmorx_core::defects::{FS_1928, FS_1935, FS_1936};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::colortab::ctab_entry_name_to_annotation;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_mri::ctab::ColorTable;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::read_annotation;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::labelsurf::{label_mark, mris_label2mask};
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_volumes::mri_label2vol::surface::{proj_norm_dist, proj_norm_frac_thick};

use super::main::{NAME, stop};
use super::options::{Options, Proj, text};
use crate::program::Run;

/// The regions `--mask` leaves out, where the field map's distortions are large.
const B0_REGIONS: [&str; 10] = [
    "middletemporal",
    "inferiortemporal",
    "temporalpole",
    "fusiform",
    "entorhinal",
    "medialorbitofrontal",
    "caudalanteriorcingulate",
    "rostralanteriorcingulate",
    "unknown",
    "corpuscallosum",
];

/// One hemisphere: its vertices moved into the white matter and into the cortex, the ones that count.
pub struct Side {
    /// 0 left, 1 right.
    pub hemi: usize,
    pub wm: Vec<[f32; 3]>,
    pub ctx: Vec<[f32; 3]>,
    pub keep: Vec<bool>,
}

/// `lh`, `rh`.
pub const HEMIS: [&str; 2] = ["lh", "rh"];

/// `MRISread` of a surface that is read twice: once, its messages twice.
fn read_twice(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    name: &str,
) -> Result<Option<Mris>, Fatal> {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let dir = r.dir;
    let s = {
        let mut io = Io {
            out: &mut o,
            err: &mut e,
            env: r.env,
        };
        read_to_look(g, sg, &mut io, dir, name, true)
    };
    let times = if matches!(s, Ok(Some(_))) { 2 } else { 1 };
    for _ in 0..times {
        let _ = r.out.write_all(&o);
        let _ = r.err.write_all(&e);
    }
    s
}

/// `MRISbbrSurfs(subject)`: the hemispheres asked for.
pub fn load(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    o: &mut Options,
) -> Result<Vec<Side>, Fatal> {
    let mut sides = Vec::new();
    // the left surface's colour table (`lhwm->ct`), which FreeSurfer uses for the right one too
    let mut left: Option<ColorTable> = None;
    for hemi in 0..2 {
        if [o.use_lh, o.use_rh][hemi] {
            sides.push(side(g, r, sg, o, hemi, &mut left)?);
        }
    }
    Ok(sides)
}

fn side(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    o: &mut Options,
    hemi: usize,
    left: &mut Option<ColorTable>,
) -> Result<Side, Fatal> {
    let (h, side) = (HEMIS[hemi], ["LH", "RH"][hemi]);
    let surfname = text(&o.surf).to_owned();
    let subject = format!("{}/{}", text(&o.sd), text(&o.subject));
    let _ = writeln!(r.out, "Projecting {side} Surfs");
    let _ = writeln!(r.out, "Loading {h}.{surfname} surf");
    let mut name = format!("{subject}/surf/{h}.{surfname}");
    if hemi == 0
        && fio_file_exists_readable(g, r.dir, &name) == 0
        && fio_file_exists_readable(g, r.dir, &surfname) != 0
    {
        let _ = writeln!(
            r.out,
            "INFO: cannot find {name} but {surfname} does exist so using that"
        );
        name = surfname;
    }
    let mut wm = read_twice(g, r, sg, &name)?.ok_or(Fatal::Exit(1))?;
    // (the positions and normals of the second reading are the first's)
    let mut thickness = |g: &mut Globals, r: &mut Run, s: &mut Mris, what: &str| {
        let _ = writeln!(r.out, "Loading {h}.thickness for {what}");
        let name = format!("{subject}/surf/{h}.thickness");
        let dir = r.dir;
        match read_curvature_file(g, sg, &mut r.io(), dir, s, &name, None, None)? {
            // (the reader writes standard output out)
            0 => {
                let _ = r.out.flush();
                Ok(())
            }
            _ => Err(Fatal::Exit(1)),
        }
    };
    let n = wm.nvertices.max(0) as usize;
    let moved = |s: &Mris, way: Proj, frac: f64, abs: f64| -> Vec<[f32; 3]> {
        (0..n)
            .map(|v| match way {
                Proj::Abs => proj_norm_dist(s, v, abs as f32),
                Proj::Frac => proj_norm_frac_thick(s, v, frac as f32),
            })
            .collect()
    };
    if o.wm == Proj::Frac {
        thickness(g, r, &mut wm, "WM")?;
    }
    let wm_at = moved(&wm, o.wm, -o.wm_frac, -o.wm_abs);
    if o.gm == Proj::Frac {
        thickness(g, r, &mut wm, "GM")?;
    }
    let ctx_at = moved(&wm, o.gm, o.gm_frac, o.gm_abs);
    if hemi == 0 {
        let line = |r: &mut Run, name: &str, way: Proj, frac: f64, abs: f64| {
            let _ = writeln!(
                r.out,
                "{name} Proj: {} {} {}",
                i32::from(way == Proj::Frac),
                larmorx_freesurfer_core::cstd::fmt_f(frac, 0, 6),
                larmorx_freesurfer_core::cstd::fmt_f(abs, 0, 6)
            );
        };
        line(r, "GM", o.gm, o.gm_frac, o.gm_abs);
        line(r, "WM", o.wm, o.wm_frac, o.wm_abs);
    } else {
        let _ = writeln!(r.out, "Projecting RH Surfs");
    }
    let mut keep = vec![true; n];
    if let Some(label) = &o.label {
        let _ = writeln!(r.out, "Setting label mask {}", label.n_points);
        for v in 0..n {
            wm.vertex_mut(v).marked = 0;
        }
        label_mark(g, label, &mut wm);
        for (v, k) in keep.iter_mut().enumerate() {
            *k = wm.vertex(v).marked != 0;
        }
    }
    if o.use_mask {
        let given = if hemi == 0 {
            o.lh_mask.take()
        } else {
            o.rh_mask.take()
        };
        match given {
            Some(m) => {
                let v = per_vertex(g, r, &m, n, ["--lh-mask", "--rh-mask"][hemi])?;
                for (k, v) in keep.iter_mut().zip(v) {
                    let out = f64::from(v) < 0.5;
                    *k &= !out;
                }
            }
            None => regions(g, r, sg, &mut wm, &subject, h, left, &mut keep)?,
        }
    }
    Ok(Side {
        hemi,
        wm: wm_at,
        ctx: ctx_at,
        keep,
    })
}

/// A value per vertex from a volume. FS-1936: a volume of fewer values than vertices, which FreeSurfer
/// reads past its end.
pub fn per_vertex(
    g: &mut Globals,
    r: &mut Run,
    m: &Mri,
    n: usize,
    what: &str,
) -> Result<Vec<f32>, Fatal> {
    if (m.vg.width.max(0) as usize) < n {
        g.notices.add(
            &FS_1936,
            format!(
                "{NAME}: {what} has {} values for {n} vertices: FreeSurfer reads past its end",
                m.vg.width
            ),
        );
        if !g.notices.reproduce() {
            return Err(stop(
                r,
                &format!(
                    "ERROR: {what} has {} values, the surface {n} vertices",
                    m.vg.width
                ),
            ));
        }
    }
    let have = (m.vg.width.max(0) as usize).min(n);
    let mut v = vec![0f32; n];
    for (c, v) in v[..have].iter_mut().enumerate() {
        *v = mri_get_vox_val(g, r.err, m, c as i32, 0, 0, 0, 0)?;
    }
    Ok(v)
}

/// `--mask`: the vertices of the regions near the sinuses left out (`?h.aparc.annot`). FS-1935: FreeSurfer
/// finds the right hemisphere's regions in the left's colour table, and crashes without one.
#[allow(clippy::too_many_arguments)]
fn regions(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    surf: &mut Mris,
    subject: &str,
    h: &str,
    left: &mut Option<ColorTable>,
    keep: &mut [bool],
) -> Result<(), Fatal> {
    let name = format!("{subject}/label/{h}.aparc.annot");
    let _ = writeln!(r.out, "Reading {name}");
    let dir = r.dir;
    if read_annotation(g, sg, &mut r.io(), dir, surf, &name, 0, None)? != 0 {
        return Err(Fatal::Exit(1));
    }
    let own = surf.ct.take();
    if h == "lh" {
        left.clone_from(&own);
    } else if left.is_none() {
        g.notices.add(
            &FS_1935,
            format!("{NAME}: --mask's right hemisphere without the left's colour table: FreeSurfer crashes"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        left.clone_from(&own);
    }
    let table = if h == "rh" && !g.notices.reproduce() {
        &own
    } else {
        &*left
    };
    let Some(table) = table else {
        g.notices.add(
            &FS_1935,
            format!("{NAME}: {name} has no colour table: FreeSurfer crashes"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        return Err(stop(r, &format!("ERROR: {name} has no colour table")));
    };
    let mut out = [0; B0_REGIONS.len()];
    for (o, name) in out.iter_mut().zip(B0_REGIONS) {
        *o = ctab_entry_name_to_annotation(g, name.as_bytes(), table);
    }
    for (v, k) in keep.iter_mut().enumerate() {
        *k &= !out.contains(&surf.vertex(v).annotation);
    }
    Ok(())
}

/// `main`'s cortex labels: a vertex outside its hemisphere's `cortex.label` does not count; a label that
/// is not there is a warning. FS-1928: FreeSurfer looks for them in the environment's `SUBJECTS_DIR`, whatever
/// `--sd` says.
pub fn cortex_labels(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    sides: &mut [Side],
) -> Result<(), Fatal> {
    let mut env: Environment = r.env.clone();
    let given = env.get("SUBJECTS_DIR").map(|v| v.to_string_lossy());
    if o.sd_option && given.as_deref() != o.sd.as_deref() {
        g.notices.add(
            &FS_1928,
            format!(
                "{NAME}: --sd {}: FreeSurfer looks for the cortex labels in SUBJECTS_DIR",
                text(&o.sd)
            ),
        );
        if !g.notices.reproduce() {
            env.set("SUBJECTS_DIR", text(&o.sd));
        }
    }
    for s in sides {
        let name = format!("{}.cortex.label", HEMIS[s.hemi]);
        let subject = text(&o.subject).as_bytes().to_vec();
        let label = label_read(g, &env, r.out, r.err, r.dir, Some(&subject), &name)?;
        let Some(label) = label else {
            let _ = writeln!(r.out, "Warning cannot find {name} ... continuing");
            continue;
        };
        let _ = writeln!(r.out, "Using {name}");
        let surf = Mris {
            nvertices: s.keep.len() as i32,
            ..Mris::default()
        };
        let mask = mris_label2mask(g, &mut r.io(), &surf, &label, None, 0, false)?.into_new();
        let mask = mask.ok_or(Fatal::Exit(1))?;
        for (c, k) in s.keep.iter_mut().enumerate() {
            let v = mri_get_vox_val(g, r.err, &mask, c as i32, 0, 0, 0, 0)?;
            let out = f64::from(v) < 0.5;
            *k &= !out;
        }
    }
    Ok(())
}
