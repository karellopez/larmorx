// SPDX-License-Identifier: Apache-2.0
//! Transforms as the atlas programs take them (`TRANSFORM`, `specs/freesurfer-io.md` §144, §150, §154, §158): one type
//! over a linear transform array and a GCA morph, read by name, sampled at a point, applied to a volume, inverted,
//! converted, composed and written. Built so far: every part of it for the linear arrays; a morph's name is refused.

use larmorx_core::defects::{FS_858, FS_859, FS_928};

use crate::clib::printf::sprintf_f64;
use crate::maths::Returned;
use crate::maths::matrix::{Matrix, real_point_f};
use crate::mri::lta::lta_type;
use crate::mri::{Lta, Mri, VolGeom};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::ltachain::LtaInto;
use crate::volume::ltaconv::ComposeInto;
use crate::volume::ltaread::FileSystem;
use crate::volume::talairach::transform_with_matrix;
use crate::volume::{Dst, VolOut};

/// A transform.
#[derive(Clone, Debug, PartialEq)]
pub struct Transform {
    /// Its type: the array's when it was read (0 voxel to voxel, 1 RAS to RAS, 2 physical voxels, 14 register.dat, 15 FSL,
    /// 21 coronal RAS).
    pub kind: i32,
    pub array: Lta,
}

/// How a point is read from a transform's image side (`TransformSample`, `TransformSampleReal`, `TransformSampleReal2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    /// Between the voxels.
    Linear,
    /// At the nearest voxel; an array's results are never below 0.
    Nearest,
    /// Between the voxels in double precision; an array's results are never below 0.
    Double,
}

/// A call's status and the point it gives, when it gives one.
pub type Sampled = (i32, Option<[f32; 3]>);

impl Transform {
    fn of(array: Lta) -> Transform {
        Transform {
            kind: array.kind,
            array,
        }
    }
}

impl Process {
    /// FS-859: an array without transforms where FreeSurfer reads its first one: the program ends.
    fn first_transform(&mut self, t: &Transform, who: &str) -> Result<(), Stop> {
        if !t.array.xforms.is_empty() {
            return Ok(());
        }
        self.note(
            &FS_859,
            format!(
                "{who}: an array without transforms ended the program (FreeSurfer reads past it)"
            ),
        );
        let text = format!(
            "{who}: the transform array holds no transform (FreeSurfer reads past it here)"
        );
        self.error_exit(codes::BAD_PARM, text.as_bytes())
    }

    /// `TransformAlloc(type, volume)` (§144, item 1): one identity transform centred on the volume's bright voxels.
    pub fn transform_alloc(
        &mut self,
        kind: i32,
        volume: Option<&Mri>,
    ) -> Result<Option<Transform>, Stop> {
        if kind == lta_type::MORPH_3D_TYPE {
            self.error_printf(
                codes::UNSUPPORTED,
                b"TransformAlloc(MORPH_3D_TYPE): unsupported",
            );
            return Ok(None);
        }
        // (the array itself keeps the type a new one has, voxel to voxel)
        let array = self.lta_alloc(1, volume)?;
        Ok(Some(Transform { kind, array }))
    }

    /// `TransformRead(name)` (§144, item 2): the transform a file holds, or nothing after a message.
    pub fn transform_read(&mut self, name: &[u8]) -> Result<Option<Transform>, Stop> {
        let kind = self.transform_file_name_type(name);
        if kind == lta_type::MORPH_3D_TYPE
            && crate::strings::file_name_only(name) != b"identity.nofile"
        {
            let text = [
                b"TransformRead(",
                name,
                b"): larmorx does not read GCA morphs as transforms yet\n",
            ]
            .concat();
            self.error_printf(codes::UNSUPPORTED, &text);
            return Ok(None);
        }
        let Some(array) = self.lta_read_ex_type(name, kind, &mut FileSystem)? else {
            return Ok(None);
        };
        if array.kind == lta_type::MORPH_3D_TYPE {
            self.note(
                &FS_858,
                "a linear transform file of the morph's type refused (FreeSurfer then uses it as a morph)",
            );
            let text = [
                b"TransformRead(",
                name,
                b"): the linear transform has the morph's type 11 (FreeSurfer then uses it as a morph)",
            ]
            .concat();
            self.error_printf(codes::BAD_FILE, &text);
            return Ok(None);
        }
        Ok(Some(Transform::of(array)))
    }

    /// `TransformInvert(transform, volume)` (§144, item 4): the inverse transforms filled; 0.
    pub fn transform_invert(&mut self, t: &mut Transform) -> Result<i32, Stop> {
        self.lta_fill_inverse(&mut t.array)?;
        Ok(codes::NONE)
    }

