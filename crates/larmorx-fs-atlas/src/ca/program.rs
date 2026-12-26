// SPDX-License-Identifier: Apache-2.0
//! The program (`specs/mri_ca_label.md` §4 to §6): the command line, the files, the steps, and the
//! messages in their order.

use std::io::Write;
use std::sync::Mutex;
use std::time::Instant;

use larmorx_core::defects::{
    FS_279, FS_332, FS_339, FS_341, FS_500, FS_1426, FS_1440, FS_2191, UpstreamDefects,
};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Environment, Process, system};
use rayon::prelude::*;

use super::cli::{self, Alone, Parsed, Settings};
use super::field::Field;
use super::gibbs::Gibbs;
use super::more;
use super::moved::{Moved, Onto, made, matrix, rows};
use super::order::Orders;
use super::sequence::{self, By, Forth};
use super::several::Densities;
use super::table::Table;
use super::unlikely::Unlikely;
use super::ventricles::Shapes;
use super::{
    acquisition, aqueduct, edits, gaussian, insert, interior, laplacian, lobe, map, model, pieces,
    several, wmsa,
};
use crate::cli::From;
use crate::diag::Marks;
use crate::em::cli::f;
use crate::em::model::{add_to_variances, repair_variances};
use crate::em::program::{End, scaled_to};
use crate::em::{change, files, flash, intensity};
use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::Place;
use crate::model::{NO_LEFT, NO_RIGHT};
use crate::program::base_name;
use crate::renorm::{self, Bins, Order, Stores, Structures};

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct Options {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `-threads`, else `OMP_NUM_THREADS`, else the machine's).
    pub threads: Option<usize>,
    /// Where relative names start.
    pub place: Place,
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// `<before><name>` and a new line.
fn named(p: &mut Process, before: &str, name: &[u8]) {
    p.put_out(before.as_bytes());
    p.put_out(name);
    p.put_out(b"\n");
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    options: &Options,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let mut p = Process::new(env, options.mode, out, err);
    p.progname = b"mri_ca_label".to_vec();
    let status = whole(&mut p, argv, options);
    crate::told(&mut p);
    status
}

/// The whole program: its exit status.
fn whole(p: &mut Process, argv: &[Vec<u8>], options: &Options) -> i32 {
    let start = Instant::now();
    let from_env = p
        .env
        .get("OMP_NUM_THREADS")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    let (removed, left) = p.handle_version_option(argv, b"mri_ca_label");
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    // the head of the output (§2)
    named(p, "sysname  ", &system::system_name());
    named(p, "hostname ", &system::host_name().unwrap_or_default());
    named(p, "machine  ", &system::machine_type());
    let subjects = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    named(
        p,
        "\nsetenv SUBJECTS_DIR ",
        subjects.as_deref().unwrap_or(b"(null)"),
    );
    let folder = match &options.place.0 {
        Some(d) => larmorx_fs_core::env::os_bytes(d.as_os_str()),
        None => system::working_directory().unwrap_or_default(),
    };
    named(p, "cd ", &folder);
    for a in &left {
        p.put_out(a);
        p.put_out(b" ");
    }
    p.put_out(b"\n\n");
    let given: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&given, b"mri_ca_label");
    let s = match cli::parse(p, &left, &options.place) {
        Parsed::Exit(status) => {
            p.flush();
            return status;
        }
        Parsed::Help(status) => return help(p, status),
        Parsed::Alone(alone) => {
            let status = match by_itself(p, &alone, &options.place, &command) {
                Ok(status) | Err(End::Status(status)) => status,
                Err(End::Stop(stop)) => stop.status(),
            };
            p.flush();
            return status;
        }
        Parsed::Done(s) => s,
    };
    let threads = options
        .threads
        .or(s
            .threads
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n > 0))
        .or(from_env)
        .unwrap_or_else(|| larmorx_core::parallel::resolve_threads(0));
    line(
        p,
        format!("\n== Number of threads available to for OpenMP = {threads} == "),
    );
    if let Some(o) = &s.later {
        return unsupported(p, &format!("-{o}"));
    }
    if p.env.get("BUILD_GCA_HISTO").is_some()
        && let Some(name) = s.names.first()
    {
        let status = match labels_a_node(p, name, &options.place) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        };
        p.flush();
        return status;
    }
    if s.names.len() < 4 {
        return help(p, 1);
    }
    let status = larmorx_core::parallel::with_threads(threads, || {
        match label(p, &s, &options.place, &command, start) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    });
    p.flush();
    status.unwrap_or(1)
}

/// With `BUILD_GCA_HISTO` set: how many nodes of the atlas `name` hold one label, two, and so on (those that hold the
/// unknown one alone left out), and nothing else.
fn labels_a_node(p: &mut Process, name: &[u8], place: &Place) -> Result<i32, End> {
    p.flush();
    p.put_err(&[b"reading gca from ", name, b"\n"].concat());
    p.flush();
    let atlas = atlas_from(p, name, place)?;
    if atlas.neighbours.is_none() {
        p.errno = 0;
        let text = [b"mri_ca_label: gca ", name, b" built without markov priors"].concat();
        return Err(crate::em::program::fatal(p, codes::BAD_PARM, &text));
    }
    let mut nodes: Vec<usize> = Vec::new();
    for w in atlas.class_start.windows(2) {
        let labels = &atlas.class_label[w[0] as usize..w[1] as usize];
        if nodes.len() <= labels.len() {
            nodes.resize(labels.len() + 1, 0);
        }
        nodes[labels.len()] += usize::from(!labels.is_empty() && labels != [0]);
    }
    for (count, nodes) in nodes.iter().enumerate().skip(1) {
        line(p, format!("{count} {nodes}"));
    }
    Ok(1)
}

fn unsupported(p: &mut Process, what: &str) -> i32 {
    p.flush();
    p.put_err(format!("mri_ca_label: {what} is not supported yet\n").as_bytes());
    p.flush();
    1
}

fn help(p: &mut Process, status: i32) -> i32 {
    p.put_out(super::help::HELP.as_bytes());
    p.flush();
    status
}

/// Prints a C-style fatal error and gives its exit status.
pub(super) fn fatal(p: &mut Process, code: i32, before: &str, name: &[u8]) -> End {
    let mut m = b"mri_ca_label: ".to_vec();
    m.extend_from_slice(before.as_bytes());
    m.extend_from_slice(name);
    p.error_printf(code, &m);
    p.flush();
    End::Status(larmorx_fs_core::messages::exit_status(code))
}

