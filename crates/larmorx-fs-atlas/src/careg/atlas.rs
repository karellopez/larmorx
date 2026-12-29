// SPDX-License-Identifier: Apache-2.0
//! The atlas before the registration, with every option that changes it, in FreeSurfer's order (its lines show it).

use larmorx_core::defects::{FS_343, FS_1411, FS_2321, FS_2324, FS_2325, FS_2328};
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;

use super::temporal::Points;
use crate::ca::field::Field;
use crate::ca::program::to_the_inputs;
use crate::ca::sequence::{self, Forth};
use crate::ca::several::Densities;
use crate::ca::table::Table;
use crate::ca::{acquisition, gaussian, moved, several};
use crate::cli::Settings;
use crate::em::cli::Rows;
use crate::em::program::{End, fatal, line, matrix, named};
use crate::em::{change, flash};
use crate::gca::Atlas;
use crate::mgh::Place;
use crate::program::{Run, map_of};
use crate::reg::Reg;
use crate::renorm::{Bins, Order, Stores};
use crate::{model, options, renorm};

/// An atlas file read, its reader's lines and errors; `what` names it when it cannot be (then status 255).
pub(crate) fn read(
    p: &mut Process,
    name: &[u8],
    place: &Place,
    closed: impl FnOnce(&mut Process) -> Vec<u8>,
) -> Result<Atlas, End> {
    let read = Atlas::read(name, place);
    for t in read.iter().flat_map(|a| &a.said) {
        line(p, t);
    }
    read.map_err(|e| {
        p.errno = e.errno;
        p.error_printf(codes::BAD_FILE, &e.message);
        let text = closed(p);
        fatal(p, codes::NO_FILE, &text)
    })
}

/// The atlas read (§4.2 step 1), its labels of one side or of the cerebellum removed, and what it holds brought to
/// the inputs' kind of image; the inputs scaled to it where it is of tissues or of FLASH images.
pub(crate) fn open(
    p: &mut Process,
    s: &Settings,
    name: &[u8],
    (input, sequences): (&mut Mri, &[flash::Sequence]),
    place: &Place,
) -> Result<Atlas, End> {
    named(p, "reading GCA '", name, "'...");
    let mut atlas = read(p, name, place, |_| {
        [b"mri_ca_register: could not open GCA ", name, b".\n"].concat()
    })?;
    let given = input.nframes.max(1) as usize;
    let sequenced = [flash::KIND_PARAMETERS, flash::KIND_FLASH].contains(&atlas.kind);
    let own = several::images(&atlas).min(atlas.ninputs);
    if own != given && !sequenced {
        p.errno = 0;
        let text =
            format!("mri_ca_register: must specify {own} inputs, not {given} for this atlas\n",);
        return Err(fatal(p, codes::BAD_PARM, text.as_bytes()));
    }
    // §4.11: the left hemisphere's removal first
    if s.rh {
        model::remove_hemisphere(&mut atlas, &model::LEFT_LABELS, 0x20);
    }
    if s.lh {
        model::remove_hemisphere(&mut atlas, &model::RIGHT_LABELS, 0x40);
    }
    if s.nocerebellum {
        model::remove_cerebellum(&mut atlas);
    }
    if let Some(mm) = s.smooth_atlas {
        atlas = gaussian::smooth(p, &atlas, mm);
    }
    if s.flash || sequenced {
        let mut of = sequences.to_vec();
        let [tr, te, angle] = s.sequence;
        if tr.is_some() || te.is_some() || angle.is_some() {
            p.note(
                &FS_1411,
                "-TR, -TE and -ALPHA, the sequence that the atlas is brought to",
            );
            if !p.mode().reproduce() {
                for one in &mut of {
                    one[0] = tr.map_or(one[0], |v| f64::from(v as f32));
                    one[1] = angle.map_or(one[1], f64::to_radians);
                    one[2] = te.map_or(one[2], |v| f64::from(v as f32));
                }
            }
        }
        line(
            p,
            format!("mapping GCA into {given}-dimensional FLASH space..."),
        );
        atlas = to_the_inputs(p, atlas, (input, &of), s.flash)?;
    }
    line(p, "freeing gibbs priors...done.");
    Ok(atlas)
}

