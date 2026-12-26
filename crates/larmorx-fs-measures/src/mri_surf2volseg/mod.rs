// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2volseg` (`specs/mri_surf2volseg.md`): a segmentation made to agree with the surfaces, its cortex and its white matter given the
//! regions of the surface. recon-all runs it five times a head.
//!
//! FreeSurfer looks at every vertex within some 16 mm of a voxel, and at every vertex of the surface when the nearest one has the voxel on its wrong
//! side. Here the vertices are sorted into small cubes: a voxel sees those of the cubes around it, from the inside out, whichever question is
//! asked, and begins with what its neighbour found. Every voxel is a question of its own: the slices are shared out to the threads.

use larmorx_core::defects::{FS_530, FS_1947, FS_1948, FS_1949, FS_1950};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;
use larmorx_fs_surf::{Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::annotation::{self, Annotation};
use crate::held::{Apart, held};
use crate::on_surface;

mod options;
mod voxels;

use options::{Options, Task, parse};
use voxels::{Hemisphere, Sheet, Work};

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
        ribbon,
        sides,
    } = read_all(p, &o, threads)?;
    p.put_out(b"Done loading\n");
    let hemispheres = ready(p, &o, &sides)?;
    let Some(segmentation) = segmentation else {
        // (FreeSurfer goes on without it)
        p.note(&FS_1947, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    };
    let table = match &o.table {
        Some(file) => p.ctab_read_ascii(file),
        None => p.ctab_read_default(),
    };
    let work = Work::new(p, &o, &segmentation, ribbon.as_ref(), hemispheres)?;
    if let Some(at) = o.voxel {
        let lines = work.one(at);
        p.put_out(&lines);
        p.put_out(b"Done test\n");
        return Ok(0);
    }
    let (mut m, changed, checks) = label(p, &mut o, &segmentation, &work, threads)?;
    p.put_out(b"\n");
    let told = if p.mode().reproduce() { 0 } else { changed };
    if changed != told || (changed > 0 && !p.mode().reproduce()) {
        p.note(
            &FS_1950,
            if p.mode().reproduce() {
                "0 printed"
            } else {
                "the voxels whose label changed counted"
            },
        );
    }
    p.put_out(format!("nrelabeled = {told}\nndotcheck = {checks}\n").as_bytes());
    m.ct = table;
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

/// One hemisphere's files, read.
struct Side {
    white: Surface,
    pial: Surface,
    mask: Label,
    annotation: Option<Annotation>,
}

struct Given {
    segmentation: Option<Mri>,
    ribbon: Option<Mri>,
    sides: [Option<Side>; 2],
}

/// A file of the run, read beside the others.
enum Read {
    Volume(Option<Mri>),
    Surface(Option<Surface>),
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
            Kind::Surface => read::mris_read(p, file, true).map(Read::Surface),
            Kind::Label => p.label_read(None, file).map(Read::Label),
        });
    }
}