/// A volume's file name from the call's folder.
pub(super) fn file_name(name: &[u8], place: &Place) -> Vec<u8> {
    match place.0 {
        Some(_) => larmorx_fs_core::env::os_bytes(place.path(name).as_os_str()),
        None => name.to_vec(),
    }
}

/// The label volumes this run writes: the first input's header and the run's command line, or the
/// header of the labels it started from (`-r`).
struct Output<'a> {
    like: Mri,
    command: Option<&'a [u8]>,
    place: &'a Place,
}

impl Output<'_> {
    fn write(
        &self,
        p: &mut Process,
        labels: &[u16],
        name: &[u8],
        table: Option<larmorx_fs_core::mri::ctab::ColorTable>,
    ) -> Result<(), End> {
        let mut m = if let Some(line) = self.command {
            let g = &self.like.geom;
            let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
            p.mri_copy_header(&self.like, Some(&mut m))?;
            m.voxels = Some(bytes_of(labels));
            p.mri_add_command_line(&mut m, line);
            m
        } else {
            // (the volume that was read, its labels changed)
            let labels: Vec<i32> = labels.iter().map(|&l| i32::from(l)).collect();
            let mut m = self.like.clone();
            m.voxels = Some(as_kind(&labels, m.kind));
            m
        };
        m.ct = table;
        let status = p.mri_write(&mut m, &file_name(name, self.place), 0)?;
        if status != 0 {
            return Err(fatal(
                p,
                codes::BAD_PARM,
                "MRIwrite(",
                &[name, b") failed"].concat(),
            ));
        }
        Ok(())
    }

    /// A snapshot (§6.3).
    fn snapshot(
        &self,
        p: &mut Process,
        s: &Settings,
        labels: &[u16],
        tail: &str,
    ) -> Result<(), End> {
        let Some((_, stem)) = &s.snapshots else {
            return Ok(());
        };
        let name = [stem.as_slice(), tail.as_bytes()].concat();
        named(p, "writing snapshot to ", &name);
        self.write(p, labels, &name, None)
    }
}

/// The labels as a volume of type `kind` holds them.
fn as_kind(labels: &[i32], kind: i32) -> Vec<u8> {
    match kind {
        types::UCHAR => labels.iter().map(|&l| l as u8).collect(),
        types::SHORT => labels
            .iter()
            .flat_map(|&l| (l as i16).to_le_bytes())
            .collect(),
        types::FLOAT => labels
            .iter()
            .flat_map(|&l| (l as f32).to_le_bytes())
            .collect(),
        _ => labels.iter().flat_map(|l| l.to_le_bytes()).collect(),
    }
}

/// The labels as the file's 32-bit numbers.
fn bytes_of(labels: &[u16]) -> Vec<u8> {
    let mut out = vec![0u8; 4 * labels.len()];
    out.par_chunks_mut(4 * 4096)
        .zip(labels.par_chunks(4096))
        .for_each(|(out, labels)| {
            for (out, &l) in out.as_chunks_mut::<4>().0.iter_mut().zip(labels) {
                *out = i32::from(l).to_le_bytes();
            }
        });
    out
}

/// A volume read; `what` begins the message when it does not read.
fn volume(p: &mut Process, name: &[u8], place: &Place, what: &str) -> Result<Mri, End> {
    let name_there = file_name(name, place);
    match p.mri_read(&name_there, larmorx_fs_core::io::ftype::UNKNOWN, true)? {
        Some(m) => Ok(m),
        None => {
            p.errno = 0;
            Err(fatal(p, codes::NO_FILE, what, name))
        }
    }
}

/// A volume's values as labels.
fn labels_of(m: &Mri) -> Vec<i32> {
    intensity::values(m).into_iter().map(|v| v as i32).collect()
}

fn fits(labels: Vec<i32>) -> Vec<u16> {
    labels
        .into_iter()
        .map(|l| u16::try_from(l).unwrap_or(0))
        .collect()
}

/// §5.12's change of `labels`, with its messages; `cerebellum`: `-cblum-from-seg`'s list, for which the
/// other volume's CSF counts as nothing.
fn insert_from(p: &mut Process, labels: &mut [i32], other: &Mri, list: &[i32], cerebellum: bool) {
    line(p, "Inserting from seg");
    let mut other = labels_of(other);
    if cerebellum {
        for l in &mut other {
            if *l == 24 {
                *l = 0;
            }
        }
    }
    let n = insert::from_segmentation(labels, &other, list);
    line(p, format!("MRIinsertFromSeg() changed {n}"));
}

/// §5.11's change of `labels`, with its messages.
fn insert_white(p: &mut Process, labels: &mut [i32], dims: [usize; 3], near: i32) -> Vec<usize> {
    line(p, format!("insert_wm_bet_putctx() topo={near}"));
    let changed = insert::white_by_putamen(labels, dims, near);
    line(
        p,
        format!(
            "#INSERT_WM_BET_PUTCTX {} putamen voxels changed to WM",
            changed.len()
        ),
    );
    changed
}

/// The options that change a file and do nothing else (`-sa-...`).
fn by_itself(p: &mut Process, alone: &Alone, place: &Place, command: &[u8]) -> Result<i32, End> {
    if let Some(image) = &alone.aqueduct {
        let mut read = |name: &[u8]| {
            p.mri_read(
                &file_name(name, place),
                larmorx_fs_core::io::ftype::UNKNOWN,
                true,
            )
        };
        let (Some(labels), Some(image)) = (read(&alone.input)?, read(image)?) else {
            return Ok(1);
        };
        return aqueduct::segment(p, labels, &image, &alone.output, place);
    }
    let input = volume(p, &alone.input, place, "could not read segmentation from ")?;
    let mut labels = labels_of(&input);
    let g = &input.geom;
    let dims = [g.width, g.height, g.depth].map(|v| v as usize);
    match &alone.from {
        Some((other, list, cerebellum)) => {
            let other = volume(p, other, place, "could not read segmentation from ")?;
            insert_from(p, &mut labels, &other, list, *cerebellum);
        }
        None => {
            if let Some((how, mask)) = &alone.ventricles {
                let mask = volume(p, mask, place, "could not read mask volume from ")?;
                let to_ras = p.vg_i_to_r(&input.geom.copied())?;
                let inside = intensity::values(&mask);
                more::fix_ventricles(p, &mut labels, &inside, dims, *how, &to_ras);
            } else {
                insert_white(p, &mut labels, dims, alone.near);
            }
        }
    }
    let mut out = input;
    out.voxels = Some(as_kind(&labels, out.kind));
    let _ = command;
    if alone.says_where {
        named(p, "Writing to ", &alone.output);
    }
    let status = p.mri_write(&mut out, &file_name(&alone.output, place), 0)?;
    if alone.done {
        line(p, "mi_ca_label done");
    }
    Ok(status)
}

