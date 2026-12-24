// SPDX-License-Identifier: Apache-2.0
//! A morph's file read as a volume (§142, items 1 and 9): its displacements as three frames, or one field of its nodes.
//! GLIBC-07.

use super::super::format::cstr;
use super::super::pargz::on_threads;
use super::*;

/// What the frame asked for shows.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Displacement,
    One(i32),
}

impl Process {
    /// A GCA morph's file as a volume (§142): its displacements, or the field `frame` of its nodes.
    pub(in crate::io) fn morph_read(
        &mut self,
        name: &[u8],
        frame: Option<i32>,
    ) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let field = frame.map_or(Field::Displacement, Field::One);
        let Some(mut g) = self.morph_open(name)? else {
            let b = [b"MRIread(", name, b"): could not read .m3z\n"].concat();
            self.error_printf(codes::BAD_PARM, &b);
            return Ok(None);
        };
        let needed = matches!(field, Field::One(16..=22));
        self.morph_settle(&mut g, needed);
        if g.kind == TYPE_RAS {
            self.morph_to_voxels(&mut g);
        }
        self.morph_volume(&g, field).map(Some)
    }

    /// The volume of a morph (item 9).
    fn morph_volume(&mut self, g: &GcaMorph, field: Field) -> Result<Mri, Stop> {
        let [w, h, _] = g.size;
        let frames = match field {
            Field::Displacement => 3,
            Field::One(f) => {
                self.put_out(
                    format!("reading 'frame' # {f} from gcam (see gcamorph.h for definitions)\n")
                        .as_bytes(),
                );
                1
            }
        };
        let mut m =
            self.mri_alloc_sequence(g.asked[0], g.asked[1], g.asked[2], types::FLOAT, frames)?;
        let atlas: VolGeom = g.atlas.to_vol_geom();
        let v = &mut m.geom;
        (v.x, v.y, v.z, v.c) = (atlas.x, atlas.y, atlas.z, atlas.c);
        let s = g.spacing as f32;
        // with the ends, the thickness and the pixel size that follow (observed)
        self.mri_set_resolution(
            &mut m,
            mul32(atlas.xsize, s),
            mul32(atlas.ysize, s),
            mul32(atlas.zsize, s),
        )?;
        let mut voxels = m.voxels.take().unwrap_or_default();
        match field {
            Field::Displacement => {
                self.morph_displacements(g, &mut voxels);
            }
            Field::One(f @ (7..=9)) => return self.morph_node_coordinates(g, f),
            Field::One(f) => {
                let to = voxels.as_chunks_mut::<4>().0;
                for (i, [x, y, z]) in g.walk() {
                    let v = self.morph_field(g, f, i)?;
                    to[(z * h + y) * w + x] = v.to_bits().to_le_bytes();
                }
            }
        }
        m.voxels = Some(voxels);
        Ok(m)
    }

    /// The node coordinates (frames 7, 8 and 9) on the image's grid, through the morph's inverse: each node's place in the
    /// grid added around its position in the image, the rest filled from there (`specs/freesurfer-filter.md` §24).
    fn morph_node_coordinates(&mut self, g: &GcaMorph, f: i32) -> Result<Mri, Stop> {
        let image: VolGeom = g.image.to_vol_geom();
        let n = [image.width, image.height, image.depth];
        if n.iter().any(|&e| e <= 0) {
            let [w, h, d] = n;
            let t = format!(
                "GCAMmorphFieldFromAtlas: the image ({w} x {h} x {d}) has no voxels (FreeSurfer crashes here)"
            );
            self.error_exit(codes::BAD_PARM, t.as_bytes())?;
        }
        let mut out = self.mri_alloc_sequence(n[0], n[1], n[2], types::FLOAT, 1)?;
        let v = &mut out.geom;
        (v.x, v.y, v.z, v.c) = (image.x, image.y, image.z, image.c);
        self.mri_set_resolution(&mut out, image.xsize, image.ysize, image.zsize)?;
        let index = self.morph_index(g, &out)?;
        let field = (f - 7) as usize;
        let voxels = out.voxels.as_deref_mut().unwrap_or(&mut []);
        let index: Vec<&[[u8; 4]]> = index
            .iter()
            .map(|m| m.voxels.as_deref().unwrap_or(&[]).as_chunks::<4>().0)
            .collect();
        for (i, v) in voxels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let node: [i32; 3] =
                std::array::from_fn(|k| self.nint(widen(f32::from_le_bytes(index[k][i]))));
            if (0..3).all(|k| node[k] >= 0 && (node[k] as usize) < g.size[k]) {
                let [x, y, z] = node.map(|c| c as usize);
                *v = (g.node_coordinates(g.at(x, y, z), [x, y, z])[field] as f32).to_le_bytes();
            }
        }
        Ok(out)
    }

    /// The three frames of displacements, eight slices at a time.
    fn morph_displacements(&mut self, g: &GcaMorph, voxels: &mut [u8]) {
        const SLICES: usize = 8;
        let [w, h, d] = g.size;
        if w * h * d == 0 {
            return;
        }
        let slab = SLICES * w * h * 4;
        let mut frames = Vec::new();
        for (f, v) in voxels.chunks_exact_mut(w * h * d * 4).enumerate() {
            frames.extend(
                v.chunks_mut(slab)
                    .enumerate()
                    .map(|(k, v)| (f, k * SLICES, v)),
            );
        }
        let left = Mutex::new(frames.into_iter());
        on_threads(self.io.threads, &|| {
            loop {
                let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((f, first, to)) = next else { return };
                let to = to.as_chunks_mut::<4>().0;
                let count = to.len() / (w * h);
                for y in 0..h {
                    for x in 0..w {
                        let i = g.at(x, y, first);
                        let (now, orig) = (&g.now[i..i + count], &g.orig[i..i + count]);
                        for (k, (now, orig)) in now.iter().zip(orig).enumerate() {
                            let v = narrow(sub64(now[f], widen(orig[f])));
                            to[(k * h + y) * w + x] = v.to_bits().to_le_bytes();
                        }
                    }
                }
            }
        });
    }

    /// One field of a node (item 9).
    fn morph_field(&mut self, g: &GcaMorph, f: i32, i: usize) -> Result<f32, Stop> {
        let state = g.invalid[i];
        // (the frames that show a volume had them computed)
        let volumes = || match &g.volumes {
            Volumes::Held(a) => [a.area[i], a.next[i], a.previous[i]],
            _ => [0.0; 3],
        };
        let smaller = || {
            let [_, n, p] = volumes();
            if n < p { n } else { p }
        };
        let jacobian = || {
            let o = g.original.at(0, i);
            if widen(o).abs() < EPSILON {
                1.0
            } else {
                div32(volumes()[0], o)
            }
        };
        Ok(match f {
            0..=2 | 10 | 23 => 0.0,
            3 => g.labels.as_ref().map_or(0, |l| l[i]) as f32,
            4..=6 => g.orig[i][f as usize - 4],
            13..=15 => narrow(g.now[i][f as usize - 13]),
            16 => jacobian(),
            17 => volumes()[0],
            18 => g.original.at(0, i),
            19 => {
                let turned = |o: f32, v: f32| o > 0.0 && v <= 0.0;
                let [_, next, previous] = volumes();
                let negative = state != POSITION_INVALID
                    && (turned(g.original.at(1, i), next) || turned(g.original.at(2, i), previous));
                f32::from(u8::from(negative))
            }
            20 if state == VALID => smaller(),
            21 if state == VALID => {
                let v = smaller();
                if v > 1.0 {
                    0.0
                } else {
                    use larmorx_core::math::{log10f, log10f_glibc};
                    let l = self.libmf("log10f", v.abs(), log10f, log10f_glibc);
                    if v > 0.0 { -l } else { l }
                }
            }
            20 | 21 => 0.0,
            22 => {
                let j = jacobian();
                if j < 0.0 {
                    -100.0
                } else {
                    use larmorx_core::math::{logf, logf_glibc};
                    self.libmf("logf", j, logf, logf_glibc)
                }
            }
            24 => f32::from(state),
            _ => {
                let t = format!("GCAMwriteMRI({f}): unknown which parameter");
                self.error_exit(codes::BAD_PARM, t.as_bytes())?;
                0.0
            }
        })
    }
}
