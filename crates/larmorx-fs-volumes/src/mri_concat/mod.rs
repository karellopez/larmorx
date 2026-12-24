// SPDX-License-Identifier: Apache-2.0
//! `mri_concat` (`specs/mri_concat.md`): the frames of several volumes in one, and what is made of each
//! voxel's frames: sums, means, extremes, differences of pairs, products with a matrix.
//!
//! [`options`] reads the command line, [`run`] follows FreeSurfer's order; [`frames`] holds the
//! reductions, which [`crate::series`] runs on blocks of voxels.

mod frames;
mod options;

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::{
    FS_480, FS_563, FS_564, FS_566, FS_1200, FS_1241, FS_1242, FS_1243, FS_1244, FS_1245, FS_1246,
    FS_1248, FS_1742, GLIBC_07,
};
use larmorx_core::math;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{add64, div64, mul64, narrow, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::series::{Reduction, change_frames, reduce};
use crate::text::doubles;
use crate::voxels::{Reading, change, like, store};
use frames::{
    AddToIndex, Autocorrelation, Combine, Conjunction, Cumulate, Cut, Every, Extreme, FirstNonZero,
    MaxIndex, Median, Normalize, NormalizeSeries, Pairs, Product, RootMeanSquare, Scale, Sort, Sum,
    Variance, Vote,
};
use options::Options;

const PROGRAM: &str = "mri_concat";
const USAGE: &[u8] = include_bytes!("usage.txt");
/// What `--help` says after the usage.
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash, and by an abort.
const CRASHED: Stop = Stop::Exit(139);
const ABORTED: Stop = Stop::Exit(134);

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    p.diag_init();
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    let o = options::parse(p, args)?;
    if let Some(what) = options::check(&o) {
        return Ok(error(p, what.as_bytes()));
    }
    run(p, o)
}

/// `ERROR: <what>`, exit status 1.
fn error(p: &mut Process, what: &[u8]) -> i32 {
    p.put_out(&[b"ERROR: ", what, b"\n"].concat());
    1
}

fn say(p: &mut Process, what: &str) {
    p.put_out(format!("{what}\n").as_bytes());
}

