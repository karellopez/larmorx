// SPDX-License-Identifier: Apache-2.0
//! A surface read by its name (`specs/freesurfer-surfio.md` §85, §86).

use larmorx_core::defects::FS_359;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::process::{DIAG_VERBOSE, Process, Stop, codes};

use crate::names::{self, c_str, format, text};
use crate::shape::{Shape, columns, fours, set};
use crate::surface::{Hemisphere, Surface};
use crate::triangle::verbose;
use crate::{quadrangle, settle, space, talairach, triangle};

/// The first 3 bytes of a triangle file.
pub(crate) const TRIANGLES: i32 = 0xff_fffe;

/// A surface's vertices, faces and edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub vertices: usize,
    pub faces: usize,
    pub edges: usize,
}

impl Counts {
    /// The Euler number.
    pub fn euler(&self) -> i64 {
        self.vertices as i64 - self.edges as i64 + self.faces as i64
    }
}

/// How much of FreeSurfer's reading a caller needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    /// The file's own contents.
    Contents,
    /// All that shows in the surface: the Talairach transform beside it, the vertices moved (§40), a group's areas.
    Whole,
    /// The measures a read leaves too.
    Measured,
}

/// `MRISread(name, tkregister)`: the surface of a file, or nothing after a message. With `tkregister` (`MRISfastRead`'s
/// way, and `MRISread`'s default) a surface in scanner coordinates is moved to tkregister's.
pub fn mris_read(p: &mut Process, name: &[u8], tkregister: bool) -> Result<Option<Surface>, Stop> {
    read(p, name, tkregister, Depth::Whole, &mut None)
}

/// `MRISread(name, tkregister)` with all it computes: the surface and, on `threads` threads, its measures (§171): the
/// neighbours to three hops, one in use, the distances to them, the normals, the areas, the box.
pub fn read_shape(
    p: &mut Process,
    name: &[u8],
    tkregister: bool,
    threads: usize,
) -> Result<Option<(Surface, Shape)>, Stop> {
    let mut shape = Some(Err(threads));
    let surface = read(p, name, tkregister, Depth::Measured, &mut shape)?;
    Ok(surface.zip(shape.and_then(Result::ok)))
}

/// The shape a read makes, once it is there; before, the threads it may use.
type Making = Option<Result<Shape, usize>>;

/// A surface file's own contents, with [`mris_read`]'s messages about them: for a program that needs the vertices, faces and
/// tags as the file holds them. It neither looks for a Talairach transform nor moves the vertices that have no normal.
pub fn read_contents(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    read(p, name, false, Depth::Contents, &mut None)
}

/// The vertices, faces and edges of a surface file (`MRIScomputeEulerNumber` of the surface [`mris_read`] gives, §144.1),
/// or nothing after a message.
pub fn counts(p: &mut Process, name: &[u8]) -> Result<Option<Counts>, Stop> {
    Ok(
        read(p, name, true, Depth::Contents, &mut None)?.map(|s| Counts {
            vertices: s.mesh.vertices(),
            faces: s.mesh.faces().len(),
            edges: s.mesh.edges(),
        }),
    )
}

fn read(
    p: &mut Process,
    name: &[u8],
    tkregister: bool,
    depth: Depth,
    shape: &mut Making,
) -> Result<Option<Surface>, Stop> {
    let name = c_str(name);
    let mut kind = names::file_name_type(p, name);
    if kind == format::VOLUME {
        let ending = name
            .iter()
            .rposition(|&b| b == b'.')
            .map_or(&b""[..], |i| &name[i + 1..]);
        let msg = text(&[
            b"MRISread(): input ",
            name,
            b" does not appear to be a surface (ext=",
            ending,
            b", MRIS_VOLUME_FILE)\n",
        ]);
        p.error_exit(codes::BAD_FILE, &msg)?;
        return Ok(None);
    }
    names::fits(p, name.len())?;
    let mut file = name.to_vec();
    if !names::own_format(kind) {
        let (f, gifti) = names::name_to_read(p, name)?;
        file = f;
        if gifti {
            kind = format::GIFTI;
        }
    }
    let Some(mut s) = by_format(p, &file, kind, depth, shape)? else {
        return Ok(None);
    };
    s.file_real_ras = s.real_ras;
    if s.real_ras != 0 && tkregister {
        if s.geometry.valid == 0 {
            p.put_out(&text(&[
                b"ERROR: Surface ",
                name,
                b" doesn't have valid volume geometry!\n",
            ]));
            return Ok(None);
        }
        space::scanner_to_tkregister(p, &mut s)?;
        if let Some(Ok(shape)) = shape {
            shape.place(fours(&s.position));
        }
    }
    if let Some(Ok(shape)) = shape {
        shape.set_hops(p, 3)?;
        shape.reset_hops(p, 1)?;
    }
    Ok(Some(s))
}

/// A format larmorx does not read or write yet.
pub(crate) fn not_yet(p: &mut Process, does: &str, kind: i32) -> Stop {
    let what = match kind {
        format::ASCII => "ASCII",
        format::GEO => "movie.byu",
        format::ICO => "icosahedron",
        format::VTK => "VTK",
        format::STL => "STL",
        _ => "GIFTI",
    };
    p.put_err(format!("error: larmorx does not {does} {what} surfaces yet\n").as_bytes());
    Stop::Exit(1)
}

