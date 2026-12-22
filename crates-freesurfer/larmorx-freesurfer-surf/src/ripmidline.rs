// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The midline freeze of the surface placement (`utils/mrisurf.cpp` 358-882, queue item 3.5-08,
//! relay 78 of track D): `MRISripMidline`, which rips the vertices a segmentation shows beside
//! non-cortical tissue (the callosum, the ventricles, the deep gray matter), and
//! `MRIcomputeLabelNormal`, the mean normal of a label's edge near a voxel.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-place-surface.md`): FS-1549 (an annotation whose colour table
//! has no `entorhinal`: every vertex whose colour the table does not hold passes for entorhinal),
//! FS-1550 (one without `unknown`: the clusters' fraction is taken against memory never written).

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1549, FS_1550};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::diag::diag_break;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::utils::{nint, stricmp};
use larmorx_freesurfer_io::colortab::{
    ctab_annotation_at_index, ctab_find_annotation, ctab_find_name,
};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::cma;
use larmorx_freesurfer_volume::coords::{index_not_in_volume, sample_volume_nearest};
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};

use crate::aaa::SurfGlobals;
use crate::basemisc::count_ripped;
use crate::coords::Io;
use crate::cortexlabel::segment_marked;
use crate::discrete::{clear_marks, dilate_marked};
use crate::mris::{Mris, Vertex};
use crate::sras::{mris_load_ras2voxel_map, mris_surface_ras_to_voxel_cached};
use crate::valmarks::{clear_mark2s, erode_marked, rip_marked, set_all_marks};

/// `GRAY_WHITE` (`include/mrisurf.h`): the white surface.
pub const GRAY_WHITE: i32 = 1;
/// `GRAY_CSF`: the pial surface.
pub const GRAY_CSF: i32 = 2;

/// `printf`'s `%2.2f`.
fn f22(v: f64) -> String {
    cfmt::pad(&cfmt::f(v, 2), 2)
}

/// How the searches read the segmentation and the brain: straight ([`Straight`], which threads
/// share) or through the general functions with the program's state ([`General`]).
pub trait Reads {
    /// The label at a point of the surface's coordinates (`MRISsurfaceRASToVoxelCached`,
    /// `MRIsampleVolumeType(SAMPLE_NEAREST)`, `nint`), and its voxel.
    fn label(&mut self, p: [f64; 3]) -> (i32, [f64; 3]);
    /// The segmentation's label at the voxel nearest to `v`.
    fn label_at_voxel(&mut self, v: [f64; 3]) -> i32;
    /// `(int)MRIgetVoxVal(mri_aseg, x, y, z, 0)` of a voxel of the volume.
    fn voxel(&mut self, x: i32, y: i32, z: i32) -> i32;
    /// `MRIsampleVolume(mri_brain, v...)` as a `float`.
    fn brain(&mut self, v: [f64; 3]) -> f32;
}

/// The straight reads; `failed` is set where the general functions must decide.
pub struct Straight<'a> {
    rows: [[f32; 4]; 4],
    seg: (&'a Mri, VolumeSampler<'a>),
    brain: Option<(&'a Mri, VolumeSampler<'a>)>,
    pub failed: bool,
}

impl<'a> Straight<'a> {
    /// The reader of `seg` (and `brain`) for `mris`, the program's cached map loaded for them;
    /// `None` where the volumes are not read straight.
    pub fn new(
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        seg: &'a Mri,
        brain: Option<&'a Mri>,
    ) -> Result<Option<Straight<'a>>, Fatal> {
        mris_load_ras2voxel_map(g, io, &mut sg.sras_map, seg, mris)?;
        let Some(rows) = sg.sras_map.sras2vox.as_ref().and_then(rows4x4) else {
            return Ok(None);
        };
        let Some(s) = VolumeSampler::new(seg) else {
            return Ok(None);
        };
        let brain = match brain {
            None => None,
            Some(b) => match VolumeSampler::new(b) {
                Some(s) => Some((b, s)),
                None => return Ok(None),
            },
        };
        Ok(Some(Straight {
            rows,
            seg: (seg, s),
            brain,
            failed: false,
        }))
    }

    /// The reader for one thread's vertex.
    pub fn again(&self) -> Straight<'a> {
        Straight {
            rows: self.rows,
            seg: self.seg,
            brain: self.brain,
            failed: false,
        }
    }
}

