// SPDX-License-Identifier: Apache-2.0
//! `mri_robust_register` (`specs/mri_robust_register.md`): the rigid or affine registration of two images,
//! in the space half-way between them, that leaves out what differs for other reasons than the move.
//!
//! [`options`] reads the command line; the registration is [`crate::robust`]'s; here are the images made
//! ready and what is written.

mod options;

use std::time::Instant;

use larmorx_core::defects::{FS_1071, FS_1072, FS_1075, FS_1079, FS_1843};
use larmorx_core::vnl_fixed::det4;
use larmorx_core::vnl_matrix::{matlab_print_long, matlab_print_long_diag};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::cxx::Stream;
use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::regrid;
use crate::robust::debug;
use crate::robust::entropy::{self, Boxes};
use crate::robust::images::scale;
use crate::robust::matrices::{M4, block, long, of_matrix, polar2, say, short, to_matrix};
use crate::robust::powell::Measure;
use crate::robust::registration::{
    self, Cost, Found, Images, Wanted, multiresolution, prepare, saturation, single,
    weights_on_target,
};
use crate::robust::words::minutes;
use crate::voxels::Reading;
use options::{Options, Way};

const PROGRAM: &str = "mri_robust_register";
/// What the measure by segments asks to be cited.
const SEGMENTS: &str = " And for the segmentation based cost function:
 Multimodal image registration through simultaneous segmentation,
 I. Aganj and B. Fischl. IEEE Signal Processing Letters 24(11):1661-1665, 2017.
 https://doi.org/10.1109/LSP.2017.2754263
";

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let start = Instant::now();
    say(p, "8.2.0\n");
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        return Err(options::help(p));
    }
    let o = options::parse(p, args)?;
    if let Some((number, name)) = &o.test {
        let threads = thread_count(p.env.get("OMP_NUM_THREADS")).min(128);
        return crate::robust::trial::run(p, *number, name, threads);
    }
    options::check(p, &o)?;
    run(p, &o, start)
}

fn put(p: &mut Process, parts: &[&[u8]]) {
    p.put_out(&parts.concat());
}

/// `<program>: <what>` as FreeSurfer's error, and the end of the program.
fn fatal(p: &mut Process, code: i32, what: &[&[u8]]) -> Stop {
    let text = [PROGRAM.as_bytes(), b": ", &what.concat()].concat();
    p.error_exit(code, &text).err().unwrap_or(Stop::Exit(1))
}

/// The settings of the registration.
fn settings(p: &Process, o: &Options) -> registration::Options {
    // (the output's name without what follows its last point)
    let name = o.lta.clone().unwrap_or_default();
    let end = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0);
    let name = &name[..end.unwrap_or(name.len())];
    let verbose = if o.debug { 2 } else { o.verbose.clamp(0, 2) };
    registration::Options {
        shape: o.shape(),
        intensity: o.intensity,
        intensity_only: o.intensity_only,
        symmetric: o.symmetric,
        double: o.double,
        cost: o.way.cost(),
        saturation: o.saturation,
        limit: o.limit,
        subsample: if o.subsample > 0 { o.subsample } else { -1 },
        smallest: o.smallest,
        largest: o.largest,
        highest: o.highest,
        verbose,
        centres: o.centres,
        axes: o.axes,
        sizes: o.sizes,
        debug: o.debug.then(|| String::from_utf8_lossy(name).into_owned()),
        threads: thread_count(p.env.get("OMP_NUM_THREADS")).min(128),
        tolerance: o.powell,
        ..registration::Options::default()
    }
}

/// An image as it is read, and as it is registered.
struct Input {
    kept: Mri,
    /// Where the registration takes another one.
    other: Option<Mri>,
}

