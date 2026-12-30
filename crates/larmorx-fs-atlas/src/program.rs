// SPDX-License-Identifier: Apache-2.0
//! The program (spec §1 to §5): the command line, the files, the model, the registration and the
//! messages in their order.

use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use larmorx_core::defects::{FS_2326, UpstreamDefects};
use larmorx_fs_core::files::last_separator;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Environment, Process};

use crate::ca::map;
use crate::ca::several;
use crate::careg;
use crate::careg::align::Next;
use crate::careg::forms::Forms;
use crate::cli::{self, Parsed, Settings};
use crate::descent::{self, RegSettings};
use crate::em::affine::single;
use crate::em::change;
use crate::em::cli::Rows;
use crate::em::program::{End, fatal, file_name, named};
use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::Place;
use crate::model;
use crate::morph::{self, Morph, NodesOf, Written};
use crate::options;
use crate::reg::{Counters, Gaussians, Reg};
use crate::renorm;

use crate::help::HELP;

/// How far a run goes: the whole program, or (while the registration is being written) the
/// initial morph alone, written as the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The initial morph (§4.3) written without registering.
    InitialMorph,
    /// The whole program.
    Full,
    /// The first `n` registrations (1 to 3; the renormalisation after the first included), their
    /// morph written as the result (a diagnostic).
    Registrations(u8),
}

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct RunOptions {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `-threads`, else `OMP_NUM_THREADS`, else the machine's).
    pub threads: Option<usize>,
    pub stage: Stage,
    /// Where relative names start.
    pub place: Place,
}

/// The status a shell gives a program that a signal 11 ended.
pub(crate) const CRASH: i32 = 139;

/// Standard output, held back while the options are read: a crash there loses what they have said, which FreeSurfer's
/// program had still in its buffer.
#[derive(Clone)]
struct Held(Arc<Mutex<(Option<Vec<u8>>, Out)>>);

type Out = Box<dyn Write + Send>;

impl Held {
    fn new(out: Out) -> Held {
        Held(Arc::new(Mutex::new((Some(Vec::new()), out))))
    }

    /// What was held back is written, and all that follows as it comes.
    fn go_on(&self) {
        let mut to = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(said) = to.0.take() {
            let _ = to.1.write_all(&said);
        }
    }
}

impl Write for Held {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut to = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut to.0 {
            Some(said) => said.write(bytes),
            None => to.1.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut to = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if to.0.is_some() { Ok(()) } else { to.1.flush() }
    }
}

/// The output morph's base name: without its folders and its last extension (§2.1 step 5).
pub fn base_name(out: &[u8]) -> Vec<u8> {
    let file = match last_separator(out) {
        Some(i) => &out[i + 1..],
        None => out,
    };
    match file.iter().rposition(|&c| c == b'.') {
        Some(i) => file[..i].to_vec(),
        None => file.to_vec(),
    }
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// The thread count: larmorx's own option, `-threads`, `OMP_NUM_THREADS`, the machine's.
fn thread_count(opts: &RunOptions, s: &Settings, env: &Environment) -> usize {
    opts.threads
        .or(s.threads)
        .or_else(|| {
            env.get("OMP_NUM_THREADS")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|v| v.trim().parse::<usize>().ok())
                .filter(|&n| n > 0)
        })
        .unwrap_or_else(|| larmorx_core::parallel::resolve_threads(0))
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    opts: &RunOptions,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let env_copy = env.clone();
    let out = Held::new(out);
    let mut p = Process::new(env, opts.mode, Box::new(out.clone()), err);
    p.progname = b"mri_ca_register".to_vec();
    let status = whole(&mut p, argv, &env_copy, opts, &out);
    crate::told(&mut p);
    status
}

