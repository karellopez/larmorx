// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_volmask`'s program (`mris_volmask/mris_volmask.cpp`): the entry point [`run`] (registered as
//! `mris_volmask` in the crate's `PROGRAMS`), [`main`], the inputs, each surface's signed distances and
//! the masks; the command line is [`super::options`], the signs [`super::signed`].
//!
//! `mris_volmask [options] <subject>`. Read: `<subject>/surf/{lh,rh}.{white,pial}` (other names with
//! `--surf_white`, `--surf_pial`) and `<subject>/mri/aseg.mgz` (`--aseg_name`), which gives the volume. A
//! voxel's distance to a surface is measured up to 3 voxels (`--cap_distance`), positive inside; inside
//! the white surface is a hemisphere's white label, else inside the pial one its ribbon label, else the
//! background; where the hemispheres meet, the left one's label stays. Written into `<subject>/mri`:
//! `ribbon.mgz` (`--out_root`), with `--save_ribbon` each hemisphere's ribbon as 1 and 0, with
//! `--save_distance` the four signed distances; with `--edit_aseg` only `aseg.ribbon.mgz`.
//!
//! The threads: `--parallel` starts four threads, one a surface, whatever `OMP_NUM_THREADS` says;
//! without it one thread. Here each surface's distances and signs are shared among the run's threads,
//! one surface after the other, and the lines name the thread FreeSurfer's schedule gives.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-mris-volmask.md`): FS-1698 (`--rh-only`: a
//! crash), FS-1699 (both hemispheres' "only"), FS-1900 (a background label above 0 is an error),
//! FS-1901 (an output not written: status 0), FS-1902 to FS-1904 (the options' values), FS-1905 (what
//! could not be read is not said), FS-1906 (names past 255 bytes), FS-1907 (no subject), FS-1908 (a
//! voxel no crossing was found for), FS-1909 (`--verbose` never set to false), FS-1910 (the wrong
//! vertices in a message).

use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};

use larmorx_core::defects::{
    FS_1698, FS_1900, FS_1901, FS_1905, FS_1906, FS_1907, FS_1908, FS_1910,
};
use larmorx_freesurfer_core::diag::DIAG_VERBOSE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::matrix_determinant;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_io::colortab::ctab_read_default;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc, mri_copy_header,
};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, extract_i_to_r};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::reverse_face_order;
use larmorx_freesurfer_surf::distfield::surface_distance;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::obbtree::{NoArea, ObbTree};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::ribbonseg::insert_ribbon_into_aseg;
use larmorx_freesurfer_volume::label_coords::{self, sras2vox};

use super::options::{self, Params};
use super::signed::apply_signs;
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_volmask";

/// The bytes of the program's name buffers.
const NAME_BUFFER: usize = 256;
/// The surfaces in the order the program holds them: hemisphere and kind.
const SURFACES: [(&str, &str); 4] = [
    ("lh", "white"),
    ("lh", "pial"),
    ("rh", "white"),
    ("rh", "pial"),
];

/// `mris_volmask`'s entry point: its original arguments (without the program's name), the settings, the
/// two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// A surface as the masks need it: its vertices, faces and volume geometry. FreeSurfer's surface stays
/// whole for `--edit_aseg`.
struct Surface {
    pos: Vec<[f32; 3]>,
    faces: Vec<[i32; 3]>,
    vg: VolGeom,
    whole: Option<Mris>,
}

/// The volume (`mriTemplate`) and the surfaces of the hemispheres asked for, by [`SURFACES`]' order.
struct Inputs {
    template: Mri,
    surfaces: [Option<Surface>; 4],
    /// `<SUBJECTS_DIR>/<subject>/mri`.
    output: String,
}

/// `(float)msec / 1000.0f` as `%2.2f` prints it.
fn seconds(t: &Timer) -> String {
    format!("{:.2}", f64::from(t.milliseconds() as f32 / 1000.0))
}

/// `(float)msec` as `%2.2f` prints it.
fn msec(t: &Timer) -> String {
    format!("{:.2}", f64::from(t.milliseconds() as f32))
}

