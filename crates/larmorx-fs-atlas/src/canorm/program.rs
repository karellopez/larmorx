// SPDX-License-Identifier: Apache-2.0
//! The program (`specs/mri_ca_normalize.md` §2 to §4, §7, §11): the files, the atlas made ready, the
//! passes, and the messages in their order.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use larmorx_core::defects::{
    FS_1467, FS_1468, FS_1470, FS_1471, FS_1473, FS_1477, UpstreamDefects,
};
use larmorx_core::math::Libm;
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Environment, Process};
use rayon::prelude::*;

use super::cli::{self, CRASHED, Name, Parsed, Settings, crash, read_volume, stop, with_name};
use super::field::{self, How};
use super::help::HELP;
use super::mask::{Bits, Mask};
use super::points::{Finder, Head, Points, STRUCTURES, discard_unlikely};
use super::space::Space;
use super::spread::Control;
use crate::diag::Marks;
use crate::em::change::BadLine;
use crate::em::criteria::Gaussians;
use crate::em::program::{End, fatal, file_name, line, named, scaled_to};
use crate::em::samples::{self, Samples};
use crate::em::{change, files, flash, intensity, model as likely};
use crate::gca::{Atlas, c_int};
use crate::mgh::Place;
use crate::model::{self, NO_LEFT, NO_RIGHT};
use crate::program::base_name;

const NAME: &[u8] = b"mri_ca_normalize";
/// The label an unknown sample is written with.
const UNDETERMINED: u8 = 29;
/// The labels FreeSurfer's tables of means hold.
const TABLE: u16 = 1000;

/// A line of `-renorm`'s list without a label and an intensity.
const BAD_LINE: BadLine = BadLine {
    first: &FS_1477,
    later: &FS_1471,
    text: |n, name| {
        let line = format!(": line {n} does not hold a label and an intensity");
        [b": ".as_slice(), name, line.as_bytes()].concat()
    },
};

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct Options {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `OMP_NUM_THREADS`, else the machine's).
    pub threads: Option<usize>,
    /// Where relative names start.
    pub place: Place,
}

/// Standard output as the C library keeps it: written 4,096 bytes at a time, so that a crash loses the rest.
struct Kept {
    to: Box<dyn Write + Send>,
    held: Vec<u8>,
}

#[derive(Clone)]
pub(crate) struct Buffer(Arc<Mutex<Kept>>);

/// What the C library holds of a program's output.
const BLOCK: usize = 4096;

impl Buffer {
    fn with<T>(&self, f: impl FnOnce(&mut Kept) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn new(to: Box<dyn Write + Send>) -> Buffer {
        Buffer(Arc::new(Mutex::new(Kept {
            to,
            held: Vec::new(),
        })))
    }

    /// What was not written yet is lost.
    pub(crate) fn lose(&self) {
        self.with(|k| k.held.clear());
    }
}

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.with(|k| {
            k.held.extend_from_slice(bytes);
            if k.held.len() > BLOCK {
                let all = (k.held.len() - 1) / BLOCK * BLOCK;
                k.to.write_all(&k.held[..all])?;
                k.held.drain(..all);
            }
            Ok(bytes.len())
        })
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.with(|k| {
            k.to.write_all(&k.held)?;
            k.held.clear();
            k.to.flush()
        })
    }
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    options: &Options,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let from_env = env
        .get("OMP_NUM_THREADS")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    let buffer = Buffer::new(out);
    let mut p = Process::new(env, options.mode, Box::new(buffer.clone()), err);
    p.progname = NAME.to_vec();
    let (removed, left) = p.handle_version_option(argv, NAME);
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    let given: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&given, NAME);
    let threads = options
        .threads
        .or(from_env)
        .unwrap_or_else(|| larmorx_core::parallel::resolve_threads(0));
    let status = larmorx_core::parallel::with_threads(threads, || {
        let parsed = cli::parse(&mut p, &left, &options.place);
        let done = match parsed {
            Ok(Parsed::Help) => {
                p.put_out(HELP.as_bytes());
                Ok(0)
            }
            Ok(Parsed::Done(s)) => normalize(&mut p, *s, &options.place, &command),
            Err(e) => Err(e),
        };
        match done {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    })
    .unwrap_or(1);
    if status == CRASHED {
        buffer.lose();
    }
    crate::told(&mut p);
    status
}