/// The whole program: its exit status.
fn whole(
    p: &mut Process,
    argv: &[Vec<u8>],
    env: &Environment,
    opts: &RunOptions,
    said: &Held,
) -> i32 {
    let start = Instant::now();
    let (removed, left) = p.handle_version_option(argv, b"mri_ca_register");
    if removed > 0 && left.len() <= 1 {
        said.go_on();
        p.flush();
        return 0;
    }
    let parsed = cli::parse(p, &left, &opts.place);
    if matches!(parsed, Parsed::Exit(CRASH)) {
        return CRASH;
    }
    said.go_on();
    let s = match parsed {
        Parsed::Exit(status) => {
            p.flush();
            return status;
        }
        Parsed::Help(_) => {
            p.put_out(HELP.as_bytes());
            p.flush();
            return 1;
        }
        Parsed::Done(s) => s,
    };
    if let Some((m, inv)) = &s.invert_and_save {
        let threads = thread_count(opts, &s, env);
        let status = larmorx_core::parallel::with_threads(threads, || {
            crate::invert::invert_and_save(p, m, inv, &opts.place)
                .unwrap_or_else(|stop| stop.status())
        })
        .unwrap_or(1);
        p.flush();
        return status;
    }
    if s.names.len() < 3 {
        p.put_out(HELP.as_bytes());
        p.flush();
        return 1;
    }
    let threads = thread_count(opts, &s, env);
    let status = larmorx_core::parallel::with_threads(threads, || {
        match register(p, &s, opts, threads, start) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    });
    let status = status.unwrap_or(1);
    p.flush();
    status
}

