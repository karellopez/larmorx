// SPDX-License-Identifier: Apache-2.0
//! `mri_normalize` (`specs/mri_normalize.md`): a T1-weighted volume whose white matter lies around
//! 110 everywhere.
//!
//! [`program`] reads the command line ([`options`], §1) and follows FreeSurfer's steps (§3.3);
//! [`points`] holds the steps on control points (§2), [`alone`] the options that are programs of
//! their own (§3.2).

mod alone;
mod options;
mod points;

use std::time::Instant;

use larmorx_core::defects::FS_1017;
use larmorx_fs_core::filter::normalize::NormInfo;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::input::Reader;
use crate::text::doubles;
use options::Options;

const PROGRAM: &str = "mri_normalize";
/// The white matter's intensity.
const TARGET: f32 = 110.0;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&command, PROGRAM.as_bytes());
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = argv.get(1..).unwrap_or_default();
    if versions > 0 && args.is_empty() {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = options::parse(p, args)?;
    let [input, output, ..] = names else {
        return Err(options::help(p));
    };
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut job = Job {
        with_label: o.label.is_some(),
        o,
        reader: Reader::default(),
        threads,
    };
    p.put_out(&[b"reading mri_src from ", &input[..], b"...\n"].concat());
    let what = [b"could not open source file ", &input[..]].concat();
    let mut src = job.needed(p, Some(input), codes::NO_FILE, &what)?;
    src.cmdlines.push(command);
    if let Some(label) = job.o.label.take() {
        p.mri_3d_use_label_points(&mut src, &label)?;
    }
    if job.o.renorm.is_some() {
        return job.renormalize(p, src, output);
    }
    job.normalize(p, src, output)
}

/// The program's settings and what its steps share.
struct Job {
    o: Options,
    reader: Reader,
    /// Control points come from a label.
    with_label: bool,
    threads: usize,
}

/// What a step gave; the end of the program where FreeSurfer goes on without a volume.
fn given<T>(p: &mut Process, step: &str, made: Option<T>) -> Result<T, Stop> {
    if made.is_none() {
        p.note(&FS_1017, "an error");
        let text = format!("{PROGRAM}: {step} gave no volume (FreeSurfer crashes here)\n");
        p.put_err(text.as_bytes());
    }
    made.ok_or(Stop::Exit(1))
}

/// A line that names a file.
fn named(p: &mut Process, before: &str, name: &[u8], after: &str) {
    p.put_out(&[before.as_bytes(), name, after.as_bytes()].concat());
}

/// `error_exit` with the program's name before the message.
fn failed(p: &mut Process, code: i32, what: &[u8]) -> Stop {
    let text = [PROGRAM.as_bytes(), b": ", what].concat();
    match p.error_exit(code, &text) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(code & 0xff),
    }
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// `MRIbinarize(m, m, 1, 0, high)`.
fn binarize(p: &mut Process, m: &mut Mri, high: f32) -> Result<(), Stop> {
    p.mri_binarize(m, Dst::Src, 1.0, 0.0, high).map(|_| ())
}

impl Job {
    /// `MRIread`, or the end of the program with `what`.
    fn needed(
        &mut self,
        p: &mut Process,
        name: Option<&[u8]>,
        code: i32,
        what: &[u8],
    ) -> Result<Mri, Stop> {
        let read = match name {
            Some(name) => self.reader.read_named(p, name)?,
            None => given(p, "a volume without a name", None)?,
        };
        read.ok_or_else(|| failed(p, code, what))
    }

    /// The bias field smoothed by the Gaussian of `-sigma`.
    fn smooth(&self, p: &mut Process, bias: &mut Mri) -> Result<(), Stop> {
        let kernel = p.mri_gaussian_1d(self.o.sigma, -1)?;
        p.mri_convolve_gaussian(bias, Dst::Src, &kernel, self.threads)?;
        Ok(())
    }

