// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_defects_pointset`'s program (`mris_defects_pointset/mris_defects_pointset.cpp`, `main`
//! and `sras2ras`): the entry point [`run`] (registered as `mris_defects_pointset` in the crate's
//! `PROGRAMS`) and [`main`].
//!
//! `mris_defects_pointset -s <surface> -d <defects> -o <pointset> [-l <label>] [-c]`, read by
//! FreeSurfer's `ArgumentParser` (its messages and statuses: `-h` the help, a missing required
//! option the help and status 2). The surface read by `MRISread` (`Reading in surface <name>`),
//! the defect numbers by `MRIread` (`Reading in defect segmentation <name>`); either unreadable
//! ends the program (`error: could not read surface`, `error: could not read defect
//! segmentation`, status 1), as does an overlay whose width is not the surface's vertex count
//! (`error: error: defect overlay (<w> points) does not match surface (<n> vertices)`). With
//! `--label` (`Reading in label <name>`, `LabelRead`; unreadable: `error: could not read label`)
//! the numbers of the vertices outside the label become 0. The number of defects is the largest
//! vertex number (`(int)` of the value); each defect's vertices are averaged in `double` (in
//! vertex order) and, when the surface holds a valid volume geometry, taken from tkregister RAS
//! to scanner RAS in `float` (`RASFromSurfaceRAS_` of a header with that geometry,
//! `MatrixMultiply`); empty defects are skipped. The centroids are written as a JSON point set
//! (`vox2ras` `scanner_ras`, or `tkreg` without a valid geometry), or with `-c` as control points;
//! then `#VMPC# mris_defects_pointset <VmPeak>` and `mris_defects_pointset done`, status 0.
//! FreeSurfer has no threads of its own here; the surface read's loops run on the settings'
//! threads (fs.surf), with one answer for any count.
//!
//! FreeSurfer's defects (`larmorx_core::defects`), corrected by default (`reproduce`:
//! FreeSurfer's behaviour):
//! - **FS-1398**: a vertex is counted by its number truncated, but placed by its number minus 1
//!   truncated (in `float`): a number between 0 and 1 joins defect 1 (FreeSurfer crashes when no
//!   defect reaches 1), a number of 2^24 or more whose `float` minus 1 rounds back up is placed
//!   past the list (dropped).
//! - **FS-1399**: a label with a vertex beyond the surface: `MRISlabel2Mask` fails and FreeSurfer
//!   crashes on the missing mask (status 139); by default a clear error (status 1).
//! - **FS-1400**: an output that cannot be written: FreeSurfer ends with status 0; by default an
//!   error (status 1).
//! - FS-17: a value beyond the `int` range (or NaN) as a defect number (by default saturated, NaN
//!   0; `reproduce` `INT_MIN`).

use std::collections::BTreeMap;
use std::io::Write;

