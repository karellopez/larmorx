// SPDX-License-Identifier: Apache-2.0
//! The high-signal normalisation (`specs/freesurfer-filter.md` §30):
//! `MRInormFindHighSignalLowStdControlPoints` and `MRInormalizeHighSignalLowStd`.

use larmorx_core::defects::{FS_17, FS_601, FS_602, FS_603};

use super::normalize::{FILED, text};
use super::segments::Segment;
use super::{Values, extents, plain, set_plain};
use crate::maths::histo::DIAG_WRITE;
use crate::mri::{Mri, types};
use crate::process::{DIAG_VERBOSE, Process, Stop};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// The voxels of highest ratio the threshold lets through.
const WANTED: f32 = 20_000.0;

impl Process {
    /// The window of the local means and deviations: about 7 mm, odd.
    fn snr_window(&mut self, thick: f32) -> i32 {
        let half = sse::div64(sse::div64(7.0, sse::widen(thick)), 2.0);
        let reproduce = self.mode().reproduce();
        let whole = half > -2147483649.0 && half < 2147483648.0;
        if whole && half.abs() < 1_073_741_824.0 {
            return 2 * (half as i32) + 1;
        }
        if !whole {
            let how = if reproduce {
                "-2147483648, as FreeSurfer's"
            } else {
                "saturated"
            };
            self.note(
                &FS_17,
                format!("a slice thickness whose window is beyond the int range: {how}"),
            );
        } else {
            let how = if reproduce {
                "wraps, as FreeSurfer's"
            } else {
                "covers the volume"
            };
            self.note(
                &FS_603,
                format!("a slice thickness whose window doubles past the int range: it {how}"),
            );
        }
        if reproduce {
            let i = if whole { half as i32 } else { i32::MIN };
            return i.wrapping_mul(2).wrapping_add(1);
        }
        if half.is_nan() {
            1
        } else if half > 0.0 {
            i32::MAX
        } else {
            i32::MIN + 1
        }
    }

