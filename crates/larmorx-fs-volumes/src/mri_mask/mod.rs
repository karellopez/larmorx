// SPDX-License-Identifier: Apache-2.0
//! `mri_mask` (`specs/mri_mask.md`): a volume with the voxels outside a mask set to a value, or
//! cropped to it.
//!
//! [`program`] reads the command line (§1) and follows FreeSurfer's steps (§2); [`steps`] holds
//! what is done to the mask, [`moved`] the mask moved by a transform, [`apply`] the mask applied.
//! FreeSurfer asks for each voxel by a call; the steps here go through the memory in its order.

mod apply;
mod moved;
mod steps;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_269, FS_1132, FS_1133, FS_1135};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div64, narrow, widen};
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::volume::masks::FS_MRIMASK_ALLOW_DIFF_GEOM;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::{Reader, to_int};
use crate::text::doubles;

const PROGRAM: &str = "mri_mask";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// A field of view to crop to.
#[derive(Clone, Copy, Debug)]
struct Fov {
    size: [f64; 3],
    in_mm: bool,
}

/// The command line's settings.
#[derive(Debug)]
struct Options {
    samseg: bool,
    absolute: bool,
    invert: bool,
    /// The labels of the left hemisphere, of the right one.
    hemispheres: [bool; 2],
    no_cerebellum: bool,
    dilate: i32,
    erode: i32,
    /// `-xform`'s file, and the volumes given for its two ends.
    transform: Option<Vec<u8>>,
    from: Option<Mri>,
    to: Option<Mri>,
    threshold: Option<f32>,
    /// The pads before and after each axis, for `-BB` and its forms; `-BBEQ`'s is the first.
    pads: [i32; 6],
    bounding_box: bool,
    equal_box: bool,
    /// The field of view, in voxels or in mm.
    fov: Option<Fov>,
    transfer: Option<f32>,
    value: f32,
    keep_edits: bool,
    /// `-bgnoise`'s scale and sign.
    noise: (f64, i32),
}

#[derive(Clone, Copy)]
enum Act {
    Help,
    Version,
    Samseg,
    Absolute,
    Invert(bool),
    /// 0 the left one, 1 the right one.
    Hemisphere(usize),
    NoCerebellum,
    Dilate,
    Erode,
    Transform,
    Threshold,
    Fov {
        in_mm: bool,
    },
    Pad,
    /// Whether the option is `-crop-crs`, which prints another line.
    PadAxes {
        crop: bool,
    },
    PadSides,
    PadEqual,
    OneGeometry,
    Transfer,
    Value,
    From,
    To,
    KeepEdits,
    DebugVoxel,
    Noise,
}

/// The options after their dash, in any case, and how many values each takes.
const OPTIONS: &[(&str, Act, usize)] = &[
    ("-help", Act::Help, 0),
    ("-usage", Act::Help, 0),
    ("version", Act::Version, 0),
    ("samseg", Act::Samseg, 0),
    ("abs", Act::Absolute, 0),
    ("invert", Act::Invert(true), 0),
    ("no-invert", Act::Invert(false), 0),
    ("lh", Act::Hemisphere(0), 0),
    ("rh", Act::Hemisphere(1), 0),
    ("no_cerebellum", Act::NoCerebellum, 0),
    ("dilate", Act::Dilate, 1),
    ("erode", Act::Erode, 1),
    ("xform", Act::Transform, 1),
    ("T", Act::Threshold, 1),
    ("threshold", Act::Threshold, 1),
    ("crop-to-fov", Act::Fov { in_mm: false }, 3),
    ("crop-to-fov-mm", Act::Fov { in_mm: true }, 3),
    ("BB", Act::Pad, 1),
    ("crop", Act::Pad, 1),
    ("boundingbox", Act::Pad, 1),
    ("crop-crs", Act::PadAxes { crop: true }, 3),
    ("BBM", Act::PadAxes { crop: false }, 3),
    ("boundingboxm", Act::PadAxes { crop: false }, 3),
    ("BBMM", Act::PadSides, 6),
    ("boundingboxmm", Act::PadSides, 6),
    ("BBEQ", Act::PadEqual, 1),
    ("no-allow-diff-geom", Act::OneGeometry, 0),
    ("transfer", Act::Transfer, 1),
    ("oval", Act::Value, 1),
    ("lta_src", Act::From, 1),
    ("src", Act::From, 1),
    ("lta_dst", Act::To, 1),
    ("dst", Act::To, 1),
    ("keep_mask_deletion_edits", Act::KeepEdits, 0),
    ("DEBUG_VOXEL", Act::DebugVoxel, 3),
    ("bgnoise", Act::Noise, 2),
];

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    let (o, names, taken) = parse(p, args)?;
    let [input, mask, out] = names else {
        // (the program's name counts, and so does a value that was not there)
        let count = 1 + names.len() as i64 - taken;
        p.put_out(format!("Incorrect number of arguments, argc = {count}\n").as_bytes());
        return Err(help(p));
    };
    run(p, o, [input, mask, out])
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// A message on standard error, a line, and the end of the program with status 1.
fn stop(p: &mut Process, message: &str) -> Stop {
    p.put_err(format!("{message}\n").as_bytes());
    Stop::Exit(1)
}