/// Everything after the command line: the exit status.
fn register(
    p: &mut Process,
    s: &Settings,
    opts: &RunOptions,
    threads: usize,
    start: Instant,
) -> Result<i32, End> {
    let place = &opts.place;
    let n = s.names.len();
    let inputs = &s.names[..n - 2];
    let atlas_name = &s.names[n - 2];
    let out_name = &s.names[n - 1];
    let base = base_name(out_name);
    let written = Written::of(p, &file_name(out_name, place));
    if written == Written::Nothing {
        p.note(
            &FS_2326,
            "the output's name is no morph's: FreeSurfer registers, writes nothing and ends with status 0",
        );
        if !p.mode().reproduce() {
            let text = [&b"mri_ca_register: "[..], out_name, morph::NAMES].concat();
            return Err(fatal(p, codes::BAD_PARM, &text));
        }
    }
    line(
        p,
        format!("\n== Number of threads available to mri_ca_register for OpenMP = {threads} == "),
    );
    line(p, format!("reading {} input volumes...", inputs.len()));
    named(p, "logging results to ", &base, ".log");
    let (mut volume, sequences) = careg::inputs::read(p, inputs, place)?;
    careg::inputs::mask(p, s, &mut volume, place)?;
    let mut atlas = careg::atlas::open(p, s, atlas_name, (&mut volume, &sequences), place)?;
    careg::atlas::without_derivatives(p, &atlas, inputs.len())?;
    // the affine (§3.4), the identity without `-T`
    let affine = s.transform.as_ref().map_or(single::IDENTITY, |(_, m)| *m);
    let temporal = careg::atlas::change(p, s, &mut atlas, &mut volume, &affine, place)?;
    // the morph's nodes (§4.3): the affine's placement of the prior points, or an earlier morph's
    let mut given = match &s.from_morph {
        Some((name, by)) => Some(careg::given::read(
            p,
            (name, by.as_deref()),
            (&base, place),
        )?),
        None => None,
    };
    // (what the names' fields of an earlier morph hold stays under the output's names)
    let names = given.as_mut().map(|g| std::mem::take(&mut g.names));
    let mut morph = match &mut given {
        Some(g) => {
            let (label, class) = model::labels_and_classes_of(&atlas, g.dims);
            Morph {
                dims: g.dims,
                spacing: atlas.prior_spacing as i32,
                exp_k: s.exp_k as f32,
                orig: g.orig.clone(),
                pos: std::mem::take(&mut g.pos),
                label,
                class,
            }
        }
        None => initial_morph(&atlas, &affine, s.exp_k as f32),
    };
    careg::atlas::insert(p, s, &mut atlas, &volume, &affine, given.is_some())?;
    if !s.insertions.is_empty() {
        // (the inserted classes stand among the others)
        (morph.label, morph.class) = model::labels_and_classes_of(&atlas, morph.dims);
    }
    let mut counters: Option<Counters> = None;
    let mut own_tag = affine;
    if opts.stage == Stage::InitialMorph {
        careg::relabel::told(p, 0, morph.len());
    } else {
        let input = careg::inputs::values(&volume);
        let image = Image::new(
            [
                input.geometry.width as usize,
                input.geometry.height as usize,
                input.geometry.depth as usize,
            ],
            input.geometry.sizes.map(|v| v as f64),
            input.frame(0).to_vec(),
        );
        let more: Vec<Image> = (1..input.frames)
            .map(|f| Image::new(image.dims, image.sizes, input.frame(f).to_vec()))
            .collect();
        drop(input);
        let mut reg = Reg::new(
            morph.dims,
            std::mem::take(&mut morph.pos),
            std::mem::take(&mut morph.label),
            std::mem::take(&mut morph.class),
            Gaussians::new(&atlas),
            &image,
        );
        reg.every_size = !s.usual;
        // (the quick way is recon-all's; `reproduce` keeps FreeSurfer's own arithmetic)
        reg.quick.on = s.usual && !p.mode().reproduce();
        if let Some(g) = &mut given {
            let orig = std::mem::take(&mut g.orig);
            let invalid = g.invalid.clone();
            reg.given(orig, g.volume, invalid);
            reg.faces_in_mask = p.mode().reproduce();
        }
        reg.temporal = temporal;
        let run = Run {
            s,
            opts,
            base: &base,
            image: &image,
            volume: &volume,
            affine: &affine,
            given: given.is_some(),
        };
        reg.atlas = Some(atlas.clone());
        if !more.is_empty() {
            reg.with_more(more, &atlas);
        } else if s.extra.map != 0.0 {
            reg.forms = Some(Forms::new(&atlas));
        }
        if s.averages <= s.relabel_averages {
            reg.labels_of_the_image(p);
        } else {
            careg::relabel::told(p, 0, reg.pos.len());
        }
        if let Some(name) = &s.temporal_lobe {
            // (FreeSurfer keeps the earlier morph's nodes without a volume in both registrations)
            let kept = given.as_ref().map(|g| g.invalid.clone());
            let ended = careg::lobe::register(p, &run, name, &reg.more, kept.clone())?;
            if given.is_some() && p.mode().reproduce() {
                // (FS-2323: the earlier morph is lost, the temporal lobe's taken)
                given = None;
                morph = initial_morph(&atlas, &affine, s.exp_k as f32);
                let (pos, label, class) = (
                    std::mem::take(&mut morph.pos),
                    std::mem::take(&mut morph.label),
                    std::mem::take(&mut morph.class),
                );
                let gauss = Gaussians::new(&atlas);
                let before = reg;
                reg = Reg::new(morph.dims, pos, label, class, gauss, &image);
                reg.every_size = true;
                reg.atlas = Some(atlas.clone());
                // (the images, the densities and the points stay)
                reg.temporal = before.temporal;
                if !before.more.is_empty() {
                    reg.with_more(before.more, &atlas);
                } else if s.extra.map != 0.0 {
                    reg.forms = Some(Forms::new(&atlas));
                }
                if let Some(invalid) = kept {
                    reg.given(reg.pos.clone(), None, invalid);
                    reg.faces_in_mask = true;
                }
                if ended.len() == reg.pos.len() {
                    reg.pos = ended;
                }
            }
        }
        let run = Run {
            given: given.is_some(),
            ..run
        };
        let ended = registrations(p, &run, &mut atlas, &mut reg, &mut own_tag);
        // (`-TWM`'s volume holds the last gradient's points, where the registration cannot go on too)
        if let Some(points) = reg
            .temporal
            .as_ref()
            .filter(|_| !reg.temporal_at.is_empty() && !matches!(ended, Ok(Some(_))))
        {
            let nodes = (&reg.temporal_at[..], reg.dims);
            careg::temporal::write(p, points, nodes, &atlas, place)?;
        }
        if let Some(status) = ended? {
            return Ok(status);
        }
        morph.pos = std::mem::take(&mut reg.pos);
        morph.orig = std::mem::take(&mut reg.orig);
        morph.label = std::mem::take(&mut reg.label);
        morph.class = std::mem::take(&mut reg.class);
        counters = Some(reg.counters.clone());
    }
    // the morph written (§3.5)
    named(p, "writing output transformation to ", out_name, "...");
    if let Some(name) = &s.vector_field {
        let to = (&name[..], place);
        options::write_vector_field(p, to, &morph.pos, &morph.orig, &morph.class, &atlas)
            .map_err(End::Status)?;
    }
    let (tag, kind) = match &given {
        Some(g) => (g.affine, g.kind),
        None => (Some(own_tag), 2),
    };
    let ends = morph::Ends {
        image: (&careg::inputs::geometry(&volume), &inputs[0]),
        atlas: (&atlas.geometry, atlas_name),
        kind,
        affine: tag.as_ref(),
        before: names
            .as_ref()
            .map_or([morph::UNNAMED; 2], |n| [&n[0][..], &n[1][..]]),
        truncated: false,
    };
    let nodes = NodesOf {
        dims: morph.dims,
        spacing: morph.spacing,
        exp_k: morph.exp_k,
        node: &|i| [morph.orig[i], morph.pos[i]],
        label: &|i| i32::from(morph.label[i]),
    };
    let status = morph::write(p, out_name, &nodes, &ends, written, place)?;
    if status != 0 {
        // (a writer that said nothing left no error: FreeSurfer's status is then 0, FS-2326)
        let text = [b"mri_ca_register: GCAMwrite(", &out_name[..], b") failed"].concat();
        let left = match &written {
            Written::Nothing => p.gerror,
            _ => status,
        };
        return Err(fatal(p, left, &text));
    }
    if let Some(c) = counters {
        timing_lines(p, &c);
    }
    finish(p, start, threads);
    Ok(0)
}

