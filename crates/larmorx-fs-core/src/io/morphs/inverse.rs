// SPDX-License-Identifier: Apache-2.0
//! A morph's inverse (§142 item 9, §144 item 4): for each voxel of the image its place in the grid of nodes, as three
//! index volumes. Each node adds its place around its position in the image; the voxels no node reaches are filled from
//! there (`specs/freesurfer-filter.md` §24).

use super::super::pargz::on_threads;
use super::*;
use crate::volume::Dst;

/// What the nodes add to a voxel: their places times their weights, and the weights.
type Sums = [f32; 4];

/// A node's position kept in an image of `e` voxels along an axis (NaN kept).
fn kept(c: f64, e: f64) -> f64 {
    if c < 0.0 {
        0.0
    } else if c >= e {
        e - 1.0
    } else {
        c
    }
}

/// The nodes' sums over the slices of `to`, the first of them `first`, of an image of `n` voxels: the nodes with their
/// slices outermost, as the original adds them.
fn splat(g: &GcaMorph, n: [usize; 3], first: usize, to: &mut [Sums]) {
    let [w, h, d] = g.size;
    let [nx, ny, nz] = n;
    let slice = nx * ny;
    let after = first + to.len() / slice;
    let e = n.map(|v| v as f64);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let i = (x * h + y) * d + z;
                let at = g.now[i];
                // (NaN is outside)
                let pz = kept(at[2], e[2]);
                if !(pz.trunc() < after as f64 && pz + 1.0 >= first as f64) {
                    continue;
                }
                if g.invalid[i] == POSITION_INVALID {
                    continue;
                }
                let p = [kept(at[0], e[0]), kept(at[1], e[1]), pz];
                // a position that rounds past the last voxel is outside
                if (0..3).any(|k| !(p[k] <= e[k] - 1.0 || p[k].round_ties_even() < e[k])) {
                    continue;
                }
                let lo = p.map(|p| p as usize);
                let hi = [
                    (lo[0] + 1).min(nx - 1),
                    (lo[1] + 1).min(ny - 1),
                    (lo[2] + 1).min(nz - 1),
                ];
                let over: [f64; 3] = std::array::from_fn(|k| p[k] - lo[k] as f64);
                let under = over.map(|v| 1.0 - v);
                let value = [x as f64, y as f64, z as f64, 1.0];
                for (cx, wx) in [(lo[0], under[0]), (hi[0], over[0])] {
                    for (cy, wy) in [(lo[1], under[1]), (hi[1], over[1])] {
                        for (cz, wz) in [(lo[2], under[2]), (hi[2], over[2])] {
                            if cz < first || cz >= after {
                                continue;
                            }
                            let weight = wx * wy * wz;
                            let v = &mut to[((cz - first) * ny + cy) * nx + cx];
                            for (v, a) in v.iter_mut().zip(value) {
                                *v = (weight * a + f64::from(*v)) as f32;
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Process {
    /// The inverse's three index volumes on the grid of `like`, which gives them their header.
    pub(super) fn morph_index(&mut self, g: &GcaMorph, like: &Mri) -> Result<[Mri; 3], Stop> {
        let mut index = [
            self.new_with_header(like, types::FLOAT, 1)?,
            self.new_with_header(like, types::FLOAT, 1)?,
            self.new_with_header(like, types::FLOAT, 1)?,
        ];
        let mut control = self.new_with_header(like, types::UCHAR, 1)?;
        let n = [like.geom.width, like.geom.height, like.geom.depth].map(|e| e.max(0) as usize);
        let threads = self.io.threads;
        if n.contains(&0) {
            return Ok(index);
        }
        let slice = n[0] * n[1];
        let mut sums: Vec<Sums> = larmorx_core::pages::zeros(slice * n[2]);
        // each thread adds every node to its own slices, in the nodes' order
        let share = n[2].div_ceil(threads.max(1));
        let slabs = Mutex::new(sums.chunks_mut(share * slice).enumerate());
        on_threads(threads, &|| {
            loop {
                let next = slabs.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((k, to)) = next else { return };
                splat(g, n, k * share, to);
            }
        });
        let marks = control.voxels.as_deref_mut().unwrap_or_default();
        for (v, mark) in sums.iter().zip(marks) {
            // (a count of 0.1 or more)
            *mark = u8::from(v[3] >= 0.1);
        }
        for (k, m) in index.iter_mut().enumerate() {
            let to = m.voxels.as_deref_mut().unwrap_or_default();
            for (to, v) in to.as_chunks_mut::<4>().0.iter_mut().zip(&sums) {
                *to = if v[3] == 0.0 { v[k] } else { v[k] / v[3] }.to_le_bytes();
            }
        }
        drop(sums);
        for (m, name) in index.iter_mut().zip(["x", "y", "z"]) {
            if self.gdiag & DIAG_SHOW != 0 && self.gdiag & DIAG_VERBOSE != 0 {
                self.put_out(format!("performing soap bubble of {name} indices...\n").as_bytes());
            }
            self.mri_voronoi_diagram(m, &mut control, Dst::Src, threads)?;
            self.mri_soap_bubble(m, &mut control, Dst::Src, 50, 1.0, threads)?;
        }
        Ok(index)
    }

    /// `GCAMinvert(morph, volume)` (§144, item 4): the inverse made on the volume's grid, when there is none yet.
    pub fn gcam_invert(&mut self, g: &mut GcaMorph, volume: &Mri) -> Result<(), Stop> {
        if g.inverse.is_some() {
            return Ok(());
        }
        let v = [volume.geom.width, volume.geom.height, volume.geom.depth];
        let i = [g.image.width, g.image.height, g.image.depth];
        if v != i {
            let t = format!(
                "mri passed volume size ( {} {} {} ) is different from the one used to create M3D data ( {} {} {} )\n",
                v[0], v[1], v[2], i[0], i[1], i[2]
            );
            self.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        let index = self.morph_index(g, volume)?;
        g.inverse = Some(Box::new(index));
        Ok(())
    }
}
