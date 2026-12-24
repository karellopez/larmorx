# Provenance of larmorprepx

Every file here is Apache-2.0. The ones ported from other projects, with the versions read:

| File | From | Licence |
|---|---|---|
| `conform.py` | niworkflows 1.15.4 `interfaces/images.py` (`TemplateDimensions`, `Conform`; the same in 1.15.2); nilearn 0.14.1 and 0.11.1 `image/resampling.py` (`resample_img`'s continuous path, as `Conform` calls it), `image/image.py` (`crop_img`'s box) | Apache-2.0; BSD-3-Clause |
| `brain.py` | niworkflows 1.15.4 `anat/ants.py` (`init_brain_extraction_wf`, `init_atropos_wf`, `init_n4_only_wf`, `_imsum`, `_improd`, `_conform_mask`, `_select_labels`; the same in 1.15.2); nipype 1.12.0 `algorithms/metrics.py` (`FuzzyOverlap`'s class Dice); sMRIPrep 0.19.2 `workflows/anatomical.py` (`_is_skull_stripped`) | Apache-2.0 |
| `anatomy.py` | sMRIPrep 0.19.2 `workflows/anatomical.py` (`init_anat_fit_wf` without FreeSurfer, `init_anat_template_wf`, `_probseg_fast2bids`), `workflows/fit/registration.py`, `workflows/outputs.py` (`init_ds_anat_volumes_wf`), `utils/misc.py` (`apply_lut`); niworkflows 1.15.4 `interfaces/norm.py` (`SpatialNormalization`, `mask`, `create_cfm`) | Apache-2.0 |
| `robust.py` | niworkflows 1.15.4 `interfaces/freesurfer.py` (`StructuralReference`: the arguments of `mri_robust_template`) | Apache-2.0 |
| `templates.py` | niworkflows 1.15.4 `utils/misc.py` (`get_template_specs`), `anat/ants.py` (the template's files); sMRIPrep 0.19.2 `interfaces/templateflow.py` (`fetch_template_files`), `workflows/outputs.py` (`_combine_cohort`) | Apache-2.0 |
| `derivatives.py` | sMRIPrep 0.19.2 `workflows/outputs.py` (the data sinks' entities and metadata) | Apache-2.0 |
| `settings.py` | fMRIPrep 25.2.7 `config.py` (`_set_ants_seed`) | Apache-2.0 |
| `data/antsBrainExtraction_*.json`, `data/t1w-mni_registration_*.json` | niworkflows 1.15.4 `data/`, copied unchanged (the same in 1.15.2) | Apache-2.0 |
| `fieldmaps.py`, `estimators.py`, `confounds.py` | fMRIPrep 25.2.7: `crates/larmorx-transform/PROVENANCE.md`, `crates/larmorx-sdcflows/PROVENANCE.md`, `crates/larmorx-confounds/PROVENANCE.md` | Apache-2.0 |

niworkflows, sMRIPrep, fMRIPrep and nipype: Copyright the NiPreps developers and the nipype developers. nilearn: Copyright the Nilearn developers.
`work.py`, `tools.py`, `_images.py` and `cli.py` are larmorx's own.