    /// A gentle three-dimensional pass (§26) in place.
    fn gently(
        &self,
        p: &mut Process,
        m: &mut Mri,
        [above, below]: [f32; 2],
        only_points: bool,
        left_out: Option<&Mri>,
    ) -> Result<(), Stop> {
        let (sigma, threads) = (self.o.sigma, self.threads);
        let to = Dst::Src;
        p.mri_3d_gentle_normalize(
            m,
            None,
            TARGET,
            to,
            above,
            below,
            only_points,
            sigma,
            left_out,
            threads,
        )?;
        Ok(())
    }

    /// §3.3.
    fn normalize(&mut self, p: &mut Process, mut src: Mri, output: &[u8]) -> Result<i32, Stop> {
        let mut conformed = p.mri_conformed(&src.geom);
        if self.o.conform && !conformed {
            p.put_out(b"unconformed source detected - conforming...\n");
            let made = p.mri_conform(&src)?;
            src = given(p, "conforming", made)?;
            conformed = p.mri_conformed(&src.geom);
        }
        if let Some(name) = self.o.mask.take() {
            let shown = name.as_deref().unwrap_or(b"(null)");
            let what = [b"could not open mask volume ", shown, b".\n"].concat();
            let mut mask = self.needed(p, name.as_deref(), codes::NO_FILE, &what)?;
            p.mri_mask(&mut src, &mut mask, Dst::Src, 0, 0.0)?;
        }
        let mut result = None;
        if self.o.read.is_some() {
            if !self.o.longitudinal {
                return self.with_bias(p, src, output);
            }
            result = Some(self.longitudinal(p, &mut src)?);
        }
        let left_out = match self.o.gradient {
            t if t > 0.0 => Some(self.steep(p, &mut src, t)?),
            _ => None,
        };
        let left_out = left_out.as_ref();
        if let Some(floats) = p.mri_change_type(&src, types::FLOAT, 0.0, 255.0, 1)? {
            src = floats;
        }
        if conformed {
            for v in floats_of(&mut src) {
                if f32::from_le_bytes(*v) < 0.0 {
                    *v = [0; 4];
                }
            }
        }
        let labels = match self.o.labels.clone() {
            Some(name) => Some(self.segmentation(p, &src, name.as_deref())?),
            None => None,
        };
        p.put_out(b"normalizing image...\n");
        let start = Instant::now();
        let with_file = self.o.points.is_some();
        if let Some(name) = self.o.points.clone() {
            let name = given(p, "the control points", name)?;
            p.mri_3d_use_file_points(&mut src, &name)?;
        }
        let with_points = with_file || self.with_label;
        let [control_name, bias_name] = self.o.written.clone();
        p.mri_3d_write_names(control_name.as_deref(), None);
        let (above, below) = (self.o.above, self.o.below);
        if !self.o.longitudinal {
            let how = "doing gentle normalization with control points/label\n";
            let mut made = copy(p, &src)?;
            if self.o.gentle_with_points && with_points {
                p.put_out(format!("D{}", &how[1..]).as_bytes());
                self.gently(p, &mut made, [above, below / 2.0], true, left_out)?;
            } else {
                p.put_out(format!("NOT {how}").as_bytes());
            }
            result = Some(made);
        }
        let mut result = match labels {
            Some(labels) => {
                p.put_out(b"processing with aseg\n");
                let mut result = given(p, "the normalisation", result)?;
                self.by_segmentation(p, &mut result, labels)?;
                result
            }
            None => self.first(p, &mut src, result, with_file)?,
        };
        let only_points = self.o.only_points;
        if !only_points {
            self.gently(p, &mut result, [above, below / 2.0], false, left_out)?;
        }
        let passes = self.o.passes;
        p.put_out(format!("\nIterating {passes} times\n").as_bytes());
        // (the volume before the passes: only the pruning looks at it)
        let mut before = match self.o.prune > 0 {
            true => Some(copy(p, &result)?),
            false => None,
        };
        for pass in 1..=passes {
            if only_points {
                break;
            }
            let line = format!(
                "---------------------------------\n3d normalization pass {pass} of {passes}\n"
            );
            p.put_out(line.as_bytes());
            if self.o.gentle {
                self.gently(p, &mut result, [above / 2.0, below / 2.0], false, left_out)?;
            } else {
                p.mri_3d_normalize(
                    before.as_mut(),
                    &mut result,
                    TARGET,
                    Dst::Src,
                    above,
                    below,
                    false,
                    self.o.prune > 0,
                    self.o.sigma,
                    left_out,
                    self.threads,
                )?;
            }
        }
        p.put_out(b"Done iterating ---------------------------------\n");
        if let Some(name) = bias_name {
            let mut bias = points::bias_of(p, &src, &result)?;
            named(p, "writing bias field to ", &name, "....\n");
            p.mri_write(&mut bias, &name, -1)?;
        }
        if result.kind != types::UCHAR {
            if conformed {
                for v in floats_of(&mut result) {
                    let x = f32::from_le_bytes(*v);
                    if x < 0.0 {
                        *v = [0; 4];
                    } else if x > 255.0 {
                        *v = 255f32.to_le_bytes();
                    }
                }
            }
            if let Some(bytes) = p.mri_change_type(&result, types::UCHAR, 0.0, 255.0, 1)? {
                result = bytes;
            }
        }
        named(p, "writing output to ", output, "\n");
        p.mri_write(&mut result, output, -1)?;
        let seconds = p.nint(start.elapsed().as_secs_f64());
        let (m, s) = (seconds / 60, seconds % 60);
        let line = format!("3D bias adjustment took {m} minutes and {s} seconds.\n");
        p.put_out(line.as_bytes());
        Ok(0)
    }

