// SPDX-License-Identifier: Apache-2.0
//! The measurement (spec §4), what is told of it, and the files (spec §5).

use larmorx_core::defects::{FS_2078, FS_2232};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add64, div64, mul64, narrow, sqrt64, sub64, widen};
use larmorx_fs_core::{Process, Stop, system};

use super::course::{Series, Steps, Trend};
use super::grid::{get, numbers, numbers_mut};
use super::likeness::{Centres, Sums, means, width};
use super::search::Found;
use super::{Masks, Run, options::Options, six};
use crate::speech::{CRASHED, number, refuse, say, told as noted};

/// The correlations of a series' voxels with their neighbours.
pub(super) struct Look {
    pub centres: Centres,
    /// Each centre's, along each axis the voxel before it and the one after it.
    pub six: Vec<[f32; 6]>,
    pub hit: usize,
    sizes: [f32; 3],
}

/// The widths (mm).
pub(super) struct Width {
    pub means: [f64; 3],
    pub axes: [f64; 3],
    /// Their root mean square.
    pub whole: f64,
}

impl Look {
    pub fn new(run: &Run, steps: &Steps, apart: usize) -> Look {
        let centres = Centres::surrounded(steps.part.n, &steps.inside, apart);
        let g = &run.m.geom;
        Look {
            six: vec![[0.0; 6]; centres.list.len()],
            centres,
            hit: 0,
            sizes: [g.xsize, g.ysize, g.zsize],
        }
    }

    /// Measures the series; a voxel without a signal keeps the correlations it had.
    pub fn measure(&mut self, run: &Run, trend: &Trend, odd: bool, steps: &Steps) {
        let series = series(run, trend, odd);
        let odd = series.is_odd();
        let mut sums = Sums::new(&self.centres, odd);
        series.stream(steps, run.threads, |frames| {
            sums.add(&self.centres, frames, odd, run.threads);
        });
        self.hit = sums.correlations(&self.centres, &mut self.six, run.threads);
    }

    /// How many voxels were measured.
    pub fn told(&self, run: &mut Run) {
        let text = match self.hit {
            0 => {
                "fMRIspatialAR1(): hit 0 voxels\nWARNING: no voxels in AR1 computation".to_string()
            }
            n => format!("fMRIspatialAR1(): hit {n} voxels"),
        };
        say(run.p, &[text.as_bytes()]);
    }

    pub fn width(&self) -> Width {
        let means = means(&self.centres, &self.six);
        let axes: [f64; 3] = std::array::from_fn(|k| width(means[k], self.sizes[k]));
        let squares = axes.iter().fold(0.0, |s, &a| add64(s, mul64(a, a)));
        Width {
            means,
            axes,
            whole: sqrt64(div64(squares, 3.0)),
        }
    }
}

/// The volume as it is measured.
fn series<'a>(run: &'a Run, trend: &'a Trend, odd: bool) -> Series<'a> {
    Series {
        values: numbers(&run.m),
        grid: run.grid,
        frames: run.m.nframes.max(0) as usize,
        trend: Some(trend),
        odd,
    }
}

/// All that is measured, before the volume is changed.
pub(super) struct Measure {
    look: Look,
    /// `--arN`'s volume.
    far: Option<Vec<f32>>,
    /// `--ar2`'s means; none where the volume has one frame.
    two_apart: Option<Option<[f64; 3]>>,
}

impl Measure {
    pub fn new(
        run: &Run,
        trend: &Trend,
        odd: bool,
        steps: &Steps,
        found: Option<&mut Found>,
    ) -> Measure {
        let o = run.o;
        let far = o.far.as_ref().map(|(n, _)| far(run, trend, odd, steps, *n));
        // (the search's last measurement is this one, but for voxels without a signal, which keep an earlier trial's there)
        let last = found.and_then(|f| f.look.take());
        let look = match last.filter(|l| l.hit == l.six.len()) {
            Some(look) => look,
            None => {
                let mut look = Look::new(run, steps, 1);
                look.measure(run, trend, odd, steps);
                look
            }
        };
        Measure {
            look,
            far,
            two_apart: o.two_apart.then(|| two_apart(run, trend, odd, steps)),
        }
    }
}

