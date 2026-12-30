// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The vertices `mris_place_surface` must not move (`mris_place_surface.cpp` 116-140 and
//! 1764-2023): the class `RIP_MNGR` ([`RipManager`]) with `MRISripBasalGanglia` and
//! `MRISripSegs`, and `MRISpinMedialWallToWhite`.
//!
//! Defects: FS-1235 (`--rip-projection` with a step that is not positive never ends), FS-1480 (more
//! than 100 segmentation numbers), FS-1549 (an annotation without one of the regions beside the
//! basal ganglia).

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1235, FS_1480, FS_1549, FS_1559, FS_2253};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_io::colortab::{ctab_find_annotation, ctab_find_name};
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::read_annotation;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::ripmidline::{
    General, Reads, Straight, entering, outward, rip_midline,
};
use larmorx_freesurfer_surf::valmarks::rip_not_label;
use larmorx_freesurfer_volume::cma;

use super::main::{NAME, Run};

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `RipSegNo[100]`.
const MAX_SEGS: usize = 100;

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// `RIP_MNGR`'s settings.
#[derive(Clone, Debug)]
pub struct RipManager {
    pub freeze: bool,
    pub lesion: bool,
    pub wmsa: bool,
    /// `RipSegNo` (`nRipSegs` of them): every call of [`RipManager::rip_vertices`] adds its own
    /// again, as FreeSurfer's counter is never reset.
    pub segs: Vec<i32>,
    pub bg: bool,
    pub bg_lof: bool,
    pub bg_require_annot: bool,
    pub midline: bool,
    pub label_file: Option<String>,
    pub surf_file: Option<String>,
    pub aparc_path: Option<String>,
    pub overlay_file: Option<String>,
    pub dmin: f64,
    pub dmax: f64,
    pub dstep: f64,
}

impl Default for RipManager {
    fn default() -> Self {
        RipManager {
            freeze: true,
            lesion: false,
            wmsa: false,
            segs: Vec::new(),
            bg: false,
            bg_lof: false,
            bg_require_annot: true,
            midline: true,
            label_file: None,
            surf_file: None,
            aparc_path: None,
            overlay_file: None,
            dmin: -2.0,
            dmax: 2.0,
            dstep: 0.5,
        }
    }
}

/// The labels of the basal ganglia `MRISripBasalGanglia` looks for.
const BASAL_GANGLIA: [i32; 8] = [
    cma::Left_Putamen,
    cma::Right_Putamen,
    cma::Left_Caudate,
    cma::Right_Caudate,
    cma::Left_Claustrum,
    cma::Right_Claustrum,
    cma::Left_Accumbens_area,
    cma::Right_Accumbens_area,
];

impl RipManager {
    /// Whether one of the labels `wanted` is met along the vertex's normal from `dmin` to `dmax`
    /// in steps of `dstep`, in the segmentation's nearest voxels.
    fn meets<S: Reads>(
        &self,
        s: &mut S,
        v: &Vertex,
        wanted: &[i32],
        log: &mut Option<String>,
    ) -> bool {
        let mut d = self.dmin;
        while d <= self.dmax {
            let (segid, _) = s.label(outward(v, d));
            if let Some(l) = log.as_mut() {
                l.push_str(&format!("d={} segid={segid}\n", g6(d)));
            }
            if wanted.contains(&segid) {
                return true;
            }
            d += self.dstep;
        }
        false
    }

    /// The unripped vertices `on` picks whose normal meets one of `wanted` ripped: their count.
    /// Each search on the run's threads; the diagnostic vertex (its lines shown with `show`) and
    /// one the general functions must decide afterwards.
    #[allow(clippy::too_many_arguments)]
    fn rip_where(
        &self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        surf: &mut Mris,
        seg: &Mri,
        wanted: &[i32],
        show: bool,
        on: impl Fn(&Mris, usize) -> bool + Sync,
    ) -> Result<i32, Fatal> {
        self.check_step(g, io)?;
        let nv = usize::try_from(surf.nvertices).unwrap_or(0);
        let straight = Straight::new(g, sg, io, surf, seg, None)?;
        let diag = usize::try_from(g.gdiag_no).ok().filter(|_| show);
        let mut n = 0;
        let mut late = Vec::new();
        // (`None`: later)
        let value = |surf: &Mris, vno: usize| -> Option<bool> {
            let v = surf.vertex(vno);
            if v.ripflag != 0 || !on(surf, vno) {
                return Some(false);
            }
            if Some(vno) == diag {
                return None;
            }
            let mut s = straight.as_ref()?.again();
            let hit = self.meets(&mut s, v, wanted, &mut None);
            (!s.failed).then_some(hit)
        };
        par::map_store(g.threads, nv, surf, value, |surf, vno, hit| match hit {
            Some(true) => {
                surf.vertex_mut(vno).ripflag = 1;
                n += 1;
            }
            Some(false) => {}
            None => late.push(vno),
        });
        for vno in late {
            let mut log = (Some(vno) == diag).then(String::new);
            let mut s = General {
                g,
                sg,
                io,
                mris: surf,
                seg,
                brain: None,
                fatal: None,
            };
            let hit = self.meets(&mut s, surf.vertex(vno), wanted, &mut log);
            if let Some(e) = s.fatal {
                return Err(e);
            }
            for l in log.unwrap_or_default().lines() {
                let _ = writeln!(io.out, " vno={vno} {l}");
            }
            if hit {
                surf.vertex_mut(vno).ripflag = 1;
                n += 1;
            }
        }
        Ok(n)
    }

