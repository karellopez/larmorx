// SPDX-License-Identifier: Apache-2.0
//! `mri_binarize` (`specs/mri_binarize.md`): a volume as two values, by a range of intensities or by
//! a list of labels, and what is done to such a mask: merged, grown, shrunk, cropped, its labels
//! replaced.
//!
//! [`options`] reads the command line, [`alone`] holds the options that are programs of their own,
//! [`steps`] what is done to the voxels; [`run`] follows FreeSurfer's order. The voxels are gone
//! through a plane at a time, on several threads when asked for.

mod alone;
mod options;
mod steps;
mod topology;

use std::sync::Arc;

use larmorx_core::defects::{FS_1018, FS_1019, FS_1020, FS_1025, FS_1748};
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::system::{
    effective_user, host_name, machine_type, system_name, working_directory,
};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_surf::columns::Columns;
use larmorx_fs_surf::mesh::Mesh;
use larmorx_fs_surf::names::{file_name_type, format};
use larmorx_fs_surf::shape::{self, Shape};
use larmorx_fs_surf::surface::Surface;

use crate::bits::Bits;
use crate::clusters::{remove_holes, remove_islands};
use crate::input::Reader;
use crate::tessellation;
use crate::text::doubles;
use crate::voxels::Values;
use options::Options;

const PROGRAM: &str = "mri_binarize";
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    p.diag_init();
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        usage(p);
        return Ok(1);
    }
    let mut o = options::parse(p, args)?;
    if let Some(what) = check(&mut o) {
        p.put_out(&[b"ERROR: ", &what[..], b"\n"].concat());
        return Ok(1);
    }
    if o.check_only {
        return Ok(0);
    }
    if o.verbose {
        report(p, &o, &words);
    }
    run(p, &mut o)
}

fn usage(p: &mut Process) {
    let name = p.progname.clone();
    p.put_out(&[b"USAGE: ", &name[..], b" \n", USAGE].concat());
}

/// §1.3: what is wrong with the options. (With replacements alone, the program only replaces.)
fn check(o: &mut Options) -> Option<Vec<u8>> {
    let text = |t: &str| Some(t.as_bytes().to_vec());
    if o.input.is_none() {
        return text("must specify input volume");
    }
    if o.output.is_none() && o.count.is_none() && o.surface.is_none() {
        return text("must specify output volume or output count file");
    }
    let bounds = [o.min, o.max, o.min_of_mean, o.max_of_mean];
    let threshold = bounds.iter().any(Option::is_some);
    if !threshold && !o.matching && o.discovery_rate.is_none() {
        if o.replace.is_empty() && o.replace_nearest.is_empty() {
            return text("must specify minimum and/or maximum threshold or match values");
        }
        o.replace_only = true;
    }
    if threshold && o.matching {
        return text("cannot specify threshold and match values");
    }
    if o.min.is_some() && o.min_of_mean.is_some() {
        return text("cannot --rmin and --min ");
    }
    if o.max.is_some() && o.max_of_mean.is_some() {
        return text("cannot --rmax and --max ");
    }
    match (o.min, o.max) {
        (Some(min), Some(max)) if !o.matching && max < min => {
            Some(doubles("max thresh = %g < min thresh = %g", &[max, min]))
        }
        _ => None,
    }
}

