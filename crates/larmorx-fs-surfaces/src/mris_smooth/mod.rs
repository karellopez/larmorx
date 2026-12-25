// SPDX-License-Identifier: Apache-2.0
//! `mris_smooth`: a surface's vertices averaged with their neighbours, and the curvature and area of what comes out (`specs/mris_smooth.md`).
//!
//! recon-all's two calls ask for the surface alone (`-nw`): the forms that FreeSurfer computes all the same leave no trace there, and are not
//! computed. With the maps, the fits are `mris_curvature`'s.

mod bends;

use larmorx_core::defects::{FS_134, FS_1138, FS_1139, FS_1884};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::maths::Output;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::{filled, team};
use larmorx_fs_surf::{Hemisphere, Surface, kind, read, values, write};

use crate::mris_curvature::fit::curvatures;
use crate::mris_curvature::lists::Lists;
use crate::mris_curvature::{atol, average, normalize, text};

const PROGRAM: &str = "mris_smooth";
const HELP: &[u8] = include_bytes!("help.txt");
/// FreeSurfer's names have room for this many bytes.
const ROOM: usize = 1024;

#[derive(Clone, Debug)]
struct Options {
    hops: i32,
    passes: i32,
    averages: i32,
    normalize: bool,
    write: bool,
    rescale: bool,
    curvature: Vec<u8>,
    area: Vec<u8>,
    /// The share of the vertices, by their curvature, that stay where they are; how far the others' neighbourhoods reach, and how often.
    share: f64,
    grown: i32,
    times: i32,
    /// Above 0 the vertices that bend most are drawn to their neighbours first.
    norm: f64,
    steps: i32,
    momentum: f32,
    /// Snapshots on that way, every so many times; none for 0.
    every: i32,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            hops: 2,
            passes: 10,
            averages: 10,
            normalize: false,
            write: true,
            rescale: false,
            curvature: b"curv".to_vec(),
            area: b"area".to_vec(),
            share: 0.0,
            grown: 5,
            times: 1,
            norm: 0.0,
            steps: 0,
            momentum: 0.0,
            every: 0,
        }
    }
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The options and the names after them. What an option prints is lost where FreeSurfer crashes afterwards.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    let mut shown: Vec<u8> = Vec::new();
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let lower = name.to_ascii_lowercase();
        let mut value = |p: &mut Process, shown: &mut Vec<u8>| -> Result<&'a [u8], Stop> {
            if let Some((v, more)) = rest.split_first() {
                rest = more;
                return Ok(v);
            }
            if p.mode().reproduce() {
                p.note(&FS_1138, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_1138, "an error and the help");
            p.put_out(&std::mem::take(shown));
            p.put_err(&[b"mris_smooth: option ", &arg[..], b" needs a value\n"].concat());
            Err(help(p))
        };
        let say = |p: &mut Process, t: String| p.put_err(format!("{t}\n").as_bytes());
        match &lower[..] {
            b"-help" | b"-usage" => {
                p.put_out(&shown);
                return Err(help(p));
            }
            b"-version" => {
                p.put_out(&shown);
                p.put_err(format!("{}\n", larmorx_fs_core::version::VERSION).as_bytes());
                return Err(Stop::Exit(1));
            }
            b"nbrs" => {
                o.hops = atoi(value(p, &mut shown)?);
                say(p, format!("using neighborhood size = {}", o.hops));
            }
            b"normalize" => o.normalize = true,
            b"nw" => o.write = false,
            b"gt" => {
                o.share = atof(value(p, &mut shown)?);
                let of = text("%2.5f", 100.0 - 100.0 * o.share);
                shown.extend(
                    format!("applying Gaussian smoothing to {of}% of the surface\n").bytes(),
                );
            }
            b"seed" => {
                let v = value(p, &mut shown)?;
                p.set_random_seed(atol(v));
                say(
                    p,
                    format!("setting seed for random number generator to {}", atoi(v)),
                );
            }
            b"area" => shown.extend(b"normalizing area after smoothing\n"),
            _ => match lower.first() {
                Some(b'm') => {
                    o.momentum = atof(value(p, &mut shown)?) as f32;
                    let m = text("%2.2f", o.momentum.into());
                    shown.extend(format!("using momentum = {m}\n").bytes());
                }
                Some(b'g') => {
                    o.norm = atof(value(p, &mut shown)?);
                    o.steps = atoi(value(p, &mut shown)?);
                    let (n, steps) = (text("%2.2f", o.norm), o.steps);
                    shown.extend(format!("using Gaussian curvature smoothing with norm {n} with {steps} smooth steps\n").bytes());
                }
                Some(b'd') => {
                    let n = atoi(value(p, &mut shown)?);
                    o.grown = n;
                    shown.extend(
                        format!("dilating smoothing neighborhood {n} times before smoothing\n")
                            .bytes(),
                    );
                }
                Some(b'v') => {
                    let n = atoi(value(p, &mut shown)?);
                    shown.extend(format!("debugging vertex {n}\n").bytes());
                }
                Some(b'w') => {
                    o.every = atoi(value(p, &mut shown)?);
                    let n = o.every;
                    shown.extend(format!("writing out snapshots every {n} iterations\n").bytes());
                }
                Some(b'?' | b'h' | b'u') => {
                    p.put_out(&shown);
                    return Err(help(p));
                }
                Some(b'r') => {
                    o.rescale = true;
                    say(p, "rescaling brain area after smoothing...".into());
                }
                Some(b'b' | b'c') => {
                    let v = value(p, &mut shown)?;
                    if v.len() >= ROOM {
                        if p.mode().reproduce() {
                            p.note(&FS_1139, "FreeSurfer's abort");
                            p.put_err(b"*** buffer overflow detected ***: terminated\n");
                            return Err(Stop::Exit(134));
                        }
                        p.note(&FS_1139, "the name taken whole");
                    }
                    let of = if lower[0] == b'b' {
                        &mut o.area
                    } else {
                        &mut o.curvature
                    };
                    *of = v.to_vec();
                }
                Some(b'n') => {
                    o.passes = atoi(value(p, &mut shown)?);
                    say(p, format!("smoothing for {} iterations", o.passes));
                }
                Some(b'p') => {
                    o.times = atoi(value(p, &mut shown)?);
                    say(p, format!("smoothing for {} passes", o.times));
                }
                Some(b'a') => {
                    o.averages = atoi(value(p, &mut shown)?);
                    say(
                        p,
                        format!("averaging curvature for {} iterations", o.averages),
                    );
                }
                _ => {
                    p.put_out(&shown);
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        }
    }
    p.put_out(&shown);
    if rest.len() < 2 {
        return Err(help(p));
    }
    Ok((o, rest))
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
    let (input, output) = (&names[0][..], &names[1][..]);
    if output.len() >= ROOM {
        p.note(&FS_134, "the output's folder taken whole");
    }
    let threads = p.io_threads().max(1);
    team(threads, || smooth(p, &o, input, output, command, threads))
}

