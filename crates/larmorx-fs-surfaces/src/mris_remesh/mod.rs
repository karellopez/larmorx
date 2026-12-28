// SPDX-License-Identifier: Apache-2.0
//! `mris_remesh`: a surface's triangles made even, to an edge length, to a count of vertices or to a mean face's area
//! (`specs/mris_remesh.md`).

use larmorx_core::defects::{FS_1521, FS_1522, FS_2341};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::surface::Surface;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Mesh, columns::Columns, read, summary, write};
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
    let tell = |p: &mut Process| match summary::lines(&s, Some(&at), &at) {
        Some(lines) => p.put_out(lines.as_bytes()),
        // (a digit in doubt: every operation as FreeSurfer's)
        None => quality::tell(p, &s, &at),
    };
    // (FreeSurfer's crash loses this line)
    if p.mode().fix() {
        p.put_out(line.as_bytes());
        if quality::has_edges(p, &s)? {
            tell(p);
        }
    } else {
        quality::has_edges(p, &s)?;
        p.put_out(line.as_bytes());
        tell(p);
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

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Text(Arc<Mutex<Vec<u8>>>);

    impl Write for Text {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("the text").extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A box of `n` squares a side, two triangles a square, its corners moved by up to `noise`.
    fn made(n: i32, noise: f32, seed: u32) -> Surface {
        let mut number = std::collections::HashMap::new();
        let mut at: Vec<[f32; 3]> = Vec::new();
        let mut faces = Vec::new();
        let mut z = seed;
        for side in 0..6 {
            let (axis, end) = (side / 2, side % 2 * n);
            for k in 0..n * n {
                let (i, j) = (k / n, k % n);
                let corner = |(a, b): (i32, i32)| {
                    let mut p = [0; 3];
                    (p[axis as usize], p[(axis as usize + 1) % 3]) = (end, a);
                    p[(axis as usize + 2) % 3] = b;
                    p
                };
                let square = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let mut q = square.map(corner).map(|p| {
                    *number.entry(p).or_insert_with(|| {
                        at.push(p.map(|c| {
                            z ^= z << 13;
                            z ^= z >> 17;
                            z ^= z << 5;
                            c as f32 + noise * ((z % 2001) as f32 / 1000.0 - 1.0)
                        }));
                        at.len() as u32 - 1
                    })
                });
                if end == 0 {
                    q.reverse();
                }
                faces.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
            }
        }
        let mesh = Mesh::new(at.len(), faces);
        Surface::new(mesh.into(), Columns::from_triples(at.into_iter()))
    }

    /// The four lines in doubles, where they are given, beside those made of FreeSurfer's operations: nearly flat faces, triangles that are
    /// nearly lines, faces turned over; on any number of threads.
    #[test]
    fn the_four_lines_quickly() {
        let mut sure = 0;
        for (k, noise) in [0.0, 1e-5, 1e-3, 0.03, 0.4, 1.0].into_iter().enumerate() {
            for (n, threads) in [(3, 1), (9, 2), (28, 3)] {
                let out = Text::default();
                let quiet = Box::new(std::io::sink());
                let env = larmorx_fs_core::Environment::new();
                let mode = larmorx_core::defects::UpstreamDefects::Fix;
                let mut p = Process::new(env, mode, Box::new(out.clone()), quiet);
                let surface = made(n, noise, 77 + k as u32);
                let mut s = Shape::with_neighbours(&surface, 1, threads);
                let before = s.at.clone();
                s.measure_but_distances(&mut p).expect("the measures");
                for sides in [None, Some(&before[..])] {
                    p.flush();
                    out.0.lock().expect("the text").clear();
                    match sides {
                        Some(before) => quality::tell(&mut p, &s, before),
                        None => quality::tell_after(&mut p, &s, None),
                    }
                    p.flush();
                    let folded = if sides.is_some() { &before } else { &s.at };
                    if let Some(lines) = summary::lines(&s, sides, folded) {
                        let theirs = out.0.lock().expect("the text").clone();
                        assert_eq!(lines, String::from_utf8_lossy(&theirs), "{n} {noise}");
                        sure += 1;
                    }
                }
            }
        }
        assert!(sure >= 20, "{sure} of 36 were sure");
    }
}
