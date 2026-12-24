// SPDX-License-Identifier: Apache-2.0
//! `mri_coreg` (`specs/mri_coreg.md`): the rigid or affine registration of two volumes of one head by
//! their normalized mutual information.
//!
//! [`options`] reads the command line; [`volumes`] makes the two volumes ready, [`dither`] their random
//! fields; [`cost`] is what is minimized and [`search`] how; [`alone`] holds the options that are
//! programs of their own.

mod alone;
mod cost;
mod dither;
mod options;
mod samples;
mod search;
mod volumes;

use std::time::Instant;

use larmorx_core::defects::{FS_1315, FS_1322, FS_1323, FS_1324, FS_1325, FS_1749};
use larmorx_core::math;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::labels::ctabtext::TextTableReader;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::sub32;
use larmorx_fs_core::system::{
    effective_user, host_name, machine_type, system_name, working_directory,
};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::text::doubles;
use crate::transform::inverse;
use alone::{in_place_inverse, subject};
use cost::{Cost, Filter, Measure, TERMS};
use dither::Stream;
use options::{Options, Schema};
use samples::{Moving, Points};
use search::{Search, matrix_of};
use volumes::Making;

const PROGRAM: &str = "mri_coreg";
const VERSION: &str = "$Id: mri_coreg.c,v 1.27 2016/04/30 15:11:49 greve Exp $";
/// The usage: its numbers are the settings read so far.
const USAGE: &str = include_str!("usage.txt");
/// What `--help` says after it.
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash, and by a division by 0.
const CRASHED: Stop = Stop::Exit(139);
const DIVIDED: Stop = Stop::Exit(136);
/// ... and by its C library, which found a name too long for its place.
const ABORTED: Stop = Stop::Exit(134);

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let start = Instant::now();
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    p.diag_init();
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        options::usage(p, &Options::default());
        return Ok(1);
    }
    let mut o = options::parse(p, args)?;
    check(p, &mut o)?;
    if o.check_only {
        return Ok(0);
    }
    report(p, &o, &words);
    run(p, &o, start)
}

fn say(p: &mut Process, what: &str) {
    p.put_out(format!("{what}\n").as_bytes());
}

/// A line on standard output, exit status 1.
fn error(p: &mut Process, parts: &[&[u8]]) -> Stop {
    p.put_out(&[&parts.concat()[..], b"\n"].concat());
    Stop::Exit(1)
}

/// An error that FreeSurfer does not have: a line on standard error, exit status 1.
fn failed(p: &mut Process, what: &str) -> Stop {
    p.put_err(format!("{what}\n").as_bytes());
    Stop::Exit(1)
}

/// What `reproduce` and the default do of a defect, told.
fn tell(
    p: &mut Process,
    defect: &'static larmorx_core::defects::Defect,
    reproduced: &str,
    corrected: &str,
) -> bool {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { reproduced } else { corrected });
    reproduce
}

/// The natural logarithm: glibc's with `reproduce`.
fn log(p: &Process, x: f64) -> f64 {
    let glibc = p.mode().reproduce();
    if glibc {
        math::log_glibc(x)
    } else {
        math::log(x)
    }
}

fn numbers(format: &str, values: &[f64]) -> Vec<u8> {
    let mut line: Vec<u8> = values.iter().flat_map(|&v| doubles(format, &[v])).collect();
    line.push(b'\n');
    line
}

fn print(p: &mut Process, what: &str, m: &Matrix) {
    say(p, what);
    p.matrix_print(Some(false), Some(m), 5);
}

/// The checks after the options.
fn check(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let environment = p.fsenv_getenv(&mut TextTableReader);
    if o.moving.is_none() {
        return Err(error(p, &[b"ERROR: must spec --mov"]));
    }
    if let Some(subject) = &o.subject {
        o.reference.get_or_insert(b"brainmask.mgz".to_vec());
        let folder = environment.as_ref().map(|e| e.subjects_dir.clone());
        for name in [&mut o.reference, &mut o.reference_mask] {
            let Some(name) = name else { continue };
            if p.fio_file_exists_readable(name) != 0 {
                continue;
            }
            let whole = folder.as_ref().map(|folder| {
                let folder = folder.as_deref().unwrap_or(b"(null)");
                [folder, b"/", subject, b"/mri/", name].concat()
            });
            let (reproduced, ending) = match whole {
                Some(whole) if whole.len() < 3000 => {
                    *name = whole;
                    continue;
                }
                Some(_) => (
                    ABORTED,
                    &b"*** buffer overflow detected ***: terminated\n"[..],
                ),
                None => (CRASHED, &b""[..]),
            };
            if tell(p, &FS_1315, "FreeSurfer's crash", "an error") {
                p.put_err(ending);
                return Err(reproduced);
            }
            let what = "ERROR: the subject's volumes cannot be named";
            return Err(failed(p, what));
        }
    }
    if o.reference.is_none() {
        return Err(error(p, &[b"ERROR: must spec --ref"]));
    }
    if o.output.is_none() {
        return Err(error(p, &[b"ERROR: must spec --reg"]));
    }
    if o.separations.is_empty() {
        o.separations = vec![4, 2];
    }
    Ok(())
}

