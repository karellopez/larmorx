// SPDX-License-Identifier: Apache-2.0
//! Morphs composed with morphs and with linear arrays, and inverted in place (§158). FS-934, FS-935 and FS-936.

use larmorx_core::defects::{FS_934, FS_935, FS_936};

use super::sample::Place;
use super::write::times_double;
use super::*;
use crate::mri::Lta;
use crate::mri::lta::lta_type;
use crate::volume::ltachain::LtaInto;
use crate::volume::vgcopy::VG_IS_EQUAL_THRESHOLD;

/// One transform of an array, voxel to voxel with its inverse: the geometries it joins and the inverse's matrix.
struct One {
    src: StoredGeom,
    dst: StoredGeom,
    back: Option<Matrix>,
}

impl Process {
    /// The end of the program where FreeSurfer goes on with what it did not get.
    fn morph_crash(
        &mut self,
        defect: &'static larmorx_core::defects::Defect,
        why: &str,
    ) -> Result<(), Stop> {
        self.note(
            defect,
            format!("{why}: the program ended (FreeSurfer crashes)"),
        );
        self.error_exit(
            codes::BAD_PARM,
            format!("{why} (FreeSurfer crashes here)").as_bytes(),
        )
    }

    /// `GCAMconcat2(first, second)` (item 1): `second` after `first`, in `second` itself. `first` may be taken to voxels.
    pub(in crate::io) fn morph_concat2(
        &mut self,
        first: &mut GcaMorph,
        second: &mut GcaMorph,
    ) -> Result<(), Stop> {
        let (a, b) = (first.atlas.to_vol_geom(), second.image.to_vol_geom());
        if self.vg_is_equal(&a, &b, VG_IS_EQUAL_THRESHOLD) == 0 {
            self.error_exit(
                codes::BAD_PARM,
                b"ERROR: GCAMconcat2(): geometry does not match",
            )?;
        }
        for (g, n) in [(&mut *first, 1), (&mut *second, 2)] {
            if g.kind == TYPE_RAS {
                self.put_out(
                    format!("GCAMconcat2(): converting GCAM {n} from GCAM_RAS to GCAM_VOX\n")
                        .as_bytes(),
                );
                self.morph_ras_to_vox(g, None)?;
            }
        }
        self.morph_volumes(second);
        second.image.assign(&first.image);
        second.inverse = None;
        second.kind = TYPE_VOX;
        let [_, h, d] = second.size;
        for i in 0..second.len() {
            let own = [i / (h * d), i / d % h, i % d].map(|v| v as i32);
            match first.place(first.in_grid(second.now[i].map(narrow))) {
                Place::At(q) => {
                    second.now[i] = q.map(widen);
                    second.orig[i] = own.map(|v| v.wrapping_mul(second.spacing) as f32);
                    if let Some(c) = &mut second.coordinates {
                        c[i] = own;
                    }
                }
                Place::Outside => {
                    second.now[i] = [0.0; 3];
                    second.orig[i] = [0.0; 3];
                    second.invalid[i] = POSITION_INVALID;
                }
                Place::Nowhere => self.morph_nowhere()?,
            }
        }
        Ok(())
    }

    /// An array of [`Process::morph_concat3`] as one transform, turned round when it starts (`which` 2) or ends (1) at the
    /// other end of the morph; an identity on `own` without one.
    fn morph_array(
        &mut self,
        array: Option<&Lta>,
        which: i32,
        own: &StoredGeom,
    ) -> Result<One, Stop> {
        let geometry = own.to_vol_geom();
        let Some(array) = array else {
            let mut m = Matrix::zeros(4, 4, crate::maths::matrix::MATRIX_REAL);
            for k in 1..=4 {
                m.set(k, k, 1.0);
            }
            return Ok(One {
                src: own.clone(),
                dst: own.clone(),
                back: Some(m),
            });
        };
        let Some(mut one) = self.lta_reduce(array)? else {
            self.morph_crash(
                &FS_934,
                "GCAMconcat3: an array whose transforms do not follow one another",
            )?;
            unreachable!("the program ended");
        };
        // the morph's end each side of the array must meet: the second array's source, the first one's destination
        let meets = |p: &mut Process, x: &crate::mri::LinearTransform, source: bool| {
            let g = if source { &x.src } else { &x.dst };
            p.vg_is_not_equal_thresh(&geometry, g, VG_IS_EQUAL_THRESHOLD)
        };
        let near = meets(self, &one.xforms[0], which == 2);
        let far = meets(self, &one.xforms[0], which == 1);
        if near != 0 && far == 0 {
            self.put_out(
                format!("WARNING: GCAMconcat3(): inverting LTA {which} to match geometry\n")
                    .as_bytes(),
            );
            self.lta_invert(&mut one, LtaInto::Itself)?;
        } else if near != 0 {
            if which == 2 {
                let t = [
                    b"Atlas volume geom ",
                    &sprintf_f64(b"%g", VG_IS_EQUAL_THRESHOLD)[..],
                    format!(" ({near}, {far}) \n").as_bytes(),
                ]
                .concat();
                self.put_out(&t);
                self.vg_print_obsolete(&geometry);
                self.error_exit(
                    codes::BAD_PARM,
                    b"ERROR: GCAMconcat3(): LTA 2 geometry does not match atlas src or dst",
                )?;
            } else {
                self.put_out(b"gcam->image vol geom\n");
                self.lta_dump_vol_geom(&geometry);
                self.error_exit(
                    codes::BAD_PARM,
                    b"ERROR: GCAMconcat3(): LTA 1 geometry does not match",
                )?;
            }
        }
        self.lta_change_type(&mut one, lta_type::LINEAR_VOX_TO_VOX)?;
        self.lta_fill_inverse(&mut one)?;
        let (x, back) = (&one.xforms[0], one.inv_xforms[0].m_l.clone());
        Ok(One {
            src: StoredGeom::from_vol_geom(&x.src),
            dst: StoredGeom::from_vol_geom(&x.dst),
            back,
        })
    }