fn whole(v: VolOut, or: Mri) -> Mri {
    match v {
        VolOut::New(m) => m,
        _ => or,
    }
}

/// `<program>: could not <what> <name><after>`, status 255.
fn cannot_read(p: &mut Process, what: &str, name: &Name, after: &str) -> End {
    p.errno = 0;
    let text = with_name(&format!(": could not {what} "), name, after);
    stop(p, codes::NO_FILE, &text)
}

/// The inputs side by side, and what each output keeps of its own input.
struct Inputs {
    all: Mri,
    /// TR, flip angle, TE.
    sequences: Vec<flash::Sequence>,
}

/// Everything after the options.
fn normalize(p: &mut Process, mut s: Settings, place: &Place, command: &[u8]) -> Result<i32, End> {
    let mut marks = Marks::new("LARMORX_CANORM_TIMES");
    if s.write_passes {
        // (every mask then says so)
        p.gdiag |= DIAG_WRITE;
    }
    let given = s.names.len();
    if given < 4 {
        let text = [
            b"usage: ".as_slice(),
            &p.progname,
            b" [<options>] <inbrain1> <inbrain2> ... <atlas> <transform file> <output1> <output2> ...\n",
        ]
        .concat();
        return Err(fatal(p, codes::BAD_PARM, &text));
    }
    let n = (given - 1) / 2;
    if given % 2 == 1 {
        p.note(
            &FS_1473,
            "one output fewer than inputs ends the program (FreeSurfer crashes when it writes the last)",
        );
        if !p.mode().reproduce() {
            p.flush();
            let text = [
                p.progname.as_slice(),
                format!(
                    ": {given} arguments after the options: expected the inputs, the atlas, the transform and as many outputs as inputs\n"
                )
                .as_bytes(),
            ]
            .concat();
            p.put_err(&text);
            return Err(End::Status(1));
        }
    }
    let plural = if n > 1 { "s" } else { "" };
    line(p, format!("reading {n} input volume{plural}"));
    let names = std::mem::take(&mut s.names);
    let (inputs, rest) = names.split_at(n);
    let (atlas_name, transform_name, outputs) = (&rest[0], &rest[1], &rest[2..]);
    let mut control = match &s.read_control {
        Some(name) => Some(
            read_volume(p, name, place)?
                .ok_or_else(|| cannot_read(p, "read precomputed control points from", name, ""))?,
        ),
        None => None,
    };
    let start = Instant::now();
    named(p, "reading atlas from '", atlas_name, "'...");
    p.flush();
    if let Some(name) = &s.long {
        let seg = read_volume(p, name, place)?
            .ok_or_else(|| cannot_read(p, "read segmentation volume", name, ""))?;
        control = Some(long_control(p, seg)?);
    }
    let mut ready = None;
    if s.seg.is_none() {
        ready = Some(read_atlas(p, &s, (atlas_name, transform_name), n, place)?);
        marks.mark("the atlas read");
    }
    if s.long.is_some() {
        match &mut ready {
            Some((atlas, _)) => {
                if atlas.class_label.iter().any(|&l| l >= TABLE) {
                    p.note(&FS_1467, "a label of 1000 or more in the atlas's means");
                }
                model::regularize_means(atlas, 0.5);
            }
            None => {
                p.note(
                    &FS_1468,
                    "-long with -seg goes on without the atlas's means (FreeSurfer crashes)",
                );
                if p.mode().reproduce() {
                    return Err(crash());
                }
            }
        }
    }
    let Inputs {
        all: mut head,
        sequences,
    } = read_inputs(p, &s, inputs, &mut control, place)?;
    p.mri_add_command_line(&mut head, command);
    marks.mark("the inputs read and masked");
    if let Some((atlas, transform)) = &mut ready {
        to_the_inputs(p, &s, atlas, &mut head, &sequences, place)?;
        marks.mark("the intensities scaled");
        let mut frames = intensity::frames(&head);
        head.voxels = None;
        if let Some(seg) = s.aseg.take() {
            field::from_segmentation(p, &head, &mut frames, &seg)?;
            marks.mark("the segmentation's normalisation");
        }
        by_atlas(
            p,
            &s,
            atlas,
            transform.take(),
            (&head, &mut frames),
            &mut control,
            place,
            &mut marks,
        )?;
        head.voxels = Some(field::stored_as(&frames, head.kind));
    } else {
        // (-aseg's segmentation where both are given: -seg's is not read then)
        let name = s.seg.take().unwrap_or_default();
        let seg = match s.aseg.take() {
            Some(m) => *m,
            None => read_volume(p, &name, place)?
                .ok_or_else(|| cannot_read(p, "read segmentation volume", &name, "...\n"))?,
        };
        let mut frames = intensity::frames(&head);
        field::from_segmentation(p, &head, &mut frames, &seg)?;
        head.voxels = Some(field::stored_as(&frames, head.kind));
    }
    for i in 0..n {
        let output = outputs.get(i);
        if output.is_none() {
            // (the crash of a name past the arguments)
            return Err(crash());
        }
        let output = output.cloned();
        line(
            p,
            with_name("writing normalized volume to ", &output, "..."),
        );
        let [tr, angle, te] = sequences[i];
        (head.tr, head.flip_angle, head.te) = (tr as f32, angle, te as f32);
        let to = file_name(output.as_deref().unwrap_or_default(), place);
        if p.mri_write_frame(&head, &to, i as i32)? != 0 {
            let text = with_name(": could not write normalized volume to ", &output, "");
            return Err(stop(p, codes::BAD_FILE, &text));
        }
    }
    marks.mark("  the volumes written");
    if let Some(name) = &s.write_control {
        line(p, with_name("writing control points to ", name, ""));
        if let Some(control) = &mut control {
            let Some(name) = name else {
                return Err(crash());
            };
            p.mri_write(control, &file_name(name, place), 0)?;
        }
    }
    marks.mark("the outputs");
    line(p, "freeing GCA...done.");
    let seconds = p.nint(f64::from(start.elapsed().as_millis() as f32 / 1000.0));
    line(
        p,
        format!(
            "normalization took {} minutes and {} seconds.",
            seconds / 60,
            seconds % 60
        ),
    );
    Ok(0)
}

