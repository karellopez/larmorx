// SPDX-License-Identifier: Apache-2.0
//! The vertices that keep their places, found in FreeSurfer's order (`specs/mris_place_surface.md` §4): an overlay, a label, then on the
//! placed surface or another one the midline, the basal ganglia and the segmentation's numbers. The searches are in [`super::still`].

use larmorx_core::defects::{FS_1480, FS_2251, FS_2253};
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;

use super::annotation::Annotation;
use super::early::{Early, measured};
use super::grid::{Grid, Voxel, Way};
use super::options::{Kind, Options};
use super::still::{self, Midline, Segmentation};
use super::targets::Target;
use super::{needed, read_label, refuse, say};

/// The voxels frozen by hand; hypointensities of the white matter; lesions.
const FROZEN: [i32; 1] = [247];
const HYPOINTENSITIES: [i32; 3] = [77, 78, 79];
const LESIONS: [i32; 2] = [25, 57];
/// How many numbers FreeSurfer's list holds.
const ROOM: usize = 100;

/// What is asked for, and what the searches keep from one to the next.
pub(crate) struct Freeze<'a> {
    o: &'a Options,
    early: &'a Early<'a>,
    kind: Kind,
    side: i32,
    /// The placed surface's regions.
    pub regions: Option<Annotation>,
    /// The labels no vertex may stand at, each as often as FreeSurfer's list holds it.
    labels: Vec<i32>,
    midline: Midline,
    /// The vertices still marked where the input's crossings were not all removed, until the first scale is done (FS-2253).
    pub marked: Vec<u32>,
}

/// Which of `n` vertices a label holds.
pub(crate) fn within(label: &Label, n: usize) -> Vec<bool> {
    let mut inside = vec![false; n];
    for point in label.points().iter().filter(|q| q.deleted == 0) {
        if let Some(i) = usize::try_from(point.vno)
            .ok()
            .and_then(|v| inside.get_mut(v))
        {
            *i = true;
        }
    }
    inside
}