    /// `GCAMconcat3(lta1, morph, lta2)` (item 2): a new morph, `first` applied to an image first, then the morph, then
    /// `second`. The morph may be taken to voxels.
    pub fn gcam_concat3(
        &mut self,
        first: Option<&Lta>,
        g: &mut GcaMorph,
        second: Option<&Lta>,
    ) -> Result<GcaMorph, Stop> {
        let second = self.morph_array(second, 2, &g.atlas)?;
        let first = self.morph_array(first, 1, &g.image)?;
        if g.spacing == 0 {
            self.morph_crash(&FS_935, "GCAMconcat3: a morph of spacing 0")?;
        }
        let to = &second.dst;
        let asked = [to.width, to.height, to.depth].map(|v| v.wrapping_div(g.spacing));
        self.morph_sizes(asked)?;
        let mut new = GcaMorph::new(asked, g.spacing);
        new.det = 0.0;
        new.image.assign(&first.src);
        new.atlas.assign(&second.dst);
        if g.kind == TYPE_RAS {
            self.put_out(b"GCAMconcat3(): converting from GCAM_RAS to GCAM_VOX\n");
            self.morph_ras_to_vox(g, None)?;
        }
        let n = new.size.iter().product::<usize>();
        new.orig = vec![[0.0; 3]; n];
        new.now = vec![[0.0; 3]; n];
        new.invalid = vec![VALID; n];
        let (Some(back), Some(before)) = (&second.back, &first.back) else {
            return Ok(new);
        };
        let mut lost = Vec::new();
        for (i, p) in new.walk() {
            let own = p.map(|v| (v as i32).wrapping_mul(new.spacing) as f32);
            match g.place(g.in_grid(times_double(back, own))) {
                Place::At(q) => {
                    new.now[i] = times_double(before, q).map(widen);
                    new.orig[i] = own;
                }
                Place::Outside => {
                    new.invalid[i] = POSITION_INVALID;
                    lost.push(i);
                }
                Place::Nowhere => self.morph_nowhere()?,
            }
        }
        if !lost.is_empty() {
            let mut c: Vec<[i32; 3]> = new.walk().map(|(_, p)| p.map(|v| v as i32)).collect();
            for i in lost {
                c[i] = [0; 3];
            }
            new.coordinates = Some(c);
        }
        Ok(new)
    }

    /// `TransformInvertReplace` of a morph (item 3): from the image to the atlas, one node a voxel of the image.
    pub(in crate::io) fn morph_invert_replace(
        &mut self,
        g: &mut GcaMorph,
        volume: Option<&Mri>,
    ) -> Result<(), Stop> {
        if let Some(v) = volume {
            g.image.take(&v.geom, 1);
        }
        let asked = [g.image.width, g.image.height, g.image.depth];
        let [w, h, d] = asked;
        self.put_out(format!("Allocating inv_gcam...({w}, {h}, {d})\n").as_bytes());
        self.morph_sizes(asked)?;
        let mut new = GcaMorph::new(asked, 1);
        new.det = 0.0;
        new.image.assign(&g.atlas);
        new.atlas.assign(&g.image);
        if g.inverse.is_none() {
            let name = g.image.name.cstr().to_vec();
            let Some(like) = self.mri_read_header(&name, ftype_unknown())? else {
                self.put_err(&[b"ERROR: reading ", &name[..], b"\n"].concat());
                self.morph_crash(
                    &FS_936,
                    "GCAMinvert: no volume to invert the morph on, so no morph",
                )?;
                return Ok(());
            };
            self.put_out(b"GCAMfillInverse: Must invert gcam explicitely! ");
            self.gcam_invert(g, &like)?;
        }
        let n = new.size.iter().product::<usize>();
        let mut coordinates = Vec::with_capacity(n);
        if let Some(index) = g.inverse.take() {
            let own = &index[0].geom;
            let n = [own.width, own.height].map(|e| e.max(0) as usize);
            let index = [0, 1, 2].map(|k: usize| {
                index[k]
                    .voxels
                    .as_deref()
                    .unwrap_or_default()
                    .as_chunks::<4>()
                    .0
            });
            for (_, [x, y, z]) in new.walk() {
                // (the inverse's own extent, when the volume given has another)
                let i = (z * n[1] + y) * n[0] + x;
                let v = index.map(|v| v.get(i).map_or(0.0, |b| f32::from_le_bytes(*b)));
                new.orig.push(v);
                new.now.push(v.map(widen));
                coordinates.push(v.map(|v| self.to_int(widen(v))));
            }
        }
        new.coordinates = Some(coordinates);
        new.invalid = vec![VALID; new.now.len()];
        *g = new;
        Ok(())
    }
}

/// A volume's format found by its name.
fn ftype_unknown() -> i32 {
    super::super::format::ftype::UNKNOWN
}
