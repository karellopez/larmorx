// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cortex label and the surface's marked segments (fs.surf, wave 3.4, track C relay 66, for
//! `mri_label2label --label-cortex`, queue item 3.4-29): FreeSurfer 8.2.0's `utils/mrisutils.cpp`
//! `MRIScortexLabel` (line 1534) and `MRIScortexLabelDECC` (1766), `utils/mrisurf_defect.cpp`'s
//! `MRISsegmentMarked` (15067) and `utils/label.cpp`'s `LabelFromMarkedSurface` (1678).
//!
//! FS-1451 and FS-1452: the two cortex labels FreeSurfer crashes on (no vertex left as cortex; no
//! segment of area 1 or more after the erosion and dilation).

// The loops index as FreeSurfer's C does (one vertex number for several arrays).
#![allow(clippy::needless_range_loop)]

use larmorx_core::defects::{FS_1451, FS_1452};
use larmorx_freesurfer_core::cstd::{double_to_int_x86, format_double};
use larmorx_freesurfer_core::diag;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, mul4x4_vec4};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_io::label::{Label, label_alloc, label_copy};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{Mri, MriRegion};
use larmorx_freesurfer_mri::vol_geom::world_to_voxel;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Accumbens_area, Left_Caudate, Left_Cerebral_Cortex, Left_Lateral_Ventricle,
    Left_Lesion, Left_Pallidum, Left_Putamen, Left_Thalamus, Left_VentralDC, Right_Accumbens_area,
    Right_Caudate, Right_Cerebral_Cortex, Right_Lateral_Ventricle, Right_Lesion, Right_Pallidum,
    Right_Putamen, Right_Thalamus, Right_VentralDC, Third_Ventricle, is_amygdala, is_cc, is_hippo,
    is_lat_vent, is_wm,
};
use larmorx_freesurfer_volume::coords::{
    SAMPLE_NEAREST, surface_ras_to_voxel, voxel_from_surface_ras,
};
use larmorx_freesurfer_volume::labels::{
    mri_label_bounding_box, mri_labels_in_nbhd, mri_labels_in_nbhd_each,
};
use larmorx_freesurfer_volume::sample::sample_volume_type;

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::discrete::{clear_marks, dilate_marked, set_marks};
use crate::labelsurf::{label_area, label_dilate, label_erode, label_mark, label_unmark};
use crate::mris::Mris;
use crate::props11::vertex_to_voxel;
use crate::valmarks::{erode_marked, invert_marks};
use crate::views::CURRENT_VERTICES;

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `MRISsegmentMarked(mris, &labels, &nlabels, min_label_area)`: the surface's connected segments
/// of marked vertices. The marks kept aside, every nonzero mark made 1; then, while an unripped
/// vertex marked 1 remains (the first in vertex order), a label of `nvertices` places starting at
/// it (its current position) is grown over the marked neighbours (`LabelFillMarked`, which marks
/// them 2) and kept (a copy, `LabelCopy`: `nvertices` places) when its area (`LabelArea`) is at
/// least `min_label_area`. The marks restored. The labels in the order found.
///
/// Each search resumes at the vertex the last one found (FreeSurfer starts again at 0): the
/// vertices before it are no longer marked 1, as a fill marks only 2, so the same vertex is
/// found.
pub fn segment_marked(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    min_label_area: f32,
) -> Result<Vec<Label>, Fatal> {
    let nv = nverts(mris);
    let marks: Vec<i16> = (0..nv).map(|vno| mris.vertex(vno).marked).collect();
    for vno in 0..nv {
        let v = mris.vertex_mut(vno);
        if v.marked != 0 {
            v.marked = 1;
        }
    }
    let mut labels = Vec::new();
    let mut nbrs = Vec::new();
    let mut start = 0usize;
    loop {
        let found = (start..nv).find(|&vno| {
            let v = mris.vertex(vno);
            v.ripflag == 0 && v.marked == 1
        });
        let Some(vno) = found else {
            break;
        };
        start = vno;
        let mut area = label_alloc(g, io.env, io.err, mris.nvertices, None, None)?;
        area.n_points = 1;
        let v = mris.vertex(vno);
        (area.lv[0].x, area.lv[0].y, area.lv[0].z) = (v.x, v.y, v.z);
        area.lv[0].vno = vno as i32;
        fill_marked(&mut area, mris, &mut nbrs);
        // the area (a double) against the float bound
        if label_area(g, &area, mris) >= f64::from(min_label_area) {
            labels.push(label_copy(g, io.env, io.err, &area, None)?);
        }
    }
    for (vno, &m) in marks.iter().enumerate() {
        mris.vertex_mut(vno).marked = m;
    }
    Ok(labels)
}

