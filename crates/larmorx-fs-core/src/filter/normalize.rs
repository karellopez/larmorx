// SPDX-License-Identifier: Apache-2.0
//! The intensity normalisation (`specs/freesurfer-filter.md` §26): the windows and peaks of the one-dimensional one, the
//! control points (searched, from a file, from a label), the bias image, the gentle normalisation and the
//! bias correction.
//!
//! A control-point search asks whether every voxel of a voxel's window lies between two limits: that is whether none outside them is near,
//! one bit a voxel spread along the columns, the rows and the slices in turn. Its time does not grow with the
//! window's volume.

use larmorx_core::cscan::sscanf_f32;
use larmorx_core::cubic_spline::{open_spline, open_splint};
use larmorx_core::defects::{
    FS_17, FS_587, FS_588, FS_589, FS_590, FS_591, FS_592, FS_593, FS_594, FS_595, FS_600,
};

use super::{Elem, F32, Values, each, extents, frame_mut, plain, set_plain};
use crate::clib::atof;
use crate::clib::printf::sprintf_f64;
use crate::labels::label::{Label, coords};
use crate::maths::histo::Histogram;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::{Output, Returned};
use crate::mri::lta::lta_type;
use crate::mri::{Mri, Region, types};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::geometry::SurfacePoint;
use crate::volume::{Dst, VolOut, Vols};

/// `DEFAULT_DESIRED_WHITE_MATTER_VALUE`.
pub const WHITE_MATTER: f32 = 110.0;
/// `MAX_SPLINE_POINTS`: the most windows, and peaks of a spline.
const MOST_WINDOWS: i32 = 80;
/// The width of a window of the one-dimensional normalisation.
const WINDOW_WIDTH: i32 = 120;
/// The voxels FreeSurfer's index tables reach past a volume's sides.
const MARGIN: f64 = 500.0;
/// The peaks' search: the half-size of its window, the part of the peak, the first bin.
const PEAK_WINDOW: i32 = 7;
const PEAK_PART: f32 = 0.15;
const FIRST_BIN: i32 = 3;
/// The value of a control point a search finds, and of one from a file.
pub(crate) const FOUND: u8 = 128;
pub(crate) const FILED: i32 = 255;

/// `MRI_NORM_INFO`: the windows of the one-dimensional normalisation.
#[derive(Clone, Debug, Default)]
pub struct NormInfo {
    pub windows_above: i32,
    pub windows_below: i32,
    pub white_matter: i32,
    pub sigma: f32,
    pub max_gradient: f32,
    pub regions: Vec<Region>,
    pub histograms: Vec<Histogram>,
}

/// What the normalisation keeps for the whole run: the control points of a file or a label, the names its volumes are
/// written under, whether the volume's size was reported.
#[derive(Clone, Debug, Default)]
pub struct NormState {
    pub(crate) points: Vec<[i32; 3]>,
    pub(crate) control_name: Option<Vec<u8>>,
    pub(crate) bias_name: Option<Vec<u8>>,
    pub(crate) size_reported: bool,
    /// The calls of the three-dimensional normalisation and of its pruning (the diagnostics' names).
    pub(crate) calls: i32,
    pub(crate) prunings: i32,
}

/// C's `floorf`, NaN rules kept.
fn floorf(v: f32) -> f32 {
    v.floor()
}