fn verbose(g: &Globals) -> bool {
    g.gdiag & DIAG_VERBOSE != 0
}

/// `mris_volmask.cpp`'s `main` after its declarations: `args` are the original arguments.
fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let start = Timer::new();
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    // (`Progname` is never set: the library's messages print a NULL)
    g.progname = "(null)".to_owned();
    let p = options::parse(g, r, &left[1..])?;
    if p.verbose {
        g.gdiag |= DIAG_VERBOSE;
    }
    let which: &[usize] = match (p.lh_only, p.rh_only) {
        (false, false) => &[0, 1, 2, 3],
        (true, false) => &[0, 1],
        (_, true) => &[2, 3],
    };
    if verbose(g) {
        let _ = writeln!(
            r.out,
            "[DEBUG] nSurfDists = {}, vector idx_offset = {}",
            which.len(),
            which[0]
        );
    }
    let mut sg = SurfGlobals::default();
    let mut inputs = load_inputs(g, r, &mut sg, &p, which)?;

    if p.edit_aseg {
        return edit_aseg(g, r, &mut sg, &p, inputs, &start);
    }

    if p.parallel {
        let _ = writeln!(
            r.out,
            "Computing surface distance in parallel ({} threads)",
            which.len()
        );
    } else {
        let _ = writeln!(r.out, "Computing surface distance serially");
    }
    let then = Timer::new();
    let dims = [
        inputs.template.vg.width,
        inputs.template.vg.height,
        inputs.template.vg.depth,
    ];
    let together = p.parallel && !verbose(g);
    if together {
        for (n, &k) in which.iter().enumerate() {
            announce(r, n, k);
        }
    }
    let mut inside: [Vec<u8>; 4] = Default::default();
    for (n, &k) in which.iter().enumerate() {
        let tid = if p.parallel { n } else { 0 };
        if !together {
            announce(r, tid, k);
        }
        let s = inputs.surfaces[k].take().expect("a surface read");
        let dist = signed_distance(g, r, &inputs, s, k, tid, &p, dims)?;
        inside[k] = dist.iter().map(|&d| u8::from(d > 0.0)).collect();
    }
    if verbose(g) {
        let _ = writeln!(
            r.err,
            "[TIMER] {} ComputeSurfaceDistanceFunction() ({} seconds)",
            which.len(),
            seconds(&then)
        );
    }

    // the hemispheres' masks
    let mut masks: [Option<Vec<u8>>; 2] = [None, None];
    for n in 0..which.len() / 2 {
        // FS-1698: the loop's second pass is the right hemisphere's, and with --rh-only it has one
        let hemi = if which.len() == 4 {
            n
        } else if p.rh_only {
            g.notices.add(
                &FS_1698,
                format!("{NAME}: --rh-only: FreeSurfer makes no mask for the right hemisphere and crashes"),
            );
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            1
        } else {
            0
        };
        let tid = if p.parallel { n } else { 0 };
        let (white, ribbon) = [
            (p.label_left_white, p.label_left_ribbon),
            (p.label_right_white, p.label_right_ribbon),
        ][hemi];
        let then = Timer::new();
        let mask: Vec<u8> = std::mem::take(&mut inside[2 * hemi])
            .into_iter()
            .zip(std::mem::take(&mut inside[2 * hemi + 1]))
            .map(|(w, p_)| match (w, p_) {
                (0, 0) => p.label_background,
                (0, _) => ribbon,
                _ => white,
            })
            .collect();
        if verbose(g) {
            let _ = writeln!(
                r.err,
                "[TIMER] [thread {tid}] CreateHemiMask(white={white}, ribbon={ribbon}, background={}) ({} msec)",
                p.label_background,
                msec(&then)
            );
        }
        if p.save_ribbon {
            save_hemisphere(
                g,
                r,
                &inputs,
                ["lh", "rh"][hemi],
                &mask,
                ribbon,
                tid,
                &p,
                dims,
            )?;
        }
        masks[hemi] = Some(mask);
    }

    let then = Timer::new();
    let last = match masks {
        [Some(a), Some(b)] => combine_masks(r, a, &b, p.label_background),
        [a, b] => a.or(b).unwrap_or_default(),
    };
    let mut mask = volume_like(g, r, &inputs.template, dims, MRI_UCHAR, last)?;
    mask.ct = ctab_read_default(g, r.env, r.out, r.err, r.dir);
    if verbose(g) {
        let _ = writeln!(r.err, "[TIMER] finalMask ({} msec)", msec(&then));
    }
    let name = format!("{}/{}.mgz", inputs.output, p.out_root);
    let _ = writeln!(r.out, "writing cortical ribbon mask {name}");
    let _ = r.out.flush();
    write_volume(g, r, &mut mask, &name)?;
    let corner = mask.chunk.as_ref().map_or(0, |c| c[0]);
    if corner != 0 {
        if corner == p.label_background {
            g.notices.add(
                &FS_1900,
                format!("{NAME}: --label_background {corner}: FreeSurfer takes the background's label at the first voxel for an error and ends with status 1"),
            );
        }
        if corner != p.label_background || g.notices.reproduce() {
            let _ = r.out.flush();
            let _ = writeln!(r.err, "ERROR: ribbon has non-zero value at location 0,0,0");
            return Err(Fatal::Exit(1));
        }
    }
    took(r, &start);
    Ok(())
}