    /// Step 3: the voxels whose gradient is at least `t`, which cannot be control points.
    fn steep(&self, p: &mut Process, src: &mut Mri, t: f32) -> Result<Mri, Stop> {
        let smooth = p.mri_gaussian_smooth(src, 0.5, 1, Dst::New, self.threads)?;
        let mut smooth = given(p, "the smoothing", own(smooth))?;
        let mut size = crate::voxels::like(p, &smooth, types::FLOAT, 1)?;
        p.mri_sobel(&mut smooth, None, Some(&mut size), self.threads)?;
        p.mri_write(&mut size, b"m.mgz", -1)?;
        let marked = p.mri_binarize(&mut size, Dst::New, t, 0.0, 1.0)?;
        let marked = given(p, "the gradient's threshold", own(marked))?;
        let marked = p.mri_change_type(&marked, types::UCHAR, 0.0, 1.0, 1)?;
        let mut marked = given(p, "the gradient's threshold", marked)?;
        p.mri_write(&mut marked, b"nc.mgz", -1)?;
        Ok(marked)
    }

    /// Step 5: the segmentation on the input's grid.
    fn segmentation(
        &mut self,
        p: &mut Process,
        src: &Mri,
        name: Option<&[u8]>,
    ) -> Result<Mri, Stop> {
        let shown = name.unwrap_or(b"(null)");
        named(p, "Reading aseg ", shown, "\n");
        let what = [b"could not read aseg from file ", shown].concat();
        let labels = self.needed(p, name, codes::NO_FILE, &what)?;
        if self.o.conform && !p.mri_conformed(&labels.geom) {
            let what = [b"aseg volume ", shown, b" must be conformed"].concat();
            return Err(failed(p, codes::UNSUPPORTED, &what));
        }
        let (w, of) = (labels.geom.width, src.geom.width);
        p.put_out(format!("aseg read with width {w} (src width {of})\n").as_bytes());
        if extents(&labels) == extents(src) && labels.kind == src.kind {
            return Ok(labels);
        }
        p.put_out(b"************** resampling aseg to account for mismatch with source image ***************\n");
        let made = p.mri_resample(&labels, src, sample_type::NEAREST)?;
        given(p, "resampling the segmentation", made)
    }