/// An atlas that holds the image's derivatives beside its values: this program does not make them (FS-2328).
pub(crate) fn without_derivatives(
    p: &mut Process,
    atlas: &Atlas,
    images: usize,
) -> Result<(), End> {
    let all = atlas.ninputs;
    if several::images(atlas) == all {
        return Ok(());
    }
    if !p.mode().reproduce() {
        p.note(&FS_2328, "an atlas with the image's derivatives is refused");
        let text = b"mri_ca_register: the atlas holds the image's derivatives, which this program does not make";
        return Err(fatal(p, codes::BAD_PARM, text));
    }
    p.note(
        &FS_2328,
        "the derivatives are not made: the first image's values alone count",
    );
    // (of several images the crash comes after the first)
    for frame in images..if images > 1 { images + 1 } else { all } {
        p.errno = 0;
        let text = format!("MRIcopyFrame: dst frame #{frame} out of range (nframes={images})\n");
        p.error_printf(codes::BAD_PARM, text.as_bytes());
    }
    if images > 1 {
        p.flush();
        return Err(End::Status(139));
    }
    Ok(())
}

/// The atlas's means and variances changed as the options say (§4.2 steps 3 and 4, §4.11): `l` the input's voxels
/// to the atlas's. The points of `-TWM`.
pub(crate) fn change(
    p: &mut Process,
    s: &Settings,
    atlas: &mut Atlas,
    input: &mut Mri,
    l: &Rows,
    place: &Place,
) -> Result<Option<Points>, End> {
    if !s.use_variance {
        model::no_variances(atlas);
    }
    if s.no_bright {
        p.note(&FS_2324, "-NOBRIGHT ends the program");
        p.flush();
        if p.mode().reproduce() {
            return Err(End::Status(139));
        }
        p.put_err(b"mri_ca_register: -NOBRIGHT: FreeSurfer 8.2.0's program crashes with it on every image; nothing is done\n");
        return Err(End::Status(1));
    }
    if let Some(name) = &s.renormalize {
        change::renorm_file(p, atlas, name, "...", place)?;
    }
    if let Some([t1, seg]) = &s.example {
        change::example(p, atlas, (t1, seg), place)?;
    }
    let points = match &s.temporal_points {
        Some(name) => {
            let aligned = s.transform.is_some();
            let points = super::temporal::read(p, name, input, aligned, place)?;
            // (from the atlas as it stands here, before `-FLASH_PARMS`; blurred with the other voxels)
            super::temporal::fill(&points, input, atlas, l);
            Some(points)
        }
        None => None,
    };
    if let Some(name) = &s.tissue_file {
        let [tr, _, angle] = s.sequence;
        let of = (
            tr.map_or(input.tr, |v| v as f32),
            // (kept in single precision, as an image's own)
            angle.map_or(input.flip_angle, |v| f64::from(v.to_radians() as f32)),
        );
        change::tissue_file(p, atlas, name, of, place)?;
    }
    if let Some(sigma) = s.blur {
        super::inputs::blur(p, input, sigma);
    }
    if s.regularize > 0.0 {
        for t in model::regularize_covariances(atlas, s.regularize) {
            line(p, t);
        }
    }
    Ok(points)
}

/// What follows the making of the morph: `-RH`'s line and `-INSERT`. With an earlier morph (`given`) the line's point goes
/// through that morph's inverse, which has nothing outside the image: 0.
pub(crate) fn insert(
    p: &mut Process,
    s: &Settings,
    atlas: &mut Atlas,
    input: &Mri,
    l: &Rows,
    given: bool,
) -> Result<(), End> {
    if s.rh {
        let wide = if given {
            [[0.0; 4]; 4]
        } else {
            l.map(|r| r.map(f64::from))
        };
        line(p, options::rh_mapping_line(atlas.geometry.width, &wide));
    }
    let extent = [input.geom.width, input.geom.height, input.geom.depth].map(|v| v as usize);
    let classes = atlas.class_label.len();
    for one in &s.insertions {
        change::insert(p, atlas, one, l, extent);
    }
    if s.smooth_atlas.is_some() && atlas.class_label.len() > classes {
        p.note(
            &FS_343,
            "-INSERT after -GSMOOTH: a label that a point of the smoothed atlas has not",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(134));
        }
    }
    let (n, k) = (atlas.ninputs, atlas.ncov());
    if n > 1 && atlas.class_label.len() > classes {
        p.note(
            &FS_2325,
            "-INSERT with several inputs: the structure's covariance",
        );
        let exact = p.mode().reproduce();
        // (a class of 25 everywhere is an inserted one: its inputs vary by themselves; FreeSurfer fills the first
        // input's mean and variance and leaves the others 0)
        let classes = atlas
            .class_cov
            .chunks_mut(k)
            .zip(atlas.class_mean.chunks_mut(n));
        for (of, mean) in classes.filter(|(of, _)| of.iter().all(|&v| v == 25.0)) {
            if exact {
                of[1..].fill(0.0);
                mean[1..].fill(0.0);
                continue;
            }
            let mut at = 0;
            for i in 0..n {
                of[at + 1..at + n - i].fill(0.0);
                at += n - i;
            }
        }
    }
    Ok(())
}