impl Reads for Straight<'_> {
    #[inline]
    fn label(&mut self, p: [f64; 3]) -> (i32, [f64; 3]) {
        let v = mul_rows4(&self.rows, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]).map(f64::from);
        let v = [v[0], v[1], v[2]];
        (self.label_at_voxel(v), v)
    }

    #[inline]
    fn label_at_voxel(&mut self, v: [f64; 3]) -> i32 {
        let (m, s) = &self.seg;
        if !v.iter().all(|x| x.abs() < 1e9) {
            self.failed = true;
            return 0;
        }
        let near = |x: f64| if x < 0.0 { x - 0.5 } else { x + 0.5 };
        let val = if index_not_in_volume(m, v[0], v[1], v[2]) == 1 {
            Some(m.outside_val)
        } else {
            let at = |x: f64, n: i32| f64::from((near(x) as i32).clamp(0, n - 1));
            let (w, h, d) = (m.vg.width, m.vg.height, m.vg.depth);
            s.try_sample(m, at(v[0], w), at(v[1], h), at(v[2], d), 0)
        };
        match val {
            Some(x) if x.abs() < 1e9 => near(x) as i32,
            _ => {
                self.failed = true;
                0
            }
        }
    }

    #[inline]
    fn voxel(&mut self, x: i32, y: i32, z: i32) -> i32 {
        let (m, s) = &self.seg;
        match s.try_sample(m, f64::from(x), f64::from(y), f64::from(z), 0) {
            Some(v) if v.abs() < 1e9 => v as i32,
            _ => {
                self.failed = true;
                0
            }
        }
    }

    fn brain(&mut self, v: [f64; 3]) -> f32 {
        let r = self
            .brain
            .as_ref()
            .and_then(|(m, s)| s.try_sample(m, v[0], v[1], v[2], 0));
        r.unwrap_or_else(|| {
            self.failed = true;
            0.0
        }) as f32
    }
}

/// The general functions with the program's state (one vertex at a time); an error they end the
/// program with waits in `fatal`.
pub struct General<'a, 'b, 'c> {
    pub g: &'a mut Globals,
    pub sg: &'a mut SurfGlobals,
    pub io: &'a mut Io<'b>,
    pub mris: &'c Mris,
    pub seg: &'c Mri,
    pub brain: Option<&'c Mri>,
    pub fatal: Option<Fatal>,
}

impl Reads for General<'_, '_, '_> {
    fn label(&mut self, p: [f64; 3]) -> (i32, [f64; 3]) {
        let r = mris_surface_ras_to_voxel_cached(
            self.g, self.sg, self.io, self.mris, self.seg, p[0], p[1], p[2],
        );
        match r {
            Ok(v) => (self.label_at_voxel(v), v),
            Err(f) => {
                self.fatal.get_or_insert(f);
                (0, [0.0; 3])
            }
        }
    }

    fn label_at_voxel(&mut self, v: [f64; 3]) -> i32 {
        let (_, val) = sample_volume_nearest(self.g, self.io.err, self.seg, v[0], v[1], v[2]);
        nint(self.g, val)
    }

    fn voxel(&mut self, x: i32, y: i32, z: i32) -> i32 {
        match mri_get_vox_val(self.g, self.io.err, self.seg, x, y, z, 0, 0) {
            Ok(v) => float_to_int(self.g, f64::from(v), "MRIcomputeLabelNormal"),
            Err(f) => {
                self.fatal.get_or_insert(f);
                0
            }
        }
    }

    fn brain(&mut self, v: [f64; 3]) -> f32 {
        let mut val = 0.0;
        if let Some(b) = self.brain {
            sample_volume(self.g, self.io.err, b, v[0], v[1], v[2], &mut val);
        }
        val as f32
    }
}