    /// `TransformSwapInverse(transform)`: the transforms and their inverses exchanged; 0.
    pub fn transform_swap_inverse(&mut self, t: &mut Transform) -> i32 {
        std::mem::swap(&mut t.array.xforms, &mut t.array.inv_xforms);
        codes::NONE
    }

    /// An array turned voxel to voxel before a sample (§144, item 5), with its lines.
    fn array_to_voxels(&mut self, t: &mut Transform) -> Result<(), Stop> {
        if t.array.kind == lta_type::LINEAR_VOX_TO_VOX {
            return Ok(());
        }
        self.put_out(b"Converting to LTA type LINEAR_VOXEL_TO_VOXEL...\n");
        self.lta_change_type(&mut t.array, lta_type::LINEAR_VOX_TO_VOX)?;
        self.put_out(b"After conversion:\n");
        for i in 0..t.array.xforms.len() {
            if let Some(m) = t.array.xforms[i].m_l.clone() {
                let text = self.matrix_ascii_write(&m);
                self.put_out(&text);
            }
        }
        Ok(())
    }

    /// `m * (x, y, z, 1)` in single precision.
    fn times(&mut self, m: Option<&Matrix>, p: [f32; 3]) -> Result<Option<[f32; 3]>, Stop> {
        let v = [p[0], p[1], p[2], 1.0];
        if let Some(m) = m.filter(|m| !m.is_complex() && m.rows == 4 && m.cols == 4) {
            let [x, y, z, _] = real_point_f(m, v);
            return Ok(Some([x, y, z]));
        }
        let mut column = Matrix::zeros(4, 1, crate::maths::matrix::MATRIX_REAL);
        for (r, v) in v.into_iter().enumerate() {
            column.set(r as i32 + 1, 1, v);
        }
        Ok(match self.matrix_multiply(m, Some(&column), None)? {
            Returned::New(o) => Some([o.at(1, 1), o.at(2, 1), o.at(3, 1)]),
            _ => None,
        })
    }

    /// An image's voxel in the atlas (§144, item 6).
    pub fn transform_sample(
        &mut self,
        t: &mut Transform,
        p: [f32; 3],
        how: Sample,
    ) -> Result<Sampled, Stop> {
        let who = match how {
            Sample::Linear => "TransformSample",
            Sample::Nearest => "TransformSampleReal",
            Sample::Double => "TransformSampleReal2",
        };
        self.first_transform(t, who)?;
        self.array_to_voxels(t)?;
        let mut q = self.times(t.array.xforms[0].m_l.as_ref(), p)?;
        if how != Sample::Linear {
            q = q.map(|q| q.map(|v| if v < 0.0 { 0.0 } else { v }));
        }
        Ok((codes::NONE, q))
    }

    /// `TransformSampleInverse(transform, x, y, z)` (item 7): an atlas's voxel in the image. An array gives its inverse
    /// transform as it stands: the identity until [`Process::transform_invert`] made it.
    pub fn transform_sample_inverse(
        &mut self,
        t: &mut Transform,
        p: [i32; 3],
    ) -> Result<Sampled, Stop> {
        self.sample_back(t, p.map(|v| v as f32), "TransformSampleInverse")
    }

    /// `TransformSampleInverseFloat(transform, x, y, z)` (item 7).
    pub fn transform_sample_inverse_float(
        &mut self,
        t: &mut Transform,
        p: [f32; 3],
    ) -> Result<Sampled, Stop> {
        self.sample_back(t, p, "TransformSampleInverseFloat")
    }

    fn sample_back(&mut self, t: &mut Transform, p: [f32; 3], who: &str) -> Result<Sampled, Stop> {
        self.first_transform(t, who)?;
        self.array_to_voxels(t)?;
        let q = self.times(t.array.inv_xforms[0].m_l.as_ref(), p)?;
        Ok((codes::NONE, q))
    }

    /// `TransformSampleInverseVoxel` (item 7): the nearest voxel of an image of these extents, and `ERROR_BADPARM` when
    /// it had to be moved into the image.
    pub fn transform_sample_inverse_voxel(
        &mut self,
        t: &mut Transform,
        extent: [i32; 3],
        p: [i32; 3],
    ) -> Result<(i32, [i32; 3]), Stop> {
        let (mut status, q) = self.transform_sample_inverse(t, p)?;
        let mut v = [0; 3];
        for (k, q) in q.unwrap_or_default().into_iter().enumerate() {
            let n = self.nint(sse::widen(q));
            v[k] = n;
            if n >= extent[k] {
                v[k] = extent[k] - 1;
            }
            if n < 0 {
                v[k] = 0;
            }
            if v[k] != n {
                status = codes::BAD_PARM;
            }
        }
        Ok((status, v))
    }

