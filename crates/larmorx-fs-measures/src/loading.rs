// SPDX-License-Identifier: Apache-2.0
//! The files of a run read side by side, what was said of each given in the order that FreeSurfer reads them.

use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::threads::each;
use larmorx_fs_volumes::formats::AnyFormat;

use crate::held::Apart;
use crate::on_surface;

/// The vertices' unit normals.
pub(crate) type Normals = Vec<[f32; 3]>;

/// A file of the run.
enum Read {
    Volume(Option<Box<Mri>>),
    /// A surface and, when they were asked for, its vertices' normals.
    Surface(Option<Box<(Surface, Normals)>>),
    Label(Option<Box<Label>>),
}

/// What a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Volume,
    Surface,
    /// A surface whose sides matter: with its normals.
    Sided,
    Label,
}

struct Job {
    file: Vec<u8>,
    kind: Kind,
    run: Apart,
    read: Option<Result<Read, Stop>>,
}

impl Job {
    fn done(&mut self) {
        let (p, file) = (&mut self.run.process, &self.file);
        self.read = Some(match self.kind {
            Kind::Volume => p
                .read_volume(file, ftype::UNKNOWN, true)
                .map(|m| Read::Volume(m.map(Box::new))),
            Kind::Surface | Kind::Sided => mris_read(p, file, true).and_then(|s| {
                let Some(s) = s else {
                    return Ok(Read::Surface(None));
                };
                let normals = if self.kind == Kind::Sided {
                    on_surface::normals(p, &s, 1)?
                } else {
                    Vec::new()
                };
                Ok(Read::Surface(Some(Box::new((s, normals)))))
            }),
            Kind::Label => on_surface::label_of(p, file).map(|l| Read::Label(l.map(Box::new))),
        });
    }
}

/// The files in FreeSurfer's order: read on several threads at once, or on one each when its turn comes (a run that ends early then reads
/// no more than FreeSurfer).
pub(crate) struct Files(std::vec::IntoIter<Job>);

impl Files {
    pub fn new(p: &Process, files: Vec<(Vec<u8>, Kind)>, threads: usize) -> Files {
        let mut jobs: Vec<Job> = files
            .into_iter()
            .map(|(file, kind)| {
                let mut run = Apart::new(p);
                run.process.set_io_threads(1);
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
        Files(jobs.into_iter())
    }

    /// The next file's name.
    pub fn name(&self) -> Vec<u8> {
        self.0
            .as_slice()
            .first()
            .map_or(Vec::new(), |j| j.file.clone())
    }

    fn next(&mut self, p: &mut Process) -> Result<Read, Stop> {
        let Some(mut job) = self.0.next() else {
            return Err(Stop::Exit(1));
        };
        if job.read.is_none() {
            job.done();
        }
        job.run.join(p, false);
        job.read.unwrap_or(Err(Stop::Exit(1)))
    }

    /// The next file, a volume: none after its reader's message.
    pub fn volume(&mut self, p: &mut Process) -> Result<Option<Mri>, Stop> {
        match self.next(p)? {
            Read::Volume(m) => Ok(m.map(|m| *m)),
            _ => Err(Stop::Exit(1)),
        }
    }

    /// The next file, a surface with its normals.
    pub fn surface(&mut self, p: &mut Process) -> Result<Option<(Surface, Normals)>, Stop> {
        match self.next(p)? {
            Read::Surface(s) => Ok(s.map(|s| *s)),
            _ => Err(Stop::Exit(1)),
        }
    }

    /// The next file, a label.
    pub fn label(&mut self, p: &mut Process) -> Result<Option<Label>, Stop> {
        match self.next(p)? {
            Read::Label(l) => Ok(l.map(|l| *l)),
            _ => Err(Stop::Exit(1)),
        }
    }
}
