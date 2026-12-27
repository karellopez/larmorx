// SPDX-License-Identifier: Apache-2.0
//! `mris_convert` (`specs/mris_convert.md`): a surface, and what belongs to its vertices, from one format to another, changed on its way.

mod angles;
mod at_once;
mod earlier;
mod finer;
mod geo;
mod options;
mod paint;
mod patch;
mod regions;
mod split;

use std::sync::Arc;

use larmorx_core::defects::{FS_1963, FS_1964, FS_1971, FS_2440, FS_2447, FS_2462};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{errno_of, ftype};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::gifti_parts::{Overlay, SHAPE_INTENT, write_combined};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::{Shape, columns, fours};
use larmorx_fs_surf::surface::{Values, kind};
use larmorx_fs_surf::values::{read_values, write_values_called};
use larmorx_fs_surf::write::mris_write;
use larmorx_fs_surf::{Columns, Mesh, Surface, names};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::mri_label2label::show;
use crate::on_surface;
use earlier::Earlier;
use options::{Centre, Options};

const PROGRAM: &[u8] = b"mris_convert";
const HELP: &[u8] = include_bytes!("help.txt");

/// An error of larmorx's own, where FreeSurfer crashes or writes what has no meaning: status 1.
fn said(p: &mut Process, what: &str) -> i32 {
    p.put_err(&[PROGRAM, b": ", what.as_bytes(), b"\n"].concat());
    1
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut line = PROGRAM.to_vec();
    for a in argv.get(1..).unwrap_or_default() {
        line.push(b' ');
        line.extend_from_slice(a);
    }
    p.put_out(&[&line[..], b" \n"].concat());
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM);
    let (versions, words) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && words.len() == 1 {
        return Ok(0);
    }
    let words = words.get(1..).unwrap_or_default();
    if words.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    let (o, files) = options::parse(p, words)?;
    let wanted = if o.union { 3 } else { 2 };
    if files.len() != wanted {
        p.put_out(if o.union {
            b"--combinesurfs option is specified.\nERROR in-file in2-file out-file are required!!!\n"
        } else {
            b"ERROR in-file out-file are required!!!\n"
        });
        return Ok(1);
    }
    let (input, output) = (&files[0], &files[wanted - 1]);
    if let Some(t) = o.against(input, output) {
        p.put_out(format!("ERROR: {t}\n").as_bytes());
        return Ok(1);
    }
    if let Some(status) = paint::between(p, input, output)? {
        return Ok(status);
    }
    let mut cut = None;
    let mut earlier = Earlier::default();
    let mut unwritten = false;
    let mut s = if o.patch {
        let (s, of) = patch::read(p, input, o.original.as_deref())?;
        if let Some(of) = of {
            earlier = of.measured_at(&s);
            cut = Some(of);
        }
        s
    } else if let (true, Some(folder)) = (o.split, &o.folder) {
        let (s, all) = split::split(p, input, folder)?;
        unwritten = !all;
        earlier.never = true;
        s
    } else {
        p.put_out(&[b"Reading in ", &input[..], b"\n"].concat());
        read(p, input)?
    };
    if o.upsample.is_some_and(|[n, _]| n > 0) && cut.is_some() {
        return no_finer_patch(p);
    }
    change(p, &mut s, &mut earlier, &o, command)?;
    let status = write(p, &mut s, &earlier, &o, cut.as_ref(), &files[1], output)?;
    if unwritten && status == 0 {
        return Ok(ended(p, 1));
    }
    Ok(status)
}

/// FS-2440: a patch is not made finer.
fn no_finer_patch(p: &mut Process) -> Result<i32, Stop> {
    if p.mode().reproduce() {
        p.note(
            &FS_2440,
            "FreeSurfer's end, without the numbers from memory",
        );
        return Ok(252);
    }
    p.note(&FS_2440, "an error");
    Ok(said(p, "--upsample does not go together with a patch (-p)"))
}