/// §1: the options, the arguments after them, and how many values were taken that were not there.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>], i64), Stop> {
    let mut o = Options {
        samseg: false,
        absolute: false,
        invert: false,
        hemispheres: [false; 2],
        no_cerebellum: false,
        dilate: 0,
        erode: 0,
        transform: None,
        from: None,
        to: None,
        threshold: None,
        pads: [0; 6],
        bounding_box: false,
        equal_box: false,
        fov: None,
        transfer: None,
        value: 0.0,
        keep_edits: false,
        noise: (0.0, 0),
    };
    let (mut rest, mut taken) = (args, 0);
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        let Some(&(_, act, count)) = OPTIONS
            .iter()
            .find(|(known, ..)| stricmp(name, known.as_bytes()) == 0)
        else {
            p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
            return Err(help(p));
        };
        let values = &after[..count.min(after.len())];
        rest = &after[values.len()..];
        if values.len() < count {
            if !matches!(act, Act::Transform) {
                return Err(too_few(p, act, arg, count));
            }
            taken = 1;
        }
        option(p, &mut o, act, values)?;
    }
    Ok((o, rest, taken))
}

/// FS-1132: an option whose values run past the arguments.
fn too_few(p: &mut Process, act: Act, arg: &[u8], count: usize) -> Stop {
    if p.mode().fix() {
        p.note(&FS_1132, "an error and the help");
        let needs = format!(" needs {count} value(s)\n");
        p.put_err(&[b"mri_mask: option ", arg, needs.as_bytes()].concat());
        return help(p);
    }
    p.note(&FS_1132, "FreeSurfer's crash");
    if let Act::From | Act::To = act {
        end_of_transform(p, matches!(act, Act::From), b"(null)");
    }
    CRASHED
}

/// `-lta_src`'s and `-lta_dst`'s lines.
fn end_of_transform(p: &mut Process, from: bool, name: &[u8]) {
    let (what, side) = if from {
        ("src volume for the given transform", "src")
    } else {
        ("dst volume for the transform", "dst")
    };
    let head = format!("{what} (given by -xform) is ");
    let tail = format!("\nReading the {side} volume...\n");
    p.put_err(&[head.as_bytes(), name, tail.as_bytes()].concat());
}

