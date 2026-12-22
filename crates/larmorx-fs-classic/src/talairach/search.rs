// SPDX-License-Identifier: Apache-2.0
//! The registration's stages (spec §4.5): two grids of translations, a rigid search and three
//! affine searches, each from the transform the stage before it ended with, and their lines in the
//! log.
//!
//! The transform `T` maps the atlas's frame to the head's (mm, [`mat::frame`]).

use std::fmt::Write;

use larmorx_core::math;
use rayon::prelude::*;

use super::atlas::{Atlas, atlas_frame};
use super::mat::{self, Affine, IDENTITY};
use super::similarity::{Image, Lattice, Match, compare};

/// The translation grids' step and their steps to each side per axis: 3 x 13 x 13 positions.
const GRID_STEP_MM: f64 = 7.5;
const GRID_SIDES: [i32; 3] = [1, 6, 6];

/// The rigid search's radii before the scale: mm and degrees.
const RIGID_RADII: [f64; 6] = [5.0; 6];
/// The affine search's: mm, then percent.
const AFFINE_RADII: [f64; 12] = [2.0, 2.0, 2.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0];
/// The affine parameters after the translations: the elements of the 3 x 3 part in percent (the
/// first three their excess over 1).
const ELEMENTS: [(usize, usize); 9] = [
    (0, 0),
    (1, 1),
    (2, 2),
    (0, 1),
    (0, 2),
    (1, 0),
    (1, 2),
    (2, 0),
    (2, 1),
];

/// The head's image could not be compared with the atlas at the stage's first transform (an image
/// of zeros, for one: no similarity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInRegister;

/// The registration of one head.
pub struct Registration<'a> {
    pub atlas: &'a Atlas,
    pub image: &'a Image,
    /// The head's frame, inverted: frame mm to voxel indices.
    to_voxel: Affine,
    atlas_frame: Affine,
    /// The log's lines.
    pub log: String,
}

/// A stage of the local search.
#[derive(Clone, Copy)]
struct Stage<'a> {
    lattice: &'a Lattice,
    /// The spacing the log gives (`del`).
    spacing: f64,
    radii: &'a [f64],
    make: fn(&[f64]) -> Affine,
    /// Whether the radii shrink with the iterations left (the last two stages).
    shrinking: bool,
}

/// The rotation by `deg` degrees about axis `a`.
fn rotation(a: usize, deg: f64) -> Affine {
    let (s, c) = (math::sin(deg.to_radians()), math::cos(deg.to_radians()));
    let (i, j) = ((a + 1) % 3, (a + 2) % 3);
    let mut m = IDENTITY;
    m[i][i] = c;
    m[j][j] = c;
    m[i][j] = -s;
    m[j][i] = s;
    m
}

/// The rigid transform of `tx ty tz` (mm) and `rx ry rz` (degrees): `Rz(rz) · Ry(-ry) · Rx(rx)`.
pub fn rigid(p: &[f64]) -> Affine {
    let mut m = mat::mul(
        &mat::mul(&rotation(2, p[5]), &rotation(1, -p[4])),
        &rotation(0, p[3]),
    );
    for a in 0..3 {
        m[a][3] = p[a];
    }
    m
}

/// The affine transform of its twelve parameters.
pub fn affine(p: &[f64]) -> Affine {
    let mut m = IDENTITY;
    for a in 0..3 {
        m[a][3] = p[a];
    }
    for (k, (i, j)) in ELEMENTS.into_iter().enumerate() {
        m[i][j] += p[3 + k] / 100.0;
    }
    m
}

/// The affine parameters of a transform.
pub fn affine_parameters(t: &Affine) -> Vec<f64> {
    let mut p = vec![t[0][3], t[1][3], t[2][3]];
    p.extend(
        ELEMENTS
            .into_iter()
            .map(|(i, j)| 100.0 * (t[i][j] - IDENTITY[i][j])),
    );
    p
}

/// The least-squares parabola through seven costs at `k = -3..3`: its slope and its quadratic
/// coefficient (per step).
fn parabola(cost: &[f64; 7]) -> (f64, f64) {
    let (mut b, mut c) = (0.0, 0.0);
    for (i, &v) in cost.iter().enumerate() {
        let k = i as f64 - 3.0;
        b += k * v;
        c += (k * k - 4.0) * v;
    }
    (b / 28.0, c / 84.0)
}