fn took(r: &mut Run, start: &Timer) {
    let _ = writeln!(r.err, "mris_volmask took {} seconds", seconds(start));
}

fn announce(r: &mut Run, tid: usize, k: usize) {
    let (hemi, kind) = SURFACES[k];
    let _ = writeln!(
        r.out,
        "[thread {tid}] computing distance to {hemi} {kind} surface"
    );
}

/// `--edit_aseg`: the ribbons put into the segmentation, written as `aseg.ribbon.mgz`.
fn edit_aseg(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    p: &Params,
    mut inputs: Inputs,
    start: &Timer,
) -> Result<(), Fatal> {
    for (k, name, skipped) in [(0, "LH", p.rh_only), (2, "RH", p.lh_only)] {
        if skipped {
            continue;
        }
        let _ = writeln!(r.out, "inserting {name} into aseg...");
        let mut whole = |k: usize| inputs.surfaces[k].take().and_then(|s| s.whole);
        let (Some(mut white), Some(pial)) = (whole(k), whole(k + 1)) else {
            continue;
        };
        insert_ribbon_into_aseg(
            g,
            sg,
            &mut r.io(),
            &mut inputs.template,
            &mut white,
            &pial,
            k == 0,
        )?;
    }
    let name = format!("{}/aseg.ribbon.mgz", inputs.output);
    let _ = writeln!(r.out, "writing output to {name}");
    inputs.template.ct = ctab_read_default(g, r.env, r.out, r.err, r.dir);
    write_volume(g, r, &mut inputs.template, &name)?;
    took(r, start);
    Ok(())
}

