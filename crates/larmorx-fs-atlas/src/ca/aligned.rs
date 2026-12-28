// SPDX-License-Identifier: Apache-2.0
//! One renormalisation by structure alignment (§4.9 of `specs/freesurfer-mri-ca-register.md`) of every input, one after
//! the other: `mri_ca_label`'s and `mri_ca_register`'s.

use larmorx_core::defects::{FS_279, FS_341};
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::Mri;

use crate::ca::moved::{Moved, Onto};
use crate::ca::ventricles::Shapes;
use crate::em::cli::Rows;
use crate::em::program::{End, line};
use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::Place;
use crate::renorm::{self, Scales, Stores, Structures};

/// How the structures are found in the images.
pub enum How<'a> {
    /// By each voxel's prior point; per input what an earlier pass found.
    Map(&'a mut [Option<Structures>]),
    /// Each moved onto the image by an affine of its own (§4.9a).
    Moved(Apart<'a>),
}

/// The structures moved one by one.
pub struct Apart<'a> {
    pub like: &'a Mri,
    /// Every input's values, one image after the other.
    pub all: &'a [f32],
    /// `mri_ca_label -bigventricles`' own start of the ventricles.
    pub ventricles: Option<Shapes<'a>>,
    /// Whether the cortex is moved as its side's white matter.
    pub cortex_with_white: bool,
    /// The labels whose fit was kept in the last input, by number, each with its transform.
    pub kept: &'a mut Vec<(u16, Rows)>,
}

/// The images, each voxel's prior point, how the images store their values, and each class's prior.
pub struct Of<'a> {
    pub images: &'a [&'a Image],
    pub point: &'a [u32],
    pub stores: Stores,
    pub weights: &'a [f32],
}

/// The atlas's means fitted to each input; the last input's scales, or nothing where `EXIT_AFTER_INT` ends the
/// program after the first.
pub fn pass(
    p: &mut Process,
    atlas: &mut Atlas,
    of: &Of<'_>,
    files: (&[u8], &Place),
    mut how: How<'_>,
) -> Result<Option<Scales>, End> {
    line(p, "renormalizing by structure alignment....");
    let inputs = of.images.len();
    let border = &of.images[0].data[..];
    let mut last: Option<Scales> = None;
    for (f, &image) in of.images.iter().enumerate() {
        // (FreeSurfer makes the atlas's histograms of the first input's means for every input)
        let first: Option<Vec<f32>> = (f > 0 && p.mode().reproduce()).then(|| {
            let means = atlas.class_mean.iter();
            means.step_by(inputs).copied().collect()
        });
        let with = renorm::Input {
            number: f,
            first,
            peaks: last.map(|sc| sc.peak),
        };
        let sc = match &mut how {
            How::Map(found) => {
                let known = found[f].take();
                atlas.with_input(f, |atlas| {
                    let (point, stores) = (of.point, of.stores);
                    let mut own = Structures::new(atlas, image, point, stores, known, Some(border));
                    if f > 0 && stores == Stores::Bytes && p.mode().reproduce() {
                        own.empty();
                    }
                    let sc = renorm::align_input(p, atlas, &mut own, of.weights, files, with);
                    found[f] = Some(own);
                    sc
                })
            }
            How::Moved(apart) => {
                let start = p.mri_get_voxel_to_voxel_xform(apart.like, apart.like)?;
                let onto = Onto {
                    image,
                    all: apart.all,
                    input: f,
                };
                let mut found = Moved::new(atlas, onto, of.point, of.stores, start);
                // (the ventricles' own start, `specs/mri_ca_label.md` §5.18)
                found.ventricles = apart.ventricles;
                found.cortex_with_white = apart.cortex_with_white;
                let sc = atlas.with_input(f, |atlas| {
                    renorm::align_input(p, atlas, &mut found, of.weights, files, with)
                });
                *apart.kept = found.kept();
                sc
            }
        }
        .map_err(End::Status)?;
        if p.env.get("EXIT_AFTER_INT").is_some() {
            return Ok(None);
        }
        last = Some(sc);
    }
    if inputs > 1 {
        p.note(
            &FS_279,
            "-align with several inputs: each input's atlas histograms from its own means",
        );
        if of.stores == Stores::Bytes {
            p.note(
                &FS_341,
                "-align with several inputs of bytes: the structures of the second and later ones",
            );
        }
    }
    Ok(last)
}