/// One option with its values.
fn option(p: &mut Process, o: &mut Options, act: Act, values: &[Vec<u8>]) -> Result<(), Stop> {
    let int = |k: usize| atoi(&values[k]);
    let number = |k: usize| narrow(atof(&values[k]));
    match act {
        Act::Help => return Err(help(p)),
        Act::Version => {
            // (`-version` in lower case is one of the version options every program has)
            p.put_out(format!("{VERSION}\n").as_bytes());
            return Err(Stop::Exit(1));
        }
        Act::Samseg => {
            o.samseg = true;
            p.put_out(b"masking nonbrain using samseg segmentation\n");
        }
        Act::Absolute => o.absolute = true,
        Act::Invert(on) => o.invert = on,
        Act::Hemisphere(side) => o.hemispheres[side] = true,
        Act::NoCerebellum => o.no_cerebellum = true,
        Act::Dilate => {
            o.dilate = int(0);
            p.put_out(format!("dilating mask {} times before applying\n", o.dilate).as_bytes());
        }
        Act::Erode => o.erode = int(0),
        Act::Transform => {
            let name = values.first();
            let shown = name.map_or(&b"(null)"[..], |n| n);
            p.put_err(&[b"transform file name is ", shown, b"\n"].concat());
            o.transform = name.cloned();
        }
        Act::Threshold => {
            o.threshold = Some(number(0));
            let line = doubles("threshold mask volume at %g\n", &[widen(number(0))]);
            p.put_err(&line);
        }
        Act::Fov { in_mm } => {
            let size = [0, 1, 2].map(|k| f64::from(int(k)));
            o.fov = Some(Fov { size, in_mm });
            if in_mm {
                p.put_out(&doubles("CropToFoVmm %g %g %g\n", &size));
            }
        }
        Act::Pad => {
            (o.pads, o.bounding_box) = ([int(0); 6], true);
            p.put_out(format!("cropping npad = {}\n", int(0)).as_bytes());
        }
        Act::PadAxes { crop } => {
            let [c, r, s] = [0, 1, 2].map(int);
            (o.pads, o.bounding_box) = ([c, c, r, r, s, s], true);
            let line = if crop {
                // (the first three pads, as FreeSurfer prints them)
                format!("cropping npad  {c} {c} {r}\n")
            } else {
                format!("bounding box M npad = {c}, {r}, {s}\n")
            };
            p.put_out(line.as_bytes());
        }
        Act::PadSides => {
            (o.pads, o.bounding_box) = ([0, 1, 2, 3, 4, 5].map(int), true);
            p.put_out(format!("bounding box MM npad = {}\n", list(&o.pads)).as_bytes());
        }
        Act::PadEqual => {
            (o.pads[0], o.equal_box) = (int(0), true);
            p.put_out(format!("bounding box eq npad = {}\n", int(0)).as_bytes());
        }
        Act::OneGeometry => p.env.set(FS_MRIMASK_ALLOW_DIFF_GEOM.as_bytes(), b"0"),
        Act::Transfer => {
            o.transfer = Some(number(0));
            let line = "transfer mask voxels=%g to dst vol\n";
            p.put_err(&doubles(line, &[widen(number(0))]));
        }
        Act::Value => {
            o.value = number(0);
            let line = "setting masked output voxels to %2.1f instead of 0\n";
            p.put_err(&doubles(line, &[widen(o.value)]));
        }
        Act::From | Act::To => {
            let from = matches!(act, Act::From);
            end_of_transform(p, from, &values[0]);
            let header = p.read_header(&values[0], ftype::UNKNOWN)?;
            if header.is_none() {
                let text = [b"Could not read file ", &values[0][..], b"\n"].concat();
                p.error_exit(codes::BAD_PARM, &text)?;
            }
            *(if from { &mut o.from } else { &mut o.to }) = header;
        }
        Act::KeepEdits => {
            o.keep_edits = true;
            p.put_err(b"Transferring mask edits ('1' voxels) to dst vol\n");
        }
        Act::DebugVoxel => {
            p.gvoxel = [0, 1, 2].map(int);
            let [x, y, z] = p.gvoxel;
            p.put_out(format!("debugging node ({x}, {y}, {z})\n").as_bytes());
        }
        Act::Noise => {
            let (scale, sign) = (sscanf_f64(&values[0]), sscanf_i32(&values[1]));
            o.noise = (scale.unwrap_or(o.noise.0), sign.unwrap_or(o.noise.1));
        }
    }
    Ok(())
}

fn list(numbers: &[i32]) -> String {
    let texts: Vec<String> = numbers.iter().map(i32::to_string).collect();
    texts.join(", ")
}

