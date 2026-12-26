// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2volseg` (`specs/mri_surf2volseg.md`): a segmentation made to agree with the surfaces, its cortex and its white matter given the
//! regions of the surface. recon-all runs it five times a head.
//!
//! FreeSurfer looks at every vertex within some 16 mm of a voxel, and at every vertex of the surface when the nearest one has the voxel on its wrong
//! side. Here the vertices are sorted into small cubes: a voxel sees those of the cubes around it, from the inside out, whichever question is
//! asked, and begins with what its neighbour found. Every voxel is a question of its own: the slices are shared out to the threads.

use larmorx_core::defects::{
    FS_530, FS_1947, FS_1948, FS_1949, FS_1950, FS_1951, FS_1952, FS_1953, FS_1954, FS_2433,
    FS_2434,
};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::{ColorTable, Mri, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::threads::each;
use larmorx_fs_volumes::formats::AnyFormat;

use crate::annotation::{self, Annotation};
use crate::held::{Apart, held};
use crate::on_surface;

mod options;
mod voxels;

use options::{Options, Task, parse};
use voxels::{Counts, Hemisphere, Last, Sheet, Work};

const PROGRAM: &[u8] = b"mri_surf2volseg";
const HELP: &[u8] = include_bytes!("help.txt");
const SIDES: [&str; 2] = ["lh", "rh"];

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    let args = left.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    held(p, |p| run(p, args))
}

fn run(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let subjects = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    if subjects.is_none() {
        p.put_out(b"ERROR: SUBJECTS_DIR not defined in environment\n");
        return Ok(1);
    }
    let mut o = parse(p, args)?;
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };
    if let Some([c, r, s]) = o.voxel {
        p.put_out(format!("Running crs test with {c} {r} {s} 1\n").as_bytes());
    }
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let out = o.out.clone().unwrap_or_default();
    p.put_out(
        &[
            b"SUBJECTS_DIR ",
            &subjects[..],
            b"\noutvol ",
            &out[..],
            b"\n",
        ]
        .concat(),
    );
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    p.put_out(format!("{processors} avail.processors, using {threads}\n").as_bytes());

    let Given {
        segmentation,
        table,
        ribbon,
        sides,
    } = read_all(p, &mut o, threads)?;
    p.put_out(b"Done loading\n");
    p.flush();
    if let Some(m) = &ribbon {
        smaller(p, "ribbon", m, &segmentation)?;
    }
    if let Some(m) = &o.onto {
        smaller(p, "volume of --src", m, &segmentation)?;
    }
    let hemispheres = ready(p, &o, &sides, threads);
    let mut work = Work::new(p, &o, &segmentation, ribbon.as_ref(), hemispheres)?;
    if let Some(at) = o.voxel {
        let lines = work.one(at);
        p.put_out(lines.as_bytes());
        p.put_out(b"Done test\n");
        return Ok(0);
    }
    let onto = o.onto.is_some();
    let (mut m, counts) = label(p, &mut o, &segmentation, &mut work, &sides, threads)?;
    p.put_out(b"\n");
    let Counts {
        changed, checks, ..
    } = counts;
    told(p, &counts);
    let shown = if p.mode().reproduce() { 0 } else { changed };
    if changed != 0 {
        let how = if p.mode().reproduce() {
            "0 printed"
        } else {
            "the voxels whose label changed counted"
        };
        p.note(&FS_1950, how);
    }
    p.put_out(format!("nrelabeled = {shown}\nndotcheck = {checks}\n").as_bytes());
    match o.table.take() {
        Some(own) => m.ct = Some(own),
        // (a volume that is written over keeps its own)
        None if onto => {}
        None => m.ct = table,
    }
    let mut status = 0;
    if p.write_named(&mut m, &out)? != 0 {
        if p.mode().reproduce() {
            p.note(&FS_1948, "status 0");
        } else {
            p.note(&FS_1948, "status 1");
            status = 1;
        }
    }
    p.put_out(b"Starting Surf2VolSeg free\nfree done\n");
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# mri_surf2volseg VmPeak  {peak}\nmri_surf2volseg done\n").as_bytes());
    Ok(status)
}

