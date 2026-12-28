// SPDX-License-Identifier: Apache-2.0
//! `mris_euler_number` (`specs/mris_euler_number.md`): how many vertices, edges, faces and holes a surface has; with `-p` its steep edges
//! taken out and what is left written as a patch.

use larmorx_core::defects::{FS_1516, FS_1517, FS_1518, FS_1519};
use larmorx_fs_core::clib::{atof, strerror};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{file_name_type, format};
use larmorx_fs_surf::read;
use larmorx_fs_surf::shape::Four;

use crate::{no_distances, stands_whole};

const PROGRAM: &str = "mris_euler_number";
const HELP: &[u8] = include_bytes!("mris_euler_number.help.txt");
/// The end of FreeSurfer's program by a crash, and by its buffers' guard.
const CRASHED: Stop = Stop::Exit(139);
const ABORTED: Stop = Stop::Exit(134);

#[derive(Debug)]
struct Options {
    patch: bool,
    steep: f32,
    holes: Option<Vec<u8>>,
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options {
        patch: false,
        steep: 2.0,
        holes: None,
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let is = |what: &[u8]| stricmp(name, what) == 0;
        if is(b"-help") || is(b"-usage") {
            return Err(help(p));
        }
        if is(b"-version") {
            p.put_err(b"8.2.0\n");
            return Err(Stop::Exit(1));
        }
        match name.first().map(u8::to_ascii_uppercase) {
            Some(b'P') => o.patch = true,
            Some(b'T') => {
                let Some((value, more)) = after.split_first() else {
                    p.note(&FS_1516, "an option without its threshold");
                    if p.mode().reproduce() {
                        return Err(CRASHED);
                    }
                    let t = [
                        PROGRAM.as_bytes(),
                        b": option ",
                        arg,
                        b" needs a threshold\n",
                    ];
                    p.put_err(&t.concat());
                    return Err(Stop::Exit(1));
                };
                o.steep = atof(value) as f32;
                rest = more;
            }
            Some(b'O') => {
                if let Some((value, more)) = after.split_first() {
                    o.holes = Some(value.clone());
                    rest = more;
                }
            }
            Some(b'?' | b'H' | b'U') => return Err(help(p)),
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

/// A surface's vertices, edges and faces in use.
#[derive(Clone, Copy)]
struct Counts {
    v: i64,
    e: i64,
    f: i64,
}

impl Counts {
    fn euler(self) -> i64 {
        self.v - self.e + self.f
    }

    /// The three lines, and the defect index apart.
    fn told(self, holes: i64) -> (String, i64) {
        let Counts { v, e, f } = self;
        let x = self.euler();
        let odd = |same: bool| if same { "" } else { "!" };
        let lines = format!(
            "euler # = v-e+f = 2g-2: {v} - {e} + {f} = {x} --> {holes} holes\n      F =2V-4:          {f} {}= {}-4 ({})\n      2E=3F:            {} {}= {} ({})\n",
            odd(f == 2 * v - 4),
            2 * v,
            2 * v - 4 - f,
            2 * e,
            odd(2 * e == 3 * f),
            3 * f,
            2 * e - 3 * f,
        );
        (lines, (2 - x).abs() + (2 * e - 3 * f).abs())
    }
}

/// The number of holes written to a file.
fn write_holes(p: &mut Process, file: &[u8], holes: i64) -> Result<(), Stop> {
    match CFile::open(file, b"w") {
        Ok(mut f) => {
            f.write_bytes(format!("{holes:5}\n").as_bytes());
            let _ = f.close();
            Ok(())
        }
        Err(e) => {
            p.note(&FS_1517, "a file for the holes that cannot be opened");
            if p.mode().reproduce() {
                return Err(CRASHED);
            }
            p.flush();
            let why = strerror(e);
            let t = [
                PROGRAM.as_bytes(),
                b": could not open ",
                file,
                b" for writing: ",
                why.as_bytes(),
                b"\n",
            ];
            p.put_err(&t.concat());
            Err(Stop::Exit(1))
        }
    }
}

/// The counts told, and the holes written where they are asked for.
fn tell(p: &mut Process, o: &Options, c: Counts) -> Result<i32, Stop> {
    let holes = 1 - c.euler() / 2;
    let (lines, index) = c.told(holes);
    p.put_out(format!("{lines}\ntotal defect index = {index}\n").as_bytes());
    if let Some(file) = &o.holes {
        write_holes(p, file, holes)?;
    }
    Ok(0)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let Some(name) = names.first() else {
        return Err(help(p));
    };
    let unread = |p: &mut Process| -> Result<i32, Stop> {
        let t = [&argv[0][..], b": could not read surface file ", name].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        Ok(255)
    };
    // (a text file may say that vertices are taken out)
    if !o.patch && file_name_type(p, name) != format::ASCII {
        let Some(c) = read::counts(p, name)? else {
            return unread(p);
        };
        if c.faces == 0 {
            return Err(no_distances(p));
        }
        let c = Counts {
            v: c.vertices as i64,
            e: c.edges as i64,
            f: c.faces as i64,
        };
        return tell(p, &o, c);
    }
    let threads = p.io_threads();
    let Some((surface, shape)) = read::read_shape(p, name, true, threads)? else {
        return unread(p);
    };
    stands_whole(p, &surface)?;
    let mut cut = Cut::new(&surface, &shape);
    let c = cut.counts();
    if !o.patch {
        return tell(p, &o, c);
    }
    let (lines, index) = c.told(1 - c.euler() / 2);
    p.put_out(format!("{lines}\ntotal defect index = {index}\n").as_bytes());
    let axes: Vec<[[f32; 3]; 2]> = (0..shape.vertices())
        .map(|v| shape.tangent_plane(v))
        .collect();
    cut.remove_steep(&shape.at, &shape.normal, &axes, o.steep);
    let c = cut.counts();
    let holes = 2 - c.euler();
    let (lines, index) = c.told(holes);
    p.put_out(format!("\nafter editing:\n{lines}total defect index = {index}\n").as_bytes());
    if name.len() >= 1019 {
        p.note(&FS_1519, "a surface's name of 1,019 bytes or more");
        if p.mode().reproduce() {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(ABORTED);
        }
    }
    let file = [&name[..], b".edit"].concat();
    p.put_out(&[b"writing out patched surface to ", &file[..], b"\n"].concat());
    let mut status = 0;
    if !cut.write_patch(p, &surface, &file) {
        p.note(&FS_1518, "a patch that could not be written");
        if p.mode().fix() {
            status = 1;
        }
    }
    if let Some(file) = &o.holes {
        write_holes(p, file, holes)?;
    }
    Ok(status)
}

/// A surface that edges are taken out of: its vertices' neighbours, and which vertices and faces are gone.
struct Cut<'a> {
    faces: &'a [[u32; 3]],
    around: Vec<Vec<u32>>,
    near: Vec<Vec<u32>>,
    vertex: Vec<bool>,
    /// (a file's own number for a face that is out counts: FreeSurfer looks at one of 2 or more again)
    face: Vec<i8>,
    /// The vertices of faces that were out from the start.
    border: Vec<bool>,
}

impl<'a> Cut<'a> {
    fn new(s: &'a larmorx_fs_surf::Surface, shape: &larmorx_fs_surf::Shape) -> Cut<'a> {
        let mesh = &s.mesh;
        let n = mesh.vertices();
        let of = |v: usize| mesh.corners().of(v).iter().map(|c| c.face() as u32);
        let ripped = s.ripped.as_ref();
        let face = ripped.map_or_else(|| vec![0; mesh.faces().len()], |r| r.faces.clone());
        let mut border = vec![false; n];
        for (t, _) in mesh.faces().iter().zip(&face).filter(|(_, r)| **r != 0) {
            t.iter().for_each(|&v| border[v as usize] = true);
        }
        Cut {
            faces: mesh.faces(),
            around: (0..n).map(|v| of(v).collect()).collect(),
            near: (0..n).map(|v| shape.rings.within(v, 1).to_vec()).collect(),
            vertex: ripped.map_or_else(
                || vec![false; n],
                |r| r.vertices.iter().map(|&r| r != 0).collect(),
            ),
            face,
            border,
        }
    }

    fn counts(&self) -> Counts {
        let there = |v: usize| !self.vertex[v];
        let ends: usize = (0..self.near.len())
            .filter(|&v| there(v))
            .map(|v| self.near[v].iter().filter(|&&w| there(w as usize)).count())
            .sum();
        Counts {
            v: self.vertex.iter().filter(|g| !**g).count() as i64,
            e: ends as i64 / 2,
            f: self.face.iter().filter(|r| **r == 0).count() as i64,
        }
    }

    /// The edges that rise more than `steep` beside the square of their way along the surface taken out.
    fn remove_steep(&mut self, at: &[Four], normal: &[Four], axes: &[[[f32; 3]; 2]], steep: f32) {
        for v in 0..self.near.len() {
            if self.vertex[v] {
                continue;
            }
            let ([e1, e2], n) = (axes[v], normal[v]);
            let mut i = 0;
            while i < self.near[v].len() {
                let w = self.near[v][i];
                if !self.vertex[w as usize] {
                    let d: [f32; 3] = std::array::from_fn(|k| at[w as usize][k] - at[v][k]);
                    let along = |e: &[f32]| (d[0] * e[0] + d[1] * e[1]) + d[2] * e[2];
                    let (x, y, z) = (along(&e1), along(&e2), along(&n[..3]));
                    let r = x * x + y * y;
                    if r.abs() >= f32::EPSILON && (z / r).abs() > steep {
                        self.unlink(v as u32, w);
                        continue;
                    }
                }
                i += 1;
            }
        }
    }

    /// One end of an edge taken out of the other's list.
    fn forget(&mut self, v: u32, w: u32) {
        let near = &mut self.near[v as usize];
        if let Some(k) = near.iter().position(|&u| u == w) {
            near.remove(k);
        }
    }

    /// The edge between two vertices taken out (`specs/freesurfer-surfio.md` §144.2), the faces beside it with it, and a vertex left
    /// without a face.
    fn unlink(&mut self, v: u32, w: u32) {
        self.forget(v, w);
        self.forget(w, v);
        for k in 0..self.around[v as usize].len() {
            let f = self.around[v as usize][k] as usize;
            if self.faces[f].contains(&w) {
                self.face[f] = 1;
            }
        }
        for k in 0..self.around[v as usize].len() {
            let f = self.around[v as usize][k] as usize;
            if self.face[f] > 1 {
                self.remove_face(f);
            }
        }
        for u in [v, w] {
            let left = self.around[u as usize].iter();
            if left.copied().all(|f| self.face[f as usize] != 0) {
                self.vertex[u as usize] = true;
            }
        }
    }

    /// A face that was out by its file's own number: the edges no face in use runs along taken out with it.
    fn remove_face(&mut self, f: usize) {
        self.face[f] = 1;
        let t = self.faces[f];
        for k in 0..3 {
            let (v, w) = (t[k], t[(k + 1) % 3]);
            let runs = |&g: &u32| {
                let t = self.faces[g as usize];
                self.face[g as usize] == 0 && (0..3).any(|k| t[k] == v && t[(k + 1) % 3] == w)
            };
            if !self.around[v as usize].iter().any(runs) {
                self.forget(v, w);
                self.forget(w, v);
            }
        }
    }

    /// The vertices that are left as a binary patch (`specs/freesurfer-surfio.md` §124.1): whether it was written.
    fn write_patch(&self, p: &mut Process, s: &larmorx_fs_surf::Surface, file: &[u8]) -> bool {
        let mut f = match CFile::open(file, b"wb") {
            Ok(f) => f,
            Err(e) => {
                p.errno = e;
                let t = [&b"MRISwritePatch: can't create file "[..], file, b"\n"].concat();
                p.error_printf(codes::NO_FILE, &t);
                return false;
            }
        };
        let left = self.vertex.iter().filter(|g| !**g).count() as i32;
        let mut b = Vec::with_capacity(8 + 16 * left as usize);
        b.extend((-1i32).to_be_bytes());
        b.extend(left.to_be_bytes());
        for (((gone, border), q), v) in self
            .vertex
            .iter()
            .zip(&self.border)
            .zip(s.position.triples())
            .zip(1i32..)
        {
            if !gone {
                b.extend(if *border { -v } else { v }.to_be_bytes());
                q.iter().for_each(|c| b.extend(c.to_be_bytes()));
            }
        }
        f.write_bytes(&b);
        let _ = f.close();
        true
    }
}