fn read(p: &mut Process, name: &[u8]) -> Result<Surface, Stop> {
    let Some(s) = mris_read(p, name, false)? else {
        let t = [PROGRAM, b": could not read surface file ", name].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Err(Stop::Exit(1));
    };
    Ok(s)
}

/// Every position changed; the box measured anew.
fn moved(s: &mut Surface, by: impl Fn([f32; 3]) -> [f32; 3]) {
    s.position = Columns::from_triples(s.position.triples().map(by));
    s.face_normal = None;
}

/// The surface measured where it is now: FreeSurfer moves a vertex whose faces' normals cancel by some thousandths of a millimetre, with its
/// neighbours, until it has one; the box around the vertices is another.
fn settle(p: &mut Process, s: &mut Surface) -> Result<(), Stop> {
    if s.ripped.is_some() || on_surface::moved(s) {
        let shape = on_surface::measured_here(p, s, p.io_threads())?;
        s.position = columns(&shape.at);
    }
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.measure_bounds();
    s.centre = shape.bounds.centre;
    Ok(())
}

/// What is asked of the surface before it is written (§2, step 3).
fn change(
    p: &mut Process,
    s: &mut Surface,
    earlier: &mut Earlier,
    o: &Options,
    command: Vec<u8>,
) -> Result<(), Stop> {
    // (a patch, and a file whose overlays are written one by one, are taken as they are)
    let as_read = o.patch || o.split;
    if o.reversed && !as_read {
        p.put_out(b"Reversing faces\n");
        earlier.moves(s, false);
        earlier.lists = Some(s.mesh.clone());
        moved(s, |[x, y, z]| [-x, y, z]);
        let faces = s.mesh.faces().iter().map(|&[a, b, c]| [c, b, a]);
        s.mesh = Arc::new(Mesh::new(s.mesh.vertices(), faces.collect()));
    }
    if o.center && !as_read {
        earlier.moves(s, true);
        let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
        shape.measure_bounds();
        let c = shape.bounds.centre;
        shape.translate(c.map(|c| -c));
        s.position = columns(&shape.at);
        s.centre = shape.bounds.centre;
    }
    if let Some(how) = o.upsample.filter(|q| q[0] > 0) {
        let before = finer::Before {
            lists: earlier.lists.take(),
            place: earlier.place(),
            finer: false,
        };
        earlier.measures(p)?;
        *s = finer::finer(p, s, before, how)?;
    }
    if o.no_commands {
        let n = s.commands.len();
        p.put_err(format!("Deleting {n} commands from surface header\n").as_bytes());
        s.commands.clear();
    }
    s.commands.push(command);
    if let Some(way) = o.centre {
        let c = s.geometry.c;
        let add = way == Centre::Added;
        p.put_out(if add {
            b"Adding scanner CRAS to surface xyz\n"
        } else {
            b"Subtracting scanner CRAS from surface xyz\n"
        });
        let sign = if add { 1.0 } else { -1.0 };
        earlier.moves(s, true);
        moved(s, |q| std::array::from_fn(|k| q[k] + sign * c[k]));
        // (the centre that is written with the surface is not its own any more: observed)
        s.centre = c.map(|c| if add { 2.0 * c } else { 0.0 - c });
        s.real_ras = i32::from(add);
    }
    if let Some(other) = &o.other {
        p.put_out(b"Converting to coords of --to-surf surface\n");
        if other.mesh.vertices() != s.mesh.vertices() {
            p.put_out(
                b"ERROR: MRIScopyCoordsCoords(): surf and surfcoords have diff no of vetices\n",
            );
            return Err(Stop::Exit(1));
        }
        earlier.moves(s, false);
        s.position = other.position.clone();
        s.geometry = other.geometry.clone();
        s.real_ras = other.real_ras;
    }
    if (o.to_scanner || o.to_tkregister) && to_space(p, s, o.to_scanner)? {
        earlier.measures(p)?;
    }
    if let Some(subject) = &o.talairach {
        let Returned::New(m) = p.devolve_xfm(subject, None, None)? else {
            return Err(Stop::Exit(1));
        };
        p.put_out(b"Applying talairach transform\n");
        show(p, &m);
        // (the box around the surface stays that of before)
        earlier.moves(s, false);
        moved(s, through(&m));
    }
    if o.rescale {
        if s.group_area <= 0.0 {
            p.put_out(b"ERROR: cannot rescale a non-group surface\n");
            return Err(Stop::Exit(1));
        }
        earlier.measures(p)?;
        let shape = on_surface::measured(p, s, p.io_threads())?;
        let by = f64::from(s.group_area) / f64::from(shape.totals.area);
        let by = by.sqrt() as f32;
        let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
        shape.scale_around_centre([by; 3]);
        s.position = columns(&shape.at);
        s.face_normal = None;
        settle(p, s)?;
    }
    if o.scale > 0.0 {
        let k = o.scale;
        p.put_out(&[b"scale = ", &sprintf_f64(b"%f", k)[..], b"\n"].concat());
        moved(s, |q| q.map(|x| (f64::from(x) * k) as f32));
        earlier.measures(p)?;
        settle(p, s)?;
    }
    Ok(())
}