/// `MRIcomputeLabelNormal(mri_aseg, x0, y0, z0, label, whalf, &nx, &ny, &nz, use_abs)`: over the
/// voxels of `label` in the window of `whalf` voxels around the point (the boundary index tables
/// repeat the edge), each of the six face neighbours of another label adds its direction (its
/// absolute value with `use_abs`); the mean, scaled to length 1 (0 where no edge was found).
/// `dims` is the volume's extent.
pub fn compute_label_normal<S: Reads>(
    s: &mut S,
    dims: [i32; 3],
    p: [i32; 3],
    label: i32,
    whalf: i32,
    use_abs: bool,
) -> [f64; 3] {
    // `mri->xi[i]` (the tables' ends, 500 voxels away, are never reached from a voxel whose
    // label was read)
    let clamp = |i: i32, a: usize| i.clamp(0, (dims[a] - 1).max(0));
    let mut n = [0.0f64; 3];
    let mut nvox = 0i32;
    for xk in -whalf..=whalf {
        let xi = clamp(p[0] + xk, 0);
        for yk in -whalf..=whalf {
            let yi = clamp(p[1] + yk, 1);
            for zk in -whalf..=whalf {
                let zi = clamp(p[2] + zk, 2);
                if s.voxel(xi, yi, zi) != label {
                    continue;
                }
                for d in [
                    [-1, 0, 0],
                    [0, -1, 0],
                    [0, 0, -1],
                    [0, 0, 1],
                    [0, 1, 0],
                    [1, 0, 0],
                ] {
                    let v = s.voxel(
                        clamp(xi + d[0], 0),
                        clamp(yi + d[1], 1),
                        clamp(zi + d[2], 2),
                    );
                    if v != label {
                        nvox += 1;
                        for (t, c) in n.iter_mut().zip(d) {
                            *t += f64::from(if use_abs { c.abs() } else { c });
                        }
                    }
                }
            }
        }
    }
    if nvox > 0 {
        for t in &mut n {
            *t /= f64::from(nvox);
        }
    }
    let mag = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if mag > 0.0 {
        for t in &mut n {
            *t /= mag;
        }
    }
    n
}

/// The point `d` millimetres outward along the vertex's normal, in `double`.
pub fn outward(v: &Vertex, d: f64) -> [f64; 3] {
    [
        f64::from(v.x) + d * f64::from(v.nx),
        f64::from(v.y) + d * f64::from(v.ny),
        f64::from(v.z) + d * f64::from(v.nz),
    ]
}

/// The point `d` millimetres inward (`v->x - d * v->nx`).
fn inward(v: &Vertex, d: f64) -> [f64; 3] {
    [
        f64::from(v.x) - d * f64::from(v.nx),
        f64::from(v.y) - d * f64::from(v.ny),
        f64::from(v.z) - d * f64::from(v.nz),
    ]
}

/// The labels, outward or inward, that never bound the cortex of this hemisphere: the other
/// hemisphere's white matter, the ventricles, the vessels, the chiasm, the choroid plexus, the
/// deep gray matter but the putamen, the callosum, the brain stem; with `accumbens` the
/// accumbens too.
fn beside_midline(label: i32, contra_wm: i32, accumbens: bool) -> bool {
    use cma::*;
    label == contra_wm
        || [
            Left_Lateral_Ventricle,
            Left_vessel,
            Right_vessel,
            Optic_Chiasm,
            Left_choroid_plexus,
            Right_choroid_plexus,
            Third_Ventricle,
            Right_Lateral_Ventricle,
            Left_Caudate,
            Right_Caudate,
            Left_Pallidum,
            Right_Pallidum,
            Right_Thalamus_Proper,
            Left_Thalamus_Proper,
            Brain_Stem,
            Left_VentralDC,
            Right_VentralDC,
        ]
        .contains(&label)
        || is_cc(label)
        || (accumbens && is_accumbens(label))
}