/// §2: FreeSurfer's steps.
fn run(p: &mut Process, mut o: Options, [input, mask, out]: [&Vec<u8>; 3]) -> Result<i32, Stop> {
    let mut reader = Reader::default();
    let mut read = |p: &mut Process, what: &str, name: &[u8]| {
        let volume = reader.read_named(p, name)?;
        if volume.is_none() {
            let text = format!("{PROGRAM}: could not read {what} volume ");
            p.error_exit(codes::BAD_PARM, &[text.as_bytes(), name].concat())?;
        }
        volume.ok_or(Stop::Exit(1))
    };
    let mut m = read(p, "source", input)?;
    let colours = m.ct.clone();
    let mut mask = read(p, "mask", mask)?;

    if o.invert {
        let t = o.threshold.map_or(0.5, widen);
        p.put_out(&doubles(
            "Inverting and binarizing mask thresh = %g\n",
            &[t],
        ));
        let absolute = o.absolute;
        let below = |v: f32| (if absolute { v.abs() } else { v }) < narrow(t);
        let count = steps::binarize(p, &mut mask, below)?;
        p.put_out(format!("count {count}\nResetting threshold to 0.5\n").as_bytes());
        o.threshold = Some(0.5);
    }
    p.put_out(format!("DoAbs = {}\n", i32::from(o.absolute)).as_bytes());
    let mask = match o.transform.take() {
        Some(name) if name != b"identity.nofile" => moved::by_transform(p, &o, &name, &m, mask)?,
        _ => Some(mask),
    };
    let Some(mut mask) = mask else {
        return Err(without_mask(p, &o));
    };
    let mut edits = o.keep_edits.then(|| mask.clone());

    if let Some(t) = o.threshold {
        let absolute = o.absolute;
        let above = |v: f32| v.is_nan() || t.is_nan() || (if absolute { v.abs() } else { v }) > t;
        found(p, &mut mask, above)?;
    }
    if o.samseg {
        steps::brain_of_samseg(p, &mut mask)?;
    }
    if o.hemispheres != [false; 2] {
        mask = steps::hemispheres(p, &mask, o.hemispheres, o.no_cerebellum)?;
    }
    if let Some(region) = crop(p, &o, &mask)? {
        p.region_print(&region);
        mask = cut(p, mask, &region)?;
        m = cut(p, m, &region)?;
    }
    let (mask_value, value) = match o.transfer {
        Some(v) => (to_int(p, widen(v)), v),
        None => (0, o.value),
    };
    if o.dilate > 0 {
        p.put_out(format!("Dilating {}\n", o.dilate).as_bytes());
        for _ in 0..o.dilate {
            p.mri_dilate(&mut mask, Dst::Src)?;
        }
    }
    if o.erode > 0 {
        p.put_out(format!("Eroding {}\n", o.erode).as_bytes());
        // (one second volume for all the passes)
        let mut eroded = None;
        for _ in 0..o.erode {
            let to = eroded.as_mut().map_or(Dst::New, Dst::Given);
            if let VolOut::New(made) = p.mri_erode_nn(&mut mask, to, 3, 0)? {
                eroded = Some(made);
            }
            if let Some(eroded) = &eroded {
                p.mri_copy(eroded, Some(&mut mask))?;
            }
        }
    }
    p.put_out(format!("maskval={mask_value}, ").as_bytes());
    p.put_out(&doubles("outval=%g\n", &[widen(value)]));
    let Some(mut masked) = apply::mask(p, m, &mut mask, mask_value, value)? else {
        p.put_out(b"mri_mask: stripping failed\n");
        return Ok(1);
    };
    if let Some(edits) = &mut edits {
        let Some(again) = apply::mask(p, masked, edits, 1, 1.0)? else {
            p.put_out(b"mri_mask: stripping failed on keep_mask_deletion_edits\n");
            return Ok(1);
        };
        masked = again;
    }
    if o.noise.0 > 0.0 {
        steps::noise(p, &mask, &mut masked, o.noise)?;
    }
    drop(mask);
    if colours.is_some() {
        masked.ct = colours;
    }
    p.put_out(&[b"Writing masked volume to ", &out[..], b"..."].concat());
    if p.mri_write(&mut masked, out, -1)? != 0 {
        return Ok(1);
    }
    p.put_out(b"done.\n");
    Ok(0)
}

/// The mask made of 0 and 1, and how much of it is 1.
fn found(p: &mut Process, mask: &mut Mri, one: impl FnMut(f32) -> bool) -> Result<(), Stop> {
    let count = steps::binarize(p, mask, one)?;
    let g = &mask.geom;
    let all = g.width.wrapping_mul(g.height).wrapping_mul(g.depth);
    let part = div64(100.0 * count as f64, f64::from(all));
    p.put_out(format!("Found {count} voxels in mask ").as_bytes());
    p.put_out(&doubles("(pct=%6.2f)\n", &[part]));
    Ok(())
}