/// `-long`'s control points: the inner voxels of a segmentation's structures.
fn long_control(p: &mut Process, seg: Mri) -> Result<Mri, End> {
    let g = seg.geom.clone();
    let labels = intensity::values(&seg);
    let mut out = vec![0f32; labels.len()];
    let dims = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
    for label in STRUCTURES.map(f32::from) {
        let one = Bits::of(&labels, dims, |l| l == label)
            .narrower()
            .narrower();
        if p.gdiag != 0 {
            line(p, "MRImask(): AllowDiffGeom = 1");
        }
        for (out, _) in out.iter_mut().zip(one.each()).filter(|v| v.1) {
            *out = label;
        }
    }
    let mut m = p.mri_alloc(g.width, g.height, g.depth, seg.kind, 1, true)?;
    p.mri_copy_header(&seg, Some(&mut m))?;
    m.nframes = 1;
    let mut bytes = Vec::new();
    for v in out {
        intensity::store(&mut bytes, v, seg.kind);
    }
    m.voxels = Some(bytes);
    Ok(m)
}

type Ready = (Atlas, Option<larmorx_fs_core::io::transform::Transform>);

/// The atlas and the transform read, and the atlas's edits (§2 item 4).
fn read_atlas(
    p: &mut Process,
    s: &Settings,
    (name, transform): (&[u8], &[u8]),
    inputs: usize,
    place: &Place,
) -> Result<Ready, End> {
    let read = Atlas::read(name, place);
    for t in read.iter().flat_map(|a| &a.said) {
        line(p, t);
    }
    let mut atlas = match read {
        Ok(a) => a,
        Err(e) => {
            p.errno = e.errno;
            p.error_printf(codes::BAD_FILE, &e.message);
            p.errno = e.errno;
            let text = [b": could not open GCA ".as_slice(), name, b".\n"].concat();
            return Err(stop(p, codes::NO_FILE, &text));
        }
    };
    named(p, "reading transform from '", transform, "'...");
    if atlas.ninputs != inputs {
        p.errno = 0;
        let text = format!(
            "gca has {} frames, but {inputs} inputs specified\n",
            atlas.ninputs
        );
        return Err(fatal(p, codes::BAD_PARM, text.as_bytes()));
    }
    p.flush();
    let Some(read) = p.transform_read(&file_name(transform, place))? else {
        let text = [b": could not open xform file ".as_slice(), transform].concat();
        return Err(stop(p, codes::BAD_PARM, &text));
    };
    if s.novar {
        model::no_variances(&mut atlas);
    }
    if s.no_left {
        model::remove_hemisphere(&mut atlas, &model::LEFT_LABELS, NO_LEFT);
    }
    if s.no_right {
        model::remove_hemisphere(&mut atlas, &model::RIGHT_LABELS, NO_RIGHT);
    }
    if s.no_cerebellum {
        model::remove_cerebellum(&mut atlas);
    }
    if let Some(name) = &s.renorm {
        let Some(name) = name else {
            return Err(crash());
        };
        change::renorm_file_as(p, &mut atlas, name, "...", place, &BAD_LINE)?;
    }
    Ok((atlas, Some(read)))
}

