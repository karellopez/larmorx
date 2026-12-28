// SPDX-License-Identifier: Apache-2.0
//! `mri_fwhm` (`specs/mri_fwhm.md`): how smooth a series of volumes is, and a volume smoothed by a width or to one.
//!
//! [`options`] reads the command line; [`grid`] is the mask and the box around it; [`course`] takes the frames out of the series one by
//! one, freed of their trend and smoothed ([`gauss`], [`motion`]), so that no copy of the series is made; [`likeness`] measures them;
//! [`search`] smooths to a width; [`median`] is the median filter, [`report`] what is told and written.

mod course;
mod gauss;
mod grid;
mod likeness;
mod median;
mod motion;
mod options;
mod report;
mod search;

use larmorx_core::defects::{
    FS_2074, FS_2075, FS_2076, FS_2077, FS_2078, FS_2079, FS_2230, FS_2231, FS_2379, FS_2490,
    FS_2491, FS_2492,
};
use larmorx_core::math::Libm;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{add64, div64, mul32, mul64, narrow, sqrt64, sub64, widen};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::files;
use crate::speech::{CRASHED, fail, number, refuse, say, told};

use course::{Step, Steps, Trend};
use gauss::Gauss;
use grid::{Mask, Part, extents, numbers, numbers_mut};
use motion::{Blur, Layout, Way};
use options::{Options, per_deviation};
use report::Measure;

const PROGRAM: &str = "mri_fwhm";

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut o = options::parse(p, argv)?;
    options::checked(p, &mut o)?;
    if o.only_checked {
        return Ok(0);
    }
    if o.debug {
        report::settings_told(p, &o);
    }
    let threads = match o.threads {
        Some(n) if n > 0 => n as usize,
        _ => thread_count(p.env.get("OMP_NUM_THREADS")),
    };
    if o.threads.is_some() {
        p.set_io_threads(threads);
    }
    let read = read(p, &o)?;
    let grid = extents(&read.volume);
    let mut run = Run {
        p,
        o: &o,
        grid,
        m: read.volume,
        was_float: read.was_float,
        seen: read.seen,
        threads,
    };
    run.go()
}

/// A volume's voxel size (mm).
fn sizes_of(m: &Mri) -> [f32; 3] {
    [m.geom.xsize, m.geom.ysize, m.geom.zsize]
}

/// `f(v)` as FreeSurfer's texts have it.
fn six(v: f64) -> Vec<u8> {
    sprintf_f64(b"%f", v)
}

/// The volume to be worked on.
struct Read {
    volume: Mri,
    was_float: bool,
    seen: Seen,
}

/// What the report tells of the input.
#[derive(Default)]
struct Seen {
    seed: i64,
    voxel: f64,
}

fn read(p: &mut Process, o: &Options) -> Result<Read, Stop> {
    let Some(name) = o.input.clone() else {
        p.error_printf(codes::BAD_PARM, b"mri_read(): null fname!\n");
        return Err(Stop::Exit(1));
    };
    let kind = if o.spm {
        ftype::ANALYZE
    } else {
        ftype::UNKNOWN
    };
    let volume = match o.made {
        true if !o.spm => p.read_header(&name, kind)?,
        _ => p.read_volume(&name, kind, true)?,
    };
    let mut m = volume.ok_or(Stop::Exit(1))?;
    if let Some(tr) = o.tr {
        say(p, &[b"Setting TR to ", &number(tr), b" ms"]);
        m.tr = tr as f32;
    }
    if o.made && o.made_frames > 0 {
        m.nframes = o.made_frames;
    }
    if m.nframes < o.least_frames && !o.alone && o.squares.is_none() {
        let text = format!(
            "ERROR: nframes = {}, need at least {}",
            m.nframes, o.least_frames
        );
        return Err(refuse(p, &[text.as_bytes()]));
    }
    let mut seen = Seen {
        seed: o.seed,
        ..Seen::default()
    };
    let was_float = o.made || m.kind == types::FLOAT;
    if o.made {
        m = noise(p, o, &m, &mut seen)?;
    } else if m.kind != types::FLOAT {
        let made = p.mri_change_type(&m, types::FLOAT, 0.0, 0.0, 1)?;
        m = made.ok_or(Stop::Exit(1))?;
    }
    let g = &m.geom;
    seen.voxel = f64::from(g.xsize * g.ysize * g.zsize);
    say(p, &[b"voxelvolume ", &number(seen.voxel), b" mm3"]);
    Ok(Read {
        volume: m,
        was_float,
        seen,
    })
}

