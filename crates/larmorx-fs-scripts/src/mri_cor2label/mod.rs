// SPDX-License-Identifier: Apache-2.0
//! `mri_cor2label` (`specs/mri_cor2label.md`): a label from the voxels of a volume, or the vertices of an overlay, that have a value.
//!
//! [`options`] reads the command line; [`patches`] keeps the largest patches of a label on a surface; [`program`] follows FreeSurfer's steps. The
//! voxels are looked through once, in their order, and only those that are taken get a point.

mod options;
mod patches;

use larmorx_core::defects::{FS_1958, FS_1959, FS_1960, FS_1961, FS_2516};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::{mris_read, read_shape};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_volumes::input::Reader;
use larmorx_fs_volumes::text::doubles;
use larmorx_fs_volumes::voxels::Reading;

use crate::{ABORTED, CRASHED};
use options::{Best, Named, Options, parse};

const PROGRAM: &str = "mri_cor2label";
/// The usage, and after its last line the help.
const HELP: &str = include_str!("help.txt");
/// Where the usage ends.
const USAGE_ENDS: &str = "print out help information\n\n";
/// FreeSurfer's buffer for the surface's name.
const BUFFER: usize = 2000;

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = words.get(1..).unwrap_or_default();
    if versions > 0 {
        // (said before all that follows)
        p.flush();
        if args.is_empty() {
            return Ok(0);
        }
    }
    if args.is_empty() {
        let end = HELP
            .find(USAGE_ENDS)
            .map_or(HELP.len(), |k| k + USAGE_ENDS.len());
        p.put_out(&HELP.as_bytes()[..end]);
        return Ok(1);
    }
    let o = parse(p, args)?;
    let input = o.input.clone().unwrap_or_default();
    p.put_out(format!("{VERSION}\n").as_bytes());
    p.put_err(&[b"Loading mri ", &input[..], b"\n"].concat());
    let mut reader = Reader::default();
    let Some(mut m) = reader.read_named(p, &input)? else {
        let reproduce = p.mode().reproduce();
        let told = ["status 1", "FreeSurfer's crash"];
        p.note(&FS_1958, told[usize::from(reproduce)]);
        return Err(Stop::Exit(if reproduce { CRASHED } else { 1 }));
    };
    let mut threshold = o.threshold;
    if let Some(best) = &o.best {
        threshold = Some(at_best(p, &mut reader, best, &mut m)?).and(threshold);
    }
    if !matches!(o.surface, Some(Named::Subject(..))) {
        p.put_out(b"------- Vox2RAS of input volume -----------\n");
        let k = p.vox2ras_tkreg(&m.geom)?;
        p.matrix_print(Some(false), Some(&k), 5);
    }
    let surface = match &o.surface {
        Some(named) => Some(read_surface(p, named, &m, o.clean)?),
        None => None,
    };
    // (a surface's label names its subject, a volume's its file)
    let (subject, name) = match &o.surface {
        Some(Named::Subject(subject, ..) | Named::File(_, subject)) => (Some(&subject[..]), None),
        None => (None, o.label.as_deref()),
    };
    let needless = subject == Some(b"") && !p.env.is_set("SUBJECTS_DIR");
    let mut label = if needless && p.mode().fix() {
        // (no subject: nothing is looked for in the subjects' folder)
        p.note(&FS_2516, "the label without the folder");
        p.label_alloc(1, None, None)?
    } else {
        if needless {
            p.note(&FS_2516, "FreeSurfer's end");
        }
        p.label_alloc(1, subject, name)?
    };
    label.places = scan(p, &o, threshold, &m, surface.as_ref())?;
    label.n_points = label.places.len() as i32;
    finish(p, &o, m, label, surface.as_ref())
}