/// What the registrations work with.
pub(crate) struct Run<'a> {
    pub s: &'a Settings,
    pub opts: &'a RunOptions,
    /// The output's name without its folders and its last ending.
    pub base: &'a [u8],
    pub image: &'a Image,
    pub volume: &'a Mri,
    /// The input's voxels to the atlas's.
    pub affine: &'a Rows,
    /// Whether the registration starts from an earlier morph.
    pub given: bool,
}

/// The settings the command line gives a registration that comes before `-align-after`'s own (§4.5).
pub(crate) fn settings(run: &Run, atlas: &Atlas) -> RegSettings {
    let s = run.s;
    RegSettings {
        tol: s.tol.unwrap_or(0.05),
        l_smoothness_base: s.l_smoothness.unwrap_or(2.0),
        l_label: s.l_label,
        l_ll: s.l_log_likelihood,
        l_jacobian: s.l_jacobian,
        exp_k: s.exp_k,
        noneg: s.noneg,
        averages: s.averages,
        levels: s.levels,
        niterations: s.niterations,
        sigma: s.sigma,
        dt: s.dt,
        momentum: s.momentum,
        nsmall: s.nsmall,
        reset_averages: s.reset_averages,
        min_averages: s.min_averages,
        label_dist: s.label_dist,
        integration: s.integration,
        spacing: atlas.prior_spacing as i32,
        max_grad: s.max_grad,
        // the fold descent's later base step: 0 in registrations 1 and 2 (FS-1407)
        fold_dt: 0.0,
        scale_smoothness: s.scale_smoothness,
        // (with an atlas of derivatives the values are real numbers from the start: FS-2328)
        input_kind: if several::images(atlas) == atlas.ninputs {
            run.volume.kind
        } else {
            crate::mgh::kind::FLOAT
        },
        uncompress: s.uncompress.then_some(s.least_ratio),
        voxel: f64::from(
            atlas
                .geometry
                .sizes
                .into_iter()
                .fold(f32::INFINITY, f32::min),
        ),
        extra: s.extra,
        relabel_averages: s.relabel_averages,
        relabel_first: s.relabel,
    }
}

