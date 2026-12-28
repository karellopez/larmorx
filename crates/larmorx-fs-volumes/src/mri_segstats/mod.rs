// SPDX-License-Identifier: Apache-2.0
//! `mri_segstats` (`specs/mri_segstats.md`): the volume of every label of a segmentation, and the
//! statistics of an input within it, as a table.
//!
//! [`options`] reads the command line, [`alone`] holds the options that are programs of their own, [`run`]
//! follows FreeSurfer's order, [`summary`] writes the files. The work is in [`statistics`] and
//! [`partial`]: one pass over the volume for all labels, where FreeSurfer makes one or more for each.

mod alone;
mod on_surface;
mod options;
pub mod partial;
pub mod statistics;
mod summary;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use larmorx_core::defects::{
    Defect, FS_469, FS_1111, FS_1113, FS_1115, FS_1116, FS_1117, FS_1118, FS_1741,
};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{div32, div64, mul32, mul64, narrow, sqrt64, widen};
use larmorx_fs_core::strings::c_str;
use larmorx_fs_core::system::{effective_user, host_name, machine_type, system_name};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::bits::Bits;
use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::segmentation::{Segmentation, label_of, parallel};
use crate::surface::Surface;
use crate::text::doubles;
use crate::transform::apart;
use crate::voxels::{Reading, Values, change, encode, like, store};
use options::{Options, Source};
use partial::{Border, FindBorder, Volumes, Whole};
use statistics::{OfFrame, Robust, Statistics};

const PROGRAM: &str = "mri_segstats";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash, and by an abort.
const CRASHED: Stop = Stop::Exit(139);
const ABORTED: Stop = Stop::Exit(134);
/// The scales of the intracranial volume from the Talairach transform.
const ETIV_SCALE: f64 = 1948.106;
const OLD_ETIV_SCALE: f64 = 2150.0;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    p.diag_init();
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    p.set_random_seed(4321);
    let mut o = options::parse(p, args)?;
    if let Some(what) = options::check(&mut o) {
        p.put_out(format!("ERROR: {what}\n").as_bytes());
        return Ok(1);
    }
    let about = About::new(&words);
    report(p, &o, &about);
    run(p, &mut o, &about)
}

/// A defect's notice: what is done by default, and with `reproduce`.
fn noted(p: &mut Process, defect: &'static Defect, fixed: &str, theirs: &str) {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { theirs } else { fixed });
}