/// One of the two images with what the options do to it.
fn input(p: &mut Process, o: &Options, which: usize) -> Result<Input, Stop> {
    let (word, name) = [("source", &o.moving), ("target", &o.target)][which];
    let short_name = ["mov", "dst"][which];
    let name = name.as_deref().unwrap_or_default();
    put(p, &[b"reading ", word.as_bytes(), b" '", name, b"'...\n"]);
    let Some(kept) = Reader::default().read_named(p, name)? else {
        let what: &[&[u8]] = &[b"could not open MRI ", word.as_bytes(), b" ", name, b".\n"];
        return Err(fatal(p, codes::NO_FILE, what));
    };
    if kept.nframes != 1 {
        let what: &[&[u8]] = &[
            b"only pass single frame MRI ",
            word.as_bytes(),
            b" ",
            name,
            b".\n",
        ];
        return Err(fatal(p, codes::NO_FILE, what));
    }
    let mut mask = None;
    if let Some(name) = &o.masks[which] {
        put(
            p,
            &[b"reading ", word.as_bytes(), b" mask '", name, b"'...\n"],
        );
        let Some(m) = Reader::default().read_named(p, name)? else {
            let what: &[&[u8]] = &[b"could not open mask volume ", name, b".\n"];
            return Err(fatal(p, codes::NO_FILE, what));
        };
        mask = Some(m);
    }
    let mut other: Option<Mri> = None;
    if o.sobel {
        say(
            p,
            &format!("Converting {short_name} to sobel magnitute image ..."),
        );
        let mut from = kept.clone();
        let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
        let mut size = p.mri_alloc_sequence(
            kept.geom.width,
            kept.geom.height,
            kept.geom.depth,
            types::FLOAT,
            1,
        )?;
        p.mri_copy_header(&kept, Some(&mut size))?;
        p.mri_sobel(&mut from, None, Some(&mut size), threads)?;
        other = Some(size);
    }
    if o.way == Way::Entropy {
        let start = Instant::now();
        let radius = o.radius;
        say(
            p,
            &format!(
                "Converting {short_name} to entropy image (radius {radius} ) ... (can take 1-2 min)"
            ),
        );
        let boxes = Boxes {
            radius: o.radius,
            ball: o.ball,
            correction: o.correction,
        };
        let threads = thread_count(p.env.get("OMP_NUM_THREADS")).min(128);
        let from = other.as_ref().unwrap_or(&kept);
        let mut to = entropy::image(p, from, mask.as_mut(), boxes, threads)?;
        if let Some(name) = &o.entropies[which] {
            p.write_named(&mut to, name)?;
        }
        if which == 0 {
            let seconds = start.elapsed().as_secs_f64().round() as u64;
            say(p, &format!(" Entropy computation took {seconds} seconds."));
        }
        other = Some(to);
    } else if let Some(mut mask) = mask {
        let mut from = other.take().unwrap_or_else(|| kept.clone());
        let done = p.mri_mask(&mut from, &mut mask, Dst::New, 0, 0.0)?;
        other = match done {
            VolOut::New(m) => Some(m),
            _ => Some(from),
        };
    }
    Ok(Input { kept, other })
}

/// The transform that is known already, between the voxels of the two images.
fn known(p: &mut Process, name: &[u8], images: [&Mri; 2]) -> Result<M4, Stop> {
    put(p, &[b"\nreading initial transform '", name, b"'...\n"]);
    if p.transform_file_name_type(name) == lta_type::MORPH_3D_TYPE {
        p.note(&FS_1072, "an error");
        let what: &[&[u8]] = &[
            name,
            b" is not a linear transform (FreeSurfer reads the morph as one here)\n",
        ];
        return Err(fatal(p, codes::BAD_FILE, what));
    }
    let Some(mut lta) = p.lta_read_ex(name, &mut FileSystem)? else {
        let what: &[&[u8]] = &[b"could not read transform file ", name];
        return Err(fatal(p, codes::BAD_FILE, what));
    };
    let [s, t] = images;
    if let Some(one) = lta.xforms.first_mut() {
        if one.src.valid != 1 {
            say(
                p,
                " WARNING: no source geometry (RAS) in transform, assuming movable !!!",
            );
            p.copy_vol_geom_from_mri(s, &mut one.src);
        }
        if one.dst.valid != 1 {
            say(
                p,
                " WARNING: no target geometry (RAS) in transform, assuming destination !!!",
            );
            p.copy_vol_geom_from_mri(t, &mut one.dst);
        }
    }
    p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
    p.lta_modify_src_dst_geom(&mut lta, Some(s), Some(t), f64::from(f32::EPSILON))?;
    p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
    match lta.xforms.first().and_then(|t| t.m_l.as_ref()) {
        Some(m) => Ok(of_matrix(m)),
        None => Err(Stop::Exit(1)),
    }
}