fn extent(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// A count of frames that an `int` holds: FreeSurfer's wraps (FS-1242).
fn frame_count(p: &mut Process, n: i64, what: &str) -> Result<i32, Stop> {
    if let Ok(n) = i32::try_from(n) {
        return Ok(n);
    }
    let reproduce = p.mode().reproduce();
    p.note(
        &FS_1242,
        if reproduce {
            "the count wrapped"
        } else {
            "an error"
        },
    );
    if reproduce {
        return Ok(n as i32);
    }
    Err(Stop::Exit(error(
        p,
        format!("{what} passes 2147483647 frames").as_bytes(),
    )))
}

/// What the headers of the inputs say (§3.3).
struct Checked {
    extent: [i32; 3],
    kind: i32,
    frames: i32,
}

fn header(p: &mut Process, name: &[u8]) -> Result<Mri, Stop> {
    match p.read_header(name, ftype::UNKNOWN)? {
        Some(m) => Ok(m),
        None => Err(Stop::Exit(error(p, &[b"reading ", name].concat()))),
    }
}

fn mismatch(p: &mut Process, first: &[u8], name: &[u8]) -> Stop {
    let text = [b"dimension mismatch between ", first, b" and ", name].concat();
    Stop::Exit(error(p, &text))
}

fn check_inputs(p: &mut Process, o: &Options) -> Result<Checked, Stop> {
    let first = &o.inputs[0];
    if o.no_check {
        say(p, "NOT Checking inputs, assuming nframestot = ninputs");
        let m = header(p, first)?;
        return Ok(Checked {
            extent: extent(&m),
            kind: m.kind,
            frames: o.inputs.len() as i32,
        });
    }
    say(p, "Checking inputs");
    let mut checked: Option<Checked> = None;
    let mut frames = 0i64;
    for (k, name) in o.inputs.iter().enumerate() {
        if o.debug {
            let head = format!("Checking {k:>2} ");
            p.put_out(&[head.as_bytes(), name, b"\n"].concat());
        }
        let m = header(p, name)?;
        let size = extent(&m);
        let known = checked.get_or_insert(Checked {
            extent: size,
            kind: m.kind,
            frames: 0,
        });
        if known.extent != size {
            return Err(mismatch(p, first, name));
        }
        known.kind = m.kind;
        frames += if o.frame.is_some_and(|f| f >= 0) {
            1
        } else {
            i64::from(m.nframes)
        };
    }
    let mut checked = checked.ok_or(Stop::Exit(1))?;
    checked.frames = frame_count(p, frames, "the inputs' count")?;
    Ok(checked)
}

/// `--gmean`: the mean of the groups, one group's frames after the other's: a row for each frame of a group.
fn group_means(p: &mut Process, o: &Options, frames: i32) -> Result<Option<Matrix>, Stop> {
    let groups = o.groups;
    let each = frames.wrapping_div(groups);
    say(
        p,
        &format!("Creating grouped mean matrix ngroups={groups}, nper={each}"),
    );
    if frames.wrapping_rem(groups) != 0 {
        let what = b"--gmean, Ng must be integer divisor of Ntotal";
        return Err(Stop::Exit(error(p, what)));
    }
    let Some(mut m) = p.matrix_alloc(each, frames, MATRIX_REAL)? else {
        return Err(Stop::Exit(1));
    };
    for c in 0..frames {
        m.set(c % each + 1, c + 1, narrow(div64(1.0, f64::from(groups))));
    }
    if o.debug {
        p.matrix_print(Some(false), Some(&m), 5);
    }
    Ok(Some(m))
}

/// The volume that the steps make, one after the other.
struct Work {
    m: Mri,
    threads: usize,
    /// The mask's voxels that are not below 0.5 (FS-1248 where it lies on another grid).
    mask: Option<Mask>,
}

/// Whether a mask takes a voxel: a value that is not below 0.5 (a NaN is not).
fn in_mask(v: f32) -> bool {
    v.partial_cmp(&0.5) != Some(std::cmp::Ordering::Less)
}

struct Mask {
    volume: Mri,
    taken: Option<Vec<bool>>,
}

impl Work {
    /// The frames reduced into a new volume of a type.
    fn into(
        &mut self,
        p: &mut Process,
        kind: i32,
        frames: i32,
        r: &impl Reduction,
    ) -> Result<(), Stop> {
        let mut out = like(p, &self.m, kind, frames)?;
        self.fill(p, &mut out, r)?;
        self.m = out;
        Ok(())
    }

    fn fill(&self, p: &mut Process, out: &mut Mri, r: &impl Reduction) -> Result<(), Stop> {
        reduce(p, &self.m, out, self.threads, r)
    }

    fn change(&mut self, p: &mut Process, r: &impl Reduction) -> Result<(), Stop> {
        change_frames(p, &mut self.m, self.threads, r)
    }

    /// The mask's voxels for the steps that use it.
    fn taken(&mut self, p: &mut Process) -> Result<Option<Vec<bool>>, Stop> {
        let Some(mask) = &mut self.mask else {
            return Ok(None);
        };
        if let Some(taken) = &mask.taken {
            return Ok(Some(taken.clone()));
        }
        let [w, h, d] = extent(&self.m);
        let count = self.m.vox_per_vol as usize;
        let mut taken = Vec::with_capacity(count);
        if extent(&mask.volume) == [w, h, d] {
            let from = Reading::of(p, &mask.volume, 0)?;
            let mut row = [0f32; 1024];
            for k in (0..count).step_by(1024) {
                let row = &mut row[..(count - k).min(1024)];
                from.read(k, row);
                taken.extend(row.iter().map(|&v| in_mask(v)));
            }
        } else {
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1248,
                if reproduce {
                    "read at the volume's voxels"
                } else {
                    "an error"
                },
            );
            if !reproduce {
                let what = b"--mask's dimensions differ from the volume's";
                return Err(Stop::Exit(error(p, what)));
            }
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        let v = p.mri_get_vox_val(&mask.volume, x, y, z, 0, 0)?;
                        taken.push(in_mask(v));
                    }
                }
            }
        }
        mask.taken = Some(taken.clone());
        Ok(Some(taken))
    }
}