/// `--opt` (§2, step 2): the threshold at which the voxels at or above it sum up in the map closest to the number asked for; the volume is made 0
/// below it, 1 elsewhere.
fn at_best(p: &mut Process, reader: &mut Reader, best: &Best, m: &mut Mri) -> Result<f64, Stop> {
    p.put_out(b"Computing optimal threshold\n");
    let Some(map) = reader.read_named(p, &best.map)? else {
        return Err(Stop::Exit(1));
    };
    let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth];
    let small = [map.geom.width < w, map.geom.height < h, map.geom.depth < d].contains(&true);
    if best.step <= 0.0 || best.step.is_nan() || small {
        // (FreeSurfer never ends, or reads outside the map)
        let what = if small {
            "the map is smaller than the input"
        } else {
            "a step that is not above 0 never ends"
        };
        p.note(&FS_1959, "an error, status 1");
        p.put_err(format!("ERROR: --opt: {what}\n").as_bytes());
        return Err(Stop::Exit(1));
    }
    // the voxels by column, then row, then slice
    let mut pairs = Vec::with_capacity(m.vox_per_vol as usize);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                pairs.push((v, p.mri_get_vox_val(&map, x, y, z, 0, 0)?));
            }
        }
    }
    let (mut found, mut sum_there, mut least) = (0.0, 0.0, 1e11);
    let mut threshold = best.step;
    while threshold < 1.0 {
        let (mut sum, mut hits) = (0.0f64, 0usize);
        for &(v, area) in &pairs {
            if f64::from(v) >= threshold {
                sum += f64::from(area);
                hits += 1;
            }
        }
        let error = (sum - best.target).abs();
        if error < least {
            (found, sum_there, least) = (threshold, sum, error);
        }
        if hits == 0 {
            break;
        }
        threshold += best.step;
    }
    let text = "GetOptThresh: optThresh=%g, optSumVal=%g, targetSumVal=%g, errmin=%g\n";
    p.put_out(&doubles(text, &[found, sum_there, best.target, least]));
    p.put_out(&doubles("Binarizing at %g\n", &[found]));
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                let on = if v < found as f32 { 0.0 } else { 1.0 };
                p.mri_set_vox_val(m, x, y, z, 0, on, 0)?;
            }
        }
    }
    Ok(found)
}

/// A surface, and its measures where they are asked for (FreeSurfer's reading makes them always, and can end at them).
type Read = (Surface, Option<Shape>);

/// FS-1961: a surface's name that FreeSurfer's buffer does not hold.
fn fits(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if name.len() < BUFFER {
        return Ok(());
    }
    if p.mode().fix() {
        p.note(&FS_1961, "the name as it is");
        return Ok(());
    }
    p.note(&FS_1961, "FreeSurfer's abort");
    p.put_err(b"*** buffer overflow detected ***: terminated\n");
    Err(Stop::Exit(ABORTED))
}

/// The surface of the values, `measured` for its patches.
fn read_surface(p: &mut Process, named: &Named, m: &Mri, measured: bool) -> Result<Read, Stop> {
    let file = match named {
        Named::File(name, _) => name.clone(),
        Named::Subject(subject, hemi, surface) => {
            let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)");
            let own = [subject, &b"/surf/"[..], hemi, b".", surface].concat();
            [folder, b"/", &own].concat()
        }
    };
    fits(p, &file)?;
    p.put_out(&[b"Loading surf ", &file[..], b"\n"].concat());
    let threads = p.io_threads();
    let read = if measured || p.mode().reproduce() {
        read_shape(p, &file, true, threads)?.map(|(s, shape)| (s, Some(shape)))
    } else {
        mris_read(p, &file, true)?.map(|s| (s, None))
    };
    let Some((surface, shape)) = read else {
        return Err(Stop::Exit(1));
    };
    let voxels = i64::from(m.geom.width) * i64::from(m.geom.height) * i64::from(m.geom.depth);
    let vertices = surface.mesh.vertices();
    if vertices as i64 != voxels {
        let text =
            format!("ERROR: dim mismatch between surface ({vertices}) and input ({voxels})\n");
        p.put_out(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    Ok((surface, shape))
}

/// The points of the voxels that are taken (§2, step 4).
fn scan(
    p: &mut Process,
    o: &Options,
    threshold: Option<f64>,
    m: &Mri,
    surface: Option<&Read>,
) -> Result<Vec<LabelPoint>, Stop> {
    p.put_err(b"Scanning the volume\n");
    let [w, h, _] = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(1) as usize);
    let k = p.vox2ras_tkreg(&m.geom)?;
    let to_space: [[f32; 4]; 3] =
        std::array::from_fn(|r| std::array::from_fn(|c| k.at(r as i32 + 1, c as i32 + 1)));
    let id = o.id.unwrap_or(0);
    let taken = |v: f32| match threshold {
        // (what is no number is not below a threshold, nor 0)
        _ if o.statistic => v != 0.0,
        Some(t) => f64::from(v) >= t || v.is_nan(),
        None => v as i32 == id && !v.is_nan(),
    };
    let mut points = Vec::new();
    let values = Reading::of(p, m, 0)?;
    let mut said = Vec::new();
    let mut piece = [0f32; 1024];
    let count = m.vox_per_vol as usize;
    for first in (0..count).step_by(piece.len()) {
        let piece = &mut piece[..(count - first).min(1024)];
        values.read(first, piece);
        for (i, &v) in piece.iter().enumerate().filter(|(_, v)| taken(**v)) {
            let n = first + i;
            let voxel = [n % w, n / w % h, n / w / h];
            let [x, y, z] = match surface {
                Some((s, _)) => s.position.at(n),
                None => {
                    let at = voxel.map(|c| c as f32);
                    to_space.map(|[a, b, c, d]| a * at[0] + b * at[1] + c * at[2] + d)
                }
            };
            if o.verbose {
                let [c, r, s] = voxel;
                said.extend(format!("{:5}   {c:3} {r:3} {s:3}   ", points.len()).bytes());
                said.extend(doubles("%6.2f %6.2f %6.2f \n", &[x, y, z].map(f64::from)));
            }
            points.push(LabelPoint {
                vno: if surface.is_some() { n as i32 } else { -1 },
                x,
                y,
                z,
                stat: if o.statistic { v } else { 0.0 },
                ..LabelPoint::default()
            });
        }
    }
    p.put_out(&said);
    p.put_out(format!("Found {} label voxels\n", points.len()).as_bytes());
    Ok(points)
}

