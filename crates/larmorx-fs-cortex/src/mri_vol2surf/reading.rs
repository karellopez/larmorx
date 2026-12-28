// SPDX-License-Identifier: Apache-2.0
//! One reading of a volume at a surface's vertices (spec §3): from the surface, a registration and a way of reading to a value per
//! vertex and frame.

use larmorx_core::defects::{FS_1978, FS_1979};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::Four;

use crate::mri_segreg::{Shift, product};

use super::options::Interpolation;
use super::sample::{self, Gather, Place, Rounding, Rows, Table, Voxels, Wanted};
use super::{slow, stream};
use crate::speech::{refuse, told};

/// What is read, and where.
pub(crate) struct Source<'a> {
    /// The volume; its header alone where `table` is given.
    pub volume: &'a Mri,
    /// The values of the voxels the points touch, read before ([`stream`]).
    pub table: Option<Table>,
    /// The voxel-shift map.
    pub map: Option<&'a Mri>,
    /// From the surface's coordinates to the volume's, tkregister's both.
    pub registration: &'a Matrix,
    pub surface: &'a Surface,
    pub normal: &'a [Four],
    pub thickness: Option<&'a [f32]>,
}

/// How it is read.
pub(crate) struct How<'a> {
    /// The points along the normals: millimetres, or parts of the thickness.
    pub points: &'a [f32],
    pub distance: bool,
    pub gather: Gather,
    pub interpolation: Interpolation,
    pub rounding: Rounding,
    /// FreeSurfer's second sampler.
    pub new_way: bool,
    /// The axis the map moves points along, and the transform after it.
    pub axis: i32,
    pub then: Option<&'a Lta>,
    pub threads: usize,
}

/// From the surface's coordinates to voxels: `inverse(T) R`.
pub(crate) fn rows(p: &mut Process, volume: &Mri, r: &Matrix) -> Result<Rows, Stop> {
    let t = p.vox2ras_tkreg(&volume.geom)?;
    let to_voxels = match p.matrix_inverse(Some(&t), None)? {
        Returned::New(m) => m,
        _ => return Err(Stop::Exit(1)),
    };
    let m = product(&to_voxels, r);
    Ok(std::array::from_fn(|r| {
        std::array::from_fn(|c| m.at(r as i32 + 1, c as i32 + 1))
    }))
}

/// `n` columns of `float`s with a volume's header, voxels of 1 mm.
pub(crate) fn row_like(p: &mut Process, m: &Mri, n: i32, frames: i32) -> Result<Mri, Stop> {
    let mut to = p.mri_alloc_sequence(n, 1, 1, types::FLOAT, frames)?;
    p.mri_copy_header(m, Some(&mut to))?;
    (to.geom.xsize, to.geom.ysize, to.geom.zsize) = (1.0, 1.0, 1.0);
    Ok(to)
}