/// The surface's coordinates in scanner space, or in tkregister's; whether they were changed.
fn to_space(p: &mut Process, s: &mut Surface, scanner: bool) -> Result<bool, Stop> {
    let [from, to] = if scanner {
        ["tkr", "scanner"]
    } else {
        ["scanner", "tkr"]
    };
    if (s.real_ras != 0) == scanner {
        p.put_out(
            format!("Surface XYZ coordinates are already in {to} space. No conversion needed.\n")
                .as_bytes(),
        );
        return Ok(false);
    }
    if s.geometry.valid == 0 {
        p.put_out(format!("Invalid volume geometry. Cannot convert surface XYZ coordinates from {from} to {to} space.\n").as_bytes());
        return Ok(false);
    }
    p.put_out(
        format!("Converting surface XYZ coordinates from {from} to {to} space.\n").as_bytes(),
    );
    let g: VolGeom = s.geometry.clone();
    let own = p.vox2ras_scanner(&g, 0, false)?;
    let tkregister = p.vox2ras_tkreg(&g)?;
    let (target, source) = if scanner {
        (own, tkregister)
    } else {
        (tkregister, own)
    };
    let back = p.inverse_of(&source)?;
    let Returned::New(m) = p.matrix_multiply(Some(&target), back.as_ref(), None)? else {
        return Err(Stop::Exit(1));
    };
    let by = through(&m);
    moved(s, by);
    settle(p, s)?;
    s.real_ras = i32::from(scanner);
    Ok(true)
}

/// A point through a matrix, in single precision.
fn through(m: &Matrix) -> impl Fn([f32; 3]) -> [f32; 3] + use<> {
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    move |[x, y, z]| rows.map(|r| 0.0 + r[0] * x + r[1] * y + r[2] * z + r[3])
}

/// FS-1964: the status of a run whose result was not written.
fn ended(p: &mut Process, code: i32) -> i32 {
    if code == 0 {
        return 0;
    }
    if p.mode().reproduce() {
        p.note(&FS_1964, "status 0");
        return 0;
    }
    p.note(&FS_1964, "status 1");
    1
}