/// `-histo-norm`, then the atlas scaled by the input's histograms (`-cross-sequence-new`, or `-cross-sequence` and
/// `-RENORM_MAP`: `specs/mri_ca_label.md` §5.17, §5.19): whether it changed.
pub(crate) fn by_histograms(
    p: &mut Process,
    s: &Settings,
    atlas: &mut Atlas,
    input: &Mri,
    files: (&[u8], &Place),
) -> Result<bool, End> {
    if s.by_subjects {
        let priors = renorm::class_priors(atlas);
        acquisition::normalize(p, atlas, input, &priors, files)?;
    }
    Ok(s.by_subjects)
}

/// The atlas's means scaled to the input's histograms (`specs/mri_ca_label.md` §5.17): label by label
/// (`-cross-sequence`, `-RENORM_MAP`), else by tissue (`-cross-sequence-new`). `kept`: each voxel's prior point,
/// made here where nothing asked for it before.
pub(crate) fn by_input(
    p: &mut Process,
    run: &Run<'_>,
    atlas: &mut Atlas,
    reg: &Reg<'_>,
    kept: &mut Option<Vec<u32>>,
) -> Result<(), End> {
    let (s, input) = (run.s, run.image);
    let nowhere;
    let point: &[u32] = if kept.is_none() && p.mode().reproduce() {
        // (FreeSurfer asks an earlier morph for a way back that it never made: every voxel falls at the
        // atlas's first point, with an error each)
        p.note(
            &FS_2321,
            "-cross-sequence-new from an earlier morph: its inverse",
        );
        p.errno = 2;
        p.error_printf(
            codes::UNSUPPORTED,
            b"TransformSample: gcam has not been inverted!",
        );
        nowhere = vec![0; input.data.len()];
        &nowhere
    } else {
        if kept.is_none() {
            p.note(
                &FS_2321,
                "-cross-sequence-new from an earlier morph: its inverse",
            );
        }
        kept.get_or_insert_with(|| map_of(reg, input.dims, atlas.prior_dims))
    };
    let l = p.matrix_inverse(Some(&matrix(run.affine)), None)?;
    let forth = Forth::Linear(moved::made(l).map_or(*run.affine, |m| moved::rows(&m)));
    let every = point.len();
    let stores = Stores::of(run.volume.kind);
    let all = if atlas.ninputs > 1 {
        Some(super::inputs::values(run.volume).data)
    } else {
        None
    };
    let data = all.as_deref().unwrap_or(&input.data);
    for f in 0..atlas.ninputs {
        line(p, format!("renormalizing input #{f}"));
        let values = &data[f * every..][..every];
        let bins = Bins::new(values, stores);
        let (scales, order) = if !s.by_label {
            let (table, forms) = (Table::new(atlas), Densities::new(p, atlas));
            let field = Field {
                atlas,
                table: &table,
                forms: &forms,
                beside: None,
                image: data,
                dims: input.dims,
                point,
            };
            let sc = sequence::by_tissue(p, &field, values, &bins)?;
            (sc, Order::Middle)
        } else {
            let priors = renorm::class_priors(atlas);
            let on = (f, values, input.dims);
            let sc = sequence::by_label(p, atlas, on, &bins, &forth, &priors)?;
            (sc, Order::Priors)
        };
        atlas.with_input(f, |atlas| {
            renorm::apply_scales_telling(atlas, &scales, order, None)
        });
    }
    Ok(())
}