    /// `TransformSampleDirection(transform, p, n)` (item 8): the direction `n` at `p` in the atlas, of length 1.
    pub fn transform_sample_direction(
        &mut self,
        t: &mut Transform,
        p: [f32; 3],
        n: [f32; 3],
    ) -> Result<Sampled, Stop> {
        let far = [0, 1, 2].map(|k| sse::add32(p[k], sse::mul32(2.0, n[k])));
        let (_, a) = self.transform_sample(t, p, Sample::Nearest)?;
        let (_, b) = self.transform_sample(t, far, Sample::Nearest)?;
        let (Some(a), Some(b)) = (a, b) else {
            return Ok((codes::NONE, None));
        };
        let d = [0, 1, 2].map(|k| sse::sub32(b[k], a[k]));
        let squares = d.map(|v| sse::mul32(v, v));
        let len = sse::sqrt32(sse::add32(sse::add32(squares[0], squares[1]), squares[2]));
        Ok((codes::NONE, Some(d.map(|v| sse::div32(v, len)))))
    }

    /// `TransformSourceVoxelToAtlas(transform, volume, x, y, z)` (item 9).
    pub fn transform_source_voxel_to_atlas(
        &mut self,
        t: &Transform,
        p: [i32; 3],
    ) -> Result<(i32, Option<[f64; 3]>), Stop> {
        if t.kind != lta_type::LINEAR_VOX_TO_VOX {
            self.error_exit(
                codes::BAD_PARM,
                b"RFAsourceVoxelToNode: needs vox-to-vox transform",
            )?;
            return Ok((codes::BAD_PARM, None));
        }
        self.first_transform(t, "TransformSourceVoxelToAtlas")?;
        let [x, y, z] = p.map(f64::from);
        let q = t.array.xforms[0]
            .m_l
            .as_ref()
            .and_then(|m| transform_with_matrix(m, x, y, z));
        Ok((codes::NONE, q))
    }

    /// `TransformGetSrcVolGeom` (item 10): the image's geometry.
    pub fn transform_src_geometry(&mut self, t: &Transform) -> Result<VolGeom, Stop> {
        self.first_transform(t, "TransformGetSrcVolGeom")?;
        Ok(t.array.xforms[0].src.copied())
    }

    /// `TransformGetDstVolGeom` (item 10): the atlas's geometry.
    pub fn transform_dst_geometry(&mut self, t: &Transform) -> Result<VolGeom, Stop> {
        self.first_transform(t, "TransformGetDstVolGeom")?;
        Ok(t.array.xforms[0].dst.copied())
    }

    /// `TransformWrite(transform, name)` (§150, item 1): the writer's status.
    pub fn transform_write(&mut self, t: &Transform, name: &[u8]) -> Result<i32, Stop> {
        self.lta_write_ex(&t.array, name)
    }

    /// `TransformCopy(transform, NULL)` (§150, item 2).
    pub fn transform_copy(&mut self, t: &Transform) -> Result<Option<Transform>, Stop> {
        Ok(match self.lta_copy(&t.array, None)? {
            Returned::New(array) => Some(Transform {
                kind: t.kind,
                array,
            }),
            _ => None,
        })
    }

    /// `TransformApplyType(transform, src, dst, interp)` (§150, item 3): `src` onto the atlas, into `dst` when given.
    pub fn transform_apply_type(
        &mut self,
        t: &mut Transform,
        src: &mut Mri,
        dst: Option<&mut Mri>,
        interp: i32,
    ) -> Result<VolOut, Stop> {
        self.lta_transform_interp(src, dst, &mut t.array, interp)
    }

    /// `TransformApply(transform, src, dst)`: a new volume, between the voxels (`dst` is never used).
    pub fn transform_apply(&mut self, t: &mut Transform, src: &mut Mri) -> Result<VolOut, Stop> {
        self.lta_transform(src, None, &mut t.array)
    }