impl<'a> Freeze<'a> {
    pub fn new(
        o: &'a Options,
        early: &'a Early<'a>,
        kind: Kind,
        side: i32,
        regions: Option<Annotation>,
        marked: Vec<u32>,
    ) -> Freeze<'a> {
        Freeze {
            o,
            early,
            kind,
            side,
            regions,
            labels: Vec::new(),
            midline: Midline::default(),
            marked,
        }
    }

    /// Whether the search is made again at every scale.
    pub fn is_repeated(&self) -> bool {
        self.o.midline && self.kind == Kind::White
    }

    /// Finds them all and takes them out of `s`; `volume`: the targets' one.
    pub fn run<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        seg: Option<&Segmentation>,
        volume: (&Grid<T>, &Way),
        targets: &mut [Target],
    ) -> Result<(), Stop> {
        let o = self.o;
        let n = s.vertices();
        for (asked, what, labels) in [
            (o.frozen, "frozen", &FROZEN[..]),
            (o.hypointensities, "WMSA", &HYPOINTENSITIES),
            (o.lesions, "Lesion", &LESIONS),
        ] {
            if asked {
                p.put_out(format!("Ripping {what} voxels\n").as_bytes());
                self.labels.extend(labels);
            }
        }
        if self.labels.len() > ROOM {
            p.note(&FS_1480, "every number of the list kept");
        }
        if let Some(name) = &o.overlay {
            say(p, &[b"Ripping vertices > 0.5 in overlay ", name]);
            let values = needed(crate::volumes::read_whole(p, name)?)?;
            // (a value a vertex, in whatever shape the file holds them)
            let size = [&values.geom.width, &values.geom.height, &values.geom.depth]
                .map(|e| (*e).max(0) as usize);
            if size.iter().product::<usize>() < n {
                p.note(&FS_2251, "refused, in both modes");
                return Err(refuse(
                    p,
                    "the overlay has fewer values than the surface has vertices",
                ));
            }
            let mut count = 0;
            for v in 0..n {
                let at =
                    [v % size[0], v / size[0] % size[1], v / size[0] / size[1]].map(|c| c as i32);
                if p.mri_get_vox_val(&values, at[0], at[1], at[2], 0, 0)? > 0.5 {
                    s.rip(v);
                    count += 1;
                }
            }
            p.put_out(format!("Ripped {count} vertices from overlay\n").as_bytes());
        }
        if let Some(name) = &o.movable {
            say(p, &[b"Ripping vertices not in label ", name]);
            let label = needed(read_label(p, name, true)?)?;
            let mut inside = within(&label, n);
            if self.marked.iter().any(|&v| !inside[v as usize]) {
                if p.mode().reproduce() {
                    for &v in &self.marked {
                        inside[v as usize] = true;
                    }
                }
                p.note(&FS_2253, "as if the label held them");
            }
            let mut count = 0;
            for (v, inside) in inside.iter().enumerate() {
                if !inside {
                    s.rip(v);
                    count += 1;
                }
            }
            let left = n - count;
            p.put_out(
                format!("MRISripNotLabel() ripped {count}/{n} vertices ({left} unripped)\n")
                    .as_bytes(),
            );
        }
        let wanted = o.midline || o.basal_ganglia || !self.labels.is_empty();
        if !wanted {
            if o.still_surface.is_some() {
                p.put_out(b"INFO: ripsurf specified but not needed, so ignoring\n");
            }
            return Ok(());
        }
        let Some(seg) = seg else {
            return Err(refuse(p, "need seg for ripping"));
        };
        // on the surface asked for, as it comes from its file, or on the placed one
        let mut other = None;
        if let Some(name) = &o.still_surface {
            say(p, &[b"Reading in ripping surface ", name]);
            let found = self.early.surface(p, name, s.threads)?;
            let (surface, shape) = needed(found)?;
            let m = surface.mesh.vertices();
            if m != n {
                return Err(refuse(p, &format!("ripsurf dim mismatch {m} {n}")));
            }
            let shape = match shape {
                Some(shape) => shape,
                None => measured(p, &surface, s.threads)?,
            };
            let mut regions = None;
            if let Some(name) = &o.still_parcellation {
                say(p, &[b"Reading in aparc ", name, b" for ripsurf"]);
                regions = Some(Annotation::read(p, name, &surface)?);
            }
            other = Some((shape, regions));
        } else {
            p.put_out(b"INFO: rip surface needed but not specified, so using input surface\n");
        }
        // (what the midline's search says of a target it says on the surface it looks at: observed)
        let mut aside = vec![Target::NONE; if other.is_some() { n } else { 0 }];
        let targets = if other.is_some() {
            &mut aside[..]
        } else {
            targets
        };
        let (on, regions) = match &mut other {
            Some((shape, regions)) => (shape, regions.as_ref()),
            None => (&mut *s, self.regions.as_ref()),
        };
        if o.midline {
            p.put_out(b"Freezing midline and others\n");
            let place = still::Place {
                side: self.side,
                kind: self.kind,
                regions,
                seg,
            };
            let found = self.midline.search(p, on, &place, volume, targets)?;
            found.into_iter().for_each(|v| on.rip(v));
        }
        if o.basal_ganglia {
            p.put_out(b"Ripping BG\n");
            let found = still::beside_basal_ganglia(p, on, regions, o, seg)?;
            found.into_iter().for_each(|v| on.rip(v));
        }
        if !self.labels.is_empty() {
            p.put_out(b"Ripping segs (eg, WMSA, BG, frozen)\n");
            let found = still::at_labels(p, on, &self.labels, o.depths, seg);
            found.into_iter().for_each(|v| on.rip(v));
        }
        if let Some((shape, _)) = other {
            (0..n)
                .filter(|&v| shape.is_ripped(v))
                .for_each(|v| s.rip(v));
        }
        Ok(())
    }
}
