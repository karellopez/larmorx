// SPDX-License-Identifier: Apache-2.0
//! The program (spec §1 to §5): the command line, the files, the model, the registration and the
//! messages in their order.

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Environment, Process};

use crate::ca::map;
use crate::cli::{self, Parsed, Settings};
use crate::descent::{self, RegSettings};
use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::{self, Place, Volume};
use crate::model;
use crate::morph::{self, Morph};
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

/// The output morph's base name: without its folders and its last extension (§2.1 step 5).
pub fn base_name(out: &[u8]) -> Vec<u8> {
    let file = match out.iter().rposition(|&c| c == b'/') {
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
    let mut p = Process::new(env, opts.mode, out, err);
    p.progname = b"mri_ca_register".to_vec();
    let status = whole(&mut p, argv, &env_copy, opts);
    crate::told(&mut p);
    status
}

/// The whole program: its exit status.
fn whole(p: &mut Process, argv: &[Vec<u8>], env: &Environment, opts: &RunOptions) -> i32 {
    let start = Instant::now();
    let (removed, left) = p.handle_version_option(argv, b"mri_ca_register");
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    let s = match cli::parse(p, &left, &opts.place) {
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
    if let Some(o) = s.unsupported.first() {
        p.flush();
        p.put_err(format!("mri_ca_register: -{o} is not supported yet\n").as_bytes());
        return 1;
    }
    let threads = thread_count(opts, &s, env);
    let status =
        larmorx_core::parallel::with_threads(threads, || register(p, &s, opts, threads, start));
    let status = status.unwrap_or(1);
    p.flush();
    status
}

/// Prints a C-style fatal error and gives its exit status.
fn fatal(p: &mut Process, code: i32, text: &[u8]) -> i32 {
    p.error_printf(code, text);
    p.flush();
    larmorx_fs_core::messages::exit_status(code)
}

/// Everything after the command line.
fn register(
    p: &mut Process,
    s: &Settings,
    opts: &RunOptions,
    threads: usize,
    start: Instant,
) -> i32 {
    let n = s.names.len();
    let inputs = &s.names[..n - 2];
    let atlas_name = &s.names[n - 2];
    let out_name = &s.names[n - 1];
    line(
        p,
        format!("\n== Number of threads available to mri_ca_register for OpenMP = {threads} == "),
    );
    line(p, format!("reading {} input volumes...", inputs.len()));
    let mut base = b"logging results to ".to_vec();
    base.extend_from_slice(&base_name(out_name));
    base.extend_from_slice(b".log");
    line(p, base);
    // the inputs (§3.1): several become the frames of one volume of the first's type and header
    let mut input: Option<Volume> = None;
    for name in inputs {
        let mut m = b"reading input volume '".to_vec();
        m.extend_from_slice(name);
        m.extend_from_slice(b"'...");
        line(p, m);
        match mgh::read(name, &opts.place) {
            Ok(v) => match &mut input {
                None => input = Some(v),
                Some(first) => {
                    first
                        .data
                        .extend_from_slice(&v.data[..v.voxels() * v.frames]);
                    first.frames += v.frames;
                }
            },
            Err(e) => {
                p.errno = 0;
                p.error_printf(codes::BAD_FILE, &e.0);
                let mut t = b"mri_ca_register: could not open input volume ".to_vec();
                t.extend_from_slice(name);
                t.extend_from_slice(b".\n");
                return fatal(p, codes::NO_FILE, &t);
            }
        }
    }
    let Some(mut input) = input else {
        return 1;
    };
    if let Some(mask_name) = &s.mask {
        match mgh::read(mask_name, &opts.place) {
            Ok(mask) => apply_mask(&mut input, &mask),
            Err(e) => {
                p.errno = 0;
                p.error_printf(codes::BAD_FILE, &e.0);
                let mut t = b"mri_ca_register: could not open mask volume ".to_vec();
                t.extend_from_slice(mask_name);
                t.extend_from_slice(b".\n");
                return fatal(p, codes::NO_FILE, &t);
            }
        }
    }
    let mut m = b"reading GCA '".to_vec();
    m.extend_from_slice(atlas_name);
    m.extend_from_slice(b"'...");
    line(p, m);
    let read = Atlas::read(atlas_name, &opts.place);
    for t in read.iter().flat_map(|a| &a.said) {
        line(p, t);
    }
    let mut atlas = match read {
        Ok(a) => a,
        Err(e) => {
            p.errno = e.errno;
            p.error_printf(codes::BAD_FILE, &e.message);
            let mut t = b"mri_ca_register: could not open GCA ".to_vec();
            t.extend_from_slice(atlas_name);
            t.extend_from_slice(b".\n");
            return fatal(p, codes::NO_FILE, &t);
        }
    };
    if atlas.ninputs != input.frames {
        p.errno = 0;
        let t = format!(
            "mri_ca_register: must specify {} inputs, not {} for this atlas\n",
            atlas.ninputs, input.frames
        );
        return fatal(p, codes::BAD_PARM, t.as_bytes());
    }
    // §4.11: the removals, right after the atlas is read (the left hemisphere's first)
    if s.rh {
        model::remove_hemisphere(&mut atlas, &model::LEFT_LABELS, 0x20);
    }
    if s.lh {
        model::remove_hemisphere(&mut atlas, &model::RIGHT_LABELS, 0x40);
    }
    if s.nocerebellum {
        model::remove_cerebellum(&mut atlas);
    }
    // §4.2
    line(p, "freeing gibbs priors...done.");
    let affine = s.transform.as_ref().map(|(_, m)| *m);
    let l = affine.map_or_else(
        || {
            let mut id = [[0.0f64; 4]; 4];
            for (i, r) in id.iter_mut().enumerate() {
                r[i] = 1.0;
            }
            id
        },
        |m| m.map(|r| r.map(|v| v as f64)),
    );
    let l_inv = morph::invert4(&l);
    if !s.use_variance {
        model::no_variances(&mut atlas);
    }
    // §4.11's `-B`: the (masked) input blurred once, stored in its own type
    if let Some(sigma) = s.blur {
        let dims = [
            input.geometry.width as usize,
            input.geometry.height as usize,
            input.geometry.depth as usize,
        ];
        if input.kind == mgh::kind::USHRT && p.mode().reproduce() {
            // FS-1486: FreeSurfer's convolution refuses a 16-bit unsigned volume
            if sigma.abs() >= f32::EPSILON as f64 {
                descent::unsupported_ushort(p);
            }
        } else {
            if input.kind == mgh::kind::USHRT {
                p.note(
                    &larmorx_core::defects::FS_1486,
                    "a 16-bit unsigned input blurred as the other integer types (FreeSurfer leaves it unblurred)",
                );
            }
            crate::image::blur_in_type(&mut input.data, dims, input.frames, sigma, input.kind);
        }
    }
    if s.regularize > 0.0 {
        for t in model::regularize_covariances(&mut atlas, s.regularize) {
            line(p, t);
        }
    }
    if s.rh {
        line(p, options::rh_mapping_line(atlas.geometry.width, &l));
    }
    let mut morph = initial_morph(&atlas, &l_inv, s.exp_k as f32);
    let mut counters: Option<Counters> = None;
    p.flush();
    p.put_err(b"label assignment complete, 0 changed (0.00%)\n");
    if s.regularize_mean > 0.0 {
        model::regularize_means(&mut atlas, s.regularize_mean);
    }
    // §4.11's `-RESET` (1): the original positions become the current ones, which no step has
    // moved yet (the morph is made with its original positions equal to its positions)
    // §4.11's `-ri`: the mean label scales and offsets applied to the atlas's first frame
    if !s.intensity_files.is_empty() {
        match options::read_intensities(p, &s.intensity_files, &opts.place) {
            Ok(sc) => renorm::apply_scales(&mut atlas, &sc),
            Err(status) => return status,
        }
    }
    if opts.stage != Stage::InitialMorph {
        let upto = match opts.stage {
            Stage::Registrations(n) => n,
            _ => 4,
        };
        if input.frames != 1 {
            p.flush();
            p.put_err(b"mri_ca_register: only one input volume is supported yet\n");
            return 1;
        }
        let image = Image::new(
            [
                input.geometry.width as usize,
                input.geometry.height as usize,
                input.geometry.depth as usize,
            ],
            input.geometry.sizes.map(|v| v as f64),
            input.frame(0).to_vec(),
        );
        let gauss = Gaussians::new(&atlas);
        // The renormalisation's structures (§4.9 "The map", FS-1482) follow the affine's map,
        // made before registration 1 (in both modes, rule D until measured).
        let affine_map = renorm::affine_prior_points(&atlas, &l, image.dims);
        let mut reg = Reg::new(
            morph.dims,
            std::mem::take(&mut morph.pos),
            morph.label.clone(),
            morph.class.clone(),
            gauss,
            &image,
        );
        reg.atlas = Some(atlas.clone());
        let tol = s.tol.unwrap_or(0.05);
        let l_s = s.l_smoothness.unwrap_or(2.0);
        // §4.5's settings per registration (relay 34, item 214): registration 1 with `5 t` and
        // `20 s` under `-align-after`; 2 and 3 only with `-align-after` and a folding rule below
        // 2; 4 only with a label term; each starts from the settings the previous one left
        let align = s.align_after;
        'regs: {
            let mut rs = RegSettings {
                tol: if align { tol * 5.0 } else { tol },
                l_smoothness_base: if align { l_s * 20.0 } else { l_s },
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
                spacing: morph.spacing,
                max_grad: s.max_grad,
                // the fold descent's later base step: 0 in registrations 1 and 2 (FS-1407)
                fold_dt: 0.0,
                scale_smoothness: s.scale_smoothness,
                input_kind: input.kind,
            };
            descent::register(&mut reg, p, &image, &rs);
            if align {
                let base = base_name(out_name);
                // a diagnostic outside FreeSurfer's behaviour: FS-1482's intent (the inverse of
                // the morph after registration 1)
                let registered_map;
                let map: &[u32] = if crate::diag::switch("LARMORX_CAREG_RENORM_REGISTERED")
                    .is_some()
                {
                    let nodes = map::Nodes {
                        pos: &reg.pos,
                        orig: &reg.orig,
                        dims: atlas.prior_dims,
                    };
                    registered_map = map::prior_points(&nodes, image.dims, atlas.prior_dims);
                    &registered_map
                } else if let Some(file) = crate::diag::switch("LARMORX_CAREG_RENORM_MORPH") {
                    // a diagnostic (relay 36): the inverse of a morph file's positions (another
                    // run's final morph) as the map, to see the structures that morph gives
                    let Some(m) =
                        crate::invert::read_morph(file.as_encoded_bytes(), &Place::default())
                    else {
                        p.flush();
                        p.put_err(b"mri_ca_register: LARMORX_CAREG_RENORM_MORPH does not read\n");
                        return 1;
                    };
                    registered_map = map::prior_points(&(&m).into(), image.dims, m.dims);
                    &registered_map
                } else {
                    &affine_map
                };
                if let Err(status) = renorm::renormalize(
                    p,
                    &mut atlas,
                    &image,
                    map,
                    (&base, &opts.place),
                    renorm::Stores::of(input.kind),
                ) {
                    p.flush();
                    return status;
                }
                if p.env.get("EXIT_AFTER_INT").is_some() {
                    // §4.9 step 10: the program ends right after the label intensities are written
                    p.flush();
                    return 0;
                }
                if let Some(name) = &s.write_gca {
                    options::write_gca(p, &atlas, name, &opts.place);
                }
                reg.set_gaussians(Gaussians::new(&atlas));
                reg.atlas = Some(atlas.clone());
                reg.label_term = Default::default();
            }
            if align && rs.noneg < 2 {
                if upto < 2 {
                    break 'regs;
                }
                line(p, "noneg pre");
                rs.tol = tol;
                rs.l_smoothness_base = l_s;
                start_from(&mut reg, 2);
                descent::register(&mut reg, p, &image, &rs);
                if upto < 3 {
                    break 'regs;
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
                start_from(&mut reg, 3);
                descent::register(&mut reg, p, &image, &rs);
            }
            if upto < 4 || rs.l_label <= 0.0 {
                break 'regs;
            }
            line(p, "Starting GCAMcomputeMaxPriorLabels()");
            p.flush();
            p.put_err(b"label assignment complete, 0 changed (0.00%)\n");
            line(
                p,
                "Morphing with label term set to 0 *******************************",
            );
            if s.reset {
                // §4.11's `-RESET` (2), before the last registration
                reg.reset_metric();
            }
            rs.l_label = 0.0;
            descent::eval_diagnostic(&mut reg, &rs);
            start_from(&mut reg, 4);
            descent::register(&mut reg, p, &image, &rs);
        }
        morph.pos = std::mem::take(&mut reg.pos);
        morph.orig = std::mem::take(&mut reg.orig);
        morph.class = std::mem::take(&mut reg.class);
        counters = Some(reg.counters.clone());
    } else {
        morph.orig.clone_from(&morph.pos);
    }
    // the morph written (§3.5)
    let mut m = b"writing output transformation to ".to_vec();
    m.extend_from_slice(out_name);
    m.extend_from_slice(b"...");
    line(p, m);
    if let Some(name) = &s.vector_field
        && let Err(status) = options::write_vector_field(
            p,
            (name, &opts.place),
            &morph.pos,
            &morph.orig,
            &morph.class,
            &atlas,
        )
    {
        return status;
    }
    let mut m = b"GCAMwrite(".to_vec();
    m.extend_from_slice(out_name);
    m.extend_from_slice(b")");
    line(p, m);
    let bytes = morph::m3z_bytes(
        &morph,
        &input.geometry,
        &inputs[0],
        &atlas.geometry,
        atlas_name,
        affine.as_ref(),
    );
    if morph::write_m3z(out_name, &bytes, &opts.place).is_err() {
        p.errno = 0;
        let mut t = b"mri_ca_register: GCAMwrite(".to_vec();
        t.extend_from_slice(out_name);
        t.extend_from_slice(b") failed\n");
        return fatal(p, codes::BAD_PARM, &t);
    }
    if let Some(c) = counters {
        timing_lines(p, &c);
    }
    finish(p, start, threads);
    0
}

/// A diagnostic outside FreeSurfer's behaviour: `LARMORX_CAREG_START=<k>:<morph>` starts
/// registration `k` (2 to 4) from that morph file's positions (the original positions kept).
fn start_from(reg: &mut Reg, k: u32) {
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
    if let Some(m) = crate::invert::read_morph(file.as_bytes(), &Place::default())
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

/// §3.2: every input voxel whose mask voxel is below 5 becomes 0, in every frame.
fn apply_mask(input: &mut Volume, mask: &Volume) {
    let n = input.voxels();
    let mv = mask.frame(0);
    if mv.len() != n {
        return;
    }
    for f in 0..input.frames {
        for (v, &m) in input.data[f * n..(f + 1) * n].iter_mut().zip(mv) {
            if m < 5.0 {
                *v = 0.0;
            }
        }
    }
}

/// The initial morph (§4.3): each node at `L^-1` of its prior point's atlas voxel, its label and
/// class.
pub fn initial_morph(atlas: &Atlas, l_inv: &[[f64; 4]; 4], exp_k: f32) -> Morph {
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
                let mut q = [0.0f64; 3];
                for (r, qr) in q.iter_mut().enumerate() {
                    *qr =
                        l_inv[r][0] * v[0] + l_inv[r][1] * v[1] + l_inv[r][2] * v[2] + l_inv[r][3];
                }
                pos.push(q);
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
