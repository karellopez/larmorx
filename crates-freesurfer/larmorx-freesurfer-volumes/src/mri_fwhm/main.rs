// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fwhm`'s `main` (`mri_fwhm.cpp` 330-745), `EvalFWHM` ([`eval_fwhm`]),
//! `MRImaskedGaussianSmoothTo` and `getybest` ([`smooth_to`], [`best`]), `MRIbinarize2`
//! ([`binarize2`]) and `fMRIspatialFWHMMean` ([`fwhm_mean`]): 1050-1480.
//!
//! The input read (or, with `--synth`, replaced by noise on its grid), made `float`; squared
//! (`--sqr`); the mask (`--mask`, or the mean image above a part of the global mean: `--auto-mask`),
//! inverted, eroded, written; the frames smoothed (`--fwhmf`). `--smooth-only`: smoothed or filtered,
//! written, status 0. `--sum2`: the sum of squares, status 0. Else the trend taken out (`--X`, `--detrend`:
//! the mean at least), the volume smoothed BY (`--fwhm`, `--fwhmc/r/s`, the motion blurs) or TO
//! (`--to-fwhm`: a golden-section search on the measured width) a width, a copy of the input smoothed the
//! same way written (`--o`); then the smoothness: the correlation of each voxel's time course with
//! its neighbours' on each axis, their means, and the widths they stand for.
//!
//! Defects: FS-2074 to FS-2079, FS-2230 (`--soap`: [`super::options`]), FS-2231 (`--median`'s window), FS-2232
//! (`--ar2` of one frame).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_2074, FS_2075, FS_2077, FS_2078, FS_2079, FS_2232};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::pdf::pdf_tod_seed;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sqrt64};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_filter::blur::{
    Along, MotionBlur, masked_gaussian_smooth_mix, median, motion_blur, temporal_gaussian_smooth,
};
use larmorx_freesurfer_filter::conv::{Smni, mri_gaussian_smooth_ni};
use larmorx_freesurfer_filter::fmri::mri_frame_mean;
use larmorx_freesurfer_filter::spatial_ar::{
    Floats, ar_to_fwhm, ar1_to_fwhm, detrend, global_stats, in_mask, spatial_ar_mean,
    spatial_ar_reduce, spatial_ar1, spatial_ar2_mean, spatial_arn, spatial_inorm,
};
use larmorx_freesurfer_io::mriio::{mri_read_type, mri_read_volume, mri_write};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_clone_by_space};
use larmorx_freesurfer_volume::combine::mri_dim_mismatch;
use larmorx_freesurfer_volume::frames::mri_randn;
use larmorx_freesurfer_volume::mriset::{mri_erode, mri_n_mask};
use larmorx_freesurfer_volume::resize::mri_seq_change_type;
use larmorx_freesurfer_volume::synth::mri_sum2_all;
use larmorx_freesurfer_volume::voxops::mri_square;

use super::options::{
    BLURS, Found, Options, RunInfo, check, dump, parse, usage_exit, width_of_std,
};
use crate::cmdline::command_line;
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_fwhm";
/// `getcwd(cwd, 2000)`'s buffer: a longer name leaves it empty (as the zeroed global was).
const CWD_ROOM: usize = 2000;

/// `mri_fwhm`'s entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `%lf`.
fn lf(x: f64) -> String {
    fmt_f(x, 0, 6)
}

/// `%g`.
fn g6(x: f64) -> String {
    cfmt::g(x, 6)
}

fn say(r: &mut Run, s: &str) {
    let _ = writeln!(r.out, "{s}");
}

/// FS-2078: a volume that was not written (`status`, `MRIwrite`'s): the end's status, 1 by default and 0
/// with `reproduce`; 0 when it was.
pub fn written(g: &mut Globals, status: i32, name: &str) -> i32 {
    if status == 0 {
        return 0;
    }
    g.notices.add(
        &FS_2078,
        format!(
            "mri_fwhm: '{name}' was not written: status {}",
            if g.notices.reproduce() {
                "0, as FreeSurfer"
            } else {
                "1 (FreeSurfer: 0)"
            }
        ),
    );
    i32::from(!g.notices.reproduce())
}

/// `MRIwrite(m, name)`; the status the program then ends with ([`written`]) joined to `failed`.
fn write(
    g: &mut Globals,
    r: &mut Run,
    m: &mut Mri,
    name: &str,
    failed: &mut i32,
) -> Result<(), Fatal> {
    let st = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    *failed |= written(g, st, name);
    Ok(())
}