/// §2: the settings.
fn report(p: &mut Process, o: &Options, words: &[Vec<u8>]) {
    let mut line = |parts: &[&[u8]]| p.put_out(&[&parts.concat()[..], b"\n"].concat());
    let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or(b"(null)".to_vec());
    let folder = working_directory().filter(|d| d.len() < 2000);
    line(&[b"\n", VERSION.as_bytes()]);
    line(&[b"cwd ", &folder.unwrap_or_default()]);
    let words: Vec<u8> = words.iter().flat_map(|w| [&w[..], b" "].concat()).collect();
    line(&[b"cmdline ", &words]);
    line(&[b"sysname  ", &system_name()]);
    line(&[b"hostname ", &host_name().unwrap_or_default()]);
    line(&[b"machine  ", &machine_type()]);
    let user = effective_user().unwrap_or(b"UNKNOWN".to_vec());
    line(&[b"user     ", &user, b"\n"]);
    line(&[b"input      ", &name(&o.input)]);
    let numbers = format!(
        "frame      {}\nnErode3d   0\nnErode2d   {}",
        o.frame, o.erode_2d
    );
    line(&[numbers.as_bytes()]);
    line(&[b"output     ", &name(&o.output)]);
    if !o.matching {
        line(&[b"Binarizing based on threshold"]);
        let bounds = [
            (o.min, o.min_of_mean, "min ", "rmin", "min        -infinity"),
            (o.max, o.max_of_mean, "max ", "rmax", "max        +infinity"),
        ];
        for (at, of_mean, what, relative, none) in bounds {
            let text = match (at, of_mean) {
                (Some(v), _) => doubles(&format!("{what}       %g"), &[v]),
                (_, Some(v)) => doubles(&format!("{relative}       %g"), &[v]),
                _ => none.as_bytes().to_vec(),
            };
            line(&[&text]);
        }
    } else {
        line(&[b"Binarizing based on matching values"]);
        line(&[format!("nMatch {}", o.matches.len()).as_bytes()]);
        for (k, v) in o.matches.iter().enumerate() {
            line(&[format!("{k:2}  {v:4}").as_bytes()]);
        }
    }
    let values = format!("binval        {}\nbinvalnot     {}", o.inside, o.outside);
    line(&[values.as_bytes()]);
    if o.merge.is_some() {
        line(&[b"merge      ", &name(&o.merge)]);
    }
    if o.mask.is_some() {
        line(&[b"mask       ", &name(&o.mask)]);
        line(&[&doubles("maskthresh %f", &[o.mask_threshold])]);
    }
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

fn say(p: &mut Process, text: &str) {
    p.put_out(format!("{text}\n").as_bytes());
}

/// A message on standard output and exit status 1.
fn stop(p: &mut Process, text: &str) -> Stop {
    say(p, text);
    Stop::Exit(1)
}

/// What a library's function made in place of a volume.
fn replace(m: &mut Mri, made: VolOut) -> bool {
    match made {
        VolOut::New(new) => {
            *m = new;
            true
        }
        VolOut::Nothing => false,
        _ => true,
    }
}

/// §3: the program.
fn run(p: &mut Process, o: &mut Options) -> Result<i32, Stop> {
    let threads = match o.threads {
        Some(n) => n as usize,
        None => thread_count(p.env.get("OMP_NUM_THREADS")),
    };
    if o.matching && (threads > 1 || p.env.get("OMP_NUM_THREADS").is_none()) {
        p.note(
            &FS_1018,
            "each voxel matched as one thread does, in both modes",
        );
    }
    p.set_io_threads(threads);
    let mut reader = Reader::default();
    let mut read = |p: &mut Process, name: &Option<Vec<u8>>| -> Result<Mri, Stop> {
        let name = name.as_deref().unwrap_or_default();
        reader.read_named(p, name)?.ok_or(Stop::Exit(1))
    };
    let mut m = read(p, &o.input)?;
    if o.frame >= m.nframes {
        let text = format!(
            "ERROR: requested frame={} >= nframes={}",
            o.frame, m.nframes
        );
        return Err(stop(p, &text));
    }
    let mut mask = [None];
    if let Some(name) = &o.mask {
        p.put_out(&[b"Loading mask ", &name[..], b"\n"].concat());
        let read = read(p, &o.mask)?;
        if extents(&read) != extents(&m) {
            let text = "ERROR: dimension mismatch between input and mask volumes";
            return Err(stop(p, text));
        }
        mask = [Some(read)];
    }
    if let Some(rate) = o.discovery_rate {
        discovery(p, o, &mut m, &mask, rate)?;
    }
    if o.frame_sum || o.frame_and {
        say(p, &format!("Summing over {} frames", m.nframes));
        steps::sum_frames(p, &mut m, threads)?;
        o.frame = 0;
        if o.frame_and {
            o.min = Some(f64::from(m.nframes) - 0.5);
        }
    }
    if o.absolute {
        say(p, "Removing sign from input");
        steps::each_voxel(p, &mut m, threads, f32::abs)?;
    }
    if o.negate {
        say(p, "Negating input");
        steps::each_voxel(p, &mut m, threads, |v| -v)?;
    }
    if o.min_of_mean.is_some() || o.max_of_mean.is_some() {
        relative(p, o, &m)?;
    }
    let mut others = [None, None];
    for (other, name) in others.iter_mut().zip([&o.merge, &o.copy]) {
        if name.is_some() {
            let read = read(p, name)?;
            if extents(&read) != extents(&m) {
                let text = "ERROR: dimension mismatch between input and merge volumes";
                return Err(stop(p, text));
            }
            *other = Some(read);
        }
    }
    let [merge, _] = others;
    if let Some(percent) = o.percent {
        let line = "Computing threshold based on top %g percent\n";
        p.put_out(&doubles(line, &[percent]));
        let at = p.mri_percent_thresh(&m, mask[0].as_ref(), o.frame, percent)?;
        p.put_out(&doubles("  Threshold set to %g\n", &[at]));
        o.min = Some(at);
    }
    let (first, last) = if o.all_frames {
        (0, m.nframes - 1)
    } else {
        (o.frame, o.frame)
    };
    let frames = last - first + 1;
    if o.verbose {
        say(
            p,
            &format!("fstart = {first}, fend = {last}, nframes = {frames}"),
        );
    }

    let kind = if o.bytes { types::UCHAR } else { types::INT };
    let g = &m.geom;
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, frames)?;
    p.mri_copy_header(&m, Some(&mut out))?;
    let mut in_range = 0;
    if !o.replace_only {
        for f in first..=last {
            let volumes = steps::Volumes {
                input: &m,
                mask: mask[0].as_ref(),
                merge: merge.as_ref(),
            };
            in_range += steps::binarize(p, o, &volumes, f, &mut out, f - first, threads)?;
        }
    }
    drop(merge);
    let transitive = o.replace_only && o.transitive;
    if !o.replace.is_empty() {
        let list = if transitive {
            " and propagating source list"
        } else {
            ""
        };
        say(p, &format!("Replacing {}{list}", o.replace.len()));
        for (k, (from, to)) in o.replace.iter().enumerate() {
            say(p, &format!("{:2}:  {from:4} {to:4}", k + 1));
        }
        if transitive {
            out = copy(p, &m)?;
            steps::replace_each(p, &mut out, &o.replace, threads)?;
        } else {
            let made = p.mri_replace_list(&mut m, &o.replace, mask[0].as_mut(), Dst::New)?;
            if !replace(&mut out, made) {
                return Err(CRASHED);
            }
        }
    }
    if !o.replace_nearest.is_empty() {
        let n = o.replace_nearest.len();
        if o.replace_only {
            let line = format!("Replacing {n} with nearest neighbors and propagating source list");
            say(p, &line);
            out = copy(p, &m)?;
        } else {
            say(p, &format!("Replacing {n} with nearest neighbors"));
        }
        steps::replace_nearest(p, o, &m, mask[0].as_ref(), &mut out, first)?;
    }
    if o.verbose && !o.replace_only {
        say(p, &format!("Found {in_range} values in range"));
    }
    drop(mask);
    let table = (o.replace_only || o.copy_table)
        .then(|| m.ct.take())
        .flatten();
    drop(m);
    morphology(p, o, &mut out)?;

    let mut count = 0;
    if o.second_count && !o.replace_only {
        if o.verbose {
            say(p, "Counting number of voxels in first frame");
        }
        count = steps::count(p, &out, o.inside, threads)?;
        if o.verbose {
            say(p, &format!("Found {count} voxels in final mask"));
        }
    }
    if o.columns {
        say(p, "Filling mask with column number");
        let made = p.mri_bin_mask_to_col(&mut out, Dst::Src)?;
        replace(&mut out, made);
    }
    if let Some(pad) = o.bounding_box {
        say(p, &format!("Computing bounding box, npad = {pad}"));
        let region: Region = p.region_get_bounding_box(&out, pad)?;
        p.region_print(&region);
        let made = p.mri_extract_region(&mut out, Dst::New, Some(&region))?;
        if !replace(&mut out, made) {
            return Ok(1);
        }
    }
    let at = f64::from(o.inside) - 0.5;
    if o.remove_islands {
        say(p, "Removing Volume Islands");
        out = match remove_islands(p, &out, at, o.inside)? {
            Some(m) => m,
            None => return Err(no_volume(p, "--remove-islands")),
        };
    }
    if o.fill_holes {
        say(p, "Removing Volume Holes");
        out = match remove_holes(p, &out, at, o.inside, o.inside as f32)? {
            Some(m) => m,
            None => return Err(no_volume(p, "--fill-holes")),
        };
    }
    if o.fix_topology {
        say(p, "Fixing volume topology");
        out = topology::fix(p, out, o.inside, threads)?;
    }
    out.ct = o.table.take().or(table).or(out.ct);
    if let Some(name) = &o.output {
        p.put_out(&[b"Writing output to ", &name[..], b"\n"].concat());
        if p.mri_write(&mut out, name, -1)? != 0 {
            return Ok(1);
        }
    }
    if let Some(name) = &o.surface {
        p.put_out(&[b"Creating surface ", &name[..], b"\n"].concat());
        surface(p, o, &out, name, threads)?;
    }
    total(p, o, &out, count)
}

