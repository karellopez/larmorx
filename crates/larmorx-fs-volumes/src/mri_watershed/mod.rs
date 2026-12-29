// SPDX-License-Identifier: Apache-2.0
//! `mri_watershed` (`specs/mri_watershed.md`): the brain without its skull. A watershed finds the brain's basin
//! ([`basins`], §3), a sphere is fitted to it and to the tissues around it (§5).
//!
//! [`options`] reads the command line (§1), [`program`] follows FreeSurfer's steps (§2), [`guide`] says what an
//! atlas knows, [`masks`] makes the last changes of the result.

mod alike;
mod balloon;
mod basins;
mod fitted;
mod flood;
mod guide;
mod local;
mod masks;
mod options;
mod surfaces;
mod template;
mod tissues;
mod white;

use larmorx_core::defects::{FS_1668, FS_1669, FS_1670, FS_1853};
use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_core::io::transform::Map;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};

use crate::input::{Reader, is_conformed};
use crate::text::doubles;
use basins::Watershed;
use guide::Guide;
use options::{Options, Template};

const PROGRAM: &str = "mri_watershed";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// Columns, rows and slices.
type Size = [usize; 3];

/// `Error(text)`: FreeSurfer's message, and the end of the program.
fn error(p: &mut Process, text: &str) -> Stop {
    p.put_out(format!("\nmri_watershed Error: {text}\n").as_bytes());
    Stop::Exit(1)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&command, PROGRAM.as_bytes());
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = words.get(1..).unwrap_or_default();
    if versions > 0 && args.is_empty() {
        return Ok(0);
    }
    p.diag_init();
    p.put_out(b"\n");
    let (mut o, [input, output]) = options::parse(p, args)?;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut reader = Reader::default();
    if o.copy {
        p.put_out(b"Info: simply copying input to output and exiting\n");
        let mut m = reader.read_named(p, input)?.ok_or(Stop::Exit(1))?;
        let status = p.mri_write(&mut m, output, -1)?;
        p.put_out(b"mri_watershed done\n");
        return Ok(status & 0xff);
    }
    let asked = |v: Option<f32>| v.is_some_and(|v| v != 0.0);
    if o.atlas.is_none() && (asked(o.basin_prior) || asked(o.weight)) {
        let text = "One of the flags you're using needs a registration file to be effective\n";
        return Err(error(p, text));
    }
    if o.dark < 0 {
        p.note(&FS_1670, "an error in both modes");
        p.put_err(b"mri_watershed: -dark needs a number that is not below 0\n");
        return Err(Stop::Exit(1));
    }
    let mut edits = None;
    if let Some([before, after, _]) = &o.keep {
        let read = [before, after].map(|name| reader.read_named(p, name));
        let [before, after] = read;
        edits = Some([before?.ok_or(Stop::Exit(1))?, after?.ok_or(Stop::Exit(1))?]);
    }
    let Some(mut m) = reader.read_named(p, input)? else {
        return Err(error(p, "read failed\n"));
    };
    m.cmdlines.push(command);
    let mut space = match o.atlas.take() {
        Some((atlas, transform)) => {
            o.basin_prior = o.basin_prior.filter(|&v| v != 0.0).or(Some(0.32));
            o.weight = o.weight.filter(|&v| v != 0.0).or(Some(0.82));
            if o.height == 25 {
                o.height = 10;
            }
            let Map::Array(lta) = transform.map else {
                p.note(&FS_1669, "an error");
                if p.mode().reproduce() {
                    return Err(CRASHED);
                }
                p.put_err(b"mri_watershed: -brain_atlas needs a linear transform\n");
                return Err(Stop::Exit(1));
            };
            Some(voxel_to_voxel(p, &atlas, lta, &m)?.with(atlas))
        }
        None => {
            (o.regions, o.weighted) = (false, false);
            None
        }
    };
    let mut again = o.weighted;
    let ends = |end: &[u8]| input.ends_with(end);
    let unchanged = is_conformed(p, &m.geom)
        && m.kind == types::UCHAR
        && m.nframes == 1
        && (ends(b".mgz") || ends(b".mgh"));
    if !is_conformed(p, &m.geom) {
        p.put_out(b"conforming input...\n");
        let scanner = match &space {
            // (an input without a place in the scanner gets one here)
            Some(_) if p.mri_get_conform_matrix(&mut m)?.is_some() => {
                Some(p.extract_i_to_r(&m.geom)?)
            }
            _ => None,
        };
        m = p.mri_conform(&m)?.ok_or(CRASHED)?;
        if let (Some(space), Some(scanner)) = (&mut space, scanner) {
            // (the product's sums in double precision: another last bit moves voxels on the borders of the priors)
            let from_scanner = p.inverse_of(&scanner)?.ok_or(Stop::Exit(1))?;
            let conformed = p.extract_i_to_r(&m.geom)?;
            let to_input = p.matrix_multiply_d(Some(&from_scanner), Some(&conformed), None)?;
            let Returned::New(to_input) = to_input else {
                return Err(Stop::Exit(1));
            };
            p.put_out(b"updating LTA to account for conformation\n");
            // (the way of a conformed voxel: to the input's, then to the atlas's)
            let reproduce = p.mode().reproduce();
            let what = if reproduce {
                "the two the other way round"
            } else {
                "from the conformed volume to the input, then to the atlas"
            };
            p.note(&FS_1853, what);
            space.matrix = if reproduce {
                product(p, &to_input, &space.matrix)?
            } else {
                product(p, &space.matrix, &to_input)?
            };
        }
        o.conformed = true;
        again = true;
    } else if m.kind != types::UCHAR {
        p.put_out(b"changing type of input volume to 8 bits/voxel...\n");
        m = p
            .mri_change_type(&m, types::UCHAR, 0.0, 0.999, 0)?
            .ok_or(CRASHED)?;
        again = true;
    }
    options::seeds_inside(p, &o, [m.geom.width, m.geom.height, m.geom.depth])?;
    let guide = match &space {
        Some(s) => Some(Guide::of(p, &s.atlas, &s.volume, &s.matrix)?),
        None => None,
    };
    drop(space);
    let stripped = m;
    let Some(mut m) = strip(p, &mut o, &stripped, guide.as_ref(), threads)? else {
        p.put_out(b"\n**********************************************************\n         MRIstripSkull failed.\n************************************************************\n");
        return Ok(255);
    };
    let mut stripped = Some(stripped);
    if again {
        // (the file once more: where nothing was changed, what was read of it is still there)
        let whole = stripped.take_if(|_| unchanged && o.keep.is_none());
        m = match whole {
            Some(mut whole) => {
                whole.cmdlines.pop();
                // (a masked volume is a new one, which does not know how the phase was encoded)
                whole.pedir = None;
                let (to, on) = (&mut whole.voxels, &m.voxels);
                for (to, on) in to.iter_mut().flatten().zip(on.iter().flatten()) {
                    *to = if *on == 0 { 0 } else { *to };
                }
                whole
            }
            None => {
                let Some(mut whole) = reader.read_named(p, input)? else {
                    return Err(error(p, "read failed\n"));
                };
                masks::masked(p, &mut whole, &mut m)?
            }
        };
    }
    if let Some(t) = o.threshold {
        masks::below(p, &mut m, t, threads)?;
    }
    if !o.exclude.is_empty() {
        p.put_out(b"Applying XMasks\n");
        masks::exclude(p, &mut m, &o.exclude, threads)?;
    }
    p.put_out(b"\n\n******************************\nSaving ");
    p.put_out(&[output, b"\n"].concat());
    p.mri_write(&mut m, output, -1)?;
    if let (Some([.., name]), Some([before, after]), Some(of)) = (&o.keep, &edits, &stripped) {
        masks::keep(p, &m, of, [before, after], name)?;
    }
    p.put_out(b"done\n");
    masks::others(p, &mut m, &o.masks)?;
    if let Some(name) = &o.usage {
        p.write_rusage(b"", name);
    }
    p.put_out(b"mri_watershed done\n");
    Ok(0)
}

