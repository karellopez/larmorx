// SPDX-License-Identifier: Apache-2.0
//! `mris_topo_fixer` (`specs/mris_topo_fixer.md`): the handles and holes of a cortex's surface cut open along loops of its own faces, each
//! cut closed by two disks; of many loops the one is kept whose patch fits the image best.

mod cloth;
mod correct;
mod cut;
mod enclosed;
mod known;
mod loops;
mod options;
mod sheet;
mod volume;

use std::sync::Arc;
use std::time::Instant;

use larmorx_core::defects::{FS_1543, FS_1544};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::crossing::crossing_faces;
use larmorx_fs_surf::names::{self, format};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours, set};
use larmorx_fs_surf::surface::kind;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Mesh, Surface, positions, read, values, write};

use crate::bubble::Order;
use crate::crossed::{Crossings, Untangling};
use crate::mris_extract_main_component::{alone, pieces};
use crate::mris_fix_topology::defects::{self, Defect};
use crate::mris_fix_topology::options::text;
use options::Options;

const PROGRAM: &str = "mris_topo_fixer";

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, words) = options::parse(p, left.get(1..).unwrap_or_default())?;
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        p.error_exit(
            codes::BAD_PARM,
            b"mris_topo_fixer: SUBJECTS_DIR not defined in environment.\n",
        )?;
        return Ok(252);
    };
    let [subject, hemisphere] = options::names(p, words);
    if subjects.len() >= 1024 {
        p.note(&FS_1543, "a folder of 1,024 bytes or more");
        if p.mode().reproduce() {
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Ok(134);
        }
    }
    let only = words.get(2).map(|w| larmorx_fs_core::clib::atoi(w));
    let files = Files {
        subject: [&subjects[..], b"/", &subject].concat(),
        hemisphere,
    };
    let threads = p.io_threads();
    let job = Job {
        o: &o,
        files: &files,
        only: only.unwrap_or(-1),
        threads,
        started,
    };
    team(threads, || job.run(p, command))
}

/// Where the program's files are.
struct Files {
    subject: Vec<u8>,
    hemisphere: Vec<u8>,
}

impl Files {
    /// A file of the hemisphere's surface, its name cut as the program's buffer cuts it.
    fn surface(&self, p: &mut Process, name: &[u8], line: u32) -> Vec<u8> {
        let whole = [&self.subject[..], b"/surf/", &self.hemisphere, b".", name].concat();
        names::cut(p, whole, "main", line)
    }

    fn volume(&self, p: &mut Process, name: &str, line: u32) -> Vec<u8> {
        let whole = [&self.subject[..], b"/mri/", name.as_bytes(), b".mgz"].concat();
        names::cut(p, whole, "main", line)
    }
}

/// The end of a run: a message, and FreeSurfer's status for it.
fn refuse(p: &mut Process, code: i32, why: &[&[u8]]) -> Stop {
    let _ = p.error_exit(code, &why.concat());
    Stop::Exit(code & 255)
}

/// A surface's vertices, faces and edges, as the program tells them.
fn counted(mesh: &Mesh) -> (i64, String) {
    let (v, f, e) = (mesh.vertices(), mesh.faces().len(), mesh.edges());
    let x = v as i64 - e as i64 + f as i64;
    (
        x,
        format!("eno={x} (nv={v}, nf={f}, ne={e}, g={})", (2 - x) / 2),
    )
}

fn say(p: &mut Process, t: &str) {
    p.put_err(t.as_bytes());
}

/// What a run is asked.
struct Job<'a> {
    o: &'a Options,
    files: &'a Files,
    only: i32,
    threads: usize,
    started: Instant,
}