    /// FS-1235: with a step of 0 or less (or not a number) the search along a normal never ends
    /// in FreeSurfer.
    fn check_step(&self, g: &mut Globals, io: &mut Io) -> Result<(), Fatal> {
        if self.dstep > 0.0 || self.dmin > self.dmax || self.dmin.is_nan() || self.dmax.is_nan() {
            return Ok(());
        }
        g.notices.add(
            &FS_1235,
            format!(
                "{NAME}: --rip-projection's step {} is not positive: FreeSurfer never ends",
                g6(self.dstep)
            ),
        );
        let _ = writeln!(
            io.err,
            "ERROR: --rip-projection: the step {} must be positive",
            g6(self.dstep)
        );
        Err(Fatal::Exit(1))
    }

    /// `MRISripSegs(surf, seg, SegNo, nSegNos, dmin, dmax, dstep)`: the unripped vertices whose
    /// normal meets one of the segmentation numbers ripped; their count.
    fn rip_segs(
        &self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        surf: &mut Mris,
        seg: &Mri,
    ) -> Result<i32, Fatal> {
        let range = [self.dmin, self.dmax, self.dstep].map(g6).join(" ");
        let list: String = self.segs.iter().map(|s| format!("{s} ")).collect();
        let _ = writeln!(
            io.out,
            "Starting MRISripSegs() d = ({range}) segnos: {list}"
        );
        let n = self.rip_where(g, sg, io, surf, seg, &self.segs, false, |_, _| true)?;
        let _ = writeln!(io.out, "MRISripSegs(): {range} ripped {n}");
        Ok(n)
    }

    /// `MRISripBasalGanglia(surf, seg, RequireAnnot, dmin, dmax, dstep, RipBGLOF)`: the unripped
    /// vertices whose normal meets the basal ganglia ripped; with `bg_require_annot` only those
    /// of the medial orbitofrontal, rostral anterior cingulate and insular regions (and with
    /// `bg_lof` the lateral orbitofrontal one). -1 without the annotation it needs. FS-1549: a
    /// region the colour table does not have takes the vertices whose colour the table does not
    /// hold.
    fn rip_basal_ganglia(
        &self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        surf: &mut Mris,
        seg: &Mri,
    ) -> Result<i32, Fatal> {
        let head = format!(
            "MRISripBasalGanglia(): {} {} {} {}",
            i32::from(self.bg_require_annot),
            g6(self.dmin),
            g6(self.dmax),
            g6(self.dstep)
        );
        let _ = writeln!(io.out, "{head}");
        let mut regions = Vec::new();
        if self.bg_require_annot {
            let Some(ct) = surf.ct.as_ref() else {
                let _ = io
                    .out
                    .write_all(b"ERROR: MRISripBasalGanglia(): surface must have annotation\n");
                return Ok(-1);
            };
            let mut names: Vec<&[u8]> = vec![
                b"medialorbitofrontal",
                b"rostralanteriorcingulate",
                b"insula",
            ];
            if self.bg_lof {
                let _ = io.out.write_all(b"Ripping lateralorbitofrontal\n");
                names.push(b"lateralorbitofrontal");
            }
            for n in names {
                regions.push(ctab_find_name(g, ct, n));
            }
            if regions.contains(&-1) {
                g.notices.add(
                    &FS_1549,
                    "MRISripBasalGanglia: the annotation's colour table lacks a region beside the basal ganglia: FreeSurfer takes the vertices whose colour the table does not hold for it",
                );
                if !g.notices.reproduce() {
                    regions.retain(|&i| i != -1);
                }
            }
        }
        let all = !self.bg_require_annot;
        let on = |surf: &Mris, vno: usize| {
            all || surf.ct.as_ref().is_some_and(|ct| {
                regions.contains(&ctab_find_annotation(ct, surf.vertex(vno).annotation))
            })
        };
        let n = self.rip_where(g, sg, io, surf, seg, &BASAL_GANGLIA, true, on)?;
        let _ = writeln!(io.out, "{head} ripped {n}");
        Ok(n)
    }