/// The hypointensities the outward search takes for the white surface (the segmentation's "future"
/// signal abnormalities are not among them; the inward one takes `IS_WMSA`).
const HYPO: [i32; 5] = [
    cma::WM_hypointensities,
    cma::Left_WM_hypointensities,
    cma::Right_WM_hypointensities,
    cma::Left_non_WM_hypointensities,
    cma::Right_non_WM_hypointensities,
];

/// Where a vertex's search ends: what `MRISripMidline`'s loops leave in it.
#[derive(Clone, Copy, Default)]
struct Freeze {
    marked: bool,
    marked2: bool,
    val2: bool,
    /// the brain's intensity at the vertex, with `d` 0
    val: Option<f32>,
    /// `d` 0 without a value
    d0: bool,
}

/// `MRISripMidline`'s first three lines.
pub fn entering(mris: &Mris, which: i32, fix_mtl: bool) -> String {
    format!(
        "Entering: MRISripMidline(): inhibiting deformation at non-cortical midline structures...\n  which={which}, fix_mtl={}, using annot = {}\n#FML0# MRISripMidline(): nripped={}\n",
        i32::from(fix_mtl),
        i32::from(mris.ct.is_some()),
        count_ripped(mris)
    )
}

/// `MRISripMidline(mris, mri_aseg, mri_brain, hemi, which, fix_mtl)`: the unripped vertices whose
/// surroundings in the segmentation are not this hemisphere's cortex are marked, the marks closed
/// (dilated and eroded 3 times), their clusters of less than 5 vertices and (with an annotation)
/// those less than 60 % `unknown` unmarked, and the marked vertices ripped. `which` is
/// [`GRAY_WHITE`] or [`GRAY_CSF`] (the accumbens, the lesions, the putamen and the insula count for
/// the white surface only). A frozen vertex's `val` is the brain's intensity at it and its `d` 0;
/// `marked2` marks the ones beside a lesion; every `marked` ends 0. `name` is
/// `cma_label_to_name` (fs.gca's, for the diagnostic vertex's lines).
///
/// The distances are FreeSurfer's: each vertex's normal outward to 2 mm in steps of 0.5 (ending
/// at this hemisphere's cortex), inward to 2 mm, and for the white surface 10 mm along the third
/// surface axis for the putamen above the vertex.
#[allow(clippy::too_many_arguments)]
pub fn rip_midline(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    aseg: &Mri,
    brain: &Mri,
    hemi: &str,
    which: i32,
    fix_mtl: bool,
    name: fn(i32) -> &'static str,
) -> Result<i32, Fatal> {
    let _ = io.out.write_all(entering(mris, which, fix_mtl).as_bytes());
    let _ = io.out.flush();
    let lh = stricmp(g, hemi, "lh") == 0;
    let (contra_wm, wm, gm) = if lh {
        (
            cma::Right_Cerebral_White_Matter,
            cma::Left_Cerebral_White_Matter,
            cma::Left_Cerebral_Cortex,
        )
    } else {
        (
            cma::Left_Cerebral_White_Matter,
            cma::Right_Cerebral_White_Matter,
            cma::Right_Cerebral_Cortex,
        )
    };
    clear_marks(mris);
    clear_mark2s(mris);

    let entorhinal = match mris.ct.as_ref() {
        Some(ct) => ctab_find_name(g, ct, b"entorhinal"),
        None => -1,
    };
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let c = Case {
        white: which == GRAY_WHITE,
        fix_mtl,
        contra_wm,
        wm,
        gm,
        dims: [aseg.vg.width, aseg.vg.height, aseg.vg.depth],
        name,
    };
    // each vertex's search on the run's threads, straight; the diagnostic vertex and one the
    // general functions must decide afterwards
    let straight = Straight::new(g, sg, io, mris, aseg, Some(brain))?;
    let diag_vno = usize::try_from(g.gdiag_no).ok();
    let reproduce = g.notices.reproduce();
    let mut ctab_misses = 0usize;
    let mut late = Vec::new();
    let value = |mris: &Mris, vno: usize| -> Look {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked2 > 0 {
            return Look::Ripped;
        }
        let mut miss = false;
        if let Some(ct) = mris.ct.as_ref()
            && ctab_find_annotation(ct, v.annotation) == entorhinal
        {
            miss = entorhinal == -1;
            if !miss || reproduce {
                return Look::Entorhinal(miss);
            }
        }
        if Some(vno) == diag_vno {
            return Look::Late(miss);
        }
        let Some(mut s) = straight.as_ref().map(Straight::again) else {
            return Look::Late(miss);
        };
        let f = one_vertex(&mut s, &c, v, vno, &mut None);
        if s.failed {
            Look::Late(miss)
        } else {
            Look::Found(f, miss)
        }
    };
    crate::par::map_store(g.threads, nv, mris, value, |mris, vno, l| match l {
        Look::Ripped => mris.vertex_mut(vno).marked = 1,
        Look::Entorhinal(miss) => ctab_misses += usize::from(miss),
        Look::Late(miss) => {
            ctab_misses += usize::from(miss);
            late.push(vno);
        }
        Look::Found(f, miss) => {
            ctab_misses += usize::from(miss);
            f.store(mris.vertex_mut(vno));
        }
    });
    for vno in late {
        let mut log = (Some(vno) == diag_vno).then(String::new);
        if let Some(l) = log.as_mut() {
            let v = mris.vertex(vno);
            let index = mris
                .ct
                .as_ref()
                .map_or(0, |ct| ctab_find_annotation(ct, v.annotation));
            l.push_str(&format!(
                "vno {vno}: annotation {:x}, index {index}, EC {entorhinal}\n",
                v.annotation
            ));
            diag_break();
        }
        let mut s = General {
            g,
            sg,
            io,
            mris,
            seg: aseg,
            brain: Some(brain),
            fatal: None,
        };
        let f = one_vertex(&mut s, &c, mris.vertex(vno), vno, &mut log);
        if let Some(e) = s.fatal {
            return Err(e);
        }
        let _ = io.out.write_all(log.unwrap_or_default().as_bytes());
        f.store(mris.vertex_mut(vno));
    }
    if ctab_misses > 0 {
        g.notices.add(
            &FS_1549,
            format!("MRISripMidline: the annotation's colour table has no entorhinal: FreeSurfer takes the {ctab_misses} vertices whose colour the table does not hold for entorhinal and never freezes them"),
        );
    }
    let gv = usize::try_from(g.gdiag_no).ok().filter(|&n| n < nv);
    if let Some(n) = gv {
        let v = mris.vertex(n);
        let index = mris
            .ct
            .as_ref()
            .map_or(-1, |ct| ctab_find_annotation(ct, v.annotation));
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} before connected components, annot {} ({index})",
            v.marked, v.annotation
        );
        diag_break();
    }

    dilate_marked(mris, 3);
    erode_marked(mris, 3);
    let labels = segment_marked(g, io, mris, 1.0)?;
    let gv = gv.filter(|&n| n > 0);
    if let Some(n) = gv {
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} after morphology",
            mris.vertex(n).marked
        );
    }
    let unknown = match mris.ct.as_ref() {
        Some(ct) => Some(ctab_find_name(g, ct, b"unknown")),
        None => None,
    };
    for (n, l) in labels.iter().enumerate() {
        let pts = &l.lv[..usize::try_from(l.n_points).unwrap_or(0)];
        if l.n_points < 5 {
            // (`omp_get_thread_num()` outside a parallel region)
            let _ = writeln!(
                io.out,
                "removing {} vertices from ripped group in thread:0",
                l.n_points
            );
            for p in pts {
                mris.vertex_mut(p.vno as usize).marked = 0;
            }
        }
        let Some(index) = unknown else { continue };
        let annotation = match mris.ct.as_ref() {
            Some(ct) => ctab_annotation_at_index(g, io.err, ct, index).ok(),
            None => None,
        };
        if annotation.is_none() {
            g.notices.add(
                &FS_1550,
                "MRISripMidline: the annotation's colour table has no unknown: FreeSurfer compares each cluster with a number never written (only vertices without a colour count as unknown here)",
            );
        }
        let count = pts
            .iter()
            .filter(|p| {
                let v = mris.vertex(p.vno as usize);
                (Some(v.annotation) == annotation || v.annotation == 0) && v.marked2 == 0
            })
            .count();
        let pct = count as f64 / f64::from(l.n_points);
        if pct < 0.6 {
            let _ = writeln!(
                io.out,
                "deleting segment {n} with {} points - only {}% unknown, v={}",
                l.n_points,
                f22(100.0 * pct),
                pts[0].vno
            );
            for p in pts {
                let v = mris.vertex_mut(p.vno as usize);
                if v.marked2 == 0 {
                    v.marked = 0;
                    if p.vno == g.gdiag_no {
                        let _ = writeln!(
                            io.out,
                            "removing mark from v {} due to non-unknown aparc",
                            p.vno
                        );
                    }
                }
            }
        }
    }
    if let Some(n) = gv {
        let _ = writeln!(
            io.out,
            "v {n}: ripflag = {} after connected components",
            mris.vertex(n).marked
        );
    }
    rip_marked(mris);
    let (mut nmarked, mut nmarked2, mut nripped) = (0, 0, 0);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        nmarked += i32::from(v.marked != 0);
        nmarked2 += i32::from(v.marked2 != 0);
        nripped += i32::from(v.ripflag != 0);
    }
    let _ = writeln!(
        io.out,
        "#FML# MRISripMidline(): nmarked={nmarked}, nmarked2={nmarked2}, nripped={nripped}"
    );
    let _ = io.out.flush();
    set_all_marks(mris, 0);
    Ok(NO_ERROR)
}

