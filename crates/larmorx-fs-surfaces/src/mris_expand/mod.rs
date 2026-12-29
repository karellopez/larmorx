// SPDX-License-Identifier: Apache-2.0
//! `mris_expand`: a surface moved outwards by a distance, or by a share of the cortex's thickness, without passing through itself
//! (`specs/mris_expand.md`). fMRIPrep's surface in the middle of the cortex is made with it.
//!
//! Every vertex is drawn towards a target of its own, in some hundred steps with ever shorter averages of the pull. A step's terms are the
//! library's; its moves, one vertex after the other and no face through another, are `mris_place_surface`'s ([`moves`]): what could be in a
//! vertex's way is found for all faces at once, and only those few are looked at in FreeSurfer's order. With a share of the thickness the
//! targets come first ([`aim`]): the point of the outer surface that belongs to each vertex, found by moving the vertices over the sphere until
//! the lines to it run side by side.

mod aim;
mod hold;
mod options;
mod push;
mod shares;
mod steps;
mod watch;

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::{FS_2057, FS_2058, FS_2063, FS_2064, FS_2380};
use larmorx_fs_core::files::{file_exists, path_of};
use larmorx_fs_core::io::errno::ENOENT;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Surface, names, positions, read, values, write};

use crate::mris_curvature::text;
use options::{CRASH, Call, Options, failed, parse, refused};

const PROGRAM: &str = "mris_expand";

pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let call = parse(p, left.get(1..).unwrap_or_default())?;
    let started = Instant::now();
    let threads = p.io_threads().max(1);
    team(threads, || expand(p, &call, threads, started))
}

/// What the program says it is about to do.
fn tell(p: &mut Process, c: &Call) {
    let o = &c.options;
    let how = if o.own {
        let map = if o.drawn().is_some() {
            b"random"
        } else {
            o.map.as_deref().unwrap_or(b"(null)")
        };
        [b"by percentages in ", map].concat()
    } else if o.share {
        let of = text("%2.1f", 100.0 * f64::from(c.distance));
        format!("by {of}% of thickness").into_bytes()
    } else {
        format!("by {} mm", text("%2.1f", c.distance.into())).into_bytes()
    };
    p.put_out(
        &[
            b"expanding surface ",
            c.surface,
            b" ",
            &how,
            b" and writing it to ",
            c.output,
            b"\n",
        ]
        .concat(),
    );
}

/// The surface to a file; FreeSurfer goes on when it cannot be written.
fn save(p: &mut Process, surface: &mut Surface, s: &Shape, file: &[u8]) -> Result<(), Stop> {
    p.put_out(&[b"writing expanded surface to ", file, b"...\n"].concat());
    surface.position = columns(&s.at);
    // (the middle of the box as it was last measured, before the last step)
    surface.centre = s.bounds.centre;
    if write::mris_write(p, surface, file)? != 0 {
        if p.mode().reproduce() {
            p.note(&FS_2064, "status 0 all the same");
        } else {
            p.note(&FS_2064, "status 1");
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

fn expand(p: &mut Process, c: &Call, threads: usize, started: Instant) -> Result<i32, Stop> {
    // T:x-start
    let o = &c.options;
    if o.snapshots.is_some() {
        begin_log(p, c.output)?;
    }
    tell(p, c);
    let Some(mut surface) = read::mris_read(p, c.surface, true)? else {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"MRISread(", c.surface, b") failed"],
        ));
    };
    let mut s = Shape::measured(p, &surface, threads)?;
    if let Some(label) = &o.label {
        leave_out(&mut s, label.points().iter().map(|l| l.vno));
    }
    if o.hops > 1 {
        s.set_hops(p, o.hops)?;
    }
    let share = if o.share {
        Some(share(p, o, &surface, &mut s, c.distance)?)
    } else {
        None
    };
    if let Some(name) = &o.original {
        original(p, &surface, &mut s, name)?;
    } else {
        s.measure(p)?;
        s.store();
    }
    if o.surfaces <= 0 {
        if !p.mode().reproduce() {
            p.note(&FS_2063, "refused");
            return Err(refused(
                p,
                &format!("-n {} asks for no surface", o.surfaces),
            ));
        }
        p.note(&FS_2063, "status 0");
    }
    if surface.geometry.valid == 0
        && let Some(i) = &o.intensity
    {
        surface.geometry = i.volume.geom.clone();
        surface.geometry.valid = 1;
    }
    if o.snapshots.is_some() {
        let host = crate::host::word(&p.env);
        write_log(o, &surface, &host, c.output);
        if o.share {
            write_search_log(&surface, &host, o.hops);
        }
    }
    // T:x-read
    steps::expand(p, o, &mut surface, &mut s, share, c)?;
    // T:x-write
    // T-TELL
    if o.surfaces == 1 {
        save(p, &mut surface, &s, c.output)?;
    }
    let seconds = started.elapsed().as_secs_f64().round() as u64;
    p.put_out(
        format!(
            "surface expansion took {} minutes and {} seconds.\n",
            seconds / 60,
            seconds % 60
        )
        .as_bytes(),
    );
    Ok(0)
}