/// The steps after the command line's checks.
fn run(p: &mut Process, mut o: Options) -> Result<i32, Stop> {
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut reader = Reader::default();
    let mut mask = None;
    if let Some(name) = &o.mask {
        p.put_out(&[b"Loading mask ", &name[..], b"\n"].concat());
        let volume = reader.read_named(p, name)?.ok_or(Stop::Exit(1))?;
        mask = Some(Mask {
            volume,
            taken: None,
        });
    }
    say(p, &format!("ninputs = {}", o.inputs.len()));
    let checked = check_inputs(p, &o)?;
    let frames = checked.frames;
    say(p, &format!("nframestot = {frames}"));
    if o.rms {
        if o.inputs.len() != 1 {
            let what = b"--rms supports only single input w/ multiple frames";
            return Ok(error(p, what));
        }
        if frames == 1 {
            return Ok(error(p, b"--rms input must have multiple frames"));
        }
    }
    if o.groups != 0 {
        o.matrix = group_means(p, &o, frames)?;
    }
    if let Some(m) = o.matrix.as_ref().filter(|m| m.cols != frames) {
        let reproduce = p.mode().reproduce();
        let said = if m.rows != m.cols {
            p.note(
                &FS_1246,
                if reproduce {
                    "the matrix's rows"
                } else {
                    "its columns"
                },
            );
            if reproduce { m.rows } else { m.cols }
        } else {
            m.cols
        };
        let text = format!("dimension mismatch between inputs ({frames}) and matrix ({said})");
        return Ok(error(p, text.as_bytes()));
    }
    let pair = o.pair();
    if pair.is_some() && frames % 2 != 0 {
        let what = b"--paired-xxx specified but there are an odd number of frames";
        return Ok(error(p, what));
    }
    if let Some(w) = o.weights.as_ref().filter(|w| w.rows != frames) {
        let text = format!(
            "dimension mismatch between inputs ({frames}) and FrameWeight ({})",
            w.rows
        );
        return Ok(error(p, text.as_bytes()));
    }
    say(p, "Allocing output");
    let kind = if o.keep_type {
        checked.kind
    } else {
        types::FLOAT
    };
    let [w, h, d] = checked.extent;
    let m = p.mri_alloc_sequence(w, h, d, kind, if o.rms { 1 } else { frames })?;
    say(p, "Done allocing");
    let mut work = Work { m, threads, mask };
    let mut colours = o.colours.take();
    if !o.rms {
        let of_first = load_all(p, &o, &mut reader, &mut work)?;
        colours = colours.or(of_first);
    }
    steps(p, &mut o, &mut work)?;
    if o.rms {
        say(p, "Computing RMS across input frames");
        rms(p, &o, &mut reader, &mut work)?;
    }
    work.m.ct = colours;
    let name = o.output.clone().unwrap_or_default();
    p.put_out(&[b"Writing to ", &name[..], b"\n"].concat());
    let status = p.mri_write(&mut work.m, &name, -1)?;
    if status != 0 {
        return Ok(exit_status(status));
    }
    if o.debug {
        p.print_rusage(b"mri_ca_label ");
    }
    if let Some(name) = &o.usage {
        p.write_rusage(b"", name);
    }
    Ok(0)
}