/// §3.6: a colour for each label of an atlas, drawn at random, with its name in FreeSurfer's table.
fn atlas_colours(p: &mut Process, name: &[u8]) -> Result<ColorTable, Stop> {
    let unread = |p: &mut Process, name: &[u8]| {
        p.put_out(&[b"ERROR: reading ", name, b"\n"].concat());
        Stop::Exit(1)
    };
    let Some(atlas) = crate::atlas::read(p, name) else {
        return Err(unread(p, name));
    };
    let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
    let file = [&home[..], b"/FreeSurferColorLUT.txt"].concat();
    p.put_out(&[b"GCAcolorTableCMA: using ctab ", &file[..], b"\n"].concat());
    let Some(names) = p.ctab_read_ascii(&file) else {
        return Err(unread(p, &file));
    };
    let mut labels = atlas.class_label;
    labels.sort_unstable();
    labels.dedup();
    let largest = labels.last().map_or(0, |&n| i32::from(n));
    if largest >= 1000 {
        p.note(&FS_1117, "every label kept");
    }
    let mut table = p.ctab_alloc(largest + 1)?.ok_or(Stop::Exit(1))?;
    let mut entries = std::mem::take(&mut table.entries);
    let mut next = labels.into_iter().peekable();
    for (n, entry) in entries.iter_mut().enumerate() {
        if next.next_if(|&l| usize::from(l) == n).is_none() {
            *entry = None;
            continue;
        }
        let Some(known) = names.entries.get(n).and_then(Option::as_ref) else {
            if p.mode().reproduce() {
                p.note(&FS_1117, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            p.note(&FS_1117, "an error");
            let text = format!("mri_segstats: --ctab-gca: label {n} of the atlas is not in ");
            p.put_err(&[text.as_bytes(), &file[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        let mut colour = [0, 0, 0, 255];
        for c in &mut colour[..3] {
            *c = p.random_number(0.0, 255.0)?.round() as i32;
        }
        if let Some(entry) = entry {
            entry.rgbai = colour;
            entry.rgbaf = colour.map(|c| (f64::from(c as f32) / 255.0) as f32);
            entry.name.clone_from(&known.name);
        }
    }
    table.entries = entries;
    Ok(table)
}

/// What larmorx cannot do yet: one line, exit status 1.
fn not_yet(p: &mut Process, what: &str) -> Stop {
    p.put_err(format!("larmorx does not {what} yet\n").as_bytes());
    Stop::Exit(1)
}

/// What the program says of its run.
struct About {
    program: Vec<u8>,
    command: Vec<u8>,
    system: Vec<u8>,
    host: Vec<u8>,
    machine: Vec<u8>,
    user: Vec<u8>,
}

impl About {
    fn new(words: &[Vec<u8>]) -> About {
        About {
            program: words[0].clone(),
            command: words.iter().flat_map(|w| [&w[..], b" "].concat()).collect(),
            system: system_name(),
            host: host_name().unwrap_or_default(),
            machine: machine_type(),
            user: effective_user().unwrap_or(b"UNKNOWN".to_vec()),
        }
    }
}

/// §2.
fn report(p: &mut Process, o: &Options, about: &About) {
    let mut line = |parts: [&[u8]; 2]| p.put_out(&[parts[0], parts[1], b"\n"].concat());
    line([b"\n", VERSION.as_bytes()]);
    line([b"cwd ", b""]);
    line([b"cmdline ", &about.command]);
    line([b"sysname  ", &about.system]);
    line([b"hostname ", &about.host]);
    line([b"machine  ", &about.machine]);
    line([b"user     ", &about.user]);
    line([b"whitesurfname  ", o.surface.as_deref().unwrap_or(b"white")]);
    line([b"UseRobust  ", if o.robust { b"1" } else { b"0" }]);
}

/// A name of a subject's folder, `(null)` for each part that is not set.
fn subject_file(p: &Process, subject: Option<&[u8]>, file: impl AsRef<[u8]>) -> Vec<u8> {
    // (the folder is looked up only for a subject)
    let folder = subject.and_then(|_| p.env.get("SUBJECTS_DIR"));
    let (folder, subject) = [folder, subject].map(|s| s.unwrap_or(b"(null)")).into();
    [folder, b"/", subject, b"/", file.as_ref()].concat()
}

/// The intracranial volume (§3.1), said.
fn intracranial(p: &mut Process, o: &Options) -> Result<f64, Stop> {
    let subject = o.subject.as_deref();
    let (name, scale) = if o.old_etiv_only {
        let name = "mri/transforms/talairach_with_skull.lta";
        (subject_file(p, subject, name), OLD_ETIV_SCALE)
    } else if let Some(name) = &o.talairach {
        (name.clone(), ETIV_SCALE)
    } else {
        let name = "mri/transforms/talairach.xfm";
        (subject_file(p, subject, name), ETIV_SCALE)
    };
    let mut det = 0.0;
    let etiv = p.mri_estimate_tiv(&name, scale, Some(&mut det), &mut FileSystem)?;
    let whole = crate::input::to_int(p, etiv);
    p.put_out(format!("atlas_icv (eTIV) = {whole} mm^3    (det: ").as_bytes());
    p.put_out(&doubles("%3f )\n", &[det]));
    Ok(etiv)
}

/// §3.2: an output that can be written: made or emptied, and taken away again.
fn can_be_written(p: &mut Process, name: &[u8], say_why: bool) -> Result<(), Stop> {
    match CFile::open(name, b"w") {
        Ok(file) => {
            let _ = file.close();
            let _ = std::fs::remove_file(larmorx_fs_core::files::path_of(name));
            Ok(())
        }
        Err(errno) => {
            p.errno = errno;
            p.put_out(&[b"ERROR: could not open ", name, b" for writing\n"].concat());
            if say_why {
                p.put_out(format!("Errno: {}\n", strerror(errno)).as_bytes());
            }
            Err(Stop::Exit(1))
        }
    }
}

/// `MRIread` of a named volume: `Loading`, and the end of the program where it cannot be read.
fn load(p: &mut Process, reader: &mut Reader, name: &[u8]) -> Result<Mri, Stop> {
    p.put_out(&[b"Loading ", name, b"\n"].concat());
    let Some(m) = reader.read_named(p, name)? else {
        p.put_out(&[b"ERROR: loading ", name, b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    Ok(m)
}

fn extent(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// Whether a volume lies on the segmentation's grid; else what FreeSurfer says of it.
fn same_extent(
    p: &mut Process,
    what: &str,
    named: Option<&str>,
    m: &Mri,
    seg: &Mri,
) -> Result<(), Stop> {
    if extent(m) == extent(seg) {
        return Ok(());
    }
    p.put_out(format!("ERROR: dimension mismatch between {what} volume and seg\n").as_bytes());
    if let Some(name) = named {
        for (name, m) in [(name, m), ("seg  ", seg)] {
            let [w, h, d] = extent(m);
            p.put_out(format!("  {name} {w} {h} {d}\n").as_bytes());
        }
    }
    Err(Stop::Exit(1))
}

/// What is said of one label.
#[derive(Clone, Debug, Default)]
struct Row {
    /// Its place among the labels before the empty ones are taken out.
    place: usize,
    id: i32,
    count: i32,
    volume: f32,
    name: Vec<u8>,
    colour: [i32; 3],
    of_input: Statistics,
    snr: f32,
}

/// What the summary's header says besides the options.
#[derive(Default)]
struct Head {
    etiv: Option<f64>,
    /// The brain's volumes, by FreeSurfer's numbers.
    brain: Option<Vec<f64>>,
    holes: Option<[i64; 2]>,
    unit: f32,
    /// The regions of a surface, not of a volume.
    of_surface: bool,
}

/// §3: the program after its report.
fn run(p: &mut Process, o: &mut Options, about: &About) -> Result<i32, Stop> {
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut head = Head::default();
    if o.subject.is_some() && !p.env.is_set("SUBJECTS_DIR") {
        p.put_err(b"ERROR: SUBJECTS_DIR not defined in environment\n");
        return Ok(1);
    }
    if o.etiv || o.etiv_only || o.old_etiv_only {
        head.etiv = Some(intracranial(p, o)?);
        if o.etiv_only || o.old_etiv_only {
            return Ok(0);
        }
    }
    if let Some(name) = &o.summary {
        can_be_written(p, name, true)?;
    }
    if let Some(name) = &o.table {
        can_be_written(p, name, false)?;
    }
    if o.euler {
        head.holes = holes(p, o)?;
    }
    let mut reader = Reader::default();
    let mut areas = None;
    let regions = match o.seg {
        None => on_surface::regions(p, o, threads)?,
        Some(_) => None,
    };
    let mut seg = match regions {
        Some(on) => {
            areas = Some((on.areas, on.unit));
            on.seg
        }
        None => segmentation(p, o, &mut reader)?,
    };
    let mut colours = None;
    if let Some(name) = &o.colours {
        let Some(table) = p.ctab_read_ascii(name) else {
            p.put_out(&[b"ERROR: reading ", &name[..], b"\n"].concat());
            return Ok(1);
        };
        colours = Some(table);
    } else if let Some(table) = seg.ct.take() {
        p.put_out(b"Using embedded color table (and excluding seg 0)\n");
        o.exclude(0);
        colours = Some(table);
    }
    if o.brain() {
        head.brain = brain_volumes(p, o)?;
    }
    if let Some(name) = o.atlas.clone() {
        colours = Some(atlas_colours(p, &name)?);
    }
    let (input, partial) = inputs(p, o, &mut reader, &seg, threads)?;
    if let Some(name) = o.mask.clone() {
        mask(p, o, &mut reader, &name, &mut seg, threads)?;
    }
    let g = &seg.geom;
    let voxel = mul32(mul32(g.xsize, g.ysize), g.zsize);
    let (what, unit) = match &areas {
        Some((_, unit)) => ("Vertex Area is %g mm^3\n", *unit),
        None => ("Voxel Volume is %g mm^3\n", voxel),
    };
    head.unit = unit;
    head.of_surface = areas.is_some();
    p.put_out(&doubles(what, &[widen(unit)]));
    p.put_out(b"Generating list of segmentation ids\n");
    let seg = Segmentation::of(p, seg, threads)?;
    let mut rows = rows(p, o, &seg, colours.as_ref())?;
    for (place, r) in rows.iter_mut().enumerate() {
        r.place = place;
    }
    p.put_out(format!("Found {:>3} segmentations\n", rows.len()).as_bytes());
    if rows.is_empty() {
        p.put_out(b"ERROR: no segmentations to report\n");
        return Ok(1);
    }
    p.put_out(b"Computing statistics for each segmentation\n");
    let work = Work {
        seg: &seg,
        input: input.as_deref(),
        partial: partial.as_deref(),
        unit: head.unit,
        areas: areas.as_ref().map(|(areas, _)| &areas[..]),
        threads,
    };
    let averages = work.fill(p, o, &mut rows)?;
    p.put_out(b"\n");
    let excluded = o.excluded.get();
    rows.retain(|r| (o.empty || r.count > 0) && !excluded.contains(&r.id));
    p.put_out(format!("Reporting on {:>3} segmentations\n", rows.len()).as_bytes());
    if o.debug {
        summary::say_rows(p, o, colours.is_some(), &rows);
    }
    if let Some(name) = &o.summary {
        summary::write(p, o, about, &head, colours.is_some(), &rows, name)?;
    }
    if let Some(name) = &o.colours_out {
        summary::write_colours(p, name, &rows)?;
    }
    if o.averages() {
        let input = input.as_deref().ok_or(CRASHED)?;
        summary::waves(p, o, input, &rows, &averages)?;
    }
    p.put_out(b"mri_segstats done\n");
    Ok(0)
}

/// §3.3: the holes of the two surfaces before their topology was fixed.
fn holes(p: &mut Process, o: &Options) -> Result<Option<[i64; 2]>, Stop> {
    let names = ["lh", "rh"].map(|h| {
        let name = format!("surf/{h}.orig.nofix");
        subject_file(p, o.subject.as_deref(), &name)
    });
    let mut read = [None, None];
    for (read, name) in read.iter_mut().zip(&names) {
        *read = Surface::read(p, name)?.map(|s| s.euler());
    }
    let which = match read {
        [Some(left), Some(right)] => {
            let holes = [left, right].map(|e| 1 - e / 2);
            p.put_out(b"Computing euler number\n");
            let line = format!("orig.nofix lheno = {left:>4}, rheno = {right}\n");
            p.put_out(line.as_bytes());
            let [left, right] = holes;
            let line = format!("orig.nofix lhholes = {left:>4}, rhholes = {right}\n");
            p.put_out(line.as_bytes());
            return Ok(Some(holes));
        }
        [None, None] => "lh.orig.nofix and rh.orig.nofix",
        [None, _] => "lh.orig.nofix",
        [_, None] => "rh.orig.nofix",
    };
    let line = format!("Warning: error reading{which}, not computing euler number\n");
    p.put_out(line.as_bytes());
    Ok(None)
}

/// §3.3: the segmentation.
fn segmentation(p: &mut Process, o: &Options, reader: &mut Reader) -> Result<Mri, Stop> {
    let name = match o.source() {
        Some(Source::Volume(name)) => name,
        _ => return ones(p, o),
    };
    let mut seg = load(p, reader, &name)?;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let pairs = o.replace.get();
    if !pairs.is_empty() {
        p.put_out(format!("Replacing {}\n", pairs.len()).as_bytes());
        seg = replaced(p, &seg, pairs, threads)?;
    }
    if o.erode != 0 {
        p.put_out(format!("Eroding seg {} times\n", o.erode).as_bytes());
        seg = eroded(p, seg, o.erode, threads)?;
    }
    if let Some([c, r, s]) = o.voxel {
        p.put_out(format!("Replacing seg with a single voxel at {c} {r} {s}\n").as_bytes());
        if let Some(voxels) = &mut seg.voxels {
            voxels.fill(0);
        }
        // (a voxel outside the volume: none)
        let inside = [c, r, s]
            .iter()
            .zip(extent(&seg))
            .all(|(&k, n)| (0..n).contains(&k));
        if inside {
            p.mri_set_vox_val(&mut seg, c, r, s, 0, 1.0, 0)?;
        }
    }
    Ok(seg)
}

/// `MRIreplaceList`: every label's first replacement, in a new volume of integers.
fn replaced(p: &mut Process, seg: &Mri, pairs: &[(i32, i32)], threads: usize) -> Result<Mri, Stop> {
    let mut to = std::collections::HashMap::new();
    for &(from, label) in pairs {
        to.entry(from).or_insert(label);
    }
    let from = Reading::of(p, seg, 0)?;
    let beyond = !from.all_of(threads, |v| v.abs() < 2_147_483_648.0);
    if beyond {
        // (FS-17, said)
        crate::input::to_int(p, f64::INFINITY);
    }
    let reproduce = p.mode().reproduce();
    let mut out = like(p, seg, types::INT, 1)?;
    change(p, &mut out, 0, threads, |k, values| {
        from.read(k, values);
        let mut last = (f32::NAN, 0.0);
        for v in values {
            if *v != last.0 {
                let label = label_of(*v, reproduce).0;
                last = (*v, to.get(&label).copied().unwrap_or(label) as f32);
            }
            *v = last.1;
        }
    })?;
    Ok(out)
}

/// `MRIerodeSegmentation` at a threshold of 0: a label stays where its six neighbours have it too, and
/// goes at the volume's edge.
fn eroded(p: &mut Process, mut seg: Mri, times: i32, threads: usize) -> Result<Mri, Stop> {
    let whole = Reading::of(p, &seg, 0)?.all_of(threads, |v| v.abs() < 2_147_483_648.0);
    if times < 1 || !whole {
        return match p.mri_erode_segmentation(&mut seg, Dst::New, times, 0)? {
            VolOut::New(m) => Ok(m),
            _ => Err(Stop::Exit(1)),
        };
    }
    let [w, h, d] = extent(&seg).map(|n| n as usize);
    let colours = seg.ct.take();
    for _ in 0..times {
        let mut out = p.mri_alloc_sequence(w as i32, h as i32, d as i32, seg.kind, 1)?;
        p.mri_copy_header(&seg, Some(&mut out))?;
        let from = Reading::of(p, &seg, 0)?;
        store(
            p,
            &mut out,
            0,
            (threads, w),
            || vec![0f32; w],
            |beside, k, row| {
                let (y, z) = (k / w % h, k / w / h);
                from.read(k, row);
                row.iter_mut().for_each(|v| *v = v.trunc());
                if y == 0 || z == 0 || y + 1 == h || z + 1 == d {
                    row.fill(0.0);
                    return;
                }
                let own = row.to_vec();
                for near in [k - w, k + w, k - w * h, k + w * h] {
                    from.read(near, beside);
                    for (v, (near, own)) in row.iter_mut().zip(beside.iter().zip(&own)) {
                        *v = if near.trunc() == *own { *v } else { 0.0 };
                    }
                }
                for x in 0..w {
                    if x == 0 || x + 1 == w || own[x - 1] != own[x] || own[x + 1] != own[x] {
                        row[x] = 0.0;
                    }
                }
            },
        )?;
        seg = out;
    }
    seg.ct = colours;
    Ok(seg)
}

/// `--seg-from-input`: 1 everywhere on the input's grid.
fn ones(p: &mut Process, o: &Options) -> Result<Mri, Stop> {
    let name = o.input.clone().unwrap_or_default();
    let head = b"Creating a segmentation of all 1s from ";
    p.put_out(&[&head[..], &name, b"\n"].concat());
    let Some(header) = p.read_info(&name)? else {
        p.note(&FS_1115, "an error");
        return Err(if p.mode().reproduce() {
            CRASHED
        } else {
            Stop::Exit(1)
        });
    };
    let mut seg = like(p, &header, types::FLOAT, header.nframes)?;
    if let Some(voxels) = &mut seg.voxels {
        for v in voxels.as_chunks_mut::<4>().0 {
            *v = 1f32.to_le_bytes();
        }
    }
    Ok(seg)
}

/// §3.5: the brain's volumes of the subject's cache; none, and no measure asked for, without a ribbon.
fn brain_volumes(p: &mut Process, o: &mut Options) -> Result<Option<Vec<f64>>, Stop> {
    let ribbon = subject_file(p, o.subject.as_deref(), "mri/ribbon.mgz");
    if CFile::open(&ribbon, b"r").is_err() {
        let head = b"Warning: cannot find ";
        let tail = b", not computing whole brain stats\n";
        p.put_out(&[&head[..], &ribbon, tail].concat());
        (o.white, o.cortex, o.above_tentorium) = (false, false, false);
        (o.brain_volume, o.grey, o.total_grey) = (false, false, false);
        return Ok(None);
    }
    let what = "compute the brain's volumes from its surfaces (mri_segstats without the subject's stats/brainvol.stats)";
    if o.no_cache {
        p.put_out(b"Computing Brain Volume Statistics\n");
        return Err(not_yet(p, what));
    }
    p.put_out(b"Getting Brain Volume Statistics\n");
    let folder = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    let (Some(subject), Some(folder)) = (&o.subject, folder) else {
        p.note(&FS_1113, "an error");
        if p.mode().reproduce() {
            let text = b"terminate called after throwing an instance of 'std::logic_error'\n  what():  basic_string: construction from null is not valid\n";
            p.put_err(text);
            return Err(ABORTED);
        }
        p.put_err(b"mri_segstats: the brain's volumes need --subject and SUBJECTS_DIR\n");
        return Err(Stop::Exit(1));
    };
    let mut compute = |p: &mut Process| Err(not_yet(p, what));
    let read = p.read_cached_brain_volume_stats(subject, &folder, &mut compute);
    read.map(Some)
}

/// The input and the partial volumes' intensities, one volume where they are.
type Inputs = (Option<Arc<Mri>>, Option<Arc<Mri>>);

/// The changes of the input's values, each with what is said of it.
type Steps = Vec<(Vec<u8>, Box<dyn Fn(f32) -> f32 + Sync>)>;

fn steps(o: &Options) -> Steps {
    let mut steps: Steps = Vec::new();
    if let Some(factor) = o.factor {
        let said = doubles("Multiplying input by %f\n", &[factor]);
        steps.push((said, Box::new(move |v| narrow(mul64(widen(v), factor)))));
    }
    if o.absolute {
        let said = b"Computing absolute value of input\n".to_vec();
        steps.push((said, Box::new(f32::abs)));
    }
    if o.square {
        let said = b"Computing square of input\n".to_vec();
        steps.push((said, Box::new(|v| narrow(mul64(widen(v), widen(v))))));
    }
    if o.root {
        let said = b"Computing square root of input\n".to_vec();
        steps.push((said, Box::new(|v| narrow(sqrt64(widen(v).abs())))));
    }
    steps
}

/// §3.7: the input and the volume of the partial volumes.
fn inputs(
    p: &mut Process,
    o: &Options,
    reader: &mut Reader,
    seg: &Mri,
    threads: usize,
) -> Result<Inputs, Stop> {
    let mut input = None;
    if let Some(name) = &o.input {
        let twice = o.partial.as_ref() == Some(name);
        let (mut out, mut err) = Default::default();
        let mut m = if twice {
            let read;
            (read, out, err) = apart(p, |p| load(p, reader, name));
            p.put_out(&out);
            p.put_err(&err);
            read?
        } else {
            load(p, reader, name)?
        };
        if o.frame >= m.nframes {
            let line = format!(
                "ERROR: input frame = {}, input volume only has {} frames\n",
                o.frame, m.nframes
            );
            p.put_out(line.as_bytes());
            return Err(Stop::Exit(1));
        }
        if o.registration.is_some() || o.by_header {
            m = onto_segmentation(p, o, &m, seg)?;
        }
        same_extent(p, "input", Some("input"), &m, seg)?;
        let as_read = o.registration.is_none() && !o.by_header;
        let steps = steps(o);
        // (the same volume twice, as recon-all reads norm.mgz: once is enough)
        let twice = twice && as_read && m.kind != types::FLOAT;
        let first = (twice && !steps.is_empty()).then(|| Arc::new(m.clone()));
        for (said, of) in steps {
            p.put_out(&said);
            for f in 0..m.nframes {
                change(p, &mut m, f, threads, |_, v| {
                    v.iter_mut().for_each(|v| *v = of(*v));
                })?;
            }
        }
        let m = Arc::new(m);
        if twice {
            p.put_out(&out);
            p.put_err(&err);
            return Ok((Some(m.clone()), Some(first.unwrap_or(m))));
        }
        input = Some(m);
    }
    let mut partial = None;
    if let Some(name) = &o.partial {
        let m = load(p, reader, name)?;
        same_extent(p, "PV", Some("pvvol"), &m, seg)?;
        partial = Some(Arc::new(m));
    }
    Ok((input, partial))
}

/// The input on the segmentation's grid by a registration.
fn onto_segmentation(p: &mut Process, o: &Options, m: &Mri, seg: &Mri) -> Result<Mri, Stop> {
    let registration = o.registration.as_ref();
    if let Some(r) = registration {
        p.put_out(b"Input Volume Registration:\n");
        p.matrix_print(Some(false), Some(r), 5);
    }
    let to_input = p.vox2vox_from_tkreg(&m.geom, &seg.geom, registration)?;
    p.put_out(b"Input Volume vox2vox:\n");
    p.matrix_print(Some(false), to_input.as_ref(), 5);
    p.put_out(format!("Allocating {} frames\n", m.nframes).as_bytes());
    let mut out = like(p, seg, types::FLOAT, m.nframes)?;
    p.put_out(b"Vol2Vol\n");
    let status = p.mri_vol2vol_vsm(m, &mut out, to_input.as_ref(), 0, 0.0, None, None, 0)?;
    if status != 0 {
        return Err(Stop::Exit(1));
    }
    if seg.kind == types::FLOAT {
        return Ok(out);
    }
    // (FreeSurfer's volume has the segmentation's type)
    let (mut same, threads) = (true, thread_count(p.env.get("OMP_NUM_THREADS")));
    for f in 0..m.nframes {
        let from = Reading::of(p, &out, f)?;
        same &= from.all_of(threads, |v| as_type(seg.kind, v) == v);
    }
    if same {
        return Ok(out);
    }
    let theirs = "the input's values as a voxel of the segmentation's type holds them";
    noted(p, &FS_1741, "the input's values kept as they are", theirs);
    if p.mode().reproduce() {
        for f in 0..m.nframes {
            change(p, &mut out, f, threads, |_, values| {
                values.iter_mut().for_each(|v| *v = as_type(seg.kind, *v));
            })?;
        }
    }
    Ok(out)
}

/// A value as a voxel of that type holds it.
fn as_type(kind: i32, v: f32) -> f32 {
    let held = encode(kind, v).map(|b| {
        let mut held = [0.0];
        Values::from_bytes(kind, &b).read(0, &mut held);
        held[0]
    });
    held.unwrap_or(v)
}

/// §3.7: the segmentation 0 where the mask is.
fn mask(
    p: &mut Process,
    o: &Options,
    reader: &mut Reader,
    name: &[u8],
    seg: &mut Mri,
    threads: usize,
) -> Result<(), Stop> {
    let m = load(p, reader, name)?;
    if o.mask_frame >= m.nframes {
        let line = format!(
            "ERROR: mask frame = {}, mask volume only has {} frames\n",
            o.mask_frame, m.nframes
        );
        p.put_out(line.as_bytes());
        return Err(Stop::Exit(1));
    }
    same_extent(p, "brain", None, &m, seg)?;
    let sign = o.mask_sign.as_deref().unwrap_or(b"abs");
    let threshold = o.mask_threshold.unwrap_or(0.5);
    p.put_out(if o.mask_invert {
        b"INVERTING\n"
    } else {
        b"NOT INVERTING\n"
    });
    let which = sign.first().map(u8::to_ascii_lowercase);
    let one = |v: f32| {
        let v = match which {
            Some(b'n') => -v,
            Some(b'a') => v.abs(),
            _ => v,
        };
        (v > threshold) != o.mask_invert
    };
    // the voxels that are 0, and how many of every frame are not
    let mut zero = Bits::none(extent(&m));
    let set = AtomicU64::new(0);
    let row = (m.geom.width.max(1)) as usize;
    let words = zero.words_of_row();
    for f in 0..m.nframes {
        let from = Reading::of(p, &m, f)?;
        parallel(threads, || {
            let rows = zero.words_mut().par_chunks_mut(words).enumerate();
            rows.with_min_len(256).for_each_init(
                || vec![0f32; row],
                |values, (k, words)| {
                    from.read(k * row, values);
                    let mut n = 0;
                    for (word, values) in words.iter_mut().zip(values.chunks(64)) {
                        let bits = values.iter().enumerate();
                        let bits = bits.fold(0u64, |w, (k, &v)| w | u64::from(!one(v)) << k);
                        n += values.len() as u64 - u64::from(bits.count_ones());
                        if f == o.mask_frame {
                            *word = bits;
                        }
                    }
                    set.fetch_add(n, Ordering::Relaxed);
                },
            );
        });
    }
    let set = set.into_inner();
    if set == 0 {
        p.put_out(b"WARNING: no voxels in mask meet thresholding criteria.\n");
        p.put_out(b"The output table will be empty.\n");
        let head = doubles("thresh = %g, sign = ", &[widen(threshold)]);
        let tail = format!(", inv = {}\n", i32::from(o.mask_invert));
        p.put_out(&[&head, sign, tail.as_bytes()].concat());
    }
    p.put_out(format!("There were {} voxels in the orginal mask\n", set as i32).as_bytes());
    if o.mask_erode > 0 {
        p.put_out(format!("Eroding {} voxels in 3d\n", o.mask_erode).as_bytes());
        // (a voxel stays where every voxel so near is in the mask)
        zero = zero.near(o.mask_erode as usize);
    }
    change(p, seg, 0, threads, |k, values| {
        for (k, v) in (k..).zip(values) {
            if zero.words()[k / row * words + k % row / 64] >> (k % row % 64) & 1 != 0 {
                *v = 0.0;
            }
        }
    })
}

/// §3.8: the labels to report, with their names and colours.
fn rows(
    p: &mut Process,
    o: &Options,
    seg: &Segmentation,
    colours: Option<&ColorTable>,
) -> Result<Vec<Row>, Stop> {
    let ids = o.ids.get();
    let row = |id: i32| Row {
        id,
        ..Row::default()
    };
    let Some(table) = colours else {
        let from_seg = ids.is_empty().then(|| seg.present().map(row).collect());
        return Ok(from_seg.unwrap_or_else(|| ids.iter().copied().map(row).collect()));
    };
    let entry = |id: i32| {
        let entry = usize::try_from(id).ok().and_then(|k| table.entries.get(k));
        entry.and_then(Option::as_ref).map(|e| Row {
            name: c_str(&e.name)[..c_str(&e.name).len().min(999)].to_vec(),
            colour: [e.rgbai[0], e.rgbai[1], e.rgbai[2]],
            ..row(id)
        })
    };
    if ids.is_empty() {
        return Ok((0..table.entries.len() as i32).filter_map(entry).collect());
    }
    let mut rows = Vec::with_capacity(ids.len());
    for (k, &id) in ids.iter().enumerate() {
        let outside = usize::try_from(id).map_or(true, |id| id >= table.entries.len());
        if outside {
            p.error_printf(
                codes::BAD_PARM,
                format!("CTABisEntryValid: index {id} was OOB").as_bytes(),
            );
            let defect = if k == 0 { &FS_1116 } else { &FS_1118 };
            noted(
                p,
                defect,
                "the id refused",
                "the id taken as the one before it",
            );
            if k > 0 && p.mode().reproduce() {
                // (the answer for the id before it, which was valid)
                for what in ["CTABcopyName", "CTABrgbAtIndexi"] {
                    let text = format!("{what}: index {id} was OOB");
                    p.error_printf(codes::BAD_PARM, text.as_bytes());
                }
                rows.push(row(id));
                continue;
            }
        }
        let Some(row) = entry(id) else {
            let table = o.colours.as_deref().unwrap_or(b"(null)");
            let head = format!("ERROR: cannot find seg id {id} in ");
            p.put_out(&[head.as_bytes(), table, b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        rows.push(row);
    }
    Ok(rows)
}

/// The volumes that the statistics are made of.
struct Work<'a> {
    seg: &'a Segmentation,
    input: Option<&'a Mri>,
    partial: Option<&'a Mri>,
    unit: f32,
    /// The vertices' areas, of a surface's regions.
    areas: Option<&'a [f32]>,
    threads: usize,
}

/// The mean of each frame of the input within each label's code.
type Averages = Vec<Vec<f64>>;

impl Work<'_> {
    /// §3.8 and §5: the rows' counts, volumes and statistics.
    fn fill(&self, p: &mut Process, o: &Options, rows: &mut [Row]) -> Result<Averages, Stop> {
        let seg = self.seg;
        let codes: Vec<Option<usize>> = rows.iter().map(|r| seg.code(r.id)).collect();
        let excluded = o.excluded.get();
        let mut wanted = vec![false; seg.labels.len()];
        for (r, code) in rows.iter().zip(&codes) {
            if let (Some(code), false) = (code, excluded.contains(&r.id)) {
                wanted[*code] = true;
            }
        }
        let volumes = self.volumes(p, o, &wanted)?;
        let (mut statistics, mut first) = (Vec::new(), None);
        if let Some(input) = self.input
            && !o.do_not_count
        {
            let of = OfFrame {
                values: &Reading::of(p, input, o.frame)?,
                wanted: &wanted,
                threads: self.threads,
            };
            if o.robust {
                let percent = o.percent.unwrap_or(5.0);
                statistics = seg.with(Robust { of, percent });
            } else {
                let sums = seg.with(of);
                statistics = sums.iter().map(|s| s.statistics()).collect();
                first = Some(sums);
            }
        }
        for (k, (r, code)) in rows.iter_mut().zip(&codes).enumerate() {
            let Some(code) = code.filter(|&c| wanted[c]) else {
                continue;
            };
            if o.do_not_count {
                r.count = k as i32;
                continue;
            }
            r.count = seg.counts[code] as i32;
            r.volume = match &volumes {
                Some(volumes) => volumes[code],
                None => mul32(r.count as f32, self.unit),
            };
            if let Some(s) = statistics.get(code) {
                r.of_input = *s;
                r.snr = div32(s.mean, s.std);
                if o.accumulate {
                    r.of_input.mean = mul32(s.mean, r.count as f32);
                }
            }
        }
        // the waveforms
        let mut averages = Vec::new();
        if let Some(input) = self.input.filter(|_| o.averages()) {
            for f in 0..input.nframes {
                let sums = match first.take().filter(|_| f == o.frame) {
                    Some(sums) => sums,
                    None => seg.with(OfFrame {
                        values: &Reading::of(p, input, f)?,
                        wanted: &wanted,
                        threads: self.threads,
                    }),
                };
                let of = |code: &Option<usize>| code.map_or(0.0, |c| sums[c].average());
                averages.push(codes.iter().map(of).collect());
            }
        }
        Ok(averages)
    }

    /// The labels' volumes corrected for partial volumes, by code; none without `--pv`.
    fn volumes(
        &self,
        p: &mut Process,
        o: &Options,
        wanted: &[bool],
    ) -> Result<Option<Vec<f32>>, Stop> {
        let seg = self.seg;
        let of_surface = || self.areas.map(|areas| seg.with(on_surface::Areas(areas)));
        let Some(intensity) = self.partial else {
            return Ok(of_surface());
        };
        let mut largest = 0;
        let mut border = None;
        if !o.no_border {
            largest = seg.present().fold(0, i32::max);
            let found: Border = seg.with(FindBorder {
                threads: self.threads,
            });
            let line = format!("nhits = {}, maxlabel={largest}\n", found.neighbours);
            p.put_out(line.as_bytes());
            border = Some(found);
        }
        if o.do_not_count {
            return Ok(None);
        }
        if let Some(areas) = of_surface() {
            return Ok(Some(areas));
        }
        let limit = largest.wrapping_add(1);
        let mut volumes = vec![0.0; wanted.len()];
        let mut left = wanted.to_vec();
        for code in (0..left.len()).filter(|&c| wanted[c]) {
            let label = seg.labels[code];
            if label >= limit {
                let line = format!(
                    "ERROR: MRIvoxelsInLabelWithPartialVolumeEffects()\n label {label} exceeds maximum label number {limit}\n"
                );
                p.put_out(line.as_bytes());
                (volumes[code], left[code]) = (-100_000.0, false);
            }
        }
        let values = Reading::of(p, intensity, 0)?;
        let below = AtomicBool::new(false);
        let count = seg.size.iter().product();
        let border = border.unwrap_or_else(|| {
            seg.with(FindBorder {
                threads: self.threads,
            })
        });
        let found = seg.with(Volumes {
            border: &border,
            intensity: &values,
            whole: Whole::of(&values, count, self.threads),
            wanted: &left,
            voxel: self.unit,
            lists: !o.no_border,
            limit,
            below: &below,
            threads: self.threads,
        });
        if below.load(Ordering::Relaxed) {
            let what = "the mean of the label over the voxel's window";
            p.note(&FS_469, what);
        }
        for code in (0..left.len()).filter(|&c| left[c]) {
            volumes[code] = found[code];
        }
        Ok(Some(volumes))
    }
}

/// Writes one of the files that FreeSurfer does not look at (FS-1111).
fn write_file(p: &mut Process, name: &[u8], text: &[u8]) -> Result<(), Stop> {
    let mut file = match CFile::open(name, b"w") {
        Ok(file) => file,
        Err(errno) => {
            p.errno = errno;
            p.note(&FS_1111, "an error");
            if p.mode().reproduce() {
                return Err(CRASHED);
            }
            let after = format!(" for writing\nErrno: {}\n", strerror(errno));
            p.put_out(&[b"ERROR: could not open ", name, after.as_bytes()].concat());
            return Err(Stop::Exit(1));
        }
    };
    file.write_bytes(text);
    let _ = file.close();
    Ok(())
}

/// `a / b` in `double`.
fn over(a: f64, b: f64) -> f64 {
    div64(a, b)
}