/// The files, read side by side; what was said of each stands after its name, in FreeSurfer's order, up to the first that cannot be read.
fn read_all(p: &mut Process, o: &Options, threads: usize) -> Result<Given, Stop> {
    let mut files = vec![(o.segmentation.clone().unwrap_or_default(), Kind::Volume)];
    files.extend(o.ribbon.clone().map(|f| (f, Kind::Volume)));
    for (side, used) in o.sides.iter().zip(o.use_side) {
        if used {
            files.push((side.white.clone().unwrap_or_default(), Kind::Surface));
            files.push((side.pial.clone().unwrap_or_default(), Kind::Surface));
            files.push((side.mask.clone().unwrap_or_default(), Kind::Label));
        }
    }
    let mut jobs: Vec<Job> = files
        .into_iter()
        .map(|(file, kind)| {
            let mut run = Apart::new(p);
            run.process.set_io_threads(1);
            let run = Some(run);
            Job {
                file,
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
    if segmentation.is_none() && (o.onto.is_some() || !p.mode().reproduce()) {
        if o.onto.is_none() {
            p.note(&FS_1947, "status 1");
        }
        return Err(Stop::Exit(1));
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
        let (white, pial) = (surface(p)?, surface(p)?);
        let Read::Label(Some(mask)) = next(p)? else {
            return Err(Stop::Exit(1));
        };
        if o.rip {
            let n = white.position.len();
            let left = n - marks(&mask, n).into_iter().filter(|&m| m).count();
            let file = o.sides[k].mask.clone().unwrap_or_default();
            let side = SIDES[k];
            p.put_out(format!("Ripping {side} vertices labeled not in ").as_bytes());
            p.put_out(&[&file[..], b"\n"].concat());
            p.put_out(format!("  ripped {left} vertices from {side} hemi\n").as_bytes());
        }
        let mut annotation = None;
        if let Some(file) = &o.sides[k].annotation {
            p.put_out(&[b"Loading ", &file[..], b"\n"].concat());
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
            mask,
            annotation,
        });
    }
    Ok(Given {
        segmentation,
        ribbon,
        sides,
    })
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
) -> Result<[Option<Hemisphere<'a>>; 2], Stop> {
    let mut out = [None, None];
    let task = o.task();
    for (k, side) in sides.iter().enumerate() {
        let Some(side) = side else {
            continue;
        };
        let n = side.white.position.len();
        let marked = marks(&side.mask, n);
        let sheet = |p: &mut Process, s: &'a Surface| -> Result<Sheet<'a>, Stop> {
            let normal = if task == Task::Ribbon {
                Vec::new()
            } else {
                on_surface::normals(p, s)?
            };
            let kept = |v: usize| !o.rip || marked.get(v).copied().unwrap_or(false);
            Ok(Sheet::new(s, kept, normal))
        };
        let white = sheet(p, &side.white)?;
        let pial = if task == Task::White {
            None
        } else {
            Some(sheet(p, &side.pial)?)
        };
        let place = match &side.annotation {
            Some(a) => places(p, a),
            None => Vec::new(),
        };
        out[k] = Some(Hemisphere {
            white,
            pial,
            marked,
            place,
            code: side
                .annotation
                .as_ref()
                .map_or(Vec::new(), |a| a.of.clone()),
            neighbours: side.white.mesh.neighbours(),
            offset: o.sides[k].offset,
        });
    }
    Ok(out)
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

/// Every voxel labelled: the volume, how many labels changed, and the second looks for their sake.
fn label(
    p: &mut Process,
    o: &mut Options,
    segmentation: &Mri,
    work: &Work,
    threads: usize,
) -> Result<(Mri, u64, u64), Stop> {
    let _ = (&FS_530, &FS_1949);
    let g = &segmentation.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let columns = |p: &mut Process| {
        for c in 0..w {
            p.put_out(format!("{c:3} ").as_bytes());
            if c % 20 == 19 {
                p.put_out(b"\n");
            }
        }
    };
    let mut voxels = vec![0u8; w * h * d * 4];
    let labels = voxels.as_chunks_mut::<4>().0;
    let mut counts = vec![[0u64; 2]; d];
    if o.debug {
        for c in 0..w {
            p.put_out(format!("{c:3} ").as_bytes());
            if c % 20 == 19 {
                p.put_out(b"\n");
            }
            let mut lines = Vec::new();
            for r in 0..h {
                for s in 0..d {
                    let (label, own, checks) = work.told([c, r, s], &mut lines);
                    labels[(s * h + r) * w + c] = label.to_le_bytes();
                    if label != own {
                        counts[s][0] += 1;
                        counts[s][1] += u64::from(checks);
                    }
                }
            }
            p.put_out(&lines);
        }
    } else {
        columns(p);
        let jobs = labels
            .chunks_mut((w * h).max(1))
            .zip(&mut counts)
            .enumerate()
            .collect();
        each(threads, jobs, |(s, (plane, count))| {
            *count = work.slice(s, plane);
        });
    }
    let [changed, checks] = counts
        .into_iter()
        .fold([0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
    let Some(mut m) = o.onto.take() else {
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
        p.mri_copy_header(segmentation, Some(&mut m))?;
        m.voxels = Some(voxels);
        return Ok((m, changed, checks));
    };
    let mut row = vec![0; w];
    for s in 0..d {
        for r in 0..h {
            work.row(r, s, &mut row);
            for (c, &own) in row.iter().enumerate() {
                let label = i32::from_le_bytes(labels[(s * h + r) * w + c]);
                if label != own {
                    p.mri_set_vox_val(&mut m, c as i32, r as i32, s as i32, 0, label as f32, 0)?;
                }
            }
        }
    }
    Ok((m, changed, checks))
}