/// `InitVolmask` and `LoadInputFiles`: the surfaces of the hemispheres asked for, their faces
/// turned round when the white surface's volume geometry has a positive determinant, then the volume.
fn load_inputs(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    p: &Params,
    which: &[usize],
) -> Result<Inputs, Fatal> {
    if p.subjects_dir.is_empty() {
        let _ = r.out.flush();
        let _ = writeln!(
            r.err,
            "SUBJECTS_DIR not found. Use --sd <dir>, or set SUBJECTS_DIR"
        );
        return Err(Fatal::Exit(1));
    }
    let _ = writeln!(r.out, "SUBJECTS_DIR is {}", p.subjects_dir);
    let _ = r.out.flush();
    if p.subject.is_empty() {
        g.notices.add(
            &FS_1907,
            format!(
                "{NAME}: no subject given: FreeSurfer goes on and looks for files without a name"
            ),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(r.err, "{NAME}: no subject given");
            return Err(Fatal::Exit(1));
        }
    }
    let folder = format!("{}/{}", p.subjects_dir, p.subject);
    let of_subject = |path: String| {
        if p.subject.is_empty() {
            String::new()
        } else {
            path
        }
    };
    let _ = writeln!(r.out, "loading input data...");
    let mut surfaces: [Option<Surface>; 4] = Default::default();
    for pair in which.as_chunks::<2>().0 {
        let mut read: Vec<Mris> = Vec::new();
        for &k in pair {
            let (hemi, kind) = SURFACES[k];
            let root = if k % 2 == 0 {
                &p.surf_white_root
            } else {
                &p.surf_pial_root
            };
            let path = of_subject(format!("{folder}/surf/{hemi}.{root}"));
            let _ = writeln!(r.out, "Loading {path}");
            let dir = r.dir;
            // (the masks need where the vertices are, the edited aseg the whole surface)
            let read_one = if p.edit_aseg {
                readwrite::read
            } else {
                read_to_look
            };
            let Some(s) = read_one(g, sg, &mut r.io(), dir, &path, true)? else {
                let side = if hemi == "lh" { "left" } else { "right" };
                return Err(not_read(g, r, &format!("{side} {kind} surface {path}")));
            };
            read.push(s);
        }
        let m = extract_i_to_r(g, r.out, r.err, &read[0].vg)?;
        if matrix_determinant(g, r.err, &m) > 0.0 {
            let _ = writeln!(
                r.out,
                "INFO: {} surf vg vox2ras determinant is > 0 so reversing face order",
                SURFACES[pair[0]].0
            );
            for s in &mut read {
                reverse_face_order(g, &mut r.io(), s)?;
            }
        }
        for (&k, s) in pair.iter().zip(read) {
            surfaces[k] = Some(Surface {
                pos: s
                    .vertices
                    .iter()
                    .flatten()
                    .map(|v| [v.x, v.y, v.z])
                    .collect(),
                faces: s.faces.iter().flatten().map(|f| f.v).collect(),
                vg: s.vg.clone(),
                whole: p.edit_aseg.then_some(s),
            });
        }
    }
    let path = of_subject(format!("{folder}/mri/{}.mgz", p.aseg_name));
    let _ = writeln!(r.out, "Loading {path}");
    let Some(template) = mri_read_volume(g, r.out, r.err, r.env, r.dir, &path)? else {
        return Err(not_read(g, r, &format!("template mri {path}")));
    };
    Ok(Inputs {
        template,
        surfaces,
        output: format!("{folder}/mri"),
    })
}

/// What `IoError` ends in: FreeSurfer catches its exception by a base whose `what()` its own does not
/// replace, so its text is lost (FS-1905).
fn not_read(g: &mut Globals, r: &mut Run, what: &str) -> Fatal {
    g.notices.add(
        &FS_1905,
        format!("{NAME}: failed to read {what} (FreeSurfer says 'std::exception')"),
    );
    let text = if g.notices.reproduce() {
        "std::exception".to_owned()
    } else {
        format!("failed to read {what}")
    };
    let _ = r.out.flush();
    let _ = write!(
        r.err,
        " Exception caught while processing input files \n{text}\n"
    );
    Fatal::Exit(1)
}

