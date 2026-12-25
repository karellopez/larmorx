// SPDX-License-Identifier: Apache-2.0
//! A position's evaluation: from the parameters to the registration, from there to voxels, to the cost (spec §4, §5).

use larmorx_core::defects::FS_1938;
use larmorx_fs_core::bspline::BSpline;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::cost::{Mean, Measures, Own, Penalty, Reading, Setting, Vertices};
use super::image::{Image, Rows, nearest};

/// The parameters: shifts in mm, turns in degrees, scales, shears (xy, xz, yz).
pub(crate) type Parameters = [f64; 12];

/// The parameters of the registration the search begins with.
pub(crate) const START: Parameters = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0];

/// How the volume is read where it is not read sixteen points at a time.
pub(crate) enum Slow {
    Sinc,
    Cubic(Box<BSpline>),
}

/// A voxel-shift map (§4).
pub(crate) struct Shift {
    pub map: Image,
    /// Along which axis, from 0, and in which direction.
    pub axis: usize,
    pub sign: f32,
    /// `--vsm-reg`: from voxels to voxels.
    pub then: Option<Matrix>,
}

/// Everything an evaluation needs that stays the same.
pub(crate) struct Ground {
    pub volume: Mri,
    pub image: Image,
    pub reading: Reading,
    pub slow: Option<Slow>,
    pub shift: Option<Shift>,
    pub penalty: Penalty,
    pub targets: bool,
    /// From tkregister's coordinates of the volume to its voxels.
    pub to_voxels: Matrix,
    /// The registration the search begins with.
    pub start: Matrix,
    pub parameters: i32,
    /// The readings of an evaluation: two for each hemisphere used.
    pub readings: usize,
}

/// The rotation, shift, scales and shears as matrices.
pub(crate) fn shift_matrix(t: [f64; 3]) -> Matrix {
    let mut m = identity();
    for (k, t) in (1..).zip(t) {
        m.set(k, 4, t as f32);
    }
    m
}

pub(crate) fn scale_matrix(s: [f64; 3]) -> Matrix {
    let mut m = identity();
    for (k, s) in (1..).zip(s) {
        m.set(k, k, s as f32);
    }
    m
}

pub(crate) fn shear_matrix([xy, xz, yz]: [f64; 3]) -> Matrix {
    let mut m = identity();
    m.set(1, 2, xy as f32);
    m.set(1, 3, xz as f32);
    m.set(2, 3, yz as f32);
    m
}

fn identity() -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for k in 1..=4 {
        m.set(k, k, 1.0);
    }
    m
}

/// `a b`, every sum in `float`.
pub(crate) fn product(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for r in 1..=4 {
        for c in 1..=4 {
            m.set(r, c, (1..=4).fold(0.0, |s, k| s + a.at(r, k) * b.at(k, c)));
        }
    }
    m
}

fn rows(m: &Matrix) -> Rows {
    std::array::from_fn(|r| std::array::from_fn(|c| m.at(r as i32 + 1, c as i32 + 1)))
}

pub(crate) const RADIANS: f64 = std::f64::consts::PI / 180.0;

/// The registration `start` changed by the first `n` parameters.
pub(crate) fn changed(
    p: &mut Process,
    start: &Matrix,
    at: &Parameters,
    n: i32,
) -> Result<Matrix, Stop> {
    let turns = [at[3], at[4], at[5]].map(|d| d * RADIANS);
    let turn = p.mri_angles2_rot_mat(if n > 3 { turns } else { [0.0; 3] })?;
    let mut m = product(&turn, start);
    m = product(&shift_matrix([at[0], at[1], at[2]]), &m);
    if n > 6 {
        m = product(&scale_matrix([at[6], at[7], at[8]]), &m);
    }
    if n > 9 {
        m = product(&shear_matrix([at[9], at[10], at[11]]), &m);
    }
    Ok(m)
}

impl Ground {
    /// The registration of a set of parameters.
    pub fn registration(&self, p: &mut Process, at: &Parameters) -> Result<Matrix, Stop> {
        changed(p, &self.start, at, self.parameters)
    }

    /// From the surfaces' coordinates to voxels.
    pub fn rows(&self, registration: &Matrix) -> Rows {
        rows(&product(&self.to_voxels, registration))
    }

