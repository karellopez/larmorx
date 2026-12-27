// SPDX-License-Identifier: Apache-2.0
//! `mris_anatomical_stats` (`specs/mris_anatomical_stats.md`): the cortex measured region by region: vertices, area, volume, thickness
//! and curvatures, for the regions of an annotation, a label, or the whole hemisphere.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use larmorx_core::defects::{FS_1636, FS_1637, FS_1639, FS_1640, FS_1641, FS_1642};
use larmorx_fs_atlas::cortex::files::Annotation;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::labels::ctabops::find_annotation;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::Ask;
use larmorx_fs_surf::shape::{Four, Shape, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Surface, brain, names, positions, read, values};

mod measures;
mod options;
mod parts;
mod table;

use crate::mris_curvature::{average, text};
use crate::mris_sphere::options::too_long;
use measures::{Cortex, Measures, measure};
use options::{Options, parse, shown};

const PROGRAM: &str = "mris_anatomical_stats";
const HELP: &[u8] = include_bytes!("help.txt");
/// The scale of the estimated intracranial volume.
const INTRACRANIAL: f64 = 1948.106;
/// The structures of an annotation that are no cortex.
const LEFT_OUT: [&[u8]; 4] = [b"corpuscallosum", b"unknown", b"Medial_wall", b"Unknown"];
/// The lines about the columns (`-b`).
const LEGEND: &[u8] = b"\ntable columns are:\n    number of vertices\n    total surface area (mm^2)\n    total gray matter volume (mm^3)\n    average cortical thickness +- standard deviation (mm)\n    integrated rectified mean curvature\n    integrated rectified Gaussian curvature\n    folding index\n    intrinsic curvature index\n    structure name\n\n";

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, words) = parse(p, left.get(1..).unwrap_or_default())?;
    let subjects = o.subjects.clone();
    let subjects = subjects.or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
    let Some(subjects) = subjects else {
        let t = b"mris_anatomical_stats: SUBJECTS_DIR not defined in environment.\n";
        p.error_exit(codes::BAD_PARM, t)?;
        return Ok(252);
    };
    if o.subjects.is_none() && subjects.len() >= options::ROOM {
        too_long(p, &FS_1640)?;
    }
    let run = Run {
        o: &o,
        argv,
        folder: [&subjects[..], b"/", &words[0]].concat(),
        subjects,
        subject: &words[0],
        side: &words[1],
        surface: words.get(2).map_or(b"white", |w| &w[..]),
        threads: p.io_threads().max(1),
        started,
    };
    team(run.threads, || run.all(p))
}

/// Standard output kept back: what FreeSurfer had not written out yet when it aborts is lost.
#[derive(Clone, Default)]
struct Held(Arc<Mutex<Vec<u8>>>);

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A run: its options and names.
struct Run<'a> {
    o: &'a Options,
    argv: &'a [Vec<u8>],
    subjects: Vec<u8>,
    /// The subject's folder.
    folder: Vec<u8>,
    subject: &'a [u8],
    side: &'a [u8],
    surface: &'a [u8],
    threads: usize,
    started: Instant,
}

/// The structures: each vertex's, below 0 for none, and their names (none for one that is not reported).
struct Structures {
    of: Vec<i32>,
    names: Vec<Option<Vec<u8>>>,
    /// The vertices whose number in an annotation is above 0, whether its table has that colour or not.
    named: Option<Vec<bool>>,
    /// The file they were read from.
    found: Option<Vec<u8>>,
}

/// The end after a message.
fn end(p: &mut Process, code: i32, parts: &[&[u8]]) -> Stop {
    let t = [&[PROGRAM.as_bytes(), b": "], parts].concat().concat();
    match p.error_exit(code, &t) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(1),
    }
}