/// `LabelFillMarked(area, mris)` for a label whose points all name vertices of the surface (as
/// [`segment_marked`]'s do), as one queue: each point in turn (those added included) has its
/// vertex marked 2 and, when that vertex is not ripped, each unripped neighbour marked 1 marked 2
/// and added (its vertex and current position) while the label has room. FreeSurfer's passes
/// visit the points present at each pass's start again and again; a point visited once finds no
/// neighbour marked 1 the next time (marks only become 2), so its points, their order and the
/// marks are the same, without the passes' repeated visits.
fn fill_marked(area: &mut Label, mris: &mut Mris, nbrs: &mut Vec<i32>) {
    let max = area.max_points;
    let mut count = area.n_points;
    let mut n = 0usize;
    while (n as i32) < count && count < max {
        let vno = area.lv[n].vno as usize;
        n += 1;
        mris.vertex_mut(vno).marked = 2;
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        nbrs.clear();
        {
            let vt = mris.topology(vno);
            let v = vt.v.as_deref().unwrap_or(&[]);
            nbrs.extend_from_slice(&v[..usize::try_from(vt.vnum).unwrap_or(0).min(v.len())]);
        }
        for &nb in nbrs.iter() {
            let vn = mris.vertex_mut(nb as usize);
            if vn.ripflag != 0 {
                continue;
            }
            if vn.marked == 1 {
                vn.marked = 2;
                let (x, y, z) = (vn.x, vn.y, vn.z);
                let lv = &mut area.lv[count as usize];
                count += 1;
                lv.vno = nb;
                (lv.x, lv.y, lv.z) = (x, y, z);
            }
            if count >= max {
                break;
            }
        }
    }
    area.n_points = count;
}

/// `LabelFromMarkedSurface(mris)`: a label (`LabelAlloc` of as many places as points, no names)
/// of the vertices whose mark is not 0 (ripped ones too), in vertex order, each with its current
/// position and its `stat`; `None` when no vertex is marked.
pub fn label_from_marked_surface(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
) -> Result<Option<Label>, Fatal> {
    let nv = nverts(mris);
    let npoints = (0..nv).filter(|&vno| mris.vertex(vno).marked != 0).count();
    if npoints == 0 {
        return Ok(None);
    }
    let mut area = label_alloc(g, io.env, io.err, npoints as i32, None, None)?;
    let mut n = 0usize;
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.marked == 0 {
            continue;
        }
        let lv = &mut area.lv[n];
        (lv.x, lv.y, lv.z) = (v.x, v.y, v.z);
        lv.vno = vno as i32;
        lv.stat = v.stat;
        n += 1;
    }
    area.n_points = npoints as i32;
    Ok(Some(area))
}

/// The aseg copy's tkregister-RAS-to-voxel step (`MRIsurfaceRASToVoxel`): FreeSurfer makes the
/// matrix again at every call (the same matrix: the geometry does not change); here it is made
/// once, except when the verbose diagnostic would print it at every call.
struct Sras2Vox {
    m: Option<Matrix>,
    each_call: bool,
}