/// An atlas's space: its geometry and the way there from the input's voxels.
struct Way {
    volume: VolGeom,
    matrix: Matrix,
}

struct Space {
    volume: VolGeom,
    matrix: Matrix,
    atlas: Atlas,
}

impl Way {
    fn with(self, atlas: Atlas) -> Space {
        let Way { volume, matrix } = self;
        Space {
            volume,
            matrix,
            atlas,
        }
    }
}

fn product(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_multiply(Some(a), Some(b), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// The space of an atlas's volume.
fn space_of(atlas: &Atlas) -> VolGeom {
    let g = &atlas.geometry;
    VolGeom {
        valid: 1,
        ras_good_flag: 1,
        width: g.width,
        height: g.height,
        depth: g.depth,
        xsize: g.sizes[0],
        ysize: g.sizes[1],
        zsize: g.sizes[2],
        x: g.cosines[0],
        y: g.cosines[1],
        z: g.cosines[2],
        c: g.centre,
        ..VolGeom::default()
    }
}

/// §2.4: the transform between voxels. One between scanner coordinates becomes one, and the atlas takes the input's grid.
fn voxel_to_voxel(p: &mut Process, atlas: &Atlas, lta: Lta, m: &Mri) -> Result<Way, Stop> {
    let atlas = space_of(atlas);
    let kind = lta.kind;
    let first = lta.xforms.into_iter().next().ok_or(CRASHED)?;
    let matrix = first.m_l.ok_or(CRASHED)?;
    if kind == lta_type::LINEAR_VOX_TO_VOX {
        return Ok(Way {
            volume: atlas,
            matrix,
        });
    }
    p.put_out(b"INFO: original RAS-to-RAS transform\n");
    p.matrix_print(Some(false), Some(&matrix), 5);
    let mut volume = m.geom.clone();
    if volume.c != first.dst.c {
        let reproduce = p.mode().reproduce();
        let what = if reproduce {
            "the input's centre"
        } else {
            "the target's centre"
        };
        p.note(&FS_1668, what);
        if !reproduce {
            volume.c = first.dst.c;
        }
    }
    let from_ras = p.extract_i_to_r(&volume)?;
    let from_ras = p.inverse_of(&from_ras)?.ok_or(Stop::Exit(1))?;
    let to_ras = p.extract_i_to_r(&m.geom)?;
    let half = product(p, &matrix, &to_ras)?;
    let matrix = product(p, &from_ras, &half)?;
    p.put_out(b"INFO: modified VOX-to-VOX transform\n");
    p.matrix_print(Some(false), Some(&matrix), 5);
    let sides = [
        ("width", atlas.width, volume.width),
        ("height", atlas.height, volume.height),
        ("depth", atlas.depth, volume.depth),
    ];
    for (what, from, to) in sides.into_iter().filter(|s| s.1 != s.2) {
        p.put_out(format!("gca {what} modified from {from} to {to}\n").as_bytes());
    }
    let sizes = [
        ("xsize", atlas.xsize, volume.xsize),
        ("ysize", atlas.ysize, volume.ysize),
        ("zsize", atlas.zsize, volume.zsize),
    ];
    for (what, from, to) in sizes.into_iter().filter(|s| s.1 != s.2) {
        let text = format!("gca {what} modified from %.3f to %.3f\n");
        p.put_out(&doubles(&text, &[from, to].map(f64::from)));
    }
    Ok(Way { volume, matrix })
}

/// §3 to §5: the brain of a volume of bytes; none where it was not found.
fn strip(
    p: &mut Process,
    o: &mut Options,
    m: &Mri,
    guide: Option<&Guide>,
    threads: usize,
) -> Result<Option<Mri>, Stop> {
    let g = &m.geom;
    let size: Size = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let input = &m.voxels.as_deref().ok_or(CRASHED)?[..size.iter().product()];
    let mut v = input.to_vec();
    let mut weighted = None;
    if let (Some(guide), Some(weight)) = (guide, o.weight.filter(|&w| w != 0.0)) {
        p.put_out(b"Weighting the input with atlas information before watershed\n");
        guide.weigh(&mut v, size, weight, threads);
        weighted = (o.weighted && o.template != Template::None).then(|| v.clone());
    }
    let Some(found) = basins::find(p, o, &mut v, size, guide, m, threads)? else {
        return Ok(None);
    };
    let result = if o.template == Template::None {
        let on = alone(&found, &v, size);
        input.iter().zip(on).map(|(v, on)| v * on).collect()
    } else {
        drop(v);
        let subject = fitted::Subject {
            options: o,
            found: &found,
            input,
            volume: m,
            guide,
            threads,
        };
        fitted::fitted(p, &subject, size, weighted)?
    };
    let mut out = crate::voxels::like(p, m, types::UCHAR, 1)?;
    let voxels = out.voxels.as_deref_mut().ok_or(CRASHED)?;
    voxels[..result.len()].copy_from_slice(&result);
    Ok(Some(out))
}

/// §4: the watershed's brain, grown at its border over voxels like the border's.
fn alone(found: &Watershed, v: &[u8], [w, h, d]: Size) -> Vec<u8> {
    let brain = found.brain();
    let mut out = brain.clone();
    let [y, z] = [w as isize, (w * h) as isize];
    let faces = [1, -1, y, -y, z, -z];
    let near: Vec<isize> = (0..27)
        .map(|k: isize| (k % 3 - 1) + (k / 3 % 3 - 1) * y + (k / 9 - 1) * z)
        .collect();
    let (mut front, mut next) = (Vec::new(), Vec::new());
    for k in (0..brain.len()).filter(|&k| brain[k] != 0) {
        let at = |s: isize| k.checked_add_signed(s).filter(|&k| k < brain.len());
        let (mut sum, mut n, mut inside) = (u32::from(v[k]), 1, 0);
        for j in faces.into_iter().filter_map(at) {
            if brain[j] != 0 {
                sum += u32::from(v[j]);
                n += 1;
            }
            inside += usize::from(brain[j] != 0);
        }
        let mean = (sum / n) as i32;
        if inside == 6 || mean <= found.csf {
            continue;
        }
        front.clear();
        front.push(k);
        for _ in 0..2 {
            next.clear();
            for &k in &front {
                let [x, y, z] = [k % w, k / w % h, k / w / h];
                if x == 0 || y == 0 || z == 0 || x + 1 == w || y + 1 == h || z + 1 == d {
                    continue;
                }
                for &s in &near {
                    let j = k.wrapping_add_signed(s);
                    let alike = 100 * (i32::from(v[j]) - mean).abs() < 15 * mean;
                    if brain[j] == 0 && alike {
                        out[j] = 1;
                        next.push(j);
                    }
                }
            }
            next.sort_unstable();
            next.dedup();
            std::mem::swap(&mut front, &mut next);
        }
    }
    out
}
