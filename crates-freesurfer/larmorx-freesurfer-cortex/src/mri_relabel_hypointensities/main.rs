// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_relabel_hypointensities`' program
//! (`mri_relabel_hypointensities/mri_relabel_hypointensities.cpp`): the entry point [`run`]
//! (registered as `mri_relabel_hypointensities` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mri_relabel_hypointensities [options] <segmentation> <surfaces' folder> <output>`: for each
//! hemisphere (both, or `-lh`'s, `-rh`'s) its white surface read; the sided hypointensities (78, 79)
//! made plain ones (77); each voxel of the hemisphere's cortex (3, 42) that lies inside the surface,
//! more than 1 mm from its closest vertex, made a hypointensity; then, twice, each hypointensity
//! with a cortex voxel at one of its faces made cortex again; the segmentation written.
//!
//! FreeSurfer runs all of it on one thread and computes the distance of every voxel to the surface
//! first, which it reads only for a cortex voxel without a vertex near, and then to no effect
//! (FS-1647); the port searches the vertices on the settings' threads and computes the distances only
//! when such a voxel turns up.

use std::io::Write;
use std::ops::Range;

use larmorx_core::defects::{FS_1643, FS_1644, FS_1645, FS_1646, FS_1647};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add, mul, sqrt, sub64};
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mhtfind::VertexPositions;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::positions::save_vertex_positions;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::surfmri::compute_distance_to_surface;
use larmorx_freesurfer_surf::views::{CURRENT_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_volume::coords::voxel_to_surface_ras;
use larmorx_freesurfer_volume::deriv::neighbors;
use larmorx_freesurfer_volume::frames::mri_clone_different_type;

use crate::program::{self, Run, missing_value};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_relabel_hypointensities";
/// `STRLEN`: the room of a surface's name.
const STRLEN: usize = 1024;

/// The labels: the hypointensities (plain, left, right) and the cortices.
const HYPO: i32 = 77;
const LEFT_HYPO: i32 = 78;
const RIGHT_HYPO: i32 = 79;
const LEFT_CORTEX: i32 = 3;
const RIGHT_CORTEX: i32 = 42;

/// `mri_relabel_hypointensities`' entry point: its original arguments (without the program's
/// name), the settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `print_usage`, and the end of the run (status 1).
fn usage(g: &Globals, r: &mut Run) -> Fatal {
    let _ = writeln!(
        r.err,
        "usage: {} [options] <input aseg> <surface  directory> <output aseg>",
        g.progname
    );
    Fatal::Exit(1)
}

/// The hemispheres to process.
struct Sides {
    left: bool,
    right: bool,
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    sides: &mut Sides,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    if is(g, "-help") {
        return Err(usage(g, r));
    }
    if is(g, "lh") || is(g, "lh-only") {
        sides.right = false;
        let _ = writeln!(r.out, "only processing left hemisphere");
        return Ok(0);
    }
    if is(g, "rh") || is(g, "rh-only") {
        sides.left = false;
        let _ = writeln!(r.out, "only processing right hemisphere");
        return Ok(0);
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "debug_voxel") {
        if rest.len() < 4 {
            return Err(missing_value(
                g,
                r,
                &FS_1645,
                NAME,
                &rest[0],
                "a column, a row and a slice",
            ));
        }
        let at = |k: usize| atoi(rest[k].as_bytes());
        (g.gx, g.gy, g.gz) = (at(1), at(2), at(3));
        let _ = writeln!(r.out, "debugging voxel ({}, {}, {})", g.gx, g.gy, g.gz);
        return Ok(3);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'?') | Some(b'U') => Err(usage(g, r)),
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `mri_relabel_hypointensities`' `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut rest = program::start(g, r, NAME, args)?;
    let mut sides = Sides {
        left: true,
        right: true,
    };
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut sides, &rest)?;
        rest.drain(..(1 + n).min(rest.len()));
    }
    if rest.len() < 2 {
        return Err(usage(g, r));
    }
    let output = rest.get(2);
    if output.is_none() {
        // FS-1643: the check asks for one argument less than the program reads
        g.notices.add(
            &FS_1643,
            format!(
                "{NAME}: no output: FreeSurfer relabels the segmentation and crashes (status 139)"
            ),
        );
        if !g.notices.reproduce() {
            return Err(usage(g, r));
        }
    }
    let dir = r.dir;
    let Some(mut aseg) = mri_read_volume(g, r.out, r.err, r.env, dir, &rest[0])? else {
        let m = format!(
            "{}: could not read input segmentation {}",
            g.progname, rest[0]
        );
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let mut sg = SurfGlobals::default();
    // the cortex voxels FreeSurfer means to change and does not (FS-1647), with their labels
    let mut far: Vec<([i32; 3], i32)> = Vec::new();
    for (hemi, wanted, cortex) in [
        ("lh", sides.left, LEFT_CORTEX),
        ("rh", sides.right, RIGHT_CORTEX),
    ] {
        if !wanted {
            continue;
        }
        let fname = format!("{}/{hemi}.white", rest[1]);
        if fname.len() >= STRLEN {
            g.notices.add(
                &FS_1646,
                format!("{NAME}: a surface's name of {} bytes, {STRLEN} or more, is kept whole (FreeSurfer aborts)", fname.len()),
            );
            if g.notices.reproduce() {
                return Err(r.overflow());
            }
        }
        let _ = writeln!(r.out, "reading input surface {fname}...");
        let Some(mut mris) = readwrite::read(g, &mut sg, &mut r.io(), dir, &fname, true)? else {
            let m = format!("{}: could not read surface file {fname}", g.progname);
            log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        save_vertex_positions(g, &mut r.io(), &mut mris, ORIGINAL_VERTICES)?;
        compute_metric_properties(g, &mut sg, &mut r.io(), &mut mris)?;
        let _ = writeln!(r.out, "relabeling {hemi} hypointensities...");
        relabel(g, &mut sg, r, &mut aseg, &mut mris, cortex, &mut far)?;
        // (`MRISfree`: the next hemisphere needs the memory)
        drop(mris);
    }
    // (FreeSurfer's own answer beside it, to count what differs: the last step reaches two voxels further)
    let mut freesurfers = None;
    if !far.is_empty() {
        freesurfers = mri_copy(g, r.out, r.err, &aseg, None)?.into_new();
    }
    if let Some(m) = &mut freesurfers {
        for &([x, y, z], label) in &far {
            mri_set_vox_val(g, r.err, m, x, y, z, 0, label as f32, 0)?;
        }
        neighbouring_gray(g, r, m, &near(&aseg, &far, 4))?;
    }
    let whole = [0..aseg.vg.width, 0..aseg.vg.height, 0..aseg.vg.depth];
    let changed = neighbouring_gray(g, r, &mut aseg, &whole)?;
    let _ = writeln!(
        r.out,
        "{changed} hypointense voxels neighboring cortex changed"
    );
    if let Some(m) = freesurfers {
        let n = differences(g, r, &aseg, &m, &near(&aseg, &far, 2))?;
        if n > 0 {
            let voxels = match n {
                1 => "1 voxel differs".to_owned(),
                _ => format!("{n} voxels differ"),
            };
            g.notices.add(
                &FS_1647,
                format!("{NAME}: cortex deep inside the surface, without a vertex near, is made hypointensity: {voxels} from FreeSurfer's"),
            );
        }
    }
    let Some(output) = output else {
        // (`MRIwrite(mri, NULL)`)
        return Err(r.crash());
    };
    let written = mri_write(g, r.out, r.err, r.env, dir, &mut aseg, output, None, 0)?;
    if written != NO_ERROR {
        g.notices.add(
            &FS_1644,
            format!("{NAME}: {output} was not written: FreeSurfer ends with status 0"),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

/// Where a cortex voxel lies.
#[derive(Clone, Copy)]
enum Place {
    Outside,
    Inside,
    /// No vertex near it.
    Far,
}

/// A cortex voxel's place: inside when the closest vertex (of those in the 8 mm cells around it) is
/// more than 1 mm away and the way from it runs against its normal (`float` arithmetic).
fn place(
    g: &mut Globals,
    err: &mut dyn Write,
    aseg: &mut larmorx_freesurfer_mri::vol_geom::VolGeom,
    mris: &Mris,
    (table, at): (&Mht, Option<&VertexPositions>),
    [x, y, z]: [i32; 3],
) -> Result<Place, Fatal> {
    let mut out = std::io::sink();
    let (_, p) = voxel_to_surface_ras(
        g,
        &mut out,
        err,
        aseg,
        f64::from(x),
        f64::from(y),
        f64::from(z),
    )?;
    let probe = p.map(|c| c as f32);
    // (the same search on the positions taken beforehand: `mhtfind`)
    let vno = match at {
        Some(at) => {
            let (vno, _) = table.find_closest_vertex_no_xyz_at(g, err, mris, at, probe)?;
            usize::try_from(vno).ok()
        }
        None => table.find_closest_vertex_in_table(g, err, mris, probe, 0)?,
    };
    let Some(vno) = vno else {
        return Ok(Place::Far);
    };
    let v = mris.vertex(vno);
    let d = [v.x, v.y, v.z];
    let d: [f32; 3] = std::array::from_fn(|k| sub64(p[k], f64::from(d[k])) as f32);
    let dot = add(add(mul(v.nx, d[0]), mul(v.ny, d[1])), mul(v.nz, d[2]));
    let dist = sqrt(add(add(mul(d[0], d[0]), mul(d[1], d[1])), mul(d[2], d[2])));
    Ok(if dot < 0.0 && dist > 1.0 {
        Place::Inside
    } else {
        Place::Outside
    })
}

/// `relabel_hypointensities(mri, mris, right)`: 78 and 79 made 77; the hemisphere's cortex voxels
/// inside the surface made 77 ([`place`]; one without a vertex near when its signed distance to the
/// surface, `MRIScomputeDistanceToSurface`, is below -1: FS-1647, FreeSurfer means to and never
/// does); their number printed.
fn relabel(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    aseg: &mut Mri,
    mris: &mut Mris,
    cortex: i32,
    far: &mut Vec<([i32; 3], i32)>,
) -> Result<(), Fatal> {
    let (w, h, d) = (aseg.vg.width, aseg.vg.height, aseg.vg.depth);
    let mut voxels: Vec<[i32; 3]> = Vec::new();
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let label = mri_get_vox_val(g, r.err, aseg, x, y, z, 0, 0)? as i32;
                if label == LEFT_HYPO || label == RIGHT_HYPO {
                    mri_set_vox_val(g, r.err, aseg, x, y, z, 0, HYPO as f32, 0)?;
                } else if label == cortex {
                    voxels.push([x, y, z]);
                }
            }
        }
    }
    let table = Mht::create_vertex_table_resolution(g, r.err, mris, CURRENT_VERTICES, 8.0)?;
    let places = places(g, r, aseg, mris, &table, &voxels)?;
    // (the distances need its memory)
    drop(table);
    let mut distances: Option<Mri> = None;
    let mut changed = 0i32;
    for (&[x, y, z], place) in voxels.iter().zip(places) {
        let inside = match place {
            Place::Inside => true,
            Place::Outside => false,
            // FreeSurfer: `dot` is -1 when the distance is not above 0, and such a distance is
            // never above 1 (FS-1647)
            Place::Far if g.notices.reproduce() => false,
            Place::Far => {
                if distances.is_none() {
                    let mut m = mri_clone_different_type(g, r.out, r.err, aseg, MRI_FLOAT)?;
                    let size = m.vg.xsize;
                    compute_distance_to_surface(g, sg, &mut r.io(), mris, Some(&mut m), size)?;
                    distances = Some(m);
                }
                match &distances {
                    Some(m) => mri_get_vox_val(g, r.err, m, x, y, z, 0, 0)? < -1.0,
                    None => false,
                }
            }
        };
        if inside {
            if matches!(place, Place::Far) {
                far.push(([x, y, z], cortex));
            }
            changed += 1;
            mri_set_vox_val(g, r.err, aseg, x, y, z, 0, HYPO as f32, 0)?;
        }
    }
    let _ = writeln!(r.out, "{changed} voxels changed to hypointensity...");
    Ok(())
}

/// [`place`] of every voxel, on the run's threads; on one, with the run's own state, when a thread
/// has something to say.
fn places(
    g: &mut Globals,
    r: &mut Run,
    aseg: &mut Mri,
    mris: &Mris,
    table: &Mht,
    voxels: &[[i32; 3]],
) -> Result<Vec<Place>, Fatal> {
    let at = table.vertex_positions(mris);
    let table = (table, at.as_ref());
    let threads = g.threads.max(1).min(voxels.len().max(1));
    if threads > 1 {
        let known = g.notices.as_slice().len();
        let size = voxels.len().div_ceil(threads);
        let parts: Vec<Option<Vec<Place>>> = std::thread::scope(|sc| {
            let handles: Vec<_> = voxels
                .chunks(size)
                .map(|part| {
                    let mut gw = g.clone();
                    let mut vg = aseg.vg.clone();
                    sc.spawn(move || {
                        let mut err: Vec<u8> = Vec::new();
                        let mut places = Vec::with_capacity(part.len());
                        for &v in part {
                            places.push(place(&mut gw, &mut err, &mut vg, mris, table, v).ok()?);
                        }
                        (err.is_empty() && gw.notices.as_slice().len() == known).then_some(places)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a searching thread"))
                .collect()
        });
        if let Some(parts) = parts.into_iter().collect::<Option<Vec<_>>>() {
            return Ok(parts.into_iter().flatten().collect());
        }
    }
    voxels
        .iter()
        .map(|&v| place(g, r.err, &mut aseg.vg, mris, table, v))
        .collect()
}

/// `relabel_hypointensities_neighboring_gray(mri)`: twice, each hypointensity (77) with a left
/// cortex voxel at one of its faces made left cortex, else with a right one right cortex, as the
/// segmentation stood before the round, among the voxels of `area`; their number.
fn neighbouring_gray(
    g: &mut Globals,
    r: &mut Run,
    aseg: &mut Mri,
    area: &Area,
) -> Result<i32, Fatal> {
    let mut changed = 0i32;
    for _ in 0..2 {
        let mut becomes: Vec<([i32; 3], i32)> = Vec::new();
        for z in area[2].clone() {
            for y in area[1].clone() {
                for x in area[0].clone() {
                    if mri_get_vox_val(g, r.err, aseg, x, y, z, 0, 0)? as i32 != HYPO {
                        continue;
                    }
                    for cortex in [LEFT_CORTEX, RIGHT_CORTEX] {
                        if neighbors(g, r.err, aseg, x, y, z, cortex)? > 0 {
                            becomes.push(([x, y, z], cortex));
                            break;
                        }
                    }
                }
            }
        }
        changed += becomes.len() as i32;
        for ([x, y, z], label) in becomes {
            mri_set_vox_val(g, r.err, aseg, x, y, z, 0, label as f32, 0)?;
        }
    }
    Ok(changed)
}

/// Columns, rows and slices.
type Area = [Range<i32>; 3];

/// The box around these voxels and `by` voxels more on each side.
fn near(aseg: &Mri, voxels: &[([i32; 3], i32)], by: i32) -> Area {
    let size = [aseg.vg.width, aseg.vg.height, aseg.vg.depth];
    std::array::from_fn(|k| {
        let at = voxels.iter().map(|(v, _)| v[k]);
        let (low, high) = (at.clone().min().unwrap_or(0), at.max().unwrap_or(0));
        (low - by).max(0)..(high + by + 1).min(size[k])
    })
}

/// How many voxels of `area` differ.
fn differences(
    g: &mut Globals,
    r: &mut Run,
    a: &Mri,
    b: &Mri,
    area: &Area,
) -> Result<usize, Fatal> {
    let mut n = 0;
    for z in area[2].clone() {
        for y in area[1].clone() {
            for x in area[0].clone() {
                let one = mri_get_vox_val(g, r.err, a, x, y, z, 0, 0)?;
                n += usize::from(one != mri_get_vox_val(g, r.err, b, x, y, z, 0, 0)?);
            }
        }
    }
    Ok(n)
}