impl Sras2Vox {
    fn new(g: &mut Globals, io: &mut Io, aseg: &mut Mri) -> Result<Sras2Vox, Fatal> {
        let each_call = g.gdiag_no > 0 && diag::verbose_on(g);
        let m = if each_call {
            None
        } else {
            voxel_from_surface_ras(g, io.out, io.err, &mut aseg.vg)?
        };
        Ok(Sras2Vox { m, each_call })
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(
        &self,
        g: &mut Globals,
        io: &mut Io,
        aseg: &mut Mri,
        x: f64,
        y: f64,
        z: f64,
    ) -> Result<[f64; 3], Fatal> {
        if !self.each_call
            && let Some(m) = self.m.as_ref()
            && let Some(r) = mul4x4_vec4(m, [x as f32, y as f32, z as f32, 1.0])
        {
            return Ok([f64::from(r[0]), f64::from(r[1]), f64::from(r[2])]);
        }
        let (_, p) = surface_ras_to_voxel(g, io.out, io.err, &mut aseg.vg, x, y, z)?;
        Ok(p)
    }
}

/// A surface position in the aseg's voxels: `MRIworldToVoxel` for a surface in scanner RAS
/// (`useRealRAS`), else `MRIsurfaceRASToVoxel`.
#[allow(clippy::too_many_arguments)]
fn to_voxel(
    g: &mut Globals,
    io: &mut Io,
    use_real_ras: bool,
    s2v: &Sras2Vox,
    aseg: &mut Mri,
    x: f64,
    y: f64,
    z: f64,
) -> Result<[f64; 3], Fatal> {
    if use_real_ras {
        let (a, b, c) = world_to_voxel(g, io.out, io.err, &mut aseg.vg, x, y, z)?;
        Ok([a, b, c])
    } else {
        s2v.apply(g, io, aseg, x, y, z)
    }
}

/// `MRIsampleVolumeType(aseg, x, y, z, &val, SAMPLE_NEAREST)`, then `nint`.
fn label_near(g: &mut Globals, io: &mut Io, aseg: &Mri, p: [f64; 3]) -> Result<(i32, f64), Fatal> {
    let mut val = 0.0f64;
    sample_volume_type(g, io.err, aseg, p[0], p[1], p[2], &mut val, SAMPLE_NEAREST)?;
    Ok((nint(g, val), val))
}

/// `%g` of a `double`.
fn fg(x: f64) -> String {
    format_double("%g", x).unwrap_or_default()
}

/// The labels whose presence along a vertex's normal (0 to 2 mm) takes it out of the cortex
/// (`MRIScortexLabel`'s list; `base` the label at the vertex itself).
fn medial_wall(label: i32, base: i32, keep_hip_amyg: bool, nucacc: bool) -> bool {
    label == Left_Lateral_Ventricle
        || (!keep_hip_amyg && (is_hippo(label) || is_amygdala(label)))
        || (is_wm(label) && is_wm(base) && base != label)
        || label == Right_Lateral_Ventricle
        || label == Third_Ventricle
        || (nucacc && (label == Left_Accumbens_area || label == Right_Accumbens_area))
        || label == Left_Caudate
        || label == Right_Caudate
        || is_cc(label)
        || label == Left_Pallidum
        || label == Right_Pallidum
        || is_lat_vent(label)
        || label == Right_Thalamus
        || label == Left_Thalamus
        || label == Brain_Stem
        || label == Left_VentralDC
        || label == Right_VentralDC
}

/// `sscanf(s, "%d", &v)` into `v` (unchanged when nothing is read).
fn scan_d(g: &mut Globals, s: &str, v: &mut i32) {
    use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let r = sc.d(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1
        && let Some(r) = r
    {
        *v = r;
    }
}

/// `MRIScortexLabel(mris, aseg, min_vertices, KeepHipAmyg)`: the vertices of the surface that lie
/// on cortex by the aseg. `FS_NUCACC_IS_MEDIAL_WALL` (`%d`, default 0) makes the accumbens medial
/// wall. Prints ` Generating cortex label... RemoveHipAmgy=<k>`, ` NucAccIsMedialWall=<n>`,
/// ` mris->useRealRAS=<r>`. On a copy of the aseg the last 4 slices of each lateral ventricle's
/// bounding box lose that ventricle's voxels; every unripped vertex is marked; then each unripped
/// vertex not already cortex (`marked2` above 0) loses its mark (`marked3` cleared first) when, at
/// 0, 0.5, ..., 2 mm along its normal (`double` steps, the aseg's nearest voxel, `nint`), a medial
/// wall label is met (a lesion label also sets `marked3`); when the thalamus near its voxel (`nint`
/// of `MRISvertexToVoxel`, within 2 voxels) has a lateral ventricle of its side; when putamen
/// covers more than half of the 21 samples 0 to 10 mm above it with one within 1.5 mm; or, still
/// marked, when no cortex label lies within 5 voxels (the voxel truncated). Then the marks inverted
/// (non-cortex), dilated and eroded once, its segments found (`MRISsegmentMarked`, `<n>
/// non-cortical segments detected`); a negative `min_vertices` becomes the largest segment's size
/// (`only using segment with <n> vertices`); each smaller segment is erased (`erasing segment <k>
/// (vno[0] = <v>)`: its vertices made cortex, lesions kept); the marks inverted back; the label of
/// the marked vertices ([`label_from_marked_surface`], `None` for none). With `Gdiag_no`, its
/// vertex's diagnostics. The loop is serial in FreeSurfer (its OpenMP pragma's level is `serial`).
#[allow(clippy::too_many_arguments)]
pub fn cortex_label(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    aseg_in: &Mri,
    mut min_vertices: i32,
    keep_hip_amyg: i32,
) -> Result<Option<Label>, Fatal> {
    let mut nucacc = 0i32;
    if let Some(s) = io
        .env
        .get("FS_NUCACC_IS_MEDIAL_WALL")
        .map(|v| v.to_string_lossy().into_owned())
    {
        scan_d(g, &s, &mut nucacc);
    }
    let _ = writeln!(
        io.out,
        " Generating cortex label... RemoveHipAmgy={keep_hip_amyg}"
    );
    let _ = writeln!(io.out, " NucAccIsMedialWall={nucacc}");
    let _ = writeln!(io.out, " mris->useRealRAS={}", mris.useRealRAS);

    let mut aseg = mri_copy(g, io.out, io.err, aseg_in, None)?
        .into_new()
        .expect("MRIcopy into a new volume");

    // remove the posterior few mm of the ventricles
    let erase_mm = 3;
    for target in [Left_Lateral_Ventricle, Right_Lateral_Ventricle] {
        let mut b = MriRegion::default();
        mri_label_bounding_box(g, io.err, &aseg, target, &mut b)?;
        let (z0, z1) = (
            b.z.wrapping_add(b.dz).wrapping_sub(erase_mm + 1),
            b.z.wrapping_add(b.dz),
        );
        for z in z0..z1 {
            for y in 0..aseg.vg.height {
                for x in 0..aseg.vg.width {
                    let label = mri_get_vox_val(g, io.err, &aseg, x, y, z, 0, 0)? as i32;
                    if label == target {
                        mri_set_vox_val(g, io.err, &mut aseg, x, y, z, 0, 0.0, 0)?;
                    }
                }
            }
        }
    }

    set_marks(mris, 1);
    let gno = g.gdiag_no;
    let nv = nverts(mris);
    let diag_vertex = usize::try_from(gno).ok().filter(|&v| v < nv);
    if gno > 0
        && let Some(d) = diag_vertex
    {
        let _ = writeln!(io.out, "vno {gno}, Start: marked={}", mris.vertex(d).marked);
    }

    let s2v = Sras2Vox::new(g, io, &mut aseg)?;
    let real = mris.useRealRAS != 0;
    let keep = keep_hip_amyg != 0;
    let nuc = nucacc != 0;
    for vno in 0..nv {
        {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.marked2 > 0 {
                continue;
            }
        }
        mris.vertex_mut(vno).marked3 = 0;
        let v = mris.vertex(vno).clone();
        let is_diag = vno as i32 == gno;
        let (px, py, pz) = (f64::from(v.x), f64::from(v.y), f64::from(v.z));
        let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));

        let mut base_label = 0i32;
        let mut d = 0.0f64;
        while d <= 2.0 {
            let (xs, ys, zs) = (px + d * nx, py + d * ny, pz + d * nz);
            let p = to_voxel(g, io, real, &s2v, &mut aseg, xs, ys, zs)?;
            let (label, _) = label_near(g, io, &aseg, p)?;
            if d.abs() < 0.00001 {
                base_label = label;
            }
            if is_diag {
                let _ = writeln!(
                    io.out,
                    "vno {vno} d={} label={label} marked={} ({} {} {}) ({} {} {}) ({} {} {})",
                    fg(d),
                    mris.vertex(vno).marked,
                    fg(px),
                    fg(py),
                    fg(pz),
                    fg(xs),
                    fg(ys),
                    fg(zs),
                    double_to_int_x86(p[0]),
                    double_to_int_x86(p[1]),
                    double_to_int_x86(p[2])
                );
            }
            if medial_wall(label, base_label, keep, nuc) {
                mris.vertex_mut(vno).marked = 0;
                if is_diag {
                    let _ = writeln!(
                        io.out,
                        "vno {vno} bad label {label}  ({} {} {})",
                        fg(p[0]),
                        fg(p[1]),
                        fg(p[2])
                    );
                }
            }
            if label == Left_Lesion || label == Right_Lesion {
                let vm = mris.vertex_mut(vno);
                vm.marked = 0;
                vm.marked3 = 1;
                if is_diag {
                    let _ = writeln!(io.out, "vno {vno} is lesion");
                }
            }
            d += 0.5;
        }

        // the region between the callosum and the thalamus on the midline
        let pv = vertex_to_voxel(g, sg, io, mris, &v, &aseg)?;
        let (x, y, z) = (nint(g, pv[0]), nint(g, pv[1]), nint(g, pv[2]));
        let lr = mri_labels_in_nbhd_each(
            g,
            io.err,
            &aseg,
            x,
            y,
            z,
            2,
            &[Left_Thalamus, Right_Thalamus],
        )?;
        let (left, right) = (lr[0], lr[1]);
        if left != 0 && left >= right {
            if mri_labels_in_nbhd(g, io.err, &aseg, x, y, z, 2, Left_Lateral_Ventricle)? > 0 {
                mris.vertex_mut(vno).marked = 0;
                if is_diag {
                    let _ = writeln!(io.out, "vno {vno} near left thal");
                }
            }
        } else if right != 0
            && right >= left
            && mri_labels_in_nbhd(g, io.err, &aseg, x, y, z, 2, Right_Lateral_Ventricle)? > 0
        {
            mris.vertex_mut(vno).marked = 0;
            if is_diag {
                let _ = writeln!(io.out, "vno {vno} near right thal");
            }
        }
        // its value unused
        label_near(g, io, &aseg, pv)?;

        // putamen superior to the vertex: basal forebrain, not cortex
        let (mut adjacent, mut total_vox, mut nvox) = (false, 0i32, 0i32);
        let mut d = 0.0f64;
        while d <= 10.0 {
            let p = to_voxel(g, io, real, &s2v, &mut aseg, px, py, pz + d)?;
            let (label, _) = label_near(g, io, &aseg, p)?;
            if label == Left_Putamen || label == Right_Putamen {
                nvox += 1;
                if d < 1.5 {
                    adjacent = true;
                }
            }
            d += 0.5;
            total_vox += 1;
        }
        if adjacent && f64::from(nvox) / f64::from(total_vox) > 0.5 {
            mris.vertex_mut(vno).marked = 0;
            if is_diag {
                let _ = writeln!(io.out, "vno {vno} more than 50% putamen");
            }
        }

        if mris.vertex(vno).marked != 0 {
            let p = vertex_to_voxel(g, sg, io, mris, &v, &aseg)?;
            let (xi, yi, zi) = (
                double_to_int_x86(p[0]),
                double_to_int_x86(p[1]),
                double_to_int_x86(p[2]),
            );
            let c = mri_labels_in_nbhd_each(
                g,
                io.err,
                &aseg,
                xi,
                yi,
                zi,
                5,
                &[Left_Cerebral_Cortex, Right_Cerebral_Cortex],
            )?;
            let (lh, rh) = (c[0], c[1]);
            if lh == 0 && rh == 0 {
                mris.vertex_mut(vno).marked = 0;
                if is_diag {
                    let _ = writeln!(
                        io.out,
                        "no cortical GM found in vicinity - removing {vno}  vertex from cortex"
                    );
                }
            }
        }
    }

