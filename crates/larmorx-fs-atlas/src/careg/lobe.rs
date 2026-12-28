// SPDX-License-Identifier: Apache-2.0
//! `-TL <atlas>`: an atlas of the temporal lobe registered before the whole brain's, as its file gives it (its own
//! variances, none of the options that change the atlas). FreeSurfer then starts the whole brain from the affine
//! again (FS-2323), so nothing of it reaches the output; it is kept in both modes, as whether the start would help was
//! not measured. Only with `-L` or `-X` does it count: the earlier morph is lost instead, and the whole brain starts
//! where the temporal lobe's nodes ended (`reproduce`; by default it starts from the earlier morph).

use larmorx_core::defects::FS_2323;
use larmorx_fs_core::Process;

use crate::em::program::{End, line};
use crate::image::Image;
use crate::program::{Run, initial_morph, settings};
use crate::reg::{Gaussians, P3, Reg};
use crate::{descent, morph};

/// Registers it, and returns where its nodes ended.
pub(crate) fn register(
    p: &mut Process,
    run: &Run<'_>,
    name: &[u8],
    more: &[Image],
    kept: Option<Vec<u8>>,
) -> Result<Vec<P3>, End> {
    let atlas = super::atlas::read(p, name, &run.opts.place, |_| {
        [b"mri_ca_register: could not temporal lobe gca ", name].concat()
    })?;
    p.note(
        &FS_2323,
        "-TL: kept: the temporal lobe's registration does not reach the output [as the original]",
    );
    let l = run.affine.map(|r| r.map(f64::from));
    let m = initial_morph(&atlas, &morph::invert4(&l), run.s.exp_k as f32);
    let mut reg = Reg::new(
        m.dims,
        m.pos,
        m.label,
        m.class,
        Gaussians::new(&atlas),
        run.image,
    );
    let mut rs = settings(run, &atlas);
    if let Some(invalid) = kept {
        // (an earlier morph's nodes without a volume)
        reg.given(reg.pos.clone(), None, invalid);
        reg.faces_in_mask = p.mode().reproduce();
    }
    reg.every_size = true;
    if !more.is_empty() {
        reg.with_more(more.to_vec(), &atlas);
    } else if run.s.extra.map != 0.0 {
        reg.forms = Some(super::forms::Forms::new(&atlas));
    }
    reg.atlas = Some(atlas);
    if run.s.averages <= run.s.relabel_averages {
        reg.labels_of_the_image(p);
    } else {
        super::relabel::told(p, 0, reg.pos.len());
    }
    descent::register(&mut reg, p, run.image, &mut rs);
    line(
        p,
        "temporal lobe registration complete - registering whole brain...",
    );
    Ok(reg.pos)
}