    /// `RIP_MNGR::RipVertices()`: the vertices above 0.5 in the overlay, those outside the label,
    /// then on the rip surface (or the surface itself) the midline, the basal ganglia and the
    /// segmentation numbers asked for (247, the frozen voxels, by default); the rip surface's flags
    /// copied back. Returns 1 where FreeSurfer returns it (the program then ends with status 1).
    #[allow(clippy::too_many_arguments)]
    pub fn rip_vertices(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        r: &mut Run,
        surf: &mut Mris,
        seg: Option<&Mri>,
        invol: &Mri,
        hemi: Option<&str>,
        surftype: i32,
    ) -> Result<i32, Fatal> {
        for (on, text, ids) in [
            (self.freeze, "Ripping frozen voxels", &[247][..]),
            (self.wmsa, "Ripping WMSA voxels", &[77, 78, 79]),
            (self.lesion, "Ripping Lesion voxels", &[25, 57]),
        ] {
            if on {
                let _ = writeln!(r.out, "{text}");
                self.segs.extend_from_slice(ids);
            }
        }
        if self.segs.len() > MAX_SEGS {
            g.notices.add(
                &FS_1480,
                format!("{NAME}: the list of segmentation numbers, added to at every iteration, holds {} of them (FreeSurfer writes past its 100)", self.segs.len()),
            );
        }
        let env = r.env.clone();
        if let Some(name) = self.overlay_file.clone() {
            let _ = writeln!(r.out, "Ripping vertices > 0.5 in overlay {name}");
            let Some(ov) = mri_read_volume(g, r.out, r.err, &env, r.dir, &name)? else {
                return Err(Fatal::Exit(1));
            };
            if ov.vg.width != surf.nvertices {
                let _ = writeln!(
                    r.out,
                    "ERROR: dim mismatch bet ov and surf {} {}",
                    ov.vg.width, surf.nvertices
                );
                return Err(Fatal::Exit(1));
            }
            let mut n = 0;
            for vno in 0..surf.nvertices {
                if f64::from(mri_get_vox_val(g, r.err, &ov, vno, 0, 0, 0, 0)?) < 0.5 {
                    continue;
                }
                surf.vertex_mut(vno as usize).ripflag = 1;
                n += 1;
            }
            let _ = writeln!(r.out, "Ripped {n} vertices from overlay");
        }
        if let Some(name) = self.label_file.clone() {
            let _ = writeln!(r.out, "Ripping vertices not in label {name}");
            let Some(l) = label_read(g, &env, r.out, r.err, r.dir, Some(b""), &name)? else {
                return Err(Fatal::Exit(1));
            };
            // FS-2253: the marks a removal of crossings left (their faces still cross) count for FreeSurfer as
            // the label's own; by default they are out of the way while the label's vertices are marked
            let nv = usize::try_from(surf.nvertices).unwrap_or(0);
            let left: Vec<(usize, _)> = (0..nv)
                .map(|vno| (vno, surf.vertex(vno).marked))
                .filter(|m| m.1 != 0)
                .collect();
            if !left.is_empty() {
                g.notices.add(
                    &FS_2253,
                    format!("{NAME} --rip-label: {} vertices of faces that still cross count as the label's in FreeSurfer: they stay free to move outside it", left.len()),
                );
            }
            let aside = !g.notices.reproduce();
            if aside {
                for &(vno, _) in &left {
                    surf.vertex_mut(vno).marked = 0;
                }
            }
            rip_not_label(g, r.out, surf, &l);
            if aside {
                for &(vno, m) in &left {
                    surf.vertex_mut(vno).marked = m;
                }
            }
        }
        let needed = self.midline || self.bg || !self.segs.is_empty();
        if needed && seg.is_none() {
            let _ = r.out.write_all(b"ERROR: need seg for ripping\n");
            return Err(Fatal::Exit(1));
        }
        if self.surf_file.is_some() && !needed {
            let _ = r
                .out
                .write_all(b"INFO: ripsurf specified but not needed, so ignoring\n");
            return Ok(0);
        }
        let mut other = None;
        if let Some(name) = self.surf_file.clone() {
            let _ = writeln!(r.out, "Reading in ripping surface {name}");
            let mut io = Io {
                out: &mut *r.out,
                err: &mut *r.err,
                env: &env,
            };
            let Some(mut s) = readwrite::read(g, sg, &mut io, r.dir, &name, true)? else {
                return Err(Fatal::Exit(1));
            };
            if s.nvertices != surf.nvertices {
                let _ = writeln!(
                    io.out,
                    "ERROR: ripsurf dim mismatch {} {}",
                    s.nvertices, surf.nvertices
                );
                return Err(Fatal::Exit(1));
            }
            if let Some(a) = self.aparc_path.clone() {
                let _ = writeln!(io.out, "Reading in aparc {a} for ripsurf");
                if read_annotation(g, sg, &mut io, r.dir, &mut s, &a, -1, None)? != NO_ERROR {
                    log::error_exit(
                        g,
                        io.err,
                        ERROR_NOFILE,
                        &format!("{a}: could not read annotation"),
                    )?;
                }
            }
            other = Some(s);
        } else if needed {
            let _ = r
                .out
                .write_all(b"INFO: rip surface needed but not specified, so using input surface\n");
        }
        if let Some(seg) = seg {
            let on = other.as_mut().unwrap_or(&mut *surf);
            if self.midline {
                let _ = r.out.write_all(b"Freezing midline and others\n");
                let _ = r.out.flush();
                let Some(hemi) = hemi else {
                    return Err(no_hemi(g, r, on, surftype));
                };
                let mut io = Io {
                    out: &mut *r.out,
                    err: &mut *r.err,
                    env: &env,
                };
                rip_midline(
                    g,
                    sg,
                    &mut io,
                    on,
                    seg,
                    invol,
                    hemi,
                    surftype,
                    false,
                    cma_label_to_name,
                )?;
            }
            let mut io = Io {
                out: &mut *r.out,
                err: &mut *r.err,
                env: &env,
            };
            if self.bg {
                let _ = io.out.write_all(b"Ripping BG\n");
                if self.rip_basal_ganglia(g, sg, &mut io, on, seg)? < 0 {
                    return Ok(1);
                }
            }
            if !self.segs.is_empty() {
                let _ = io.out.write_all(b"Ripping segs (eg, WMSA, BG, frozen)\n");
                self.rip_segs(g, sg, &mut io, on, seg)?;
            }
        }
        if let Some(o) = other {
            for vno in 0..usize::try_from(surf.nvertices).unwrap_or(0) {
                if o.vertex(vno).ripflag != 0 {
                    surf.vertex_mut(vno).ripflag = 1;
                }
            }
            larmorx_freesurfer_core::leave::leave(o);
        }
        Ok(0)
    }
}