/// Where the image and the atlas lie to each other.
struct Placed {
    /// Each voxel's prior point.
    point: Vec<u32>,
    /// Whether a morph gave them.
    morph: bool,
    /// Whether a linear transform goes from voxels to voxels.
    voxels: bool,
    /// The way back, where it was asked for.
    forth: Option<Forth>,
}

/// Where each voxel of the image falls in the atlas (§4.1), with the transform's messages; `both`: the way
/// back too.
fn place_in_atlas(
    p: &mut Process,
    transform: &[u8],
    place: &Place,
    atlas: &Atlas,
    dims: [usize; 3],
    both: bool,
) -> Result<Placed, End> {
    let closed = |p: &mut Process| {
        let mut m = transform.to_vec();
        m.extend_from_slice(b": could not open transform");
        p.error_printf(codes::NO_FILE, &m);
        p.flush();
        End::Status(larmorx_fs_core::messages::exit_status(codes::NO_FILE))
    };
    let lower = transform.to_ascii_lowercase();
    if !(lower.ends_with(b".m3z") || lower.ends_with(b".m3d")) {
        let mut l = [[0.0f32; 4]; 4];
        for (k, row) in l.iter_mut().enumerate() {
            row[k] = 1.0;
        }
        let mut voxels = true;
        if transform != b"none" {
            let Some(lta) = p.lta_read_ex(transform, &mut From(place))? else {
                return Err(closed(p));
            };
            // (refused at its first use)
            voxels = lta.kind == larmorx_fs_core::mri::lta::lta_type::LINEAR_VOX_TO_VOX;
            if let Some(m) = lta.xforms.first().and_then(|x| x.m_l.as_ref()) {
                for (r, row) in l.iter_mut().enumerate() {
                    for (c, v) in row.iter_mut().enumerate() {
                        *v = m.at(r as i32 + 1, c as i32 + 1);
                    }
                }
            }
        }
        let mut forth = None;
        if both {
            let inverse = p.matrix_inverse(Some(&matrix(&l)), None)?;
            let inverse = made(inverse).map_or(l, |m| rows(&m));
            forth = Some(Forth::Linear(inverse));
        }
        return Ok(Placed {
            point: map::prior_points_linear(&l, dims, atlas),
            morph: false,
            voxels,
            forth,
        });
    }
    let morph = match std::fs::metadata(place.path(transform)) {
        Ok(_) => crate::invert::read_morph(transform, place),
        Err(e) => {
            named(p, "ERROR: cannot find or read ", transform);
            p.errno = e.raw_os_error().unwrap_or(2);
            return Err(closed(p));
        }
    };
    let Some(morph) = morph else {
        return Err(closed(p));
    };
    if let Some(t) = morph.cell_line(p) {
        line(p, t);
    }
    named(p, "Atlas used for the 3D morph was ", &morph.atlas.1);
    let own = [
        morph.image.0.width,
        morph.image.0.height,
        morph.image.0.depth,
    ];
    if dims.map(|v| v as i32) != own {
        let [a, b, c] = dims;
        let [d, e, f] = own;
        let text = format!(
            "mri passed volume size ( {a} {b} {c} ) is different from the one used to create M3D data ( {d} {e} {f} )\n"
        );
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, text.as_bytes());
        p.flush();
        return Err(End::Status(larmorx_fs_core::messages::exit_status(
            codes::BAD_PARM,
        )));
    }
    Ok(Placed {
        point: map::prior_points(&(&morph).into(), dims, atlas.prior_dims),
        morph: true,
        voxels: true,
        forth: both.then_some(Forth::Nodes(morph.pos)),
    })
}

/// The atlas read (§3), its error the program's end.
fn atlas_from(p: &mut Process, name: &[u8], place: &Place) -> Result<Atlas, End> {
    read_atlas(p, name, place, "could not read classifier array from ")
}

fn read_atlas(p: &mut Process, name: &[u8], place: &Place, what: &str) -> Result<Atlas, End> {
    let read = Atlas::read_with_neighbours(name, place);
    for t in read.iter().flat_map(|a| &a.said) {
        line(p, t);
    }
    read.map_err(|e| {
        if e.message.ends_with(crate::gca::NO_PRIORS) {
            p.note(&FS_339, "a file that is no atlas");
            if p.mode().reproduce() {
                p.flush();
                return End::Status(139);
            }
        }
        p.errno = e.errno;
        p.error_printf(codes::BAD_FILE, &e.message);
        fatal(p, codes::NO_FILE, what, name)
    })
}

/// An atlas of tissue parameters or of FLASH images brought to the inputs' sequences, and the inputs scaled
/// to it.
pub(crate) fn to_the_inputs(
    p: &mut Process,
    mut atlas: Atlas,
    (input, sequences): (&mut Mri, &[flash::Sequence]),
    asked: bool,
) -> Result<Atlas, End> {
    if asked || atlas.kind == flash::KIND_PARAMETERS {
        atlas = flash::from_parameters(p, &atlas, sequences, flash::Shown::default())?;
        let text = add_to_variances(&mut atlas, 1.0);
        line(p, text);
    } else if !flash::same(&atlas, sequences) {
        line(p, "GCAcreateFLASHGCAfromFlashGCA...");
        atlas = flash::from_flash(p, &atlas, sequences)?;
    }
    for t in repair_variances(&mut atlas) {
        line(p, t);
    }
    scaled_to(p, &atlas, input, false)?;
    Ok(atlas)
}