/// §3.22: the surface between the voxels of the mask's value and the others.
fn surface(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    name: &[u8],
    threads: usize,
) -> Result<i32, Stop> {
    let size = [m.geom.width, m.geom.height, m.geom.depth];
    let set = {
        let (v, on) = (Values::of(m).ok_or(CRASHED)?, o.inside as f32);
        Bits::of_values(size, &v, |v| v == on)
    };
    let made = tessellation::tessellate(p, &set)?;
    let at = tessellation::positions(p, &made, &m.geom)?;
    let folds = tessellation::folds_on_itself(&at, &made.faces);
    let mut mesh = Arc::new(Mesh::new(at.len(), made.faces));
    let mut at = Columns::from_triples(at.into_iter());
    let mut before = None;
    // (measuring moves the vertices whose faces' directions cancel out, and nothing else)
    if folds || o.surface_passes > 0 {
        let mut shape = Shape::new(mesh.clone(), shape::fours(&at), threads);
        shape.measure(p)?;
        shape.average_positions(o.surface_passes);
        if o.surface_passes > 0 && !o.reverse && file_name_type(p, name) == format::STL {
            if p.mode().reproduce() {
                p.note(&FS_1748, "the normals before the smoothing");
                before = Some(std::mem::take(&mut shape.face));
            } else {
                p.note(&FS_1748, "the normals of the triangles written");
            }
        }
        at = shape::columns(&shape.at);
    }
    if o.reverse {
        p.put_out(b"Reversing face order\n");
        let turned = mesh.faces().iter().map(|&[a, b, c]| [c, b, a]);
        mesh = Arc::new(Mesh::new(mesh.vertices(), turned.collect()));
        if folds || o.surface_passes > 0 {
            let mut shape = Shape::new(mesh.clone(), shape::fours(&at), threads);
            shape.measure(p)?;
            at = shape::columns(&shape.at);
        }
    }
    let mut s = Surface::new(mesh, at);
    p.get_vol_geom(&m.geom, &mut s.geometry);
    crate::surface_text::write(p, &s, name, before)
}