/// The first number of a file as C++ reads it: 1 where there is only white space.
pub(crate) fn first_number(text: &[u8]) -> f64 {
    let mut v = 1.0;
    Stream::new(text).double(&mut v);
    v
}

fn run(p: &mut Process, o: &Options, start: Instant) -> Result<i32, Stop> {
    let s = settings(p, o);
    say(p, "");
    let mut source = input(p, o, 0)?;
    let mut target = input(p, o, 1)?;
    let first = match &o.first {
        Some(name) => Some(known(p, name, [&source.kept, &target.kept])?),
        None => None,
    };
    let mut ratio = 1.0;
    if let Some(name) = &o.ratio_in {
        match crate::input::contents(name) {
            Ok(text) => ratio = first_number(&text),
            Err(e) => {
                p.errno = e;
                let what = [b"Load Iscale input: no such file ( ", &name[..], b" )"].concat();
                p.error_exit(codes::BAD_FILE, &what)?;
            }
        }
    }
    say(p, "");
    let both = [&mut source, &mut target];
    for (k, input) in both.into_iter().enumerate() {
        if o.bytes {
            let from = input.other.get_or_insert_with(|| input.kept.clone());
            say(
                p,
                &format!(
                    "       -- changing data type from {} to 0 (noscale = 0)...",
                    from.kind
                ),
            );
            match p.mri_seq_change_type(from, types::UCHAR, 0.0, 0.999, 0)? {
                Some(new) => *from = new,
                None => {
                    say(p, "ERROR: MRISeqchangeType in MyMRI::setTypeUCHAR");
                    return Err(Stop::Exit(1));
                }
            }
        }
        if o.white[k] {
            let from = input.other.as_ref().unwrap_or(&input.kept);
            let largest = f64::from(largest(p, from)?);
            input.kept.outside_val = largest;
            if let Some(other) = &mut input.other {
                other.outside_val = largest;
            }
            let how = if p.mode().reproduce() {
                "a black background"
            } else {
                "the white background"
            };
            p.note(&FS_1843, how);
        }
    }
    let keep = !o.floats && !matches!(o.way, Way::Powell(_));
    let mut images = {
        let pair = [
            source.other.as_ref().unwrap_or(&source.kept),
            target.other.as_ref().unwrap_or(&target.kept),
        ];
        prepare(p, pair, keep, first.as_ref(), &s)?
    };
    let start_at = (first.as_ref(), ratio);
    let mut s = s;
    let robust = s.cost == Cost::Robust;
    if o.search && robust {
        s.saturation = saturation(p, &mut images, start_at, &s)?;
    }
    let halves = o
        .halves
        .iter()
        .chain(&o.half_transforms)
        .chain([&o.half_weights]);
    let half_way = halves.into_iter().any(Option::is_some);
    let wanted = if robust && (o.weights.is_some() || half_way) {
        Wanted::Weights
    } else {
        Wanted::Transform
    };
    let count = (o.iterations, o.tolerance);
    let found = if o.whole_only && !o.search {
        single(p, &mut images, start_at, count, &s, wanted)?
    } else {
        multiresolution(p, &mut images, start_at, (0, count.0, count.1), &s, wanted)?
    };
    if p.mode().reproduce() {
        source.kept.outside_val = 0.0;
        target.kept.outside_val = 0.0;
    }
    results(
        p,
        o,
        &s,
        [&mut source.kept, &mut target.kept],
        &images,
        &found,
    )?;
    if let Some(name) = &s.debug {
        say(p, "\nTo check debug output, run:");
        let of = |k: &str| format!("{name}-mri{k}.mgz");
        let [s, t, w] = [of("S-mapped"), of("T-mapped"), of("S-weights")];
        say(p, &format!("  tkmedit -f {s} -aux {t} -overlay {w}"));
    }
    say(p, "");
    let text = format!(
        "
Registration took {}

 Thank you for using RobustRegister! 
 If you find it useful and use it for a publication, please cite: 

 Highly Accurate Inverse Consistent Registration: A Robust Approach
 M. Reuter, H.D. Rosas, B. Fischl.  NeuroImage 53(4):1181-1196, 2010.
 http://dx.doi.org/10.1016/j.neuroimage.2010.07.020
 http://reuter.mit.edu/papers/reuter-robreg10.pdf
",
        minutes(start)
    );
    say(p, &text);
    if o.way == Way::Powell(Measure::Segments) {
        say(p, SEGMENTS);
    }
    Ok(0)
}

