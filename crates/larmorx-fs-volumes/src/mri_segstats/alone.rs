// SPDX-License-Identifier: Apache-2.0
//! The options of `mri_segstats` that are programs of their own (`specs/mri_segstats.md` §1.2, §6): each
//! ends the program where it stands.

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{FS_1112, FS_1113};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{add64, div32, div64, mul64, narrow, sqrt64, widen};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::brain;

use super::options::{no_number, number_or_end, pieces};
use super::statistics::{OfFrame, Robust, Statistics};
use super::{ABORTED, CRASHED, ETIV_SCALE, subject_file, write_file};
use crate::input::{Reader, contents};
use crate::segmentation::Segmentation;
use crate::surface::Surface;
use crate::text::{doubles, floats};
use crate::voxels::{Reading, change, like};

/// `--xfm2etiv`: the intracranial volume of a transform.
pub(super) fn transform_to_etiv(p: &mut Process, name: &[u8], out: &[u8]) -> Stop {
    let etiv = match p.mri_estimate_tiv(name, ETIV_SCALE, None, &mut FileSystem) {
        Ok(etiv) => etiv,
        Err(stop) => return stop,
    };
    let line = doubles("%12.4f\n", &[etiv]);
    p.put_out(&line);
    if out == b"nofile" {
        return Stop::Exit(0);
    }
    match CFile::open(out, b"w") {
        Ok(mut file) => {
            file.write_bytes(&line);
            let _ = file.close();
            Stop::Exit(0)
        }
        Err(errno) => {
            p.errno = errno;
            Stop::Exit(1)
        }
    }
}

/// `--rescale-by-seg`: a volume times the number that gives its voxels of some labels a mean.
pub(super) fn rescale(p: &mut Process, values: &[Vec<u8>]) -> Stop {
    match rescaled(p, values) {
        Ok(status) => Stop::Exit(status),
        Err(stop) => stop,
    }
}

fn rescaled(p: &mut Process, values: &[Vec<u8>]) -> Result<i32, Stop> {
    const OPTION: &[u8] = b"--rescale-by-seg";
    let [input, seg, target, out, ids @ ..] = values else {
        return Err(Stop::Exit(255));
    };
    let mut reader = Reader::default();
    let m = reader.read_named(p, input)?.ok_or(Stop::Exit(1))?;
    let seg = reader.read_named(p, seg)?.ok_or(Stop::Exit(1))?;
    let target = number_or_end(p, OPTION, target)?;
    let mut labels = Vec::with_capacity(ids.len());
    for w in ids {
        labels.push(sscanf_i32(w).ok_or_else(|| no_number(p, OPTION, w))?);
    }
    if labels.is_empty() {
        p.put_out(b"ERROR: no segids provided\n");
        return Ok(1);
    }
    let list: String = labels.iter().map(|id| format!("{id:>2} ")).collect();
    let head = doubles("MRIrescaleBySeg() targetmean = %g, segids = ", &[target]);
    p.put_out(&[&head, list.as_bytes(), b"\n"].concat());
    let (mut count, mut sum) = (0i32, 0f64);
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth];
    let (label, values): (Reading<'_>, Vec<Reading<'_>>) = {
        let label = Reading::of(p, &seg, 0)?;
        let frames = (0..m.nframes).map(|f| Reading::of(p, &m, f));
        (label, frames.collect::<Result<_, _>>()?)
    };
    // (columns outermost: the order of the sum)
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let k = x as usize + w as usize * (y as usize + h as usize * z as usize);
                let l = crate::input::to_int(p, widen(label.at(k)));
                if labels.contains(&l) {
                    for f in &values {
                        sum = add64(sum, widen(f.at(k)));
                        count = count.wrapping_add(1);
                    }
                }
            }
        }
    }
    if count == 0 {
        p.put_out(b"ERROR: nhits = 0\n");
        return Ok(1);
    }
    let mean = div64(sum, f64::from(count));
    let scale = div64(target, mean);
    let text = "sum = %g, mean = %g, targetmean = %g, scale = %g\n";
    let line = doubles(text, &[sum, mean, target, scale]);
    p.put_out(&[format!("nhits = {count}, ").as_bytes(), &line].concat());
    drop(values);
    let mut scaled = like(p, &m, types::FLOAT, m.nframes)?;
    for f in 0..m.nframes {
        let from = Reading::of(p, &m, f)?;
        change(p, &mut scaled, f, 1, |k, to| {
            from.read(k, to);
            to.iter_mut()
                .for_each(|v| *v = narrow(mul64(scale, widen(*v))));
        })?;
    }
    Ok(exit_status(p.mri_write(&mut scaled, out, -1)?))
}