/// What a share of the thickness is taken of: the outer surface and the sphere.
struct Share {
    pial: Vec<Four>,
    sphere: Vec<Four>,
    /// The sphere's radius, mm.
    radius: f64,
    /// The width of the voxels its faces are looked for in, mm.
    wide: f32,
    /// Each vertex's own share.
    shares: Option<Vec<f32>>,
    /// The vertices outside the label.
    outside: Option<Vec<bool>>,
    /// The watched vertex' thickness, mm.
    thickness: Option<f32>,
}

fn share(
    p: &mut Process,
    o: &Options,
    surface: &Surface,
    s: &mut Shape,
    distance: f32,
) -> Result<Share, Stop> {
    p.put_out(&[b"reading thickness ", &o.thickness[..], b"...\n"].concat());
    let mut thickness = Values::none(surface.mesh.vertices());
    if values::read_values(p, surface, &o.thickness, &mut thickness)? != 0 {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not load thickness file"],
        ));
    }
    let mut other = surface.clone();
    if positions::read_vertex_positions(p, &mut other, &o.pial)? != 0 {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not read pial vertex positions\n"],
        ));
    }
    let pial = fours(&other.position);
    let mut other = surface.clone();
    let read = positions::read_vertex_positions(p, &mut other, b"sphere")? == 0;
    let (sphere, radius) = if read {
        (fours(&other.position), 100.0)
    } else {
        // FreeSurfer goes on with positions it never set
        if !p.mode().reproduce() {
            p.note(&FS_2380, "refused");
            return Err(refused(
                p,
                "there is no sphere beside the surface to look for the outer points on",
            ));
        }
        p.note(&FS_2380, "every vertex at one point");
        // (the vertices are then put on a sphere as large as the surface itself)
        (vec![[0.0; 4]; pial.len()], s.mean_radius())
    };
    let g = &surface.geometry;
    let outside = s.left_out();
    for (v, q) in pial.iter().enumerate() {
        if (0..3).all(|k| (s.at[v][k] - q[k]).abs() < f32::EPSILON) {
            s.rip(v);
        }
    }
    let mut wide = ((g.xsize + g.ysize) + g.zsize) / 3.0;
    if wide <= 0.0 {
        if p.mode().reproduce() {
            p.note(&FS_2058, "FreeSurfer's crash");
            return Err(Stop::Exit(CRASH));
        }
        p.note(&FS_2058, "voxels of 1 mm");
        wide = 1.0;
    }
    let shares = shares::shares(p, o, s, distance)?;
    let there = watch::watched(p, s.vertices());
    let thickness = there.and_then(|v| thickness.curvature.get(v).copied());
    Ok(Share {
        pial,
        sphere,
        radius,
        wide,
        shares,
        outside,
        thickness,
    })
}