/// `--synth`: noise on the input's grid.
fn noise(p: &mut Process, o: &Options, like: &Mri, seen: &mut Seen) -> Result<Mri, Stop> {
    if seen.seed < 0 {
        seen.seed = p.pdf_tod_seed() as i32 as i64;
    }
    let frames = like.nframes;
    say(
        p,
        &[format!("Synthesizing {frames} frames, Seed = {}", seen.seed).as_bytes()],
    );
    if o.seed >= 0
        && !told(
            p,
            &FS_2074,
            "the same noise whatever the seed",
            "noise of the seed",
        )
    {
        p.srand48(o.seed);
    }
    let g = &like.geom;
    let made = p.mri_randn(g.width, g.height, g.depth, frames, 0.0, 1.0, None)?;
    let VolOut::New(mut m) = made else {
        return Err(Stop::Exit(1));
    };
    p.mri_copy_header(like, Some(&mut m))?;
    Ok(m)
}

/// `--soap <in> <mask> <n> <out>`, done where it stands on the command line: the program's end.
fn soap(p: &mut Process, words: &[Vec<u8>]) -> Result<Stop, Stop> {
    let mut read = Vec::new();
    for name in &words[..2] {
        match files::whole(p, name)? {
            Some(m) => read.push(m),
            None if told(p, &FS_2230, "a crash", "an error") => return Ok(CRASHED),
            None => return Ok(Stop::Exit(1)),
        }
    }
    let [m, points] = &mut read[..] else {
        return Ok(Stop::Exit(1));
    };
    if extents(m) != extents(points) {
        if told(p, &FS_2230, "a crash", "an error") {
            return Ok(CRASHED);
        }
        let text = b"ERROR: dimension mismatch between mask and input";
        return Ok(refuse(p, &[text]));
    }
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let rounds = options::rounds(&words[2]);
    p.mri_soap_bubble(m, points, Dst::Src, rounds, 0.01, threads)?;
    if p.write_named(m, &words[3])? != 0 && !told(p, &FS_2078, "status 0", "status 1") {
        return Ok(Stop::Exit(1));
    }
    Ok(Stop::Exit(0))
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    grid: [usize; 3],
    m: Mri,
    was_float: bool,
    seen: Seen,
    threads: usize,
}