/// `--sum-in`: a summary's rows read back and said.
pub(super) fn summary_read(p: &mut Process, name: &[u8]) -> Stop {
    let Ok(text) = contents(name) else {
        p.put_out(&[b"ERROR: cannot open ", name, b"\n"].concat());
        return Stop::Exit(1);
    };
    let lines = pieces(&text, 1000).filter(|l| !l.starts_with(b"#"));
    let rows: Vec<(i32, i32, Vec<u8>, [f32; 6])> = lines.map(row).collect();
    p.put_out(format!("Found {}\n", rows.len()).as_bytes());
    for (id, count, name, [volume, mean, std, min, max, range]) in rows {
        let mut line = format!("{id:>3}  {count:>8} ").into_bytes();
        line.extend_from_slice(&floats("%10.1f  ", &[volume]));
        line.extend_from_slice(&name);
        line.resize(line.len() + 30usize.saturating_sub(name.len()) + 1, b' ');
        for v in [min, max, range, mean, std] {
            line.extend_from_slice(&floats("%10.4f ", &[v]));
        }
        line.push(b'\n');
        p.put_out(&line);
    }
    Stop::Exit(1)
}

/// One row, as `sscanf("%*d %d %d %f %s %f %f %f %f %f")` reads it: 0 for what is not there.
fn row(line: &[u8]) -> (i32, i32, Vec<u8>, [f32; 6]) {
    let mut out = (0, 0, Vec::new(), [0f32; 6]);
    let mut words = line
        .split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty());
    let int = |w: Option<&[u8]>| w.and_then(sscanf_i32);
    let float = |w: Option<&[u8]>| w.and_then(sscanf_f32);
    let mut read = || -> Option<()> {
        int(words.next())?;
        out.0 = int(words.next())?;
        out.1 = int(words.next())?;
        out.3[0] = float(words.next())?;
        out.2 = words.next()?.to_vec();
        for v in &mut out.3[1..] {
            *v = float(words.next())?;
        }
        Some(())
    };
    read();
    out
}