/// The defects that changed a voxel.
fn told(p: &mut Process, counts: &Counts) {
    let reproduce = p.mode().reproduce();
    for (count, defect, theirs, ours) in [
        (
            counts.other_side,
            &FS_1951,
            "the other hemisphere made unknown",
            "the other hemisphere left as it is",
        ),
        (
            counts.along,
            &FS_1952,
            "FreeSurfer's length",
            "the way's own length",
        ),
        (
            counts.left,
            &FS_1953,
            "the hypointensities made unknown",
            "the hypointensities left",
        ),
    ] {
        if count > 0 {
            p.note(defect, if reproduce { theirs } else { ours });
        }
    }
}

type Normals = Vec<[f32; 3]>;

/// One hemisphere's files, read.
struct Side {
    white: Surface,
    pial: Surface,
    /// Of the white and of the pial surface.
    normals: [Normals; 2],
    mask: Label,
    annotation: Option<Annotation>,
}

struct Given {
    segmentation: Mri,
    /// FreeSurfer's own table of names and colours.
    table: Option<ColorTable>,
    ribbon: Option<Mri>,
    sides: [Option<Side>; 2],
}

/// A file of the run, read beside the others.
enum Read {
    Volume(Option<Mri>),
    /// A surface and its vertices' normals.
    Surface(Option<(Surface, Normals)>),
    Label(Option<Label>),
}

/// What a file is.
#[derive(Clone, Copy)]
enum Kind {
    Volume,
    Surface,
    Label,
}

struct Job {
    file: Vec<u8>,
    /// A surface whose sides matter.
    sided: bool,
    kind: Kind,
    run: Option<Apart>,
    read: Option<Result<Read, Stop>>,
}

impl Job {
    fn done(&mut self) {
        let Some(run) = &mut self.run else {
            return;
        };
        let (p, file) = (&mut run.process, &self.file);
        self.read = Some(match self.kind {
            Kind::Volume => p.read_volume(file, ftype::UNKNOWN, true).map(Read::Volume),
            Kind::Surface => mris_read(p, file, true).and_then(|s| {
                let Some(s) = s else {
                    return Ok(Read::Surface(None));
                };
                let normal = if self.sided {
                    on_surface::normals(p, &s, 1)?
                } else {
                    Vec::new()
                };
                Ok(Read::Surface(Some((s, normal))))
            }),
            Kind::Label => on_surface::label_of(p, file).map(Read::Label),
        });
    }
}