/// The inputs, positive and masked, side by side (§3).
fn read_inputs(
    p: &mut Process,
    s: &Settings,
    names: &[Vec<u8>],
    control: &mut Option<Mri>,
    place: &Place,
) -> Result<Inputs, End> {
    let mut marks = Marks::new("LARMORX_CANORM_TIMES");
    let mut all: Option<Mri> = None;
    let mut sequences = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        named(p, "reading input volume from ", name, "...");
        let name = Some(name.clone());
        let mut m = read_volume(p, &name, place)?
            .ok_or_else(|| cannot_read(p, "read input MR volume from", &name, ""))?;
        marks.mark("  an input read");
        if !matches!(m.kind, types::UCHAR | types::USHRT) {
            let v = p.mri_make_positive(&mut m, Dst::Src)?;
            m = whole(v, m);
        }
        if let Some(first) = &all
            && first.kind == types::UCHAR
            && m.kind != types::UCHAR
            && let Some(bytes) = p.mri_change_type(&m, types::UCHAR, 0.0, 255.0, 0)?
        {
            m = bytes;
        }
        let g = m.geom.clone();
        if i == 0 && s.write_control.is_some() && control.is_none() {
            let frames = 2 * s.passes;
            let mut c = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, frames)?;
            p.mri_copy_header(&m, Some(&mut c))?;
            c.nframes = frames;
            *control = Some(c);
        }
        if let Some(v) = s.alpha.filter(|&v| v > 0.0) {
            m.flip_angle = v;
        }
        if let Some(v) = s.tr.filter(|&v| v > 0.0) {
            m.tr = v as f32;
        }
        if let Some(v) = s.te.filter(|&v| v > 0.0) {
            m.te = v as f32;
        }
        sequences.push([f64::from(m.tr), m.flip_angle, f64::from(m.te)]);
        if all.is_none() {
            let mut one =
                p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, names.len() as i32)?;
            p.mri_copy_header(&m, Some(&mut one))?;
            one.nframes = names.len() as i32;
            all = Some(one);
        }
        m = masked(p, s, m, place)?;
        marks.mark("  masked");
        if let Some(all) = &mut all {
            if names.len() == 1 && m.nframes == 1 {
                all.voxels = m.voxels.take();
                continue;
            }
            p.mri_copy_frame(&mut m, Dst::Given(all), 0, i as i32)?;
        }
    }
    match all {
        Some(all) => Ok(Inputs { all, sequences }),
        None => Err(End::Status(1)),
    }
}

/// An input without what its masks leave out.
fn masked(p: &mut Process, s: &Settings, mut m: Mri, place: &Place) -> Result<Mri, End> {
    if let Some(name) = &s.mask {
        let mask = read_volume(p, name, place)?
            .ok_or_else(|| cannot_read(p, "open mask volume", name, ".\n"))?;
        let how = Mask {
            keep_edits: s.keep_edits,
            dilations: s.dilations,
        };
        m = how.applied(p, m, mask)?;
    }
    if let Some((name, aparc, least)) = &s.t2 {
        let Some(t2) = read_volume(p, name, place)? else {
            p.note(
                &FS_1470,
                "the T2 volume's name in its message (FreeSurfer's is the mask's)",
            );
            let told = if p.mode().reproduce() {
                s.mask.clone().unwrap_or_default()
            } else {
                name.clone()
            };
            return Err(cannot_read(p, "open T2 mask volume", &told, ".\n"));
        };
        let aparc = match aparc {
            Some(name) => Some(
                read_volume(p, name, place)?
                    .ok_or_else(|| cannot_read(p, "open aparc+aseg volume", name, ".\n"))?,
            ),
            None => None,
        };
        let told = p.gdiag != 0;
        if let Some(status) = crate::t2mask::mask(p, &mut m, &t2, aparc.as_ref(), *least, told)? {
            return Err(End::Status(status));
        }
    }
    Ok(m)
}