fn largest(p: &mut Process, m: &Mri) -> Result<f32, Stop> {
    let from = Reading::of(p, m, 0)?;
    let mut largest = from.at(0);
    let mut row = vec![0f32; m.geom.width.max(1) as usize];
    for k in 0..m.vox_per_vol as usize / row.len() {
        from.read(k * row.len(), &mut row);
        largest = row.iter().fold(largest, |l, &v| if v > l { v } else { l });
    }
    Ok(largest)
}

/// A transform of voxels between two images as an array of FreeSurfer's: between their coordinates, or as it
/// is.
pub(crate) fn array(
    p: &mut Process,
    m: &M4,
    [from, to]: [&Mri; 2],
    voxels: bool,
) -> Result<Lta, Stop> {
    let mut by = to_matrix(m);
    let mut kind = lta_type::LINEAR_VOX_TO_VOX;
    if !voxels {
        kind = lta_type::LINEAR_RAS_TO_RAS;
        if let Returned::New(ras) =
            p.mri_voxel_xform_to_ras_xform(from, Some(to), Some(&by), None)?
        {
            by = ras;
        }
    }
    let mut lta = p.lta_alloc(1, Some(from))?;
    lta.kind = kind;
    if let Some(one) = lta.xforms.first_mut() {
        one.m_l = Some(by);
        one.kind = kind;
        p.copy_vol_geom_from_mri(from, &mut one.src);
        p.copy_vol_geom_from_mri(to, &mut one.dst);
    }
    Ok(lta)
}

/// An image on another's grid by a transform between them, its cubic B-spline.
pub(crate) fn resampled(
    p: &mut Process,
    m: &mut Mri,
    grid: &Mri,
    lta: &mut Lta,
) -> Result<Mri, Stop> {
    let g = &grid.geom;
    let mut to = p.mri_alloc(g.width, g.height, g.depth, m.kind, 1, true)?;
    p.mri_copy_header(grid, Some(&mut to))?;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS")).min(128);
    let how = sample_type::CUBIC_BSPLINE;
    regrid::by_array(p, m, Some(&mut to), lta, how, threads)?;
    p.copy_pulse_parameters(m, &mut to);
    Ok(to)
}

/// ... and on the grid that the transform itself leads to.
fn led(p: &mut Process, m: &mut Mri, lta: &mut Lta) -> Result<Mri, Stop> {
    let threads = thread_count(p.env.get("OMP_NUM_THREADS")).min(128);
    match regrid::by_array(p, m, None, lta, sample_type::CUBIC_BSPLINE, threads)? {
        VolOut::New(mut to) => {
            p.copy_pulse_parameters(m, &mut to);
            Ok(to)
        }
        _ => Err(Stop::Exit(1)),
    }
}

