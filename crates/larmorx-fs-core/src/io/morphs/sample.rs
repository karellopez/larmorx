// SPDX-License-Identifier: Apache-2.0
//! A morph asked for a point (§144, items 6, 7 and 9; §154, item 6). FS-857, FS-861, FS-862 and FS-933.

use larmorx_core::defects::{FS_857, FS_861, FS_862, FS_933};

use super::super::transform::{Sample, Sampled};
use super::*;
use crate::volume::sample::cvtt;

/// Where a point of the grid falls (`GCAMsampleMorph`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    /// Outside the grid, or beside a node without a position.
    Outside,
    At([f32; 3]),
    /// A NaN on an axis without nodes.
    Nowhere,
}

/// The nodes below and above a coordinate of the grid along an axis of `n` nodes, and its distance from each.
#[inline]
pub(super) fn beside(c: f32, n: usize) -> ([usize; 2], [f32; 2]) {
    let lo = cvtt(widen(c)).max(0) as usize;
    let hi = (lo + 1).min(n - 1);
    let over = sub32(c, lo as f32);
    ([lo, hi], [sub32(1.0, over), over])
}

impl GcaMorph {
    /// The image's place of a point of the grid, between its eight nodes, with every NaN as the original's build gives it.
    pub(super) fn place(&self, c: [f32; 3]) -> Place {
        for (c, n) in c.iter().zip(self.asked) {
            if *c < 0.0 || *c >= n as f32 {
                return Place::Outside;
            }
        }
        if self.size.contains(&0) {
            return Place::Nowhere;
        }
        let axes = [0, 1, 2].map(|k| beside(c[k], self.size[k]));
        let [(ix, wx), (iy, wy), (iz, wz)] = axes;
        let node = |i: usize| self.at(ix[i >> 2], iy[i >> 1 & 1], iz[i & 1]);
        if (0..8).any(|i| self.invalid[node(i)] == POSITION_INVALID) {
            return Place::Outside;
        }
        let weight = |i: usize| {
            let (x, y, z) = (wx[i >> 2], wy[i >> 1 & 1], wz[i & 1]);
            widen(match i {
                0..=3 => mul32(mul32(x, y), z),
                6 => mul32(z, mul32(y, x)),
                _ => mul32(mul32(y, x), z),
            })
        };
        let plane = |k: usize| {
            let mut s = 0.0;
            for i in 0..8 {
                let t = mul64(self.now[node(i)][k], weight(i));
                s = if i == 0 { t } else { add64(s, t) };
            }
            narrow(s)
        };
        let depth = {
            let t = |i: usize| {
                let (p, w) = (self.now[node(i)][2], weight(i));
                if i == 2 { mul64(p, w) } else { mul64(w, p) }
            };
            let s = add64(add64(t(0), t(1)), t(2));
            let s = add64(t(3), s);
            let s = add64(add64(add64(s, t(4)), t(5)), t(6));
            narrow(add64(t(7), s))
        };
        Place::At([plane(0), plane(1), depth])
    }

    /// An atlas's voxel, a number or more, as a point of the grid.
    pub(super) fn in_grid(&self, p: [f32; 3]) -> [f32; 3] {
        p.map(|p| div32(p, self.spacing as f32))
    }
}

impl Process {
    /// FS-933: a NaN point of a morph without nodes along an axis ends the program.
    pub(super) fn morph_nowhere(&mut self) -> Result<(), Stop> {
        self.note(
            &FS_933,
            "a NaN point of a morph without nodes along an axis ended the program (FreeSurfer reads outside its nodes)",
        );
        self.error_exit(
            codes::BAD_PARM,
            b"GCAMsampleMorph: a NaN point of a morph without nodes along an axis (FreeSurfer reads outside its nodes and crashes here)",
        )
    }

