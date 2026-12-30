// SPDX-License-Identifier: Apache-2.0
//! `mris_remove_intersection` (`specs/mris_remove_intersection.md`): the faces of a surface that cut each other drawn apart; with options of
//! their own a map of them, the notches of a cortex found by them, and sharp folds smoothed.

use std::time::Instant;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{
    Defect, FS_1509, FS_1510, FS_1511, FS_1512, FS_1513, FS_1514, FS_1515,
};
use larmorx_core::glibc_qsort;
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::labels::{Label, Point, PointSet};
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::numbers::sum2stddev;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format};
use larmorx_fs_surf::shape::{Four, columns, fours};
use larmorx_fs_surf::surface::Ripped;
use larmorx_fs_surf::{Shape, Surface, read, write};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::bubble::{Order, bubble};
use crate::crossed::{Crossings, Untangling};
use crate::folds::{Edge, edges, sharp_edges};
use crate::groups::{Groups, fill_holes};
use crate::{stands_whole, was_written};

const PROGRAM: &str = "mris_remove_intersection";
const HELP: &[u8] = include_bytes!("mris_remove_intersection.help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

type Words<'a> = &'a [Vec<u8>];

/// The command line.
pub(crate) fn program(p: &mut Process, argv: Words) -> Result<i32, Stop> {
    // (C's `perror` spoils `errno` where its line is the first on standard error)
    p.err_unused = true;
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.gdiag |= DIAG_SHOW;
    let started = Instant::now();
    p.diag_init();
    let mut fill = false;
    let mut rest = left.get(1..).unwrap_or_default();
    while let Some((option, after)) = rest.split_first() {
        let Some(name) = option.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let is = |what: &[u8]| stricmp(name, what) == 0;
        if is(b"-help") || is(b"-usage") {
            return help(p);
        }
        if is(b"-version") {
            p.put_err(b"8.2.0\n");
            return Ok(1);
        }
        let values = Values {
            option,
            given: after,
        };
        if is(b"fill-holes") {
            fill = true;
        } else if is(b"no-fill-holes") {
            fill = false;
        } else if is(b"map") {
            values.need(p, 2, "a surface and a map")?;
            return map(p, &values, fill);
        } else if is(b"notches") {
            values.need(p, 8, "eight values")?;
            return notches(p, &values);
        } else if is(b"remove-hah") {
            values.need(p, 6, "six values")?;
            return remove_sharp_folds(p, &values);
        } else {
            match name.first().map(u8::to_ascii_uppercase) {
                Some(b'V') => {
                    values.need(p, 1, "a number")?;
                    p.gdiag_no = atoi(values.word(0)?);
                    rest = &after[1..];
                }
                Some(b'?' | b'H' | b'U') => return help(p),
                _ => {
                    p.put_err(&[b"unknown option ", &option[..], b"\n"].concat());
                    return Ok(1);
                }
            }
        }
    }
    let [input, output, ..] = rest else {
        return help(p);
    };
    untangle(p, [input, output], &argv[0], command, fill, started)
}

fn help(p: &mut Process) -> Result<i32, Stop> {
    p.put_out(HELP);
    Ok(1)
}

/// The values an option takes: what follows it on the command line.
struct Values<'a> {
    option: &'a [u8],
    given: Words<'a>,
}

impl<'a> Values<'a> {
    /// Ends the program where fewer than `n` values follow; with `reproduce` it goes on to the first that is not there.
    fn need(&self, p: &mut Process, n: usize, what: &str) -> Result<(), Stop> {
        if self.given.len() >= n {
            return Ok(());
        }
        p.note(&FS_1510, "an option without its values");
        if p.mode().reproduce() {
            return Ok(());
        }
        Err(fail(
            p,
            &[b"option ", self.option, b" needs ", what.as_bytes()],
        ))
    }