fn smooth(
    p: &mut Process,
    o: &Options,
    input: &[u8],
    output: &[u8],
    command: Vec<u8>,
    threads: usize,
) -> Result<i32, Stop> {
    let Some(mut surface) = read::mris_read(p, input, true)? else {
        let t = [b"mris_smooth: could not read surface file ", input].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    surface.commands.push(command);
    if let Some(at) = averaged(o, &surface, threads) {
        p.put_err(format!("smoothing surface tessellation for {} iterations...\nsmoothing complete - recomputing first and second fundamental forms...\n", o.passes).as_bytes());
        named(p, side_of(&surface), &o.curvature, 348);
        surface.position = columns(&at);
        return written(p, &surface, output);
    }
    let mut s = Shape::measured(p, &surface, threads)?;
    if surface.kind == kind::QUADRANGLE {
        s.remove_triangle_links(p);
    }
    p.put_err(
        format!(
            "smoothing surface tessellation for {} iterations...\n",
            o.passes
        )
        .as_bytes(),
    );
    // (what was measured is what is stored: the area to scale to)
    let area = s.totals.area;
    s.set_hops(p, o.hops)?;
    if o.share > 0.0 {
        bubble(p, o, &mut s, threads)?;
        p.put_out(&[b"writing smoothed surface to ", output, b"\n"].concat());
        return save(p, &mut surface, &s, output);
    }
    if o.norm > 0.0 {
        let path = bends::Path {
            averages: o.steps,
            momentum: o.momentum,
            times: o.passes,
        };
        let snapshots = bends::Snapshots {
            every: o.every,
            surface: &mut surface,
            output,
        };
        bends::smooth(p, &mut s, path, snapshots, threads)?;
    } else {
        s.average_positions(o.passes);
    }
    p.put_err(b"smoothing complete - recomputing first and second fundamental forms...\n");
    if o.rescale {
        s.measure(p)?;
        let by = (area / (s.totals.area + s.totals.negative_area)).sqrt();
        // (around the middle of its box: observed)
        s.scale_around_centre([by; 3]);
    }
    // (a vertex without a normal is moved)
    s.measure(p)?;
    // (the line of `-normalize` stands there, and the curvature's name is made, whether anything is written or not: observed)
    let mut mean = Vec::new();
    if o.write || o.normalize {
        let lists = Lists::of_rings(&s, s.rings.used(0));
        mean = curvatures(p, &s, &lists, -1.0, threads)?.mean;
        average(&s, &mut mean, o.averages, threads);
    }
    if o.normalize {
        normalize(p, &s, &mut mean, false);
    }
    let side = side_of(&surface);
    let curvature = named(p, side, &o.curvature, 348);
    if o.write {
        let folder = match output.iter().rposition(|&b| b == b'/') {
            Some(i) => &output[..i],
            None => b".",
        };
        let write = |p: &mut Process, what: &str, file: &[u8], of: &[f32]| {
            let parts = [
                b"writing smoothed ",
                what.as_bytes(),
                b" to ",
                folder,
                b"/",
                file,
                b"\n",
            ];
            p.put_err(&parts.concat());
            values::write_values(p, &surface, of, file)
        };
        write(p, "curvature", &curvature, &mean)?;
        let area = named(p, side, &o.area, 358);
        write(p, "area", &area, &s.area)?;
    }
    save(p, &mut surface, &s, output)
}

/// The surface to its file; FreeSurfer goes on when it cannot be written.
fn save(p: &mut Process, surface: &mut Surface, s: &Shape, output: &[u8]) -> Result<i32, Stop> {
    surface.position = columns(&s.at);
    written(p, surface, output)
}

fn side_of(surface: &Surface) -> &'static [u8] {
    if surface.hemisphere == Hemisphere::Left {
        b"lh."
    } else {
        b"rh."
    }
}