/// The atlas's means have changed: the energies read it again (the nodes keep their labels).
fn follow(reg: &mut Reg, atlas: &Atlas) {
    reg.set_gaussians(Gaussians::new(atlas));
    reg.atlas = Some(atlas.clone());
    reg.label_term = Default::default();
    if reg.forms.is_some() {
        reg.forms = Some(Forms::new(atlas));
    }
}

/// The registrations and what comes between them (§4.5): the exit status where the program ends there. `tag`: the
/// affine that the morph's file holds (without an earlier morph).
fn registrations(
    p: &mut Process,
    run: &Run,
    atlas: &mut Atlas,
    reg: &mut Reg,
    tag: &mut Rows,
) -> Result<Option<i32>, End> {
    let Run { s, opts, image, .. } = *run;
    let place = &opts.place;
    let upto = match opts.stage {
        Stage::Registrations(n) => n,
        _ => 4,
    };
    let tol = s.tol.unwrap_or(0.05);
    let l_s = s.l_smoothness.unwrap_or(2.0);
    let align = s.align_after;
    let mut rs = settings(run, atlas);
    let go = |p: &mut Process, reg: &mut Reg, rs: &mut RegSettings| {
        descent::register(reg, p, image, rs);
        reg.failed.map_or(Ok(()), |status| Err(End::Status(status)))
    };
    // The renormalisation's structures (§4.9 "The map", FS-1482) follow the affine's map, made before
    // registration 1 (in both modes, rule D until measured).
    let mut kept = (!run.given).then(|| {
        if crate::diag::on("LARMORX_CAREG_MAP_DOUBLE") {
            let l = run.affine.map(|r| r.map(f64::from));
            renorm::affine_prior_points(atlas, &l, image.dims)
        } else {
            map::prior_points_linear(run.affine, image.dims, atlas)
        }
    });
    if s.zero_nodes == 0 {
        line(p, "disabling zero nodes");
    }
    let mut changed = careg::atlas::by_histograms(p, s, atlas, run.volume, (run.base, place))?;
    if s.white_first && s.temporal_lobe.is_none() {
        if std::mem::take(&mut changed) {
            follow(reg, atlas);
        }
        line(p, "initial white matter registration...");
        go(p, reg, &mut rs)?;
        line(
            p,
            "initial white matter registration complete - full registration...",
        );
    }
    if s.by_label && run.given {
        // (with an earlier morph the structures are aligned by it, not the labels' histograms)
        if let Next::Ends = careg::align::by_morph(p, run, atlas, reg, &mut kept)? {
            p.flush();
            return Ok(Some(0));
        }
        changed = true;
    } else if s.by_label || s.by_tissue {
        careg::atlas::by_input(p, run, atlas, reg, &mut kept)?;
        changed = true;
    } else if s.align_before {
        let Some(structures) = careg::align::before(p, run, atlas, reg, &mut kept)? else {
            p.flush();
            return Ok(Some(0));
        };
        changed = true;
        // (of several inputs no transform is kept: the nodes stay where they are)
        if !s.same_start && !run.given && !structures.is_empty() {
            follow(reg, atlas);
            careg::start::draw(p, reg, &rs, &structures, tag)?;
        }
    }
    if s.regularize_mean > 0.0 {
        model::regularize_means(atlas, s.regularize_mean);
        changed = true;
    }
    if s.reset {
        // §4.11's `-RESET` (1): the original positions become the current ones
        reg.reset_metric();
    }
    if !s.intensity_files.is_empty() {
        let scales =
            options::read_intensities(p, &s.intensity_files, place).map_err(End::Status)?;
        renorm::apply_scales(atlas, &scales);
        changed = true;
    }
    if let Some(name) = &s.renormalize {
        change::renorm_file(p, atlas, name, "...", place)?;
        changed = true;
    }
    if changed {
        follow(reg, atlas);
    }
    if s.big_ventricles {
        careg::ventricles::register(p, run, reg, atlas, &rs)?;
    }
    // §4.5's settings per registration (relay 34, item 214): registration 1 with `5 t` and `20 s` under
    // `-align-after`; 2 and 3 only with `-align-after` and a folding rule below 2; 4 only with a label term;
    // each starts from the settings the previous one left
    if align {
        rs.tol = tol * 5.0;
        rs.l_smoothness_base = l_s * 20.0;
    }
    go(p, reg, &mut rs)?;
    if align {
        if let Next::Ends = careg::align::after_first(p, run, atlas, reg, kept.as_deref())? {
            // §4.9 step 10: the program ends right after the label intensities are written
            p.flush();
            return Ok(Some(0));
        }
        follow(reg, atlas);
    }
    if align && rs.noneg < 2 {
        if upto < 2 {
            return Ok(None);
        }
        line(p, "noneg pre");
        rs.tol = tol;
        rs.l_smoothness_base = l_s;
        start_from(p, reg, 2);
        go(p, reg, &mut rs)?;
        if upto < 3 {
            return Ok(None);
        }
        line(
            p,
            "********************* ALLOWING NEGATIVE NODES IN DEFORMATION********************************",
        );
        line(p, "noneg post");
        rs.tol = 0.25;
        rs.noneg = 0;
        rs.fold_dt = 1e-6;
        // `-A` sets registrations 1 and 2 only: 3 and 4 start from 256 averages (relay 32,
        // FreeSurfer's settings lines with -A 0, 4, 16 and 64)
        rs.averages = 256;
        start_from(p, reg, 3);
        go(p, reg, &mut rs)?;
    }
    if upto < 4 || rs.l_label <= 0.0 {
        return Ok(None);
    }
    line(p, "Starting GCAMcomputeMaxPriorLabels()");
    reg.labels_of_the_atlas(p);
    line(
        p,
        "Morphing with label term set to 0 *******************************",
    );
    if s.reset {
        // §4.11's `-RESET` (2), before the last registration
        reg.reset_metric();
    }
    rs.l_label = 0.0;
    descent::eval_diagnostic(p, reg, &rs);
    start_from(p, reg, 4);
    go(p, reg, &mut rs)?;
    Ok(None)
}

