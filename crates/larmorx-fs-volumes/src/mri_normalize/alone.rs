// SPDX-License-Identifier: Apache-2.0
//! The options of `mri_normalize` that are programs of their own (`specs/mri_normalize.md` §3.2),
//! and the longitudinal stream's start (§3.3, step 2).

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div32, narrow, widen};
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::{Job, TARGET, binarize, given, named, own, points};
use crate::text::doubles;

impl Job {
    /// `-renorm`: the bias field of the voxels that are 110 in another volume.
    pub(super) fn renormalize(
        &mut self,
        p: &mut Process,
        mut src: Mri,
        output: &[u8],
    ) -> Result<i32, Stop> {
        let name = self.o.renorm.take().flatten();
        let shown = name.clone().unwrap_or_else(|| b"(null)".to_vec());
        let what = [b"could not read renormalization file ", &shown[..], b"\n"].concat();
        let mut other = self.needed(p, name.as_deref(), codes::NO_FILE, &what)?;
        if p.mri_match_dimensions(&src, &other) == 0 {
            p.put_out(b"resampling renormalization volume\n");
            let made = p.mri_resample(&other, &src, sample_type::TRILINEAR)?;
            other = given(p, "resampling the renormalisation volume", made)?;
            p.mri_write(&mut other, b"r.mgz", -1)?;
        }
        let mut control = crate::voxels::like(p, &src, types::UCHAR, 1)?;
        p.mri_copy_label(&mut other, Dst::Given(&mut control), TARGET as i32)?;
        binarize(p, &mut control, 1.0)?;
        drop(other);
        p.mri_write(&mut control, b"c.mgz", -1)?;
        for _ in 0..self.o.erosions {
            p.mri_erode(&mut control, Dst::Src)?;
        }
        p.mri_write(&mut control, b"e.mgz", -1)?;
        if let Some(name) = self.o.points.clone() {
            let name = given(p, "the control points", name)?;
            p.mri_3d_use_file_points(&mut src, &name)?;
        }
        p.mri_norm_add_file_points(&mut control, 1, None)?;
        let bias = p.mri_build_bias_image(&mut src, &mut control, 0.0, self.threads)?;
        let mut bias = given(p, "the bias field", bias)?;
        p.mri_write(&mut bias, b"b.mgz", -1)?;
        if self.o.sigma > 0.0 {
            let line = "smoothing bias field with sigma=%2.3f\n";
            p.put_out(&doubles(line, &[self.o.sigma.into()]));
            self.smooth(p, &mut bias)?;
            p.mri_write(&mut bias, b"bs.mgz", -1)?;
        }
        p.mri_divide(&mut src, &mut bias, Dst::Src)?;
        p.mri_scalar_mul(&mut src, Dst::Src, TARGET)?;
        named(p, "writing normalized volume to ", output, "\n");
        p.mri_write(&mut src, output, -1)?;
        Ok(0)
    }

    /// The two volumes of `-r` and `-l`: the control points' and the bias field.
    fn read_pair(&mut self, p: &mut Process) -> Result<(Mri, Mri), Stop> {
        let [control, bias] = self.o.read.clone().unwrap_or_default();
        let mut read = |p: &mut Process, what: &str, name: Option<Vec<u8>>| {
            let shown = name.clone().unwrap_or_default();
            let text = format!("could not read {what} volume ");
            let text = [text.as_bytes(), &shown].concat();
            self.needed(p, name.as_deref(), codes::BAD_PARM, &text)
        };
        let bias = read(p, "bias", bias)?;
        let control = read(p, "control", control)?;
        Ok((control, bias))
    }

    /// The scale that brings the mean of `m` in the control points to 110, told.
    fn scale(p: &mut Process, m: &Mri, control: &Mri, label: i32) -> Result<f32, Stop> {
        let mean = narrow(p.mri_mean_in_label(m, control, label)?);
        let scale = div32(TARGET, mean);
        let line = "mean in wm is %2.0f, scaling by %2.2f\n";
        p.put_out(&doubles(line, &[widen(mean), widen(scale)]));
        Ok(scale)
    }

    /// `-r`: a bias field and control points of an earlier run, applied.
    pub(super) fn with_bias(
        &mut self,
        p: &mut Process,
        mut src: Mri,
        output: &[u8],
    ) -> Result<i32, Stop> {
        let (mut control, mut bias) = self.read_pair(p)?;
        binarize(p, &mut control, 128.0)?;
        let product = p.mri_multiply(&mut bias, &mut src, Dst::New)?;
        let mut product = given(p, "the product", own(product))?;
        let scale = Job::scale(p, &product, &control, 128)?;
        p.mri_scalar_mul(&mut product, Dst::Src, scale)?;
        p.mri_write(&mut product, output, -1)?;
        Ok(0)
    }

    /// `-l`: the result so far of a longitudinal stream: the input scaled, and the bias field of
    /// the control points applied to it.
    pub(super) fn longitudinal(&mut self, p: &mut Process, src: &mut Mri) -> Result<Mri, Stop> {
        let (mut control, _) = self.read_pair(p)?;
        binarize(p, &mut control, 1.0)?;
        if let Some(bytes) = p.mri_change_type(&control, types::UCHAR, 0.0, 1.0, 1)? {
            control = bytes;
        }
        let scale = Job::scale(p, src, &control, 1)?;
        let scaled = p.mri_scalar_mul(src, Dst::New, scale)?;
        let mut result = given(p, "the scaling", own(scaled))?;
        let below = crate::input::to_int(p, widen(self.o.below) / 2.0);
        points::outliers_of_all(p, &mut control, &result, below, self.threads)?;
        let bias = p.mri_build_bias_image(&mut result, &mut control, self.o.sigma, self.threads)?;
        let mut bias = given(p, "the bias field", bias)?;
        let kept = p.mri_soap_bubble(&mut bias, &mut control, Dst::Src, 50, 1.0, self.threads)?;
        debug_assert!(!matches!(kept, VolOut::New(_)));
        p.mri_apply_bias_correction(&mut result, &mut bias, Dst::Src, TARGET)?;
        Ok(result)
    }
}