/// Everything after the command line.
fn label(
    p: &mut Process,
    s: &Settings,
    place: &Place,
    command: &[u8],
    start: Instant,
) -> Result<i32, End> {
    let mut marks = Marks::new("LARMORX_CALABEL_TIMES");
    let n = s.names.len();
    let inputs = &s.names[..n - 3];
    let (transform, atlas_name, out_name) = (&s.names[n - 3], &s.names[n - 2], &s.names[n - 1]);
    line(p, format!("reading {} input volumes", inputs.len()));
    named(p, "reading classifier array from ", atlas_name);
    let mut atlas = atlas_from(p, atlas_name, place)?;
    marks.mark("the atlas read");

    let sequenced = [flash::KIND_PARAMETERS, flash::KIND_FLASH].contains(&atlas.kind);
    let further = atlas.ninputs - atlas.ninputs.min(several::images(&atlas));
    if atlas.ninputs != inputs.len() + further && !sequenced {
        p.errno = 0;
        let text = format!(
            "gca requires {} inputs, {} specified on command line",
            atlas.ninputs,
            inputs.len()
        );
        return Err(fatal(p, codes::BAD_PARM, &text, b""));
    }
    let (mut whole, mut sequences) = (None, Vec::new());
    for (f, name) in inputs.iter().enumerate() {
        named(p, "reading input volume from ", name);
        let mut one = volume(p, name, place, "could not read input MR volume from ")?;
        if s.conform
            && let Some(m) = p.mri_conform(&one)?
        {
            one = m;
        }
        if s.weigh {
            return laplacian::weigh(p, &one, place);
        }
        sequences.push([f64::from(one.tr), one.flip_angle, f64::from(one.te)]);
        whole = Some(if inputs.len() == 1 {
            one
        } else {
            several::gather(p, whole, one, f, inputs.len())?
        });
    }
    let Some(input) = whole else {
        return Ok(help(p, 1));
    };
    marks.mark("the input read");
    let dims = [input.geom.width, input.geom.height, input.geom.depth].map(|v| v as usize);
    let sizes = [input.geom.xsize, input.geom.ysize, input.geom.zsize];
    let mut like = input;
    let [tr, te, alpha] = s.sequence;
    like.tr = tr.map_or(like.tr, |v| v as f32);
    like.te = te.map_or(like.te, |v| v as f32);
    like.flip_angle = alpha.map_or(like.flip_angle, f64::to_radians);
    for of in &mut sequences {
        of[0] = tr.map_or(of[0], |v| f64::from(v as f32));
        of[1] = alpha.map_or(of[1], f64::to_radians);
        of[2] = te.map_or(of[2], |v| f64::from(v as f32));
    }
    let mut output = Output {
        like,
        command: Some(command),
        place,
    };

    // the atlas before the labelling (§4.2)
    if s.no_right {
        crate::model::remove_hemisphere(&mut atlas, &crate::model::RIGHT_LABELS, NO_RIGHT);
    }
    if s.no_left {
        crate::model::remove_hemisphere(&mut atlas, &crate::model::LEFT_LABELS, NO_LEFT);
    }
    if s.no_cerebellum {
        crate::model::remove_cerebellum(&mut atlas);
    }
    if s.no_hypo {
        model::remove_hypointensities(&mut atlas);
    }
    if let Some(mm) = s.gaussian {
        atlas = gaussian::smooth(p, &atlas, mm);
        marks.mark("the atlas smoothed");
    }
    let weights = renorm::class_priors(&atlas);
    model::smooth_means(&mut atlas, &weights, s.smoothings.max(0) as usize);
    marks.mark("the means smoothed");
    if let Some([t1, seg]) = &s.example {
        change::example(p, &mut atlas, (t1, seg), place)?;
    }
    if let Some(name) = &s.tissue_file {
        change::tissue_file(
            p,
            &mut atlas,
            name,
            (output.like.tr, output.like.flip_angle),
            place,
        )?;
    }
    if let Some(name) = &s.likeliest {
        // (of the input as it was read: the options' sequence is not its)
        let like = &output.like;
        let mut m = files::likeliest_volume(p, &atlas, like)?;
        p.mri_add_command_line(&mut m, command);
        files::write(p, m, name, place)?;
        return Ok(0);
    }
    if !s.label_scales.is_empty() {
        // (the classes' order at each node is kept, as the renormalisations keep it)
        let scales = renorm::Scales::of_labels(&s.label_scales);
        renorm::apply_scales(&mut atlas, &scales);
    }
    if s.flash || sequenced {
        atlas = to_the_inputs(p, atlas, (&mut output.like, &sequences), s.flash)?;
    } else if s.scale_input {
        scaled_to(p, &atlas, &mut output.like, false)?;
    }
    if several::images(&atlas) < atlas.ninputs {
        output.like = several::with_derivatives(p, &atlas, output.like)?;
    }
    let stores = Stores::of(output.like.kind);
    if s.one_variance {
        for t in crate::model::regularize_covariances(&mut atlas, 1.0) {
            line(p, t);
        }
    }
    if s.regularize > 0.0 {
        for t in crate::model::regularize_covariances(&mut atlas, s.regularize) {
            line(p, t);
        }
    }
    if transform.as_slice() != b"none" {
        named(p, "reading transform from ", transform);
    }
    let both = s.by_histograms.is_some();
    let Placed {
        point,
        morph,
        voxels,
        forth,
    } = place_in_atlas(p, transform, place, &atlas, dims, both)?;
    if let Some(name) = crate::diag::text("LARMORX_CALABEL_MAP") {
        let b: Vec<u8> = point.iter().flat_map(|v| v.to_le_bytes()).collect();
        let _ = std::fs::write(name, b);
    }
    marks.mark("the map");
    if let Some(name) = &s.renormalize {
        change::renorm_file(p, &mut atlas, name, "", place)?;
    }
    if s.second {
        several::normalize_second(p, &atlas, &point, &mut output.like);
    }
    if !s.intensities.is_empty() {
        let scales =
            crate::options::read_intensities(p, &s.intensities, place).map_err(End::Status)?;
        renorm::apply_scales(&mut atlas, &scales);
    }
    if let Some(name) = &s.equalize {
        let mut other = volume(
            p,
            name,
            place,
            "could not read histogram equalization volume ",
        )?;
        // (its histograms' bins, FS-500, are read by nobody)
        let v = crate::without(p, &FS_500, |p| {
            p.mri_histo_equalize(&mut output.like, &mut other, Dst::Src, 30, 170)
        })?;
        if let VolOut::New(m) = v {
            output.like = m;
        }
    }
    for t in repair_variances(&mut atlas) {
        line(p, t);
    }
    if s.by_subjects {
        let priors = renorm::class_priors(&atlas);
        let files = (&b"ca_label"[..], place);
        acquisition::normalize(p, &mut atlas, &output.like, &priors, files)?;
    }
    if s.linear_labels {
        p.errno = 0;
        let text = b"mri_ca_label ERROR: the -l option is currently not supported. Debugging and testing needed.\n";
        p.error_printf(codes::BAD_PARM, text);
        p.flush();
        return Ok(larmorx_fs_core::messages::exit_status(codes::BAD_PARM));
    }
    let mut values = intensity::values(&output.like);
    for f in 1..atlas.ninputs {
        values.extend(intensity::frame_values(&output.like, f));
    }
    let sizes_of = sizes.map(f64::from);
    let image = if atlas.ninputs == 1 {
        Image::new(dims, sizes_of, values)
    } else {
        Image::of_several(dims, sizes_of, values)
    };
    if let Some(name) = crate::diag::text("LARMORX_CALABEL_ATLAS") {
        let both = atlas.class_mean.iter().chain(&atlas.class_cov);
        let _ = std::fs::write(
            name,
            both.flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
        );
    }
    let table = Table::new(&atlas);
    marks.mark("the table");
    label_with(
        p,
        s,
        place,
        Labelling {
            atlas,
            table,
            image,
            point,
            morph,
            voxels,
            forth,
            weights,
            stores,
            sizes,
            output,
        },
        out_name,
        start,
        marks,
    )
}