/// `1 - w` for every weight.
pub(crate) fn turned(p: &mut Process, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    crate::voxels::change(p, m, 0, threads, |_, values| {
        values.iter_mut().for_each(|v| *v = *v * -1.0 + 1.0);
    })
}

/// The transform in its parts.
pub(crate) fn decomposed(p: &mut Process, m: &M4) -> Result<(), Stop> {
    let (turn, shear, scales) = polar2(p, &block(m))?;
    say(p, " Decompose into Rot * Shear * Scale : \n");
    p.put_out((matlab_print_long(&turn, "Rot") + "\n").as_bytes());
    p.put_out((matlab_print_long(&shear, "Shear") + "\n").as_bytes());
    p.put_out((matlab_print_long_diag(&scales, "Scale") + "\n").as_bytes());
    Ok(())
}

/// What is printed and written of a registration (§3).
fn results(
    p: &mut Process,
    o: &Options,
    s: &registration::Options,
    [source, target]: [&mut Mri; 2],
    images: &Images,
    found: &Found,
) -> Result<(), Stop> {
    let threads = s.threads;
    let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or_default();
    say(p, "\nFinal Transform:");
    let m = images.result(p, &found.transform);
    p.put_out(long(&m, "M").as_bytes());
    say(p, &format!(" Determinant : {}\n", s.number(det4(&m))));
    if o.affine || o.isoscale {
        decomposed(p, &m)?;
    }
    if o.intensity {
        say(
            p,
            &format!("Intenstiy Scale Factor: {}", s.number(found.ratio)),
        );
    }
    say(p, "");
    let mut lta = array(p, &m, [source, target], o.voxels)?;
    {
        // (without one: to no name)
        let name = &name(&o.lta);
        put(p, &[b"writing output transformation to ", name, b" ...\n"]);
        if name.len() >= 1024 {
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "FreeSurfer's abort"
            } else {
                "the name"
            };
            p.note(&FS_1071, how);
            if reproduce {
                p.put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(Stop::Exit(134));
            }
        }
        say(
            p,
            if o.voxels {
                "saving VOX2VOX..."
            } else {
                "converting VOX to RAS and saving RAS2RAS..."
            },
        );
        p.lta_write_ex(&lta, name)?;
    }
    if o.intensity && found.ratio > 0.0 {
        if let Some(name) = &o.ratio_out {
            match CFile::open(name, b"w") {
                Ok(mut file) => {
                    file.write_bytes(short(found.ratio).as_bytes());
                    let _ = file.close();
                }
                Err(e) => p.errno = e,
            }
        }
        if o.way != Way::Entropy {
            say(
                p,
                &format!("Adjusting Intensity of MOV by {}", s.number(found.ratio)),
            );
            scale(p, source, found.ratio, 0.0, threads)?;
        }
    }
    let target_name = name(&o.target);
    let look = |p: &mut Process, name: &[u8]| {
        say(p, "\nTo check aligned result, run:");
        put(p, &[b"  freeview -v ", &target_name, b" ", name, b"\n"]);
    };
    if let Some(name) = &o.mapped {
        say(p, "\nmapmov: resampling MOV to DST ...");
        say(p, " copy ... ");
        say(p, " transform ... ");
        let mut to = resampled(p, source, target, &mut lta)?;
        p.write_named(&mut to, name)?;
        look(p, name);
    }
    if let Some(name) = &o.moved {
        say(
            p,
            "\nmapmovhdr: Changing vox2ras MOV header (to map to DST) ...",
        );
        let mut to = source.clone();
        let ras =
            p.mri_voxel_xform_to_ras_xform(source, Some(target), Some(&to_matrix(&m)), None)?;
        let own = p.extract_i_to_r(&source.geom)?;
        if let Returned::New(ras) = ras
            && let Returned::New(by) = p.matrix_multiply(Some(&ras), Some(&own), None)?
        {
            p.mri_set_voxel_to_ras_xform(&mut to, Some(&by))?;
        }
        if p.write_named(&mut to, name)? != 0 {
            put(p, &[b"ERROR: writing ", name, b"\n"]);
            return Err(Stop::Exit(1));
        }
        look(p, name);
    }
    let on_target = match &found.weights {
        Some(_) => weights_on_target(p, found, s)?,
        None => None,
    };
    if let Some(name) = &o.weights {
        if let Some(w) = &on_target {
            say(p, "\nWriting out Weights ...");
            let mut w = w.clone();
            if !o.kept {
                turned(p, &mut w, threads)?;
            }
            p.write_named(&mut w, name)?;
            say(p, "... overlay the weights:");
            if let Some(image) = o.mapped.as_ref().or(o.moved.as_ref()) {
                put(
                    p,
                    &[
                        b"  freeview -v ",
                        &target_name,
                        b" ",
                        image,
                        b" ",
                        name,
                        b":colormap=heat\n",
                    ],
                );
            }
        } else {
            say(
                p,
                "Warning: no weights could be created! Maybe you ran with --leastsquares??",
            );
        }
    }
    half_way(p, o, s, [source, target], images, found, on_target.as_ref())
}