/// Each voxel's prior point through the inverse of the morph as it stands.
pub(crate) fn map_of(reg: &Reg, image: [usize; 3], grid: [usize; 3]) -> Vec<u32> {
    let nodes = map::Nodes {
        pos: &reg.pos,
        orig: &reg.orig,
        dims: reg.dims,
    };
    map::prior_points(&nodes, image, grid)
}

/// A diagnostic outside FreeSurfer's behaviour: `LARMORX_CAREG_START=<k>:<morph>` starts
/// registration `k` (2 to 4) from that morph file's positions (the original positions kept).
fn start_from(p: &mut Process, reg: &mut Reg, k: u32) {
    let Some(v) = crate::diag::switch("LARMORX_CAREG_START") else {
        return;
    };
    let v = v.to_string_lossy().into_owned();
    let Some((kk, file)) = v.split_once(':') else {
        return;
    };
    if kk.parse::<u32>().ok() != Some(k) {
        return;
    }
    if let Ok(Some(m)) = crate::invert::read_morph(p, file.as_bytes(), &Place::default())
        && m.pos.len() == reg.pos.len()
    {
        reg.pos = m.pos;
        eprintln!("trace start registration {k} from {file}");
    }
}

/// The timing lines after the morph is written (their counts and minutes are this program's).
fn timing_lines(p: &mut Process, c: &Counters) {
    let g = |v: f64| {
        String::from_utf8_lossy(&larmorx_fs_core::clib::printf::sprintf_f64(b"%g", v / 60.0))
            .into_owned()
    };
    line(
        p,
        format!(
            "Calls to gcamLogLikelihoodEnergy {} tmin = {}",
            c.energy_calls,
            g(c.energy_secs[0])
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamLabelEnergy         {} tmin = {}",
            c.label_energy_calls,
            g(0.0)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamJacobianEnergy      {} tmin = {}",
            c.energy_calls,
            g(0.0)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamSmoothnessEnergy    {} tmin = {}",
            c.energy_calls,
            g(0.0)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamLogLikelihoodTerm {} tmin = {}",
            c.gradient_calls,
            g(c.term_secs[0])
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamLabelTerm         {} tmin = {}",
            c.label_term_calls,
            g(c.term_secs[1])
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamJacobianTerm      {} tmin = {}",
            c.gradient_calls,
            g(0.0)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamSmoothnessTerm    {} tmin = {}",
            c.gradient_calls,
            g(0.0)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamComputeGradient    {} tmin = {}",
            c.gradient_calls,
            g(c.gradient_secs)
        ),
    );
    line(
        p,
        format!(
            "Calls to gcamComputeMetricProperties    {} tmin = {}",
            c.metric_calls,
            g(c.metric_secs)
        ),
    );
}