/// §3.11: the inputs' frames, one after the other; the first one's colour table.
fn load_all(
    p: &mut Process,
    o: &Options,
    reader: &mut Reader,
    work: &mut Work,
) -> Result<Option<larmorx_fs_core::mri::ctab::ColorTable>, Stop> {
    let mut colours = None;
    let mut next = 0;
    for (k, name) in o.inputs.iter().enumerate() {
        if o.debug {
            let head = format!("Loading {}th input ", k + 1);
            let base = p.fio_basename(Some(name), None).unwrap_or_default();
            p.put_out(&[head.as_bytes(), &base, b"\n"].concat());
        }
        let Some(mut m) = reader.read_named(p, name)? else {
            return Err(Stop::Exit(error(p, &[b"loading ", &name[..]].concat())));
        };
        let mut frames = 0..m.nframes;
        if let Some(f) = o.frame.filter(|f| *f >= 0) {
            say(p, &format!("Extracting frame {f}"));
            if f >= m.nframes {
                let text = format!("InFrameNo >= mritmp->nframes={}", m.nframes);
                return Err(Stop::Exit(error(p, text.as_bytes())));
            }
            frames = f..f + 1;
        }
        unfit(p, o, work, &m, name, next + frames.len() as i32)?;
        if k == 0 {
            p.mri_copy_header(&m, Some(&mut work.m))?;
            colours = m.ct.take();
        }
        let signs = [
            (o.signs.absolute, "Removing sign from input"),
            (o.signs.positive, "Setting input negatives to 0."),
            (o.signs.negative, "Setting input positives to 0."),
        ];
        for (_, said) in signs.iter().filter(|s| s.0 && o.debug) {
            say(p, said);
        }
        let same_grid = extent(&m) == extent(&work.m);
        for f in frames {
            let weight = o.weights.as_ref().map(|w| {
                if next < w.rows {
                    widen(w.at(next + 1, 1))
                } else {
                    0.0
                }
            });
            if same_grid && next < work.m.nframes {
                copy_frame(p, o, work, (&m, f), next, weight)?;
            } else {
                copy_outside(p, o, work, (&m, f), next, weight)?;
            }
            next += 1;
        }
    }
    Ok(colours)
}

/// FS-1241: with `--no-check`, an input that does not fit the output.
fn unfit(
    p: &mut Process,
    o: &Options,
    work: &Work,
    m: &Mri,
    name: &[u8],
    frames: i32,
) -> Result<(), Stop> {
    let same = extent(m) == extent(&work.m);
    if same && frames <= work.m.nframes {
        return Ok(());
    }
    let reproduce = p.mode().reproduce();
    p.note(
        &FS_1241,
        if reproduce {
            "read and written past the volumes"
        } else {
            "an error"
        },
    );
    if reproduce {
        if o.weights.as_ref().is_some_and(|w| frames > w.rows) {
            p.note(&FS_1243, "a weight of 0");
        }
        return Ok(());
    }
    if !same {
        return Err(mismatch(p, &o.inputs[0], name));
    }
    let text = [name, b" has more frames than counted"].concat();
    Err(Stop::Exit(error(p, &text)))
}

/// A value of an input as the output takes it: its sign first, then its weight.
fn taken(o: &Options, weight: Option<f64>, v: f32) -> f32 {
    let v = if o.signs.absolute {
        v.abs()
    } else if o.signs.positive && v < 0.0 || o.signs.negative && v > 0.0 {
        0.0
    } else {
        v
    };
    weight.map_or(v, |w| narrow(mul64(widen(v), w)))
}

fn copy_frame(
    p: &mut Process,
    o: &Options,
    work: &mut Work,
    (m, f): (&Mri, i32),
    next: i32,
    weight: Option<f64>,
) -> Result<(), Stop> {
    let from = Reading::of(p, m, f)?;
    let changed = weight.is_some() || o.signs != options::Signs::default();
    store(
        p,
        &mut work.m,
        next,
        (work.threads, 4096),
        || (),
        |(), k, to| {
            from.read(k, to);
            if changed {
                to.iter_mut().for_each(|v| *v = taken(o, weight, *v));
            }
        },
    )
}

/// [`copy_frame`] past a volume, as FreeSurfer's accesses give it.
fn copy_outside(
    p: &mut Process,
    o: &Options,
    work: &mut Work,
    (m, f): (&Mri, i32),
    next: i32,
    weight: Option<f64>,
) -> Result<(), Stop> {
    let [w, h, d] = extent(&work.m);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let v = p.mri_get_vox_val(m, x, y, z, f, 0)?;
                let v = taken(o, weight, v);
                p.mri_set_vox_val(&mut work.m, x, y, z, next, v, 0)?;
            }
        }
    }
    Ok(())
}