/// A transform written: the writer's code as an exit status.
fn written(p: &mut Process, lta: &Lta, name: &[u8]) -> Result<i32, Stop> {
    Ok(p.lta_write(lta, name)? & 0xff)
}

/// The settings (§2).
fn report(p: &mut Process, o: &Options, words: &[Vec<u8>]) {
    let mut line = |parts: &[&[u8]]| p.put_out(&[&parts.concat()[..], b"\n"].concat());
    line(&[b"\n", VERSION.as_bytes()]);
    line(&[b"cwd ", &working_directory().unwrap_or_default()]);
    let words: Vec<u8> = words.iter().flat_map(|w| [&w[..], b" "].concat()).collect();
    line(&[b"cmdline ", &words]);
    line(&[b"sysname  ", &system_name()]);
    line(&[b"hostname ", &host_name().unwrap_or_default()]);
    line(&[b"machine  ", &machine_type()]);
    line(&[
        b"user     ",
        &effective_user().unwrap_or(b"UNKNOWN".to_vec()),
    ]);
    let flag = u8::from;
    let mut text = format!("dof    {}\n", o.count);
    text += &format!("nsep    {}\n", o.separations.len());
    text += &format!("cras0    {}\n", flag(o.centres));
    text += &format!("ftol    {:.6}\n", o.tolerance);
    text += &format!("linmintol    {:.6}\n", o.line_tolerance);
    text += &format!("bf       {}\n", flag(o.brute_force));
    text += &format!("bflim    {:.6}\n", o.limit);
    text += &format!("bfnsamp    {}\n", o.samples);
    text += &format!("SmoothRef {}\n", flag(o.reference_width.is_some()));
    text += &format!("SatPct    {:.6}\n", o.percent);
    text += &format!("MovOOB {}\n", flag(o.outside));
    text += &format!("optschema {}\n", o.schema as i32);
    p.put_out(text.as_bytes());
}

/// A volume, or the end of the program.
fn volume(p: &mut Process, reader: &mut Reader, name: &[u8]) -> Result<Mri, Stop> {
    reader.read_named(p, name)?.ok_or(Stop::Exit(1))
}

/// The reference on FreeSurfer's conformed grid, its values as they are (`--conf-ref`).
fn conformed(p: &mut Process, m: Mri) -> Result<Mri, Stop> {
    say(p, "Conforming ref (no scaling or rehistogramming)");
    let grid = p.mri_conform(&m)?;
    let made = match grid {
        Some(grid) => p.mri_resample(&m, &grid, sample_type::NEAREST)?,
        None => None,
    };
    let Some(mut made) = made else {
        p.note(&FS_1325, "an error");
        return Err(failed(p, "ERROR: the reference does not conform"));
    };
    let mut name = [&m.geom.fname[..], b"/Conformed"].concat();
    if name.len() > 1023 {
        p.put_err(b"MRIconformNoScale: Truncation on line 2075\n");
        name.truncate(1023);
    }
    made.geom.fname = name;
    Ok(made)
}