/// FS-1559: the midline's freeze without a hemisphere (`stricmp(NULL, "lh")`, after the freeze's
/// first lines).
fn no_hemi(g: &mut Globals, r: &mut Run, surf: &Mris, which: i32) -> Fatal {
    g.notices.add(
        &FS_1559,
        format!("{NAME}: no hemisphere given (--lh or --rh): FreeSurfer crashes where it freezes the midline (status 139)"),
    );
    if g.notices.reproduce() {
        let _ = r.out.write_all(entering(surf, which, false).as_bytes());
        let _ = r.out.flush();
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(
        r.err,
        "ERROR: must specify the hemisphere (--lh or --rh) to freeze the midline"
    );
    Fatal::Exit(1)
}

/// `MRISpinMedialWallToWhite(surf, cortex)`: every vertex not in the label at its white position.
pub fn pin_medial_wall_to_white(surf: &mut Mris, cortex: &Label) {
    let nv = usize::try_from(surf.nvertices).unwrap_or(0);
    let mut inside = vec![false; nv];
    let n = usize::try_from(cortex.n_points).unwrap_or(0);
    for p in &cortex.lv[..n.min(cortex.lv.len())] {
        if let Some(i) = usize::try_from(p.vno).ok().and_then(|i| inside.get_mut(i)) {
            *i = true;
        }
    }
    for (vno, _) in inside.iter().enumerate().filter(|(_, i)| !**i) {
        let v = surf.vertex_mut(vno);
        (v.x, v.y, v.z) = (v.whitex, v.whitey, v.whitez);
    }
}