    fn word(&self, k: usize) -> Result<&'a [u8], Stop> {
        self.given.get(k).map(Vec::as_slice).ok_or(CRASHED)
    }

    /// A value as a number; one that is none ends the program, with `reproduce` it is 0 (FreeSurfer: a number that was never set).
    fn number<T: Default>(
        &self,
        p: &mut Process,
        k: usize,
        read: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<T, Stop> {
        let word = self.word(k)?;
        if let Some(v) = read(word) {
            return Ok(v);
        }
        p.note(&FS_1511, "a value that is no number");
        if p.mode().reproduce() {
            return Ok(T::default());
        }
        Err(fail(
            p,
            &[b"option ", self.option, b": ", word, b" is not a number"],
        ))
    }
}

/// larmorx's own error.
fn fail(p: &mut Process, what: &[&[u8]]) -> Stop {
    p.flush();
    p.put_err(&[PROGRAM.as_bytes(), b": ", &what.concat(), b"\n"].concat());
    Stop::Exit(1)
}

fn text(format: &str, v: f64) -> String {
    String::from_utf8(sprintf_f64(format.as_bytes(), v)).unwrap_or_default()
}

/// An output that was not written: FreeSurfer's status does not tell; by default 1.
fn unwritten(p: &mut Process, defect: &'static Defect, what: &str) -> i32 {
    p.note(defect, what);
    i32::from(p.mode().fix())
}

/// The faces of `s` that were taken out, when its file says so.
fn taken_out(s: &Surface) -> Option<&[i8]> {
    s.ripped.as_ref().map(|r: &Ripped| &r.faces[..])
}

/// The program without an option of its own: the crossing faces of a surface drawn apart.
fn untangle(
    p: &mut Process,
    [input, output]: [&[u8]; 2],
    name: &[u8],
    command: Vec<u8>,
    fill: bool,
    started: Instant,
) -> Result<i32, Stop> {
    let threads = p.io_threads();
    let mut area = None;
    let given = if fill {
        read::read_shape(p, input, true, threads)?.map(|(s, shape)| {
            area = Some(areas(&s, &shape));
            s
        })
    } else {
        read::mris_read(p, input, true)?
    };
    let Some(mut s) = given else {
        let t = [name, b": could not read surface file ", input].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(255);
    };
    stands_whole(p, &s)?;
    s.commands.push(command);
    let how = Untangling {
        fill: area.as_deref(),
        watched: p.gdiag_no,
        order: Order::Read,
        threads,
    };
    let mesh = s.mesh.clone();
    let mut at = fours(&s.position);
    let found = Crossings::of(p, &mesh, &at, taken_out(&s), threads)?;
    let marks = how.marked(p, &mesh, &found);
    let n = marks.iter().filter(|m| **m).count();
    p.put_out(format!("Found {n} intersections\n").as_bytes());
    if how.remove(p, &mesh, &mut at, &found)? {
        // (an STL file keeps how the faces looked when the surface was read)
        if file_name_type(p, output) == format::STL {
            s.face_normal = Some(s.face_normals());
        }
        s.position = columns(&at);
    }
    p.put_out(&[b"writing corrected surface to ", output, b"\n"].concat());
    let code = write::mris_write(p, &s, output)?;
    let ms = started.elapsed().as_millis() as i32;
    let hours = ms as f32 / (1000 * 60 * 60) as f32;
    let t = format!(
        "intersection removal took {} hours\n",
        text("%2.2f", hours.into())
    );
    p.put_err(t.as_bytes());
    if !was_written(p, output, code) {
        return Ok(unwritten(
            p,
            &FS_1509,
            "a surface that could not be written",
        ));
    }
    Ok(0)
}

/// The vertices' areas a group's area is made of: the average's of a group's surface, where it has them.
fn areas(s: &Surface, shape: &Shape) -> Vec<f32> {
    s.group_vertex_area.as_ref().unwrap_or(&shape.area).clone()
}

/// A surface for an option of its own: read, whole.
fn open(p: &mut Process, name: &[u8]) -> Result<(Surface, Shape), Stop> {
    let threads = p.io_threads();
    let Some((s, shape)) = read::read_shape(p, name, true, threads)? else {
        return Err(Stop::Exit(1));
    };
    stands_whole(p, &s)?;
    Ok((s, shape))
}