/// A number as `%g` or another conversion prints it.
pub(crate) fn text(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

/// Sets every voxel within `half` voxels of one that is set, along each axis (inside the volume).
pub(crate) fn spread(bits: &mut [u8], [w, h, d]: [usize; 3], half: usize, threads: usize) {
    if half == 0 || w * h * d == 0 {
        return;
    }
    let join = |a: &mut [u8], b: &[u8]| {
        for (a, &b) in a.iter_mut().zip(b) {
            *a |= b;
        }
    };
    let slice = w * h;
    each(
        threads,
        bits.chunks_mut(slice).collect(),
        |s: &mut [u8]| {
            let mut t = vec![0u8; w];
            for r in s.chunks_mut(w) {
                if !r.contains(&1) {
                    continue;
                }
                t.copy_from_slice(r);
                for k in 1..=half.min(w - 1) {
                    join(&mut r[k..], &t[..w - k]);
                    join(&mut r[..w - k], &t[k..]);
                }
            }
            let old = s.to_vec();
            for k in 1..=half.min(h - 1) {
                join(&mut s[k * w..], &old[..(h - k) * w]);
                join(&mut s[..(h - k) * w], &old[k * w..]);
            }
        },
    );
    // from slice to slice, a few rows at a time
    const ROWS: usize = 8;
    let mut tiles: Vec<Vec<&mut [u8]>> = (0..h.div_ceil(ROWS))
        .map(|_| Vec::with_capacity(d))
        .collect();
    for s in bits.chunks_mut(slice) {
        for (t, r) in tiles.iter_mut().zip(s.chunks_mut(ROWS * w)) {
            t.push(r);
        }
    }
    each(threads, tiles, |mut rows| {
        let old: Vec<Vec<u8>> = rows.iter().map(|r| r.to_vec()).collect();
        for (z, r) in rows.iter_mut().enumerate() {
            let near = z.saturating_sub(half)..(z + half + 1).min(d);
            for other in &old[near] {
                join(r, other);
            }
        }
    });
}

impl Process {
    /// What the normalisation keeps for the run.
    pub fn norm_state(&mut self) -> &mut NormState {
        &mut self.norm
    }

    /// `MRI3dWriteControlPoints(name)` and `MRI3dWriteBias(name)`: the names the volumes are written under.
    pub fn mri_3d_write_names(&mut self, control: Option<&[u8]>, bias: Option<&[u8]>) {
        if let Some(n) = control {
            self.norm.control_name = Some(n.to_vec());
        }
        if let Some(n) = bias {
            self.norm.bias_name = Some(n.to_vec());
        }
    }

    // ---- a control volume, as bytes

    /// A control volume's bytes, voxel by voxel of the source's extent `n` (FS-587, FS-588), taken from it: [`Process::put_control`] puts them
    /// back.
    pub(crate) fn take_control(&mut self, c: &mut Mri, n: [usize; 3]) -> Result<Vec<u8>, Stop> {
        if c.kind == types::UCHAR && extents(c) == n && plain(c, 0) && c.nframes == 1 {
            return Ok(c.voxels.take().unwrap_or_default());
        }
        self.direct_needs_voxels(c, "the control volume")?;
        let bytes = self.control_bytes(c);
        let mut out = larmorx_core::pages::room(n[0] * n[1] * n[2]);
        for z in 0..n[2] as i64 {
            for y in 0..n[1] as i64 {
                for x in 0..n[0] as i64 {
                    out.push(self.control_at(c, [x, y, z], bytes)?);
                }
            }
        }
        Ok(out)
    }

    /// Whether a control volume of another type is read byte by byte (FS-587, noted).
    fn control_bytes(&mut self, c: &Mri) -> bool {
        let reproduce = self.mode().reproduce();
        if c.kind != types::UCHAR {
            let how = if reproduce {
                "its bytes, as FreeSurfer's"
            } else {
                "its values"
            };
            self.note(
                &FS_587,
                format!("a control volume that is not of bytes: {how}"),
            );
        }
        reproduce || c.kind == types::UCHAR
    }

    fn control_at(&mut self, c: &Mri, [x, y, z]: [i64; 3], bytes: bool) -> Result<u8, Stop> {
        let e = extents(c).map(|e| e as i64);
        if x < 0 || y < 0 || z < 0 || x >= e[0] || y >= e[1] || z >= e[2] {
            self.note(&FS_588, "a control volume smaller than the source: 0 outside it (FreeSurfer reads memory it does not own)");
            return Ok(0);
        }
        if bytes {
            let place = self.row_place(c, x, y, z, 0, 1);
            return Ok(self.direct_read8(c, place, 1, "the control volume")[0]);
        }
        let v = self.mri_get_vox_val(c, x as i32, y as i32, z as i32, 0, 0)?;
        Ok(self.to_int(f64::from(v)) as u8)
    }

    /// The bytes back into the control volume.
    pub(crate) fn put_control(
        &mut self,
        c: &mut Mri,
        n: [usize; 3],
        v: Vec<u8>,
    ) -> Result<(), Stop> {
        if c.voxels.is_none() {
            c.voxels = Some(v);
            return Ok(());
        }
        let bytes = self.control_bytes(c);
        for (i, &b) in v.iter().enumerate() {
            let at = [
                (i % n[0]) as i64,
                (i / n[0] % n[1]) as i64,
                (i / n[0] / n[1]) as i64,
            ];
            self.set_control(c, at, b, bytes)?;
        }
        Ok(())
    }

    fn set_control(
        &mut self,
        c: &mut Mri,
        [x, y, z]: [i64; 3],
        b: u8,
        bytes: bool,
    ) -> Result<(), Stop> {
        let e = extents(c).map(|e| e as i64);
        if x >= e[0] || y >= e[1] || z >= e[2] {
            return Ok(());
        }
        if bytes {
            let place = self.row_place(c, x, y, z, 0, 1);
            self.direct_write(c, place, &[b], "the control volume");
        } else {
            self.mri_set_vox_val(c, x as i32, y as i32, z as i32, 0, b.into(), 0)?;
        }
        Ok(())
    }

    /// Which voxels a volume marks (its values above 0), voxel by voxel of extent `n`.
    pub(crate) fn marks_above_0(
        &mut self,
        m: Option<&Mri>,
        n: [usize; 3],
    ) -> Result<Option<Vec<bool>>, Stop> {
        let Some(m) = m else {
            return Ok(None);
        };
        if extents(m) == n {
            let v = Values::of(self, m, 0)?;
            return Ok(Some(
                (0..n[0] * n[1] * n[2]).map(|i| v.get(i) > 0.0).collect(),
            ));
        }
        let mut out = Vec::new();
        for z in 0..n[2] as i32 {
            for y in 0..n[1] as i32 {
                for x in 0..n[0] as i32 {
                    out.push(self.mri_get_vox_val(m, x, y, z, 0, 0)? > 0.0);
                }
            }
        }
        Ok(Some(out))
    }

    /// A half-width in voxels (FS-589: an error for one no index table holds).
    pub(crate) fn half_width(&mut self, half: f64) -> Result<Option<usize>, Stop> {
        if half <= MARGIN {
            // (a negative half-width: the window holds nothing, every voxel passes)
            return Ok(Some(half.max(0.0) as usize));
        }
        self.note(
            &FS_589,
            "a window wider than FreeSurfer's index tables: refused",
        );
        self.error_exit(
            codes::BAD_PARM,
            b"the window of a control-point search is too wide",
        )?;
        Ok(None)
    }

    /// The truncated values outside `[low, hi]`, one byte a voxel.
    pub(crate) fn outside_limits(&mut self, src: &Mri, low: f32, hi: f32) -> Result<Vec<u8>, Stop> {
        let v = Values::of(self, src, 0)?;
        let out = |i: i32| u8::from(!(i as f32 >= low && i as f32 <= hi));
        if let Values::Bytes(b) = &v {
            let table: [u8; 256] = std::array::from_fn(|k| out(k as i32));
            return Ok(b.iter().map(|&b| table[usize::from(b)]).collect());
        }
        let n: usize = extents(src).iter().product();
        let mut odd = false;
        let mut all = larmorx_core::pages::room(n);
        for i in 0..n {
            let v = v.get(i);
            if v > -2147483648.0 && v < 2147483648.0 {
                all.push(out(v as i32));
            } else {
                odd = true;
                all.push(out(self.to_int(f64::from(v))));
            }
        }
        if odd {
            self.note(&FS_17, "an intensity NaN or beyond the int range among those a control-point search compares");
        }
        Ok(all)
    }

    // ---- §26's functions

    /// `MRIsplineNormalize(src, dst, &field, inputs, outputs, n)`: each row times the spline's value there; `field`, when asked for, takes the
    /// 25 columns of each row of the bias picture.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_spline_normalize(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        field: Option<&mut Vec<[u8; 25]>>,
        inputs: &[f32],
        outputs: &[f32],
        n: i32,
    ) -> Result<VolOut, Stop> {
        let noise = self.env.get("RAN").map_or(0.0, atof);
        let n = n.clamp(0, MOST_WINDOWS) as usize;
        let mut v = Vols::new(src, None, dst);
        self.clone_dst(&mut v)?;
        let short = v.a().kind == types::SHORT;
        if !short {
            self.put_out(format!("Starting OpenSpline(): npoints = {n}\n").as_bytes());
        }
        let (t, y) = (
            &inputs[..n.min(inputs.len())],
            &outputs[..n.min(outputs.len())],
        );
        let mut notices = larmorx_core::defects::Notices::default();
        let Ok(ypp) = open_spline(t, y, 0.0, 0.0, &mut notices) else {
            self.error_printf(
                codes::BAD_PARM,
                b"MRIsplineNormalize: no spline through these points",
            );
            return Ok(VolOut::Nothing);
        };
        let [w, h, d] = extents(v.a());
        let as_shorts = short && v.d().kind != types::SHORT && self.mode().reproduce();
        if short && v.d().kind != types::SHORT {
            let how = if as_shorts {
                "its memory as FreeSurfer's"
            } else {
                "its values"
            };
            self.note(
                &FS_587,
                format!("a 16-bit spline normalisation into a volume of another type: {how}"),
            );
        }
        let mut picture = field;
        if let Some(p) = &mut picture {
            p.resize(h, [0; 25]);
        }
        for row in 0..h {
            let frac = open_splint(t, y, &ypp, row as f32);
            if let Some(p) = &mut picture {
                p[row] = [self.nint(f64::from(sse::div32(WHITE_MATTER, frac))) as u8; 25];
            }
            for z in 0..d {
                for x in 0..w {
                    let (x, y, z) = (x as i32, row as i32, z as i32);
                    let old = self.mri_get_vox_val(v.a(), x, y, z, 0, 0)?;
                    let draw = self.random_number(0.0, noise)?;
                    let new = self
                        .nint(sse::add64(sse::widen(sse::mul32(old, frac)), draw))
                        .clamp(0, 255);
                    if as_shorts {
                        let place =
                            self.row_place(v.d(), 2 * i64::from(x), y.into(), z.into(), 0, 2);
                        self.direct_write(
                            v.d_mut(),
                            place,
                            &(new as i16).to_le_bytes(),
                            "MRIsplineNormalize",
                        );
                    } else {
                        self.mri_set_vox_val(v.d_mut(), x, y, z, 0, new as f32, 0)?;
                    }
                }
            }
        }
        Ok(v.out())
    }

    /// The Talairach origin of a volume with a transform, as `MRInormInit` finds it; `None` after its error.
    fn talairach_origin(&mut self, m: &Mri, t: &[f64; 16]) -> Result<Option<[i32; 3]>, Stop> {
        self.put_err(b"talairach transform\n");
        let mut l = Matrix::zeros(4, 4, MATRIX_REAL);
        for r in 0..3 {
            for c in 0..4 {
                l.set(r + 1, c + 1, t[(r * 4 + c) as usize] as f32);
            }
        }
        l.set(4, 4, 1.0);
        self.matrix_print(Some(true), Some(&l), 5);
        let mut dst = m.geom.clone();
        if self.env.is_set("NO_AVERAGE305") {
            self.put_err(b"INFO: tal dst c_(r,a,s) not modified\n");
        } else {
            self.put_err(b"INFO: Modifying talairach volume c_(r,a,s) based on average_305\n");
            dst.c = [-0.095, -16.51, 9.75];
        }
        let mut lta = self.lta_alloc(1, None)?;
        lta.kind = lta_type::LINEAR_RAS_TO_RAS;
        if let Some(x) = lta.xforms.first_mut() {
            (x.m_l, x.src, x.dst) = (Some(l), m.geom.clone(), dst);
        }
        let mut p = Matrix::zeros(4, 1, MATRIX_REAL);
        p.set(4, 1, 1.0);
        let to = self.mvoxel_from_talairach(m, Some(&lta))?;
        let q = match to {
            Some(to) => self
                .matrix_multiply(Some(&to), Some(&p), None)?
                .new_object(),
            None => None,
        };
        let Some(q) = q else {
            self.error_printf(
                codes::BAD_PARM,
                b"MRInormComputeWindows: could not find Talairach origin",
            );
            return Ok(None);
        };
        Ok(Some([1, 2, 3].map(|r| self.nint(sse::widen(q.at(r, 1))))))
    }

    /// `MRInormInit(mri, mni, above, below, wsize, wm, sigma)`: the windows around the Talairach origin; its value.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_norm_init(
        &mut self,
        m: &Mri,
        mni: &mut NormInfo,
        above: i32,
        below: i32,
        wsize: i32,
        wm: i32,
        sigma: f32,
    ) -> Result<i32, Stop> {
        let above = if above == 0 { 14 } else { above };
        let below = if below == 0 { 9 } else { below };
        let wsize = if wsize == 0 {
            self.nint(sse::widen(sse::div32(10.0, m.geom.ysize)))
        } else {
            wsize
        };
        let count = above.wrapping_add(below);
        if !(0..=MOST_WINDOWS).contains(&count) {
            self.note(
                &FS_591,
                "more than 80 windows: refused (FreeSurfer writes outside its arrays)",
            );
            self.error_exit(codes::BAD_PARM, b"MRInormInit: more than 80 windows")?;
            return Ok(codes::BAD_PARM);
        }
        mni.windows_above = above;
        mni.windows_below = below;
        mni.white_matter = if wm == 0 { WHITE_MATTER as i32 } else { wm };
        mni.sigma = if sigma.abs() < f32::EPSILON {
            2.0
        } else {
            sigma
        };
        let transform = m.transform.as_ref().map(|t| *t.effective());
        let [x0, y0, z0] = match transform {
            Some(t) => match self.talairach_origin(m, &t)? {
                Some(o) => o,
                None => return Ok(codes::BAD_PARM),
            },
            None => {
                self.put_out(
                    b"no Talairach xform detected - using skull bounding box to determine origin\n",
                );
                let mut b = Region::default();
                self.mri_find_approximate_skull_bounding_box(m, 50, &mut b)?;
                let y = sse::add32(b.y as f32, sse::div32(75.0, m.geom.ysize));
                [
                    b.x.wrapping_add(b.dx / 2),
                    self.to_int(sse::widen(y)),
                    b.z.wrapping_add(b.dz / 2),
                ]
            }
        };
        let step = self.nint(f64::from(wsize as f32 / 2.0));
        let first = y0.wrapping_sub(step.wrapping_mul(above));
        mni.regions = (0..count)
            .map(|i| Region {
                x: x0.wrapping_sub(WINDOW_WIDTH / 2),
                y: first.wrapping_add(step.wrapping_mul(i)),
                z: z0.wrapping_sub(WINDOW_WIDTH / 2 + 24),
                dx: WINDOW_WIDTH,
                dy: wsize,
                dz: WINDOW_WIDTH + 24,
            })
            .collect();
        Ok(codes::NONE)
    }

    /// `MRInormFindPeaks(mni, inputs, outputs)`: the peaks' positions and factors, and how many are kept.
    pub fn mri_norm_find_peaks(
        &mut self,
        mni: &mut NormInfo,
        inputs: &mut Vec<f32>,
        outputs: &mut Vec<f32>,
    ) -> Result<i32, Stop> {
        inputs.clear();
        outputs.clear();
        let mut smoothed: Option<Histogram> = None;
        for i in 0..mni.regions.len() {
            let Some(h) = mni.histograms.get_mut(i) else {
                break;
            };
            let out = match smoothed.as_mut() {
                Some(s) => Output::Given(s),
                None => Output::New,
            };
            if let Returned::New(s) = self.histo_smooth(h, out, mni.sigma)? {
                smoothed = Some(s);
            }
            let Some(s) = &smoothed else {
                continue;
            };
            let peak = self.histo_find_last_peak_in_region(
                s,
                PEAK_WINDOW,
                PEAK_PART,
                FIRST_BIN,
                h.nbins.wrapping_sub(FIRST_BIN),
            );
            if peak < 0 {
                continue;
            }
            let r = &mni.regions[i];
            // the window's middle, half a row included (observed: windows of 7 rows)
            inputs.push(sse::add32(r.y as f32, r.dy as f32 / 2.0));
            outputs.push(h.bins.get(peak as usize).copied().unwrap_or(0.0));
        }
        let n = inputs.len() as i32;
        // (FreeSurfer's arrays hold 80 entries, those after the peaks never written: FS-600)
        inputs.resize(MOST_WINDOWS as usize, 0.0);
        outputs.resize(MOST_WINDOWS as usize, 0.0);
        let n = self.mri_norm_check_peaks(mni, inputs, outputs, n)?;
        for o in outputs.iter_mut().take(n.max(0) as usize) {
            *o = sse::div32(mni.white_matter as f32, *o);
        }
        Ok(n)
    }

    /// `MRInormCheckPeaks(mni, inputs, outputs, n)`: the peaks whose values change slowly enough from the start's, moved to the front; their
    /// number.
    pub fn mri_norm_check_peaks(
        &mut self,
        mni: &NormInfo,
        inputs: &mut [f32],
        outputs: &mut [f32],
        n: i32,
    ) -> Result<i32, Stop> {
        let (above, below) = (mni.windows_above, mni.windows_below);
        if n < above.wrapping_add(below) / 3 {
            return Ok(0);
        }
        if above < 7 {
            self.note(&FS_591, "fewer than 7 windows above the origin: refused (FreeSurfer reads before its arrays)");
            self.error_exit(
                codes::BAD_PARM,
                b"MRInormCheckPeaks: fewer than 7 windows above the origin",
            )?;
            return Ok(0);
        }
        let most = if mni.max_gradient.abs() < f32::EPSILON {
            1.0
        } else {
            mni.max_gradient
        };
        let mut at = [above - 7, above - 4, above - 1];
        if at.iter().any(|&i| i >= n) {
            let reproduce = self.mode().reproduce();
            let how = if reproduce {
                "the entries there, as FreeSurfer's"
            } else {
                "the last peak"
            };
            self.note(
                &FS_590,
                format!("a starting peak past the peaks found: {how}"),
            );
            if reproduce {
                self.note(&FS_600, "peak entries FreeSurfer never wrote read as 0");
            } else {
                at = at.map(|i| i.min(n - 1));
            }
        }
        let value = |i: i32| outputs.get(i.max(0) as usize).copied().unwrap_or(0.0);
        let [u, i, d] = at.map(value);
        let between = |v: f32, a: f32, b: f32| {
            let (least, largest) = (if a < b { a } else { b }, if a >= b { a } else { b });
            v >= least && v <= largest
        };
        let start = if between(i, u, d) {
            at[1]
        } else if between(u, i, d) {
            at[0]
        } else {
            at[2]
        };
        let entry = |a: &[f32], i: i32| a.get(i.max(0) as usize).copied().unwrap_or(0.0);
        let mut kept = vec![true; n.max(0) as usize];
        let mut last = start;
        for s in start + 1..n {
            let run = sse::sub32(entry(inputs, s), entry(inputs, s - 1));
            let g = sse::div32(sse::sub32(entry(outputs, s), entry(outputs, last)), run).abs();
            if g > most || s - last > 2 {
                kept[s as usize] = false;
            } else {
                last = s;
            }
        }
        last = start;
        for s in (0..start).rev() {
            let run = sse::sub32(entry(inputs, s + 1), entry(inputs, s));
            let g = sse::div32(sse::sub32(entry(outputs, last), entry(outputs, s)), run).abs();
            if g > most || last - s > 2 {
                if let Some(k) = kept.get_mut(s as usize) {
                    *k = false;
                }
            } else {
                last = s;
            }
        }
        let mut to = 0;
        for (i, _) in kept.iter().enumerate().filter(|(_, k)| **k) {
            inputs[to] = inputs[i];
            outputs[to] = outputs[i];
            to += 1;
        }
        Ok(to as i32)
    }

    /// The control points of [`Process::mri_norm_window_points`] on bytes: `control` changed in place; how many are new. `None` after FS-589's
    /// error.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn window_points(
        &mut self,
        src: &Mri,
        limits: [f32; 2],
        half: f64,
        control: &mut [u8],
        left_out: Option<&[bool]>,
        threads: usize,
    ) -> Result<Option<i32>, Stop> {
        let Some(half) = self.half_width(half)? else {
            return Ok(None);
        };
        let n = extents(src);
        let mut bad = self.outside_limits(src, limits[0], limits[1])?;
        spread(&mut bad, n, half, threads);
        let (told, mut set) = (self.told_voxel(n), false);
        let mut count = 0;
        for (i, (c, &bad)) in control.iter_mut().zip(&bad).enumerate() {
            if *c > 0 || left_out.is_some_and(|l| l[i]) {
                continue;
            }
            *c = if bad == 0 { FOUND } else { 0 };
            count += i32::from(bad == 0);
            if bad == 0 && Some(i) == told {
                set = true;
            }
        }
        if set {
            // the number told is the window's last one, not the voxel's own (observed)
            let [x, y, z] = self.gvoxel;
            let last: [i32; 3] =
                std::array::from_fn(|k| (self.gvoxel[k] as usize + half).min(n[k] - 1) as i32);
            let v = self.mri_get_vox_val(src, last[0], last[1], last[2], 0, 0)?;
            let v = self.to_int(f64::from(v));
            self.put_out(
                format!("val {v} - setting ({x}, {y}, {z}) as a control point\n").as_bytes(),
            );
        }
        Ok(Some(count))
    }

    /// The diagnostic voxel's place in a volume, when it lies inside.
    pub(crate) fn told_voxel(&self, [w, h, d]: [usize; 3]) -> Option<usize> {
        let [x, y, z] = self.gvoxel.map(|c| usize::try_from(c).ok());
        let (x, y, z) = (x?, y?, z?);
        (x < w && y < h && z < d).then_some((z * h + y) * w + x)
    }

    /// The line about the diagnostic voxel after a gentle search.
    fn told_gently(&mut self, src: &Mri, control: &[u8], n: [usize; 3]) -> Result<(), Stop> {
        if let Some(&on) = self.told_voxel(n).and_then(|i| control.get(i)) {
            let [x, y, z] = self.gvoxel;
            let v = self.mri_get_vox_val(src, x, y, z, 0, 0)?;
            let not = if on > 0 { "" } else { "NOT " };
            self.put_out(
                format!(
                    "({x}, {y}, {z}) is {not}a control point (T1={})\n",
                    text("%2.0f", v.into())
                )
                .as_bytes(),
            );
        }
        Ok(())
    }

    /// `MRInormFindControlPointsInWindow(src, wm, above, below, ctrl, whalf_mm, debug, &n, scan_type, not_control)`: `ctrl` the caller's (none:
    /// a new one is returned) and the number of new control points.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_norm_window_points(
        &mut self,
        src: &Mri,
        wm: f32,
        above: f32,
        below: f32,
        ctrl: Option<&mut Mri>,
        half_mm: f32,
        debug: &[u8],
        left_out: Option<&Mri>,
        threads: usize,
    ) -> Result<(Option<Mri>, i32), Stop> {
        let half = self.nint(sse::widen(sse::div32(half_mm, src.geom.xsize)));
        let limits = [floorf(sse::sub32(wm, below)), floorf(sse::add32(wm, above))];
        let n = extents(src);
        let mut made = None;
        let c = match ctrl {
            Some(c) => c,
            None => made.insert(self.new_with_header(src, types::UCHAR, 1)?),
        };
        let marks = self.marks_above_0(left_out, n)?;
        let mut v = self.take_control(c, n)?;
        let count = self
            .window_points(src, limits, half.into(), &mut v, marks.as_deref(), threads)?
            .unwrap_or(0);
        self.put_control(c, n, v)?;
        if self.gdiag != 0 && !debug.is_empty() {
            let k = 2 * half + 1;
            let line = format!(" {count} {k}x{k}x{k} control points found\n");
            self.put_err(&[debug, line.as_bytes()].concat());
        }
        Ok((made, count))
    }

    /// The outlier removal: each control point with fewer than `least` others around it goes, in scan order.
    pub(crate) fn remove_outliers(v: &mut [u8], [w, h, d]: [usize; 3], least: i32) {
        let near = |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
        for i in 0..v.len() {
            if v[i] == 0 {
                continue;
            }
            let (x, y, z) = (i % w, i / w % h, i / w / h);
            let mut n = 0;
            for dz in 0..3 {
                for dy in 0..3 {
                    let row = (near(z, dz, d) * h + near(y, dy, h)) * w;
                    n += (0..3).filter(|&dx| v[row + near(x, dx, w)] > 0).count() as i32;
                }
            }
            if n < least + 1 {
                v[i] = 0;
            }
        }
    }

    /// `MRInormGentlyFindControlPoints(src, wm, above, below, ctrl, not_control)`: the control points as 0 and 1, into `ctrl` or a new volume.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_norm_gently_find_points(
        &mut self,
        src: &mut Mri,
        wm: f32,
        above: f32,
        below: f32,
        ctrl: Option<&mut Mri>,
        left_out: Option<&Mri>,
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        let wm = if wm == 0.0 { WHITE_MATTER } else { wm };
        let n = extents(src);
        let mut made = None;
        let c = match ctrl {
            Some(c) => c,
            None => made.insert(self.new_with_header(src, types::UCHAR, 1)?),
        };
        let marks = self.marks_above_0(left_out, n)?;
        let mut v = self.take_control(c, n)?;
        let (wide, narrow) = (
            [
                f64::from(wm) - 1.5 * f64::from(below),
                f64::from(wm) + 1.5 * f64::from(above),
            ],
            [
                f64::from(sse::sub32(wm, below)),
                f64::from(sse::add32(wm, above)),
            ],
        );
        let xsize = src.geom.xsize;
        let halves = [3.0f32, 2.0].map(|mm| f64::from(sse::div32(mm, xsize).ceil()));
        if c.kind != types::UCHAR && extents(c) == n && c.nframes == 1 && self.mode().reproduce() {
            drop(v);
            self.gently_into_bytes(src, c, [wide, narrow], halves, marks.as_deref(), threads)?;
            return Ok(made);
        }
        for (pass, (limits, half)) in [(wide, halves[0]), (narrow, halves[1])]
            .into_iter()
            .enumerate()
        {
            let Some(half) = self.half_width(half)? else {
                return Ok(made);
            };
            let limits = self.byte_limits(limits);
            let mut bad = self.outside_limits(src, limits[0], limits[1])?;
            spread(&mut bad, n, half, threads);
            for (i, (c, &bad)) in v.iter_mut().zip(&bad).enumerate() {
                let kept = if pass == 0 { *c == 1 } else { *c != 0 };
                let skipped = kept || marks.as_ref().is_some_and(|m| m[i]);
                if skipped || (pass == 1 && bad != 0) {
                    continue;
                }
                *c = if bad == 0 { FOUND } else { 0 };
            }
        }
        Process::remove_outliers(&mut v, n, 2);
        self.put_control(c, n, v)?;
        self.mri_norm_add_file_points(c, FILED, Some(src))?;

        let mut v = self.take_control(c, n)?;
        for b in &mut v {
            *b = u8::from(*b >= 1);
        }
        self.told_gently(src, &v, n)?;
        self.put_control(c, n, v)?;
        Ok(made)
    }

    /// The gentle search into a control volume whose voxels are wider than a byte, as FreeSurfer makes it (FS-587):
    /// a voxel's byte is the one its column number has in the row; the first search and the outliers' removal read and
    /// write that byte, the second search asks the volume's own number whether the voxel has a mark, and writes the byte.
    /// (Observed: the counts of control points in simple images with 16-bit, 32-bit and real control volumes.)
    fn gently_into_bytes(
        &mut self,
        src: &Mri,
        c: &mut Mri,
        limits: [[f64; 2]; 2],
        halves: [f64; 2],
        left_out: Option<&[bool]>,
        threads: usize,
    ) -> Result<(), Stop> {
        let [w, h, d] = extents(src);
        let row = w * c.bytes_per_vox as usize;
        let at = |x: usize, y: usize, z: usize| (z * h + y) * row + x;
        for (pass, (limits, half)) in limits.into_iter().zip(halves).enumerate() {
            let Some(half) = self.half_width(half)? else {
                return Ok(());
            };
            let limits = self.byte_limits(limits);
            let mut bad = self.outside_limits(src, limits[0], limits[1])?;
            spread(&mut bad, [w, h, d], half, threads);
            for (i, &bad) in bad.iter().enumerate() {
                let (x, y, z) = (i % w, i / w % h, i / w / h);
                if left_out.is_some_and(|m| m[i]) {
                    continue;
                }
                let kept = if pass == 0 {
                    c.voxels.as_ref().is_some_and(|v| v[at(x, y, z)] == 1)
                } else {
                    let v = self.mri_get_vox_val(c, x as i32, y as i32, z as i32, 0, 0)?;
                    self.to_int(f64::from(v)) != 0
                };
                if !kept && let Some(v) = &mut c.voxels {
                    v[at(x, y, z)] = if bad == 0 { FOUND } else { 0 };
                }
            }
        }
        let mut v = self.take_control(c, [w, h, d])?;
        Process::remove_outliers(&mut v, [w, h, d], 2);
        self.put_control(c, [w, h, d], v)?;
        self.mri_norm_add_file_points(c, FILED, Some(src))?;
        self.mri_binarize(c, Dst::Src, 1.0, 0.0, 1.0)?;
        let v = self.take_control(c, [w, h, d])?;
        self.told_gently(src, &v, [w, h, d])
    }

    /// The gentle search's limits: whole numbers kept in a byte (FS-592: wrapped by FreeSurfer).
    fn byte_limits(&mut self, limits: [f64; 2]) -> [f32; 2] {
        let whole = limits.map(|v| self.to_int(v));
        if whole.iter().all(|v| (0..=255).contains(v)) {
            return whole.map(|v| v as f32);
        }
        let reproduce = self.mode().reproduce();
        let how = if reproduce {
            "wrapped modulo 256, as FreeSurfer's"
        } else {
            "the numbers themselves"
        };
        self.note(
            &FS_592,
            format!("a gentle search's threshold outside 0 to 255: {how}"),
        );
        whole.map(|v| {
            if reproduce {
                f32::from(v as u8)
            } else {
                v as f32
            }
        })
    }

    /// `MRI3dUseFileControlPoints(mri, fname)`: the run's control points from a file; their number.
    pub fn mri_3d_use_file_points(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
        if name.eq_ignore_ascii_case(b"nofile") {
            self.norm.points.clear();
            return Ok(0);
        }
        let file = self.mri_read_control_points(name)?.unwrap_or_default();
        let (mut points, flag) = (file.points, file.use_real_ras);
        let reproduce = self.mode().reproduce();
        let mut threshold = 0f32;
        if let Some(v) = self.env.get("FS_THRESH_CTRL").map(<[u8]>::to_vec) {
            match sscanf_f32(&v) {
                Some(t) => threshold = t,
                None => {
                    self.note(&FS_593, "FS_THRESH_CTRL is not a number: an error (FreeSurfer's threshold is memory contents; `reproduce`: 0)");
                    if !reproduce {
                        self.error_exit(codes::BAD_PARM, b"FS_THRESH_CTRL is not a number")?;
                        return Ok(0);
                    }
                }
            }
            if threshold > 0.0 {
                self.put_out(
                    format!(
                        "thresholding control points at {}\n",
                        text("%2.1f", threshold.into())
                    )
                    .as_bytes(),
                );
            }
        }
        if flag == 0 {
            let mut unlikely = Vec::new();
            for (i, p) in points.iter().enumerate() {
                let (_, q) = self.surface_point(
                    &mut m.geom,
                    SurfacePoint::SurfaceToVoxel,
                    p[0],
                    p[1],
                    p[2],
                )?;
                let at = q.map(|c| self.nint(c));
                let v = self.mri_get_vox_val(m, at[0], at[1], at[2], 0, 0)?;
                if v <= threshold {
                    let t = q.map(|c| self.to_int(c));
                    let shown = self.mri_get_vox_val(m, t[0], t[1], t[2], 0, 0)?;
                    let [x, y, z] = q.map(|c| text("%2.1f", c));
                    self.put_out(
                        format!(
                            "unlikely control point {i} - ({x}, {y}, {z}) = {}\n",
                            text("%2.0f", shown.into())
                        )
                        .as_bytes(),
                    );
                    unlikely.push(i);
                }
            }
            if !unlikely.is_empty() && self.env.is_set("FS_THRESH_CTRL") {
                self.put_out(
                    format!(
                        "FS_THRESH_CTRL detected in env - deleting {} control points\n",
                        unlikely.len()
                    )
                    .as_bytes(),
                );
                let how = if reproduce {
                    "the point after each removed one stays, as FreeSurfer's"
                } else {
                    "every one removed"
                };
                let mut after = false;
                let mut kept = Vec::new();
                for (i, p) in points.iter().enumerate() {
                    let goes = unlikely.contains(&i);
                    if goes && after && reproduce {
                        self.note(
                            &FS_594,
                            format!("control points below the threshold: {how}"),
                        );
                        after = false;
                        kept.push(*p);
                    } else if goes {
                        if after {
                            self.note(
                                &FS_594,
                                format!("control points below the threshold: {how}"),
                            );
                        }
                        after = true;
                    } else {
                        after = false;
                        kept.push(*p);
                    }
                }
                points = kept;
                self.mri_write_control_points(&points, flag, b"control.edited.dat");
            }
        }
        let mut found = Vec::with_capacity(points.len());
        for p in &points {
            let q = match flag {
                0 => {
                    self.surface_point(&mut m.geom, SurfacePoint::SurfaceToVoxel, p[0], p[1], p[2])?
                        .1
                }
                1 => self.world_to_voxel(&mut m.geom, p[0], p[1], p[2])?,
                other => {
                    let msg =
                        format!("MRI3dUseFileControlPoints has bad useRealRAS flag {other}\n");
                    self.error_exit(codes::BAD_PARM, msg.as_bytes())?;
                    return Ok(0);
                }
            };
            found.push(q.map(|c| self.nint(c)));
        }
        self.norm.points = found;
        Ok(self.norm.points.len() as i32)
    }

    /// `MRI3dUseLabelControlPoints(mri, label)`: the run's control points from a label; 0.
    pub fn mri_3d_use_label_points(&mut self, m: &mut Mri, label: &Label) -> Result<i32, Stop> {
        let made;
        let l = if label.coords == coords::VOXEL {
            label
        } else {
            made = self.label_to_voxel(label, m, None)?;
            &made
        };
        let points: Vec<[f32; 3]> = l.points().iter().map(|p| [p.x, p.y, p.z]).collect();
        self.norm.points = points
            .into_iter()
            .map(|p| p.map(|c| self.nint(sse::widen(c))))
            .collect();
        let n = self.norm.points.len() as i32;
        self.put_out(format!("read in {n} label control points\n").as_bytes());
        Ok(codes::NONE)
    }

    /// `MRInormAddFileControlPoints(ctrl, value, mri)`: the run's control points into the control volume; how many were 0 there.
    pub fn mri_norm_add_file_points(
        &mut self,
        c: &mut Mri,
        value: i32,
        m: Option<&Mri>,
    ) -> Result<i32, Stop> {
        let e = [c.geom.width, c.geom.height, c.geom.depth];
        let (mut count, mut rejected) = (0, 0);
        for (i, p) in self.norm.points.clone().into_iter().enumerate() {
            let [x, y, z] = p;
            if (0..3).any(|k| p[k] < 0 || p[k] >= e[k]) {
                self.put_out(
                    format!("control point {i} @ ({x}, {y}, {z}) not in volume, skipping!!!!!\n")
                        .as_bytes(),
                );
                rejected += 1;
                continue;
            }
            if let Some(m) = m {
                let v = self.mri_get_vox_val(m, x, y, z, 0, 0)?;
                if v <= 0.0 {
                    let v = self.to_int(sse::widen(v));
                    self.put_out(
                        format!("control point {i} @ ({x}, {y}, {z}), MRI={v}, skipping!!!!!\n")
                            .as_bytes(),
                    );
                    rejected += 1;
                    continue;
                }
            }
            let bytes = self.control_bytes(c);
            let at = p.map(i64::from);
            count += i32::from(self.control_at(c, at, bytes)? == 0);
            self.set_control(c, at, value as u8, bytes)?;
        }
        if rejected > 0 {
            self.note(&FS_595, "the rejected control points' message prints their number (FreeSurfer's is one it was not given)");
            self.error_printf(
                codes::BAD_PARM,
                format!(
                    "!!!!! {rejected} control points rejected for being out of bounds !!!!!!\n"
                )
                .as_bytes(),
            );
            if !self.norm.size_reported {
                self.norm.size_reported = true;
                self.error_printf(
                    codes::BAD_PARM,
                    format!("volume size ({}, {}, {})\n", e[0], e[1], e[2]).as_bytes(),
                );
            }
        }
        Ok(count)
    }

    /// `MRIbuildBiasImage(src, ctrl, bias, sigma)`: the bias field of the control points, a new volume.
    pub fn mri_build_bias_image(
        &mut self,
        src: &mut Mri,
        ctrl: &mut Mri,
        sigma: f32,
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        self.put_out(b"building Voronoi diagram...\n");
        let mut bias = self.mri_clone_new(src)?;
        self.mri_voronoi_diagram(src, ctrl, Dst::Given(&mut bias), threads)?;
        self.put_out(
            format!(
                "performing soap bubble smoothing, sigma = {}...\n",
                text("%g", sigma.into())
            )
            .as_bytes(),
        );
        let k = self.mri_gaussian_1d(sigma, -1)?;
        self.mri_convolve_gaussian(&mut bias, Dst::Src, &k, threads)?;
        // the control points take the source's values back
        let n = extents(src);
        let marks = self.marks_above_0(Some(ctrl), n)?.unwrap_or_default();
        if src.kind == bias.kind && plain(src, 0) && plain(&bias, 0) {
            let size = src.bytes_per_vox as usize;
            let from = super::frame(src, 0);
            for ((o, v), _) in frame_mut(&mut bias, 0)
                .chunks_exact_mut(size)
                .zip(from.chunks_exact(size))
                .zip(&marks)
                .filter(|(_, m)| **m)
            {
                o.copy_from_slice(v);
            }
            return Ok(Some(bias));
        }
        for (i, _) in marks.iter().enumerate().filter(|(_, m)| **m) {
            let (x, y, z) = (
                (i % n[0]) as i32,
                (i / n[0] % n[1]) as i32,
                (i / n[0] / n[1]) as i32,
            );
            let v = self.mri_get_vox_val(src, x, y, z, 0, 0)?;
            self.mri_set_vox_val(&mut bias, x, y, z, 0, v, 0)?;
        }
        Ok(Some(bias))
    }

    /// `MRI3dGentleNormalize(src, bias, wm, norm, above, below, only_file, sigma, not_control)`: `norm` none, the source itself or the
    /// caller's volume.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_3d_gentle_normalize(
        &mut self,
        src: &mut Mri,
        bias: Option<&mut Mri>,
        wm: f32,
        norm: Dst,
        above: f32,
        below: f32,
        only_file: bool,
        sigma: f32,
        left_out: Option<&Mri>,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let wm = if wm == 0.0 { WHITE_MATTER } else { wm };
        let mut v = Vols::new(src, None, norm);
        self.clone_dst(&mut v)?;
        let mut made = None;
        let bias: &mut Mri = match bias {
            Some(b) => b,
            None => {
                let mut c = if only_file {
                    let mut c = self.new_with_header(v.a(), types::UCHAR, 1)?;
                    let n = self.mri_norm_add_file_points(&mut c, FILED, Some(v.a()))?;
                    let mut sum = 0f64;
                    let mut counted = 0;
                    let size = extents(v.a());
                    let b = c.voxels.clone().unwrap_or_default();
                    for (i, _) in b.iter().enumerate().filter(|(_, b)| **b > 0) {
                        let at = [i % size[0], i / size[0] % size[1], i / size[0] / size[1]]
                            .map(|c| c as i32);
                        sum +=
                            sse::widen(self.mri_get_vox_val(v.a(), at[0], at[1], at[2], 0, 0)?);
                        counted += 1;
                    }
                    let mean = if counted > 0 {
                        sum / f64::from(counted)
                    } else {
                        0.0
                    };
                    if counted == 0 || mean.abs() < f64::from(f32::EPSILON) {
                        if !v.d_is_a() {
                            let (a, d) = v.a_and_d();
                            self.mri_copy(a, Some(d))?;
                        }
                        let msg = format!(
                            "MRI3dGentleNormalize: mean = {}, nctrl = {n}, norm failed",
                            text("%2.1f", mean)
                        );
                        self.error_printf(codes::BAD_PARM, msg.as_bytes());
                        return Ok(v.out());
                    }
                    let scale = (f64::from(wm) / mean) as f32;
                    self.put_err(
                        format!(
                            "only using {n} control points from file, mean {}, scaling by {}...\n",
                            text("%2.1f", mean),
                            text("%2.2f", scale.into())
                        )
                        .as_bytes(),
                    );
                    self.mri_scalar_mul(v.vol_mut(0), Dst::Src, scale)?;
                    if self.env.is_set("WRITE_CONTROL_POINTS") {
                        self.mri_write(&mut c, b"c.mgz", -1)?;
                    }
                    c
                } else {
                    match self.mri_norm_gently_find_points(
                        v.vol_mut(0),
                        wm,
                        above,
                        below,
                        None,
                        left_out,
                        threads,
                    )? {
                        Some(c) => c,
                        None => return Ok(VolOut::Nothing),
                    }
                };
                self.write_control(&mut c, None)?;
                if let Some(b) = c.voxels.as_deref_mut() {
                    for b in b {
                        *b = u8::from(*b >= 1);
                    }
                }
                let Some(mut b) =
                    self.mri_build_bias_image(v.vol_mut(0), &mut c, sigma, threads)?
                else {
                    return Ok(VolOut::Nothing);
                };
                self.write_bias(&mut b)?;
                made.insert(b)
            }
        };
        let [w, h, d] = extents(v.a()).map(|e| e as i32);
        let bytes = v.d().kind == types::UCHAR;
        let whole = plain(v.d(), 0) && extents(v.d()) == extents(v.a());
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let s = self.mri_get_vox_val(v.a(), x, y, z, 0, 0)?;
                    let b = self.mri_get_vox_val(bias, x, y, z, 0, 0)?;
                    let (s, b) = (self.to_int(sse::widen(s)), self.to_int(sse::widen(b)));
                    let mut n = if b == 0 {
                        s as f32
                    } else {
                        sse::div32(sse::mul32(s as f32, wm), b as f32)
                    };
                    if bytes && n > 255.0 {
                        n = 255.0;
                    }
                    if !(whole && set_plain(v.d_mut(), ((z * h + y) * w + x) as usize, n)) {
                        self.mri_set_vox_val(v.d_mut(), x, y, z, 0, n, 0)?;
                    }
                }
            }
        }
        Ok(v.out())
    }

    /// The control volume written under its name, when one is set (with `like`'s header first).
    pub(crate) fn write_control(&mut self, c: &mut Mri, like: Option<&Mri>) -> Result<(), Stop> {
        let Some(name) = self.norm.control_name.clone() else {
            return Ok(());
        };
        self.put_err(&[b"writing control point volume to ", &name[..], b"...\n"].concat());
        if let Some(m) = like {
            self.copy_header_into(m, c)?;
        }
        self.mri_write(c, &name, -1)?;
        Ok(())
    }

    /// The bias field written under its name, when one is set.
    pub(crate) fn write_bias(&mut self, b: &mut Mri) -> Result<(), Stop> {
        let Some(name) = self.norm.bias_name.clone() else {
            return Ok(());
        };
        self.put_err(&[b"writing bias field volume to ", &name[..], b"...\n"].concat());
        self.mri_write(b, &name, -1)?;
        Ok(())
    }

    /// `csf_in_window(mri, x0, y0, z0, max_dist, csf)`: whether a voxel at or below `csf` lies within `max_dist` mm.
    pub fn csf_in_window(
        &mut self,
        m: &Mri,
        at: [i32; 3],
        most: f32,
        csf: f32,
    ) -> Result<bool, Stop> {
        let half = self.nint(sse::widen(sse::div32(most, m.geom.xsize)));
        let e = [m.geom.width, m.geom.height, m.geom.depth];
        for dx in -half..=half {
            let x = at[0].saturating_add(dx).clamp(0, e[0] - 1);
            for dy in -half..=half {
                let y = at[1].saturating_add(dy).clamp(0, e[1] - 1);
                for dz in -half..=half {
                    let z = at[2].saturating_add(dz).clamp(0, e[2] - 1);
                    let d = [x - at[0], y - at[1], z - at[2]].map(|v| v as f32);
                    if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > most {
                        continue;
                    }
                    let v = match m.inside_vox_val(x, y, z, 0) {
                        Some(v) => v,
                        None => self.mri_get_vox_val(m, x, y, z, 0, 0)?,
                    };
                    if v <= csf {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    /// `MRIapplyBiasCorrectionSameGeometry(in, bias, out, target)`: each voxel times the target over the bias there; `out` may be the input or
    /// the bias.
    pub fn mri_apply_bias_correction(
        &mut self,
        m: &mut Mri,
        bias: &mut Mri,
        out: Dst,
        target: f32,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(m, Some(bias), out);
        self.clone_dst(&mut v)?;
        let n = extents(v.a());
        let float = |m: &Mri| m.kind == types::FLOAT && extents(m) == n && plain(m, 0);
        let fast = float(v.b()) && float(v.d()) && !n.contains(&0);
        for i in 0..n[0] * n[1] * n[2] {
            let at = [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|c| c as i32);
            let b = match v.b().inside_vox_val(at[0], at[1], at[2], 0) {
                Some(b) => sse::widen(b),
                None => {
                    let mut b = 0.0;
                    self.mri_sample_volume(
                        v.b(),
                        at[0].into(),
                        at[1].into(),
                        at[2].into(),
                        &mut b,
                    )?;
                    b
                }
            };
            let old = match v.a().inside_vox_val(at[0], at[1], at[2], 0) {
                Some(a) => a,
                None => self.mri_get_vox_val(v.a(), at[0], at[1], at[2], 0, 0)?,
            };
            let new = sse::narrow(sse::mul64(
                sse::div64(f64::from(target), b),
                sse::widen(old),
            ));
            if fast {
                F32::all_mut(frame_mut(v.d_mut(), 0))[i] = new.to_le_bytes();
            } else {
                self.mri_set_vox_val(v.d_mut(), at[0], at[1], at[2], 0, new, 0)?;
            }
        }
        Ok(v.out())
    }
}