/// FreeSurfer reads the finest icosahedron of its own, which it never uses, and ends without it.
fn icosahedron(p: &mut Process) -> Result<(), Stop> {
    // (without a FreeSurfer to ask there is nothing to look for)
    let Some(home) = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec) else {
        return Ok(());
    };
    let file = [&home[..], b"/lib/bem/ic7.tri"].concat();
    if !p.mode().reproduce() || file_exists(&file) {
        return Ok(());
    }
    p.note(&FS_2057, "FreeSurfer's messages");
    p.errno = ENOENT;
    let t = [b"read_icosahedron: could not open ", &file[..], b"\n"].concat();
    p.error_printf(codes::NO_FILE, &t);
    let t = [b"ICOreadOverAlloc(", &file[..], b"): could not open file\n"].concat();
    p.error_printf(codes::NO_FILE, &t);
    Err(failed(
        p,
        codes::NO_FILE,
        &[b"could not open surface file ", &file, b"\n"],
    ))
}

/// The vertices that are not among some left out, and the faces that have one of them.
fn leave_out(s: &mut Shape, kept: impl Iterator<Item = i32>) {
    let mut there = vec![false; s.vertices()];
    for v in kept {
        if let Some(t) = usize::try_from(v).ok().and_then(|v| there.get_mut(v)) {
            *t = true;
        }
    }
    let mesh = s.mesh.clone();
    for v in (0..there.len()).filter(|&v| !there[v]) {
        s.rip(v);
    }
    for (f, face) in mesh.faces().iter().enumerate() {
        if face.iter().any(|&v| !there[v as usize]) {
            s.rip_face(f);
        }
    }
}

/// `-o`: the areas and angles of another surface kept as the original ones (`MRISreadOriginalProperties`, `specs/freesurfer-surfio.md`
/// §124.7).
fn original(p: &mut Process, surface: &Surface, s: &mut Shape, name: &[u8]) -> Result<(), Stop> {
    let mut other = surface.clone();
    let kind = s.kind;
    s.kind = larmorx_fs_surf::shape::form::PATCH;
    if positions::read_vertex_positions(p, &mut other, name)? != 0 {
        let t = [
            b"MRISreadOriginalProperties: could not read surface file ",
            name,
        ]
        .concat();
        p.error_printf(codes::BAD_FILE, &t);
        // (the surface stays a patch, and has no original measures)
        return Ok(());
    }
    let at = s.at.clone();
    s.place(fours(&other.position));
    s.measure(p)?;
    s.measure_triangles(p);
    s.store();
    s.kind = kind;
    s.place(at);
    s.measure(p)?;
    s.measure_triangles(p);
    s.totals.original_area = s.totals.area;
    Ok(())
}

/// What follows the first dot of the output's name.
fn base(output: &[u8]) -> &[u8] {
    let last = names::last_part(output);
    let dot = last.iter().position(|&b| b == b'.');
    dot.map_or(&b"expanded"[..], |i| &last[i + 1..])
}

/// The name of one of several surfaces: `<lh|rh>.<b><number>`.
fn numbered(surface: &Surface, output: &[u8], k: i32) -> Vec<u8> {
    let number = format!("{k:03}");
    [surface.hemisphere.prefix(), base(output), number.as_bytes()].concat()
}

/// `-w`: the log named after the output, in the current folder.
fn log_name(output: &[u8]) -> Vec<u8> {
    [names::last_part(output), b".log"].concat()
}

/// The log begun, before anything is read.
fn begin_log(p: &mut Process, output: &[u8]) -> Result<(), Stop> {
    let log = log_name(output);
    p.put_out(&[b"writing log results to ", &log[..], b"\n"].concat());
    if std::fs::write(path_of(&log), "").is_err() {
        return Err(failed(
            p,
            codes::BAD_PARM,
            &[b"could not open log file ", &log, b"\n"],
        ));
    }
    Ok(())
}