/// Every vertex moved `mm` along its normal.
fn projected(shape: &Shape, mm: f64) -> Vec<Four> {
    let along = |(q, n): (&Four, &Four)| -> Four {
        std::array::from_fn(|k| (f64::from(q[k]) + mm * f64::from(n[k])) as f32)
    };
    shape.at.iter().zip(&shape.normal).map(along).collect()
}

/// A number a vertex as a volume of one row.
fn row(p: &mut Process, kind: i32, n: usize, bytes: Vec<u8>) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc_sequence(n as i32, 1, 1, kind, 1)?;
    m.voxels = Some(bytes);
    Ok(m)
}

fn mask(p: &mut Process, marks: &[bool]) -> Result<Mri, Stop> {
    let bytes = marks
        .iter()
        .flat_map(|&m| f32::from(u8::from(m)).to_le_bytes());
    row(p, types::FLOAT, marks.len(), bytes.collect())
}

/// `-map`: the vertices of crossing faces as a map, those of the surface moved along its normals when a distance is given.
fn map(p: &mut Process, values: &Values, fill: bool) -> Result<i32, Stop> {
    let (s, shape) = open(p, values.word(0)?)?;
    let mut at = shape.at.clone();
    if let Some(mm) = values.given.get(2) {
        let mm = sscanf_f64(mm).unwrap_or(0.0);
        p.put_out(format!("Projecting surface {} mm\n", text("%g", mm)).as_bytes());
        at = projected(&shape, mm);
    }
    let area = fill.then(|| areas(&s, &shape));
    let how = Untangling {
        fill: area.as_deref(),
        watched: p.gdiag_no,
        order: Order::Read,
        threads: shape.threads,
    };
    let found = Crossings::of(p, &s.mesh, &at, taken_out(&s), shape.threads)?;
    let marks = how.marked(p, &s.mesh, &found);
    let n = marks.iter().filter(|m| **m).count();
    p.put_out(format!("Found {n} intersections\n").as_bytes());
    let mut m = mask(p, &marks)?;
    p.write_named(&mut m, values.word(1)?)
}

/// A notch: a group of vertices whose faces cut each other when the surface is moved along its normals.
#[derive(Clone, Copy, Debug, Default)]
struct Notch {
    number: u32,
    members: i64,
    area: f32,
    middle: [f32; 3],
    /// How the members' normals scatter about their mean, and what the notches are put in order by.
    spread: f32,
    rank: f64,
}