impl<'a> Registration<'a> {
    /// The registration of `image`, whose voxels are of `mm` mm.
    pub fn new(atlas: &'a Atlas, image: &'a Image, mm: [f64; 3]) -> Registration<'a> {
        Registration {
            atlas,
            image,
            to_voxel: mat::inverse(&mat::frame(image.dims, mm)).unwrap_or(IDENTITY),
            atlas_frame: atlas_frame(),
            log: String::with_capacity(1 << 17),
        }
    }

    /// The map from atlas voxels to head voxels of the transform `t` (spec §4.6 item 1).
    pub fn voxel_map(&self, t: &Affine) -> Affine {
        mat::mul(&self.to_voxel, &mat::mul(t, &self.atlas_frame))
    }

    fn compare(&self, l: &Lattice, t: &Affine) -> Match {
        compare(l, self.image, &self.voxel_map(t))
    }

    fn mode_line(&mut self, mode: u32) {
        let _ = writeln!(
            self.log,
            "image alignment mode{mode:>7} decimal{mode:>9X} hex"
        );
    }

    fn parameter_rows(&mut self, p: &[f64]) {
        for row in p.chunks(6) {
            for v in row {
                let _ = write!(self.log, "{v:10.4}");
            }
            self.log.push('\n');
        }
    }

    fn eta_line(&mut self, m: &Match) {
        let _ = writeln!(self.log, "eta,q{:8.5}{:9.5}", m.eta, m.q);
    }

    fn profile_rows(&mut self, table: &[[f64; 7]]) {
        for k in 0..7 {
            for column in table {
                let _ = write!(self.log, "{:8.4}", column[k]);
            }
            self.log.push('\n');
        }
    }

    /// A grid of translations around `t` (stages 1 and 2): the one of the largest rank (`t` when
    /// none has one: an image of zeros, which the next stage refuses).
    pub fn translations(&mut self, t: &Affine, masked: bool) -> Affine {
        self.mode_line(4355);
        let lattice = if masked {
            &self.atlas.grid_masked
        } else {
            &self.atlas.grid
        };
        let mut moves = Vec::new();
        for z in -GRID_SIDES[2]..=GRID_SIDES[2] {
            for y in -GRID_SIDES[1]..=GRID_SIDES[1] {
                for x in -GRID_SIDES[0]..=GRID_SIDES[0] {
                    let mut m = *t;
                    for (a, k) in [x, y, z].into_iter().enumerate() {
                        m[a][3] += GRID_STEP_MM * f64::from(k);
                    }
                    moves.push(m);
                }
            }
        }
        let found: Vec<Match> = moves.par_iter().map(|m| self.compare(lattice, m)).collect();
        let mut best: Option<(f64, usize)> = None;
        for (i, m) in found.iter().enumerate() {
            let r = m.rank();
            if !r.is_nan() && best.is_none_or(|(b, _)| r > b) {
                best = Some((r, i));
            }
            let _ = writeln!(
                self.log,
                "{:10.4}{:10.4}{:10.4}{:10.4}{:10.4}",
                moves[i][0][3], moves[i][1][3], moves[i][2][3], r, m.q
            );
        }
        best.map_or(*t, |(_, i)| moves[i])
    }

    /// The rigid stage (3), from a translation.
    pub fn rigid_stage(&mut self, t: &Affine) -> Result<Affine, NotInRegister> {
        let p = vec![t[0][3], t[1][3], t[2][3], 0.0, 0.0, 0.0];
        let stage = Stage {
            lattice: &self.atlas.rigid,
            spacing: 12.0,
            radii: &RIGID_RADII,
            make: rigid,
            shrinking: false,
        };
        self.local_search(1283, stage, p)
    }

    /// An affine stage: the first (4), or the finer ones (5 and 6).
    pub fn affine_stage(&mut self, t: &Affine, finer: bool) -> Result<Affine, NotInRegister> {
        let stage = Stage {
            lattice: &self.atlas.local,
            spacing: 5.0,
            radii: &AFFINE_RADII,
            make: affine,
            shrinking: finer,
        };
        self.local_search(if finer { 2311 } else { 3335 }, stage, affine_parameters(t))
    }

    /// The local search from the parameters `p` (spec §4.5, "The local search").
    fn local_search(
        &mut self,
        mode: u32,
        stage: Stage,
        mut p: Vec<f64>,
    ) -> Result<Affine, NotInRegister> {
        self.log.push_str("fimgreg.f\n");
        self.mode_line(mode);
        self.log.push_str("parameters\n");
        self.parameter_rows(&p);
        // every stage's first line is on the 5 mm lattice
        let first = self.compare(&self.atlas.local, &(stage.make)(&p));
        self.eta_line(&first);
        let n = p.len();
        let mut grown = vec![1.0f64; n];
        let mut radius = vec![0.0f64; n];
        let mut curvature = vec![0.0f64; n];
        let mut table = vec![[0.0f64; 7]; n];
        let mut here = first;
        let mut left = 5;
        while left > 0 {
            let scale = if stage.shrinking {
                0.3 + 0.1 * f64::from(left)
            } else {
                1.2
            };
            let _ = writeln!(
                self.log,
                "niter,ni,del,rscale{left:>6}{:>5}{:10.4}{scale:10.4}",
                3, stage.spacing
            );
            if !here.eta.is_finite() {
                self.log.push_str("imgrege: no voxels in register\n");
                return Err(NotInRegister);
            }
            let (mut cuts, mut largest) = (0, 0.0f64);
            for i in 0..n {
                let mut r = stage.radii[i] * scale * grown[i];
                table[i] = self.profile(&stage, &p, i, r);
                let (slope, bend) = parabola(&table[i]);
                curvature[i] = bend / ((r / 3.0) * (r / 3.0));
                let mut step = -slope / (2.0 * bend) / 3.0;
                if step.is_nan() || step.abs() > 0.5 {
                    // beyond half the radius (or a flat profile): half of a grown radius
                    let cut = if step.is_nan() {
                        0.0
                    } else {
                        0.5f64.copysign(step)
                    };
                    grown[i] *= 1.15;
                    r *= 1.15;
                    cuts += 1;
                    let _ = writeln!(
                        self.log,
                        "parameter{:>3}{step:10.6} ->{cut:10.6} qaram{:10.4}",
                        i + 1,
                        grown[i]
                    );
                    step = cut;
                }
                p[i] += step * r;
                radius[i] = r;
                largest = largest.max(step.abs());
            }
            here = self.compare(stage.lattice, &(stage.make)(&p));
            self.log.push_str("parameters\n");
            self.parameter_rows(&p);
            self.eta_line(&here);
            self.profile_rows(&table);
            if largest < 0.01 {
                break;
            }
            left = (left + cuts).min(8) - 1;
        }
        // the final report, which recon-all's quality check reads (spec §5.1)
        self.log
            .push_str("registration optimization eta report\nparameter search radius\n");
        self.parameter_rows(&radius);
        self.log
            .push_str("100000*second partial in parameter space\n");
        for row in curvature.chunks(6) {
            for c in row {
                let _ = write!(self.log, "{:9.0}.", 1e5 * c);
            }
            self.log.push('\n');
        }
        self.profile_rows(&table);
        self.parameter_rows(&p);
        self.eta_line(&here);
        if here.eta.is_finite() {
            Ok((stage.make)(&p))
        } else {
            Err(NotInRegister)
        }
    }

    /// The costs along parameter `i` at `k r / 3` for `k = -3..3`.
    fn profile(&self, stage: &Stage, p: &[f64], i: usize, r: f64) -> [f64; 7] {
        let mut cost = [0.0; 7];
        cost.par_iter_mut().enumerate().for_each(|(k, c)| {
            let mut trial = [0.0; 12];
            trial[..p.len()].copy_from_slice(p);
            trial[i] += (k as f64 - 3.0) * r / 3.0;
            *c = self
                .compare(stage.lattice, &(stage.make)(&trial[..p.len()]))
                .cost();
        });
        cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parabola_is_found_exactly() {
        let mut c = [0.0; 7];
        for (i, v) in c.iter_mut().enumerate() {
            let k = i as f64 - 3.0;
            *v = 2.0 - 0.5 * k + 0.25 * k * k;
        }
        let (b, a) = parabola(&c);
        assert!((b + 0.5).abs() < 1e-14 && (a - 0.25).abs() < 1e-14);
    }

    #[test]
    fn the_parameters_of_a_transform_give_it_back() {
        // spec §4.5: the rigid product as observed, read as affine percentages
        let t = rigid(&[-1.6423, -3.9022, -5.3899, -21.0670, 1.3184, -0.1557]);
        let p = affine_parameters(&t);
        for (got, want) in p.iter().zip([
            -1.6423, -3.9022, -5.3899, -0.0268, -6.6865, -6.7086, 1.0807, -2.0494, -0.2717,
            35.9516, 2.3009, -35.9364,
        ]) {
            assert!((got - want).abs() < 2e-4, "{got} {want}");
        }
        let back = affine(&p);
        for i in 0..3 {
            for j in 0..4 {
                assert!((back[i][j] - t[i][j]).abs() < 1e-14);
            }
        }
    }
}