/// What a vertex's look gives [`rip_midline`]'s loop (the flag: FS-1549's vertex).
enum Look {
    Ripped,
    Entorhinal(bool),
    Late(bool),
    Found(Freeze, bool),
}

/// [`rip_midline`]'s fixed values.
struct Case {
    white: bool,
    fix_mtl: bool,
    contra_wm: i32,
    wm: i32,
    gm: i32,
    dims: [i32; 3],
    name: fn(i32) -> &'static str,
}

impl Freeze {
    fn store(&self, v: &mut Vertex) {
        if self.marked2 {
            v.marked2 = 1;
        }
        if self.val2 {
            v.val2 = 1.0;
        }
        if let Some(x) = self.val {
            v.val = x;
        }
        if self.val.is_some() || self.d0 {
            v.d = 0.0;
        }
        if self.marked {
            v.marked = 1;
        }
    }
}

/// The three searches of [`rip_midline`] for one unripped vertex (its position and normal are
/// read, nothing is stored); `log` takes the diagnostic vertex's lines.
fn one_vertex<S: Reads>(
    s: &mut S,
    c: &Case,
    v: &Vertex,
    vno: usize,
    log: &mut Option<String>,
) -> Freeze {
    let white = c.white;
    let mut f = Freeze::default();
    let lesion = |label: i32| label == cma::Left_Lesion || label == cma::Right_Lesion;
    // the segmentation's voxel of the vertex itself (`MRISvertexToVoxel`)
    let own = [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
    // the brain's intensity at the vertex itself, as `v->val` keeps it (the segmentation's voxel,
    // read in the brain's volume)
    let mut at_vertex: Option<f32> = None;
    let mut here = |s: &mut S| -> f32 {
        *at_vertex.get_or_insert_with(|| {
            let (_, p) = s.label(own);
            s.brain(p)
        })
    };
    let dist_line = |log: &mut Option<String>, d: f64, label: i32| {
        if let Some(l) = log.as_mut() {
            l.push_str(&format!(
                "vno {vno}: dist {} - {} ({label})\n",
                f22(d),
                (c.name)(label)
            ));
        }
    };

    // outward
    for k in 0..=4 {
        let d = f64::from(k) * 0.5;
        let (label, _) = s.label(outward(v, d));
        dist_line(log, d, label);
        if d > 0.0 && label == c.gm {
            break;
        }
        if beside_midline(label, c.contra_wm, white)
            || (white && (lesion(label) || HYPO.contains(&label)))
            || (c.fix_mtl && (cma::is_hippo(label) || cma::is_amygdala(label)))
        {
            if lesion(label) || cma::is_wmsa(label) {
                f.marked2 = true;
            }
            f.val = Some(here(s));
            f.marked = true;
        }
    }
    if let Some(l) = log.as_mut()
        && cma::is_putamen(s.label(own).0)
    {
        l.push_str(&format!(
            "vno={vno}, putamen label: running compute_label_normal\n"
        ));
    }

    // inward, for the white surface: the lesions, and the putamen, the accumbens and the claustrum
    // beside the insula
    if white {
        for k in 0..=4 {
            let d = f64::from(k) * 0.5;
            let (label, p) = s.label(inward(v, d));
            dist_line(log, -d, label);
            if d < 1.0 && (lesion(label) || cma::is_wmsa(label)) {
                f.marked = true;
                f.marked2 = true;
            }
            if cma::is_putamen(label) || cma::is_accumbens(label) || cma::is_claustrum(label) {
                let [nx, ny, nz] =
                    compute_label_normal(s, c.dims, p.map(|x| x as i32), label, 3, true);
                if nx.abs() > ny.abs() && nx.abs() > nz.abs() {
                    let what = if cma::is_accumbens(label) {
                        f.d0 = true;
                        "accumbens on midline"
                    } else {
                        f.val = Some(here(s));
                        "putamen/claustrum in insula"
                    };
                    f.marked = true;
                    if let Some(l) = log.as_mut() {
                        l.push_str(&format!("marking vertex {vno} as adjacent to {what}\n"));
                    }
                    break;
                }
            }
        }
    }

    // inward, for both surfaces
    for k in 0..=4 {
        let d = f64::from(k) * 0.5;
        let (label, _) = s.label(inward(v, d));
        if d < 1.1 && (label == c.wm || label == c.gm) {
            break;
        }
        if !white && d < 1.0 && (lesion(label) || cma::is_wmsa(label)) {
            f.val2 = true;
        }
        if beside_midline(label, c.contra_wm, white) || (white && d < 1.1 && cma::is_putamen(label))
        {
            if (label == cma::Left_Lateral_Ventricle || label == cma::Right_Lateral_Ventricle)
                && d > 1.0
            {
                break;
            }
            f.val = Some(here(s));
            f.marked = true;
        }
    }

    // the putamen above the vertex (the third surface axis), for the white surface
    if white {
        let (mut adjacent, mut total, mut nvox) = (false, 0, 0);
        for k in 0..=20 {
            let d = f64::from(k) * 0.5;
            let (label, _) = s.label([own[0], own[1], own[2] + d]);
            if cma::is_putamen(label) {
                nvox += 1;
                if d < 1.5 {
                    adjacent = true;
                }
            }
            total += 1;
        }
        if adjacent && f64::from(nvox) / f64::from(total) > 0.5 {
            let (label, p) = s.label(own);
            let [nx, ny, nz] = compute_label_normal(s, c.dims, p.map(|x| x as i32), label, 3, true);
            if ny > 0.0 && ny.abs() > nx.abs() && ny.abs() > nz.abs() {
                f.val = Some(here(s));
                f.marked = true;
            }
        }
    }
    f
}