impl Run<'_> {
    fn go(&mut self) -> Result<i32, Stop> {
        let o = self.o;
        if o.square {
            say(self.p, &[b"Computing square of input"]);
            self.each_value(|v| mul32(v, v));
        }
        let mask = self.mask()?;
        if o.frames_by > 0.0 {
            self.smooth_frames(&mask.now)?;
        }
        if let Some(width) = o.median {
            self.median(width)?;
            if o.alone {
                return self.saved_alone();
            }
        } else if o.alone {
            if self.smooth_alone(&mask.now)? {
                return self.saved_alone();
            }
            self.p.note(&FS_2079, "--smooth-only without a smoothing");
        }
        if let Some(name) = &o.squares {
            return self.sum_of_squares(name);
        }
        if o.normalised {
            self.p
                .note(&FS_2079, "--inorm without --smooth-only and a smoothing");
        }
        self.measured(&mask)
    }

    /// Every value of the volume changed.
    fn each_value(&mut self, change: impl Fn(f32) -> f32 + Sync) {
        let jobs = numbers_mut(&mut self.m).chunks_mut(1 << 16).collect();
        each(self.threads, jobs, |c| grid::change(c, &change));
    }

    fn voxels(&self) -> usize {
        self.grid.iter().product()
    }

    /// The mask: read, or where the mean image is bright; turned round, eroded, written.
    fn mask(&mut self) -> Result<Masks, Stop> {
        let (o, voxels) = (self.o, self.voxels());
        let mut threshold = o.mask_threshold;
        // (a mask of several frames is worked on and written whole; the first frame counts)
        let (mut m, mut inside): (Mri, Vec<bool>) = if let Some(name) = &o.mask {
            say(self.p, &[b"Loading mask ", name]);
            let m = files::whole(self.p, name)?.ok_or(Stop::Exit(1))?;
            if extents(&m) != self.grid {
                let text = b"ERROR: dimension mismatch between mask and input";
                return Err(refuse(self.p, &[text]));
            }
            let frames = (0..m.nframes.max(0) as usize).flat_map(|f| files::frame(&m, f));
            let inside = frames.map(|v| f64::from(v) > threshold).collect();
            (m, inside)
        } else if let Some(part) = o.auto_mask {
            let (mean, whole) = self.mean_image();
            threshold = part * whole;
            let text = [
                b"Computing mask, relative threshold = ",
                &number(part)[..],
                b", gmean = ",
                &number(whole),
                b", absthresh = ",
                &number(threshold),
            ];
            say(self.p, &text);
            let g = &self.m.geom;
            let (w, h, d) = (g.width, g.height, g.depth);
            let mut m = self.p.mri_alloc_sequence(w, h, d, types::FLOAT, 1)?;
            self.p.mri_copy_header(&self.m, Some(&mut m))?;
            (m, mean.iter().map(|&v| f64::from(v) > threshold).collect())
        } else {
            self.region(voxels);
            return Ok(Masks {
                searched: voxels,
                eroded: 0,
                threshold,
                now: Mask::none(self.grid),
            });
        };
        if o.inverse {
            say(self.p, &[b"Inverting mask"]);
            inside.iter_mut().for_each(|i| *i = !*i);
        }
        // (FreeSurfer counts the voxels of every frame of the mask)
        let several = inside.len() > voxels
            && inside.iter().any(|&i| i)
            && told(
                self.p,
                &FS_2490,
                "the voxels of every frame",
                "those of the first frame",
            );
        let counted = if several { inside.len() } else { voxels };
        let count = |inside: &[bool]| inside.iter().take(counted).filter(|&&i| i).count();
        let searched = count(&inside);
        if searched == 0 {
            return Err(refuse(self.p, &[b"ERROR: no voxels found in mask"]));
        }
        let mut eroded = 0;
        if o.erosions > 0 {
            let text = format!("Eroding mask {} times", o.erosions);
            say(self.p, &[text.as_bytes()]);
            for _ in 0..o.erosions {
                for frame in inside.chunks_mut(voxels) {
                    grid::erode(self.grid, frame);
                }
            }
            if several && m.kind == types::UCHAR {
                // (FreeSurfer erodes the first frame of bytes alone, and the others are left empty)
                inside[voxels..].fill(false);
            }
            eroded = count(&inside);
            if eroded == 0 {
                let text = b"ERROR: no voxels found in mask after eroding";
                return Err(refuse(self.p, &[text]));
            }
            let text = format!("{eroded} voxels in mask after eroding");
            say(self.p, &[text.as_bytes()]);
        }
        if let Some(name) = &o.mask_out {
            grid::fill(&mut m, &inside);
            self.write(&mut m, name)?;
        }
        self.region(searched);
        inside.truncate(voxels);
        let mut now = Mask::of(self.grid, inside);
        now.sizes = self.mask_sizes(sizes_of(&m));
        Ok(Masks {
            searched,
            eroded,
            threshold,
            now,
        })
    }

    /// The voxel size that the mask is smoothed by, where it is not the input's.
    fn mask_sizes(&mut self, own: [f32; 3]) -> Option<[f32; 3]> {
        let sizes = sizes_of(&self.m);
        if own == sizes {
            return None;
        }
        // (sizes that differ in a file's last digits are the same size, and FreeSurfer's numbers are kept)
        let near = |(a, b): (&f32, &f32)| (a - b).abs() <= 1e-4 * b.abs();
        let used = self.o.by[0] > 0.0 || self.o.to.is_some_and(|t| t[0] > 0.0);
        if used && !own.iter().zip(&sizes).all(near) {
            return told(self.p, &FS_2492, "the mask's own", "the input's").then_some(own);
        }
        Some(own)
    }

    fn region(&mut self, voxels: usize) {
        let volume = six(voxels as f64 * self.seen.voxel);
        let count = voxels.to_string();
        let text = [
            b"Search region is ",
            count.as_bytes(),
            b" voxels = ",
            &volume,
            b" mm3",
        ];
        say(self.p, &text);
    }

    /// The mean over the frames, and the mean of all values.
    fn mean_image(&self) -> (Vec<f32>, f64) {
        let voxels = self.voxels().max(1);
        let frames = self.m.nframes.max(1) as f64;
        let mut sums = vec![0f64; voxels];
        let values = numbers(&self.m);
        each(self.threads, pieces(&mut sums, 4096), |(first, sums)| {
            for f in values.chunks_exact(voxels) {
                for (s, v) in sums.iter_mut().zip(&f[first..]) {
                    *s += f64::from(f32::from_le_bytes(*v));
                }
            }
        });
        let mut whole = sums.iter().sum::<f64>();
        if whole.is_nan() {
            // (which of several that are no numbers gives the sum its sign)
            whole = self.columns_first(None, add64);
        }
        let whole = div64(whole, voxels as f64 * frames);
        let mean = sums.iter().map(|s| (s / frames) as f32).collect();
        (mean, whole)
    }

    fn write(&mut self, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
        if self.p.write_named(m, name)? != 0 && !told(self.p, &FS_2078, "status 0", "status 1") {
            return Err(Stop::Exit(1));
        }
        Ok(())
    }

    /// `--fwhmf`: each voxel's course times a matrix of Gaussian weights.
    fn smooth_frames(&mut self, mask: &Mask) -> Result<(), Stop> {
        let std = self.o.frames_by / per_deviation();
        let tr = f64::from(self.m.tr);
        let own = std / tr;
        let text = [
            b"tstd = ",
            &number(std)[..],
            b", tr=",
            &number(tr),
            b", nstd ",
            &number(own),
            b", normtype 2",
        ];
        say(self.p, &text);
        let frames = self.m.nframes;
        let g = self.p.gaussian_matrix(frames, own as f32, 2, None)?;
        let g = g.new_object().ok_or(Stop::Exit(1))?;
        let voxels = self.voxels();
        course::over_frames(
            numbers_mut(&mut self.m),
            voxels,
            &mask.inside,
            &g,
            self.threads,
        );
        Ok(())
    }

    fn median(&mut self, width: i32) -> Result<(), Stop> {
        let even = width % 2 == 0;
        if (even || width < 0) && !told(self.p, &FS_2076, "the median of its list", "an error") {
            let text = format!("ERROR: the median filter's width must be an odd number: {width}");
            return Err(refuse(self.p, &[text.as_bytes()]));
        }
        if width < 0 {
            return Err(CRASHED);
        }
        let text = match self.grid[2] {
            1 => "performing 2D median filter...".to_string(),
            _ => format!(
                "wsize {width} wcubed {}  whalf {}",
                width.wrapping_pow(3),
                width / 2
            ),
        };
        let first = format!("Running median filter {width}\n");
        say(self.p, &[first.as_bytes(), text.as_bytes()]);
        let (n, voxels) = (self.grid, self.voxels());
        let half = width as usize / 2;
        let next_frame = !self.was_float && self.m.nframes > 1 && n[2] > 1 && half > 0;
        let next_frame = next_frame
            && told(
                self.p,
                &FS_2231,
                "the next frame's slices",
                "the last slice again",
            );
        let threads = self.threads;
        let values = numbers(&self.m);
        let mut filtered = vec![0u8; 4 * values.len()];
        let out = filtered.as_chunks_mut::<4>().0;
        let frames: Vec<_> = out.chunks_mut(voxels.max(1)).enumerate().collect();
        let many = threads.min(frames.len()).max(1);
        each(many, frames, |(f, out)| {
            let own = &values[f * voxels..][..voxels];
            let after = if next_frame {
                &values[(f + 1) * voxels..]
            } else {
                &[]
            };
            let inside = threads.div_ceil(many);
            if even {
                median::even(own, n, width as usize, out, inside);
            } else {
                median::filter(own, after, n, width as usize, out, inside);
            }
        });
        self.m.voxels = Some(filtered);
        Ok(())
    }

    fn gauss(&mut self, deviations: [f64; 3]) -> Result<Gauss, Stop> {
        Gauss::new(
            self.p,
            self.grid,
            sizes_of(&self.m),
            deviations,
            &self.o.mixed,
        )
    }

    /// Adds a smoothing by a deviation (mm) to the steps, within the mask or everywhere.
    fn add_smoothing(
        &mut self,
        steps: &mut Steps,
        mask: &Mask,
        deviation: f64,
        within: bool,
    ) -> Result<(), Stop> {
        let gauss = self.gauss([deviation; 3])?;
        if !within {
            steps.everywhere(gauss);
            return Ok(());
        }
        // (FreeSurfer smooths the mask by the voxel size of the mask's own file)
        let own = match mask.sizes {
            Some(sizes) => {
                let mixed = &self.o.mixed;
                Some(Gauss::new(self.p, self.grid, sizes, [deviation; 3], mixed)?)
            }
            None => None,
        };
        steps.within(gauss, own, self.threads);
        Ok(())
    }

    /// Whether a volume smoothing is asked for.
    fn is_smoothed(&self) -> bool {
        let o = self.o;
        o.by[0] > 0.0
            || o.axes.iter().any(|&a| a > 0.0)
            || o.radial.is_some()
            || o.tangential.is_some()
    }

    /// The smoothings of the command line in their order. `within`: the first one within the mask.
    fn steps(&mut self, mask: &Mask, within: bool, moved: Moved, odd: bool) -> Result<Steps, Stop> {
        let o = self.o;
        let axes = match o.axes.iter().any(|&a| a > 0.0) {
            true => Some(self.gauss(o.axes.map(|a| a.max(0.0) / per_deviation()))?),
            false => None,
        };
        // (the box around the mask is enough where nothing outside it is ever read)
        let small = mask.given && !odd && within && axes.is_none() && moved == Moved::Not;
        let part = match small {
            true => mask.part.clone(),
            false => Part::all(self.grid),
        };
        let mut steps = Steps::new(part, &mask.inside);
        if o.by[0] > 0.0 {
            self.add_smoothing(&mut steps, mask, o.by[1], within)?;
        }
        if let Some(gauss) = axes {
            steps.everywhere(gauss);
        }
        for (motion, way) in [(o.radial, Way::Radial), (o.tangential, Way::Tangential)] {
            let Some(motion) = motion else {
                continue;
            };
            let astray = moved == Moved::Astray;
            let sizes = sizes_of(&self.m);
            let skewed = astray
                || motion::is_skewed(sizes, way)
                    && told(
                        self.p,
                        &FS_2379,
                        "the angles as they are",
                        "the angles right",
                    );
            let lost = self.p.mode().reproduce();
            let layout = Layout {
                way,
                skewed,
                astray,
                lost,
            };
            let n = [self.grid[0], self.grid[1]];
            let libm = Libm::quiet(self.p.mode());
            let (blur, below) = Blur::new(libm, n, sizes, motion, layout);
            if below {
                told(self.p, &FS_2491, "0 there", "the voxel as it is");
            }
            steps.list.push(Step::Motion(blur));
        }
        Ok(steps)
    }

    /// What is said of a smoothing.
    fn say_smoothing(&mut self) {
        let o = self.o;
        if o.by[0] > 0.0 {
            let text = [
                b"Smoothing input by fwhm=",
                &six(o.by[0])[..],
                b", gstd=",
                &six(o.by[1]),
            ];
            say(self.p, &text);
            // (FreeSurfer's smoothing writes out what was said)
            self.p.flush();
        }
        if o.axes.iter().any(|&a| a > 0.0) {
            let three = |v: [f64; 3]| v.map(six).join(&b","[..]);
            let text = [
                b"Smoothing input by fwhm=(",
                &three(o.axes)[..],
                b") gstd=(",
                &three(o.axes.map(|a| a / per_deviation())),
                b")",
            ];
            say(self.p, &text);
            self.p.flush();
        }
    }

    /// `--smooth-only`'s smoothing: whether there was one.
    fn smooth_alone(&mut self, mask: &Mask) -> Result<bool, Stop> {
        if !self.is_smoothed() {
            return Ok(false);
        }
        let o = self.o;
        self.say_smoothing();
        for (what, motion) in [("radial", o.radial), ("tangential", o.tangential)] {
            if let Some(m) = motion {
                let text = format!("Applying {what} motion blur slope=");
                say(self.p, &[text.as_bytes(), &six(m.slope)]);
            }
        }
        let odd = course::is_odd(numbers(&self.m), self.threads);
        let within = mask.given && !o.save_unmasked;
        let steps = self.steps(mask, within, Moved::Blurred, odd)?;
        let values = numbers_mut(&mut self.m);
        course::in_place(values, self.grid, None, &steps, odd, self.threads);
        if o.normalised {
            self.normalise(mask);
        }
        Ok(true)
    }

    /// `--inorm`: the mean of the mask's values 0 and their deviation 1.
    fn normalise(&mut self, mask: &Mask) {
        let voxels = self.voxels().max(1);
        let inside = mask.given.then_some(&mask.inside[..]);
        let sum = self.columns_first(inside, add64);
        let squares = self.columns_first(inside, |sum, v| add64(mul64(v, v), sum));
        let count = match mask.given {
            true => mask.inside.iter().filter(|&&i| i).count(),
            false => voxels,
        };
        let n = (count * self.m.nframes.max(0) as usize) as f64;
        let mean = div64(sum, n);
        let deviation = sqrt64(sub64(div64(squares, n), mul64(mean, mean)));
        let text = [
            b"gmean = ",
            &six(mean)[..],
            b", gstddev = ",
            &six(deviation),
        ];
        say(self.p, &text);
        let one = |v: f32| narrow(div64(sub64(widen(v), mean), deviation));
        for f in numbers_mut(&mut self.m).chunks_mut(voxels) {
            grid::change(f, one);
            for (v, _) in f.iter_mut().zip(&mask.inside).filter(|(_, i)| !**i) {
                *v = [0; 4];
            }
        }
    }

    fn saved_alone(&mut self) -> Result<i32, Stop> {
        let Some(name) = &self.o.out else {
            if told(self.p, &FS_2077, "a crash", "an error") {
                return Err(CRASHED);
            }
            let text = b"ERROR: need to specify --o with --smooth-only";
            return Err(fail(self.p, &[text]));
        };
        say(self.p, &[b"Saving to ", name]);
        self.save(name)?;
        say(self.p, &[b"SmoothOnly requested, so exiting now"]);
        Ok(0)
    }

    /// The volume as it is now written.
    fn save(&mut self, name: &[u8]) -> Result<(), Stop> {
        if self.p.write_named(&mut self.m, name)? != 0
            && !told(self.p, &FS_2078, "status 0", "status 1")
        {
            return Err(Stop::Exit(1));
        }
        Ok(())
    }

    fn sum_of_squares(&mut self, name: &[u8]) -> Result<i32, Stop> {
        let sum = self.columns_first(None, |sum, v| add64(sum, mul64(v, v)));
        let [text, inverse] = [sum, 1.0 / sum].map(|v| sprintf_f64(b"%20.10f", v));
        self.text_file(name, &[&text[..], b"\n"].concat())?;
        say(self.p, &[b"sum2all: ", &text]);
        say(self.p, &[b"vrf: ", &inverse]);
        Ok(0)
    }

    /// A sum over all values, or those in the mask, one after the other: the columns outermost, then the rows, the slices and the frames.
    fn columns_first(&self, inside: Option<&[bool]>, add: impl Fn(f64, f64) -> f64) -> f64 {
        const COLUMNS: usize = 8;
        let [w, h, d] = self.grid;
        let values = numbers(&self.m);
        let frames = values.len() / self.voxels().max(1);
        let mut sum = 0f64;
        let mut some = vec![[0f32; COLUMNS]; h * d * frames];
        for first in (0..w).step_by(COLUMNS) {
            let n = COLUMNS.min(w - first);
            for (k, row) in values.chunks_exact(w).enumerate() {
                let (r, s, f) = (k % h, k / h % d, k / h / d);
                for (to, v) in some[(r * d + s) * frames + f]
                    .iter_mut()
                    .zip(&row[first..first + n])
                {
                    *to = f32::from_le_bytes(*v);
                }
            }
            for c in 0..n {
                for (k, course) in some.chunks_exact(frames.max(1)).enumerate() {
                    let (r, s) = (k / d, k % d);
                    if inside.is_none_or(|i| i[(s * h + r) * w + first + c]) {
                        sum = course.iter().fold(sum, |sum, v| add(sum, widen(v[c])));
                    }
                }
            }
        }
        sum
    }

    fn text_file(&mut self, name: &[u8], text: &[u8]) -> Result<(), Stop> {
        if std::fs::write(larmorx_fs_core::files::path_of(name), text).is_ok() {
            return Ok(());
        }
        Err(refuse(self.p, &[b"ERROR: opening ", name]))
    }

    /// The regressors taken out before the measurement.
    fn trend(&mut self, odd: bool) -> Result<Trend, Stop> {
        let o = self.o;
        let frames = self.m.nframes;
        let x = match &o.regressors {
            Some((_, x)) => x.clone(),
            None => {
                let order = o.order.max(0);
                let text = format!("Polynomial detrending, order = {order}");
                say(self.p, &[text.as_bytes()]);
                let mut x = Matrix::zeros(frames, order + 1, MATRIX_REAL);
                let half = f64::from(frames) / 2.0;
                for t in 0..frames {
                    let at = (f64::from(t) - half) / half;
                    for (c, v) in [1.0, at, at * at].into_iter().enumerate() {
                        if c as i32 <= order {
                            x.set(t + 1, c as i32 + 1, v as f32);
                        }
                    }
                }
                x
            }
        };
        say(self.p, &[b"Detrending"]);
        let voxels = self.voxels();
        Trend::new(self.p, x, numbers(&self.m), voxels, odd, self.threads)
    }

    /// The rest: the trend out, the smoothings, the measurement, the outputs.
    fn measured(&mut self, masks: &Masks) -> Result<i32, Stop> {
        let o = self.o;
        let mask = &masks.now;
        let odd = course::is_odd(numbers(&self.m), self.threads);
        let trend = self.trend(odd)?;
        let odd = odd || trend.odd;
        self.say_smoothing();
        let blurs = [("radial", o.radial), ("tangential", o.tangential)];
        let blurs = blurs.iter().filter(|b| b.1.is_some()).map(|b| b.0);
        let blurs: Vec<String> = blurs.map(|b| format!("Applying {b} motion blur")).collect();
        let moved = match blurs.is_empty() {
            true => Moved::Not,
            false if told(self.p, &FS_2075, "no motion blur", "the motion blurs") => Moved::Astray,
            false => Moved::Blurred,
        };
        let mut steps = self.steps(mask, mask.given, moved, odd)?;
        for b in &blurs {
            say(self.p, &[b.as_bytes()]);
        }
        let mut found = None;
        if let Some([to, _]) = o.to.filter(|t| t[0] > 0.0) {
            found = Some(search::to_width(self, mask, &trend, odd, &mut steps, to)?);
        }
        // (measured before the volume makes room for the one that is saved)
        let measure = Measure::new(self, &trend, odd, &steps, found.as_mut());
        if let Some(name) = &o.out {
            say(self.p, &[b"Saving to ", name]);
            let within = mask.given && !o.save_unmasked;
            let mut steps = self.steps(mask, within, moved, odd)?;
            if let Some(f) = &found {
                // (before the motion blurs, which it follows where the smoothness is measured)
                let blurs = steps.list.iter().position(|s| matches!(s, Step::Motion(_)));
                let blurs = steps.list.split_off(blurs.unwrap_or(steps.list.len()));
                self.add_smoothing(&mut steps, mask, f.by / per_deviation(), within)?;
                steps.list.extend(blurs);
            }
            if steps.list.iter().any(|s| !matches!(s, Step::Motion(_))) {
                self.p.flush();
            }
            let trend = o.save_detrended.then_some(&trend);
            let values = numbers_mut(&mut self.m);
            course::in_place(values, self.grid, trend, &steps, odd, self.threads);
            for b in &blurs {
                say(self.p, &[b.as_bytes()]);
            }
            self.save(name)?;
        }
        report::told(self, masks, &steps, measure, found.as_ref())
    }
}

/// What becomes of the motion blurs.
#[derive(Clone, Copy, PartialEq)]
enum Moved {
    Not,
    /// FreeSurfer's without `--smooth-only`: each voxel the one that lies where the angle in voxels leads (FS-2075).
    Astray,
    Blurred,
}

/// The mask and what is told of it.
struct Masks {
    now: Mask,
    /// The voxels before the erosions.
    searched: usize,
    eroded: usize,
    threshold: f64,
}
