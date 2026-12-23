// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s intensity volume preprocessing (`mris_place_surface.cpp` 544-625 and
//! 2081-2168): the voxels of 255 noted (`MRItrack255`), the white matter clipped to 110, the
//! bright voxels outside it masked, the noted ones set to 110 (`MRIsetCRS`), the lateral
//! ventricles filled (`FillLatVents`).
//!
//! Defects: FS-1464 (`--fill-lat-vents`' neighbourhood never used), FS-1557 (its working volumes
//! written into the current folder).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1464, FS_1557};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{
    MRI_UCHAR, Mri, mri_alloc, mri_copy_header, mri_copy_pulse_parameters,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::ripmidline::{GRAY_CSF, GRAY_WHITE};
use larmorx_freesurfer_volume::arith::Pair;
use larmorx_freesurfer_volume::labels::mri_clip_bright_wm;
use larmorx_freesurfer_volume::morph::DeMorphBinVol;
use larmorx_freesurfer_volume::mri2ops::{
    BRIGHT_BORDER_LABEL, BRIGHT_LABEL, mri_find_bright_non_wm,
};
use larmorx_freesurfer_volume::mriset::mri_mask;

use super::main::{NAME, Run};
use super::options::Options;

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// The volumes the placement reads after the preprocessing.
pub struct Volumes {
    /// `invol`: what the ripping samples (and `--outvol` writes).
    pub invol: Mri,
    /// `involCBV` and `involPS` where they are volumes of their own (the pial surface); `None`:
    /// `invol`.
    pub cbv: Option<Mri>,
    pub ps: Option<Mri>,
}

impl Volumes {
    /// `involCBV`: the volume of the target intensities.
    pub fn cbv(&self) -> &Mri {
        self.cbv.as_ref().unwrap_or(&self.invol)
    }

    /// `involPS`: the volume of the positioning.
    pub fn ps(&self) -> &Mri {
        self.ps.as_ref().unwrap_or(&self.invol)
    }
}

/// `MRItrack255(invol)`: the voxels of frame 0 whose value is 255, column by column.
fn track255(g: &mut Globals, r: &mut Run, invol: &Mri) -> Result<Vec<[i32; 3]>, Fatal> {
    let mut crs = Vec::new();
    for c in 0..invol.vg.width {
        for row in 0..invol.vg.height {
            for s in 0..invol.vg.depth {
                if mri_get_vox_val(g, r.err, invol, c, row, s, 0, 0)? == 255.0 {
                    crs.push([c, row, s]);
                }
            }
        }
    }
    let _ = writeln!(r.out, "MRItrack255() nhits = {}", crs.len());
    Ok(crs)
}

/// The preprocessing of `invol` for the surface type asked for (`--wm`'s volume `wmvolpath`), and
/// `--outvol`. An `Err(Fatal::Exit(0))` ends the program after `--outvol-only`.
pub fn preprocess(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    mut invol: Mri,
    seg: Option<&Mri>,
) -> Result<Volumes, Fatal> {
    let env = r.env.clone();
    let wmvolpath = o.wmvolpath.clone().unwrap_or_else(|| "(null)".to_owned());
    let _ = writeln!(r.out, "Reading in wm volume {wmvolpath}");
    let Some(wm) = mri_read_volume(g, r.out, r.err, &env, r.dir, &wmvolpath)? else {
        return Err(Fatal::Exit(1));
    };
    let crs = if o.surftype == GRAY_WHITE && o.restore255 {
        track255(g, r, &invol)?
    } else {
        Vec::new()
    };
    mri_clip_bright_wm(g, r.out, r.err, &mut invol, &wm)?;
    let Some(labeled) = mri_find_bright_non_wm(g, r.out, r.err, &invol, &wm)? else {
        return Err(Fatal::Exit(1));
    };
    drop(wm);
    let mask = |g: &mut Globals, r: &mut Run, p: Pair, label: i32, v: f32| {
        mri_mask(g, r.out, r.err, &env, p, &labeled, label, v)
    };
    let mut v = Volumes {
        invol,
        cbv: None,
        ps: None,
    };
    if o.surftype == GRAY_WHITE {
        let _ = r
            .out
            .write_all(b"Masking bright non-wm for white surface\n");
        mask(g, r, Pair::Same(&mut v.invol), BRIGHT_LABEL, 0.0)?;
        mask(g, r, Pair::Same(&mut v.invol), BRIGHT_BORDER_LABEL, 0.0)?;
        if o.restore255 {
            let _ = writeln!(r.out, "Restoring 255->110 {}", crs.len());
            for [c, row, s] in crs {
                mri_set_vox_val(g, r.err, &mut v.invol, c, row, s, 0, 110.0, 0)?;
            }
        }
    }
    if o.surftype == GRAY_CSF {
        let _ = writeln!(
            r.out,
            "Masking bright non-wm for pial surface mid_gray = {}",
            g6(f64::from(o.adgws.mid_gray))
        );
        mask(
            g,
            r,
            Pair::Same(&mut v.invol),
            BRIGHT_BORDER_LABEL,
            o.adgws.mid_gray,
        )?;
        v.cbv = mask(g, r, Pair::New(&v.invol), BRIGHT_LABEL, 255.0)?.into_new();
        v.ps = mask(g, r, Pair::New(&v.invol), BRIGHT_LABEL, 0.0)?.into_new();
    }
    drop(labeled);
    if o.fill_lat_vents {
        let _ = r.out.write_all(b"Filling lateral ventricles\n");
        let seg = seg.expect("check_options asks for a segmentation");
        fill_lat_vents(g, r, o, &mut v.invol, seg, 110.0)?;
    }
    if let Some(name) = o.outvolpath.as_deref() {
        let e = mri_write(g, r.out, r.err, &env, r.dir, &mut v.invol, name, None, -1)?;
        if e != 0 {
            return Err(Fatal::Exit(e));
        }
        if o.outvolonly {
            let _ = r
                .out
                .write_all(b"output volume only requested so exiting now\n");
            return Err(Fatal::Exit(0));
        }
    }
    Ok(v)
}

