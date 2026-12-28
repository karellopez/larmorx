// SPDX-License-Identifier: Apache-2.0
//! The renormalisation by structure alignment in this program (§4.9, §4.9a): after registration 1 (`-align-after`), or
//! before it (`-align`), when each structure is moved onto the image by an affine of its own unless an earlier morph
//! gives the way; those affines are written as `<base>_array.lta`.

use std::time::Instant;

use larmorx_fs_core::Process;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::ltaread::TransformInputs;

use crate::ca::aligned::{self, Apart, How, Of};
use crate::ca::{moved, several};
use crate::cli::From;
use crate::em::cli::{Rows, f};
use crate::em::program::{End, fatal, file_name, line};
use crate::gca::Atlas;
use crate::image::Image;
use crate::options;
use crate::program::{Run, map_of};
use crate::reg::Reg;
use crate::renorm::{self, Scales, Stores};

/// The structures' affines, by their labels.
pub(crate) type Structures = Vec<(u16, Rows)>;

/// How the program goes on after it.
pub(crate) enum Next {
    /// `EXIT_AFTER_INT`: it ends.
    Ends,
    Goes,
}

/// One renormalisation; `apart`: the structures each moved by its own affine, and whether the cortex moves with its
/// side's white matter.
fn once(
    p: &mut Process,
    run: &Run<'_>,
    atlas: &mut Atlas,
    reg: &Reg<'_>,
    map: &[u32],
    apart: Option<(&mut Structures, bool)>,
) -> Result<Option<Scales>, End> {
    if several::images(atlas) != atlas.ninputs {
        // (reached with `reproduce` alone: FS-2328)
        line(p, "renormalizing by structure alignment....");
        line(p, "renormalizing input #0");
        p.flush();
        p.errno = 0;
        let text = format!(
            "GCAbuildMostLikelyVolume: mri->frames (1) does not match gca->ninputs ({})",
            atlas.ninputs
        );
        return Err(fatal(p, codes::BAD_PARM, text.as_bytes()));
    }
    let mut images: Vec<&Image> = vec![run.image];
    images.extend(&reg.more);
    let weights = renorm::class_priors(atlas);
    let of = Of {
        images: &images,
        point: map,
        stores: Stores::of(run.volume.kind),
        weights: &weights,
    };
    let files = (run.base, &run.opts.place);
    let mut found: Vec<_> = images.iter().map(|_| None).collect();
    let all;
    let how = match apart {
        None => How::Map(&mut found),
        Some((kept, cortex_with_white)) => {
            all = if images.len() > 1 {
                super::inputs::values(run.volume).data
            } else {
                Vec::new()
            };
            How::Moved(Apart {
                like: run.volume,
                all: if all.is_empty() {
                    &run.image.data
                } else {
                    &all
                },
                ventricles: None,
                cortex_with_white,
                kept,
            })
        }
    };
    aligned::pass(p, atlas, &of, files, how)
}

/// `-align-after`'s, with its lines; `kept`: each voxel's prior point where it was made before registration 1.
pub(crate) fn after_first(
    p: &mut Process,
    run: &Run<'_>,
    atlas: &mut Atlas,
    reg: &Reg<'_>,
    kept: Option<&[u32]>,
) -> Result<Next, End> {
    let since = Instant::now();
    line(
        p,
        "Starting GCAmapRenormalizeWithAlignment() without scales",
    );
    let made;
    let map = match kept {
        Some(map) => map,
        // (with `-L` and `-X` no map was made before, unless a renormalisation asked for one)
        None => {
            made = map_of(reg, run.image.dims, atlas.prior_dims);
            &made
        }
    };
    if once(p, run, atlas, reg, map, None)?.is_none() {
        return Ok(Next::Ends);
    }
    let minutes = f("%g", since.elapsed().as_secs_f64() / 60.0);
    line(
        p,
        format!("GCAmapRenormalizeWithAlignment() took {minutes} min"),
    );
    if let Some(name) = &run.s.write_gca {
        options::write_gca(p, atlas, name, &run.opts.place);
    }
    Ok(Next::Goes)
}

/// The one that `-cross-sequence` and `-RENORM_MAP` make of an earlier morph.
pub(crate) fn by_morph(
    p: &mut Process,
    run: &Run<'_>,
    atlas: &mut Atlas,
    reg: &Reg<'_>,
    kept: &mut Option<Vec<u32>>,
) -> Result<Next, End> {
    let map = kept.get_or_insert_with(|| map_of(reg, run.image.dims, atlas.prior_dims));
    let goes = once(p, run, atlas, reg, map, None)?;
    Ok(goes.map_or(Next::Ends, |_| Next::Goes))
}

/// `-align`'s, before registration 1; the structures' affines where the program goes on.
pub(crate) fn before(
    p: &mut Process,
    run: &Run<'_>,
    atlas: &mut Atlas,
    reg: &Reg<'_>,
    kept: &mut Option<Vec<u32>>,
) -> Result<Option<Structures>, End> {
    let place = &run.opts.place;
    let name = [run.base, b"_array.lta"].concat();
    if run.s.read_transforms {
        // (the file is asked for before anything else; what it holds is not used)
        let _ = From(place).opens(&name);
        p.lta_read_ex(&name, &mut From(place))?;
    }
    let map = kept.get_or_insert_with(|| map_of(reg, run.image.dims, atlas.prior_dims));
    let mut transforms = Vec::new();
    let twice = run.s.second_pass;
    let apart = (!run.given).then_some((&mut transforms, !twice));
    let Some(first) = once(p, run, atlas, reg, map, apart)? else {
        return Ok(None);
    };
    let mut both = None;
    if twice {
        line(
            p,
            "2nd pass renormalization with updated intensity distributions",
        );
        let apart = (!run.given).then_some((&mut transforms, true));
        let Some(mut second) = once(p, run, atlas, reg, map, apart)? else {
            return Ok(None);
        };
        for (a, b) in second.scale.iter_mut().zip(&first.scale) {
            *a *= b;
        }
        both = Some(second);
    }
    line(p, format!("{} transforms computed", transforms.len()));
    if !transforms.is_empty() && !run.s.read_transforms {
        let n = transforms.len() as i32;
        let mut lta = p.lta_alloc(n, Some(run.volume))?;
        for (x, (_, m)) in lta.xforms.iter_mut().zip(&transforms) {
            x.m_l = Some(moved::matrix(m));
        }
        p.lta_write_ex(&lta, &file_name(&name, place))?;
    }
    if let Some(scales) = both {
        let name = renorm::intensities_name(run.base);
        line(
            p,
            [
                &b"saving sequentially combined intensity scales to "[..],
                &name,
            ]
            .concat(),
        );
        renorm::write_intensities(p, &scales, &name, place).map_err(End::Status)?;
    }
    if let Some(name) = &run.s.write_gca {
        options::write_gca(p, atlas, name, place);
    }
    Ok(Some(transforms))
}