/// The atlas mapped to the inputs' sequences and the inputs to its intensities (§4).
fn to_the_inputs(
    p: &mut Process,
    s: &Settings,
    atlas: &mut Atlas,
    head: &mut Mri,
    sequences: &[flash::Sequence],
    place: &Place,
) -> Result<(), End> {
    let frames = sequences.len();
    if atlas.kind == flash::KIND_PARAMETERS {
        line(
            p,
            format!("mapping T1/PD atlas into {frames}-dimensional FLASH space atlas"),
        );
        *atlas = flash::from_parameters(
            p,
            atlas,
            sequences,
            flash::Shown::default(),
            flash::Triangle::Lower,
        )?;
        let text = likely::add_to_variances(atlas, 1.0);
        line(p, text);
        for t in likely::repair_variances(atlas) {
            line(p, t);
        }
    } else if atlas.kind == flash::KIND_FLASH {
        if atlas.ninputs != frames || !flash::same(atlas, sequences) {
            line(
                p,
                format!(
                    "mapping {}-dimensional flash atlas into {frames}-dimensional input space",
                    atlas.ninputs
                ),
            );
            *atlas = flash::from_flash(p, atlas, sequences, flash::Triangle::Lower)?;
            for t in likely::repair_variances(atlas) {
                line(p, t);
            }
        }
        if s.novar {
            model::no_variances(atlas);
        }
    }
    let told = p.gdiag != 0;
    scaled_to(p, atlas, head, told)?;
    if let Some([t1, seg]) = &s.example {
        let (Some(t1), Some(seg)) = (t1, seg) else {
            return Err(crash());
        };
        change::example(p, atlas, (t1, seg), place)?;
    }
    if let Some(name) = &s.tissue_file {
        let Some(name) = name else {
            return Err(crash());
        };
        change::tissue_file(p, atlas, name, (head.tr, head.flip_angle), place)?;
    }
    Ok(())
}

/// The volume of samples: each one's label at its voxel, on the head's grid.
fn labels_volume(
    p: &mut Process,
    space: &Space,
    head: &Mri,
    name: &[u8],
    place: &Place,
    points: &mut dyn Iterator<Item = (i32, [i32; 3], &mut [i32; 3])>,
) -> Result<(), End> {
    let [w, h, d] = space.dims;
    let mut out = vec![0u8; w * h * d];
    for (label, point, voxel) in points {
        if let Some(v) = space.strictly(point) {
            *voxel = v;
            let o = (v[2] as usize * h + v[1] as usize) * w + v[0] as usize;
            out[o] = if label == 0 {
                UNDETERMINED
            } else {
                label as u8
            };
        }
    }
    let m = files::volume(p, head, None, files::Voxels::Bytes(out))?;
    named(p, "writing samples to ", name, "");
    p.flush();
    files::write(p, m, name, place)?;
    Ok(())
}

/// Each prior point's voxel as a sample starts with it (§6.2).
fn first_voxels(atlas: &Atlas, samples: &Samples) -> Vec<[i32; 3]> {
    let by = [0, 1, 2].map(|a| f64::from(atlas.prior_spacing) / f64::from(atlas.geometry.sizes[a]));
    (0..samples.len())
        .map(|i| [0, 1, 2].map(|a| (f64::from(samples.point[a][i]) * by[a]) as i32))
        .collect()
}