/// `--arN`: for every voxel off the faces, in the mask and with a signal, 1 and then the mean correlation with its neighbours 1, 2, ...
/// voxels away along the axes.
fn far(run: &Run, trend: &Trend, odd: bool, steps: &Steps, n: i32) -> Vec<f32> {
    let voxels: usize = run.grid.iter().product();
    let n = n.max(0) as usize;
    let mut out = vec![0f32; voxels * (n + 1)];
    let series = series(run, trend, odd);
    let odd = series.is_odd();
    let part = &steps.part;
    let off = part.off_faces();
    let mut asked = off;
    for (a, i) in asked.iter_mut().zip(&steps.inside) {
        *a &= i;
    }
    let place: Vec<usize> = part.rows().flat_map(|r| r..r + part.n[0]).collect();
    // (some distances at a time: their sums together are no larger than the series)
    let group = (series.frames / 8).clamp(1, 16);
    let every: Vec<usize> = (0..=n).collect();
    for some in every.chunks(group) {
        let mut sums: Vec<(Centres, Sums)> = some
            .iter()
            .map(|&l| {
                let c = Centres::these(part.n, &asked, l);
                let s = Sums::new(&c, odd);
                (c, s)
            })
            .collect();
        series.stream(steps, run.threads, |frames| {
            for (c, s) in &mut sums {
                s.add(c, frames, odd, run.threads);
            }
        });
        for (&l, (c, s)) in some.iter().zip(&sums) {
            let frame = &mut out[l * voxels..][..voxels];
            for (k, &i) in c.list.iter().enumerate() {
                let i = i as usize;
                if !s.has_signal(i) {
                    continue;
                }
                if l == 0 {
                    frame[place[i]] = 1.0;
                    continue;
                }
                let (mut sum, mut count) = (0f64, 0.0);
                for f in 0..6 {
                    let (axis, after) = (f / 2, f % 2 == 1);
                    let j = c.neighbour(i, axis, after);
                    if let Some(j) = j.filter(|&j| asked[j] && s.has_signal(j)) {
                        sum = add64(sum, s.correlation(k, i, axis, after, j));
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    frame[place[i]] = narrow(div64(sum, count));
                }
            }
        }
    }
    out
}

/// `--ar2`: the mean correlations two voxels apart, by the variances.
fn two_apart(run: &Run, trend: &Trend, odd: bool, steps: &Steps) -> Option<[f64; 3]> {
    let series = series(run, trend, odd);
    if series.frames < 2 {
        return None;
    }
    let odd = series.is_odd();
    let frames = series.frames as f64;
    let mut look = Look::new(run, steps, 2);
    let mut sums = Sums::new(&look.centres, odd);
    let mut mean = vec![0f64; steps.part.voxels()];
    series.stream(steps, run.threads, |boxes| {
        sums.add(&look.centres, boxes, odd, run.threads);
        for v in boxes {
            for (m, v) in mean.iter_mut().zip(v) {
                *m = add64(*m, widen(get(v)));
            }
        }
    });
    let mean: Vec<f64> = mean
        .iter()
        .map(|m| widen(narrow(div64(*m, frames))))
        .collect();
    let mut squares = vec![0f64; mean.len()];
    series.stream(steps, run.threads, |boxes| {
        for v in boxes {
            for ((s, &m), v) in squares.iter_mut().zip(&mean).zip(v) {
                let d = sub64(widen(get(v)), m);
                *s = add64(*s, mul64(d, d));
            }
        }
    });
    let variances = squares.iter().map(|s| narrow(div64(*s, frames - 1.0)));
    sums.by_variances(variances.collect(), frames - 1.0);
    look.hit = sums.correlations(&look.centres, &mut look.six, run.threads);
    Some(means(&look.centres, &look.six))
}

/// What is told and written after the smoothings: the program's end.
pub(super) fn told(
    run: &mut Run,
    masks: &Masks,
    steps: &Steps,
    measure: Measure,
    found: Option<&Found>,
) -> Result<i32, Stop> {
    let o = run.o;
    let Measure {
        look,
        far,
        two_apart,
    } = measure;
    if let (Some(values), Some((n, name))) = (far, &o.far) {
        let text = format!("Computing spatial ARN {n} in volume.\nN={n}");
        say(run.p, &[text.as_bytes()]);
        let frames = values.len() / run.grid.iter().product::<usize>().max(1);
        save(run, frames, name, |to| {
            for (to, v) in to.iter_mut().zip(&values) {
                *to = v.to_le_bytes();
            }
        })?;
    }
    say(run.p, &[b"Computing spatial AR1 in volume."]);
    look.told(run);
    let w = look.width();
    let three = |v: &[f64; 3], by: &[u8]| v.map(six).join(by);
    say(run.p, &[b"ar1mn = (", &three(&w.means, b","), b")"]);
    let names = ["colfwhm  ", "rowfwhm  ", "slicefwhm"];
    for (name, &v) in names.iter().zip(&w.axes) {
        say(run.p, &[name.as_bytes(), b" = ", &six(v)]);
    }
    let volume = mul64(mul64(w.axes[0], w.axes[1]), w.axes[2]);
    let space = masks.searched as f64 * run.seen.voxel;
    let count = div64(space, volume);
    let per = div64(volume, run.seen.voxel);
    say(run.p, &[b"outfwhm = ", &six(w.whole)]);
    say(run.p, &[b"reselvolume ", &six(volume)]);
    say(run.p, &[b"nresels ", &six(count)]);
    say(run.p, &[b"nvoxperresel ", &six(per)]);
    if let Some(name) = &o.widths_file {
        widths(run, name, &w.axes)?;
    }
    let voxels: usize = run.grid.iter().product();
    let place: Vec<usize> = steps
        .part
        .rows()
        .flat_map(|r| r..r + steps.part.n[0])
        .collect();
    // each centre's numbers in a volume of `N` frames
    let scatter = |to: &mut [[u8; 4]], frame: usize, of: &dyn Fn(usize) -> f32| {
        for (k, &i) in look.centres.list.iter().enumerate() {
            to[frame * voxels + place[i as usize]] = of(k).to_le_bytes();
        }
    };
    let red = |k: usize, axis: usize| -> f32 {
        let s = &look.six[k];
        if s[0] == 0.0 {
            return 0.0;
        }
        narrow(div64(
            add64(widen(s[2 * axis]), widen(s[2 * axis + 1])),
            2.0,
        ))
    };
    if let Some(name) = &o.likeness_axes {
        save(run, 3, name, |to| {
            for f in 0..3 {
                scatter(to, f, &|k| red(k, f));
            }
        })?;
    }
    if o.map.is_some() || o.map_means_file.is_some() {
        let sizes = look.sizes;
        let of = |k: usize, axis: usize| narrow(width(widen(red(k, axis)), sizes[axis]));
        if let Some(name) = &o.map {
            save(run, 3, name, |to| {
                for f in 0..3 {
                    scatter(to, f, &|k| of(k, f));
                }
            })?;
        }
        let (mut sums, mut n) = ([0f64; 3], 0.0);
        for k in look.centres.columns_first() {
            if of(k, 0) != 0.0 {
                n += 1.0;
                for (axis, s) in sums.iter_mut().enumerate() {
                    *s = add64(widen(of(k, axis)), *s);
                }
            }
        }
        let means = sums.map(|s| div64(s, n));
        for (name, &v) in names.iter().zip(&means) {
            say(run.p, &[b"v", name.as_bytes(), b" = ", &six(v)]);
        }
        if let Some(name) = &o.map_means_file {
            widths(run, name, &means)?;
        }
    }
    if let Some(two) = two_apart {
        two_told(run, two)?;
    }
    if let Some(name) = &o.likeness {
        save(run, 6, name, |to| {
            for f in 0..6 {
                scatter(to, f, &|k| look.six[k][f]);
            }
        })?;
    }
    if let Some(name) = &o.summary {
        let mut t = head(run.p, o);
        let g = &run.m.geom;
        let known = Known {
            frames: run.m.nframes,
            seed: run.seen.seed,
            voxel: run.seen.voxel,
            sizes: [g.xsize, g.ysize, g.zsize],
            searched: masks.searched,
            eroded: masks.eroded,
            threshold: masks.threshold,
        };
        settings(&mut t, o, &known, found);
        t.extend_from_slice(
            &[
                b"ar1mn  ",
                &three(&w.means, b" ")[..],
                b"
",
            ]
            .concat(),
        );
        for (what, v) in [
            ("colfwhm_mm      ", w.axes[0]),
            ("rowfwhm_mm      ", w.axes[1]),
            ("slicefwhm_mm    ", w.axes[2]),
            ("outfwhm_mm      ", w.whole),
            ("reselvolume_mm3 ", volume),
            ("nresels         ", count),
            ("nvox_per_resel  ", per),
        ] {
            t.extend_from_slice(&[what.as_bytes(), &six(v), b"\n"].concat());
        }
        run.text_file(name, &t)?;
    }
    if let Some(name) = &o.width_file {
        run.text_file(name, &[&six(w.whole)[..], b"\n"].concat())?;
    }
    say(run.p, &[b"mri_fwhm done"]);
    Ok(0)
}

/// `--ar2`'s lines.
fn two_told(run: &mut Run, means: Option<[f64; 3]>) -> Result<(), Stop> {
    say(run.p, &[b"Computing spatial AR2 in volume."]);
    if means.is_none() {
        // (a volume without a voxel two from every face never asks for the variances that are not there)
        let asked = run.grid.iter().all(|&n| n > 4);
        let text = b"ERROR: fMRIcovariance: DOFLag = 0 <= 0 (DOF=0, Lag=0)";
        say(run.p, &[text]);
        let reproduced = if asked { "a crash" } else { "an error's words" };
        if !noted(run.p, &FS_2232, reproduced, "an error") {
            return Err(Stop::Exit(1));
        }
        if asked {
            return Err(CRASHED);
        }
        run.p
            .error_printf(codes::BAD_PARM, b"MRIfree: null pointer\n");
    }
    // (0 / 0 of an x86-64 processor)
    let none = [div64(0.0, 0.0); 3];
    let means = means.unwrap_or(none).map(six).join(&b","[..]);
    say(run.p, &[b"ar2mn = (", &means, b")"]);
    Ok(())
}

/// A volume on the input's grid, filled and written.
fn save(
    run: &mut Run,
    frames: usize,
    name: &[u8],
    fill: impl FnOnce(&mut [[u8; 4]]),
) -> Result<(), Stop> {
    let g = &run.m.geom;
    let (w, h, d) = (g.width, g.height, g.depth);
    let mut m: Mri = run
        .p
        .mri_alloc_sequence(w, h, d, types::FLOAT, frames as i32)?;
    run.p.mri_copy_header(&run.m, Some(&mut m))?;
    fill(numbers_mut(&mut m));
    run.write(&mut m, name)
}

/// Three widths in a file.
fn widths(run: &mut Run, name: &[u8], v: &[f64; 3]) -> Result<(), Stop> {
    let text = v.map(|v| sprintf_f64(b"%8.4f", v)).join(&b" "[..]);
    let path = larmorx_fs_core::files::path_of(name);
    if std::fs::write(path, [&text[..], b"\n"].concat()).is_ok() {
        return Ok(());
    }
    if noted(run.p, &FS_2078, "a crash", "an error") {
        return Err(CRASHED);
    }
    Err(refuse(run.p, &[b"ERROR: opening ", name]))
}

/// What the report says of the program and the machine.
fn head(p: &mut Process, o: &Options) -> Vec<u8> {
    let mut t = b"\n8.2.0\n".to_vec();
    let program = o.said.split(|&c| c == b' ').next().unwrap_or_default();
    let name = |v: Option<&[u8]>| v.unwrap_or(b"(null)").to_vec();
    let host = system::host_name().unwrap_or_default();
    for part in [
        &[program][..],
        &[b"FREESURFER_HOME ", &name(p.env.get("FREESURFER_HOME"))],
        &[
            b"cwd       ",
            &system::working_directory().unwrap_or_default(),
        ],
        &[b"cmdline   ", &o.said, b" "],
        &[b"timestamp ", &p.cur_time_stamp()],
        &[b"sysname   ", &system::system_name()],
        &[b"hostname  ", &host],
        &[b"machine   ", &system::machine_type()],
        &[b"user      ", &p.user_name()],
    ] {
        t.extend_from_slice(&part.concat());
        t.push(b'\n');
    }
    t
}

/// What the program knows of the input and the mask when it tells its settings.
#[derive(Default)]
struct Known {
    frames: i32,
    seed: i64,
    /// A voxel's volume and size (mm³, mm).
    voxel: f64,
    sizes: [f32; 3],
    searched: usize,
    eroded: usize,
    threshold: f64,
}

/// `--debug`: the settings before anything is read.
pub(super) fn settings_told(p: &mut Process, o: &Options) {
    let mut t = head(p, o);
    let known = Known {
        frames: o.made_frames,
        seed: o.seed,
        threshold: o.mask_threshold,
        ..Known::default()
    };
    settings(&mut t, o, &known, None);
    p.put_out(&t);
}

/// The settings, and the numbers of the search and the mask.
fn settings(t: &mut Vec<u8>, o: &Options, known: &Known, found: Option<&Found>) {
    let mut add = |what: &str, v: &[u8]| {
        t.extend_from_slice(&[what.as_bytes(), v, b"\n"].concat());
    };
    let whole = |v: i64| v.to_string().into_bytes();
    let flag = |v: bool| vec![b'0' + u8::from(v)];
    let given = |n: &super::options::Name| n.clone().unwrap_or_else(|| b"(null)".to_vec());
    add("input  ", &given(&o.input));
    add("synth ", &flag(o.made));
    match &o.regressors {
        Some((name, _)) => add("xfile ", name),
        None => add("detrend ", &whole(i64::from(o.order.max(0)))),
    }
    add("infwhm ", &six(o.by[0]));
    add("ingstd ", &six(o.by[1]));
    add("tofwhm ", &six(o.to.unwrap_or_default()[0]));
    if let Some(f) = found {
        add("byfwhm-tofwhm     ", &six(f.by));
        add("tofwhm-tol        ", &six(o.tolerance));
        add("tofwhm-niters     ", &whole(i64::from(f.trials)));
        add("tofwhm-niters-max ", &whole(i64::from(o.most_trials)));
    }
    if let Some(name) = &o.mask {
        add("mask  ", name);
    }
    if let Some(part) = o.auto_mask {
        add("automaskthresh ", &number(part));
    }
    if o.mask.is_some() || o.auto_mask.is_some() {
        add("maskthresh ", &number(known.threshold));
        add("maskinv ", &flag(o.inverse));
        add("nerode  ", &whole(i64::from(o.erosions)));
    }
    if let Some(name) = &o.mask_out {
        add("outmask  ", name);
        add("SaveDetrended  ", &flag(o.save_detrended));
        add("SaveUnmasked   ", &flag(o.save_unmasked));
    }
    if o.made {
        add("synth-frames ", &whole(i64::from(known.frames)));
        add("seed  ", &whole(known.seed));
    }
    if let Some(name) = &o.out {
        add("out  ", name);
    }
    add("nsearch2        ", &whole(known.eroded as i64));
    add("searchspace_vox ", &whole(known.searched as i64));
    add(
        "searchspace_mm3 ",
        &six(known.searched as f64 * known.voxel),
    );
    add("voxelvolume_mm3 ", &number(known.voxel));
    let sizes = known.sizes.map(|v| number(widen(v)));
    add("voxelsize_mm ", &sizes.join(&b" "[..]));
}