/// `-notches`: the places where a cortex folds back on itself, as points and as a map.
fn notches(p: &mut Process, values: &Values) -> Result<i32, Stop> {
    let name = values.word(0)?;
    let (s, mut shape) = open(p, name)?;
    let mm = values.number(p, 1, sscanf_f64)?;
    let sharp = values.number(p, 2, sscanf_f64)?;
    let Some(label) = p.label_read(None, values.word(3)?)? else {
        return Ok(1);
    };
    let least = values.number(p, 4, sscanf_i32)?;
    let most = sscanf_i32(values.word(5)?).unwrap_or(-1);
    let spread = values.number(p, 6, sscanf_f64)?;
    // (what stands behind the end of the command line in FreeSurfer's memory is taken as missing)
    let (points, colours) = (values.given.get(7), values.given.get(8));
    let mut pial = None;
    if let Some(name) = values.given.get(9) {
        pial = Some(open(p, name)?.0);
    }
    let t = [mm, sharp].map(|v| text("%g", v));
    let t = format!(
        "GetNotches(): {} {} {least} {most} {}\n",
        t[0],
        t[1],
        text("%g", spread)
    );
    p.put_out(t.as_bytes());
    shape.set_hops(p, 2)?;
    let bend = shape.discrete_curvatures(p, false)?;
    p.put_out(format!("Projecting surface {} mm\n", text("%g", mm)).as_bytes());
    let at = projected(&shape, mm);
    let area = areas(&s, &shape);
    let how = Untangling {
        fill: Some(&area),
        watched: p.gdiag_no,
        order: Order::Read,
        threads: shape.threads,
    };
    let found = Crossings::of(p, &s.mesh, &at, taken_out(&s), shape.threads)?;
    let mut marks = how.marked(p, &s.mesh, &found);
    let count = |marks: &[bool]| marks.iter().filter(|m| **m).count();
    let told = |n: usize| format!("Found {n} vertices with intersections\n");
    p.put_out(told(count(&marks)).as_bytes());
    let inside = within(p, &label, marks.len())?;
    for (v, m) in marks.iter_mut().enumerate() {
        let bent = f64::from(-bend.first[v]) < sharp;
        *m = *m && !bent && inside.as_ref().is_none_or(|i| i[v]);
    }
    p.put_out(told(count(&marks)).as_bytes());
    let groups = Groups::found(p, &s.mesh, &marks, &area);
    p.put_out(format!("Found {} clusters\n", groups.count()).as_bytes());
    let all = measured(p, &shape, &groups, pial.as_ref())?;
    let kept: Vec<Notch> = all
        .into_iter()
        .filter(|n| {
            n.members >= i64::from(least)
                && !(most > 0 && n.members > i64::from(most))
                && f64::from(n.spread).partial_cmp(&spread) != Some(std::cmp::Ordering::Less)
        })
        .collect();
    let mut set = PointSet {
        vox2ras: b"tkreg".to_vec(),
        ..PointSet::default()
    };
    for (n, k) in kept.iter().zip(0..) {
        let [x, y, z] = n.middle.map(f64::from);
        let mut t = format!("{:3} {:3} {:4}  ", k + 1, n.number, n.members);
        t += &format!(
            "{} {}  ",
            text("%6.4f", n.spread.into()),
            text("%6.4f", n.rank)
        );
        t += &[x, y, z].map(|c| text("%6.2f", c)).join(" ");
        p.put_out(format!("{t}\n").as_bytes());
        set.add(Point {
            index: k,
            count: n.members as i32,
            ..Point::new(x, y, z, n.spread.into())
        });
    }
    let mut status = 0;
    if !points.is_some_and(|name| set.save(name)) {
        status = unwritten(p, &FS_1512, "a point set that could not be written");
    }
    let mut of = vec![0i32; groups.count() + 1];
    for (n, k) in kept.iter().zip(1..) {
        of[n.number as usize] = k;
    }
    if let Some(name) = colours {
        let bytes = groups.of.iter().flat_map(|&g| of[g as usize].to_le_bytes());
        let mut m = row(p, types::INT, groups.of.len(), bytes.collect())?;
        let n = kept.len() as i32 + 1;
        if let Some(mut table) = p.ctab_alloc(n)? {
            p.ctab_unique(&mut table, n)?;
            m.ct = Some(table);
        }
        if p.write_named(&mut m, name)? != 0 {
            status = unwritten(p, &FS_1512, "a map that could not be written");
        }
    }
    let or = |w: Option<&Vec<u8>>| w.map_or(&b"(null)"[..], Vec::as_slice).to_vec();
    let mut t =
        b"\nfsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor -f ".to_vec();
    t.extend([name, b":annot=", &or(colours), b" "].concat());
    if pial.is_some() {
        t.extend([b"-f ", values.word(9)?, b":annot=", &or(colours), b" "].concat());
    }
    t.extend([b"-c ", &or(points)[..], b"\n\n"].concat());
    p.put_out(&t);
    Ok(status)
}

/// Which vertices a label holds; nothing for one that does not fit the surface, which FreeSurfer then does without.
fn within(p: &mut Process, label: &Label, n: usize) -> Result<Option<Vec<bool>>, Stop> {
    let mut inside = vec![false; n];
    for q in label.points() {
        if q.vno >= n as i32 {
            let v = q.vno;
            let t = format!("ERROR: MRISlabel2Mask(): label vertex {v} is >= nvertices {n}\n");
            p.put_out(t.as_bytes());
            p.note(&FS_1513, "a label with a vertex beyond the surface");
            if p.mode().reproduce() {
                return Ok(None);
            }
            let t =
                format!("the label does not fit the surface (a vertex beyond its {n} vertices)");
            return Err(fail(p, &[t.as_bytes()]));
        }
        if let Some(to) = usize::try_from(q.vno).ok().and_then(|v| inside.get_mut(v)) {
            *to = true;
        }
    }
    Ok(Some(inside))
}