/// What is made of the points (§2, steps 5 to 9).
fn finish(
    p: &mut Process,
    o: &Options,
    m: Mri,
    mut label: Label,
    surface: Option<&Read>,
) -> Result<i32, Stop> {
    let count = label.points().len();
    if let Some(name) = &o.volume {
        p.put_out(&[b"Writing volume to  ", &name[..], b"\n"].concat());
        let voxel = m.geom.xsize * m.geom.ysize * m.geom.zsize;
        let text = doubles("%f\n", &[f64::from(count as f32 * voxel)]);
        let mut file = match CFile::open(name, b"w") {
            Ok(file) => file,
            Err(_) => {
                p.put_out(&[b"ERROR: could not open  ", &name[..], b"\n"].concat());
                return Ok(1);
            }
        };
        file.write_bytes(&text);
        let _ = file.close();
    }
    let Some(out) = &o.label else {
        return Ok(0);
    };
    if count == 0 {
        let id = o.id.unwrap_or(-1);
        p.put_out(format!("ERROR: found no voxels matching id {id} \n").as_bytes());
        return Ok(1);
    }
    let sums = label
        .points()
        .iter()
        .fold([0f32; 3], |[x, y, z], q| [x + q.x, y + q.y, z + q.z]);
    if let Some((s, shape)) = surface {
        if let Some(shape) = shape.as_ref().filter(|_| o.clean) {
            p.put_out(b"Removing holes and islands\n");
            patches::clean(p, s, shape, &mut label)?;
        }
        if o.dilations != 0 {
            p.put_out(format!("Dilating label {} times \n", o.dilations).as_bytes());
            if o.dilations < 1 {
                p.error_printf(codes::BAD_PARM, b"LabelDilate: num_times < 1");
            }
            patches::dilate(s, &mut label, o.dilations);
        }
        if o.erosions != 0 {
            p.put_out(format!("Eroding label {} times\n", o.erosions).as_bytes());
            if o.erosions < 1 {
                p.error_printf(codes::BAD_PARM, b"LabelErode: num_times < 1");
            }
            patches::erode(s, &mut label, o.erosions);
        }
        if o.ring > 0 {
            patches::ring(s, &mut label, o.ring);
        }
    }
    p.put_out(&[b"Writing label file ", &out[..], b"\n"].concat());
    let mut failed = p.label_write(&label, out)? != 0;
    let mean = sums.map(|v| f64::from(v / count as f32));
    p.put_out(&doubles("Centroid: %6.2f  %6.2f  %6.2f \n", &mean));
    if let (Some((name, value)), Some(_)) = (&o.mask, surface) {
        p.put_out(&[b"Creating binary mask ", &name[..], b"\n"].concat());
        failed |= !write_mask(p, &m, &label, name, *value)?;
    }
    if failed {
        let reproduce = p.mode().reproduce();
        let told = ["status 1", "status 0"];
        p.note(&FS_1960, told[usize::from(reproduce)]);
        if !reproduce {
            return Ok(1);
        }
    }
    p.put_err(b"mri_cor2label completed SUCCESSFULLY\n");
    Ok(0)
}

/// `--m`: the label as an overlay of a value, 0 elsewhere: whether it could be written.
fn write_mask(
    p: &mut Process,
    m: &Mri,
    label: &Label,
    name: &[u8],
    value: i32,
) -> Result<bool, Stop> {
    let mut mask = p.mri_clone_different_type(m, types::INT)?;
    // (a volume of its own: neither the input's degrees of freedom nor what its numbers stand for)
    (mask.dof, mask.intent, mask.version) = (1, 0, 1);
    let [w, h, _] = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(1));
    for q in label.points().iter().filter(|q| q.deleted == 0) {
        let [x, y, z] = [q.vno % w, q.vno / w % h, q.vno / w / h];
        p.mri_set_vox_val(&mut mask, x, y, z, 0, value as f32, 0)?;
    }
    Ok(p.mri_write(&mut mask, name, -1)? == 0)
}