use larmorx_core::defects::{FS_1398, FS_1399, FS_1400};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, Value, output_help_xml};
use larmorx_freesurfer_core::cstd::double_to_int_x86;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::get_vm_peak;
use larmorx_freesurfer_io::label::{label_free, label_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_io::pointset::{Point, PointSet};
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_mri::mri::{
    MRI_UCHAR, mri_alloc_header, mri_copy_vol_geom_to_mri, mri_free,
};
use larmorx_freesurfer_mri::tkreg::ras_from_surface_ras;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::alloc;
use larmorx_freesurfer_surf::labelsurf::mris_label2mask;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_volumes::mri_mask::main::Cout;

/// The program's name as `argv[0]` gives it (`defect2seg` runs it by name).
pub const NAME: &str = "mris_defects_pointset";

/// `mris_defects_pointset.help.xml`, the help `ArgumentParser` prints.
pub const HELP_XML: &[u8] = include_bytes!("mris_defects_pointset.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// The program's streams, environment and working directory. Standard output is kept in `out`
/// until the end (the C library's buffer: a crash in `reproduce` loses what it would).
pub struct Run<'a, 'b> {
    pub out: &'a mut Cout,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mris_defects_pointset`'s entry point: its original arguments (without the program's name),
/// the settings, the two streams; the exit status. The notices of the run follow on standard
/// error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let mut cout = Cout::new(&g);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    // a crash loses what the C library had not written yet
    let keep = if i32::from(status) == SEGFAULT && g.notices.reproduce() {
        cout.kept_by_crash()
    } else {
        cout.buf.len()
    };
    let _ = out.write_all(&cout.buf[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// `std::cout << text << std::endl`.
fn say(r: &mut Run, text: &str) {
    let _ = writeln!(r.out, "{text}");
    let _ = r.out.flush();
}

/// `parser.retrieve<std::string>(name)`.
fn string(g: &mut Globals, r: &mut Run, p: &ArgumentParser, name: &str) -> Result<String, Fatal> {
    Ok(match p.retrieve(g, r.err, name, "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    })
}

/// A defect's sums (`fsPointSet::Point`'s `double` coordinates) and its vertex count.
#[derive(Default)]
struct Sum {
    x: f64,
    y: f64,
    z: f64,
    n: i32,
}

/// `main(argc, argv)` with `args` = `argv[1..]`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    // the program never sets Progname: FreeSurfer's library messages name it "no name"
    let mut av = Vec::with_capacity(args.len() + 1);
    av.push(NAME.to_owned());
    av.extend(args.iter().cloned());

    let mut parser = ArgumentParser::new(g, r.err)?;
    parser.add_argument2(g, r.err, "-s", "--surf", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-d", "--defects", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-o", "--out", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-l", "--label", 1, ArgType::String, false)?;
    parser.add_argument2(g, r.err, "-c", "--control", 0, ArgType::Unknown, false)?;
    parser.add_help(g, r.err, HELP_XML)?;
    parser.parse(g, r.env, r.out, r.err, &av, output_help_xml)?;

    // load surface
    let surfpath = string(g, r, &parser, "surf")?;
    say(r, &format!("Reading in surface {surfpath}"));
    let mut sg = SurfGlobals::default();
    let surf = {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        readwrite::read(g, &mut sg, &mut io, r.dir, &surfpath, true)?
    };
    let Some(surf) = surf else {
        log::fatal(g, r.err, 1, "could not read surface")?;
        unreachable!("fs::fatal(1) ends the program");
    };

    // load defect overlay
    let defectpath = string(g, r, &parser, "defects")?;
    say(r, &format!("Reading in defect segmentation {defectpath}"));
    let overlay = mri_read_volume(g, r.out, r.err, r.env, r.dir, &defectpath)?;
    let Some(mut overlay) = overlay else {
        log::fatal(g, r.err, 1, "could not read defect segmentation")?;
        unreachable!("fs::fatal(1) ends the program");
    };
    if overlay.width != surf.nvertices {
        log::fatal(
            g,
            r.err,
            1,
            &format!(
                "error: defect overlay ({} points) does not match surface ({} vertices)",
                overlay.width, surf.nvertices
            ),
        )?;
    }

    // optionally mask the defect segmentation to a label
    if parser.exists(g, r.err, "label")? {
        let labelpath = string(g, r, &parser, "label")?;
        say(r, &format!("Reading in label {labelpath}"));
        let label = label_read(g, r.env, r.out, r.err, r.dir, None, &labelpath)?;
        let Some(label) = label else {
            log::fatal(g, r.err, 1, "could not read label")?;
            unreachable!("fs::fatal(1) ends the program");
        };
        let tmp = {
            let mut io = Io {
                out: &mut *r.out,
                err: &mut *r.err,
                env: r.env,
            };
            mris_label2mask(g, &mut io, &surf, &label, None, 0, false)?.into_new()
        };
        let Some(tmp) = tmp else {
            g.notices.add(
                &FS_1399,
                format!(
                    "{NAME}: the label {labelpath} has a vertex beyond the surface: FreeSurfer crashes on the missing mask"
                ),
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            log::fatal(
                g,
                r.err,
                1,
                &format!("the label {labelpath} does not fit the surface {surfpath}"),
            )?;
            unreachable!("fs::fatal(1) ends the program");
        };
        for v in 0..surf.nvertices {
            if mri_get_vox_val(g, r.err, &tmp, v, 0, 0, 0, 0)? == 0.0 {
                mri_set_vox_val(g, r.err, &mut overlay, v, 0, 0, 0, 0.0, 0)?;
            }
        }
        let mut tmp = Some(tmp);
        mri_free(g, r.err, &mut tmp);
        let mut label = Some(label);
        label_free(&mut label);
    }

    // get number of defects (max value in overlay)
    let nv = surf.nvertices.max(0);
    let mut values = Vec::with_capacity(nv as usize);
    let mut ndefects = 0i32;
    for v in 0..nv {
        let f = mri_get_vox_val(g, r.err, &overlay, v, 0, 0, 0, 0)?;
        let value = float_to_int(g, f64::from(f), "mris_defects_pointset: a defect number");
        if value > ndefects {
            ndefects = value;
        }
        values.push((f, value));
    }

    // the vertices of each defect, summed in vertex order (FreeSurfer's vector of ndefects lists,
    // kept here only for the defects that have vertices: the same centroids in the same order)
    let reproduce = g.notices.reproduce();
    let vertices = surf.vertices.as_deref().unwrap_or(&[]);
    let mut defects: BTreeMap<i32, Sum> = BTreeMap::new();
    for (v, &(f, value)) in values.iter().enumerate() {
        let placed = double_to_int_x86(f64::from(f - 1.0f32));
        let fixed = if value >= 1 { value - 1 } else { -1 };
        if placed != fixed && placed >= 0 {
            g.notices.add(
                &FS_1398,
                format!(
                    "{NAME}: vertex {v}'s defect number {} is counted as {value} but placed in defect {} by FreeSurfer",
                    larmorx_freesurfer_core::cstd::format_double("%g", f64::from(f))
                        .unwrap_or_default(),
                    i64::from(placed) + 1
                ),
            );
            if reproduce && placed >= ndefects {
                if ndefects == 0 {
                    // the vertex list of an empty vector: a null pointer
                    return Err(Fatal::Exit(SEGFAULT));
                }
                // written past the end of the list, which the centroids never reach
                continue;
            }
        }
        let idx = if reproduce { placed } else { fixed };
        if idx >= 0 {
            let p = &vertices[v];
            let s = defects.entry(idx).or_default();
            s.x += f64::from(p.x);
            s.y += f64::from(p.y);
            s.z += f64::from(p.z);
            s.n += 1;
        }
    }

    // cycle through each defect and find its center position
    let mut centroids = PointSet::default();
    let mut sras2ras: Option<(Matrix, Matrix, Matrix)> = None;
    for s in defects.values() {
        let n = f64::from(s.n);
        // fsPointSet::Point's default (value 1, index and count 0) with the averages
        let mut centroid = Point::new(s.x / n, s.y / n, s.z / n, 1.0);
        if surf.vg.valid != 0 {
            centroid = sras2ras_point(g, r, &surf, &mut sras2ras, centroid)?;
        }
        centroids.add(centroid);
    }

    // write the pointset file
    centroids.vox2ras = if surf.vg.valid != 0 {
        b"scanner_ras".to_vec()
    } else {
        b"tkreg".to_vec()
    };
    let outfile = string(g, r, &parser, "out")?;
    // the ofstream's open (create, truncate): FreeSurfer writes nothing, silently, when it fails
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(larmorx_freesurfer_core::utils::resolve(r.dir, &outfile))
        .is_ok();
    if parser.exists(g, r.err, "control")? {
        centroids.save_as_ctrlpoint(r.dir, &outfile);
    } else {
        centroids.save(r.dir, &outfile);
    }
    if !opened {
        g.notices.add(
            &FS_1400,
            format!(
                "{NAME}: the point set {outfile} was not written: FreeSurfer ends with status 0"
            ),
        );
        if !g.notices.reproduce() {
            log::fatal(g, r.err, 1, &format!("could not write {outfile}"))?;
        }
    }

    // cleanup
    let mut overlay = Some(overlay);
    mri_free(g, r.err, &mut overlay);
    let mut surf = Some(surf);
    alloc::free(g, r.err, &mut surf);

    let peak = get_vm_peak(g);
    say(r, &format!("#VMPC# {NAME} {peak}"));
    say(r, &format!("{NAME} done"));
    Ok(())
}

/// `sras2ras(surf, point)`: the point from tkregister RAS to scanner RAS in `float`; the matrix
/// (`RASFromSurfaceRAS_` of a header with the surface's geometry) and the two vectors made at
/// the first call (FreeSurfer's statics).
fn sras2ras_point(
    g: &mut Globals,
    r: &mut Run,
    surf: &Mris,
    state: &mut Option<(Matrix, Matrix, Matrix)>,
    point: Point,
) -> Result<Point, Fatal> {
    if state.is_none() {
        let vg = &surf.vg;
        let mut tmp =
            mri_alloc_header(g, r.out, r.err, vg.width, vg.height, vg.depth, MRI_UCHAR, 1)?;
        mri_copy_vol_geom_to_mri(&mut tmp, vg);
        let m = ras_from_surface_ras(g, r.out, r.err, &tmp.vg, None)?.into_new();
        let mut tmp = Some(tmp);
        mri_free(g, r.err, &mut tmp);
        let Some(m) = m else {
            // MatrixMultiply of a NULL matrix ends the program (`m1 is null`)
            matrix_multiply(g, r.out, r.err, None, None, None)?;
            unreachable!("MatrixMultiply of a NULL matrix ends the program");
        };
        let mut v1 = matrix_alloc(g, r.out, r.err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
        let mut v2 = matrix_alloc(g, r.out, r.err, 4, 1, MATRIX_REAL)?.expect("a 4 x 1 vector");
        v1.set_relt(4, 1, 1.0);
        v2.set_relt(4, 1, 1.0);
        *state = Some((m, v1, v2));
    }
    let (m, v1, v2) = state.as_mut().expect("made above");
    v1.set_relt(1, 1, point.x as f32);
    v1.set_relt(2, 1, point.y as f32);
    v1.set_relt(3, 1, point.z as f32);
    matrix_multiply(g, r.out, r.err, Some(m), Some(v1), Some(v2))?;
    Ok(Point::new(
        f64::from(v2.relt(1, 1)),
        f64::from(v2.relt(2, 1)),
        f64::from(v2.relt(3, 1)),
        point.value,
    ))
}