/// The run's last lines (§5 item 6).
fn finish(p: &mut Process, start: Instant, threads: usize) {
    let secs = start.elapsed().as_secs_f64();
    if crate::prof::on() {
        crate::prof::add(13, Some(start));
        crate::prof::print();
    }
    // the elapsed seconds rounded to the nearest, then split (§5 item 6)
    let whole = secs.round() as u64;
    line(
        p,
        format!(
            "mri_ca_register took {} hours, {} minutes and {} seconds.",
            whole / 3600,
            (whole % 3600) / 60,
            whole % 60
        ),
    );
    let peak = p.vm_peak();
    line(p, format!("#VMPC# mri_ca_register VmPeak  {peak}"));
    line(
        p,
        format!(
            "FSRUNTIME@ mri_ca_register {} hours {threads} threads",
            String::from_utf8_lossy(&larmorx_fs_core::clib::printf::sprintf_f64(
                b"%7.4f",
                secs / 3600.0
            ))
        ),
    );
}

/// The initial morph (§4.3): each node at `L^-1` of its prior point's atlas voxel, its label and
/// class. The inverse and the places in single precision, as FreeSurfer has them (relay 50: its places on a
/// made head, to the bit); the identity's places for an affine without an inverse.
pub fn initial_morph(atlas: &Atlas, l: &Rows, exp_k: f32) -> Morph {
    let l_inv = single::inverse(l).unwrap_or(single::IDENTITY);
    let dims = atlas.prior_dims;
    let g = &atlas.geometry;
    let half = [
        g.width as f64 / 2.0,
        g.height as f64 / 2.0,
        g.depth as f64 / 2.0,
    ];
    let phalf = dims.map(|d| d as f64 / 2.0);
    let sp = atlas.prior_spacing as f64;
    let n = dims[0] * dims[1] * dims[2];
    let mut pos = Vec::with_capacity(n);
    for x in 0..dims[0] {
        for y in 0..dims[1] {
            for z in 0..dims[2] {
                let v = [
                    sp * (x as f64 - phalf[0]) + half[0],
                    sp * (y as f64 - phalf[1]) + half[1],
                    sp * (z as f64 - phalf[2]) + half[2],
                ];
                pos.push(single::place(&l_inv, v.map(|c| c as f32)).map(f64::from));
            }
        }
    }
    let (label, class) = model::node_labels_and_classes(atlas);
    Morph {
        dims,
        spacing: atlas.prior_spacing as i32,
        exp_k,
        orig: pos.clone(),
        pos,
        label,
        class,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A whole name as the system writes it (on Windows its folders are parted by `\\`).
    #[test]
    fn the_base_of_a_whole_name() {
        let whole = std::env::temp_dir().join("a folder").join("out.v1.m3z");
        let whole = larmorx_fs_core::env::os_bytes(whole.as_os_str());
        assert_eq!(base_name(&whole), b"out.v1");
        assert_eq!(base_name(b"transforms/talairach.m3z"), b"talairach");
        assert_eq!(base_name(b"out"), b"out");
    }
}