impl Job<'_> {
    fn crosses(&self, mesh: &Mesh, at: &[Four]) -> bool {
        crossing_faces(mesh, at, self.threads).contains(&true)
    }

    /// The surface to correct: read by its own name alone, no GIFTI file looked for in its place.
    fn given(&self, p: &mut Process, name: &[u8]) -> Result<Option<(Surface, Shape)>, Stop> {
        let kind = names::file_name_type(p, name);
        if kind == format::BINARY
            && let Err(e) = CFile::open_whole(name)
        {
            p.errno = e;
            let why = [b"MRISread(", name, b"): could not open file"].concat();
            p.error_printf(codes::NO_FILE, &why);
            return Ok(None);
        }
        read::read_shape(p, name, true, self.threads)
    }

    fn run(&self, p: &mut Process, command: Vec<u8>) -> Result<i32, Stop> {
        let (o, files) = (self.o, self.files);
        let name = files.surface(p, &o.original, 198);
        p.put_out(&[b"reading input surface ", &name[..], b"...\n"].concat());
        let Some((mut surface, mut s)) = self.given(p, &name)? else {
            let why = b"mris_topo_fixer: could not read input surface ";
            return Err(refuse(p, codes::NO_FILE, &[why, &name]));
        };
        surface.commands.push(command);
        let (x, counts) = counted(&s.mesh);
        say(p, &format!("Before topology correction, {counts}\n"));
        if x == 2 {
            say(
                p,
                "The Euler Number of this surface is 2\nNothing to do\nProgram exiting\n",
            );
            return Ok(0);
        }
        let report = Check::of(&s.mesh);
        say(p, &report.told());
        if !report.is_whole() {
            say(
                p,
                "The original surface is not a valid tessellated manifold!!!\n\nAbort !!!\n",
            );
            return Ok(255);
        }
        say(p, "   The original surface is a valid manifold\n");
        say(p, "   Counting the number of connected components\n");
        let (piece, pieces) = pieces(&s.mesh);
        let mut sphere = None;
        if pieces > 1 {
            say(
                p,
                &format!(
                    "The original surface has more than one component ({pieces} components)!!\n   ->   Extracting the largest component of the initial surface\n"
                ),
            );
            let mut round = self.sphere(p, &surface, 246)?;
            let mut size = vec![0usize; pieces];
            piece.iter().for_each(|&k| size[k as usize] += 1);
            let largest = (0..pieces).fold(0, |b, k| if size[k] > size[b] { k } else { b });
            for s in [&mut surface, &mut round] {
                let kept = alone(s, &piece, largest as u32);
                (s.mesh, s.position, s.face_normal) = (kept.mesh, kept.position, None);
            }
            // (the piece is a new surface: how the whole was made is not written with it)
            surface.commands.clear();
            surface.talairach = None;
            s = Shape::measured(p, &surface, self.threads)?;
            sphere = Some(round);
        } else {
            say(p, "   The original surface has one component\n");
        }
        let mesh = s.mesh.clone();
        if o.uncrossed {
            if self.crosses(&mesh, &s.at) {
                say(p, "The original surface self-intersects!!!\n\nAbort !!!\n");
                return Ok(255);
            }
            say(p, "   The original surface does not self-intersect\n");
        }
        say(p, "\n");
        s.save(p, set::ORIGINAL)?;
        s.average_positions(2);
        if o.uncrossed && self.crosses(&mesh, &s.at) {
            say(
                p,
                "Smoothing led to self-intersection: restoring original vertices\n",
            );
            s.back(p, set::ORIGINAL)?;
        }
        s.save(p, set::ORIGINAL)?;
        surface.position = columns(&s.at);
        let input = files.surface(p, b"input", 290);
        write::mris_write(p, &surface, &input)?;
        say(
            p,
            &format!("The surface has {} loops (X={x})\n\n", (2 - x) / 2),
        );
        let sphere = match sphere {
            Some(s) => s,
            None => self.sphere(p, &surface, 310)?,
        };
        s.place(fours(&sphere.position));
        s.centre_sphere(p)?;
        s.save(p, set::CANONICAL)?;
        say(p, "identify defects...\n");
        let all = self.defects(p, &s)?;
        s.back(p, set::ORIGINAL)?;
        s.save(p, set::CANONICAL)?;
        let volumes = [
            ("brain", "brain volume", 339),
            ("wm", "wm segmentation", 354),
        ];
        let mut read = Vec::new();
        for (name, what, line) in volumes {
            p.put_out(format!("reading {what} from {name}...\n").as_bytes());
            let file = files.volume(p, name, line);
            let Some(m) = p.mri_read_whole(&file)? else {
                let why = format!("mris_topo_fixer: could not read {name} volume from ");
                return Err(refuse(p, codes::NO_FILE, &[why.as_bytes(), &file]));
            };
            read.push(m);
        }
        let mut map = vec![0f32; mesh.vertices()];
        for ((_, d), n) in all.iter().zip(1u16..) {
            for &v in d.vertices.iter().chain(&d.border) {
                map[v as usize] = f32::from(n);
            }
        }
        let file = files.surface(p, b"defects", 381);
        values::write_values(p, &surface, &map, &file)?;
        let work = correct::Work {
            o,
            all: &all,
            only: self.only,
            brain: &read[0],
        };
        let (mesh, at) = correct::correct(p, &work, s)?;
        self.end(p, surface, Arc::new(mesh), at)
    }

    /// The surface at the places its vertices have on the sphere.
    fn sphere(&self, p: &mut Process, surface: &Surface, line: u32) -> Result<Surface, Stop> {
        let file = self.files.surface(p, b"qsphere", line);
        let mut round = surface.clone();
        if positions::read_vertex_positions(p, &mut round, &file)? != 0 {
            let why = b"mris_topo_fixer: could not read original surface ";
            return Err(refuse(p, codes::NO_FILE, &[why, &self.o.original]));
        }
        Ok(round)
    }

    /// The defects, each simply connected, none inside another.
    fn defects(&self, p: &mut Process, s: &Shape) -> Result<Vec<(usize, Defect)>, Stop> {
        let folded = defects::folded(p, &s.mesh, &s.at, self.threads)?;
        say(
            p,
            &format!("{} ambiguous faces found in tessellation\n", folded.faces),
        );
        say(p, "segmenting defects...\n");
        // (what a defect encloses is its own before the next one is looked for)
        let all = defects::segments_and(p, &s.mesh, folded.vertices, |p, d| {
            enclosed::enclose(p, d, &s.mesh, &s.at)
        })?;
        if all.len() > 25_000 {
            p.note(&FS_1544, "more than 25,000 defects, all kept");
        }
        say(p, "analyzing defects for overlaps...\n");
        let all = all.into_iter().enumerate().collect();
        Ok(enclosed::apart(p, s.vertices(), all))
    }

    /// The corrected surface looked at, and written (§6).
    fn end(
        &self,
        p: &mut Process,
        given: Surface,
        mesh: Arc<Mesh>,
        mut at: Vec<Four>,
    ) -> Result<i32, Stop> {
        let o = self.o;
        if o.uncrossed {
            let found = Crossings::of(p, &mesh, &at, None, self.threads)?;
            if found.count() > 0 {
                say(p, "\nThe final surface self-intersects !\n");
                let how = Untangling {
                    fill: None,
                    watched: p.gdiag_no,
                    // (a patch put back: the surface is put together anew)
                    order: if mesh.faces().len() == given.mesh.faces().len() {
                        Order::Read
                    } else {
                        Order::Rebuilt
                    },
                    threads: self.threads,
                };
                how.remove(p, &mesh, &mut at, &found)?;
            } else {
                say(p, "\nThe final surface does not self-intersect !\n");
            }
        }
        let (_, counts) = counted(&mesh);
        say(p, &format!("after topology correction, {counts}\n"));
        let (lines, n) = turned(&mesh);
        say(p, &lines);
        let part = 100.0 * n as f64 / mesh.vertices().max(1) as f64;
        let part = text("%2.3f", part);
        say(
            p,
            &format!("\n{part} % of the vertices ({n} vertices) exhibit an orientation change\n"),
        );
        let mut name = self.files.surface(p, &o.out, 470);
        if o.ascii {
            name.extend(b".asc");
        }
        let out = Surface {
            kind: kind::TRIANGLE,
            real_ras: given.real_ras,
            file_real_ras: given.file_real_ras,
            geometry: given.geometry,
            centre: given.centre,
            ..Surface::new(mesh, columns(&at))
        };
        write::mris_write(p, &out, &name)?;
        let minutes = self.started.elapsed().as_secs_f64() / 60.0;
        let t = format!(
            "\n\ntopology fixing took {} minutes\n",
            text("%2.1f", minutes)
        );
        say(p, &t);
        Ok(0)
    }
}

