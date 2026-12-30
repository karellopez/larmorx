// SPDX-License-Identifier: Apache-2.0
//! The files read while the surface is made ready: taking a compressed file apart is work for one thread, and the surface leaves the
//! others idle for longer than that. What a reader has to say is said in its place: a file about which it says anything at all is read
//! again there.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::{Surface, read};

/// Only whether anything was written.
struct Said(Arc<AtomicBool>);

impl Write for Said {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.store(true, Relaxed);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A volume, and the reader's `errno`.
type Read = Mutex<Option<(Mri, i32)>>;

/// A surface with its normals and areas, and the reader's `errno`.
type Beside = Mutex<Option<(Surface, Shape, i32)>>;

/// Files and what they hold.
pub(crate) struct Early<'a> {
    env: Environment,
    mode: UpstreamDefects,
    diagnostics: (u64, i32),
    files: Vec<(&'a [u8], OnceLock<Read>)>,
    surface: Option<(&'a [u8], OnceLock<Beside>)>,
}

impl<'a> Early<'a> {
    /// Those of the volumes `names` that are FreeSurfer's own files, compressed, and a surface.
    pub fn new(
        p: &Process,
        names: impl Iterator<Item = &'a Vec<u8>>,
        surface: Option<&'a Vec<u8>>,
    ) -> Early<'a> {
        let names = names.filter(|n| n.ends_with(b".mgz"));
        Early {
            env: p.env.clone(),
            mode: p.mode(),
            diagnostics: (p.gdiag, p.gdiag_no),
            files: names.map(|n| (&n[..], OnceLock::new())).collect(),
            surface: surface.map(|n| (&n[..], OnceLock::new())),
        }
    }

    /// The reading of each file, for other threads.
    pub fn work(&self) -> Vec<Box<dyn FnOnce() + Send + '_>> {
        let all = self.files.iter().map(|(name, read)| {
            let work = move || {
                read.get_or_init(|| Mutex::new(self.read(name)));
            };
            Box::new(work) as Box<dyn FnOnce() + Send + '_>
        });
        let beside = self.surface.iter().map(|(name, read)| {
            let work = move || {
                read.get_or_init(|| Mutex::new(self.read_surface(name)));
            };
            Box::new(work) as Box<dyn FnOnce() + Send + '_>
        });
        all.chain(beside).collect()
    }

    /// What `read` gives of a run of its own, if that has nothing to say.
    fn quietly<T>(
        &self,
        read: impl FnOnce(&mut Process) -> Result<Option<T>, Stop>,
    ) -> Option<(T, i32)> {
        let said = Arc::new(AtomicBool::new(false));
        let to = || Box::new(Said(said.clone()));
        let mut p = Process::new(self.env.clone(), self.mode, to(), to());
        (p.gdiag, p.gdiag_no) = self.diagnostics;
        let made = read(&mut p).ok().flatten()?;
        (!said.load(Relaxed) && p.notices().is_empty()).then_some((made, p.errno))
    }

    fn read(&self, name: &[u8]) -> Option<(Mri, i32)> {
        self.quietly(|p| crate::volumes::read_whole(p, name))
    }

    fn read_surface(&self, name: &[u8]) -> Option<(Surface, Shape, i32)> {
        let ((surface, shape), errno) = self.quietly(|p| {
            let Some(surface) = read::mris_read(p, name, true)? else {
                return Ok(None);
            };
            let shape = measured(p, &surface, 1)?;
            Ok(Some((surface, shape)))
        })?;
        Some((surface, shape, errno))
    }

    /// `MRIread(name)`: what another thread has read or is reading, else read now.
    pub fn volume(&self, p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
        let file = self.files.iter().find(|(n, _)| *n == name);
        let read = file.and_then(|(_, read)| {
            // (nobody has begun: read here)
            let read = read.get_or_init(|| Mutex::new(None));
            read.lock().unwrap_or_else(PoisonError::into_inner).take()
        });
        let Some((m, errno)) = read else {
            return crate::volumes::read_whole(p, name);
        };
        p.errno = errno;
        Ok(Some(m))
    }

    /// `MRISread(name)`; with its shape measured, where another thread has done it.
    pub fn surface(
        &self,
        p: &mut Process,
        name: &[u8],
        threads: usize,
    ) -> Result<Option<(Surface, Option<Shape>)>, Stop> {
        let file = self.surface.as_ref().filter(|(n, _)| *n == name);
        let read = file.and_then(|(_, read)| {
            let read = read.get_or_init(|| Mutex::new(None));
            read.lock().unwrap_or_else(PoisonError::into_inner).take()
        });
        if let Some((surface, mut shape, errno)) = read {
            shape.threads = threads;
            p.errno = errno;
            return Ok(Some((surface, Some(shape))));
        }
        Ok(read::mris_read(p, name, true)?.map(|surface| (surface, None)))
    }
}

/// The shape of a surface that was read, with its normals and areas; its distances, which nothing here asks for, are left out.
pub(crate) fn measured(p: &mut Process, surface: &Surface, threads: usize) -> Result<Shape, Stop> {
    let mut shape = Shape::with_neighbours(surface, 1, threads);
    shape.measure_but_distances(p)?;
    Ok(shape)
}
