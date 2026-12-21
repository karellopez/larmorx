// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remesh`'s program (`mris_remesh/mris_remesh.cpp`, `main`, and `Remesher::toSurface`):
//! the entry point [`run`] (registered as `mris_remesh` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mris_remesh -i <in> -o <out> (--remesh | --nvert <n> | --edge-len <mm> | --desired-face-area
//! <mm2>) [--iters <n>]`, read by FreeSurfer's `ArgumentParser` (`-h` the help, status 0; a missing
//! required option the help and status 2; a bad number or an unknown option its messages, status
//! 1). The surface read (`MRISread`; none: `error: could not read input surface <name>`, status 1),
//! `iters = <n>` (5 by default), its metric properties computed and the remesher built (which may
//! print about a non-manifold edge); more than one target: `error: must only specify one remeshing
//! target`; then `--nvert` (`target vertices = <n>`, `remeshBKV`), `--remesh` (`standard remeshing
//! without target`, `remeshBK` to 0.8 times the average edge length), `--edge-len` (`target edge
//! length = <mm>`, `remeshBK`), `--desired-face-area` (the vertex count that gives that average
//! face area: `target face area`, `average source face area`, `decimation level`, `target
//! vertices`, `remeshBKV`); none: `error: must specify target edge length, number of vertices, or
//! face area`. The remeshed surface (`toSurface`: the points in `float` as current and original
//! coordinates, the faces attached, `mrisCompleteTopology`, the metric properties), the input's
//! type, status, hemisphere, geometry and transforms copied to it (`MRIScopyMetadata`),
//! `Removing intersections` (`MRISremoveIntersections`), `Remeshed surface quality stats nv0 = <n0>
//! nv = <n>  <ratio>`, the edges, corners and their metrics and the quality table
//! (`MRISprettyPrintSurfQualityStats`), the surface written (its answer not read: FS-1522), `mris_remesh
//! done`, status 0.
//!
//! FreeSurfer has no threads of its own here; the surface read's and the metric properties' loops
//! run on the settings' threads (fs.surf), with one answer for any count.
//!
//! FreeSurfer's defects (`larmorx_core::defects`), corrected by default (`reproduce`: FreeSurfer's
//! behaviour): FS-1520 (a failed check of the remesher aborts, status 134: by default status 1
//! after the same message), FS-1521 (`--desired-face-area` whose vertex count is outside the
//! `int` range: an undefined conversion that happens to give `INT_MIN` and the remesher's
//! `Error: specify number of target vertices!`; by default a clear error), FS-1522 (an output that
//! cannot be written: status 0; by default status 1 without `mris_remesh done`).

use std::io::Write;

use larmorx_core::defects::{FS_1521, FS_1522};
use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, Value, output_help_xml};
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_deform::intersect::remove_intersections;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::names::{MRIS_STL_FILE, mris_file_name_type};
use larmorx_freesurfer_surf::props10::{
    mris_corner_metric, mris_corners, mris_edge_metric, mris_edges, mris_face_metric,
    mris_pretty_print_surf_quality_stats,
};
use larmorx_freesurfer_surf::{alloc, coords, mp, nbhd, readwrite};

use super::remesher::{ABORT, Cx, Remesher, SEGFAULT, g6};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_remesh";

/// `mris_remesh.help.xml`, the help `ArgumentParser` prints.
pub const HELP_XML: &[u8] = include_bytes!("mris_remesh.help.xml");