/// §3.23: the last counts, on standard output and in `--count`'s file.
fn total(p: &mut Process, o: &Options, out: &Mri, count: i32) -> Result<i32, Stop> {
    let g = &out.geom;
    let voxel = f64::from(g.xsize * g.ysize * g.zsize);
    let all = g.width.wrapping_mul(g.height).wrapping_mul(g.depth);
    let [volume, share] = [
        f64::from(count) * voxel,
        100.0 * f64::from(count) / f64::from(all),
    ];
    let line = doubles(&format!("{count} %f {all} %f\n"), &[volume, share]);
    if o.verbose && !o.replace_only {
        p.put_out(&[b"Count: ", &line[..]].concat());
    }
    if let Some(name) = &o.count {
        let path = larmorx_fs_core::files::path_of(name);
        if std::fs::write(path, &line).is_err() {
            p.put_out(&[b"ERROR: could not open ", &name[..], b"\n"].concat());
            return Ok(1);
        }
    }
    if o.verbose {
        say(p, "mri_binarize done");
    }
    Ok(0)
}

fn copy(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    match p.mri_copy(m, None)? {
        larmorx_fs_core::maths::Returned::New(m) => Ok(m),
        _ => Err(CRASHED),
    }
}

/// FS-1025: a step that gives no volume.
fn no_volume(p: &mut Process, step: &str) -> Stop {
    if p.mode().fix() {
        p.note(&FS_1025, "an error, exit status 1");
        let text = format!("mri_binarize: {step} gave no volume (FreeSurfer crashes here)\n");
        p.put_err(text.as_bytes());
        return Stop::Exit(1);
    }
    p.note(&FS_1025, "FreeSurfer's crash");
    CRASHED
}

