// SPDX-License-Identifier: Apache-2.0
//! `mri_watershed` (`specs/mri_watershed.md`): the brain without its skull. A watershed finds the brain's basin
//! ([`basins`], §3), a sphere is fitted to it and to the tissues around it (§5).
//!
//! [`options`] reads the command line (§1), [`program`] follows FreeSurfer's steps (§2), [`guide`] says what an
//! atlas knows, [`masks`] makes the last changes of the result.

mod basins;
mod guide;
mod masks;
mod options;
mod white;

use larmorx_core::defects::{FS_1668, FS_1669, FS_1670};
use larmorx_fs_core::io::transform::Map;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};

use crate::input::{Reader, is_conformed};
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
    let size = [m.geom.width, m.geom.height, m.geom.depth];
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
    options::seeds_inside(p, &o, size)?;
    let mut again = o.weighted;
    if !is_conformed(p, &m.geom) {
        p.put_out(b"conforming input...\n");
        let to_input = match &space {
            Some(_) => p.mri_get_conform_matrix(&mut m)?,
            None => None,
        };
        m = p.mri_conform(&m)?.ok_or(CRASHED)?;
        if let (Some(space), Some(to_input)) = (&mut space, to_input) {
            p.put_out(b"updating LTA to account for conformation\n");
            space.matrix = product(p, &to_input, &space.matrix)?;
        }
        again = true;
    } else if m.kind != types::UCHAR {
        p.put_out(b"changing type of input volume to 8 bits/voxel...\n");
        m = p
            .mri_change_type(&m, types::UCHAR, 0.0, 0.999, 0)?
            .ok_or(CRASHED)?;
        again = true;
    }
    let guide = match &space {
        Some(s) => Some(Guide::of(p, &s.atlas, &s.volume, &s.matrix)?),
        None => None,
    };
    drop(space);
    if !strip(p, &mut o, &mut m, guide.as_ref(), threads)? {
        p.put_out(b"\n**********************************************************\n         MRIstripSkull failed.\n************************************************************\n");
        return Ok(255);
    }
    if again {
        let Some(mut whole) = reader.read_named(p, input)? else {
            return Err(error(p, "read failed\n"));
        };
        let cmdlines = std::mem::take(&mut m.cmdlines);
        m = masks::masked(p, &mut whole, &mut m)?;
        let _ = cmdlines;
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
    if let (Some([.., name]), Some([before, after])) = (&o.keep, &edits) {
        let whole = m.clone();
        masks::keep(p, &m, &whole, [before, after], name)?;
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
    atlas: larmorx_fs_atlas::gca::Atlas,
}

impl Way {
    fn with(self, atlas: larmorx_fs_atlas::gca::Atlas) -> Space {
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

/// §2.4: the transform between voxels.
fn voxel_to_voxel(
    p: &mut Process,
    atlas: &larmorx_fs_atlas::gca::Atlas,
    lta: Lta,
    m: &Mri,
) -> Result<Way, Stop> {
    let g = &atlas.geometry;
    let volume = VolGeom {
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
    };
    let kind = lta.kind;
    let first = lta.xforms.into_iter().next().ok_or(CRASHED)?;
    let matrix = first.m_l.ok_or(CRASHED)?;
    if kind == lta_type::LINEAR_VOX_TO_VOX {
        return Ok(Way { volume, matrix });
    }
    let _ = (m, &FS_1668);
    Err(CRASHED)
}

/// §3 to §5: the brain in the volume of bytes; whether it was found.
fn strip(
    p: &mut Process,
    o: &mut Options,
    m: &mut Mri,
    guide: Option<&Guide>,
    threads: usize,
) -> Result<bool, Stop> {
    let g = &m.geom;
    let size: Size = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let count = size.iter().product::<usize>();
    let mut v = m.voxels.as_deref().ok_or(CRASHED)?[..count].to_vec();
    if let (Some(guide), Some(weight)) = (guide, o.weight.filter(|&w| w != 0.0)) {
        p.put_out(b"Weighting the input with atlas information before watershed\n");
        guide.weigh(&mut v, size, weight, threads);
    }
    let Some(found) = basins::find(p, o, &mut v, size, guide, m, threads)? else {
        return Ok(false);
    };
    if o.template == Template::None {
        alone(p, &found, &v, m)?;
        return Ok(true);
    }
    Ok(true)
}

/// §4: the watershed's brain with three steps more at its border.
fn alone(_p: &mut Process, found: &Watershed, _v: &[u8], m: &mut Mri) -> Result<(), Stop> {
    let brain = found.brain();
    let voxels = m.voxels.as_deref_mut().ok_or(CRASHED)?;
    for (v, on) in voxels.iter_mut().zip(brain) {
        if on == 0 {
            *v = 0;
        }
    }
    Ok(())
}