/// §6: `--qa-stats`, one line of a subject's quality.
pub(super) fn quality(p: &mut Process, subject: &[u8], out: &[u8]) -> Result<i32, Stop> {
    let subject_name = subject;
    let subject = Some(subject);
    let name = |p: &Process, file: &str| subject_file(p, subject, file);
    let mut reader = Reader::default();
    let control = name(p, "tmp/control.dat");
    let mut controls = 0;
    if CFile::open(&control, b"r").is_ok() {
        controls = p
            .mri_read_control_points(&control)?
            .map_or(0, |c| c.points.len());
    }
    let mut read = |p: &mut Process, file: &str| -> Result<Mri, Stop> {
        let file = name(p, file);
        reader.read_named(p, &file)?.ok_or(Stop::Exit(1))
    };
    let white = read(p, "mri/wm.mgz")?;
    let [erased, filled] = [1.0, 255.0].map(|v| move |a: f32, _: f32| a == v);
    let white_erased = differing(p, &white, &white, erased)?;
    let white_filled = differing(p, &white, &white, filled)?;
    let (mut mask_erased, mut mask_cloned) = (0, 0);
    if CFile::open(&name(p, "mri/brainmask.auto.mgz"), b"r").is_ok() {
        let auto = read(p, "mri/brainmask.auto.mgz")?;
        let mask = read(p, "mri/brainmask.mgz")?;
        mask_erased = differing(p, &mask, &auto, |a, b| a != b && a == 1.0)?;
        mask_cloned = differing(p, &mask, &auto, |a, b| a != b && a != 1.0)?;
    }
    let aseg = read(p, "mri/aseg.mgz")?;
    let auto = read(p, "mri/aseg.auto.mgz")?;
    let changes = differing(p, &aseg, &auto, |a, b| a != b)?;
    let mut holes = [0i64; 2];
    for (holes, hemi) in holes.iter_mut().zip(["lh", "rh"]) {
        let file = name(p, &format!("surf/{hemi}.orig.nofix"));
        if let Some(s) = Surface::read(p, &file)? {
            *holes = 1 - s.euler() / 2;
        }
    }
    let transform = name(p, "mri/transforms/talairach.xfm");
    let etiv = p.mri_estimate_tiv(&transform, ETIV_SCALE, None, &mut FileSystem)?;
    let Some(folder) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        p.note(&FS_1113, "an error");
        if p.mode().reproduce() {
            return Err(ABORTED);
        }
        p.put_err(b"mri_segstats: --qa-stats needs SUBJECTS_DIR\n");
        return Ok(1);
    };
    let own = [&folder[..], b"/", subject_name].concat();
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut compute = |p: &mut Process| brain::volumes(p, &own, threads);
    let brain = p.read_cached_brain_volume_stats(subject_name, &folder, &mut compute)?;
    let ratio = div64(brain[12], etiv);
    let in_white = within_white(
        p,
        &mut reader,
        &name(p, "mri/aparc+aseg.mgz"),
        &name(p, "mri/norm.mgz"),
    )?;
    let (mut mean, mut square) = (0f64, 1e-10f64);
    for hemi in ["lh", "rh"] {
        let file = name(p, &format!("surf/{hemi}.w-g.pct.mgh"));
        if CFile::open(&file, b"r").is_err() {
            p.put_out(&[b"Cannot find ", &file[..], b" ... skipping\n"].concat());
            continue;
        }
        let s = contrast(p, &mut reader, subject, hemi, &file)?;
        let line = [s.mean, s.std, div32(s.mean, s.std)];
        let text = floats(" cnrstats: %6.3f %6.3f %6.3f\n", &line);
        p.put_out(&[b" ", hemi.as_bytes(), &text].concat());
        mean = add64(mean, widen(s.mean));
        square = add64(square, mul64(widen(s.std), widen(s.std)));
    }
    let mean = div64(mean, 2.0);
    let std = sqrt64(div64(square, 2.0));
    let contrast = [mean, std, div64(mean, std)];
    let s = &in_white;
    let five = [s.mean, s.std, s.min, s.max, s.range];
    let [left, right] = holes;
    let head = format!(
        " nc {controls:>3}, nWMErase {white_erased:>3}, nWMFill {white_filled:>3}, nBMErase {mask_erased:>3}, nBMClone {mask_cloned:>3}, nASegChanges {changes:>3}, lhholes {left:>4}, rhholes {right:>4}, MaskVolToETIV "
    );
    p.put_out(&[subject_name, head.as_bytes(), &doubles("%7.5f\n", &[ratio])].concat());
    p.put_out(&floats("wmstats: %6.2f %6.2f %6.2f %6.2f %6.2f\n", &five));
    p.put_out(&doubles("cnrstats: %6.3f %6.3f %6.3f\n", &contrast));
    let line = format!(
        " {controls:>3}    {white_erased:>4} {white_filled:>4}    {mask_erased:>4} {mask_cloned:>4}   {changes:>4}  {left:>4} {right:>4} {:>4}   ",
        left + right
    );
    let mut line = [subject_name, line.as_bytes(), &doubles("%7.5f ", &[ratio])].concat();
    line.extend_from_slice(&floats("%6.2f %6.2f %6.2f %6.2f %6.2f ", &five));
    line.extend_from_slice(&floats("%6.2f ", &[div32(s.mean, s.std)]));
    line.extend_from_slice(&doubles("%6.3f %6.3f %6.3f\n", &contrast));
    write_file(p, out, &line)?;
    Ok(0)
}