    /// An image's voxel in the atlas, through the inverse (§144, item 6).
    pub(in crate::io) fn morph_sample(
        &mut self,
        g: &GcaMorph,
        p: [f32; 3],
        how: Sample,
    ) -> Result<Sampled, Stop> {
        let Some(index) = &g.inverse else {
            self.error_printf(
                codes::UNSUPPORTED,
                b"TransformSample: gcam has not been inverted!",
            );
            return Ok((codes::UNSUPPORTED, Some([0.0; 3])));
        };
        let e = [
            index[0].geom.width,
            index[0].geom.height,
            index[0].geom.depth,
        ];
        let p: [f32; 3] = std::array::from_fn(|k| {
            if p[k] < 0.0 {
                0.0
            } else if p[k] >= e[k] as f32 {
                (e[k] - 1) as f32
            } else {
                p[k]
            }
        });
        let mut out = [0f32; 3];
        if how == Sample::Nearest {
            let mut v = p.map(|p| self.nint(widen(p)));
            if (0..3).any(|k| v[k] < 0 || v[k] >= e[k]) {
                let reproduce = self.mode().reproduce();
                self.note(
                    &FS_862,
                    if reproduce {
                        "the nearest index sample past the last voxel reads the voxel after it, as in FreeSurfer"
                    } else {
                        "the nearest index sample past the last voxel reads the last voxel"
                    },
                );
                if !reproduce {
                    v = std::array::from_fn(|k| v[k].clamp(0, e[k] - 1));
                }
            }
            for (m, o) in index.iter().zip(&mut out) {
                let v = self.mri_read_direct(m, v)?;
                *o = mul32(v, g.spacing as f32);
            }
        } else {
            for (m, o) in index.iter().zip(&mut out) {
                let mut v = 0.0;
                self.mri_sample_volume(m, widen(p[0]), widen(p[1]), widen(p[2]), &mut v)?;
                *o = if how == Sample::Double {
                    narrow(mul64(v, f64::from(g.spacing)))
                } else {
                    mul32(narrow(v), g.spacing as f32)
                };
            }
        }
        Ok((codes::NONE, Some(out)))
    }

    /// An index volume's voxel through its row tables: past a row's or a slice's end the next one's first (FS-862), past
    /// the volume 0.
    fn mri_read_direct(&mut self, m: &Mri, v: [i32; 3]) -> Result<f32, Stop> {
        let g = &m.geom;
        let i = (i64::from(v[2]) * i64::from(g.height) + i64::from(v[1])) * i64::from(g.width)
            + i64::from(v[0]);
        let voxels = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
        Ok(usize::try_from(i)
            .ok()
            .and_then(|i| voxels.get(i))
            .map_or(0.0, |b| f32::from_le_bytes(*b)))
    }

    /// `TransformSampleInverse` of a morph (§144, item 7): the nearest node below, where it is in the image.
    pub(in crate::io) fn morph_node_at(
        &mut self,
        g: &GcaMorph,
        p: [i32; 3],
    ) -> Result<Sampled, Stop> {
        let fail = if g.spacing == 0 {
            Some((
                &FS_857,
                "the morph's spacing is 0 (FreeSurfer divides by it and crashes)",
            ))
        } else if g.is_empty() {
            Some((
                &FS_861,
                "the morph has no nodes (FreeSurfer reads past them here)",
            ))
        } else {
            None
        };
        if let Some((defect, why)) = fail {
            let t = format!("TransformSampleInverse: {why}");
            self.note(defect, t.clone());
            self.error_exit(codes::BAD_PARM, t.as_bytes())?;
            return Ok((codes::BAD_PARM, None));
        }
        let [x, y, z] = std::array::from_fn(|k| {
            let n = g.size[k] as i32;
            p[k].wrapping_div(g.spacing).min(n - 1).max(0) as usize
        });
        let i = g.at(x, y, z);
        let status = if g.invalid[i] == VALID {
            codes::NONE
        } else {
            codes::BAD_PARM
        };
        Ok((status, Some(g.now[i].map(narrow))))
    }

    /// `TransformSampleInverseFloat` of a morph: a point of the atlas between its eight nodes.
    pub(in crate::io) fn morph_between(
        &mut self,
        g: &GcaMorph,
        p: [f32; 3],
    ) -> Result<Sampled, Stop> {
        Ok(match g.place(g.in_grid(p)) {
            Place::At(q) => (codes::NONE, Some(q)),
            Place::Outside => (codes::BAD_PARM, None),
            Place::Nowhere => {
                self.morph_nowhere()?;
                (codes::BAD_PARM, None)
            }
        })
    }
}