/// The files, read side by side; what was said of each stands after its name, in FreeSurfer's order, up to the first that cannot be read.
fn read_all(p: &mut Process, o: &mut Options, threads: usize) -> Result<Given, Stop> {
    let mut files = vec![(o.segmentation.clone().unwrap_or_default(), Kind::Volume)];
    files.extend(o.ribbon.clone().map(|f| (f, Kind::Volume)));
    for (side, used) in o.sides.iter().zip(o.use_side) {
        if used {
            files.push((side.white.clone().unwrap_or_default(), Kind::Surface));
            files.push((side.pial.clone().unwrap_or_default(), Kind::Surface));
            files.push((side.mask.clone().unwrap_or_default(), Kind::Label));
        }
    }
    let sided = o.task() != Task::Ribbon;
    let mut jobs: Vec<Job> = files
        .into_iter()
        .map(|(file, kind)| {
            let mut run = Apart::new(p);
            run.process.set_io_threads(1);
            let run = Some(run);
            Job {
                file,
                sided,
                kind,
                run,
                read: None,
            }
        })
        .collect();
    if threads > 1 {
        each(threads, jobs.iter_mut().collect(), Job::done);
    }
    let mut jobs = jobs.into_iter();
    let mut next = |p: &mut Process| -> Result<Read, Stop> {
        let Some(mut job) = jobs.next() else {
            return Err(Stop::Exit(1));
        };
        p.put_out(&[b"Loading ", &job.file[..], b"\n"].concat());
        p.flush();
        if job.read.is_none() {
            job.done();
        }
        if let Some(run) = job.run.take() {
            run.join(p, false);
        }
        job.read.unwrap_or(Err(Stop::Exit(1)))
    };
    let Read::Volume(segmentation) = next(p)? else {
        return Err(Stop::Exit(1));
    };
    let Some(segmentation) = segmentation else {
        if o.onto.is_none() {
            p.note(
                &FS_1947,
                if p.mode().reproduce() {
                    "FreeSurfer's crash"
                } else {
                    "status 1"
                },
            );
            if p.mode().reproduce() {
                return Err(Stop::Exit(139));
            }
        }
        return Err(Stop::Exit(1));
    };
    let mut table = None;
    if o.onto.is_none() {
        table = p.ctab_read_default();
        if table.is_none() && p.mode().reproduce() {
            // (FS-416, named by the reader)
            return Err(Stop::Exit(139));
        }
    }
    let mut ribbon = None;
    if o.ribbon.is_some() {
        let Read::Volume(Some(m)) = next(p)? else {
            return Err(Stop::Exit(1));
        };
        ribbon = Some(m);
    }
    let mut sides = [None, None];
    for k in 0..2 {
        if !o.use_side[k] {
            continue;
        }
        let mut surface = |p: &mut Process| match next(p)? {
            Read::Surface(Some(s)) => Ok(s),
            _ => Err(Stop::Exit(1)),
        };
        let ((white, inner), (pial, outer)) = (surface(p)?, surface(p)?);
        let normals = [inner, outer];
        let Read::Label(Some(mask)) = next(p)? else {
            return Err(Stop::Exit(1));
        };
        beyond(p, SIDES[k], &white, &pial, &mask)?;
        if o.rip {
            let n = white.position.len();
            let left = n - marks(&mask, n).into_iter().filter(|&m| m).count();
            let side = SIDES[k];
            p.put_out(
                format!("Ripping {side} vertices labeled not in {side}.cortex.label\n").as_bytes(),
            );
            p.put_out(format!("  ripped {left} vertices from {side} hemi\n").as_bytes());
        }
        let mut annotation = None;
        if let Some(file) = &o.sides[k].annotation {
            p.put_out(&[b"Loading ", &file[..], b"\n"].concat());
            p.flush();
            for (s, name) in [(&white, "white"), (&pial, "pial")] {
                annotation = annotation::read(p, s, file)?;
                if annotation.is_none() {
                    let t = format!("ERROR: MRISreadAnnotation() {name} failed ");
                    p.put_out(&[t.as_bytes(), &file[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            }
        }
        sides[k] = Some(Side {
            white,
            pial,
            normals,
            mask,
            annotation,
        });
    }
    Ok(Given {
        segmentation,
        table,
        ribbon,
        sides,
    })
}

/// A label with a vertex that the surface does not have, and surfaces of different numbers of vertices.
fn beyond(
    p: &mut Process,
    side: &str,
    white: &Surface,
    pial: &Surface,
    mask: &Label,
) -> Result<(), Stop> {
    let [n, m] = [white, pial].map(|s| s.position.len());
    let theirs = p.mode().reproduce();
    if n != m {
        p.note(
            &FS_1949,
            if theirs {
                "what lies outside left out"
            } else {
                "an error"
            },
        );
        if !theirs {
            let t =
                format!("ERROR: the {side} white surface has {n} vertices, the pial surface {m}\n");
            p.put_err(t.as_bytes());
            return Err(Stop::Exit(1));
        }
    }
    let outside = |v: i32| usize::try_from(v).map_or(true, |v| v >= n);
    if let Some(q) = mask.points().iter().find(|q| outside(q.vno)) {
        p.note(
            &FS_2433,
            if theirs {
                "FreeSurfer's crash"
            } else {
                "an error"
            },
        );
        if theirs {
            return Err(Stop::Exit(139));
        }
        let t = format!(
            "ERROR: the {side} cortex mask has a point at vertex {}, the surface {n} vertices\n",
            q.vno
        );
        p.put_err(t.as_bytes());
        return Err(Stop::Exit(1));
    }
    Ok(())
}

/// The ribbon, or the volume written over, smaller than the segmentation.
fn smaller(p: &mut Process, what: &str, m: &Mri, segmentation: &Mri) -> Result<(), Stop> {
    let dims = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    let (own, all) = (dims(m), dims(segmentation));
    if (0..3).all(|k| own[k] >= all[k]) {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1949, "what lies outside taken as 0 or left out");
        return Ok(());
    }
    p.note(&FS_1949, "an error");
    let t = format!("ERROR: the {what} has {own:?} voxels, the segmentation {all:?}\n");
    p.put_err(t.as_bytes());
    Err(Stop::Exit(1))
}

/// The label's vertices among `n`.
fn marks(label: &Label, n: usize) -> Vec<bool> {
    let mut marks = vec![false; n];
    for q in label.points() {
        if let Some(m) = usize::try_from(q.vno).ok().and_then(|v| marks.get_mut(v)) {
            *m = true;
        }
    }
    marks
}

/// The surfaces ready to be asked: their vertices sorted, their normals where a side matters, the regions by their number.
fn ready<'a>(
    p: &mut Process,
    o: &Options,
    sides: &'a [Option<Side>; 2],
    threads: usize,
) -> [Option<Hemisphere<'a>>; 2] {
    let white_alone = o.task() == Task::White;
    let marked: Vec<Vec<bool>> = sides
        .iter()
        .map(|s| {
            s.as_ref()
                .map_or(Vec::new(), |s| marks(&s.mask, s.white.position.len()))
        })
        .collect();
    let mut sheets = [const { None }; 4];
    let jobs = sheets.iter_mut().enumerate().collect();
    each(threads, jobs, |(k, to): (usize, &mut Option<Sheet<'a>>)| {
        let (Some(side), pial) = (&sides[k / 2], k % 2 == 1) else {
            return;
        };
        if pial && white_alone {
            return;
        }
        let s = if pial { &side.pial } else { &side.white };
        let kept = |v: usize| !o.rip || marked[k / 2].get(v) == Some(&true);
        *to = Some(Sheet::new(s, kept, &side.normals[k % 2]));
    });
    let mut out = [None, None];
    let mut marked = marked.into_iter();
    let mut sheets = sheets.into_iter();
    for (k, side) in sides.iter().enumerate() {
        let (Some(white), pial, Some(marked)) = (sheets.next(), sheets.next(), marked.next())
        else {
            continue;
        };
        let (Some(side), Some(white)) = (side, white) else {
            continue;
        };
        let place = match &side.annotation {
            Some(a) if a.table.is_some() => places(p, a),
            _ => Vec::new(),
        };
        out[k] = Some(Hemisphere {
            white,
            pial: pial.flatten(),
            marked,
            place,
            code: side.annotation.as_ref().map_or(&[], |a| &a.of),
            vertices: side.white.position.len(),
            neighbours: side.white.mesh.neighbours(),
            offset: o.sides[k].offset,
        });
    }
    out
}

/// Each vertex's region by its place in the annotation's colour table (in FreeSurfer's own without one), -1 for a colour that is not there.
fn places(p: &mut Process, a: &Annotation) -> Vec<i32> {
    let mut last = None;
    a.of.iter()
        .map(|&region| match last {
            Some((of, place)) if of == region => place,
            _ => {
                let place = match &a.table {
                    Some(t) => larmorx_fs_core::labels::ctabops::find_annotation(t, region),
                    None => p.annotation_to_index(region),
                };
                last = Some((region, place));
                place
            }
        })
        .collect()
}

/// The numbers of the columns `from..to` as they are begun.
fn columns(p: &mut Process, from: usize, to: usize) {
    for c in from..to {
        p.put_out(format!("{c:3} ").as_bytes());
        if c % 20 == 19 {
            p.put_out(b"\n");
        }
    }
}

/// Every voxel labelled: the volume and what was counted.
fn label(
    p: &mut Process,
    o: &mut Options,
    segmentation: &Mri,
    work: &mut Work,
    sides: &[Option<Side>; 2],
    threads: usize,
) -> Result<(Mri, Counts), Stop> {
    let g = &segmentation.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let (mut begun, mut unread) = (0, false);
    if sides
        .iter()
        .flatten()
        .any(|s| s.annotation.as_ref().is_some_and(|a| a.table.is_none()))
    {
        // FreeSurfer reads its own table at the first vertex that is asked for its region
        if let Some(c) = work.first_asked() {
            begun = c + 1;
            columns(p, 0, begun);
            if p.read_annotation_table() != 0 {
                if !p.mode().reproduce() {
                    p.note(&FS_2434, "an error");
                    p.put_err(
                        b"ERROR: an annotation without a colour table needs FreeSurfer's own\n",
                    );
                    return Err(Stop::Exit(1));
                }
                p.note(
                    &FS_2434,
                    "every region unknown, a message for every colour looked up",
                );
                unread = true;
            }
            for (k, s) in sides.iter().enumerate() {
                if let Some(a) = s.as_ref().and_then(|s| s.annotation.as_ref()) {
                    let place = if unread {
                        vec![-1; a.of.len()]
                    } else {
                        places(p, a)
                    };
                    work.name(k, place);
                }
            }
        }
    }
    let mut voxels = vec![0u8; w * h * d * 4];
    let labels = voxels.as_chunks_mut::<4>().0;
    let mut counts = vec![Counts::default(); d.max(1)];
    if o.debug {
        p.note(&FS_1954, "nan and 0");
        let mut last = Last::default();
        for c in 0..w {
            if c >= begun {
                columns(p, c, c + 1);
            }
            let mut lines = String::new();
            for r in 0..h {
                for s in 0..d {
                    let label = work.told([c, r, s], &mut counts[0], &mut last, &mut lines);
                    labels[(s * h + r) * w + c] = label.to_le_bytes();
                }
            }
            p.put_out(lines.as_bytes());
        }
    } else {
        columns(p, begun, w);
        let work = &*work;
        let jobs = labels
            .chunks_mut((w * h).max(1))
            .zip(&mut counts)
            .enumerate()
            .collect();
        each(threads, jobs, |(s, (plane, count))| {
            *count = work.slice(s, plane);
        });
    }
    let counts = counts.into_iter().fold(Counts::default(), |a, b| a + b);
    if o.hops < 1 && counts.lookups > 0 {
        if p.mode().reproduce() {
            p.note(&FS_530, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_530, "no vertex around looked at");
    }
    if unread {
        for _ in 1..counts.lookups {
            p.read_annotation_table();
        }
    }
    let Some(mut m) = o.onto.take() else {
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
        p.mri_copy_header(segmentation, Some(&mut m))?;
        m.voxels = Some(voxels);
        return Ok((m, counts));
    };
    let to = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    let mut row = vec![0; w];
    for s in 0..d {
        for r in 0..h {
            work.row(r, s, &mut row);
            for (c, &own) in row.iter().enumerate() {
                let label = i32::from_le_bytes(labels[(s * h + r) * w + c]);
                let inside = c < to[0] && r < to[1] && s < to[2];
                if label != own && inside {
                    p.mri_set_vox_val(&mut m, c as i32, r as i32, s as i32, 0, label as f32, 0)?;
                }
            }
        }
    }
    Ok((m, counts))
}