/// The first thing asked for is written (§2, step 4).
fn write(
    p: &mut Process,
    s: &mut Surface,
    earlier: &Earlier,
    o: &Options,
    cut: Option<&patch::Patch>,
    second: &[u8],
    output: &[u8],
) -> Result<i32, Stop> {
    if !o.overlays.is_empty() {
        if o.merge {
            return merged(p, s, &o.overlays, output);
        }
        return overlay(p, s, &o.overlays[0], output);
    }
    if let Some(name) = &o.annotation {
        return regions::annotation(p, s, o, name, output);
    }
    if let Some((file, name)) = &o.label {
        return regions::label(p, s, o, (file, name), output);
    }
    if let Some(name) = &o.volume {
        let Some(mut m) = p.read_volume(name, ftype::UNKNOWN, true)? else {
            p.put_out(&[b"ERROR: unable to to read ", &name[..], b"\n"].concat());
            return Ok(1);
        };
        let code = p.write_named(&mut m, output)?;
        return Ok(ended(p, code));
    }
    if let Some(cut) = cut {
        let code = patch::write(p, s, earlier, cut, output)?;
        return Ok(ended(p, code));
    }
    if o.normals {
        return normals(p, s, earlier, output);
    }
    if o.neighbours || o.places {
        let lists = earlier.lists.as_deref().unwrap_or(&s.mesh);
        let lists = o.neighbours.then_some(lists);
        return told(p, s, lists, output);
    }
    if o.union {
        let Some(mut both) = union(p, s, second)? else {
            return Ok(ended(p, 1));
        };
        if names::file_name_type(p, output) == names::format::BINARY {
            // (the file's form: the old quadrangles' in FreeSurfer)
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "the quadrangle file"
            } else {
                "the triangle file"
            };
            p.note(&FS_2462, how);
            if !reproduce {
                both.kind = kind::TRIANGLE;
            }
        }
        if names::file_name_type(p, output) == names::format::STL {
            // (nobody measured the two as one)
            let reproduce = p.mode().reproduce();
            p.note(&FS_2447, if reproduce { "zeros" } else { "the normals" });
            if reproduce {
                both.face_normal = Some(vec![[0.0; 3]; both.mesh.faces().len()]);
            }
        }
        let code = mris_written(p, &both, output)?;
        return Ok(ended(p, code));
    }
    if o.no_geometry {
        p.put_out(b"Removing Vol Geom\n");
        s.geometry.valid = 0;
    }
    let kind = p.mri_identify(output);
    if matches!(kind, ftype::MGH | ftype::NII) {
        p.put_out(&[b"Saving surface xyz ", output, b" as a volume format\n"].concat());
        let at: Vec<[f32; 3]> = s.position.triples().collect();
        let mut m = frames(p, &at)?;
        let code = p.write_named(&mut m, output)?;
        return Ok(ended(p, code));
    }
    let space = if s.real_ras != 0 {
        "SCANNER"
    } else {
        "TKREGISTER"
    };
    let t = [
        b"Saving ",
        output,
        format!(" as a surface in {space} space\n").as_bytes(),
    ]
    .concat();
    p.put_out(&t);
    if let Some(g) = &o.geometry {
        p.put_out(b"Adding Vol Geom\n");
        s.geometry = (**g).clone();
    }
    if o.upsample.is_some_and(|q| q[0] > 0) && names_itself(output) {
        let how = if p.mode().fix() {
            "the input's"
        } else {
            "a temporary file's (another in every run of FreeSurfer)"
        };
        p.note(&FS_1971, how);
    }
    let code = written(p, s, earlier, output)?;
    Ok(ended(p, code))
}

/// [`mris_written`] with the faces' normals that FreeSurfer has, where the format holds them.
fn written(p: &mut Process, s: &Surface, earlier: &Earlier, output: &[u8]) -> Result<i32, Stop> {
    if names::file_name_type(p, output) != names::format::STL {
        return mris_written(p, s, output);
    }
    let mut s = s.clone();
    s.face_normal = Some(match earlier.normals(p, &s) {
        Some(q) => q.face_normals(),
        None => vec![[0.0; 3]; s.mesh.faces().len()],
    });
    mris_written(p, &s, output)
}