/// The places after the averages, for a call that asks for the surface alone, as recon-all's do: nothing is measured but whether every vertex
/// has a normal, before and after (FreeSurfer moves one that has none: then it goes the whole way).
fn averaged(o: &Options, surface: &Surface, threads: usize) -> Option<Vec<Four>> {
    let alone = !o.write && !o.normalize && !o.rescale && o.share <= 0.0 && o.norm <= 0.0;
    let whole = surface.kind != kind::QUADRANGLE && surface.ripped.is_none();
    if !alone || !whole || !(1..=3).contains(&o.hops) {
        return None;
    }
    let at = fours(&surface.position);
    let mut patches = Patches::new(&surface.mesh, &at, threads)?;
    if !patches.have_normals(&at, threads) {
        return None;
    }
    let mut s = Shape::bare(surface.mesh.clone(), at);
    s.threads = threads;
    s.average_positions(o.passes);
    patches.have_normals(&s.at, threads).then_some(s.at)
}

fn written(p: &mut Process, surface: &Surface, output: &[u8]) -> Result<i32, Stop> {
    if write::mris_write(p, surface, output)? != 0 {
        if p.mode().fix() {
            p.note(&FS_1884, "status 1");
            return Ok(1);
        }
        p.note(&FS_1884, "status 0 all the same");
    }
    Ok(0)
}