/// `-m`'s volume, with its line.
fn masking(p: &mut Process, name: &[u8], place: &Place) -> Result<Vec<f32>, End> {
    p.put_out(b"reading volume ");
    p.put_out(name);
    p.put_out(b" for masking...\n");
    let mask = volume(p, name, place, "could not read mask volume from ")?;
    Ok(intensity::values(&mask))
}

/// Real numbers of each voxel written, an image for each of `frames`, with the output's header and
/// command line.
fn image_file(
    p: &mut Process,
    like: &Output<'_>,
    name: &[u8],
    frames: Vec<Vec<f32>>,
) -> Result<(), End> {
    let g = &like.like.geom;
    let mut m = p.mri_alloc_sequence(
        g.width,
        g.height,
        g.depth,
        types::FLOAT,
        frames.len() as i32,
    )?;
    p.mri_copy_header(&like.like, Some(&mut m))?;
    m.nframes = frames.len() as i32;
    m.voxels = Some(
        frames
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
    );
    if let Some(line) = like.command {
        p.mri_add_command_line(&mut m, line);
    }
    p.mri_write(&mut m, &file_name(name, like.place), 0)?;
    Ok(())
}

/// What the labelling works on.
struct Labelling<'a> {
    atlas: Atlas,
    table: Table,
    image: Image,
    /// Each voxel's prior point.
    point: Vec<u32>,
    /// Whether a morph gave them.
    morph: bool,
    /// Whether a linear transform goes from voxels to voxels ([`Placed`]).
    voxels: bool,
    forth: Option<Forth>,
    /// The prior of each class's label at its node ([`renorm::class_priors`]).
    weights: Vec<f32>,
    stores: Stores,
    sizes: [f32; 3],
    output: Output<'a>,
}

fn field_of<'a>(
    atlas: &'a Atlas,
    table: &'a Table,
    forms: &'a Densities,
    image: &'a Image,
    point: &'a [u32],
) -> Field<'a> {
    Field {
        atlas,
        table,
        forms,
        beside: atlas.neighbours.as_ref(),
        image: &image.data,
        dims: image.dims,
        point,
    }
}

/// A linear transform between other places than voxels ends the program where it is first used.
fn needs_voxels(p: &mut Process, of: &Labelling<'_>) -> Result<(), End> {
    if of.voxels {
        return Ok(());
    }
    p.errno = 0;
    let text = b"GCAsourceVoxelToPrior: needs vox-to-vox transform";
    Err(crate::em::program::fatal(p, codes::BAD_PARM, text))
}

/// Whether voxels of two labels' mixture are looked for (§5.16), with its line.
fn mixing(p: &mut Process) -> bool {
    let asked = p.env.get("USE_PARTIAL_VOLUME_STUFF").is_some();
    if asked {
        line(p, "using partial volume calculations in labeling...");
    }
    asked
}

/// The lines of a call of §4.6.
fn unlikely_lines(p: &mut Process, counts: Vec<u64>) {
    for (i, n) in counts.into_iter().enumerate() {
        line(
            p,
            format!("{n} voxels changed in iteration {i} of unlikely voxel relabeling"),
        );
    }
}