/// The passes with the atlas's control points (§7).
#[allow(clippy::too_many_arguments)]
fn by_atlas(
    p: &mut Process,
    s: &Settings,
    atlas: &Atlas,
    transform: Option<larmorx_fs_core::io::transform::Transform>,
    (volume, frames): (&Mri, &mut Vec<Vec<f32>>),
    control: &mut Option<Mri>,
    place: &Place,
    marks: &mut Marks,
) -> Result<(), End> {
    let most = likely::most_likely(atlas);
    let near = likely::Near::new(atlas, &most, 1);
    let (samples, without) = samples::every(atlas, &most, &near);
    if without > 0 {
        line(p, "*".repeat(38));
        line(p, format!("those with gc cannot be found = {without}"));
        line(p, "*".repeat(38));
    }
    line(p, format!("using {} sample points...", samples.len()));
    let Some(mut transform) = transform else {
        return Err(End::Status(1));
    };
    p.transform_invert(&mut transform, Some(volume))?;
    let to_voxels = larmorx_fs_core::mri::lta::lta_type::LINEAR_VOX_TO_VOX;
    if let larmorx_fs_core::io::transform::Map::Array(a) = &transform.map
        && a.kind == to_voxels
    {
        line(p, "INFO: compute sample coordinates transform");
        let m = a.xforms.first().and_then(|x| x.m_l.clone());
        p.matrix_print(Some(false), m.as_ref(), 5);
    }
    line(p, "INFO: transform used");
    let space = Space::new(p, atlas, volume, transform)?;
    marks.mark("the samples and the transform");
    let mut voxel = first_voxels(atlas, &samples);
    let point = |i: usize| [0, 1, 2].map(|a| i32::from(samples.point[a][i]));
    voxel
        .par_iter_mut()
        .with_min_len(4096)
        .enumerate()
        .for_each(|(i, v)| {
            if let Some(to) = space.strictly(point(i)) {
                *v = to;
            }
        });
    if let Some(name) = &s.all_samples {
        let Some(name) = name else {
            return Err(crash());
        };
        let mut all = voxel
            .iter_mut()
            .enumerate()
            .map(|(i, v)| (i32::from(samples.label[i]), point(i), v));
        labels_volume(p, &space, volume, name, place, &mut all)?;
    }
    if let Some(v) = s.voxel.filter(|v| v[0] >= 0) {
        let n = space.node_at(space.near_any(v).point);
        line(
            p,
            format!(
                "source voxel ({}, {}, {}) maps to prior ({}, {}, {})",
                v[0], v[1], v[2], n[0], n[1], n[2]
            ),
        );
    }
    marks.mark("the samples' voxels");
    let finder = Finder {
        atlas,
        space: &space,
        samples: &samples,
        voxel: &voxel,
        prior: s.prior,
        gauss: (atlas.ninputs > 1).then(|| Gaussians::new(&samples, p.mode().reproduce())),
        libm: Libm::quiet(p.mode()),
    };
    let structures: Vec<_> = if s.long.is_none() && s.read_control.is_none() {
        STRUCTURES.map(|l| finder.structure(l)).into()
    } else {
        Vec::new()
    };
    marks.mark("the structures");
    let base = s
        .all_samples
        .as_ref()
        .map(|name| base_name(name.as_deref().unwrap_or_default()));
    let all_shown: Vec<_> = STRUCTURES
        .iter()
        .take(if base.is_some() { structures.len() } else { 0 })
        .map(|&l| finder.shown(l))
        .collect();
    let mut head = Head::new(space.dims, std::mem::take(frames));
    let mut work = Control::new(space.dims);
    for n in 1..=s.passes {
        let mut points = Points::default();
        if s.long.is_some() || s.read_control.is_some() {
            if let Some(c) = &*control {
                let frame = if s.long.is_some() { 0 } else { n - 1 };
                points = points_of(p, c, frame, &space, atlas.ninputs)?;
                if s.long.is_some() {
                    points.take_class_means(atlas, &space);
                }
            }
        } else {
            for (k, one) in structures.iter().enumerate() {
                let mut shown = all_shown.get(k).cloned();
                let mut own = finder.find(p, one, &head, n, shown.as_mut())?;
                if let (Some(base), Some(shown)) = (&base, &shown)
                    && !one.is_empty()
                {
                    structure_files(p, volume, base, one.label, shown, place)?;
                }
                discard_unlikely(p, &mut own, one.label, &head, s.limits())?;
                if s.write_control.is_some()
                    && let Some(c) = control
                {
                    write_points(p, c, &own, n, atlas.ninputs)?;
                }
                points.append(own);
                marks.mark("a structure's points");
            }
        }
        if points.is_empty() {
            line(
                p,
                format!("skipping region {n} with no control points detected"),
            );
            continue;
        }
        line(
            p,
            format!(
                "using {} total control points for intensity normalization...",
                points.len()
            ),
        );
        if let Some(name) = &s.used_samples {
            let Some(name) = name else {
                return Err(crash());
            };
            points_volume(p, &space, volume, name, place, &mut points)?;
        }
        let how = How {
            points: s.points.as_ref(),
            only: s.only_points,
            sigma: s.sigma,
            place,
        };

        let mut none = Points::default();
        let used = if s.only_points {
            &mut none
        } else {
            &mut points
        };
        field::from_points(p, &how, (atlas, &space), used, volume, &mut head, &mut work)?;
        marks.mark("the field");
        if s.write_passes {
            let name = format!("norm{n}.mgz");
            line(p, format!("writing normalized volume to {name}..."));
            let mut m = volume.clone();
            m.voxels = Some(field::stored_as(&head.frames, volume.kind));
            files::write(p, m, name.as_bytes(), place)?;
            let name = format!("norm_samples{n}.mgz");
            points_volume(p, &space, volume, name.as_bytes(), place, &mut points)?;
        }
    }
    *frames = head.frames;
    Ok(())
}