    /// Step 8: the bias field of the segmentation's white matter, applied.
    fn by_segmentation(
        &self,
        p: &mut Process,
        result: &mut Mri,
        mut labels: Mri,
    ) -> Result<(), Stop> {
        let mut control = p.mri_clone_new(&labels)?;
        for label in [2, 41] {
            p.mri_copy_label(&mut labels, Dst::Given(&mut control), label)?;
        }
        drop(labels);
        p.put_out(b"removing outliers in the aseg WM...\n");
        let below = crate::input::to_int(p, self.o.below.into());
        points::outliers_but_middle(p, &mut control, result, below, self.threads)?;
        binarize(p, &mut control, 1.0)?;
        if let Some(bytes) = p.mri_change_type(&control, types::UCHAR, 0.0, 1.0, 1)? {
            control = bytes;
        }
        p.mri_norm_add_file_points(&mut control, 1, None)?;
        p.put_out(b"Building bias image\n");
        let bias = p.mri_build_bias_image(result, &mut control, 0.0, self.threads)?;
        let mut bias = given(p, "the bias field", bias)?;
        if self.o.sigma > 0.0 {
            let line = "Smoothing with sigma %g\n";
            p.put_out(&doubles(line, &[self.o.sigma.into()]));
            self.smooth(p, &mut bias)?;
        }
        if let Some(name) = self.o.control_out.clone() {
            let name = name.unwrap_or_else(|| b"(null)".to_vec());
            named(p, "Writing output control points volume to ", &name, "\n");
            p.mri_write(&mut control, &name, -1)?;
        }
        p.put_out(b"Applying bias correction\n");
        p.mri_apply_bias_correction(result, &mut bias, Dst::Src, TARGET)?;
        Ok(())
    }

    /// Step 9: the first normalisation without a segmentation, from the result so far.
    fn first(
        &self,
        p: &mut Process,
        src: &mut Mri,
        so_far: Option<Mri>,
        with_file: bool,
    ) -> Result<Mri, Stop> {
        let mut no_1d = self.o.no_1d;
        p.put_out(format!("processing without aseg, no1d={}\n", i32::from(no_1d)).as_bytes());
        let mut result = so_far;
        if !no_1d {
            p.put_out(b"MRInormInit(): \n");
            let mut windows = NormInfo::default();
            p.mri_norm_init(src, &mut windows, 0, 0, 0, 0, 0.0)?;
            windows.max_gradient = self.o.steepest;
            p.put_out(b"MRInormalize(): \n");
            let to = match &mut result {
                Some(m) => Dst::Given(m),
                None => Dst::New,
            };
            match p.mri_normalize_1d(src, to, Some(&mut windows))? {
                VolOut::Nothing => {
                    p.put_out(b"1d normalization failed - trying no1d...\n");
                    no_1d = true;
                    result = None;
                }
                VolOut::New(m) => result = Some(m),
                _ => {}
            }
        }
        if no_1d {
            if self.o.snr {
                p.put_out(b"computing initial normalization using SNR...\n");
                let to = match &mut result {
                    Some(m) => Dst::Given(m),
                    None => Dst::New,
                };
                let made =
                    p.mri_normalize_high_signal(src, to, self.o.sigma, TARGET, self.threads)?;
                if let VolOut::New(m) = made {
                    result = Some(m);
                }
            } else if self.o.only_points || (self.o.gentle && with_file) {
                if result.is_none() {
                    result = Some(copy(p, src)?);
                }
            } else if !self.o.longitudinal {
                result = Some(copy(p, src)?);
            }
        }
        result.ok_or_else(|| failed(p, codes::BAD_PARM, b"could not allocate volume"))
    }
}

/// The volume a function made.
fn own(made: VolOut) -> Option<Mri> {
    match made {
        VolOut::New(m) => Some(m),
        _ => None,
    }
}

/// `MRIcopy(m, NULL)`.
fn copy(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    let made = p.mri_copy(m, None)?.new_object();
    given(p, "a copy", made)
}

/// The voxels of a volume of floats (none of another type's).
fn floats_of(m: &mut Mri) -> &mut [[u8; 4]] {
    let kind = m.kind;
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    match kind {
        types::FLOAT => voxels.as_chunks_mut::<4>().0,
        _ => &mut [],
    }
}