/// `ComputeSurfaceDistanceFunction` and its half of `InitVolmask`: the distances to surface `k` in
/// voxels, positive inside it.
#[allow(clippy::too_many_arguments)]
fn signed_distance(
    g: &mut Globals,
    r: &mut Run,
    inputs: &Inputs,
    s: Surface,
    k: usize,
    tid: usize,
    p: &Params,
    dims: [i32; 3],
) -> Result<Vec<f32>, Fatal> {
    let (hemi, kind) = SURFACES[k];
    let who = format!("[thread {tid}] ComputeSurfaceDistanceFunction()");
    let Surface {
        mut pos, faces, vg, ..
    } = s;
    let then = Timer::new();
    // ConvertSurfaceRASToVoxel
    let mut lio = label_coords::Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let m = sras2vox(g, &mut lio, Some(&vg), &inputs.template)?;
    let Some(rows) = m.as_ref().and_then(rows4x4) else {
        return Err(Fatal::Exit(1));
    };
    if verbose(g) {
        let _ = writeln!(
            r.out,
            "[DEBUG] [thread {tid}] Math::_surfTkrRAS2Vox() start = 0, end = {}",
            pos.len()
        );
    }
    for q in &mut pos {
        let v = mul_rows4(&rows, [q[0], q[1], q[2], 1.0]);
        *q = [v[0], v[1], v[2]];
    }
    if verbose(g) {
        let _ = writeln!(
            r.err,
            "[TIMER] [thread {tid}] Math::ConvertSurfaceRASToVoxel() nvertices = {} ({} msec)",
            pos.len(),
            msec(&then)
        );
    }
    let then = Timer::new();
    let mut dist = surface_distance(g, &pos, &faces, dims, p.cap_value);
    if verbose(g) {
        let _ = writeln!(
            r.err,
            "[TIMER] {who} MRISDistanceField->Generate() ({} seconds)",
            seconds(&then)
        );
        let name = format!("{}/{hemi}.{kind}.distfield.mgz", inputs.output);
        checked_name(g, r, &name)?;
        dist = save_distances(g, r, inputs, dist, dims, &name)?;
        let _ = writeln!(
            r.out,
            "[DEBUG] [thread {tid}] saved {hemi} {kind} unsigned distance field: {name}"
        );
    }
    let then = Timer::new();
    let tree = match ObbTree::build(&pos, &faces, g.threads) {
        Ok(t) => t,
        Err(NoArea([a, b, c])) => {
            // FS-1910: the second vertex's place holds the third one's number
            g.notices.add(
                &FS_1910,
                format!("{NAME}: faces without area: FreeSurfer names the vertices {a}, {c}, {c}"),
            );
            let b = if g.notices.reproduce() { c } else { b };
            let _ = writeln!(
                r.out,
                "error: triangle face defined by vertices {a}, {b}, and {c} has no area!"
            );
            return Err(Fatal::Exit(1));
        }
    };
    drop((pos, faces));
    if verbose(g) {
        let _ = writeln!(
            r.err,
            "[TIMER] {who} MRISOBBTree->ConstructTree() ({} seconds)",
            seconds(&then)
        );
        let [lo, hi] = tree.bounding_box();
        let _ = writeln!(
            r.out,
            "[DEBUG] [thread {tid}] {hemi} {kind} bounding box: [{:.2}, {:.2}, {:.2}] - [{:.2}, {:.2}, {:.2}]",
            lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
        );
    }
    let then = Timer::new();
    let missed = AtomicU32::new(0);
    let reproduce = g.notices.reproduce();
    let tested = apply_signs(&mut dist, dims.map(|x| x as usize), g.threads, |x, y, z| {
        let at = [x, y, z].map(f64::from);
        match tree.point_inclusion(at, false) {
            0 => {
                missed.fetch_add(1, Ordering::Relaxed);
                if reproduce {
                    0
                } else {
                    tree.point_inclusion(at, true)
                }
            }
            s => s,
        }
    });
    let missed = missed.into_inner();
    if missed > 0 {
        g.notices.add(
            &FS_1908,
            format!("{NAME}: {hemi} {kind}: the first face aimed at gave no crossing for some voxels ({missed} tests): FreeSurfer leaves them at distance 0, outside"),
        );
    }
    if verbose(g) {
        let time = seconds(&then);
        let _ = write!(
            r.err,
            "[TIMER] {who} (for loops) apply sign to all the volume points ({time} seconds)\n\
             [TIMER] {who} MRISOBBTree->PointInclusionTest() ({time} seconds) points tested: {}, outside: {}, inside: {}, zeors: {}\n\
             [TIMER] {who} (while loop) apply sign to voxels connected with dist > 1 (0.00 seconds)\n",
            tested.all, tested.outside, tested.inside, tested.zeros
        );
    }
    if p.save_distance {
        let name = format!("{}/{hemi}.d{kind}.{}.mgz", inputs.output, p.out_root);
        checked_name(g, r, &name)?;
        dist = save_distances(g, r, inputs, dist, dims, &name)?;
        let _ = writeln!(
            r.out,
            "[thread {tid}] saved {hemi} {kind} signed distance field ({name})"
        );
    }
    Ok(dist)
}