/// The groups as notches, in the order of how little their normals scatter.
fn measured(
    p: &mut Process,
    shape: &Shape,
    groups: &Groups,
    pial: Option<&Surface>,
) -> Result<Vec<Notch>, Stop> {
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); groups.count()];
    for (v, &g) in (0u32..).zip(&groups.of).filter(|(_, g)| **g > 0) {
        members[g as usize - 1].push(v);
    }
    let there = pial.map_or(shape.at.len(), |s| s.position.len());
    let place = |v: usize| -> [f32; 3] {
        match pial {
            None => std::array::from_fn(|k| shape.at[v][k]),
            Some(_) if v >= there => [0.0; 3],
            Some(s) => [s.position.x[v], s.position.y[v], s.position.z[v]],
        }
    };
    if members.iter().flatten().any(|&v| v as usize >= there) {
        p.note(&FS_1514, "a pial surface of fewer vertices");
        if p.mode().fix() {
            let n = shape.at.len();
            let t = format!("the pial surface has {there} vertices, fewer than the surface's {n}");
            return Err(fail(p, &[t.as_bytes()]));
        }
    }
    let mut all: Vec<Notch> = members
        .iter()
        .zip(&groups.area)
        .zip(1..)
        .map(|((list, &area), number)| {
            let mut n = [0f64; 3];
            let mut c = [0f64; 3];
            for &v in list {
                let (normal, at) = (&shape.normal[v as usize], place(v as usize));
                for k in 0..3 {
                    n[k] += f64::from(normal[k]);
                    c[k] += f64::from(at[k]);
                }
            }
            let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let n = n.map(|c| c / long);
            let many = list.len();
            let (mut s, mut s2) = (0f64, 0f64);
            for &v in list {
                let q = shape.normal[v as usize].map(f64::from);
                let dot = n[0] * q[0] + n[1] * q[1] + n[2] * q[2];
                s += dot;
                s2 += dot * dot;
            }
            let scatter = if many > 2 {
                sum2stddev(s, s2, many as i32)
            } else {
                0.0
            };
            Notch {
                number,
                members: many as i64,
                area,
                middle: c.map(|c| (c / many as f64) as f32),
                spread: scatter as f32,
                rank: 1.0 / (scatter + f64::from(f32::EPSILON)),
            }
        })
        .collect();
    glibc_qsort::merge_order(&mut all, |a, b| {
        let less = |x: f64, y: f64| i32::from(x > y) - i32::from(x < y);
        [
            less(a.rank, b.rank),
            less(b.area.into(), a.area.into()),
            less(b.spread.abs().into(), a.spread.abs().into()),
        ]
        .into_iter()
        .find(|c| *c != 0)
        .unwrap_or(0)
    });
    Ok(all)
}

/// The edges folded by more than an angle, looked for step after step.
struct Folds<'a> {
    edges: Vec<Edge>,
    sharp: f64,
    surface: &'a Surface,
}

impl Folds<'_> {
    /// `MRISmarkEdge`, the holes filled: how many edges (and vertices in holes) there are, and the vertices of their two faces.
    fn marked(&self, p: &mut Process, shape: &mut Shape) -> Result<(usize, Vec<bool>), Stop> {
        let mesh = shape.mesh.clone();
        // (the faces first, then the measures that may move a vertex without a normal)
        let sharp = sharp_edges(&mesh, &self.edges, &shape.at, self.sharp, shape.threads);
        shape.measure_but_distances(p)?;
        let mut marks = vec![false; mesh.vertices()];
        let mut n = 0;
        for (e, _) in self.edges.iter().zip(sharp).filter(|(_, s)| *s) {
            e.vertices.iter().for_each(|&v| marks[v as usize] = true);
            n += 1;
        }
        let area = areas(self.surface, shape);
        let (groups, joined) = fill_holes(p, &mesh, &mut marks, &area);
        let holes = groups as i64 - 1;
        p.put_out(format!("MRISfillHoes(): found {holes} holes\n").as_bytes());
        p.put_out(
            format!(
                "  MRISfillHoles() field marked, found {holes} holes, filled {joined} vertices\n"
            )
            .as_bytes(),
        );
        Ok((n + joined, marks))
    }
}

