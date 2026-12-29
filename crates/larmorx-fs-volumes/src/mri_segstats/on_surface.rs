// SPDX-License-Identifier: Apache-2.0
//! `--annot` and `--slabel` (§3.3): the regions of a surface in a volume's place, and the vertices' areas.

use larmorx_core::defects::{FS_1114, FS_1849};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{add32, div32, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Shape, Surface, read};

use super::options::Options;
use super::{CRASHED, noted, subject_file};
use crate::annotation::Annotation;
use crate::segmentation::{Code, Segmentation, Work};
use crate::text::doubles;

/// The vertices' regions in a volume's place, and their areas.
pub struct OnSurface {
    pub seg: Mri,
    /// Each vertex's, a group's mean where it was loaded.
    pub areas: Vec<f32>,
    /// The mean one.
    pub unit: f32,
}

/// The base that means: by the parcellation's name.
const BY_NAME: i32 = -1000;

/// The regions of the surface that the options name; none without such an option.
pub fn regions(
    p: &mut Process,
    o: &mut Options,
    threads: usize,
) -> Result<Option<OnSurface>, Stop> {
    let side = o.hemisphere.clone();
    let (surface, shape, labels) = if let Some(name) = o.annotation.clone() {
        p.put_out(b"Constructing seg from annotation\n");
        let (surface, shape) = surface(p, o, &side, threads)?;
        let annotation = annotation(p, o, &surface, [&side, &name])?;
        let base = o.base.filter(|&b| b != BY_NAME).unwrap_or_else(|| {
            let left = side == b"lh";
            match &name[..] {
                b"aparc" => 2000 - 1000 * i32::from(left),
                b"aparc.a2005s" => 2100 - 1000 * i32::from(left),
                _ => 0,
            }
        });
        p.put_out(format!("Seg base {base}\n").as_bytes());
        let labels = numbers(p, o, &annotation, base)?;
        (surface, shape, labels)
    } else if let Some(name) = o.label.clone() {
        p.put_out(b"Constructing seg from label\n");
        if let Some(least) = o.least {
            p.put_out(&doubles(" Label Threshold = %g\n", &[least]));
        }
        let label = crate::input::label(p, &name)?.ok_or(Stop::Exit(1))?;
        let (surface, shape) = surface(p, o, &side, threads)?;
        let mut labels = vec![0; surface.mesh.vertices()];
        for point in label.points() {
            if o.least.is_some_and(|least| widen(point.stat) < least) {
                continue;
            }
            let at = usize::try_from(point.vno).ok();
            if let Some(to) = at.and_then(|v| labels.get_mut(v)) {
                *to = 1;
            }
        }
        (surface, shape, labels)
    } else {
        return Ok(None);
    };
    let n = labels.len() as i32;
    let mut seg = p.mri_alloc_sequence(n, 1, 1, types::INT, 1)?;
    if o.annotation.is_some() {
        // (the geometry of the volume the surface was made from, its extent aside)
        p.copy_vol_geom_to_mri(&mut seg, &surface.geometry);
    }
    if let Some(voxels) = &mut seg.voxels {
        for (to, label) in voxels.as_chunks_mut::<4>().0.iter_mut().zip(&labels) {
            *to = label.to_le_bytes();
        }
    }
    let whole = if surface.group_area > 0.0 {
        surface.group_area
    } else {
        shape.totals.area
    };
    Ok(Some(OnSurface {
        seg,
        areas: surface.group_vertex_area.unwrap_or(shape.area),
        unit: div32(whole, n as f32),
    }))
}

fn surface(
    p: &mut Process,
    o: &Options,
    side: &[u8],
    threads: usize,
) -> Result<(Surface, Shape), Stop> {
    let of = o.surface.as_deref().unwrap_or(b"white");
    let name = [&b"surf/"[..], side, b".", of].concat();
    let name = subject_file(p, o.subject.as_deref(), &name);
    read::read_shape(p, &name, true, threads)?.ok_or(Stop::Exit(1))
}

/// The parcellation: the file so named, or the subject's.
fn annotation(
    p: &mut Process,
    o: &Options,
    surface: &Surface,
    [side, name]: [&[u8]; 2],
) -> Result<Annotation, Stop> {
    let own = !larmorx_fs_core::files::file_exists(name);
    let file = if own {
        let name = [&b"label/"[..], side, b".", name, b".annot"].concat();
        subject_file(p, o.subject.as_deref(), &name)
    } else {
        name.to_vec()
    };
    p.put_out(&[b"\nReading annotation ", &file[..], b"\n"].concat());
    if let Ok(a) = Annotation::read(p, surface, &file)? {
        return Ok(a);
    }
    p.put_out(b" ... trying local annot\n");
    match Annotation::read(p, surface, name)? {
        Ok(a) => {
            p.put_out(b" Successfully read local annot\n\n");
            Ok(a)
        }
        Err(_) => Err(Stop::Exit(1)),
    }
}

/// The vertices' numbers, and the colours' table with the same numbers as a file.
fn numbers(p: &mut Process, o: &mut Options, a: &Annotation, base: i32) -> Result<Vec<i32>, Stop> {
    let Some(table) = &a.table else {
        noted(p, &FS_1114, "an error", "FreeSurfer's crash");
        if p.mode().reproduce() {
            return Err(CRASHED);
        }
        p.put_err(b"mri_segstats: the annotation has no colour table\n");
        return Err(Stop::Exit(1));
    };
    let entries = table.entries.iter().enumerate();
    let last = entries
        .filter(|(_, e)| e.is_some())
        .map(|(k, _)| k as i32)
        .max();
    let some = last.is_some_and(|last| last.wrapping_add(base) > 0);
    if base < 0 {
        noted(p, &FS_1849, "an error", "FreeSurfer's answer");
        if !p.mode().reproduce() {
            let text =
                format!("mri_segstats: --segbase {base} would give regions numbers below 0\n");
            p.put_err(text.as_bytes());
            return Err(Stop::Exit(1));
        }
        if some {
            return Err(CRASHED);
        }
    }
    let labels = a.entries(base);
    let hits = a.of.iter().filter(|&&c| c != 0).count();
    p.put_out(format!("MRISannot2seg(): nhits = {hits}\n").as_bytes());
    let mut table = table.clone();
    if base < 0 {
        table.entries.clear();
    }
    let before = usize::try_from(base).unwrap_or(0);
    table
        .entries
        .splice(0..0, std::iter::repeat_with(|| None).take(before));
    let file = p.make_temp_file(b".ctab")?;
    p.ctab_write_file_ascii(&table, &file);
    // (FreeSurfer leaves it there: FS-1852)
    o.temporary = (!p.mode().reproduce()).then(|| Temporary(file.clone()));
    o.colours = Some(file);
    Ok(labels)
}

/// A file that goes when the program ends.
#[derive(Debug)]
pub struct Temporary(Vec<u8>);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(path_of(&self.0));
    }
}

/// The area of each code of a surface's regions: the vertices' areas added in their order.
pub struct Areas<'a>(pub &'a [f32]);

impl Work for Areas<'_> {
    type Out = Vec<f32>;

    fn run<C: Code>(self, seg: &Segmentation) -> Vec<f32> {
        let mut codes = vec![C::default(); self.0.len()];
        seg.read(0, &mut codes);
        let mut sums = vec![0f32; seg.labels.len()];
        for (code, area) in codes.iter().zip(self.0) {
            let sum = &mut sums[code.index()];
            *sum = add32(*sum, *area);
        }
        sums
    }
}