/// The outputs in the space half-way.
fn half_way(
    p: &mut Process,
    o: &Options,
    s: &registration::Options,
    [source, target]: [&mut Mri; 2],
    images: &Images,
    found: &Found,
    on_target: Option<&Mri>,
) -> Result<(), Stop> {
    let names = o
        .halves
        .iter()
        .chain(&o.half_transforms)
        .chain([&o.half_weights]);
    if names.into_iter().all(Option::is_none) {
        return Ok(());
    }
    say(p, "");
    if !s.symmetric {
        say(
            p,
            "ERROR: no half way space created (symmetry was switched off)!",
        );
        return Ok(());
    }
    if found.grid.is_some() {
        p.note(&FS_1075, "the target's grid");
    }
    let grid = found
        .weights
        .as_ref()
        .map(|(w, _)| w)
        .or(found.grid.as_ref());
    let Some(grid) = grid else {
        say(
            p,
            "ERROR: no half way space created (not implemented for this cost function)!",
        );
        return Ok(());
    };
    say(p, "Creating half way data ...");
    let maps = images.half_way(p, found)?;
    p.put_err(long(&maps[0], "movhw").as_bytes());
    p.put_err(long(&maps[1], "dsthw").as_bytes());
    let mut by = [
        array(p, &maps[0], [source, grid], o.voxels)?,
        array(p, &maps[1], [target, grid], o.voxels)?,
    ];
    for (name, lta) in o.half_transforms.iter().zip(&by) {
        if let Some(name) = name {
            p.lta_write_ex(lta, name)?;
        }
    }
    for (k, m) in [source, target].into_iter().enumerate() {
        if let Some(name) = &o.halves[k] {
            let word = ["movable", "destination"][k];
            say(p, &format!(" creating half-way {word} ..."));
            let mut to = led(p, m, &mut by[k])?;
            p.write_named(&mut to, name)?;
            if s.debug.is_some() {
                match &found.weights {
                    Some((w, _)) => debug::means(p, &to, w, |v| s.number(v))?,
                    None => {
                        let reproduce = p.mode().reproduce();
                        let how = if reproduce {
                            "FreeSurfer's crash"
                        } else {
                            "no means"
                        };
                        p.note(&FS_1079, how);
                        if reproduce {
                            return Err(Stop::Exit(139));
                        }
                    }
                }
            }
        }
    }
    if let Some(name) = &o.half_weights {
        if let Some(w) = on_target {
            say(p, " saving half-way weights ...");
            let mut w = w.clone();
            let mut to = led(p, &mut w, &mut by[1])?;
            if !o.kept {
                turned(p, &mut to, s.threads)?;
            }
            p.write_named(&mut to, name)?;
        } else {
            say(
                p,
                "Warning: no weights have been computed! Maybe you ran with --leastsquares??",
            );
        }
    }
    Ok(())
}
