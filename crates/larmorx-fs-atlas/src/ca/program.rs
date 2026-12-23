// SPDX-License-Identifier: Apache-2.0
//! The program (`specs/mri_ca_label.md` §4 to §6): the command line, the files, the steps, and the
//! messages in their order.

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Environment, Process, Stop, system};

use super::cli::{self, Parsed, Settings};
use super::field::Field;
use super::gibbs::Gibbs;
use super::order::Orders;
use super::table::{Table, forms};
use super::unlikely::Unlikely;
use super::{edits, map, model, pieces};
use crate::diag::Marks;
use crate::em::cli::f;
use crate::em::intensity;
use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::Place;
use crate::program::base_name;
use crate::renorm::{self, Structures};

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

/// A run that ends early: the exit status.
enum End {
    Status(i32),
    Stop(Stop),
}

impl From<Stop> for End {
    fn from(s: Stop) -> End {
        End::Stop(s)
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
    let start = Instant::now();
    let from_env = env
        .get("OMP_NUM_THREADS")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    let mut p = Process::new(env, options.mode, out, err);
    p.progname = b"mri_ca_label".to_vec();
    let (removed, left) = p.handle_version_option(argv, b"mri_ca_label");
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    // the head of the output (§2)
    named(&mut p, "sysname  ", &system::system_name());
    named(
        &mut p,
        "hostname ",
        &system::host_name().unwrap_or_default(),
    );
    named(&mut p, "machine  ", &system::machine_type());
    let subjects = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    named(
        &mut p,
        "\nsetenv SUBJECTS_DIR ",
        subjects.as_deref().unwrap_or(b"(null)"),
    );
    let folder = match &options.place.0 {
        Some(d) => larmorx_fs_core::env::os_bytes(d.as_os_str()),
        None => system::working_directory().unwrap_or_default(),
    };
    named(&mut p, "cd ", &folder);
    for a in &left {
        p.put_out(a);
        p.put_out(b" ");
    }
    p.put_out(b"\n\n");
    let s = match cli::parse(&mut p, &left) {
        Parsed::Exit(status) => {
            p.flush();
            return status;
        }
        Parsed::Help(status) => return help(&mut p, status),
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
        &mut p,
        format!("\n== Number of threads available to for OpenMP = {threads} == "),
    );
    if s.names.len() < 4 {
        return help(&mut p, 1);
    }
    if let Some(o) = &s.later {
        p.flush();
        p.put_err(format!("mri_ca_label: -{o} is not supported yet\n").as_bytes());
        return 1;
    }
    let command = left.join(&b' ');
    let status = larmorx_core::parallel::with_threads(threads, || {
        match label(&mut p, &s, &options.place, &command, start) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    });
    p.flush();
    status.unwrap_or(1)
}

fn help(p: &mut Process, status: i32) -> i32 {
    p.put_out(b"help\n");
    p.flush();
    status
}

/// Prints a C-style fatal error and gives its exit status.
fn fatal(p: &mut Process, code: i32, before: &str, name: &[u8]) -> End {
    let mut m = b"mri_ca_label: ".to_vec();
    m.extend_from_slice(before.as_bytes());
    m.extend_from_slice(name);
    p.error_printf(code, &m);
    p.flush();
    End::Status(larmorx_fs_core::messages::exit_status(code))
}

/// A volume's file name from the call's folder.
fn file_name(name: &[u8], place: &Place) -> Vec<u8> {
    match place.0 {
        Some(_) => larmorx_fs_core::env::os_bytes(place.path(name).as_os_str()),
        None => name.to_vec(),
    }
}

/// The label volumes this run writes: the first input's header and the run's command line.
struct Output<'a> {
    like: Mri,
    command: &'a [u8],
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
        let g = &self.like.geom;
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
        p.mri_copy_header(&self.like, Some(&mut m))?;
        m.voxels = Some(bytes_of(labels));
        m.ct = table;
        p.mri_add_command_line(&mut m, self.command);
        let status = p.mri_write(&mut m, &file_name(name, self.place), 0)?;
        if status != 0 {
            return Err(fatal(
                p,
                codes::BAD_FILE,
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

/// The labels as the file's 32-bit numbers.
fn bytes_of(labels: &[u16]) -> Vec<u8> {
    use rayon::prelude::*;
    let mut out = vec![0u8; 4 * labels.len()];
    out.par_chunks_mut(4 * 4096)
        .zip(labels.par_chunks(4096))
        .for_each(|(out, labels)| {
            for (out, &l) in out.chunks_exact_mut(4).zip(labels) {
                out.copy_from_slice(&i32::from(l).to_le_bytes());
            }
        });
    out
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
    let mut atlas = match Atlas::read_with_neighbours(atlas_name, place) {
        Ok(a) => a,
        Err(e) => {
            p.errno = e.errno;
            p.error_printf(codes::BAD_FILE, &e.message);
            return Err(fatal(
                p,
                codes::NO_FILE,
                "could not read classifier array from ",
                atlas_name,
            ));
        }
    };
    marks.mark("the atlas read");
    let mut volume: Option<Mri> = None;
    for name in inputs {
        named(p, "reading input volume from ", name);
        let Some(v) = p.mri_read(
            &file_name(name, place),
            larmorx_fs_core::io::ftype::UNKNOWN,
            true,
        )?
        else {
            p.errno = 0;
            return Err(fatal(
                p,
                codes::NO_FILE,
                "could not read input MR volume from ",
                name,
            ));
        };
        volume.get_or_insert(v);
    }
    let Some(input) = volume else {
        return Ok(1);
    };
    marks.mark("the input read");
    let dims = [input.geom.width, input.geom.height, input.geom.depth].map(|v| v as usize);
    let sizes = [input.geom.xsize, input.geom.ysize, input.geom.zsize];
    let bytes = input.kind == types::UCHAR;
    let image = Image::new(dims, sizes.map(f64::from), intensity::values(&input));
    let output = Output {
        like: input,
        command,
        place,
    };

    // the atlas before the labelling (§4.2)
    let weights = renorm::class_priors(&atlas);
    model::smooth_means(&mut atlas, &weights, s.smoothings.max(0) as usize);
    marks.mark("the means smoothed");
    if s.one_variance {
        crate::model::regularize_covariances(&mut atlas, 1.0);
    }
    if s.regularize > 0.0 {
        for t in crate::model::regularize_covariances(&mut atlas, s.regularize) {
            line(p, t);
        }
    }
    named(p, "reading transform from ", transform);
    let Some(morph) = crate::invert::read_morph(transform, place) else {
        return Err(fatal(
            p,
            codes::NO_FILE,
            "could not open transform ",
            transform,
        ));
    };
    marks.mark("the morph read");
    if let Some(a) = &morph.affine {
        let mut m = larmorx_fs_core::maths::matrix::Matrix::zeros(
            4,
            4,
            larmorx_fs_core::maths::matrix::MATRIX_REAL,
        );
        for (r, row) in a.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                m.set(r as i32 + 1, c as i32 + 1, v);
            }
        }
        // the size of a node's cell in the image: the inverse's determinant times the spacing's cube
        let det = f64::from(p.matrix_determinant(&m));
        let cell = f64::from(morph.spacing).powi(3) / det;
        line(
            p,
            format!(
                "setting orig areas to linear transform determinant scaled {}",
                f("%2.2f", cell)
            ),
        );
    }
    named(p, "Atlas used for the 3D morph was ", &morph.atlas.1);
    for t in crate::em::model::repair_variances(&mut atlas) {
        line(p, t);
    }
    marks.mark("the variances");
    let point = map::prior_points(&morph, dims, atlas.prior_dims);
    drop(morph);
    if let Some(name) = crate::diag::text("LARMORX_CALABEL_MAP") {
        let b: Vec<u8> = point.iter().flat_map(|v| v.to_le_bytes()).collect();
        let _ = std::fs::write(name, b);
    }
    marks.mark("the map");
    let table = Table::new(&atlas);
    marks.mark("the table");

    // the first labelling (§4.4)
    line(p, "labeling volume...");
    let mut densities = forms(&atlas);
    let first = |atlas: &Atlas, densities: &[super::table::Form]| {
        Field {
            atlas,
            table: &table,
            forms: densities,
            beside: atlas.neighbours.as_ref(),
            image: &image.data,
            dims,
            point: &point,
        }
        .first_labels()
    };
    let independent = first(&atlas, &densities);
    marks.mark("the first labels");
    output.snapshot(p, s, &independent, "_pre.mgz")?;
    let mut labels = independent.clone();
    if s.align {
        // the renormalisation, twice (§4.5)
        let base = base_name(out_name);
        let base: Vec<u8> = match out_name.iter().rposition(|&c| c == b'/') {
            Some(i) => [&out_name[..=i], &base].concat(),
            None => base,
        };
        let mut before: Option<renorm::Scales> = None;
        let mut structures = None;
        for _ in 0..2 {
            let found = Structures::new(&atlas, &image, &point, bytes, structures.take());
            let sc = renorm::align(p, &mut atlas, &found, &weights, (&base, place))
                .map_err(End::Status)?;
            structures = Some(found);
            marks.mark("a renormalisation");
            if p.env.get("EXIT_AFTER_INT").is_some() {
                return Ok(0);
            }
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
            crate::options::write_atlas(p, &atlas, name, place);
        }
        if crate::diag::text("LARMORX_CALABEL_STOP").as_deref() == Some("renorm") {
            return Ok(0);
        }
    }
    if s.regularize_mean > 0.0 {
        crate::model::regularize_means(&mut atlas, s.regularize_mean);
    }
    if let Some(name) = &s.save_atlas {
        crate::options::write_atlas(p, &atlas, name, place);
    }
    if s.align {
        densities = forms(&atlas);
        labels = first(&atlas, &densities);
        marks.mark("the labels after it");
    }
    let field = Field {
        atlas: &atlas,
        table: &table,
        forms: &densities,
        beside: atlas.neighbours.as_ref(),
        image: &image.data,
        dims,
        point: &point,
    };
    let mut orders = Orders::new(-1, labels.len());
    let unlikely_lines = |p: &mut Process, counts: Vec<u64>| {
        for (i, n) in counts.into_iter().enumerate() {
            line(
                p,
                format!("{n} voxels changed in iteration {i} of unlikely voxel relabeling"),
            );
        }
    };

    // labels unlikely at their place (§4.6)
    if let Some((window, least)) = s.unlikely {
        let counts = Unlikely::new(&field, &mut labels, &independent, least as f32)
            .call(((window - 1) / 2).max(0) as usize, &mut orders);
        unlikely_lines(p, counts);
        marks.mark("unlikely labels");
    }
    // single structures (§4.7 to §4.9)
    let [grey, white] = edits::grey_and_white(&field, &mut labels);
    let share = |n: u64| f("%2.0f", 100.0 * n as f64 / (grey + white) as f64);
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
    output.snapshot(p, s, &labels, "_cortex.mgz")?;
    if crate::diag::text("LARMORX_CALABEL_STOP").as_deref() == Some("cortex") {
        return Ok(0);
    }
    if s.hippocampus {
        let n = edits::hippocampus(&field, &mut labels);
        line(p, format!("{n} hippocampal voxels changed."));
        let n = edits::amygdala(&field, &mut labels);
        line(p, format!("{n} amygdala voxels changed."));
        marks.mark("hippocampus and amygdala");
    }
    // among the neighbours (§4.10)
    if s.gibbs {
        line(p, "Reclassifying using Gibbs Priors");
        output.snapshot(p, s, &labels, "000.mgz")?;
        let mut gibbs = Gibbs::new(&field, &mut labels, s.prior, None);
        marks.mark("  every voxel's best label");
        let mut changed = Vec::new();
        let mut dark = Vec::new();
        for pass in 1.. {
            changed = if pass == 1 {
                gibbs.first_pass()
            } else {
                gibbs.next_pass(&changed, &mut orders)
            };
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
            let last = n <= 5000 || pass >= s.passes;
            if last {
                output.snapshot(p, s, gibbs.labels, &format!("_iter{pass}.mgz"))?;
            }
            if s.snapshots
                .as_ref()
                .is_some_and(|(every, _)| *every > 0 && pass % every == 0)
            {
                output.snapshot(p, s, gibbs.labels, &format!("{pass:03}.mgz"))?;
            }
            if last {
                break;
            }
        }
        if crate::diag::text("LARMORX_CALABEL_STOP").as_deref() == Some("gibbs") {
            return Ok(0);
        }
        if let Some((window, least)) = s.unlikely {
            orders.forget();
            let mut u = Unlikely::new(&field, &mut labels, &independent, least as f32);
            for half in (1..=((window - 1) / 2).max(0) as usize).rev() {
                let counts = u.call(half, &mut orders);
                unlikely_lines(p, counts);
                output.snapshot(p, s, u.labels, &format!("_un.w{half}.mgz"))?;
                marks.mark(&format!("  unlikely labels, window {}", 2 * half + 1));
            }
        }
    }
    output.snapshot(p, s, &labels, "_post.mgz")?;
    // small pieces (§4.11)
    for t in pieces::give_away(&field, &mut labels, sizes, s.ventricles) {
        line(p, t);
    }
    marks.mark("small pieces");
    let colours = p.ctab_read_default();
    named(p, "writing labeled volume to ", out_name);
    output.write(p, &labels, out_name, colours)?;
    marks.mark("the output written");
    p.print_rusage(b"mri_ca_label ");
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