/// The program's streams, environment and working directory.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mris_remesh`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; an abort or a crash
/// (`reproduce`) loses what FreeSurfer had not written out.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = crate::cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut e = streams.err(&mut terr);
        let mut o = streams.out();
        let mut r = Run {
            out: &mut o,
            err: &mut e,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    let code = i32::from(status);
    streams.finish((code == ABORT || code == SEGFAULT) && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `parser.retrieve<T>(name)` for `T` named by `want`.
fn retrieve(
    g: &mut Globals,
    r: &mut Run,
    p: &ArgumentParser,
    name: &str,
    want: &str,
) -> Result<Value, Fatal> {
    p.retrieve(g, r.err, name, want)
}

/// `Remesher::toSurface()`: a surface of the remesher's points (as current and original
/// coordinates, in `float`) and triangles (attached to their vertices, the missing edges added),
/// its topology completed and its metric properties computed.
fn to_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    rm: &Remesher,
) -> Result<Mris, Fatal> {
    let file = format!("{BUILD_ROOT}/mris_remesh/remesher.cpp");
    let mut surf = alloc::alloc(
        g,
        io.out,
        io.err,
        sg,
        rm.points3d.len() as i32,
        rm.tria.len() as i32,
    )?;
    for (n, p) in rm.points3d.iter().enumerate() {
        let (x, y, z) = (p[0] as f32, p[1] as f32, p[2] as f32);
        coords::set_xyz(g, io, &mut surf, n as i32, x, y, z, &file, 42)?;
        coords::set_original_xyz(g, io, &mut surf, n as i32, x, y, z, &file, 43)?;
    }
    // setFaceAttachmentDeferred(surf, true), then false: its check is always true in 8.2.0
    for (n, t) in rm.tria.iter().enumerate() {
        nbhd::attach_face_wkr(
            g, sg, io, &mut surf, n as i32, t.v[0], t.v[1], t.v[2], false,
        )?;
    }
    nbhd::complete_topology(g, sg, io, &mut surf)?;
    mp::compute_metric_properties(g, sg, io, &mut surf)?;
    Ok(surf)
}

/// `mris_remesh`'s `main(argc, argv)` with `args` = `argv[1..]`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    // the program never sets Progname: FreeSurfer's library messages name it "no name"
    let mut av = Vec::with_capacity(args.len() + 1);
    av.push(NAME.to_owned());
    av.extend(args.iter().cloned());

    let mut parser = ArgumentParser::new(g, r.err)?;
    parser.add_help(g, r.err, HELP_XML)?;
    // required
    parser.add_argument2(g, r.err, "-i", "--input", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-o", "--output", 1, ArgType::String, true)?;
    // one of these is required
    parser.add_argument(g, r.err, "--remesh", 0, ArgType::Unknown, false)?;
    parser.add_argument(g, r.err, "--nvert", 1, ArgType::Int, false)?;
    parser.add_argument(g, r.err, "--edge-len", 1, ArgType::Float, false)?;
    parser.add_argument(g, r.err, "--desired-face-area", 1, ArgType::Float, false)?;
    // optional
    parser.add_argument(g, r.err, "--iters", 1, ArgType::Int, false)?;
    parser.parse(g, r.env, r.out, r.err, &av, output_help_xml)?;

    // read input surface
    let inputname = match retrieve(g, r, &parser, "input", "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let mut sg = SurfGlobals::default();
    let surf = {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        readwrite::read(g, &mut sg, &mut io, r.dir, &inputname, true)?
    };
    let Some(mut surf) = surf else {
        log::fatal(
            g,
            r.err,
            1,
            &format!("could not read input surface {inputname}"),
        )?;
        unreachable!("fs::fatal(1) ends the program");
    };

    // number of iterations
    let iters = if parser.exists(g, r.err, "iters")? {
        match retrieve(g, r, &parser, "iters", "int")? {
            Value::Int(n) => n,
            _ => 0,
        }
    } else {
        5
    };
    let _ = writeln!(r.out, "iters = {iters}");
    let _ = r.out.flush();

    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        mp::compute_metric_properties(g, &mut sg, &mut io, &mut surf)?;
    }

    // init the remesher
    let vertices = surf.vertices.as_deref().unwrap_or(&[]);
    let points: Vec<[f64; 3]> = vertices
        .iter()
        .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)])
        .collect();
    let faces: Vec<[i32; 3]> = surf
        .faces
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|f| f.v)
        .collect();
    let mut remesher = {
        let mut cx = Cx {
            g: &mut *g,
            out: &mut *r.out,
            err: &mut *r.err,
        };
        Remesher::new(&mut cx, points, faces)?
    };

    // quick sanity check to make sure only one remesh method was specified
    let mut numtargets = 0;
    for name in ["remesh", "nvert", "edge-len", "desired-face-area"] {
        numtargets += i32::from(parser.exists(g, r.err, name)?);
    }
    if numtargets > 1 {
        log::fatal(g, r.err, 1, "must only specify one remeshing target")?;
    }

    // the remesher's iterations: an unsigned int
    let it = iters as u32;
    if parser.exists(g, r.err, "nvert")? {
        // remesh to number of vertices
        let nverts = match retrieve(g, r, &parser, "nvert", "int")? {
            Value::Int(n) => n,
            _ => 0,
        };
        let _ = writeln!(r.out, "target vertices = {nverts}");
        let _ = r.out.flush();
        let mut cx = Cx {
            g: &mut *g,
            out: &mut *r.out,
            err: &mut *r.err,
        };
        remesher.remesh_bkv(&mut cx, it, nverts)?;
    } else if parser.exists(g, r.err, "remesh")? {
        // remesh without changing nvertices - just modify the quality
        let _ = writeln!(r.out, "standard remeshing without target");
        let _ = r.out.flush();
        let mut cx = Cx {
            g: &mut *g,
            out: &mut *r.out,
            err: &mut *r.err,
        };
        remesher.remesh_bk(&mut cx, it, -1.0)?;
    } else if parser.exists(g, r.err, "edge-len")? {
        // remesh to target edge length
        let edgelength = match retrieve(g, r, &parser, "edge-len", "float")? {
            Value::Float(x) => x,
            _ => 0.0,
        };
        let _ = writeln!(r.out, "target edge length = {}", g6(f64::from(edgelength)));
        let _ = r.out.flush();
        let mut cx = Cx {
            g: &mut *g,
            out: &mut *r.out,
            err: &mut *r.err,
        };
        remesher.remesh_bk(&mut cx, it, f64::from(edgelength))?;
    } else if parser.exists(g, r.err, "desired-face-area")? {
        // remesh to target face area
        let desired = match retrieve(g, r, &parser, "desired-face-area", "float")? {
            Value::Float(x) => x,
            _ => 0.0,
        };
        let avgfacearea = f64::from(surf.total_area / surf.nfaces as f32);
        let decimation = avgfacearea / f64::from(desired);
        let wanted = (f64::from(surf.nvertices) * decimation).round();
        let nverts = if wanted.is_nan() || wanted >= 2147483648.0 || wanted <= -2147483649.0 {
            g.notices.add(
                &FS_1521,
                format!(
                    "{NAME}: --desired-face-area {} asks for {} vertices, outside the int range (FreeSurfer's conversion is undefined)",
                    g6(f64::from(desired)),
                    g6(wanted)
                ),
            );
            if !g.notices.reproduce() {
                log::fatal(
                    g,
                    r.err,
                    1,
                    &format!(
                        "--desired-face-area {} gives a vertex count outside the int range",
                        g6(f64::from(desired))
                    ),
                )?;
            }
            i32::MIN
        } else {
            wanted as i32
        };
        let _ = writeln!(r.out, "target face area = {}", g6(f64::from(desired)));
        let _ = writeln!(r.out, "average source face area = {}", g6(avgfacearea));
        let _ = writeln!(r.out, "decimation level = {}", g6(decimation));
        let _ = writeln!(r.out, "target vertices = {nverts}");
        let _ = r.out.flush();
        let mut cx = Cx {
            g: &mut *g,
            out: &mut *r.out,
            err: &mut *r.err,
        };
        remesher.remesh_bkv(&mut cx, it, nverts)?;
    } else {
        log::fatal(
            g,
            r.err,
            1,
            "must specify target edge length, number of vertices, or face area",
        )?;
    }

    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    // convert back to MRIS
    let remeshed = to_surface(g, &mut sg, &mut io, &remesher)?;
    drop(remesher);
    let mut remeshed = alloc::copy_metadata(g, io.out, io.err, &sg, &surf, Some(remeshed))?;

    // remove the sea of intersections
    let _ = writeln!(io.out, "Removing intersections");
    let _ = io.out.flush();
    remove_intersections(g, &mut io, &mut remeshed, 0)?;

    // print stats
    let diff = f64::from(remeshed.nvertices) / f64::from(surf.nvertices);
    let _ = writeln!(
        io.out,
        "Remeshed surface quality stats nv0 = {}  nv = {}  {}",
        surf.nvertices,
        remeshed.nvertices,
        g6(diff)
    );
    mris_edges(&mut io, &mut remeshed);
    mris_corners(g, &mut io, &mut remeshed)?;
    mris_face_metric(&sg, &mut io, &mut remeshed);
    mris_edge_metric(g, &sg, &mut io, &mut remeshed)?;
    mris_corner_metric(g, &mut io, &mut remeshed)?;
    let mut table: Vec<u8> = Vec::new();
    let printed =
        mris_pretty_print_surf_quality_stats(g, &mut sg, &mut io, &mut table, &mut remeshed);
    let _ = io.out.write_all(&table);
    let _ = io.out.flush();
    printed?;

    // save
    let outputname = match retrieve_io(g, &mut io, &parser, "output")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let answer = readwrite::write(g, &mut io, r.dir, &mut remeshed, &outputname)?;
    let failed = if mris_file_name_type(g, &outputname) == MRIS_STL_FILE {
        answer == 0
    } else {
        answer != 0
    };
    if failed {
        g.notices.add(
            &FS_1522,
            format!(
                "{NAME}: the output {outputname} was not written: FreeSurfer ends with status 0"
            ),
        );
        if !g.notices.reproduce() {
            log::fatal(g, io.err, 1, &format!("could not write {outputname}"))?;
        }
    }

    let mut s = Some(surf);
    alloc::free(g, io.err, &mut s);
    let mut s = Some(remeshed);
    alloc::free(g, io.err, &mut s);
    let _ = writeln!(io.out, "mris_remesh done");
    Ok(())
}

/// `parser.retrieve<std::string>(name)` with the streams of `io`.
fn retrieve_io(
    g: &mut Globals,
    io: &mut Io,
    p: &ArgumentParser,
    name: &str,
) -> Result<Value, Fatal> {
    p.retrieve(g, io.err, name, "std::string")
}