/// The centre of a volume in the scanner's coordinates: its middle voxel's, or its centroid's.
fn centre(p: &mut Process, m: &Mri, centroid: Option<&str>) -> Result<Matrix, Stop> {
    let g = &m.geom;
    let mut at = [g.width, g.height, g.depth].map(|n| f64::from(n - 1) / 2.0);
    if let Some(name) = centroid {
        at = p.mri_compute_centroid(m)?.1;
        let line = format!("{name} CRS centroid %g %g %g\n");
        p.put_out(&doubles(&line, &at));
    }
    let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
    (1..).zip(at).for_each(|(r, x)| v.set(r, 1, x as f32));
    v.set(4, 1, 1.0);
    let to_scanner = p.vox2ras_scanner(&m.geom, 0, false)?;
    match p.matrix_multiply(Some(&to_scanner), Some(&v), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// A file written at once; one that does not open is FS-1324.
fn write_number(p: &mut Process, name: &[u8], text: &[u8]) -> Result<(), Stop> {
    if let Ok(mut file) = CFile::open(name, b"w") {
        file.write_bytes(text);
        let _ = file.close();
        return Ok(());
    }
    if tell(p, &FS_1324, "FreeSurfer's crash", "an error") {
        return Err(CRASHED);
    }
    let name = String::from_utf8_lossy(name);
    Err(failed(p, &format!("ERROR: could not open {name}")))
}

/// The filter of the histogram's bins, 7 bins wide at half its height.
fn filter(p: &Process) -> Filter {
    let glibc = p.mode().reproduce();
    let exp = |x: f64| {
        if glibc {
            math::exp_glibc(x)
        } else {
            math::exp(x)
        }
    };
    let std = 7.0 / log(p, 256.0).sqrt();
    let half = (TERMS / 2) as i32;
    let mut g: Filter = std::array::from_fn(|k| {
        let n = k as i32 - half;
        exp(f64::from(-(n * n)) / (2.0 * std * std)) / (std * (2.0 * std::f64::consts::PI).sqrt())
    });
    let sum: f64 = g.iter().sum();
    g.iter_mut().for_each(|v| *v /= sum);
    g
}

/// The separations that FreeSurfer's loops cannot walk (FS-1323).
fn check_separations(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let Some(&bad) = o.separations.iter().find(|&&s| s <= 0) else {
        return Ok(());
    };
    if p.mode().reproduce() && bad == 0 {
        p.note(&FS_1323, "FreeSurfer's end by a division by 0");
        return Err(DIVIDED);
    }
    p.note(&FS_1323, "an error");
    Err(failed(p, "ERROR: --sep needs a number above 0"))
}

fn run(p: &mut Process, o: &Options, start: Instant) -> Result<i32, Stop> {
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => thread_count(p.env.get("OMP_NUM_THREADS")),
    };
    let threads = threads.min(128);
    if o.count > 12 && o.schema == Schema::First {
        p.note(&FS_1322, "an error");
        return Err(failed(p, "ERROR: --dof is at most 12"));
    }
    let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or_default();
    let mut reader = Reader::default();
    say(p, &format!("Seed {}", o.seed));
    let moving_name = name(&o.moving);
    p.put_out(&[b"Reading in mov ", &moving_name[..], b"\n"].concat());
    let mut moving = volume(p, &mut reader, &moving_name)?;
    let reference_name = name(&o.reference);
    p.put_out(&[b"Reading in ref ", &reference_name[..], b"\n"].concat());
    let mut reference = volume(p, &mut reader, &reference_name)?;
    if o.conform {
        reference = conformed(p, reference)?;
    }
    let voxels = {
        let g = &reference.geom;
        g.width.wrapping_mul(g.height).wrapping_mul(g.depth)
    };
    let mut moving_dither = None;
    if let Some(name) = &o.moving_dither {
        p.put_out(&[b"Reading mov intensity dither file ", &name[..], b"\n"].concat());
        moving_dither = Some(volume(p, &mut reader, name)?);
    }
    if let Some(name) = &o.reference_mask {
        p.put_out(&[b"Reading in and applying refmask ", &name[..], b"\n"].concat());
        let mask = volume(p, &mut reader, name)?;
        volumes::masked(p, &mut reference, &mask, threads)?;
    }
    if let Some(width) = o.reference_width {
        let line = "Smoothing ref by FWHM %5.2f %5.2f %5.2f\n";
        p.put_out(&doubles(line, &[width; 3]));
        let std = width / log(p, 256.0).sqrt();
        p.mri_gaussian_smooth_ni(&mut reference, [std; 3], Dst::Src, threads)?;
    }
    if let Some(name) = &o.moving_mask {
        p.put_out(&[b"Reading in movmask ", &name[..], b"\n"].concat());
        let mask = volume(p, &mut reader, name)?;
        volumes::masked(p, &mut moving, &mask, threads)?;
    }
    let mut parameters = o.parameters;
    if o.centres || o.centroids {
        let how = if o.centroids {
            "centroids"
        } else {
            "volume centers"
        };
        say(
            p,
            &format!("Setting cras translation parameters to align {how}"),
        );
        let names = o.centroids.then_some(["Ref", "Mov"]);
        let to = centre(p, &reference, names.map(|n| n[0]))?;
        let from = centre(p, &moving, names.map(|n| n[1]))?;
        for (k, v) in (1..).zip(&mut parameters[..3]) {
            *v = f64::from(sub32(from.at(k, 1), to.at(k, 1)));
        }
    }
    p.put_out(b"Init matrix params ");
    p.put_out(&numbers("%7.4f ", &parameters));
    let m = matrix_of(p, &parameters)?;
    let initial = in_place_inverse(p, m)?;
    print(p, "Initial Matrix (RAS2RAS)", &initial);
    if let Some(name) = &o.initial {
        let kind = lta_type::LINEAR_RAS_TO_RAS;
        let mut lta = p.lta_create(Some(&moving), Some(&reference), Some(&initial), kind)?;
        lta.subject = subject(o);
        let status = written(p, &lta, name)?;
        if status != 0 {
            return Ok(status);
        }
        if o.initial_only {
            say(p, "--init-reg-save-only requested so exiting now");
            return Ok(0);
        }
    }
    let places = o.schema.places(o.count);
    let mut fitted = vec![0.0; o.count.max(0) as usize];
    for (v, &place) in fitted.iter_mut().zip(&places) {
        *v = parameters[place];
    }
    p.put_out(b"Initial parameters to be opt ");
    p.put_out(&numbers("%7.4f ", &fitted));

    let draw = "Creating random numbers for coordinate dithering";
    say(
        p,
        if o.move_samples {
            draw
        } else {
            "NOT Creating random numbers for coordinate dithering"
        },
    );
    if o.move_values {
        say(p, "Performing intensity dithering");
        let how = match moving_dither {
            Some(_) => "input dither volume",
            None => "computed dither",
        };
        say(
            p,
            &format!("Performing intensity dithering on mov with {how}"),
        );
    } else {
        say(p, "NOT Performing intensity dithering");
    }
    let field = (o.move_samples || o.move_values).then(|| Stream::new(p, o.seed));
    let smallest = o.separations.iter().fold(100, |a, &b| a.min(b));
    settings(p, o, smallest, threads);
    check_separations(p, o)?;

    let how = |name| Making {
        name,
        percent: o.percent,
        smallest,
        smooth: o.smooth,
        threads,
    };
    let of_moving = p.vox2ras_scanner(&moving.geom, 0, false)?;
    let of_reference = p.vox2ras_scanner(&reference.geom, 0, false)?;
    let made = volumes::made(p, &moving, &how("mov"))?;
    // (a volume of the moving one's dither is added whatever --no-intensity-dither says)
    let bytes = volumes::moving_bytes(p, &made, moving_dither.as_ref())?;
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    let moving_bytes = Moving::new(&bytes, size(&moving), threads);
    drop((made, bytes, moving_dither));
    let made = volumes::made(p, &reference, &how("ref"))?;
    let values = field.as_ref().filter(|_| o.move_values);
    let reference_bytes = volumes::reference_bytes(&made, values, threads);
    drop(made);
    // (their headers go into the registration's file)
    reference.voxels = None;
    say(p, "COREGpreproc() done");
    if let Some(name) = &o.moving_output {
        p.put_out(&[b"Saving mov to ", &name[..], b"\n"].concat());
        p.write_named(&mut moving, name)?;
    }
    moving.voxels = None;
    let mut log = None;
    if let Some(name) = &o.log_file {
        match std::fs::File::create(larmorx_fs_core::files::path_of(name)) {
            Ok(file) => log = Some(file),
            Err(_) => {
                let what = b"ERROR: could not open ";
                return Err(error(p, &[what, name, b" for writing"]));
            }
        }
    }

    say(p, "Testing if mov and target overlap");
    let samples = field.as_ref().filter(|_| o.move_samples);
    let filter = filter(p);
    let glibc = p.mode().reproduce();
    let mut search = Search {
        measure: Measure::new(&moving_bytes, [filter; 2], glibc, threads),
        frames: search::frames(p, &of_moving, &of_reference)?,
        all: parameters,
        fitted,
        places,
        flat: o.schema.flat(),
        outside: o.outside,
        separation: 4,
        points: Points::new(&reference_bytes, 4, samples, threads),
        evaluations: 0,
        log,
        last: Cost { cost: 0.0, hits: 0 },
        matrices: None,
    };
    let cost = search.cost(p)?;
    p.put_out(&doubles("Init cost %15.10f\n", &[cost]));
    let overlap = search.overlap(voxels);
    p.put_out(&overlap);
    if search.last.hits == 0 {
        return Err(error(p, &[b"ERROR: mov and ref do not overlap"]));
    }
    print_matrices(p, &search, "Initial");
    if let Some(name) = &o.initial_cost_file {
        write_number(p, name, &doubles("%20.10f\n", &[cost]))?;
        return Ok(0);
    }
    for (k, &separation) in o.separations.iter().enumerate() {
        say(
            p,
            &format!("sep = {separation} -----------------------------------"),
        );
        if separation != search.separation {
            search.separation = separation;
            search.points = Points::new(&reference_bytes, separation as usize, samples, threads);
        }
        if k == 0 && o.brute_force {
            search.brute_force(p, o)?;
        }
        search.powell(p, o)?;
    }
    finish(p, o, &search, [&moving, &reference], voxels, start)
}

/// The settings of the search (`COREGprint`).
fn settings(p: &mut Process, o: &Options, smallest: i32, threads: usize) {
    let list: String = o.separations.iter().map(|s| format!("{s:2} ")).collect();
    let mut text = format!(
        "Separation list ({}): {list}  min = {smallest}\n",
        o.separations.len()
    );
    let flag = u8::from;
    text += &format!("DoSmoothing {}\n", flag(o.smooth));
    text += &format!("DoCoordDither {}\n", flag(o.move_samples));
    text += &format!("DoIntensityDither {}\n", flag(o.move_values));
    text += &format!("nitersmax {}\n", o.most_iterations);
    p.put_out(text.as_bytes());
    let numbers = [o.tolerance, o.line_tolerance, o.percent, 7.0, 7.0];
    let line = "ftol %5.3e\nlinmintol %5.3e\nSatPct %f\nHist FWHM %f %f\n";
    p.put_out(&doubles(line, &numbers));
    say(p, &format!("nthreads {threads}"));
}

fn print_matrices(p: &mut Process, search: &Search, when: &str) {
    if let Some([scanner, voxels]) = &search.matrices {
        print(p, &format!("{when}  RefRAS-to-MovRAS"), scanner);
        print(p, &format!("{when}  RefVox-to-MovVox"), voxels);
    }
}

/// The outputs (§7).
fn finish(
    p: &mut Process,
    o: &Options,
    search: &Search,
    [moving, reference]: [&Mri; 2],
    voxels: i32,
    start: Instant,
) -> Result<i32, Stop> {
    let Some([scanner, between]) = &search.matrices else {
        return Ok(1);
    };
    let (mut m, mut kind) = (between, lta_type::LINEAR_VOX_TO_VOX);
    if o.scanner {
        kind = lta_type::LINEAR_RAS_TO_RAS;
        let right = "the matrix between scanner coordinates";
        if !tell(p, &FS_1749, "the voxels' matrix", right) {
            m = scanner;
        }
    }
    let Some(back) = inverse(p, Some(m))? else {
        p.note(&FS_1325, "an error");
        return Err(failed(p, "ERROR: the registration has no inverse"));
    };
    let mut lta = p.lta_create(Some(moving), Some(reference), Some(&back), kind)?;
    lta.subject = subject(o);
    let output = o.output.clone().unwrap_or_default();
    if p.lta_write(&lta, &output)? != 0 {
        return Ok(1);
    }
    if let Some(name) = &o.register_file {
        p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
        if p.lta_write(&lta, name)? != 0 {
            return Ok(1);
        }
    }
    print_matrices(p, search, "Final");
    let mut all = [0.0; 12];
    for (&place, &v) in search.places.iter().zip(&search.fitted) {
        all[place] = v;
    }
    p.put_out(b"Final matrix parameters ");
    p.put_out(&numbers("%7.4f ", &all));
    p.put_out(b"Final opt parameters ");
    p.put_out(&numbers("%7.4f ", &search.fitted));
    if let Some(name) = &o.parameter_file {
        write_number(p, name, &numbers("%7.4f ", &search.fitted))?;
    }
    if let Some(name) = &o.cost_file {
        write_number(p, name, &doubles("%20.13f \n", &[search.last.cost]))?;
    }
    let overlap = search.overlap(voxels);
    p.put_out(&overlap);
    let taken = start.elapsed().as_secs_f64();
    p.put_out(&doubles("mri_coreg RunTimeSec %4.1f sec\n", &[taken]));
    if !o.conform {
        let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or_default();
        let (moving, reference) = (name(&o.moving), name(&o.reference));
        say(p, "To check run:");
        let mut line = [
            b"   tkregisterfv --mov ",
            &moving[..],
            b" --targ ",
            &reference,
        ]
        .concat();
        line.extend([b" --reg ", &output[..], b" "].concat());
        if let Some(subject) = &o.subject {
            line.extend([b"--s ", &subject[..], b" --surfs "].concat());
        }
        p.put_out(&line);
    }
    p.put_out(b"\n\nmri_coreg done\n\n");
    Ok(0)
}