/// A surface written in the format its name says: 0, or an error's code. (The writer of STL files says 1 when all is well.)
fn mris_written(p: &mut Process, s: &Surface, output: &[u8]) -> Result<i32, Stop> {
    let kind = names::file_name_type(p, output);
    if kind == names::format::GEO {
        return Ok(geo::write(p, s, output));
    }
    let code = mris_write(p, s, output)?;
    let stl = kind == names::format::STL;
    Ok(if stl { i32::from(code != 1) } else { code })
}

/// Whether a surface's file holds the surface's name.
fn names_itself(output: &[u8]) -> bool {
    let low = output.to_ascii_lowercase();
    [&b".gii"[..], b".asc"].iter().any(|e| low.ends_with(e))
}

/// Three numbers of every vertex as a volume of three frames.
fn frames(p: &mut Process, v: &[[f32; 3]]) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc_sequence(v.len() as i32, 1, 1, types::FLOAT, 3)?;
    let numbers = (0..3).flat_map(|k| v.iter().map(move |q| q[k]));
    m.voxels = Some(numbers.flat_map(f32::to_le_bytes).collect());
    Ok(m)
}

/// The vertices' normals: a text of a surface with them in the places' place, or a volume.
fn normals(p: &mut Process, s: &Surface, earlier: &Earlier, output: &[u8]) -> Result<i32, Stop> {
    p.put_out(&[b"Outputting normals ", output, b"\n"].concat());
    let n = match earlier.normals(p, s) {
        Some(q) => on_surface::normals(p, &q, p.io_threads())?,
        None => vec![[0.0; 3]; s.mesh.vertices()],
    };
    if !output.to_ascii_lowercase().ends_with(b".asc") {
        let mut m = frames(p, &n)?;
        let code = p.write_named(&mut m, output)?;
        return Ok(ended(p, code));
    }
    let mut t = [
        b"#!ascii version of ",
        &s.name[..],
        b" (vertices are surface normals)\n",
    ]
    .concat();
    let faces = s.mesh.faces();
    t.extend(format!("{} {}\n", n.len(), faces.len()).as_bytes());
    for q in &n {
        for x in q {
            t.extend(sprintf_f64(b"%f  ", (*x).into()));
        }
        t.extend(b"0\n");
    }
    for [a, b, c] in faces {
        t.extend(format!("{a} {b} {c} 0\n").as_bytes());
    }
    let Err(e) = std::fs::write(path_of(output), &t) else {
        return Ok(0);
    };
    p.errno = errno_of(&e);
    let what = b"MRISwriteNormalsAscii: could not open file ";
    p.error_printf(codes::NO_FILE, &[&what[..], output].concat());
    Ok(ended(p, codes::NO_FILE))
}