/// A working volume FreeSurfer writes into the current folder (FS-1557).
fn debug_volume(g: &mut Globals, r: &mut Run, bin: &mut Mri, name: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1557,
        format!("{NAME} --fill-lat-vents writes its working volumes bin0.mgz and bin.mgz into the current folder"),
    );
    if g.notices.reproduce() {
        let env = r.env.clone();
        mri_write(g, r.out, r.err, &env, r.dir, bin, name, None, -1)?;
    }
    Ok(())
}

/// `FillLatVents(invol, aseg, dilmm, topo, nnbrsthresh, val)`: the voxels of the lateral
/// ventricles (4 and 43) set to `val`; with a dilation of at least half a voxel, the white matter
/// (2 and 41) within that many steps too.
fn fill_lat_vents(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    invol: &mut Mri,
    aseg: &Mri,
    val: f64,
) -> Result<(), Fatal> {
    let voxsize = f64::from((invol.xsize + invol.ysize + invol.zsize) / 3.0);
    let ndil = (o.dil_lat_vents_mm / voxsize).round() as i32;
    let _ = writeln!(
        r.out,
        "FillLatVents: dilmm={}, vosize={}, ndil={ndil}, val={}",
        g6(o.dil_lat_vents_mm),
        g6(voxsize),
        g6(val)
    );
    let (w, h, d) = (invol.vg.width, invol.vg.height, invol.vg.depth);
    let mut bin = mri_alloc(g, r.out, r.err, w, h, d, MRI_UCHAR)?;
    if let Ret::Null = mri_copy_header(g, r.out, r.err, invol, Some(&mut bin))? {
        return Err(Fatal::Exit(1));
    }
    mri_copy_pulse_parameters(invol, &mut bin);
    let (mut nvents, mut nwm) = (0, 0);
    let at = |g: &mut Globals, r: &mut Run, m: &Mri, c: i32, row: i32, s: i32| {
        mri_get_vox_val(g, r.err, m, c, row, s, 0, 0).map(|v| v as i32)
    };
    for c in 0..w {
        for row in 0..h {
            for s in 0..d {
                let id = at(g, r, aseg, c, row, s)?;
                if id != 4 && id != 43 {
                    continue;
                }
                mri_set_vox_val(g, r.err, &mut bin, c, row, s, 0, 1.0, 0)?;
                mri_set_vox_val(g, r.err, invol, c, row, s, 0, val as f32, 0)?;
                nvents += 1;
            }
        }
    }
    debug_volume(g, r, &mut bin, "bin0.mgz")?;
    if ndil > 0 {
        let mut topo = 1;
        if o.dil_lat_vents_topo != 1 {
            g.notices.add(
                &FS_1464,
                format!("{NAME} --fill-lat-vents: the neighbourhood {} is not used by FreeSurfer, which grows over the voxels' faces only", o.dil_lat_vents_topo),
            );
            if !g.notices.reproduce() {
                topo = o.dil_lat_vents_topo;
            }
        }
        let mut mbv = DeMorphBinVol {
            morphtype: 1,
            nmorph: ndil,
            nnbrsthresh: o.dil_lat_vents_nnbrs,
            topo,
            debug: 1,
            ..Default::default()
        };
        let Some(mut grown) = mbv.morph(g, r.out, r.err, &bin)? else {
            return Ok(());
        };
        debug_volume(g, r, &mut grown, "bin.mgz")?;
        for c in 0..w {
            for row in 0..h {
                for s in 0..d {
                    if at(g, r, &grown, c, row, s)? < 1 {
                        continue;
                    }
                    let id = at(g, r, aseg, c, row, s)?;
                    if id != 2 && id != 41 {
                        continue;
                    }
                    mri_set_vox_val(g, r.err, invol, c, row, s, 0, val as f32, 0)?;
                    nwm += 1;
                }
            }
        }
    }
    let _ = writeln!(r.out, "   nvents={nvents}  nwm={nwm}");
    Ok(())
}