/// How many edges two faces run through the same way, each counted from both its ends, and FreeSurfer's lines about them.
fn turned(mesh: &Mesh) -> (String, usize) {
    let (mut t, mut n) = (String::new(), 0);
    let faces = mesh.faces();
    for v in 0..mesh.vertices() {
        for &w in mesh.neighbours().of(v) {
            let own = mesh.corners().of(v).iter().map(|c| c.face());
            let mut both = own.filter(|&f| faces[f].contains(&w));
            if let (Some(f), Some(g), None) = (both.next(), both.next(), both.next()) {
                let forth = |f: usize| {
                    (0..3).any(|k| faces[f][k] as usize == v && faces[f][(k + 1) % 3] == w)
                };
                if forth(f) == forth(g) {
                    n += 1;
                    t += &format!(
                        "\ndefective orientation at vertex {v}({w}) with faces {f} and {g}\n"
                    );
                }
            }
        }
    }
    (t, n)
}

/// What a look at a surface's edges and corners found (`specs/freesurfer-surfio.md` §144.4).
#[derive(Clone, Debug, Default)]
struct Check {
    /// The surface's vertices, those of them without a face, its faces, and all vertices' numbers of neighbours.
    vertices: usize,
    alone: usize,
    faces: usize,
    ends: usize,
    border: usize,
    single: usize,
    multiple: usize,
    corners: usize,
}