/// What the log holds: the settings and nothing else.
fn write_log(o: &Options, surface: &Surface, host: &[u8], output: &[u8]) {
    let w = &o.weights;
    let mut t = format!(", nav={}, nbrs={}", o.averages[0], o.hops);
    for (name, w) in [
        // (always there, and never asked for)
        ("repulse", 0.025),
        ("angle", w.angle),
        ("spring", w.spring),
        ("spring_norm", w.normalized_spring),
        ("tspring", w.tangential_spring),
        ("nspring", w.normal_spring),
        ("location", w.location),
        ("curv", w.curvature),
    ] {
        if w != 0.0 {
            t += &format!(", l_{name}={}", text("%2.3f", w.into()));
        }
    }
    t += &format!("\nmom=0.00, dt={}\n", text("%2.2f", o.dt));
    for name in ["complete_dist_mat", "rms"] {
        t += &format!("{name} 0\n");
    }
    t += &format!("smooth_averages {}\n", o.smoothing);
    for name in ["remove_neg", "ico_order", "which_surface"] {
        t += &format!("{name} 0\n");
    }
    t += "target_radius 0.000000\nnfields 0\nscale 0.000000\ndesired_rms_height 0.000000\nmomentum 0.000000\n";
    for name in ["nbhd_size", "max_nbrs", "niterations", "nsurfaces"] {
        t += &format!("{name} 0\n");
    }
    t += "SURFACES 3\nflags 0 (0)\n";
    for name in ["use curv", "no sulc", "no rigid align"] {
        t += &format!("{name} 0\n");
    }
    let side = surface.hemisphere.code();
    t += &format!(
        "mris->nsize {}\nmris->hemisphere {side}\nrandomSeed 0\n\n",
        o.hops
    );
    // (it was there when it was begun)
    let t = [b"tol=0.0e+00, sigma=0.0, host=", host, t.as_bytes()].concat();
    let _ = std::fs::write(path_of(&log_name(output)), t);
}

/// `-w` with a share: the settings of the search on the sphere, told twice, in a file that is added to. (Its own name is empty.)
fn write_search_log(surface: &Surface, host: &[u8], hops: i32) {
    let rest = format!(
        ", nav=0, nbrs={hops}, l_nlarea=1.000, l_thick_parallel=1.000\nusing quadratic fit line minimization\n"
    );
    let t = [b"tol=1.0e-01, sigma=0.0, host=", host, rest.as_bytes()].concat();
    let file = [surface.hemisphere.prefix(), b".out"].concat();
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path_of(&file));
    // (nothing hangs on it)
    let _ = log.and_then(|mut f| f.write_all(&t.repeat(2)));
}

/// `-w`: the places the vertices are on their way to, and how far they are, before the way to surface `k` (from 0) begins.
fn write_targets(
    p: &mut Process,
    surface: &Surface,
    s: &Shape,
    target: &[Four],
    output: &[u8],
    k: i32,
) -> Result<(), Stop> {
    let far: Vec<u8> = target
        .iter()
        .zip(&s.at)
        .flat_map(|(t, q)| {
            let d = [t[0] - q[0], t[1] - q[1], t[2] - q[2]].map(f64::from);
            ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() as f32).to_le_bytes()
        })
        .collect();
    let mut m = p.mri_alloc_sequence(target.len() as i32, 1, 1, types::FLOAT, 1)?;
    m.voxels = Some(far);
    let name = [base(output), format!(".target_dist.{k}.mgz").as_bytes()].concat();
    p.put_out(&[b"writing target surface distances to ", &name[..], b"\n"].concat());
    crate::volumes::write(
        p,
        &mut m,
        &[surface.hemisphere.prefix(), &name].concat(),
        -1,
    )?;
    let mut there = surface.clone();
    there.position = columns(target);
    let name = [base(output), format!(".targets.{k}").as_bytes()].concat();
    p.put_out(&[b"writing target surface to ", &name[..], b"\n"].concat());
    write::mris_write(p, &there, &name)?;
    Ok(())
}

/// `-w`: the surface after a number of steps, `<lh|rh>.<b><step>`.
fn snapshot(
    p: &mut Process,
    surface: &Surface,
    s: &Shape,
    output: &[u8],
    step: i64,
) -> Result<(), Stop> {
    let mut there = surface.clone();
    (there.position, there.centre) = (columns(&s.at), s.bounds.centre);
    let step = format!("{step:04}");
    let file = [surface.hemisphere.prefix(), base(output), step.as_bytes()].concat();
    write::mris_write(p, &there, &file)?;
    Ok(())
}