/// `MRISreadOverAlloc(name, 1)` (§86).
fn by_format(
    p: &mut Process,
    name: &[u8],
    kind: i32,
    depth: Depth,
    shape: &mut Making,
) -> Result<Option<Surface>, Stop> {
    // (FreeSurfer checks its licence key here; a valid one leaves `errno` at 0: observed, `mris_inflate` of a surface with a NaN)
    if !p.env.is_set("SURFER_SIDEDOOR") {
        p.errno = 0;
    }
    match kind {
        format::SURFACE_VOLUME => {
            let msg = text(&[
                b"ERROR: MRISread: cannot read surface data from file ",
                name,
                b"!\n",
            ]);
            p.error_exit(codes::BAD_FILE, &msg)?;
            return Ok(None);
        }
        format::GIFTI => {
            if !names::opens(p, name) {
                p.put_err(&text(&[
                    b"** failed to open GIFTI XML file '",
                    name,
                    b"'\nmrisReadGIFTIdanum: ERROR reading gifti ",
                    name,
                    b"\n",
                ]));
                return Ok(None);
            }
            return Err(not_yet(p, "read", kind));
        }
        k if names::own_format(k) => {
            return match CFile::open(name, b"r") {
                Ok(_) => Err(not_yet(p, "read", kind)),
                Err(e) => {
                    p.errno = e;
                    let msg = text(&[b"MRISread(", name, b"): could not open file"]);
                    p.error_printf(codes::NO_FILE, &msg);
                    Ok(None)
                }
            };
        }
        _ => {}
    }
    let mut fp = match CFile::open_whole(name) {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let msg = text(&[b"MRISread(", name, b"): could not open file"]);
            p.error_printf(codes::NO_FILE, &msg);
            return Ok(None);
        }
    };
    let mut magic = [0u8; 3];
    let (got, e) = fp.read_bytes(&mut magic);
    if let Some(e) = e {
        p.errno = e;
    }
    if got < 3 {
        p.put_out(&text(&[
            b"ERROR: reading ",
            name,
            b"\nRead 0 bytes, expected 1\n",
        ]));
        return Ok(None);
    }
    let magic = i32::from_be_bytes([0, magic[0], magic[1], magic[2]]);
    let old = !matches!(
        magic,
        TRIANGLES | quadrangle::HUNDREDTHS | quadrangle::FLOATS
    );
    let mut s = if magic == TRIANGLES {
        let Some(s) = triangle::read(p, fp, name)? else {
            p.error_printf(p.gerror, b"mrisReadTriangleFile failed.\n");
            return Ok(None);
        };
        s
    } else {
        if verbose(p) && magic != quadrangle::FLOATS {
            p.put_out(if old {
                b"surfer: old surface file format\n"
            } else {
                b"new surface file format\n"
            });
        }
        let Some(s) = quadrangle::read(p, fp, magic, name)? else {
            return Ok(None);
        };
        s
    };
    s.hemisphere = Hemisphere::of_name(name);
    if old {
        p.note(
            &FS_359,
            "the vertices' faces taken from the surface's faces (FreeSurfer keeps the old format's lists, longer than their contents)",
        );
    }
    if depth == Depth::Contents {
        return Ok(Some(s));
    }
    if verbose(p) {
        p.put_out(b"finding surface neighbors...");
    }
    if let Some(Err(threads)) = shape {
        let mut made = Shape::new(s.mesh.clone(), fours(&s.position), *threads);
        made.measure_bounds();
        made.measure_distances(p)?;
        made.measure_normals_alone(p);
        *shape = Some(Ok(made));
    }
    talairach::read(p, &mut s)?;
    if let Some(Ok(shape)) = shape {
        shape.radius = shape.mean_radius();
        shape.measure(p)?;
        shape.save(p, set::TEMPORARY)?;
        s.position = columns(&shape.at);
        return group_areas(p, s, name);
    }
    // FreeSurfer computes the vertices' normals twice in a read, and each time moves the vertices that have none
    let mesh = s.mesh.clone();
    if settle::settle(&mesh, &mut s.position) > 0 {
        settle::settle(&mesh, &mut s.position);
    }
    group_areas(p, s, name)
}

/// A group average's area per vertex, from the file beside the surface (§86, step 8; §124.12).
fn group_areas(p: &mut Process, mut s: Surface, name: &[u8]) -> Result<Option<Surface>, Stop> {
    let file = text(&[name, b".avg.area.mgh"]);
    let show = p.gdiag_no >= 0 && p.gdiag & DIAG_VERBOSE != 0;
    if show {
        p.put_out(&text(&[b"Trying to read average area ", &file, b"\n"]));
    }
    if names::opens(p, &file) {
        if show {
            p.put_out(&text(&[b"Reading in average area ", &file, b"\n"]));
        }
        let Some(area) = p.mri_read_type(&file, ftype::UNKNOWN)? else {
            p.put_out(&text(&[b"ERROR: reading in average area ", &file, b"\n"]));
            return Ok(None);
        };
        let g = &area.geom;
        let n = g.width.wrapping_mul(g.height).wrapping_mul(g.depth);
        s.group_vertex_area = if n == s.mesh.vertices() as i32 {
            let mut v = Vec::with_capacity(n as usize);
            for z in 0..g.depth {
                for y in 0..g.height {
                    for x in 0..g.width {
                        v.push(p.mri_get_vox_val(&area, x, y, z, 0, 0)?);
                    }
                }
            }
            Some(v)
        } else {
            p.put_out(b"ERROR: MRIScopyMRI: Surf/Src dimension mismatch.\n");
            Some(vec![0.0; s.mesh.vertices()])
        };
    }
    if show {
        let loaded = i32::from(s.group_vertex_area.is_some());
        p.put_out(format!("Average area loaded {loaded}\n").as_bytes());
    }
    Ok(Some(s))
}