/// The steps of the method (§4.4 to §4.11) and what follows them.
fn label_with(
    p: &mut Process,
    s: &Settings,
    place: &Place,
    mut of: Labelling<'_>,
    out_name: &[u8],
    start: Instant,
    mut marks: Marks,
) -> Result<i32, End> {
    let half = s.unlikely.map(|(w, _)| ((w - 1) / 2).max(0) as usize);
    let least = s.unlikely.map_or(0.0, |(_, v)| v as f32);
    let mut orders = Orders::new(-1, of.point.len());
    let mut densities = Densities::new(p, &of.atlas);
    let mut labels: Vec<u16>;
    let mut independent = Vec::new();
    let mut fixed: Option<Vec<bool>> = None;
    if let Some(name) = &s.previous {
        let mut before = volume(p, name, place, "could not read segmentation from ")?;
        labels = fits(labels_of(&before));
        before.voxels = None;
        (of.output.like, of.output.command) = (before, None);
        needs_voxels(p, &of)?;
        if s.regularize_mean > 0.0 {
            crate::model::regularize_means(&mut of.atlas, s.regularize_mean);
            densities = Densities::new(p, &of.atlas);
        }
    } else {
        // the first labelling (§4.4)
        line(p, "labeling volume...");
        needs_voxels(p, &of)?;
        let field = field_of(&of.atlas, &of.table, &densities, &of.image, &of.point);
        independent = field.first_labels(mixing(p));
        densities.check(p)?;
        marks.mark("the first labels");
        labels = independent.clone();
        if let Some((name, stay)) = &s.white {
            let other = volume(p, name, place, "could not read wm segmentation from ")?;
            let field = field_of(&of.atlas, &of.table, &densities, &of.image, &of.point);
            // (a voxel's bytes)
            let voxels = labels.len().max(1);
            let wide_as = other
                .voxels
                .as_ref()
                .map_or(1, |v| (v.len() / voxels).max(1));
            let bytes = other.kind != types::UCHAR && p.mode().reproduce();
            if other.kind != types::UCHAR {
                p.note(
                    &FS_1426,
                    "-wm: a segmentation that is not of bytes is read by its own type",
                );
            }
            let other = if bytes {
                more::as_bytes(&other)
            } else {
                intensity::values(&other)
            };
            let (taken, changed) = more::white_matter(&field, &mut labels, &other);
            line(p, format!("{changed} labels changed to wm"));
            if *stay {
                let mut all = vec![false; labels.len()];
                // (marked as bytes too, so a voxel's mark falls on one at a fraction of its x)
                let size = if bytes { wide_as } else { 1 };
                for &o in &taken {
                    let x = o % field.dims[0];
                    all[o - x + x / size] = true;
                }
                fixed = Some(all);
            }
        }
        of.output.snapshot(p, s, &labels, "_pre.mgz")?;
        let renormalized = s.align || s.read_renormalized.is_some();
        if let Some(name) = &s.read_renormalized {
            of.atlas = atlas_from(p, name, place)?;
        } else if s.align {
            // the renormalisation, twice (§4.5), of several inputs one after the other
            let base = beside(out_name);
            let inputs = of.atlas.ninputs;
            let apart: Vec<Image> = (0..if inputs > 1 { inputs } else { 0 })
                .map(|f| {
                    let every = of.point.len();
                    let v = of.image.data[f * every..][..every].to_vec();
                    Image::new(of.image.dims, of.image.sizes, v)
                })
                .collect();
            let images: Vec<&Image> = match &apart[..] {
                [] => vec![&of.image],
                all => all.iter().collect(),
            };
            let border = &images[0].data[..];
            let mut before: Option<renorm::Scales> = None;
            let mut structures: Vec<Option<Structures>> = (0..inputs).map(|_| None).collect();
            let laid = Mutex::default();
            let (point, stores, like) = (&of.point, of.stores, &of.output.like);
            for _ in 0..2 {
                let files = (&base[..], place);
                line(p, "renormalizing by structure alignment....");
                let mut last: Option<renorm::Scales> = None;
                for (f, &image) in images.iter().enumerate() {
                    // (FreeSurfer makes the atlas's histograms of the first input's means for every input)
                    let first: Option<Vec<f32>> = (f > 0 && p.mode().reproduce()).then(|| {
                        of.atlas
                            .class_mean
                            .iter()
                            .step_by(inputs)
                            .copied()
                            .collect()
                    });
                    let with = renorm::Input {
                        number: f,
                        first,
                        peaks: last.map(|sc| sc.peak),
                    };
                    let weights = &of.weights;
                    let sc = if of.morph {
                        let known = structures[f].take();
                        of.atlas.with_input(f, |atlas| {
                            let mut found =
                                Structures::new(atlas, image, point, stores, known, Some(border));
                            if f > 0 && stores == Stores::Bytes && p.mode().reproduce() {
                                found.empty();
                            }
                            let sc =
                                renorm::align_input(p, atlas, &mut found, weights, files, with);
                            structures[f] = Some(found);
                            sc
                        })
                    } else {
                        let start = p.mri_get_voxel_to_voxel_xform(like, like)?;
                        let onto = Onto {
                            image,
                            all: &of.image.data,
                            input: f,
                        };
                        let mut found = Moved::new(&of.atlas, onto, point, stores, start);
                        // (the ventricles' own start, §5.18)
                        found.ventricles = s.big_ventricles.then_some(Shapes {
                            like,
                            place,
                            command: of.output.command,
                            laid: &laid,
                        });
                        of.atlas.with_input(f, |atlas| {
                            renorm::align_input(p, atlas, &mut found, weights, files, with)
                        })
                    }
                    .map_err(End::Status)?;
                    marks.mark("a renormalisation");
                    if p.env.get("EXIT_AFTER_INT").is_some() {
                        return Ok(0);
                    }
                    last = Some(sc);
                }
                if inputs > 1 {
                    p.note(
                        &FS_279,
                        "-align with several inputs: each input's atlas histograms from its own means",
                    );
                    if stores == Stores::Bytes {
                        p.note(
                            &FS_341,
                            "-align with several inputs of bytes: the structures of the second and later ones",
                        );
                    }
                }
                let Some(sc) = last else { break };
                before = Some(match before {
                    None => sc,
                    Some(first) => {
                        let name = renorm::intensities_name(&base);
                        named(
                            p,
                            "saving sequentially combined intensity scales to ",
                            &name,
                        );
                        let both = combined(&first, sc);
                        renorm::write_intensities(p, &both, &name, place).map_err(End::Status)?;
                        both
                    }
                });
            }
            if let Some(name) = &s.write_renormalized {
                crate::options::write_atlas(p, &of.atlas, name, place);
            }
            if let Some(name) = &s.renormalize {
                change::renorm_file(p, &mut of.atlas, name, "", place)?;
            }
            if crate::diag::text("LARMORX_CALABEL_STOP").as_deref() == Some("renorm") {
                return Ok(0);
            }
        }
        let iterated = !renormalized && s.by_histograms.is_some();
        if let Some((how, forth)) = s.by_histograms.zip(of.forth.as_ref()).filter(|_| iterated) {
            // the atlas by the image's histograms (§5.17)
            for f in 0..of.atlas.ninputs {
                line(p, format!("renormalizing input #{f}"));
                let every = of.point.len();
                let values = &of.image.data[f * every..][..every];
                let bins = Bins::new(values, of.stores);
                let (scales, order) = match how {
                    By::Label => {
                        let priors = renorm::class_priors(&of.atlas);
                        let on = (f, values, of.image.dims);
                        let sc = sequence::by_label(p, &of.atlas, on, &bins, forth, &priors)?;
                        (sc, Order::Priors)
                    }
                    By::Tissue => {
                        if f > 0 {
                            densities = Densities::new(p, &of.atlas);
                        }
                        let field =
                            field_of(&of.atlas, &of.table, &densities, &of.image, &of.point);
                        let sc = sequence::by_tissue(p, &field, values, &bins)?;
                        (sc, Order::Middle)
                    }
                };
                of.atlas.with_input(f, |atlas| {
                    renorm::apply_scales_telling(atlas, &scales, order, None)
                });
            }
            if let Some(name) = &s.save_atlas {
                crate::options::write_atlas(p, &of.atlas, name, place);
            }
            line(p, "relabeling volume...");
        }
        if s.regularize_mean > 0.0 {
            crate::model::regularize_means(&mut of.atlas, s.regularize_mean);
        }
        if let Some(name) = s.save_atlas.as_ref().filter(|_| s.align) {
            crate::options::write_atlas(p, &of.atlas, name, place);
        }
        if renormalized || iterated || s.regularize_mean > 0.0 {
            densities = Densities::new(p, &of.atlas);
        }
        if renormalized || iterated {
            let field = field_of(&of.atlas, &of.table, &densities, &of.image, &of.point);
            labels = field.first_labels(mixing(p));
            densities.check(p)?;
            marks.mark("the labels after it");
        }
    }
    let field = field_of(&of.atlas, &of.table, &densities, &of.image, &of.point);
    if s.previous.is_none() {
        // labels unlikely at their place (§4.6; before §4.7 only after a renormalisation)
        if let Some(half) = half.filter(|_| s.align) {
            let counts = Unlikely::new(&field, &mut labels, &independent, (least, half))
                .call(half, &mut orders);
            unlikely_lines(p, counts);
            marks.mark("unlikely labels");
        }
        // single structures (§4.7 to §4.9)
        let [grey, white] = edits::grey_and_white(&field, &mut labels);
        let share = |n: u64| match grey + white {
            0 => "-nan".to_owned(),
            all => f("%2.0f", 100.0 * n as f64 / all as f64),
        };
        line(
            p,
            format!(
                "{} gm and wm labels changed (%{} to gray, %{} to white out of all changed labels)",
                grey + white,
                share(grey),
                share(white)
            ),
        );
        marks.mark("grey and white matter");
        of.output.snapshot(p, s, &labels, "_cortex.mgz")?;
        if let Some(name) = &s.temporal_lobe {
            let mut own = read_atlas(p, name, place, "could not read temporal lobe GCA file ")?;
            p.note(
                &FS_1440,
                "-tl: the temporal lobe's thin white matter labelled with its own atlas (FreeSurfer crashes)",
            );
            if p.mode().reproduce() {
                p.flush();
                return Err(End::Status(139));
            }
            if s.by_histograms.is_some() {
                lobe::take_means(&mut own, &of.atlas);
            }
            // (the transform was read and told of before)
            let mut quiet = Process::silent(p.env.clone(), p.mode());
            let transform = &s.names[s.names.len() - 3];
            let point =
                place_in_atlas(&mut quiet, transform, place, &own, field.dims, false)?.point;
            let (table, densities) = (Table::new(&own), Densities::new(p, &own));
            let field_of_lobe = field_of(&own, &table, &densities, &of.image, &point);
            let n = lobe::relabel(&field, &field_of_lobe, &mut labels);
            line(p, format!("{n} voxels of the temporal lobe changed."));
        }
        if s.hippocampus {
            let n = edits::hippocampus(&field, &mut labels);
            line(p, format!("{n} hippocampal voxels changed."));
            let n = edits::amygdala(&field, &mut labels);
            line(p, format!("{n} amygdala voxels changed."));
            marks.mark("hippocampus and amygdala");
        }
    }
    if let Some(name) = &s.before_gibbs {
        named(p, "Saving pre-gibbs to ", name);
        of.output.write(p, &labels, name, None)?;
    }
    densities.check(p)?;
    // among the neighbours (§4.10)
    if s.edges && s.previous.is_none() {
        more::pallidum(p, &field, &mut labels);
    }
    // (`-nogibbs` has no hold on a labelling that was given: observed)
    if s.gibbs || s.previous.is_some() {
        among_neighbours(
            p,
            s,
            (&field, fixed),
            &mut labels,
            &mut orders,
            &of.output,
            &mut marks,
        )?;
        if let Some(half) = half.filter(|_| s.previous.is_none()) {
            orders.forget();
            let mut u = Unlikely::new(&field, &mut labels, &independent, (least, half));
            for half in (1..=half).rev() {
                let counts = u.call(half, &mut orders);
                unlikely_lines(p, counts);
                of.output
                    .snapshot(p, s, u.labels, &format!("_un.w{half}.mgz"))?;
                marks.mark(&format!("  unlikely labels, window {}", 2 * half + 1));
            }
        }
    }
    if s.expand {
        more::expand_ventricles(p, &field, &mut labels, &of.weights);
    }
    if s.edges {
        more::cortex_edges(p, &field, &mut labels, &of.weights);
    }
    if let Some(name) = &s.mask {
        let mask = masking(p, name, place)?;
        for (l, v) in labels.iter_mut().zip(mask) {
            if v < 1.0 {
                *l = 0;
            }
        }
    }
    if s.big_ventricles {
        more::grow_ventricles(p, &field, &mut labels, &of.weights);
    }
    of.output.snapshot(p, s, &labels, "_post.mgz")?;
    // small pieces (§4.11)
    if s.previous.is_none() {
        for t in pieces::give_away(&field, &mut labels, of.sizes, s.ventricles) {
            line(p, t);
        }
        marks.mark("small pieces");
    }
    if s.hypointensities {
        if let Some([folder, name]) = &s.surfaces {
            interior::cortex_inside(
                p,
                &field,
                &mut labels,
                &of.output.like,
                [folder, name],
                place,
            )?;
        }
        wmsa::relabel(p, &field, &mut labels, &of.weights)?;
        marks.mark("hypointensities");
    }
    if let Some(name) = &s.hypo_priors {
        line(p, "working on WMSA probs now...");
        let (v, apart) = more::hypointensity_priors(&field, p.mode().reproduce());
        if apart {
            p.note(
                &FS_2191,
                "-wmsa_probs: the priors of all the hypointensities of a node, added",
            );
        }
        let name = [name.as_slice(), b".mgz"].concat();
        p.put_out(b"writing WMSA probability volume to ");
        named(p, "", &[name.as_slice(), b"...."].concat());
        image_file(p, &of.output, &name, vec![v])?;
    }
    let colours = match &of.atlas.table {
        Some((table, _)) => Some(table.clone()),
        None => p.ctab_read_default(),
    };
    if s.dysplasias {
        more::dysplasias(p, &field, &mut labels, &of.weights);
    }
    let whole_of = |labels: &[u16]| -> Vec<i32> { labels.iter().map(|&l| i32::from(l)).collect() };
    if s.white_by_putamen > 0 {
        let near = s.white_by_putamen;
        line(
            p,
            format!("Inserting WM between putamen and cortex topo={near}"),
        );
        let mut whole = whole_of(&labels);
        insert_white(p, &mut whole, field.dims, near);
        labels = fits(whole);
    }
    if let Some(how) = s.fix_ventricles {
        let to_ras = p.vg_i_to_r(&of.output.like.geom.copied())?;
        let mut whole = whole_of(&labels);
        more::fix_ventricles(p, &mut whole, field.image, field.dims, how, &to_ras);
        labels = fits(whole);
    }
    if let Some((other, list, cerebellum)) = &s.insert {
        let mut whole = whole_of(&labels);
        insert_from(p, &mut whole, other, list, *cerebellum);
        labels = fits(whole);
    }
    let (mut colours, mut lost) = (colours, None);
    if s.white_by_putamen > 0 {
        p.note(
            &FS_332,
            "-insert-wm-bet-putctx: the output keeps its colour table and command lines",
        );
        if p.mode().reproduce() {
            p.errno = 0;
            p.error_printf(codes::BAD_PARM, b"CTABdeepCopy: ct was NULL");
            colours = None;
            // (every command line stays as an empty one; the images written after it have theirs)
            let lines = of.output.like.cmdlines.len();
            let empty = vec![Vec::new(); lines];
            lost = Some((
                std::mem::replace(&mut of.output.like.cmdlines, empty),
                of.output.command.replace(b""),
            ));
        }
    }
    named(p, "writing labeled volume to ", out_name);
    of.output.write(p, &labels, out_name, colours)?;
    if let Some((lines, command)) = lost {
        (of.output.like.cmdlines, of.output.command) = (lines, command);
    }
    if let Some(name) = &s.shares {
        let v = more::shares(&field, &labels);
        let name = [name.as_slice(), b".mgz"].concat();
        named(p, "writing ordered labels and  probabilities to ", &name);
        image_file(p, &of.output, &name, v)?;
    }
    if let Some(name) = &s.likelihood {
        let mut v = more::likelihood(&field, &labels);
        if let Some(name) = &s.mask {
            let mask = masking(p, name, place)?;
            for (v, m) in v.iter_mut().zip(mask) {
                *v = if m < 1.0 { 0.0 } else { *v };
            }
        }
        named(p, "writing likelihood image to to ", name);
        // (a frame an input, the first alone filled)
        let mut frames = vec![v];
        frames.resize(of.atlas.ninputs, vec![0.0; labels.len()]);
        image_file(p, &of.output, name, frames)?;
    }
    marks.mark("the output written");
    p.print_rusage(b"mri_ca_label ");
    if let Some(name) = &s.usage_file {
        p.write_rusage(b"mri_ca_label ", &file_name(name, place));
    }
    let seconds = start.elapsed().as_secs_f64().round() as u64;
    line(
        p,
        format!(
            "mri_ca_label took {} minutes and {} seconds.",
            seconds / 60,
            seconds % 60
        ),
    );
    line(p, "mri_ca_label done");
    Ok(0)
}

