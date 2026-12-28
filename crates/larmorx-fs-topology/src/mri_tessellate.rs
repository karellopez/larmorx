// SPDX-License-Identifier: Apache-2.0
//! `mri_tessellate` (`specs/mri_tessellate.md`): the first surface of a cortex, cut out of a volume along the faces of its voxels.

use std::sync::Arc;

use larmorx_core::defects::{FS_174, FS_1337, FS_1338, FS_1339, FS_1340, FS_1395, FS_2401};
use larmorx_fs_core::clib::{atoi, scan_d, strtol};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::io::tags::tag;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop, files};
use larmorx_fs_surf::shape::{Shape, columns};
use larmorx_fs_surf::{Mesh, Surface, write};
use larmorx_fs_volumes::input::Reader;

use crate::squares::{Full, Limits, Squares, Voxels, squares};
use crate::was_written;

const PROGRAM: &str = "mri_tessellate";
const HELP: &[u8] = include_bytes!("mri_tessellate.help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

#[derive(Debug)]
struct Options {
    /// The library's surface of triangles, not the program's own of squares.
    library: bool,
    hippocampus: bool,
    /// Between every two different values.
    all: bool,
    scanner: bool,
    limits: Limits,
}

fn help(p: &mut Process, status: i32) -> Stop {
    p.put_out(HELP);
    Stop::Exit(status)
}

fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options {
        library: p.env.get("FS_GII") == Some(b".gii"),
        hippocampus: false,
        all: false,
        scanner: false,
        limits: Limits {
            vertices: 10_000_000,
            squares: 20_000_000,
        },
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let is = |what: &[u8]| stricmp(name, what) == 0;
        if is(b"-help") || is(b"-usage") {
            return Err(help(p, 0));
        }
        if is(b"-version") {
            p.put_err(b"Version: ##version##\n");
            return Err(Stop::Exit(0));
        }
        let limit = is(b"maxv") || is(b"max_vertices");
        if limit || is(b"seed") {
            let Some((value, more)) = after.split_first() else {
                p.note(&FS_1337, "an option without its value");
                if p.mode().reproduce() {
                    return Err(CRASHED);
                }
                let t = [PROGRAM.as_bytes(), b": option ", arg, b" needs a value\n"];
                p.put_err(&t.concat());
                return Err(help(p, 1));
            };
            rest = more;
            if limit {
                let n = strtol(value);
                o.limits = Limits {
                    vertices: n,
                    squares: n.wrapping_mul(2),
                };
                let t = format!(
                    "setting max vertices = {n}, and max faces = {}\n",
                    o.limits.squares
                );
                p.put_err(t.as_bytes());
            } else {
                let n = atoi(value);
                p.put_err(format!("setting seed for random number generator to {n}\n").as_bytes());
            }
            continue;
        }
        if is(b"new") || is(b"no-new") {
            o.library = is(b"new");
            continue;
        }
        match name.first().map(u8::to_ascii_uppercase) {
            Some(b'H') => {
                (o.hippocampus, o.all, o.scanner) = (true, true, true);
                p.put_out(
                    b"tessellating the surface of all hippocampal voxels with different labels\n",
                );
            }
            Some(b'A') => {
                o.all = true;
                p.put_out(b"tessellating the surface of all voxels with different labels\n");
            }
            Some(b'N') => {
                o.scanner = true;
                p.put_out(b"surface saved uses coordinates in the real RAS where c_(r,a,s) != 0\n");
            }
            Some(b'?' | b'U') => return Err(help(p, 1)),
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

/// The label an output's name stands for: 127 for `rh.`, 255 for `lh.`.
fn label_of_name(p: &mut Process, out: &[u8]) -> Result<i32, Stop> {
    let last = files::last_separator(out).map_or(out, |k| &out[k + 1..]);
    let at = last.windows(2).position(|w| w == b"h.");
    let label = match at.map(|k| k.checked_sub(1).map(|k| last[k])) {
        Some(Some(b'r')) => 127,
        Some(Some(b'l')) => 255,
        found => {
            if found == Some(None) {
                p.note(
                    &FS_1338,
                    "an output's name that begins with h.: no hemisphere",
                );
            }
            let t = b"mri_tessellate: if no fillval is specified, then output hemi must be";
            p.error_exit(codes::UNSUPPORTED, t)?;
            return Err(Stop::Exit(253));
        }
    };
    p.put_out(format!("input fill value assumed to be {label} based on output name\n").as_bytes());
    Ok(label)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let (input, label, out) = match names {
        [] | [_] => return Err(help(p, 1)),
        [input, out] => (input, label_of_name(p, out)?, out),
        [input, label, out, ..] => {
            let (_, number) = scan_d(label);
            if number.is_none() {
                p.note(&FS_1339, "a label that is not a number");
                if p.mode().fix() {
                    let t = [
                        &b"mri_tessellate: the label '"[..],
                        label,
                        b"' is not a number\n",
                    ];
                    p.put_err(&t.concat());
                    return Ok(1);
                }
            }
            (input, number.unwrap_or(0), out)
        }
    };
    if out.len() >= 1024 {
        p.note(&FS_1395, "an output's name of 1,024 bytes or more");
        if p.mode().reproduce() {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Ok(134);
        }
    }
    if o.library {
        p.put_out(b"Using MRIStessellate()\n");
        if p.env.get("FS_GII") == Some(b".gii") {
            p.put_out(b"FS_GII set to .gii\n");
        }
    }
    let Some(m) = Reader::default().read_named(p, input)? else {
        let t = [&b"could not open "[..], input, b"\n"].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(255);
    };
    let mut m = if m.kind == types::UCHAR {
        m
    } else {
        p.put_out(b"changing type of input volume to 8 bits/voxel...\n");
        p.mri_change_type(&m, types::UCHAR, 0.0, 0.999, 1)?
            .ok_or(CRASHED)?
    };
    let size = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    let n = size.iter().product::<usize>();
    let mut bytes = m.voxels.take().unwrap_or_default();
    bytes.truncate(n);
    if o.hippocampus {
        // (the hippocampus' other parts have numbers no byte holds)
        for v in bytes.iter_mut().filter(|v| !matches!(**v, 17 | 53)) {
            *v = 0;
        }
    }
    p.put_out(b"8.2.0\n  8.2.0\n");
    p.flush();
    let v = Voxels { size, of: &bytes };
    // (a label no byte holds: no voxel has it)
    let label = if o.all {
        None
    } else {
        Some(u8::try_from(label))
    };
    if o.library {
        return by_library(p, &m, v, label, out);
    }
    if !has_room(p, o.limits, size)? {
        p.put_out(b"Cannot calloc()\n");
        p.note(&FS_174, "tables larger than there is room for");
        return Ok(i32::from(p.mode().fix()));
    }
    let s = match own(p, v, label, o.limits, true) {
        Ok(s) => s,
        Err(full) => {
            let (what, n) = match full {
                Full::Vertices => ("vertices", o.limits.vertices),
                Full::Squares => ("faces", o.limits.squares),
            };
            let t = format!("{PROGRAM}: max {what} {} exceeded", n as i32);
            p.error_exit(codes::NO_MEMORY, t.as_bytes())?;
            return Ok(254);
        }
    };
    save(p, &o, &m, &s, out, &command)
}

/// Whether FreeSurfer's tables could be made: their sizes as its 32-bit numbers have them, and no count below 0.
fn has_room(p: &mut Process, limits: Limits, [w, h, _]: [usize; 3]) -> Result<bool, Stop> {
    // (more than a size can hold: a count below 0 is one of the largest)
    let fits = |n: i64, bytes: i64| n >= 0 && n.checked_mul(bytes).is_some_and(|b| b < 1 << 47);
    if !fits(limits.squares, 36) || !fits(limits.vertices, 52) {
        return Ok(false);
    }
    let slice = (w * h) as i64;
    let tables = [600, 800].map(|k| (k * slice) as i32);
    if tables
        .iter()
        .zip([600, 800])
        .any(|(&t, k)| i64::from(t) != k * slice)
    {
        p.note(&FS_1340, "slices of more than 3,579,139 voxels");
        if p.mode().reproduce() {
            if tables.iter().any(|&t| t < 0) {
                return Ok(false);
            }
            return Err(CRASHED);
        }
    }
    Ok(true)
}

/// The surface of squares, told slice by slice when the program does so.
fn own(
    p: &mut Process,
    v: Voxels,
    label: Option<Result<u8, std::num::TryFromIntError>>,
    limits: Limits,
    tells: bool,
) -> Result<Squares, Full> {
    let label = match label {
        Some(Err(_)) => return Ok(Squares::default()),
        Some(Ok(l)) => Some(l),
        None => None,
    };
    squares(v, label, limits, |z, s| {
        if tells && z % 10 == 0 && !(s.vertices.is_empty() && s.squares.is_empty()) {
            let (v, f) = (s.vertices.len(), s.squares.len());
            p.put_out(format!("slice {z}: {v} vertices, {f} faces\n").as_bytes());
        }
    })
}

/// The vertices' positions: each corner of a voxel half a voxel from its middle, by a matrix in single precision.
fn positions(m: &Matrix, s: &Squares) -> Vec<[f32; 3]> {
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    let place = |v: &[u32; 3]| {
        let [x, y, z] = v.map(|n| (f64::from(n) - 0.5) as f32);
        rows.map(|r| (((0.0 + r[0] * x) + r[1] * y) + r[2] * z) + r[3])
    };
    s.vertices.iter().map(place).collect()
}

/// §3's first line and §5's of `specs/mri_binarize.md`: the library's surface, written as every surface is.
fn by_library(
    p: &mut Process,
    m: &Mri,
    v: Voxels,
    label: Option<Result<u8, std::num::TryFromIntError>>,
    out: &[u8],
) -> Result<i32, Stop> {
    // (the closing bracket: FreeSurfer's)
    p.put_out(b"Using MRIStessellate())\n");
    let limits = Limits {
        vertices: 10_000_000,
        squares: 20_000_000,
    };
    let s = match own(p, v, label, limits, false) {
        Ok(s) => s,
        Err(full) => {
            let what = match full {
                Full::Vertices => "vertices 10000000",
                Full::Squares => "faces 20000000",
            };
            let t = [&p.progname[..], b": max ", what.as_bytes(), b" exceeded"].concat();
            p.error_exit(codes::NO_MEMORY, &t)?;
            return Ok(254);
        }
    };
    let k = p.surface_ras_from_voxel(&mut m.geom.clone())?;
    let at: Vec<_> = positions(&k, &s)
        .into_iter()
        .map(|[x, y, z]| [x, y, z, 0.0])
        .collect();
    let mesh = Arc::new(Mesh::new(at.len(), s.triangles()));
    // (a vertex without a direction, where voxels touch at an edge or a corner alone, is moved by the measures)
    let mut shape = Shape::new(mesh.clone(), at, p.io_threads());
    shape.measure(p)?;
    let surface = Surface {
        geometry: VolGeom {
            valid: 1,
            ..m.geom.clone()
        },
        centre: shape.bounds.centre,
        ..Surface::new(mesh, columns(&shape.at))
    };
    let code = write::mris_write(p, &surface, out)?;
    let written = was_written(p, out, code);
    if written && code != 0 {
        p.note(&FS_2401, "an STL file that was written");
        if p.mode().reproduce() {
            return Ok(1);
        }
    }
    if !written {
        return Ok(1);
    }
    p.put_out(b"mri_tessellate done\n");
    Ok(0)
}

/// A whole number of three bytes, the largest first.
fn three(b: &mut Vec<u8>, n: u32) {
    b.extend(&n.to_be_bytes()[1..]);
}

/// §4: the surface written.
fn save(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    s: &Squares,
    out: &[u8],
    command: &[u8],
) -> Result<i32, Stop> {
    let which = if o.scanner {
        "real RAS"
    } else {
        "the conformed surface RAS"
    };
    p.put_out(format!("using {which} to save vertex points...\n").as_bytes());
    let mut f = match CFile::open(out, b"w") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            let t = [&b"mri_tessellate: could not write a file "[..], out].concat();
            p.error_exit(codes::BAD_PARM, &t)?;
            return Ok(252);
        }
    };
    p.put_out(&[b"writing ", out, b"\n"].concat());
    let k = if o.scanner {
        p.vox2ras_scanner(&m.geom, 0, false)?
    } else {
        p.vox2ras_tkreg(&m.geom)?
    };
    p.put_out(b"using vox2ras matrix:\n");
    p.matrix_print(Some(false), Some(&k), 5);
    let mut b = Vec::with_capacity(16 + 12 * (s.vertices.len() + s.squares.len()));
    three(&mut b, (-3i32) as u32);
    three(&mut b, s.vertices.len() as u32);
    three(&mut b, s.squares.len() as u32);
    for q in positions(&k, s) {
        q.iter().for_each(|c| b.extend(c.to_be_bytes()));
    }
    for q in &s.squares {
        q.iter().for_each(|&v| three(&mut b, v));
    }
    b.extend(tag::USEREALRAS.to_be_bytes());
    b.extend(4i64.to_be_bytes());
    // (as the number lies in memory, not turned round as every other is: observed)
    b.extend(i32::from(o.scanner).to_le_bytes());
    if !o.scanner {
        b.extend(tag::OLD_SURF_GEOM.to_be_bytes());
        let mut g = m.geom.clone();
        g.valid = 1;
        b.extend(p.write_vol_geom(&g));
    }
    b.extend(tag::CMDLINE.to_be_bytes());
    b.extend((command.len() as i64 + 1).to_be_bytes());
    b.extend(command);
    b.push(0);
    f.write_bytes(&b);
    let _ = f.close();
    Ok(0)
}