/// The marks grown `times` times by a ring of neighbours.
fn dilated(shape: &Shape, mut marks: Vec<bool>, times: i32) -> Vec<bool> {
    let near = shape.mesh.neighbours();
    for _ in 0..times.max(0) {
        let old = marks.clone();
        for (v, m) in marks.iter_mut().enumerate() {
            *m = *m || near.of(v).iter().any(|&w| old[w as usize]);
        }
        if old == marks {
            break;
        }
    }
    marks
}

/// `-remove-hah`: the places where a surface is folded sharply smoothed until none is left.
fn remove_sharp_folds(p: &mut Process, values: &Values) -> Result<i32, Stop> {
    let name = values.word(0)?;
    let (mut s, mut shape) = open(p, name)?;
    let sharp = values.number(p, 1, sscanf_f64)?;
    let wide = values.number(p, 2, sscanf_i32)?;
    let rounds = values.number(p, 3, sscanf_i32)?;
    let folds = Folds {
        edges: edges(p, &s.mesh),
        sharp,
        surface: &s,
    };
    let (_, marks) = folds.marked(p, &mut shape)?;
    let mut m = mask(p, &marks)?;
    let to = values.word(5)?;
    let mut status = 0;
    if p.write_named(&mut m, to)? != 0 {
        status = unwritten(p, &FS_1512, "a map that could not be written");
    }
    p.put_out(
        format!(
            "MRISremoveHighAngleHinges(): {} 1 {wide} {rounds} 5 100\n",
            text("%g", sharp)
        )
        .as_bytes(),
    );
    let (mut n, mut marks) = folds.marked(p, &mut shape)?;
    p.put_out(format!(" Found {n} vertices with high angle hinges\n").as_bytes());
    if n > 0 {
        marks = dilated(&shape, marks, wide);
        let mut old = shape.vertices();
        let (mut k, mut stalls) = (0, 0);
        while n > 0 {
            p.put_out(format!("k={k} num={n} =================================\n").as_bytes());
            if n >= old {
                stalls += 1;
                let t = format!("step {stalls} with no progress (num={n}, old_num={old})\n");
                p.put_out(t.as_bytes());
                if stalls > 5 {
                    break;
                }
            } else {
                stalls = 0;
            }
            if k > 100 {
                break;
            }
            p.put_out(format!("  000: {n} high angle hinges \n").as_bytes());
            let free: Vec<u32> = (0u32..)
                .zip(&marks)
                .filter(|(_, m)| **m)
                .map(|(v, _)| v)
                .collect();
            let mut at = std::mem::take(&mut shape.at);
            bubble(
                p,
                &s.mesh,
                &mut at,
                &free,
                Order::Read,
                rounds,
                p.gdiag_no,
                shape.threads,
            );
            shape.at = at;
            old = n;
            (n, marks) = folds.marked(p, &mut shape)?;
            marks = dilated(&shape, marks, wide);
            k += 1;
        }
        let t = format!("  terminating search with {n} high angle hing vertices remaining\n");
        p.put_out(t.as_bytes());
    }
    let out = values.word(4)?;
    if file_name_type(p, out) == format::STL {
        s.face_normal = Some(shape.face.iter().map(|n| [n[0], n[1], n[2]]).collect());
    }
    s.position = columns(&shape.at);
    let code = write::mris_write(p, &s, out)?;
    if code != 0 {
        if !was_written(p, out, code) {
            return Ok(code);
        }
        p.note(&FS_1515, "the answer 1 of a file that was written");
        if p.mode().reproduce() {
            return Ok(code);
        }
    }
    let mut t = b"\nfsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor ".to_vec();
    t.extend([b"-f ", name, b":overlay=", to, b" "].concat());
    t.extend([b"-f ", out, b":overlay=", to, b" \n"].concat());
    p.put_out(&t);
    Ok(status)
}