/// A text file the program writes at once (`fopen`, `fprintf`, `fclose`); `false`: it does not open.
fn text_file(r: &Run, name: &str, text: &str) -> bool {
    std::fs::write(resolve(r.dir, name), text).is_ok()
}

/// `ERROR: opening <name>`, status 1, for a file that does not open.
fn opened(r: &mut Run, name: &str, text: &str) -> Result<(), Fatal> {
    if text_file(r, name, text) {
        return Ok(());
    }
    say(r, &format!("ERROR: opening {name}"));
    Err(Fatal::Exit(1))
}

/// The file of `--fwhmdat` or `--fwhmvolmn`: three widths as `%8.4lf`; FS-2078 when it does not open.
fn widths_file(g: &mut Globals, r: &mut Run, name: &str, w: [f64; 3]) -> Result<(), Fatal> {
    let t = w.map(|x| fmt_f(x, 8, 4)).join(" ") + "\n";
    if text_file(r, name, &t) {
        return Ok(());
    }
    g.notices.add(
        &FS_2078,
        format!("mri_fwhm: '{name}' does not open: FreeSurfer writes into no file and crashes"),
    );
    if g.notices.reproduce() {
        return Err(r.crash());
    }
    say(r, &format!("ERROR: opening {name}"));
    Err(Fatal::Exit(1))
}