/// How many voxels of the first frames `counts` says to count.
fn differing(
    p: &mut Process,
    a: &Mri,
    b: &Mri,
    counts: impl Fn(f32, f32) -> bool,
) -> Result<u64, Stop> {
    let (from, other) = (Reading::of(p, a, 0)?, Reading::of(p, b, 0)?);
    let count = (a.vox_per_vol.min(b.vox_per_vol)) as usize;
    let mut n = 0;
    let (mut x, mut y) = ([0f32; 1024], [0f32; 1024]);
    for start in (0..count).step_by(1024) {
        let k = (count - start).min(1024);
        from.read(start, &mut x[..k]);
        other.read(start, &mut y[..k]);
        let pairs = x[..k].iter().zip(&y[..k]);
        n += pairs.filter(|(a, b)| counts(**a, **b)).count() as u64;
    }
    Ok(n)
}

/// `norm.mgz` within the white matter, three voxels from its border.
fn within_white(
    p: &mut Process,
    reader: &mut Reader,
    seg: &[u8],
    norm: &[u8],
) -> Result<Statistics, Stop> {
    const WHITE: [i32; 12] = [2, 41, 7, 46, 251, 252, 253, 254, 255, 77, 78, 79];
    let crash = |p: &mut Process, m: Option<Mri>| {
        m.ok_or_else(|| {
            p.note(&FS_1112, "an error");
            if p.mode().reproduce() {
                CRASHED
            } else {
                Stop::Exit(1)
            }
        })
    };
    let seg = reader.read_named(p, seg)?;
    let seg = crash(p, seg)?;
    let mut mask = like(p, &seg, types::INT, 1)?;
    let from = Reading::of(p, &seg, 0)?;
    change(p, &mut mask, 0, 1, |k, to| {
        from.read(k, to);
        to.iter_mut()
            .for_each(|v| *v = f32::from(u8::from(WHITE.contains(&(*v as i32)))));
    })?;
    p.put_out(b"Eroding 3 voxels in 3d\n");
    for _ in 0..3 {
        p.mri_erode(&mut mask, Dst::Src)?;
    }
    let norm = reader.read_named(p, norm)?;
    let norm = crash(p, norm)?;
    let mask = Segmentation::of(p, mask, 1)?;
    let of = &Reading::of(p, &norm, 0)?;
    within(&mask, of, Some(2.0))
}

/// The statistics of values where a segmentation is 1.
fn within(
    seg: &Segmentation,
    values: &Reading<'_>,
    percent: Option<f32>,
) -> Result<Statistics, Stop> {
    let Some(code) = seg.code(1) else {
        return Ok(Statistics::default());
    };
    let mut wanted = vec![false; seg.labels.len()];
    wanted[code] = true;
    let of = OfFrame {
        values,
        wanted: &wanted,
        threads: 1,
    };
    Ok(match percent {
        Some(percent) => seg.with(Robust { of, percent })[code],
        None => seg.with(of)[code].statistics(),
    })
}

/// The contrast at the cortex of a hemisphere.
fn contrast(
    p: &mut Process,
    reader: &mut Reader,
    subject: Option<&[u8]>,
    hemi: &str,
    file: &[u8],
) -> Result<Statistics, Stop> {
    let values = reader.read_named(p, file)?.ok_or(Stop::Exit(1))?;
    let white = subject_file(p, subject, format!("surf/{hemi}.white"));
    let surface = Surface::read(p, &white)?.ok_or(Stop::Exit(1))?;
    let label = subject_file(p, subject, format!("label/{hemi}.cortex.label"));
    let label = p.label_read(None, &label)?.ok_or(Stop::Exit(1))?;
    let mut mask = p.mri_alloc_sequence(surface.vertices as i32, 1, 1, types::INT, 1)?;
    for point in label.points() {
        p.mri_set_vox_val(&mut mask, point.vno, 0, 0, 0, 1.0, 0)?;
    }
    let mask = Segmentation::of(p, mask, 1)?;
    let of = &Reading::of(p, &values, 0)?;
    within(&mask, of, None)
}