impl Check {
    fn of(mesh: &Mesh) -> Check {
        let (near, own, faces) = (mesh.neighbours(), mesh.corners(), mesh.faces());
        let mut c = Check {
            vertices: mesh.vertices(),
            faces: faces.len(),
            ..Check::default()
        };
        let (mut around, mut reached) = (Vec::new(), Vec::new());
        for v in 0..mesh.vertices() {
            around.clear();
            around.extend(own.of(v).iter().map(|c| faces[c.face()]));
            c.look(v as u32, near.of(v), &around, &mut reached);
        }
        c
    }

    /// One vertex more: its neighbours and its faces.
    fn look(&mut self, v: u32, near: &[u32], own: &[[u32; 3]], reached: &mut Vec<u32>) {
        self.ends += near.len();
        self.alone += usize::from(own.is_empty());
        self.border += usize::from(near.len() != own.len());
        for w in near {
            match own.iter().filter(|t| t.contains(w)).count() {
                0 | 1 => self.single += 1,
                2 => {}
                _ => self.multiple += 1,
            }
        }
        // the vertices around it, reached from the first over the faces
        reached.clear();
        reached.extend(near.first());
        loop {
            let before = reached.len();
            for t in own {
                if t.iter().any(|w| *w != v && reached.contains(w)) {
                    let more = t.iter().find(|w| **w != v && !reached.contains(w));
                    reached.extend(more);
                }
            }
            if reached.len() == before {
                break;
            }
        }
        self.corners += usize::from(near.iter().any(|w| !reached.contains(w)));
    }

    /// The Euler number of the faces and their vertices.
    fn euler(&self) -> i64 {
        (self.vertices - self.alone) as i64 - (self.ends / 2) as i64 + self.faces as i64
    }

    fn is_whole(&self) -> bool {
        self.border + self.single + self.multiple + self.corners == 0
    }

    fn told(&self) -> String {
        let (n, f, e) = (self.vertices, self.faces, self.ends / 2);
        let x = n as i64 - e as i64 + f as i64;
        format!(
            "Surface Diagnostics:       \n   eno={x} (nv={n}, nf={f}, ne={e})\n   # of border vertices [ #v ~ #f ]     {} \n   # of edges with single face          {} \n   # of edges with more than 2 faces    {} \n   # of corner configurations           {}\n",
            self.border, self.single, self.multiple, self.corners
        )
    }
}