/// The covariance's degrees of freedom at a lag, or its error (`fMRIcovariance`, FS-564).
fn freedom(p: &mut Process, frames: i32, adjust: i32, lag: i32) -> Result<f64, Stop> {
    let adjust = if adjust < 0 { 1 } else { adjust };
    let failed = |p: &mut Process, text: String| {
        p.put_out(text.as_bytes());
        p.note(&FS_564, "an error");
        p.error_exit(
            codes::BAD_PARM,
            b"mri_concat: no covariance (FreeSurfer crashes here)\n",
        )?;
        Ok(1.0)
    };
    if lag >= frames {
        return failed(
            p,
            format!("ERROR: fMRIcovariance: Lag out of bound {lag} \n"),
        );
    }
    let whole = crate::input::to_int(p, widen(frames as f32 - adjust as f32));
    let left = whole.wrapping_sub(lag);
    if left <= 0 {
        let text =
            format!("ERROR: fMRIcovariance: DOFLag = {left} <= 0 (DOF={whole}, Lag={lag})\n");
        return failed(p, text);
    }
    Ok(f64::from(left))
}

/// §4: the steps from `--combine` to the prune mask.
fn steps(p: &mut Process, o: &mut Options, work: &mut Work) -> Result<(), Stop> {
    const FLOAT: i32 = types::FLOAT;
    let kind = work.m.kind;
    if o.combine {
        work.into(p, FLOAT, 1, &Combine)?;
    }
    let mut prune = None;
    if o.prune {
        say(p, "Computing prune mask ");
        let mut mask = like(p, &work.m, FLOAT, 1)?;
        work.fill(p, &mut mask, &Every)?;
        let from = Reading::of(p, &mask, 0)?;
        let count = mask.vox_per_vol as usize;
        let on: Vec<bool> = (0..count).map(|k| from.at(k) != 0.0).collect();
        let found = on.iter().filter(|&&on| on).count();
        say(p, &format!("Found {found} voxels in prune mask"));
        prune = Some(on);
    }
    if o.by_mean {
        say(p, "Normalizing by mean across frames");
        work.change(p, &Normalize::ByMean)?;
    }
    if o.by_first {
        say(p, "Normalizing by first across frames");
        work.change(p, &Normalize::ByFirst)?;
    }
    if o.asl {
        say(p, "Computing ASL matrix matrix");
        o.matrix = label_differences(p, work.m.nframes)?;
    }
    if let Some(m) = &o.matrix {
        say(p, "Multiplying by matrix");
        product(p, work, m)?;
    }
    if let Some(pair) = o.pair() {
        say(p, "Combining pairs");
        if work.m.nframes % 2 != 0 {
            // (the steps before left them)
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1742,
                if reproduce {
                    "FreeSurfer's crash"
                } else {
                    "an error"
                },
            );
            if reproduce {
                return Err(CRASHED);
            }
            let what = b"--paired-xxx specified but there are an odd number of frames";
            return Err(Stop::Exit(error(p, what)));
        }
        work.into(p, kind, work.m.nframes / 2, &Pairs(pair))?;
    }
    let frames = work.m.nframes;
    say(p, &format!("nframes = {frames}"));
    let mut add = o.add;
    if o.bonferroni {
        let log = logarithm(p, f64::from(frames));
        add = Some(-log);
    }
    if o.mean {
        say(p, "Computing mean across frames");
        let over = Some(f64::from(work.m.nframes));
        work.into(p, FLOAT, 1, &Sum { over })?;
    }
    if o.median {
        say(p, "Computing median across frames");
        work.into(p, FLOAT, 1, &Median)?;
    }
    if o.mean2 {
        say(p, "Computing mean2 = sum/(nframes^2)");
        work.into(p, FLOAT, 1, &Sum { over: None })?;
        let square = i64::from(frames) * i64::from(frames);
        let square = frame_count(p, square, "--mean-div-n's count")?;
        let by = div64(1.0, f64::from(square));
        work.change(p, &Scale { by, add: false })?;
    }
    if o.sum {
        say(p, "Computing sum across frames");
        work.into(p, FLOAT, 1, &Sum { over: None })?;
    }
    if o.series {
        say(p, "Normalizing across frames");
        let n = work.m.nframes;
        let over = freedom(p, n, -1, 0)?;
        work.into(p, FLOAT, n, &NormalizeSeries { over })?;
    }
    if let Some(adjust) = o.autocorrelation {
        let n = work.m.nframes;
        say(
            p,
            &format!("Computing temoral AR1 {}", n.wrapping_sub(adjust)),
        );
        let over = [freedom(p, n, adjust, 0)?, freedom(p, n, adjust, 1)?];
        let (remove_mean, reproduce) = (adjust < 0, p.mode().reproduce());
        let r = |reproduce| Autocorrelation {
            remove_mean,
            over,
            reproduce,
        };
        let mut out = like(p, &work.m, FLOAT, 1)?;
        work.fill(p, &mut out, &r(true))?;
        if !Reading::of(p, &out, 0)?.all_of(work.threads, f32::is_finite) {
            let theirs = "a variance of 0 divided by";
            p.note(
                &FS_563,
                if reproduce {
                    theirs
                } else {
                    "0 where the variance is 0"
                },
            );
            work.fill(p, &mut out, &r(reproduce))?;
        }
        work.m = out;
    }
    if o.std || o.var {
        say(p, "Computing std/var across frames");
        let n = work.m.nframes;
        if n < 2 {
            return Err(Stop::Exit(error(p, b"cannot compute std from one frame")));
        }
        let over = freedom(p, n, -1, 0)?;
        work.into(p, FLOAT, 1, &Variance { over, root: o.std })?;
    }
    if o.max {
        say(p, "Computing max across all frames ");
        let kind = work.m.kind;
        work.into(p, kind, 1, &Extreme { largest: true })?;
    }
    if o.max_index {
        say(p, "Computing max index across all frames ");
        let prune = o.max_index_prune;
        if prune {
            say(p, "Pruning max index");
        }
        work.into(p, types::INT, 1, &MaxIndex { prune })?;
        if let Some(k) = o.max_index_add {
            say(p, &format!("Adding {k} to index"));
            work.change(p, &AddToIndex(k))?;
        }
    }
    if o.conjunction {
        say(p, "Computing conjunction across all frames ");
        work.into(p, FLOAT, 1, &Conjunction)?;
    }
    if o.min {
        say(p, "Computing min across all frames ");
        let kind = work.m.kind;
        work.into(p, kind, 1, &Extreme { largest: false })?;
    }
    masked_steps(p, o, work)?;
    if let Some(by) = o.multiply {
        p.put_out(&doubles("Multiplying by %f\n", &[by]));
        work.change(p, &Scale { by, add: false })?;
    }
    if let Some(by) = add {
        p.put_out(&doubles("Adding %f\n", &[by]));
        work.change(p, &Scale { by, add: true })?;
    }
    if o.cumulate {
        say(p, "Computing cumulative sum");
        let taken = work.taken(p)?;
        work.change(p, &Cumulate(taken.as_deref()))?;
    }
    if o.correlation {
        let n = work.m.nframes;
        say(p, &format!("Computing spatial correlation matrix ({n})"));
        work.m = correlation(p, &work.m)?;
    }
    if o.components {
        say(p, "Computing PCA");
        components(p, o, work)?;
    }
    if o.repeat > 0 {
        repeat(p, o.repeat, work)?;
    }
    if let Some(on) = prune {
        say(p, "Applying prune mask ");
        work.change(p, &Cut(&on))?;
    }
    Ok(())
}