    /// `MRInormFindHighSignalLowStdControlPoints(src, ctrl)`: the control points as 0 and 1, into `ctrl` or a new volume.
    pub fn mri_norm_find_high_signal_points(
        &mut self,
        src: &mut Mri,
        ctrl: Option<&mut Mri>,
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        let mut made = None;
        let c = match ctrl {
            Some(c) => c,
            None => made.insert(self.new_with_header(src, types::UCHAR, 1)?),
        };
        let writes = self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE;
        let w = self.snr_window(src.thick);
        let VolOut::New(mut mean) = self.mri_mean(src, Dst::New, w, threads)? else {
            return Ok(made);
        };
        let VolOut::New(mut std) = self.mri_std(src, Dst::New, &mean, w, threads)? else {
            return Ok(made);
        };
        if writes {
            self.mri_write(&mut mean, b"m.mgz", -1)?;
            self.mri_write(&mut std, b"s.mgz", -1)?;
        }
        let VolOut::New(mut ratio) = self.mri_divide(&mut mean, &mut std, Dst::New)? else {
            return Ok(made);
        };
        drop(mean);
        {
            let s = Values::of(self, &std, 0)?;
            let n: usize = extents(&std).iter().product();
            let below: Vec<usize> = (0..n)
                .filter(|&i| s.get(i) > -1.0 && s.get(i) < 1.0)
                .collect();
            let v = super::F32::all_mut_of(&mut ratio);
            for i in below {
                v[i] = [0; 4];
            }
        }
        drop(std);
        let h = self.mri_histogram(&ratio, 0)?;
        let mut sum = 0f32;
        let mut b = h.nbins - 1;
        while b > 0 {
            sum += h.counts[b as usize];
            if sum > WANTED {
                break;
            }
            b -= 1;
        }
        let b = b.max(0);
        let bin = |i: i32| h.bins.get(i.max(0) as usize).copied().unwrap_or(0.0);
        self.put_out(
            format!(
                "using SNR threshold {} at bin {b}\n",
                text("%2.3f", bin(b).into())
            )
            .as_bytes(),
        );
        if writes {
            self.histo_plot(&h, b"h.plt");
            self.mri_write(&mut ratio, b"rb.mgz", -1)?;
        }
        let mut seg = self.mri_segment(&ratio, bin(b), sse::mul32(2.0, bin(h.nbins - 1)))?;
        let s1 = seg.max_segment();
        let mut s2 = -1;
        if s1 >= 0 {
            seg.ignore(s1);
            s2 = seg.max_segment();
        }
        if s1 < 0 || s2 < 0 {
            self.note(&FS_601, "fewer than two segments of high signal: the missing one's numbers are 0 (FreeSurfer reads memory before its table)");
        }
        // (each segment's voxels; a missing second one names every segment, whose voxels but the first's are none)
        for s in [s1, s2] {
            self.mri_segment_to_image(&mut ratio, Dst::Given(c), &seg, s)?;
        }
        let count = |s: i32| {
            seg.segments
                .get(s.max(0) as usize)
                .filter(|_| s >= 0)
                .map_or(0, |s| s.voxels.len())
        };
        let centroid = |s: i32| {
            seg.segments
                .get(s.max(0) as usize)
                .filter(|_| s >= 0)
                .map_or([0.0; 3], |s: &Segment| s.centroid)
        };
        let mut n1 = count(s1);
        if n1 > 1 << 24 && n1 as f32 as usize != n1 {
            let reproduce = self.mode().reproduce();
            let how = if reproduce {
                "rounded, as FreeSurfer's"
            } else {
                "exact"
            };
            self.note(
                &FS_602,
                format!(
                    "the largest segment's voxels above 16,777,216: the number printed is {how}"
                ),
            );
            if reproduce {
                n1 = n1 as f32 as usize;
            }
        }
        let c3 = |s: i32| centroid(s).map(|v| text("%2.0f", v.into())).join(", ");
        self.put_out(
            format!(
                "using segments {s1} and {s2} with {n1} and {} voxels, centroids ({}) and ({})\n",
                count(s2),
                c3(s1),
                c3(s2)
            )
            .as_bytes(),
        );
        let n = extents(src);
        let mut v = self.take_control(c, n)?;
        for b in &mut v {
            *b = u8::from(*b >= 1);
        }
        self.put_control(c, n, v)?;
        if writes {
            self.mri_write(c, b"csnr.mgz", -1)?;
        }
        let g = self.gvoxel;
        if g[0] >= 0 {
            let not = if self.mri_get_vox_val(c, g[0], g[1], g[2], 0, 0)? > 0.0 {
                ""
            } else {
                "NOT "
            };
            self.put_out(
                format!("({}, {}, {}) is {not}an control point\n", g[0], g[1], g[2]).as_bytes(),
            );
        }
        Ok(made)
    }

    /// `MRInormalizeHighSignalLowStd(src, norm, bias_sigma, wm_target)`: `norm` none, the source itself or the caller's.
    pub fn mri_normalize_high_signal(
        &mut self,
        src: &mut Mri,
        norm: Dst,
        bias_sigma: f32,
        target: f32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, norm);
        self.clone_dst(&mut v)?;
        let Some(mut c) = self.mri_norm_find_high_signal_points(v.vol_mut(0), None, threads)?
        else {
            return Ok(VolOut::Nothing);
        };
        self.mri_norm_add_file_points(&mut c, FILED, Some(v.a()))?;
        for b in c.voxels.as_deref_mut().unwrap_or(&mut []) {
            *b = u8::from(*b >= 1);
        }
        let Some(mut bias) =
            self.mri_build_bias_image(v.vol_mut(0), &mut c, bias_sigma, threads)?
        else {
            return Ok(VolOut::Nothing);
        };
        let [w, h, d] = extents(v.a()).map(|e| e as i32);
        let bytes = v.d().kind == types::UCHAR;
        let whole = plain(v.d(), 0) && extents(v.d()) == extents(v.a());
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let s = self.mri_get_vox_val(v.a(), x, y, z, 0, 0)?;
                    let b = self.mri_get_vox_val(&bias, x, y, z, 0, 0)?;
                    let mut n = if b == 0.0 {
                        s
                    } else {
                        sse::div32(sse::mul32(s, target), b)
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
        if self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE {
            self.mri_write(&mut bias, b"bsnr.mgz", -1)?;
            self.mri_write(v.d_mut(), b"nsnr.mgz", -1)?;
        }
        Ok(v.out())
    }
}