fn points_volume(
    p: &mut Process,
    space: &Space,
    head: &Mri,
    name: &[u8],
    place: &Place,
    points: &mut Points,
) -> Result<(), End> {
    let Points {
        label,
        voxel,
        point,
        ..
    } = points;
    let mut all = label
        .iter()
        .zip(point.iter())
        .zip(voxel.iter_mut())
        .map(|((&l, &p), v)| (l, p, v));
    labels_volume(p, space, head, name, place, &mut all)
}

/// `-fsamples`' two files of a structure.
fn structure_files(
    p: &mut Process,
    head: &Mri,
    base: &[u8],
    label: u16,
    shown: &super::points::Shown,
    place: &Place,
) -> Result<(), End> {
    let structure = crate::names::label_name(i32::from(label));
    for (what, end, v) in [
        ("sample points", "labels", &shown.taken),
        ("label priors", "priors", &shown.prior),
    ] {
        let name = [base, format!("_init_label{label}.{end}.mgz").as_bytes()].concat();
        named(
            p,
            &format!("writing initial {what} for {structure} to "),
            &name,
            "",
        );
        let m = files::volume(p, head, None, files::Voxels::Reals(vec![v.clone()]))?;
        files::write(p, m, &name, place)?;
    }
    Ok(())
}

/// The control points a frame of a control-point volume holds (§7).
fn points_of(
    p: &mut Process,
    c: &Mri,
    frame: i32,
    space: &Space,
    inputs: usize,
) -> Result<Points, End> {
    let [w, h, d] = [c.geom.width, c.geom.height, c.geom.depth];
    let mut points = Points::default();
    let half = c.nframes / 2;
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let label = c_int(f64::from(p.mri_get_vox_val(c, x, y, z, frame, 0)?));
                if label <= 0 {
                    continue;
                }
                let mean = p.mri_get_vox_val(c, x, y, z, frame + half, 0)?;
                let v = [x, y, z];
                let inside = (0..3).all(|a| (v[a] as usize) < space.dims[a]);
                let point = if inside {
                    let near = space.near(v.map(|v| v as usize));
                    if near.outside {
                        [0; 3]
                    } else {
                        near.point.map(|v| v as i32)
                    }
                } else {
                    [0; 3]
                };
                points.label.push(label);
                points.voxel.push(v);
                points.point.push(point);
                points.mean.push(mean);
                points.mean.resize(points.label.len() * inputs, 0.0);
            }
        }
    }
    Ok(points)
}

/// A structure's points written into the control-point volume's frames of a pass.
fn write_points(
    p: &mut Process,
    c: &mut Mri,
    points: &Points,
    pass: i32,
    inputs: usize,
) -> Result<(), End> {
    let half = c.nframes / 2;
    for (i, &[x, y, z]) in points.voxel.iter().enumerate() {
        p.mri_set_vox_val(c, x, y, z, pass - 1, points.label[i] as f32, 0)?;
        p.mri_set_vox_val(c, x, y, z, pass - 1 + half, points.mean[i * inputs], 0)?;
    }
    Ok(())
}