impl How<'_> {
    /// What ends a reading by a shift map: a map of another size, an axis there is not.
    pub fn checked(&self, p: &mut Process, volume: &Mri, map: Option<&Mri>) -> Result<(), Stop> {
        let Some(m) = map else { return Ok(()) };
        if let Some(k) = differs(volume, m) {
            let text = format!("ERROR: MRIvol2surfVSM: vsm dimension mismatch {k}");
            return Err(refuse(p, &[text.as_bytes()]));
        }
        let axis = self.axis;
        if (1..=3).contains(&axis.unsigned_abs()) {
            return Ok(());
        }
        let text = format!("ERROR: MRIvol2surfVSM: pedir={axis}, must be +/-1, +/-2, +/-3");
        Err(refuse(p, &[text.as_bytes()]))
    }

    /// The points' places where no map moves them.
    fn still(&self, m: &Rows, s: &Source, extent: [usize; 3]) -> Vec<Place> {
        let n = s.surface.position.len();
        sample::places(n, self.points.len(), self.threads, |k, v| {
            let at = &s.surface.position;
            let c = sample::moved(m, sample::along(at, s.normal, v, self.depth(s, k, v)));
            sample::place(extent, self.way(), c)
        })
    }

    /// How far along its normal a vertex' point lies.
    #[inline(always)]
    fn depth(&self, s: &Source, k: usize, v: usize) -> f32 {
        match (self.distance, s.thickness) {
            (true, _) => self.points[k],
            (false, Some(t)) => self.points[k] * t[v],
            (false, None) => 0.0,
        }
    }

    fn way(&self) -> Rounding {
        if self.new_way {
            Rounding::Round
        } else {
            self.rounding
        }
    }

    fn wanted<'a>(&self, places: &'a [Place], vertices: usize) -> Wanted<'a> {
        Wanted {
            places,
            vertices,
            steps: self.points.len(),
            trilinear: self.interpolation == Interpolation::Trilinear,
            gather: self.gather,
        }
    }

    /// The table of the voxels that the points touch, read from the series' file `name` ([`stream`]); `s.volume`: its header.
    pub fn streamed(
        &self,
        p: &mut Process,
        s: &Source,
        name: &[u8],
    ) -> Result<Option<Table>, Stop> {
        let m = rows(p, s.volume, s.registration)?;
        let extent = [0, 1, 2].map(|k| s.volume.geom.extent(k).max(0) as usize);
        let places = self.still(&m, s, extent);
        let wanted = self.wanted(&places, s.surface.position.len());
        Ok(stream::table(name, s.volume, &wanted, self.threads))
    }

    /// The values, one row of vertices a frame, and the places of every point: all vertices' first ones, then their second ones, ...
    pub fn read(&self, p: &mut Process, s: &Source) -> Result<(Mri, Vec<Place>), Stop> {
        let volume = s.volume;
        let m = rows(p, volume, s.registration)?;
        let extent = [0, 1, 2].map(|k| volume.geom.extent(k).max(0) as usize);
        let shift = match s.map {
            None => None,
            Some(map) => {
                let then = match self.then {
                    None => None,
                    Some(lta) => {
                        let mut lta = lta.clone();
                        p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
                        lta.xforms.first().and_then(|t| t.m_l.clone())
                    }
                };
                Some(Shift::new(map, self.axis, then))
            }
        };
        let (at, n) = (&s.surface.position, s.surface.position.len());
        // a vertex' point in voxels, none where the map says nothing
        let point = |k: usize, v: usize| {
            let d = self.depth(s, k, v);
            let c = sample::moved(&m, sample::along(at, s.normal, v, d));
            match &shift {
                None => Some(c),
                Some(s) => s.moved(extent, c),
            }
        };
        let places = match &shift {
            None => self.still(&m, s, extent),
            Some(_) => sample::places(n, self.points.len(), self.threads, |k, v| {
                point(k, v).map_or(Place::OUTSIDE, |c| sample::place(extent, self.way(), c))
            }),
        };
        let mut to = row_like(p, volume, n as i32, volume.nframes)?;
        let wanted = self.wanted(&places, n);
        let bytes = to.voxels.as_deref_mut().unwrap_or_default();
        match self.interpolation {
            Interpolation::Nearest | Interpolation::Trilinear => {
                let voxels = Voxels {
                    extent,
                    frames: volume.nframes.max(0) as usize,
                    kind: volume.kind,
                    bytes: volume.voxels.as_deref().unwrap_or_default(),
                };
                let whole;
                let table = match &s.table {
                    Some(t) => t,
                    None => {
                        whole = Table::new(&voxels, &wanted, self.threads);
                        &whole
                    }
                };
                wanted.values(table, extent, bytes, self.threads);
            }
            Interpolation::Cubic if !self.new_way && nothing(p) => {}
            how => {
                let first_only =
                    how == Interpolation::Sinc && volume.nframes > 1 && first_frame_only(p);
                let threads = self.threads;
                slow::values(p, volume, how, &wanted, &point, first_only, bytes, threads)?;
            }
        }
        Ok((to, places))
    }
}

/// On which axis (from 1) a shift map is not of the volume's size.
pub(crate) fn differs(volume: &Mri, map: &Mri) -> Option<usize> {
    let differs = |k: &usize| map.geom.extent(*k) != volume.geom.extent(*k);
    (0..3).find(differs).map(|k| k + 1)
}

fn nothing(p: &mut Process) -> bool {
    let corrected = "cubic B-splines, as with --use-new";
    told(p, &FS_1979, "0 at every vertex", corrected)
}

fn first_frame_only(p: &mut Process) -> bool {
    let reproduced = "every frame with the first one's values";
    told(p, &FS_1978, reproduced, "each frame sampled")
}