/// §2.10: the region to crop to; the last option of the four wins.
fn crop(p: &mut Process, o: &Options, mask: &Mri) -> Result<Option<Region>, Stop> {
    let mut region = None;
    if o.bounding_box {
        p.put_out(format!("Computing bounding box, npad = {}\n", list(&o.pads)).as_bytes());
        region = Some(steps::bounding_box(p, mask, o.pads)?);
    }
    if o.equal_box {
        let pad = o.pads[0];
        let line = format!("Computing bounding box with ncols=nrows, npad = {pad}\n");
        p.put_out(line.as_bytes());
        region = p.region_get_bounding_box_eq_odd(mask, pad)?;
        if region.is_none() {
            if p.mode().reproduce() {
                p.note(&FS_1133, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            p.note(&FS_1133, "an error");
            let what = "mri_mask: ERROR: -BBEQ found no bounding box with as many columns as rows \
                        and an odd number of slices";
            return Err(stop(p, what));
        }
    }
    if let Some(fov) = o.fov {
        let g = &mask.geom;
        let sizes = [g.xsize, g.ysize, g.zsize];
        let size = std::array::from_fn(|k| {
            let n = fov.size[k];
            let n = if fov.in_mm {
                div64(n, widen(sizes[k])).ceil()
            } else {
                n
            };
            to_int(p, n)
        });
        let threshold = o.threshold.map_or(-1e10, widen);
        region = Some(p.mri_crop_to_fov(mask, size, threshold)?);
    }
    Ok(region)
}

/// A volume cut to the region.
fn cut(p: &mut Process, mut m: Mri, region: &Region) -> Result<Mri, Stop> {
    if let Some(cut) = steps::cut(p, &mut m, region)? {
        return Ok(cut);
    }
    match p.mri_extract_region(&mut m, Dst::New, Some(region))? {
        VolOut::New(cut) => Ok(cut),
        _ => Err(Stop::Exit(1)),
    }
}

/// FS-1135: the transform gave no mask. By default an error; FreeSurfer goes on until a step
/// needs the mask.
fn without_mask(p: &mut Process, o: &Options) -> Stop {
    if o.threshold.is_some() || o.samseg || o.hemispheres != [false; 2] {
        return CRASHED;
    }
    if o.bounding_box || o.equal_box || o.fov.is_some() || o.dilate > 0 {
        return CRASHED;
    }
    if o.erode > 0 {
        p.put_out(format!("Eroding {}\n", o.erode).as_bytes());
        for _ in 0..o.erode {
            p.put_out(b"ERROR: MRIerodeNN(): cannot be done in-place\n");
        }
        p.error_printf(codes::BAD_PARM, b"MRIfree: null pointer\n");
    }
    let (mask_value, value) = match o.transfer {
        Some(v) => (to_int(p, widen(v)), v),
        None => (0, o.value),
    };
    p.put_out(format!("maskval={mask_value}, ").as_bytes());
    p.put_out(&doubles("outval=%g\n", &[widen(value)]));
    if p.gdiag != 0 {
        let allow = p.env.get(FS_MRIMASK_ALLOW_DIFF_GEOM);
        let allow = allow.and_then(sscanf_i32).unwrap_or(1);
        p.put_out(format!("MRImask(): AllowDiffGeom = {allow}\n").as_bytes());
    }
    match p.error_exit(codes::BAD_PARM, b"must have a valid MRI (src)") {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(1),
    }
}

/// FS-1135's notice, and by default its error.
fn singular(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if p.mode().reproduce() {
        p.note(&FS_1135, "FreeSurfer goes on without a mask");
        return Ok(());
    }
    p.note(&FS_1135, "an error");
    let tail = b" could not be applied to the mask volume\n";
    p.put_err(&[b"mri_mask: ERROR: the transform ", name, tail].concat());
    Err(Stop::Exit(1))
}

/// FS-269 where a box leaves out voxels of the mask.
fn box_is_short(p: &mut Process) {
    p.note(
        &FS_269,
        "the box ends before the mask's last voxels: FreeSurfer's kept in both modes",
    );
}