    if gno > 0
        && let Some(d) = diag_vertex
    {
        let _ = writeln!(
            io.out,
            "vno {gno}, Post Loop marked={}",
            mris.vertex(d).marked
        );
    }

    // remove small holes that should not be non-cortex
    invert_marks(mris);
    dilate_marked(mris, 1);
    erode_marked(mris, 1);
    let segments = segment_marked(g, io, mris, 0.0)?;
    let nlabels = segments.len();
    let _ = writeln!(io.out, "{nlabels} non-cortical segments detected");
    if min_vertices < 0 {
        for s in &segments {
            if s.n_points > min_vertices {
                min_vertices = s.n_points;
            }
        }
        let _ = writeln!(io.out, "only using segment with {min_vertices} vertices");
    }
    for (n, s) in segments.iter().enumerate() {
        if s.n_points < min_vertices {
            let _ = writeln!(io.out, "erasing segment {n} (vno[0] = {})", s.lv[0].vno);
            for i in 0..usize::try_from(s.n_points).unwrap_or(0) {
                let vno = s.lv[i].vno as usize;
                let v = mris.vertex_mut(vno);
                if v.marked3 != 0 {
                    continue;
                }
                v.marked = 0;
            }
        }
    }
    drop(segments);

    invert_marks(mris);
    if gno >= 0
        && let Some(d) = diag_vertex
    {
        let not = if mris.vertex(d).marked != 0 {
            ""
        } else {
            "NOT "
        };
        let _ = writeln!(io.out, "v {gno}: is {not}in cortex label");
    }
    label_from_marked_surface(g, io, mris)
}