/// `MRIbinarize2(src, dst, threshold, 0, 1)`: each voxel of every frame 1 above the threshold (in
/// `double`), else 0, in place.
fn binarize2(g: &mut Globals, r: &mut Run, m: &mut Mri, threshold: f64) -> Result<(), Fatal> {
    for f in 0..m.nframes {
        for z in 0..m.vg.depth {
            for y in 0..m.vg.height {
                for x in 0..m.vg.width {
                    let v = f64::from(mri_get_vox_val(g, r.err, m, x, y, z, f, 0)?);
                    let v = f32::from(u8::from(v > threshold));
                    mri_set_vox_val(g, r.err, m, x, y, z, f, v, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// The mask: the volume, and whether each voxel is in it.
struct Mask {
    vol: Mri,
    inside: Vec<bool>,
}

/// What a smoothing needs beside its volume.
struct Smoother<'a> {
    mask: Option<&'a Mask>,
    mix: &'a Smni,
}

impl Smoother<'_> {
    /// `MRImaskedGaussianSmooth(vol, mask, std, vol)`.
    fn smooth(&self, g: &mut Globals, r: &mut Run, vol: &mut Mri, std: f64) -> Result<(), Fatal> {
        let mask = self.mask.map(|m| (&m.vol, m.inside.as_slice()));
        masked_gaussian_smooth_mix(g, r.out, r.err, vol, mask, std, self.mix)
    }
}

/// The widths of the mean correlations `ar` on `vol`'s axes, and their root mean square.
fn widths(libm: &Libm, vol: &Mri, ar: [f64; 3]) -> ([f64; 3], f64) {
    let s = [vol.vg.xsize, vol.vg.ysize, vol.vg.zsize];
    let w: [f64; 3] = std::array::from_fn(|k| ar1_to_fwhm(libm, ar[k], f64::from(s[k])));
    let sum = add64(
        add64(mul64(w[0], w[0]), mul64(w[1], w[1])),
        mul64(w[2], w[2]),
    );
    (w, sqrt64(div64(sum, 3.0)))
}

/// `EvalFWHM(vol, mask)`: the measured width. `ar1` is kept from call to call, as FreeSurfer's: a
/// voxel without power keeps what the call before gave it.
fn eval_fwhm(
    g: &mut Globals,
    r: &mut Run,
    vol: &Mri,
    mask: Option<&Mask>,
    ar1: &mut Option<Mri>,
) -> Result<f64, Fatal> {
    let ar = spatial_ar1(g, r.out, r.err, vol, mask.map(|m| &m.vol), ar1.take())?;
    let mean = spatial_ar_mean(&ar, mask.map(|m| m.inside.as_slice()));
    *ar1 = Some(ar);
    Ok(widths(&g.libm_quiet(), vol, mean).1)
}

/// `getybest`: of the three points, the one whose width is nearest to `targ` (the later of equal
/// ones).
fn best(p: [(f64, f64); 3], targ: f64) -> (f64, f64) {
    let e = p.map(|(_, y)| (y - targ).abs());
    if e[0] < e[1] && e[0] < e[2] {
        p[0]
    } else if e[1] < e[2] {
        p[1]
    } else {
        p[2]
    }
}

/// `(int) x` as the processor converts it.
fn int(x: f64) -> i32 {
    if x > -2147483649.0 && x < 2147483648.0 {
        x as i32
    } else {
        i32::MIN
    }
}

/// `MRImaskedGaussianSmoothTo(vol, mask, to, tol, nmax, ..., vol)`: `vol` smoothed by the width that
/// makes its measured width `to` within `tol`: the first guess `sqrt(to^2 - own^2)`, twice it, then a
/// golden-section search between them. `None` after its message: the volume is smoother already,
/// twice the guess is not enough, or more than `nmax` rounds.
fn smooth_to(
    g: &mut Globals,
    r: &mut Run,
    s: &Smoother,
    vol: &mut Mri,
    to: f64,
    tol: f64,
    nmax: i32,
) -> Result<Option<Found>, Fatal> {
    let libm = g.libm_quiet();
    let golden = (3.0 - 5.0f64.sqrt()) / 2.0;
    let rest = 1.0 - golden;
    let mut ar1 = None;
    let own = eval_fwhm(g, r, vol, s.mask, &mut ar1)?;
    if own > to {
        say(
            r,
            &format!(
                "ERROR: MRImaskedGaussianSmoothTo(): the inherent smoothness\nof the data set is about fwhm={}mm, which is more than the\namount that you want to smooth it to ({}mm). It is impossible\nto 'unsmooth' the data.",
                g6(own),
                g6(to)
            ),
        );
        return Ok(None);
    }
    say(r, &format!("Unsmoothed actual fwhm is {}", g6(own)));
    if (own - to).abs() < tol {
        return Ok(Some(Found {
            byfwhm: 0.0,
            tofwhmact: own,
            niters: 0,
        }));
    }
    let mut sm = mri_copy(g, r.out, r.err, vol, None)?.unwrap_new();
    // one trial: the volume smoothed by `by` into `sm`, its width
    let mut trial = |g: &mut Globals, r: &mut Run, sm: &mut Mri, lead: &str, by: f64| {
        let _ = write!(r.out, "{lead}Trying smoothing by fwhm {}  ", g6(by));
        let _ = r.out.flush();
        mri_copy(g, r.out, r.err, vol, Some(&mut *sm))?;
        s.smooth(g, r, sm, by / width_of_std())?;
        let y = eval_fwhm(g, r, sm, s.mask, &mut ar1)?;
        say(r, &format!("results in actual fwhm of {}", g6(y)));
        Ok::<f64, Fatal>(y)
    };
    let mut niters = 1;
    let mut a = (0.0, own);
    let xb = sqrt64(to * to - own * own);
    let mut b = (xb, trial(g, r, &mut sm, "", xb)?);
    let mut found = None;
    let near = |y: f64| (y - to).abs() < tol;
    let mut c = (0.0, 0.0);
    if near(b.1) {
        found = Some(b);
    } else {
        niters += 1;
        let xc = b.0 + (b.0 - a.0);
        c = (xc, trial(g, r, &mut sm, "", xc)?);
        if near(c.1) {
            found = Some(c);
        } else if c.1 < to {
            say(r, "ERROR: did not step far enough out");
            return Ok(None);
        }
    }
    let (byfwhm, tofwhmact) = if let Some(f) = found {
        f
    } else {
        say(r, "Beginning golden section search.");
        let n = int((libm.log(tol / (c.0 - a.0)) / libm.log(rest)).ceil());
        say(
            r,
            &format!("Expecting roughly {n} iterations will be needed."),
        );
        let mut nth = 0;
        let mut p = best([a, b, c], to);
        let mut e = (p.1 - to).abs();
        while e > tol {
            if nth > nmax {
                say(r, &format!("ERROR: searched timed out at niters={nth}"));
                return Ok(None);
            }
            let f2 = |x: f64| fmt_f(x, 4, 2);
            say(
                r,
                &format!(
                    "n={nth} by=({},{},{}) to=({},{},{}) err={}",
                    f2(a.0),
                    f2(b.0),
                    f2(c.0),
                    f2(a.1),
                    f2(b.1),
                    f2(c.1),
                    g6(e)
                ),
            );
            let _ = r.out.flush();
            let (s1, s2) = (b.0 - a.0, c.0 - b.0);
            let left = s1 > s2;
            let x = if left {
                a.0 + rest * s1
            } else {
                b.0 + golden * s2
            };
            let new = (x, trial(g, r, &mut sm, "   ", x)?);
            if (new.1 - to).abs() < (to - b.1).abs() {
                if left {
                    c = b;
                } else {
                    a = b;
                }
                b = new;
            } else if left {
                a = new;
            } else {
                c = new;
            }
            p = best([a, b, c], to);
            e = (p.1 - to).abs();
            nth += 1;
            niters += 1;
        }
        let f4 = |x: f64| fmt_f(x, 6, 4);
        say(
            r,
            &format!(
                "niters={nth:3}  by={}  to={} targ={}  err={}",
                f4(p.0),
                f4(p.1),
                f4(to),
                g6(e)
            ),
        );
        p
    };
    *vol = sm;
    Ok(Some(Found {
        byfwhm,
        tofwhmact,
        niters,
    }))
}

/// `fMRIspatialFWHMMean(fwhmvol, mask, ...)`: the means of the three frames over the voxels one or more
/// from the edges, in the mask, whose first frame is not 0.
fn fwhm_mean(vol: &Mri, mask: Option<&[bool]>) -> [f64; 3] {
    let v = Floats::of(vol).expect("a float volume with voxels");
    let (mut sum, mut hits) = ([0.0f64; 3], 0i64);
    for c in 1..v.w.saturating_sub(1) {
        for r in 1..v.h.saturating_sub(1) {
            for s in 1..v.d.saturating_sub(1) {
                if mask.is_some_and(|m| !m[(s * v.h + r) * v.w + c]) || v.at(c, r, s, 0) == 0.0 {
                    continue;
                }
                for (k, t) in sum.iter_mut().enumerate() {
                    *t = add64(f64::from(v.at(c, r, s, k)), *t);
                }
                hits += 1;
            }
        }
    }
    sum.map(|t| div64(t, hits as f64))
}

/// The motion blurs asked for, one after the other (`heard`: with their slope in the message, and with the
/// centre and the step `--smooth-only` sets).
fn blur(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    vol: &mut Mri,
    smooth_only: bool,
) -> Result<(), Fatal> {
    for (mb, along) in o.mb.iter().zip(BLURS) {
        let Some((offset, slope)) = *mb else { continue };
        let what = match along {
            Along::Radius => "radial",
            Along::Circle => "tangential",
        };
        if smooth_only {
            say(
                r,
                &format!("Applying {what} motion blur slope={}", lf(slope)),
            );
        } else {
            say(r, &format!("Applying {what} motion blur"));
        }
        let mut m = MotionBlur {
            along,
            offset,
            slope,
            c0: 0,
            r0: 0,
            delta: 0.0,
        };
        if !smooth_only {
            g.notices.add(
                &FS_2075,
                format!(
                    "mri_fwhm: the {what} motion blur without --smooth-only{}",
                    if g.notices.reproduce() {
                        " blurs nothing, as in FreeSurfer"
                    } else {
                        ": blurred (FreeSurfer blurs nothing)"
                    }
                ),
            );
        }
        if smooth_only || !g.notices.reproduce() {
            m.delta = f64::from(vol.vg.xsize) / 2.0;
            m.c0 = int(f64::from(vol.vg.width) / 2.0);
            m.r0 = int(f64::from(vol.vg.height) / 2.0);
        }
        *vol = motion_blur(g, r.out, r.err, vol, &m)?;
    }
    Ok(())
}

/// The smoothings by a width on one axis each (`--fwhmc`, `--fwhmr`, `--fwhms`).
fn smooth_axes(g: &mut Globals, r: &mut Run, o: &Options, vol: &mut Mri) -> Result<(), Fatal> {
    // (the smoother flushes standard output: what a crash later keeps)
    let _ = r.out.flush();
    let [c, row, s] = o.ingstd3;
    mri_gaussian_smooth_ni(g, r.out, r.err, Pair::Same(vol), c, row, s, &o.mix)?;
    Ok(())
}

fn axes_message(o: &Options) -> String {
    format!(
        "Smoothing input by fwhm=({}) gstd=({})",
        o.infwhm3.map(lf).join(","),
        o.ingstd3.map(lf).join(",")
    )
}

/// FS-2077: `--smooth-only` without `--o`.
fn no_output(g: &mut Globals, r: &mut Run) -> Fatal {
    g.notices.add(
        &FS_2077,
        "mri_fwhm --smooth-only without --o: FreeSurfer writes to a name that is not there and crashes",
    );
    if g.notices.reproduce() {
        return r.crash();
    }
    say(r, "ERROR: need to specify --o with --smooth-only");
    Fatal::Exit(1)
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = program::start(g, r, NAME, args)?;
    let info = RunInfo {
        cwd: system::cwd(r.dir)
            .filter(|c| c.len() < CWD_ROOM)
            .unwrap_or_default(),
        cmdline: command_line(g, &args),
    };
    if args.is_empty() {
        return Err(usage_exit(r));
    }
    let mut o = parse(g, r, &args)?;
    check(r, &mut o)?;
    if o.checkoptsonly {
        return Ok(());
    }
    if o.synth_seed < 0 && o.synth {
        // (the clock's seconds and microseconds, as an `int`; read, and shown, only for the noise)
        o.synth_seed = pdf_tod_seed(g) as i32;
    }
    if o.debug {
        let t = dump(g, r, &o, &info, &Found::default(), false);
        let _ = write!(r.out, "{t}");
    }
    let mut failed = 0;

    let Some(inpath) = o.inpath.clone() else {
        // `--synth` alone: the reader refuses a name that is not there
        g.errno = 0;
        log::error_printf(g, r.err, ERROR_BADPARM, "mri_read(): null fname!\n");
        return Err(Fatal::Exit(1));
    };
    let read = mri_read_type(g, r.out, r.err, r.env, r.dir, &inpath, o.invals_type)?;
    let Some(mut vol) = read else {
        return Err(Fatal::Exit(1));
    };
    if let Some(tr) = o.tr {
        say(r, &format!("Setting TR to {} ms", g6(tr)));
        vol.tr = tr as f32;
    }
    if !o.synth || o.nframes < 0 {
        o.nframes = vol.nframes;
    }
    if o.nframes < o.nframesmin && !o.smooth_only && o.sum2file.is_none() {
        say(
            r,
            &format!(
                "ERROR: nframes = {}, need at least {}",
                o.nframes, o.nframesmin
            ),
        );
        return Err(Fatal::Exit(1));
    }
    if vol.mtype != MRI_FLOAT {
        let f = mri_seq_change_type(g, r.out, r.err, r.env, &mut vol, MRI_FLOAT, 0.0, 0.0, 0)?;
        let Some(f) = f else {
            return Err(Fatal::Exit(1));
        };
        vol = f;
    }
    if o.synth {
        say(
            r,
            &format!("Synthesizing {} frames, Seed = {}", o.nframes, o.synth_seed),
        );
        if o.seed_given {
            g.notices.add(
                &FS_2074,
                format!(
                    "mri_fwhm --synth --seed {}: {}",
                    o.synth_seed,
                    if g.notices.reproduce() {
                        "the seed is not used, as in FreeSurfer"
                    } else {
                        "drawn from the seed (FreeSurfer never uses it)"
                    }
                ),
            );
            if !g.notices.reproduce() {
                g.drand48.srand48(i64::from(o.synth_seed));
            }
        }
        let mut noise = mri_clone_by_space(g, r.out, r.err, &vol, MRI_FLOAT, o.nframes)?;
        let dims = [noise.vg.width, noise.vg.height, noise.vg.depth, o.nframes];
        mri_randn(g, r.out, r.err, dims, 0.0, 1.0, Some(&mut noise))?;
        vol = noise;
    }
    let voxelvolume = f64::from(vol.vg.xsize * vol.vg.ysize * vol.vg.zsize);
    say(r, &format!("voxelvolume {} mm3", g6(voxelvolume)));
    if o.sqr {
        say(r, "Computing square of input");
        let sq = mri_square(g, r.out, r.err, &vol, None, None)?;
        vol = sq.unwrap_new();
    }

    // the mask
    let mut mask_vol = None;
    if let Some(path) = &o.maskpath {
        say(r, &format!("Loading mask {path}"));
        let Some(mut m) = mri_read_volume(g, r.out, r.err, r.env, r.dir, path)? else {
            return Err(Fatal::Exit(1));
        };
        if mri_dim_mismatch(&m, &vol, false) != 0 {
            say(r, "ERROR: dimension mismatch between mask and input");
            return Err(Fatal::Exit(1));
        }
        binarize2(g, r, &mut m, o.maskthresh)?;
        mask_vol = Some(m);
    }
    if o.automask {
        let (mean, _, _) = global_stats(g, r.err, &vol, None)?;
        o.maskthresh = mul64(mean, o.automaskthresh);
        say(
            r,
            &format!(
                "Computing mask, relative threshold = {}, gmean = {}, absthresh = {}",
                g6(o.automaskthresh),
                g6(mean),
                g6(o.maskthresh)
            ),
        );
        let mut m = mri_frame_mean(g, r.out, r.err, &vol, None, &[])?.unwrap_new();
        binarize2(g, r, &mut m, o.maskthresh)?;
        mask_vol = Some(m);
    }
    let mut nsearch2 = 0;
    let nsearch;
    let mut mask = None;
    if let Some(mut m) = mask_vol {
        if o.maskinv {
            say(r, "Inverting mask");
            // `MRImaskInvert`: 0 above 0.5, else 1
            for f in 0..m.nframes {
                for z in 0..m.vg.depth {
                    for y in 0..m.vg.height {
                        for x in 0..m.vg.width {
                            let v = f64::from(mri_get_vox_val(g, r.err, &m, x, y, z, f, 0)?);
                            let v = f32::from(u8::from(v <= 0.5));
                            mri_set_vox_val(g, r.err, &mut m, x, y, z, f, v, 0)?;
                        }
                    }
                }
            }
        }
        nsearch = mri_n_mask(g, r.err, &m)?;
        if nsearch == 0 {
            say(r, "ERROR: no voxels found in mask");
            return Err(Fatal::Exit(1));
        }
        if o.nerode > 0 {
            say(r, &format!("Eroding mask {} times", o.nerode));
            for _ in 0..o.nerode {
                mri_erode(g, r.out, r.err, Pair::Same(&mut m))?;
            }
            nsearch2 = mri_n_mask(g, r.err, &m)?;
            if nsearch2 == 0 {
                say(r, "ERROR: no voxels found in mask after eroding");
                return Err(Fatal::Exit(1));
            }
            say(r, &format!("{nsearch2} voxels in mask after eroding"));
        }
        if let Some(p) = &o.outmaskpath {
            write(g, r, &mut m, p, &mut failed)?;
        }
        let inside = in_mask(g, r.err, &m)?;
        mask = Some(Mask { vol: m, inside });
    } else {
        nsearch = vol.vg.width * vol.vg.height * vol.vg.depth;
    }
    let mask = mask.as_ref();
    let inside = mask.map(|m| m.inside.as_slice());
    let mm3 = f64::from(nsearch) * voxelvolume;
    say(
        r,
        &format!("Search region is {nsearch} voxels = {} mm3", lf(mm3)),
    );

    if o.infwhmf > 0.0 {
        vol = temporal_gaussian_smooth(g, r.out, r.err, &vol, inside, o.ingstdf, 2)?;
    }
    let smooths = o.infwhm3.iter().any(|&x| x > 0.0);
    let any = o.infwhm > 0.0 || smooths || o.mb.iter().any(Option::is_some);
    let s = Smoother { mask, mix: &o.mix };
    // what a saved volume is smoothed in
    let saved = Smoother {
        mask: if o.save_unmasked { None } else { mask },
        mix: &o.mix,
    };
    let by = format!(
        "Smoothing input by fwhm={}, gstd={}",
        lf(o.infwhm),
        lf(o.ingstd)
    );
    let mut only = false;
    if let Some(width) = o.median {
        say(r, &format!("Running median filter {width}"));
        let Some(m) = median(g, r.out, r.err, &vol, width)? else {
            return Err(Fatal::Exit(1));
        };
        vol = m;
        only = o.smooth_only;
    } else if any && o.smooth_only {
        if o.infwhm > 0.0 {
            say(r, &by);
            saved.smooth(g, r, &mut vol, o.ingstd)?;
        }
        if smooths {
            say(r, &axes_message(&o));
            smooth_axes(g, r, &o, &mut vol)?;
        }
        blur(g, r, &o, &mut vol, true)?;
        if o.inorm {
            vol = spatial_inorm(g, r.out, r.err, &vol, mask.map(|m| &m.vol))?;
        }
        only = true;
    }
    if (o.inorm && !(only && o.median.is_none())) || (o.smooth_only && !only) {
        g.notices.add(
            &FS_2079,
            if o.smooth_only && !only {
                "mri_fwhm --smooth-only without a smoothing: the smoothness is measured, as in FreeSurfer"
            } else {
                "mri_fwhm --inorm without --smooth-only and a smoothing does nothing, as in FreeSurfer"
            },
        );
    }
    if only {
        let name = o.outpath.clone();
        say(
            r,
            &format!("Saving to {}", name.as_deref().unwrap_or("(null)")),
        );
        let Some(name) = name else {
            return Err(no_output(g, r));
        };
        write(g, r, &mut vol, &name, &mut failed)?;
        say(r, "SmoothOnly requested, so exiting now");
        return Err(Fatal::Exit(failed));
    }
    let mut copy = match &o.outpath {
        Some(_) => Some(mri_copy(g, r.out, r.err, &vol, None)?.unwrap_new()),
        None => None,
    };
    if let Some(name) = &o.sum2file {
        let sum = mri_sum2_all(g, r.err, &vol)?;
        let t = fmt_f(sum, 20, 10);
        opened(r, name, &format!("{t}\n"))?;
        say(r, &format!("sum2all: {t}"));
        say(r, &format!("vrf: {}", fmt_f(div64(1.0, sum), 20, 10)));
        return Err(Fatal::Exit(failed));
    }

    if o.detrend_order >= 0 {
        say(
            r,
            &format!("Polynomial detrending, order = {}", o.detrend_order),
        );
        let n = vol.nframes;
        let half = f64::from(n) / 2.0;
        let rows: Vec<Vec<f32>> = (0..n)
            .map(|k| {
                let d = f64::from(k) - half;
                let all = [1.0, (d / half) as f32, (d * d / (half * half)) as f32];
                all[..=o.detrend_order as usize].to_vec()
            })
            .collect();
        o.x = Some(Matrix::from_rows(&rows));
    }
    if let Some(x) = &o.x {
        say(r, "Detrending");
        // (a matrix of other rows than the frames: the message, status 1)
        let Some(v) = detrend(g, r.out, r.err, &vol, x)? else {
            return Err(Fatal::Exit(1));
        };
        vol = v;
    }
    if o.infwhm > 0.0 {
        say(r, &by);
        s.smooth(g, r, &mut vol, o.ingstd)?;
    }
    if smooths {
        say(r, &axes_message(&o));
        smooth_axes(g, r, &o, &mut vol)?;
    }
    blur(g, r, &o, &mut vol, false)?;
    let mut found = Found::default();
    if o.tofwhm > 0.0 {
        say(
            r,
            &format!(
                "Attempting to smooth to {} +/- {} mm fwhm (nitersmax={})",
                g6(o.tofwhm),
                g6(o.tofwhmtol),
                o.tofwhmnitersmax
            ),
        );
        let Some(f) = smooth_to(g, r, &s, &mut vol, o.tofwhm, o.tofwhmtol, o.tofwhmnitersmax)?
        else {
            return Err(Fatal::Exit(1));
        };
        say(
            r,
            &format!(
                "Smoothed by {} to {} in {} iterations",
                g6(f.byfwhm),
                g6(f.tofwhmact),
                f.niters
            ),
        );
        if let Some(name) = &o.tofwhmfile {
            let t = format!(
                "tofwhm    {}\ntofwhmtol {}\ntofwhmact {}\nbyfwhm    {}\nniters    {}\nnitersmax {}\n",
                lf(o.tofwhm),
                lf(o.tofwhmtol),
                lf(f.tofwhmact),
                lf(f.byfwhm),
                f.niters,
                o.tofwhmnitersmax
            );
            opened(r, name, &t)?;
        }
        found = f;
    }

    if let (Some(name), Some(mut c)) = (&o.outpath, copy.take()) {
        say(r, &format!("Saving to {name}"));
        if o.save_detrended
            && let Some(x) = &o.x
        {
            let Some(v) = detrend(g, r.out, r.err, &c, x)? else {
                return Err(Fatal::Exit(1));
            };
            c = v;
        }
        if o.infwhm > 0.0 {
            saved.smooth(g, r, &mut c, o.ingstd)?;
        }
        if smooths {
            smooth_axes(g, r, &o, &mut c)?;
        }
        if o.tofwhm > 0.0 {
            saved.smooth(g, r, &mut c, found.byfwhm / width_of_std())?;
        }
        blur(g, r, &o, &mut c, false)?;
        write(g, r, &mut c, name, &mut failed)?;
    }

    if let Some((lags, name)) = &o.arn {
        say(r, &format!("Computing spatial ARN {lags} in volume."));
        let mut a = spatial_arn(g, r.out, r.err, &vol, mask.map(|m| &m.vol), *lags)?;
        write(g, r, &mut a, name, &mut failed)?;
    }

    // the smoothness
    say(r, "Computing spatial AR1 in volume.");
    let mut ar1 = spatial_ar1(g, r.out, r.err, &vol, mask.map(|m| &m.vol), None)?;
    let ar = spatial_ar_mean(&ar1, inside);
    let (w, fwhm) = widths(&g.libm_quiet(), &vol, ar);
    say(r, &format!("ar1mn = ({})", ar.map(lf).join(",")));
    say(r, &format!("colfwhm   = {}", lf(w[0])));
    say(r, &format!("rowfwhm   = {}", lf(w[1])));
    say(r, &format!("slicefwhm = {}", lf(w[2])));
    say(r, &format!("outfwhm = {}", lf(fwhm)));
    if let Some(name) = &o.fwhmdatfile {
        widths_file(g, r, name, w)?;
    }
    let reselvolume = mul64(mul64(w[0], w[1]), w[2]);
    let nvoxperresel = div64(reselvolume, voxelvolume);
    let nresels = div64(voxelvolume * f64::from(nsearch), reselvolume);
    say(r, &format!("reselvolume {}", lf(reselvolume)));
    say(r, &format!("nresels {}", lf(nresels)));
    say(r, &format!("nvoxperresel {}", lf(nvoxperresel)));

    if o.ar1redfile.is_some() || o.fwhmvolfile.is_some() || o.fwhmvolmnfile.is_some() {
        let mut red = spatial_ar_reduce(g, r.out, r.err, &ar1, inside)?;
        if let Some(name) = &o.ar1redfile {
            write(g, r, &mut red, name, &mut failed)?;
        }
        if o.fwhmvolfile.is_some() || o.fwhmvolmnfile.is_some() {
            let size = [ar1.vg.xsize, ar1.vg.ysize, ar1.vg.zsize].map(f64::from);
            let mut v = ar_to_fwhm(g, r.out, r.err, &red, &size, inside)?;
            if let Some(name) = &o.fwhmvolfile {
                write(g, r, &mut v, name, &mut failed)?;
            }
            let m = fwhm_mean(&v, inside);
            say(r, &format!("vcolfwhm   = {}", lf(m[0])));
            say(r, &format!("vrowfwhm   = {}", lf(m[1])));
            say(r, &format!("vslicefwhm = {}", lf(m[2])));
            if let Some(name) = &o.fwhmvolmnfile {
                widths_file(g, r, name, m)?;
            }
        }
    }
    if o.ar2 {
        say(r, "Computing spatial AR2 in volume.");
        let a = spatial_ar2_mean(g, r.out, r.err, &vol, mask.map(|m| &m.vol))?;
        let Some(a) = a else {
            g.notices.add(
                &FS_2232,
                "mri_fwhm --ar2 of one frame: FreeSurfer goes on without the variance and crashes",
            );
            return Err(if g.notices.reproduce() {
                r.crash()
            } else {
                Fatal::Exit(1)
            });
        };
        say(r, &format!("ar2mn = ({})", a.map(lf).join(",")));
    }
    if let Some(name) = &o.ar1path {
        write(g, r, &mut ar1, name, &mut failed)?;
    }
    let _ = r.out.flush();

    if let Some(name) = &o.sumfile {
        let mut t = dump(g, r, &o, &info, &found, mask.is_some());
        let sizes = [vol.vg.xsize, vol.vg.ysize, vol.vg.zsize]
            .map(|x| g6(f64::from(x)))
            .join(" ");
        for l in [
            format!("nsearch2        {nsearch2}"),
            format!("searchspace_vox {nsearch}"),
            format!("searchspace_mm3 {}", lf(mm3)),
            format!("voxelvolume_mm3 {}", g6(voxelvolume)),
            format!("voxelsize_mm {sizes}"),
            format!("ar1mn  {}", ar.map(lf).join(" ")),
            format!("colfwhm_mm      {}", lf(w[0])),
            format!("rowfwhm_mm      {}", lf(w[1])),
            format!("slicefwhm_mm    {}", lf(w[2])),
            format!("outfwhm_mm      {}", lf(fwhm)),
            format!("reselvolume_mm3 {}", lf(reselvolume)),
            format!("nresels         {}", lf(nresels)),
            format!("nvox_per_resel  {}", lf(nvoxperresel)),
        ] {
            t.push_str(&l);
            t.push('\n');
        }
        opened(r, name, &t)?;
    }
    if let Some(name) = &o.datfile {
        opened(r, name, &format!("{}\n", lf(fwhm)))?;
    }
    say(r, "mri_fwhm done");
    if failed != 0 {
        return Err(Fatal::Exit(failed));
    }
    Ok(())
}