/// §4.15: the steps that look at the mask.
fn masked_steps(p: &mut Process, o: &Options, work: &mut Work) -> Result<(), Stop> {
    if o.sort {
        say(p, "Sorting ");
        let taken = work.taken(p)?;
        let mask = taken.as_deref();
        let (kind, frames) = (work.m.kind, work.m.nframes);
        work.into(p, kind, frames, &Sort { mask, keep: false })?;
    }
    if o.vote {
        say(p, "Voting ");
        say(p, "MRIvote: sorting");
        say(p, "MRIvote: done sorting");
        let taken = work.taken(p)?;
        let met = AtomicBool::new(false);
        let vote = Vote {
            mask: taken.as_deref(),
            exclude: o.vote_without_0,
            last: p.mode().reproduce(),
            met: &met,
        };
        let kind = work.m.kind;
        work.into(p, kind, 2, &vote)?;
        if met.load(Ordering::Relaxed) {
            let theirs = "the last value counts although it is 0";
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_480,
                if reproduce {
                    theirs
                } else {
                    "0 left out where it is the last value too"
                },
            );
        }
    }
    if o.first_non_zero {
        say(p, "FirstNonZero ");
        let taken = work.taken(p)?;
        let kind = work.m.kind;
        work.into(p, kind, 1, &FirstNonZero(taken.as_deref()))?;
    }
    Ok(())
}