    pub fn setting(&self) -> Setting<'_> {
        Setting {
            image: &self.image,
            reading: self.reading,
            penalty: self.penalty,
            targets: self.targets,
        }
    }

    /// What ends every evaluation: a shift map of another size than the volume.
    pub fn checked(&self, p: &mut Process) -> Result<(), Stop> {
        let Some(s) = &self.shift else { return Ok(()) };
        let differs = (0..3).find(|&k| s.map.extent[k] != self.image.extent[k]);
        if let Some(k) = differs {
            let k = k + 1;
            p.put_out(format!("ERROR: MRIvol2surfVSM: vsm dimension mismatch {k}\n").as_bytes());
            return Err(Stop::Exit(1));
        }
        Ok(())
    }

    /// What FreeSurfer prints during an evaluation: it makes the B-spline's coefficients again for every reading (here they are
    /// made once).
    pub fn said(&self) -> Vec<u8> {
        match self.slow {
            Some(Slow::Cubic(_)) => b"MRItoBSpline degree 3\n".repeat(self.readings),
            _ => Vec::new(),
        }
    }

    /// Whether every reading is made sixteen points at a time.
    pub fn quick(&self) -> bool {
        let single = self.reading == Reading::Nearest || self.image.is_single();
        self.slow.is_none() && self.shift.is_none() && single
    }

    /// The mean cost of a registration.
    pub fn mean_cost(
        &self,
        p: &mut Process,
        v: &Vertices,
        registration: &Matrix,
        threads: usize,
    ) -> Result<Mean, Stop> {
        let m = self.rows(registration);
        if self.quick() {
            return Ok(v.mean_cost(&self.setting(), &m, threads));
        }
        let all = v.measures_read(&self.setting(), &m, |at| self.read(p, at), |_| {})?;
        Ok(Mean {
            cost: all.cost,
            count: all.count,
        })
    }

    /// Everything about a registration, and each vertex's own values.
    pub fn measures(
        &self,
        p: &mut Process,
        v: &Vertices,
        registration: &Matrix,
        own: impl FnMut(Option<Own>),
    ) -> Result<Measures, Stop> {
        let m = self.rows(registration);
        if self.quick() {
            return Ok(v.measures(&self.setting(), &m, own));
        }
        v.measures_read(&self.setting(), &m, |at| self.read(p, at), own)
    }

    /// The volume at one place, in voxels.
    fn read(&self, p: &mut Process, at: [f32; 3]) -> Result<f64, Stop> {
        let at = match &self.shift {
            None => at,
            Some(s) => match s.moved(self.image.extent, at) {
                Some(at) => at,
                None => return Ok(0.0),
            },
        };
        let Some(near) = self.image.nearest(at) else {
            return Ok(0.0);
        };
        let [x, y, z] = at.map(f64::from);
        match &self.slow {
            None if self.reading == Reading::Nearest => Ok(f64::from(self.image.voxel(near))),
            None => Ok(self.image.linear(at)),
            Some(Slow::Sinc) => {
                let mut v = 0.0;
                p.mri_sinc_sample_volume(&self.volume, x, y, z, 5, &mut v)?;
                Ok(f64::from(v as f32))
            }
            Some(Slow::Cubic(b)) => {
                let v = p.mri_sample_bspline(b, x, y, z, 0)?.1.unwrap_or(0.0);
                Ok(f64::from(v as f32))
            }
        }
    }
}

impl Shift {
    /// A map, the axis it moves points along (1 to 3, below 0 the other way) and the transform after it.
    pub fn new(map: &Mri, axis: i32, then: Option<Matrix>) -> Shift {
        Shift {
            map: Image::new(map),
            axis: axis.unsigned_abs() as usize - 1,
            sign: axis.signum() as f32,
            then,
        }
    }

    /// The place the map sends a point of a volume to: none where the map says nothing around it.
    pub fn moved(&self, extent: [usize; 3], at: [f32; 3]) -> Option<[f32; 3]> {
        nearest(extent, at)?;
        let [nx, ny, nz] = self.map.extent;
        let (x, y) = (at[0].floor(), at[1].floor());
        let z = f64::from(at[2]).round();
        if !(x >= 0.0 && y >= 0.0 && x + 1.0 < nx as f32 && y + 1.0 < ny as f32) {
            return None;
        }
        if !(z >= 0.0 && z < nz as f64) {
            return None;
        }
        let (i, j, k) = (x as usize, y as usize, z as usize);
        let v = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
            .map(|(i, j)| self.map.voxel([i, j, k]));
        if v.iter().any(|v| v.abs() < f32::MIN_POSITIVE) {
            return None;
        }
        let shift = self.map.linear(at) as f32;
        if shift == 0.0 {
            return None;
        }
        let mut to = at;
        to[self.axis] += shift * self.sign;
        if let Some(m) = &self.then {
            let from = [to[0], to[1], to[2], 1.0].map(f64::from);
            to = std::array::from_fn(|r| {
                let row = (1..).zip(from);
                row.fold(0.0, |s, (c, x)| s + f64::from(m.at(r as i32 + 1, c)) * x) as f32
            });
        }
        Some(to)
    }
}

/// `--dof` (FS-1938): the parameters of the last group of three that it does not reach keep their starting values; past the
/// groups there are, an error (`reproduce`: FreeSurfer's ends).
pub(crate) fn parameters(p: &mut Process, n: i32) -> Result<i32, Stop> {
    if (0..=12).contains(&n) {
        if n % 3 != 0 || n == 0 {
            let what = format!("{n} parameters: the others of their group stay as they begin");
            p.note(&FS_1938, what);
        } else if n == 3 {
            let what =
                "the turns that are not searched shown as 0 (FreeSurfer: what its memory held)";
            p.note(&FS_1938, what);
        }
        return Ok(n);
    }
    if p.mode().fix() {
        p.note(&FS_1938, "an error");
        p.put_err(format!("ERROR: --dof {n}: must be 3, 6, 9 or 12\n").as_bytes());
        return Err(Stop::Exit(1));
    }
    // (a count below 0 ends FreeSurfer when the search begins)
    p.note(&FS_1938, format!("{n} parameters"));
    Ok(n.min(12))
}