/// `MRIScortexLabelDECC(mris, aseg, ndilate, nerode, min_vertices, KeepHipAmyg)`: the cortex
/// label ([`cortex_label`]) eroded `nerode` times, dilated `ndilate` times (current positions);
/// the surface's marks cleared, the label marked, its segments of area 1 or more found; the
/// largest (the first of the largest size) kept marked, the others unmarked; the label of the
/// marked vertices ([`label_from_marked_surface`]).
///
/// **FS-1451:** no vertex left as cortex: FreeSurfer erodes a missing label and crashes (status
/// 139); by default the error `MRIScortexLabelDECC: no vertex of the surface is cortex` and status
/// 1. **FS-1452:** no segment of area 1 or more (the erosion took every point, or the segments are
/// smaller): FreeSurfer reads a missing first segment and crashes; by default the error
/// `MRIScortexLabelDECC: no cortex segment of area 1 or more` and status 1.
#[allow(clippy::too_many_arguments)]
pub fn cortex_label_decc(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    aseg: &Mri,
    ndilate: i32,
    nerode: i32,
    min_vertices: i32,
    keep_hip_amyg: i32,
) -> Result<Option<Label>, Fatal> {
    let Some(mut lcortex) = cortex_label(g, sg, io, mris, aseg, min_vertices, keep_hip_amyg)?
    else {
        g.notices.add(
            &FS_1451,
            "MRIScortexLabelDECC: no vertex of the surface is cortex: FreeSurfer erodes a missing label and crashes",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        log::error_exit(
            g,
            io.err,
            1,
            "MRIScortexLabelDECC: no vertex of the surface is cortex",
        )?;
        return Ok(None);
    };
    label_erode(g, io, &mut lcortex, mris, nerode)?;
    label_dilate(g, io, &mut lcortex, mris, ndilate, CURRENT_VERTICES, None)?;

    clear_marks(mris);
    label_mark(g, &lcortex, mris);
    let labels = segment_marked(g, io, mris, 1.0)?;
    if labels.is_empty() {
        g.notices.add(
            &FS_1452,
            "MRIScortexLabelDECC: no cortex segment of area 1 or more: FreeSurfer reads a missing segment and crashes",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        log::error_exit(
            g,
            io.err,
            1,
            "MRIScortexLabelDECC: no cortex segment of area 1 or more",
        )?;
        return Ok(None);
    }
    let (mut max_n, mut max_l) = (0usize, labels[0].n_points);
    for (n, l) in labels.iter().enumerate().skip(1) {
        if l.n_points > max_l {
            max_l = l.n_points;
            max_n = n;
        }
    }
    for (n, l) in labels.iter().enumerate() {
        if n != max_n {
            label_unmark(g, l, mris);
        }
    }
    drop(labels);
    drop(lcortex);
    label_from_marked_surface(g, io, mris)
}