/// The logarithm of the frames for `--max-bonfcor`: the C library's with `reproduce` (GLIBC-07).
fn logarithm(p: &mut Process, frames: f64) -> f64 {
    let (exact, theirs) = (math::log10(frames), math::log10_glibc(frames));
    if exact.to_bits() == theirs.to_bits() {
        return exact;
    }
    let reproduce = p.mode().reproduce();
    p.note(
        &GLIBC_07,
        if reproduce {
            "the C library's log10"
        } else {
            "the logarithm rounded correctly"
        },
    );
    if reproduce { theirs } else { exact }
}

/// `fMRImatrixMultiply`: the frames times a matrix.
fn product(p: &mut Process, work: &mut Work, m: &Matrix) -> Result<(), Stop> {
    let what = if work.m.nframes != m.cols {
        "input dimension mismatch"
    } else if work.m.kind != types::FLOAT {
        "input is not MRI_FLOAT"
    } else {
        return work.into(p, types::FLOAT, m.rows, &Product(m));
    };
    let text = format!("fMRImatrixMultiply: {what}");
    Err(Stop::Exit(error(p, text.as_bytes())))
}

/// `ASLinterpMatrix`: each control frame less the label frames around it.
fn label_differences(p: &mut Process, frames: i32) -> Result<Option<Matrix>, Stop> {
    let rows = (f64::from(frames) / 2.0).ceil() as i32;
    let Some(mut m) = p.matrix_alloc(rows, frames, MATRIX_REAL)? else {
        return Ok(None);
    };
    m.set(1, 1, 1.0);
    if frames == 1 {
        p.note(&FS_566, "one frame has no other to take off");
        return Ok(Some(m));
    }
    m.set(1, 2, -1.0);
    for r in 2..=rows {
        m.set(r, 2 * r - 1, 1.0);
        if frames % 2 == 1 && r == rows {
            m.set(r, 2 * r - 2, -1.0);
        } else {
            m.set(r, 2 * r - 2, -0.5);
            m.set(r, 2 * r, -0.5);
        }
    }
    Ok(Some(m))
}

/// `fMRIspatialCorMatrix`: the correlation of every voxel's frames with every other's, a frame for each.
fn correlation(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    const NAME: &str = "fMRIspatialCorMatrix";
    let count = m.vox_per_vol as i32;
    say(p, &format!("{NAME}: creating matrix"));
    let Some(mut all) = p.matrix_alloc(m.nframes, count, MATRIX_REAL)? else {
        return Err(Stop::Exit(1));
    };
    for f in 0..m.nframes {
        let from = Reading::of(p, m, f)?;
        for k in 0..count {
            all.set(f + 1, k + 1, from.at(k as usize));
        }
    }
    say(p, &format!("{NAME}: demeaing"));
    for c in 1..=count {
        let sum = (1..=m.nframes).fold(0.0, |s, r| add64(s, widen(all.at(r, c))));
        let mean = div64(sum, f64::from(m.nframes));
        for r in 1..=m.nframes {
            let v = narrow(sub64(widen(all.at(r, c)), mean));
            all.set(r, c, v);
        }
    }
    let new = |r: Returned<Matrix>| match r {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    };
    say(p, &format!("{NAME}: normalizing"));
    let all = new(p.matrix_normalize_col(&all, None, None)?)?;
    say(p, &format!("{NAME}: creating matrix transpose"));
    let across = new(p.matrix_transpose(&all, None)?)?;
    say(p, &format!("{NAME}: multiplying"));
    let product = new(p.matrix_multiply_d(Some(&across), Some(&all), None)?)?;
    say(p, &format!("{NAME}: allocating SCM"));
    let [w, h, d] = extent(m);
    let mut out = p.mri_alloc_sequence(w, h, d, types::FLOAT, count)?;
    say(p, &format!("{NAME}: filling SCM"));
    for f in 0..count {
        change(p, &mut out, f, 1, |k, to| {
            for (k, v) in (k as i32 + 1..).zip(to) {
                *v = product.at(f + 1, k);
            }
        })?;
    }
    Ok(out)
}