    /// `TransformCreateDensityMap(transform, src, dst)` (§150): [`Process::transform_apply`], scaled by the first
    /// transform's change of volume.
    pub fn transform_density_map(
        &mut self,
        t: &mut Transform,
        src: &mut Mri,
    ) -> Result<VolOut, Stop> {
        let out = self.transform_apply(t, src)?;
        self.first_transform(t, "TransformCreateDensityMap")?;
        let det = match t.array.xforms[0].m_l.clone() {
            Some(m) => self.matrix_determinant(&m),
            None => 0.0,
        };
        let text = [
            b"scaling volume by ",
            &sprintf_f64(b"%2.3f", sse::widen(det))[..],
            b"...\n",
        ]
        .concat();
        self.put_out(&text);
        let mut m = match out {
            VolOut::New(m) => m,
            VolOut::Nothing => {
                self.note(
                    &FS_928,
                    "the density map of a transform that gives no volume: none (FreeSurfer crashes)",
                );
                return Ok(VolOut::Nothing);
            }
            o => return Ok(o),
        };
        self.mri_scalar_mul(&mut m, Dst::Src, det)?;
        Ok(VolOut::New(m))
    }

    /// `TransformApplyInverseType(transform, src, dst, interp)` (§154, item 1): `src` back onto the image.
    pub fn transform_apply_inverse_type(
        &mut self,
        t: &mut Transform,
        src: &mut Mri,
        dst: Option<&mut Mri>,
        interp: i32,
    ) -> Result<VolOut, Stop> {
        self.lta_fill_inverse(&mut t.array)?;
        self.lta_inverse_transform_interp(src, dst, &mut t.array, interp)
    }

    /// `TransformRas2Vox(transform, src, dst)` (§154, item 2); 0.
    pub fn transform_ras_to_vox(
        &mut self,
        t: &mut Transform,
        src: Option<&Mri>,
        dst: Option<&Mri>,
    ) -> Result<i32, Stop> {
        if src.is_none() && t.array.kind != lta_type::LINEAR_VOX_TO_VOX {
            self.note(
                &FS_928,
                "a linear transform taken to voxels without a source volume refused (FreeSurfer crashes)",
            );
            self.error_printf(
                codes::BAD_PARM,
                b"TransformRas2Vox: a linear transform needs a source volume (FreeSurfer crashes here)",
            );
            return Ok(codes::BAD_PARM);
        }
        t.kind = lta_type::LINEAR_VOX_TO_VOX;
        self.lta_ras_to_voxel_xform(&mut t.array, src, dst)
    }

    /// `TransformVox2Ras(transform, src, dst)` (§154, item 3); 0.
    pub fn transform_vox_to_ras(
        &mut self,
        t: &mut Transform,
        src: Option<&Mri>,
        dst: Option<&Mri>,
    ) -> Result<i32, Stop> {
        t.kind = lta_type::LINEAR_RAS_TO_RAS;
        self.lta_voxel_to_ras_xform(&mut t.array, src, dst)
    }

    /// `TransformCompose(src, left, right, NULL)` (§154, item 4): a new transform of the source's type.
    pub fn transform_compose(
        &mut self,
        t: &mut Transform,
        left: Option<&Matrix>,
        right: Option<&Matrix>,
    ) -> Result<Option<Transform>, Stop> {
        let Some(mut new) = self.transform_alloc(t.kind, None)? else {
            return Ok(None);
        };
        self.lta_compose(
            &mut t.array,
            left,
            right,
            ComposeInto::Given(&mut new.array),
        )?;
        Ok(Some(new))
    }

    /// `TransformCompose(src, left, right, src)`: into the transform itself.
    pub fn transform_compose_in_place(
        &mut self,
        t: &mut Transform,
        left: Option<&Matrix>,
        right: Option<&Matrix>,
    ) -> Result<(), Stop> {
        self.lta_compose(&mut t.array, left, right, ComposeInto::Itself)?;
        Ok(())
    }

    /// `TransformConcat(transforms, n)` (§158, item 1): one transform for all, the first applied to an image first. An
    /// earlier array may be inverted to meet the next.
    pub fn transform_concat(&mut self, all: &mut [Transform]) -> Result<Option<Transform>, Stop> {
        let Some((last, earlier)) = all.split_last_mut() else {
            self.error_exit(codes::BAD_PARM, b"TransformConcat(): no transform passed")?;
            return Ok(None);
        };
        let Some(mut out) = self.transform_copy(last)? else {
            return Ok(None);
        };
        for t in earlier.iter_mut().rev() {
            let Some(array) = self.lta_concat2(&mut t.array, &mut out.array, false)? else {
                self.error_exit(
                    codes::BAD_PARM,
                    b"ERROR: TransformConcat(): LTAs do not match",
                )?;
                return Ok(None);
            };
            out.array = array;
        }
        Ok(Some(out))
    }

    /// `TransformInvertReplace(transform, volume)` (§158, item 3): the transform becomes its inverse.
    pub fn transform_invert_replace(&mut self, t: &mut Transform) -> Result<(), Stop> {
        self.lta_invert(&mut t.array, LtaInto::Itself)?;
        Ok(())
    }
}