/// The vertices' places, or each one's neighbours, as text.
fn told(p: &mut Process, s: &Surface, lists: Option<&Mesh>, output: &[u8]) -> Result<i32, Stop> {
    let mut t = Vec::new();
    if let Some(lists) = lists {
        for v in 0..s.mesh.vertices() {
            let near = lists.neighbours().of(v);
            t.extend(format!("{v:6} {:2}   ", near.len()).as_bytes());
            for u in near {
                t.extend(format!("{u:6} ").as_bytes());
            }
            t.push(b'\n');
        }
    } else {
        p.put_out(&[b"Printing only XYZ to ascii file ", output, b"\n"].concat());
        for q in s.position.triples() {
            let [x, y, z] = q.map(|c| sprintf_f64(b"%9.4f", c.into()));
            t.extend([&x[..], b" ", &y, b" ", &z, b"\n"].concat());
        }
    }
    if std::fs::write(path_of(output), &t).is_ok() {
        return Ok(0);
    }
    if p.mode().reproduce() && lists.is_none() {
        p.note(&FS_1964, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    Ok(ended(p, 1))
}

/// Two surfaces as one (`specs/freesurfer-surfio.md` §105.8); none after the message about two that do not go together.
fn union(p: &mut Process, a: &Surface, second: &[u8]) -> Result<Option<Surface>, Stop> {
    let b = read(p, second)?;
    let (g, h) = (&a.geometry, &b.geometry);
    let same = (g.valid, g.width, g.height, g.depth) == (h.valid, h.width, h.height, h.depth)
        && (g.xsize, g.ysize, g.zsize, g.x, g.y, g.z, g.c)
            == (h.xsize, h.ysize, h.zsize, h.x, h.y, h.z, h.c);
    if !same {
        p.put_out(b"ERROR: MRISunion() - VolGeom of both surface are not the same!!!\n");
        return Ok(None);
    }
    if a.real_ras != b.real_ras {
        p.put_out(b"ERROR:  MRISunion() - input surfaces are not in the same space!!!\n");
        return Ok(None);
    }
    let n = a.mesh.vertices();
    let more = b.mesh.faces().iter().map(|f| f.map(|v| v + n as u32));
    let faces = a.mesh.faces().iter().copied().chain(more).collect();
    let mesh = Mesh::new(n + b.mesh.vertices(), faces);
    let at: Vec<[f32; 3]> = a.position.triples().chain(b.position.triples()).collect();
    let mut s = Surface::new(Arc::new(mesh), Columns::from_triples(at.into_iter()));
    // (a new surface is one of quadrangles until somebody says otherwise: its file is of that form)
    s.kind = kind::QUADRANGLE;
    s.real_ras = a.real_ras;
    s.geometry = a.geometry.clone();
    Ok(Some(s))
}

/// The values of an overlay; the exit status of a run that ends there.
fn values_of(p: &mut Process, s: &Surface, name: &[u8]) -> Result<Result<Vec<f32>, i32>, Stop> {
    // (numbers that lay beside the surface in its file stay where an overlay cannot be read)
    let mut v = s.values.as_deref().cloned();
    let mut v = v.take().unwrap_or_else(|| Values::none(s.mesh.vertices()));
    let read = read_values(p, s, name, &mut v)?;
    if read != 0 {
        if p.mode().fix() {
            p.note(&FS_1963, "an error");
            let t = [PROGRAM, b": could not read the overlay ", name].concat();
            p.put_err(&[&t[..], b"\n"].concat());
            return Ok(Err(1));
        }
        p.note(&FS_1963, "zeros");
    }
    Ok(Ok(v.curvature))
}

/// Numbers of the vertices in the output's format.
fn overlay(p: &mut Process, s: &Surface, name: &[u8], output: &[u8]) -> Result<i32, Stop> {
    let v = match values_of(p, s, name)? {
        Ok(v) => v,
        Err(status) => return Ok(status),
    };
    let code = write_values_called(p, s, &v, output, Some(name))?;
    Ok(ended(p, code))
}

/// What an overlay's name says its numbers are.
fn what_of(name: &[u8]) -> &'static [u8] {
    const KNOWN: [(&[u8], &[u8]); 6] = [
        (b".thickness", b"Thickness"),
        (b".curv", b"CurvatureRadial"),
        (b".sulc", b"SulcalDepth"),
        (b".area", b"Area"),
        (b".volume", b"Volume"),
        (b".jacobian", b"Jacobian"),
    ];
    let has = |w: &[u8]| name.windows(w.len()).any(|t| t == w);
    KNOWN.iter().rfind(|q| has(q.0)).map_or(b"", |q| q.1)
}

/// The surface and several overlays in one GIFTI file.
fn merged(p: &mut Process, s: &Surface, files: &[Vec<u8>], output: &[u8]) -> Result<i32, Stop> {
    let mut overlays = Vec::with_capacity(files.len());
    for name in files {
        let v = match values_of(p, s, name)? {
            Ok(v) => v,
            Err(status) => return Ok(status),
        };
        overlays.push(Overlay {
            name: Some(name.clone()),
            what: what_of(name).to_vec(),
            intent: SHAPE_INTENT,
            frames: vec![v],
        });
    }
    let code = write_combined(p, s, &overlays, output)?;
    Ok(ended(p, code))
}
