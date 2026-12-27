// SPDX-License-Identifier: Apache-2.0
//! `mris_remesh`: a surface's triangles made even, to an edge length, to a count of vertices or to a mean face's area
//! (`specs/mris_remesh.md`).

use larmorx_core::defects::{FS_1521, FS_1522, FS_2341};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::surface::Surface;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Mesh, columns::Columns, read, write};
use larmorx_fs_volumes::argparse::{Flag, Given, Kind, Parsed, Takes, parse};

mod lists;
mod queue;
mod remesher;

use crate::mris_place_surface::quality;
use remesher::{Remesher, g};

const HELP: &[u8] = include_bytes!("help.txt");
const FLAGS: [Flag; 7] = [
    Flag::new(Some(b"-i"), b"--input", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-o"), b"--output", Takes::One(Kind::Text)).required(),
    Flag::new(None, b"--remesh", Takes::No),
    Flag::new(None, b"--nvert", Takes::One(Kind::Int)),
    Flag::new(None, b"--edge-len", Takes::One(Kind::Float)),
    Flag::new(None, b"--desired-face-area", Takes::One(Kind::Float)),
    Flag::new(None, b"--iters", Takes::One(Kind::Int)),
];
/// The options' places above.
const INPUT: usize = 0;
const OUTPUT: usize = 1;
const EVEN: usize = 2;
const COUNT: usize = 3;
const LENGTH: usize = 4;
const AREA: usize = 5;
const ROUNDS: usize = 6;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    // (the program never tells the library its name)
    p.progname = b"no name".to_vec();
    let Parsed::Run(given) = parse(p, argv, &FLAGS, HELP)? else {
        return Ok(0);
    };
    let threads = p.team_of(p.io_threads());
    team(threads, || run(p, &given, threads))
}

fn say(p: &mut Process, line: &str) {
    p.put_out(line.as_bytes());
    p.flush();
}

fn error(p: &mut Process, message: &[u8]) -> Result<i32, Stop> {
    p.fatal(1, message)?;
    Ok(1)
}

fn run(p: &mut Process, given: &Given, threads: usize) -> Result<i32, Stop> {
    let name = given.text(INPUT).unwrap_or_default();
    let Some(input) = read::mris_read(p, name, true)? else {
        return error(p, &[b"could not read input surface ", name].concat());
    };
    let rounds = given.ints(ROUNDS).first().copied().unwrap_or(5);
    say(p, &format!("iters = {rounds}\n"));
    let rounds = rounds as u32;
    let mut s = Shape::with_neighbours(&input, 1, threads);
    s.measure_but_distances(p)?;
    let points = s.at.iter().map(|q| [q[0], q[1], q[2]].map(f64::from));
    let faces = s.mesh.faces().to_vec();
    let (vertices, total) = (s.vertices(), s.totals.area);
    let mut r = Remesher::new(p, points.collect(), faces, threads)?;
    if [EVEN, COUNT, LENGTH, AREA]
        .iter()
        .filter(|&&k| given.has(k))
        .count()
        > 1
    {
        return error(p, b"must only specify one remeshing target");
    }
    if let Some(&n) = given.ints(COUNT).first() {
        say(p, &format!("target vertices = {n}\n"));
        r.reach_count(p, n, rounds)?;
    } else if given.has(EVEN) {
        say(p, "standard remeshing without target\n");
        r.reach_length(p, None, rounds)?;
    } else if let Some(&l) = given.floats(LENGTH).first() {
        say(p, &format!("target edge length = {}\n", g(l.into())));
        r.reach_length(p, Some(l.into()), rounds)?;
    } else if let Some(&area) = given.floats(AREA).first() {
        let n = by_area(p, area, total, s.mesh.faces().len(), vertices)?;
        r.reach_count(p, n, rounds)?;
    } else {
        return error(
            p,
            b"must specify target edge length, number of vertices, or face area",
        );
    }
    drop(s);
    if p.mode().reproduce() && r.lost() {
        p.note(&FS_2341, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    let surface = made(&input, &r);
    drop(r);
    finish(p, surface, vertices, given.text(OUTPUT), threads)
}

/// The count of vertices that gives faces of `area` mm² on average.
fn by_area(
    p: &mut Process,
    area: f32,
    total: f32,
    faces: usize,
    vertices: usize,
) -> Result<i32, Stop> {
    let mean = f64::from(total / faces as f32);
    let level = mean / f64::from(area);
    let n = (vertices as f64 * level).round();
    let fits = n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX);
    if !fits {
        if p.mode().fix() {
            p.note(
                &FS_1521,
                "an error that names the area (FreeSurfer: a count of -2147483648)",
            );
            let t = format!(
                "--desired-face-area {} gives a vertex count outside the int range",
                g(area.into())
            );
            p.fatal(1, t.as_bytes())?;
            return Err(Stop::Exit(1));
        }
        p.note(&FS_1521, "a count of -2147483648, as in FreeSurfer");
    }
    let n = if fits { n as i32 } else { i32::MIN };
    say(
        p,
        &format!(
            "target face area = {}\naverage source face area = {}\ndecimation level = {}\ntarget vertices = {n}\n",
            g(area.into()),
            g(mean),
            g(level)
        ),
    );
    Ok(n)
}

/// The new surface, in the space and with the geometry of the old one (§10).
fn made(input: &Surface, r: &Remesher) -> Surface {
    let mesh = Mesh::new(r.points.len(), r.triangles.clone());
    let at = Columns::from_triples(r.points.iter().map(|q| q.map(|c| c as f32)));
    let mut s = Surface::new(mesh.into(), at);
    s.kind = input.kind;
    s.hemisphere = input.hemisphere;
    s.geometry = input.geometry.clone();
    s.real_ras = input.real_ras;
    s.file_real_ras = input.file_real_ras;
    s.talairach = input.talairach.clone();
    s
}

/// The faces that cut others smoothed away, the triangles' numbers told, the surface written (§2, points 8 to 11).
fn finish(
    p: &mut Process,
    mut surface: Surface,
    before: usize,
    output: Option<&[u8]>,
    threads: usize,
) -> Result<i32, Stop> {
    let mut s = Shape::with_neighbours(&surface, 1, threads);
    s.measure_but_distances(p)?;
    say(p, "Removing intersections\n");
    s.remove_crossings(p);
    let now = s.vertices();
    let by = now as f64 / before as f64;
    let line = format!(
        "Remeshed surface quality stats nv0 = {before}  nv = {now}  {}\n",
        g(by)
    );
    let at = s.at.clone();
    s.measure_but_distances(p)?;
    // (FreeSurfer's crash loses this line)
    if p.mode().fix() {
        p.put_out(line.as_bytes());
        if quality::has_edges(p, &s)? {
            quality::tell(p, &s, &at);
        }
    } else {
        quality::has_edges(p, &s)?;
        p.put_out(line.as_bytes());
        quality::tell(p, &s, &at);
    }
    p.flush();
    surface.position = larmorx_fs_surf::shape::columns(&s.at);
    surface.centre = s.bounds.centre;
    let output = output.unwrap_or_default();
    if write::mris_write(p, &surface, output)? != 0 {
        if p.mode().fix() {
            p.note(&FS_1522, "status 1 (FreeSurfer ends with 0)");
            return error(p, &[b"could not write ", output].concat());
        }
        p.note(&FS_1522, "status 0, as in FreeSurfer");
    }
    say(p, "mris_remesh done\n");
    Ok(0)
}