/// The passes of §4.10 with their lines and snapshots; `fixed`: the voxels that keep their labels.
fn among_neighbours(
    p: &mut Process,
    s: &Settings,
    (field, fixed): (&Field<'_>, Option<Vec<bool>>),
    labels: &mut Vec<u16>,
    orders: &mut Orders,
    output: &Output<'_>,
    marks: &mut Marks,
) -> Result<(), End> {
    if s.previous.is_none() {
        line(p, "Reclassifying using Gibbs Priors");
    }
    output.snapshot(p, s, labels, "000.mgz")?;
    let mut gibbs = Gibbs::new(field, labels, s.prior, fixed);
    marks.mark("  every voxel's best label");
    let mut changed = Vec::new();
    let mut dark = Vec::new();
    for pass in 1.. {
        let before = s.shares.as_ref().map(|_| {
            let vain = gibbs.looked_at_in_vain((pass > 1).then_some(&changed[..]));
            (gibbs.labels.clone(), vain)
        });
        changed = if pass == 1 {
            gibbs.first_pass()
        } else {
            gibbs.next_pass(&changed, orders)
        };
        if let (Some(name), Some((before, vain))) = (&s.shares, before) {
            let rank = |o: usize| gibbs.rank_of(o);
            let v = more::unlikeliness(field, &before, gibbs.labels, rank, &vain, s.prior);
            let name = [name.as_slice(), format!("{:03}.mgz", pass - 1).as_bytes()].concat();
            named(p, "writing probabilities to ", &name);
            image_file(p, output, &name, vec![v])?;
        }
        marks.mark("  a pass");
        let n = changed.len();
        let mut text = format!("pass {pass}: {n} changed.");
        if pass <= 2 && n > 10_000 {
            if pass == 1 {
                dark = field.in_the_dark(s.prior);
            }
            text.push_str(&format!(
                " image ll: {}, PF={}",
                f("%2.3f", field.mean_posterior(gibbs.labels, s.prior, &dark)),
                f("%2.3f", s.prior)
            ));
            marks.mark("  the image's likelihood");
        }
        line(p, text);
        // (`-n`'s number is of the passes after the first: observed)
        let last = n <= 5000 || pass > s.passes;
        if n <= 5000 && gibbs.fixed.is_some() {
            // (which no pass comes after; not when `-n` ends them: observed)
            line(p, "removing fixed flag...");
        }
        if last {
            output.snapshot(p, s, gibbs.labels, &format!("_iter{pass}.mgz"))?;
        }
        let every = s.snapshots.as_ref().map_or(0, |(every, _)| *every);
        if last || (every > 0 && pass % every == 0) {
            output.snapshot(p, s, gibbs.labels, &format!("{pass:03}.mgz"))?;
        }
        if last {
            break;
        }
    }
    Ok(())
}

/// The output's name without its extension, its folder kept.
fn beside(out: &[u8]) -> Vec<u8> {
    let base = base_name(out);
    match out.iter().rposition(|&c| c == b'/') {
        Some(i) => [&out[..=i], &base].concat(),
        None => base,
    }
}

/// Both renormalisations together (§4.5).
fn combined(first: &renorm::Scales, second: renorm::Scales) -> renorm::Scales {
    let mut both = second;
    for l in 0..both.scale.len().min(first.scale.len()) {
        match (first.computed[l], both.computed[l]) {
            (true, true) => {
                both.offset[l] += both.scale[l] * first.offset[l];
                both.scale[l] *= first.scale[l];
            }
            (true, false) => {
                both.scale[l] = first.scale[l];
                both.offset[l] = first.offset[l];
                both.peak[l] = first.peak[l];
                both.computed[l] = true;
            }
            _ => {}
        }
    }
    both
}