impl Run<'_> {
    /// `<folder>/<kind>/<hemi>.<name>`, cut where FreeSurfer cuts it.
    fn named(&self, p: &mut Process, kind: &str, name: &[u8], line: u32) -> Vec<u8> {
        let file = [
            &self.folder[..],
            b"/",
            kind.as_bytes(),
            b"/",
            self.side,
            b".",
            name,
        ]
        .concat();
        names::cut(p, file, "main", line)
    }

    fn seconds(&self) -> String {
        let ms = self.started.elapsed().as_millis() as f64;
        text("%g", ms / 1000.0)
    }

    fn all(&self, p: &mut Process) -> Result<i32, Stop> {
        // (a folder FreeSurfer makes the name of and does not read)
        names::cut(p, [&self.folder[..], b"/mri/wm"].concat(), "main", 183);
        let file = self.named(p, "surf", self.surface, 202);
        p.put_err(&[b"reading input surface ", &file[..], b"...\n"].concat());
        let Some(surface) = read::mris_read(p, &file, true)? else {
            return Err(end(
                p,
                codes::NO_FILE,
                &[b"could not read surface file ", &file],
            ));
        };
        if surface.group_vertex_area.is_some() {
            let t = [
                b"\nERROR: subject ",
                self.subject,
                b" is an average subject. mris_anatomical_stats\ncannot currently be used with an average subject. \n\n",
            ];
            p.put_out(&t.concat());
            return Ok(1);
        }
        p.put_out(format!("Time {}\n", self.seconds()).as_bytes());
        p.flush();
        if !(p.mode().reproduce() && self.o.log.is_some()) {
            return self.rest(p, &surface, &file);
        }
        let held = Held::default();
        let out = p.swap_out(Box::new(held.clone()));
        let done = self.rest(p, &surface, &file);
        p.swap_out(out);
        if !matches!(done, Err(Stop::Exit(134))) {
            p.put_out(&held.0.lock().expect("the text"));
        }
        done
    }

    /// What comes after the surface is read.
    fn rest(&self, p: &mut Process, surface: &Surface, file: &[u8]) -> Result<i32, Stop> {
        let o = self.o;
        let n = surface.mesh.vertices();
        let mut s = Shape::with_neighbours(surface, 2, self.threads);
        s.measure_but_distances(p)?;
        let volumes = if o.prisms {
            match self.volumes(p, &s)? {
                Some(v) => Some(v),
                None => return Ok(1),
            }
        } else {
            None
        };
        let mut sides = Vec::new();
        for (what, name, line) in [("pial", &o.pial, 262), ("white", &o.white, 271)] {
            let name = self.named(p, "surf", shown(name), line);
            let t = format!("reading input {what} surface ");
            p.put_err(&[t.as_bytes(), &name[..], b"...\n"].concat());
            let mut other = surface.clone();
            if positions::read_vertex_positions(p, &mut other, &name)? != 0 {
                let parts = [b"could not read surface file ", &name[..]];
                return Err(end(p, codes::NO_FILE, &parts));
            }
            if !o.prisms {
                let mut there = Shape::bare(s.mesh.clone(), fours(&other.position));
                there.threads = self.threads;
                sides.push(there.measure_face_areas());
            }
        }
        let thickness = self.thickness(p, surface, &s)?;
        // (over two rings, though the surface has one in use)
        let near = |v: usize| s.rings.within(v, 2);
        let bends = s.curvatures_over(p, &near, Ask::default())?;
        let (mut structures, mut late) = (None, false);
        if let Some(name) = &o.annotation {
            let (found, unwritten) = self.annotation(p, surface, name)?;
            (structures, late) = (Some(found), unwritten);
        }
        self.histogram(p)?;
        let mut log = None;
        if let Some(name) = &o.log {
            let mut open = std::fs::File::options();
            let Ok(f) = open.append(true).create(true).open(path_of(name)) else {
                return Err(end(p, codes::NO_FILE, &[b"could not open log file ", name]));
            };
            log = Some(f);
        }
        if let Some(name) = &o.label {
            let named = structures.and_then(|s: Structures| s.named);
            let Some(found) = self.label(p, name, n, named)? else {
                return Ok(1);
            };
            structures = Some(found);
        }
        let structures = structures.unwrap_or_else(|| Structures {
            of: vec![0; n],
            names: vec![Some(file.to_vec())],
            named: None,
            found: None,
        });
        if o.tabular {
            p.put_out(LEGEND);
        }
        let mut table = None;
        let (mut vertices, mut area) = (0, 0f32);
        if let Some(name) = &o.table {
            let f;
            (f, vertices, area) =
                self.begin(p, [name, file], surface, &s, &thickness, &structures)?;
            table = Some((f, Vec::new()));
        }
        let [outer, inner] = [0, 1].map(|k| sides.get(k).map_or(&[][..], |v: &Vec<f32>| v));
        let cortex = Cortex {
            shape: &s,
            bends: &bends,
            thickness: &thickness,
            volumes: volumes.as_deref(),
            sides: [inner, outer],
            range: self.range(p),
        };
        let all = measure(&cortex, &structures.of, structures.names.len());
        let mut told = 0;
        let (mut sum, mut sum_area) = (0, 0f32);
        for (m, name) in all.iter().zip(&structures.names) {
            let Some(name) = name.as_ref().filter(|_| m.vertices > 0) else {
                continue;
            };
            sum += m.vertices;
            sum_area += m.area as f32;
            told += 1;
            self.tell(p, m, name);
            if let Some((_, rows)) = &mut table {
                let last = names::last_part(name);
                let pad = vec![b' '; 40usize.saturating_sub(last.len())];
                let row = table::row(m);
                rows.extend([last, &pad, b"  ", row.as_bytes(), b"\n"].concat());
            }
            if let Some(f) = &mut log {
                if told == 2 && p.mode().reproduce() {
                    p.note(&FS_1637, "FreeSurfer's abort");
                    if let Some((f, rows)) = &mut table {
                        let _ = f.write_all(rows);
                    }
                    p.put_err(b"free(): double free detected in tcache 2\n");
                    return Err(Stop::Exit(134));
                }
                if told == 2 {
                    p.note(
                        &FS_1637,
                        "a line for every structure (FreeSurfer writes to a log it has closed)",
                    );
                }
                let _ = f.write_all(&self.logged(m));
            }
        }
        if let Some((f, rows)) = &mut table {
            let _ = f.write_all(rows);
        }
        if let Some(name) = &o.histogram {
            p.put_err(
                &[
                    b"plotting gray matter histogram to file ",
                    &name[..],
                    b"...\n",
                ]
                .concat(),
            );
            let _ = std::fs::File::create(path_of(name));
        }
        if o.check && !check(p, [sum, vertices], [sum_area, area]) {
            return Ok(1);
        }
        p.put_out(format!("exec_time_sec {}\n{PROGRAM} done\n", self.seconds()).as_bytes());
        if late {
            if p.mode().reproduce() {
                p.note(&FS_1642, "status 0 all the same");
                return Ok(0);
            }
            p.note(
                &FS_1642,
                "status 1: the colour table could not be written (FreeSurfer ends with 0)",
            );
            return Ok(1);
        }
        Ok(0)
    }
}

/// The structures' sums beside the cortex's numbers; whether they agree.
fn check(p: &mut Process, [sum, vertices]: [usize; 2], [sum_area, area]: [f32; 2]) -> bool {
    if sum != vertices {
        p.put_out(
            format!(
                "ERROR: cross-check failed! dofs_total={sum} != num_cortex_vertices={vertices}\n"
            )
            .as_bytes(),
        );
        return false;
    }
    let [a, b] = [sum_area, area].map(|a| a as i32);
    if (a - b).abs() > 1 {
        p.put_out(
            format!("ERROR: cross-check failed! areas_total={a} != total_cortex_area={b}\n")
                .as_bytes(),
        );
        return false;
    }
    p.put_out(b"INFO: cross-check passed\n");
    true
}