/// `--pca`: the principal components, their weights and variances in two files beside the output.
fn components(p: &mut Process, o: &Options, work: &mut Work) -> Result<(), Stop> {
    let mut mask = None;
    if let Some(name) = &o.components_mask {
        p.put_out(&[b"  PCA Mask ", &name[..], b"\n"].concat());
        let read = Reader::default().read_named(p, name)?;
        mask = Some(read.ok_or(Stop::Exit(1))?);
    }
    let (_, Some((u, s, v))) = p.mri_pca(&work.m, mask.as_ref())? else {
        return Err(Stop::Exit(1));
    };
    let name = o.output.clone().unwrap_or_default();
    let reproduce = p.mode().reproduce();
    let stem = p.id_stem_from_name(&name).unwrap_or_else(|| {
        p.note(
            &FS_1245,
            if reproduce {
                "(null)"
            } else {
                "the output's name"
            },
        );
        if reproduce {
            b"(null)".to_vec()
        } else {
            name.clone()
        }
    });
    let files = [&b".u.mtx"[..], b".stats.dat"].map(|end| [&stem[..], end].concat());
    for (k, file) in files.iter().enumerate() {
        if file.len() >= 2000 {
            p.note(
                &FS_1244,
                if reproduce {
                    "FreeSurfer's abort"
                } else {
                    "the whole name"
                },
            );
            if reproduce {
                p.put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(ABORTED);
            }
        }
        if k == 0 {
            p.matrix_write_txt(file, &u);
        } else {
            p.write_pca_stats(file, &s);
        }
    }
    work.m = v;
    Ok(())
}

/// `--rep`: the frames so many times in turn.
fn repeat(p: &mut Process, times: i32, work: &mut Work) -> Result<(), Stop> {
    say(p, &format!("NReplications {times}"));
    let frames = i64::from(work.m.nframes) * i64::from(times);
    let frames = frame_count(p, frames, "--rep's count")?;
    let mut out = like(p, &work.m, work.m.kind, frames)?;
    say(p, "Done allocing");
    if let (Some(to), Some(from)) = (out.voxels.as_deref_mut(), work.m.voxels.as_deref()) {
        for part in to.chunks_mut(from.len().max(1)) {
            part.copy_from_slice(&from[..part.len()]);
        }
    }
    work.m = out;
    Ok(())
}

/// `--rms`: the root mean square of the input's frames (FS-1200 where its voxels cannot be read).
fn rms(p: &mut Process, o: &Options, reader: &mut Reader, work: &mut Work) -> Result<(), Stop> {
    let Some(m) = reader.read_named(p, &o.inputs[0])? else {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1200,
            if reproduce {
                "FreeSurfer's crash"
            } else {
                "an error"
            },
        );
        return Err(if reproduce { CRASHED } else { Stop::Exit(1) });
    };
    p.mri_copy_header(&m, Some(&mut work.m))?;
    let fits = work.m.nframes == 1 && extent(&m) == extent(&work.m);
    if work.m.kind == types::FLOAT && fits {
        return reduce(p, &m, &mut work.m, work.threads, &RootMeanSquare);
    }
    p.mri_rms(&m, &mut work.m)
}