/// §3.3: the threshold of a false discovery rate.
fn discovery(
    p: &mut Process,
    o: &mut Options,
    m: &mut Mri,
    mask: &[Option<Mri>],
    rate: f64,
) -> Result<(), Stop> {
    let mut at = 0.0;
    let masks = mask[0].is_some().then_some(mask);
    let volumes = std::slice::from_mut(m);
    let sign = o.discovery_sign;
    let failed = p.mri_fdr2vwth(
        volumes,
        &[o.frame],
        rate,
        sign,
        true,
        masks,
        &mut at,
        None,
        true,
    )?;
    if failed != 0 {
        let status = i32::from(p.mode().fix());
        p.note(&FS_1020, format!("an error, exit status {status}"));
        p.put_err(b"mri_binarize: --fdr: MRIfdr2vwth gave no threshold (FreeSurfer goes on with memory contents)\n");
        return Err(Stop::Exit(status));
    }
    p.put_out(&doubles(
        &format!("FDR %g, Sign={sign}, Thresh = %g\n"),
        &[rate, at],
    ));
    match sign {
        0 => (o.absolute, o.min) = (true, Some(at)),
        1 => o.min = Some(at),
        _ => o.max = Some(-at),
    }
    Ok(())
}

/// §3.6: thresholds given as parts of the mean.
fn relative(p: &mut Process, o: &mut Options, m: &Mri) -> Result<(), Stop> {
    say(p, "Computing global statistics ");
    let [mean, deviation, max] = steps::statistics(p, m)?;
    let line = "mean = %g, std = %g, max = %g\n";
    p.put_out(&doubles(line, &[mean, deviation, max]));
    if let Some(r) = o.min_of_mean {
        let at = mean * r;
        o.min = Some(at);
        p.put_out(&doubles("Setting min thresh to %g\n", &[at]));
    }
    if let Some(r) = o.max_of_mean {
        let at = mean * r;
        o.max = Some(at);
        let shown = if p.mode().fix() {
            p.note(&FS_1019, "the maximum");
            at
        } else {
            p.note(&FS_1019, "the minimum, as FreeSurfer prints it");
            o.min.unwrap_or(0.0)
        };
        p.put_out(&doubles("Setting max thresh to %g\n", &[shown]));
    }
    Ok(())
}

/// §3.14: the mask grown and shrunk.
fn morphology(p: &mut Process, o: &Options, out: &mut Mri) -> Result<(), Stop> {
    if o.dilate > 0 {
        say(p, &format!("Dilating {} voxels in 3d", o.dilate));
        for _ in 0..o.dilate {
            let made = p.mri_dilate(out, Dst::Src)?;
            replace(out, made);
        }
    }
    if o.erode_2d > 0 {
        say(p, &format!("Eroding {} voxels in 2d", o.erode_2d));
        for _ in 0..o.erode_2d {
            let made = p.mri_erode_2d(out, Dst::Src)?;
            replace(out, made);
        }
    }
    let (times, neighbours) = o.erode;
    if times > 0 {
        let edges = i32::from(o.erode_edges);
        say(
            p,
            &format!("Eroding {times} voxels using {neighbours} ErodeEdges={edges}"),
        );
        for _ in 0..times {
            // (the first frame only: the others stay)
            let made = p.mri_erode_nn(out, Dst::New, neighbours, edges)?;
            if let (VolOut::New(m), Some(to)) = (made, out.voxels.as_deref_mut()) {
                let first = m.voxels.unwrap_or_default();
                to[..first.len()].copy_from_slice(&first);
            }
        }
    }
    Ok(())
}