/// `-gt`: the vertices where the surface bends most, and those around them, averaged with their neighbours a thousand times while the
/// others stay.
fn bubble(p: &mut Process, o: &Options, s: &mut Shape, threads: usize) -> Result<(), Stop> {
    const ROUNDS: usize = 1000;
    let lists = Lists::of_rings(s, s.rings.used(0));
    let bends =
        |p: &mut Process, s: &Shape| curvatures(p, s, &lists, -1.0, threads).map(|c| c.gauss);
    let gauss = bends(p, s)?;
    let least = threshold(p, s, &gauss, o.share)?;
    p.put_out(
        format!(
            "setting curvature threshold to {}\n",
            text("%2.3f", least.into())
        )
        .as_bytes(),
    );
    for _ in 0..o.times {
        // (the normals and areas are those of the surface as it was read)
        let gauss = bends(p, s)?;
        let mut moves: Vec<bool> = gauss.iter().map(|k| k.abs() >= least).collect();
        let n = moves.iter().filter(|m| **m).count();
        p.put_out(format!("smoothing {n} marked vertices\n").as_bytes());
        for _ in 0..o.grown {
            moves = filled(threads, moves.len(), |v| {
                let mut near = s.rings.within(v, 1).iter();
                moves[v] || (!s.is_ripped(v) && near.any(|&w| moves[w as usize]))
            });
        }
        let free: Vec<u32> = (0..moves.len() as u32)
            .filter(|&v| moves[v as usize] && !s.is_ripped(v as usize))
            .collect();
        for _ in 0..ROUNDS {
            let at = &s.at;
            let now = filled(threads, free.len(), |i| {
                let v = free[i] as usize;
                let (mut sum, mut n) = (at[v], 1f32);
                for &w in s.rings.within(v, 1) {
                    if !s.is_ripped(w as usize) {
                        let q = &at[w as usize];
                        sum = [sum[0] + q[0], sum[1] + q[1], sum[2] + q[2], sum[3]];
                        n += 1.0;
                    }
                }
                [sum[0] / n, sum[1] / n, sum[2] / n, sum[3]]
            });
            for (&v, q) in free.iter().zip(now) {
                s.at[v as usize] = q;
            }
        }
    }
    Ok(())
}

/// The curvature that `share` of the vertices bend less than, by a histogram of their curvatures' sizes.
fn threshold(p: &mut Process, s: &Shape, gauss: &[f32], share: f64) -> Result<f32, Stop> {
    const MOST: f64 = 100.0;
    let sizes = || {
        (0..gauss.len())
            .filter(|&v| !s.is_ripped(v))
            .map(|v| gauss[v].abs())
    };
    let (mut low, mut high) = (1e10f64, -1e10f64);
    for k in sizes().map(|k| f64::from(k).min(MOST)) {
        low = if k < low { k } else { low };
        high = if k > high { k } else { high };
    }
    let Some(mut h) = p.histo_init(None, 1000, low, high)?.new_object() else {
        return Ok(0.0);
    };
    for k in sizes() {
        p.histo_add_sample(&mut h, k, 0.0, 0.0);
    }
    let Some(sums) = p.histo_make_cdf(&mut h, Output::New)?.new_object() else {
        return Ok(0.0);
    };
    let b = p.histo_find_bin_with_count(&sums, share as f32);
    Ok(sums.bin(b))
}

/// A map's file, as far as FreeSurfer's name has room.
fn named(p: &mut Process, side: &[u8], name: &[u8], line: u32) -> Vec<u8> {
    let mut file = [side, name].concat();
    if file.len() >= ROOM {
        p.put_err(format!("main: Truncation on line {line}\n").as_bytes());
        file.truncate(ROOM - 1);
    }
    file
}