/// A name FreeSurfer prints into 256 bytes with glibc's checked `sprintf` (FS-1906).
fn checked_name(g: &mut Globals, r: &mut Run, name: &str) -> Result<(), Fatal> {
    if name.len() < NAME_BUFFER {
        return Ok(());
    }
    g.notices.add(
        &FS_1906,
        format!("{NAME}: a name of {} bytes: FreeSurfer's buffer of {NAME_BUFFER} ends the run (status 134)", name.len()),
    );
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(())
}

/// `SaveSurfaceDistances`' volume: the distances written as `float` and given back.
fn save_distances(
    g: &mut Globals,
    r: &mut Run,
    inputs: &Inputs,
    dist: Vec<f32>,
    dims: [i32; 3],
    name: &str,
) -> Result<Vec<f32>, Fatal> {
    let bytes = dist.iter().flat_map(|v| v.to_ne_bytes()).collect();
    let mut m = volume_like(g, r, &inputs.template, dims, MRI_FLOAT, bytes)?;
    write_volume(g, r, &mut m, name)?;
    Ok(dist)
}

/// `SaveHemispheresRibbon` (with `FilterLabel`): the hemisphere's ribbon as 1, the rest 0.
#[allow(clippy::too_many_arguments)]
fn save_hemisphere(
    g: &mut Globals,
    r: &mut Run,
    inputs: &Inputs,
    hemi: &str,
    mask: &[u8],
    label: u8,
    tid: usize,
    p: &Params,
    dims: [i32; 3],
) -> Result<(), Fatal> {
    let ribbon = mask.iter().map(|&v| u8::from(v == label)).collect();
    let mut m = volume_like(g, r, &inputs.template, dims, MRI_UCHAR, ribbon)?;
    m.ct = ctab_read_default(g, r.env, r.out, r.err, r.dir);
    let name = format!("{}/{hemi}.{}.mgz", inputs.output, p.out_root);
    checked_name(g, r, &name)?;
    write_volume(g, r, &mut m, &name)?;
    let _ = writeln!(
        r.out,
        "[thread {tid}] saved {hemi} cortical ribbon mask ({name})"
    );
    if m.chunk.as_ref().is_some_and(|c| c[0] != 0) {
        let _ = writeln!(
            r.err,
            "[ERROR] [thread {tid}] {hemi} ribbon has non-zero value at location 0,0,0"
        );
        return Err(Fatal::Exit(1));
    }
    Ok(())
}

/// `CombineMasks`: the left hemisphere's label where it has one, else the right one's; the voxels
/// both have are counted.
fn combine_masks(r: &mut Run, mut one: Vec<u8>, two: &[u8], background: u8) -> Vec<u8> {
    let mut overlap = 0u32;
    for (a, &b) in one.iter_mut().zip(two) {
        if *a == background {
            *a = b;
        } else {
            overlap += u32::from(b != background);
        }
    }
    let _ = writeln!(r.out, " hemi masks overlap voxels = {overlap}");
    let _ = r.out.flush();
    one
}

/// A volume of one frame with the template's header and these voxels (`MRIalloc`, `MRIcopyHeader`).
fn volume_like(
    g: &mut Globals,
    r: &mut Run,
    template: &Mri,
    [w, h, d]: [i32; 3],
    mtype: i32,
    bytes: Vec<u8>,
) -> Result<Mri, Fatal> {
    let mut m = mri_alloc(g, r.out, r.err, w, h, d, mtype)?;
    mri_copy_header(g, r.out, r.err, template, Some(&mut m))?;
    if let Some(c) = m.chunk.as_mut() {
        if c.len() == bytes.len() {
            *c = bytes;
        } else {
            c[..bytes.len()].copy_from_slice(&bytes);
        }
    }
    Ok(m)
}

/// `MRIwrite`, whose answer FreeSurfer's program does not look at (FS-1901).
fn write_volume(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<(), Fatal> {
    let status = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if status != NO_ERROR {
        g.notices.add(
            &FS_1901,
            format!(
                "{NAME}: {name} could not be written (FreeSurfer goes on and ends with status 0)"
            ),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(r.err, "{NAME}: could not write {name}");
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
