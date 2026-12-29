# Provenance of larmorprepx

Every file here is Apache-2.0. The ones ported from other projects, with the versions read:

| File | From | Licence |
|---|---|---|
| `conform.py` | niworkflows 1.15.4 `interfaces/images.py` (`TemplateDimensions`, `Conform`; the same in 1.15.2); nilearn 0.14.1 and 0.11.1 `image/resampling.py` (`resample_img`'s continuous path, as `Conform` calls it), `image/image.py` (`crop_img`'s box) | Apache-2.0; BSD-3-Clause |
| `brain.py` | niworkflows 1.15.4 `anat/ants.py` (`init_brain_extraction_wf`, `init_atropos_wf`, `init_n4_only_wf`, `_imsum`, `_improd`, `_conform_mask`, `_select_labels`; the same in 1.15.2); nipype 1.12.0 `algorithms/metrics.py` (`FuzzyOverlap`'s class Dice); sMRIPrep 0.19.2 `workflows/anatomical.py` (`_is_skull_stripped`) | Apache-2.0 |
| `anatomy.py` | sMRIPrep 0.19.2 `workflows/anatomical.py` (`init_anat_fit_wf` without FreeSurfer, `init_anat_template_wf`, `_probseg_fast2bids`), `workflows/fit/registration.py`, `workflows/outputs.py` (`init_ds_anat_volumes_wf`), `utils/misc.py` (`apply_lut`); niworkflows 1.15.4 `interfaces/norm.py` (`SpatialNormalization`, `mask`, `create_cfm`) | Apache-2.0 |
| `robust.py` | niworkflows 1.15.4 `interfaces/freesurfer.py` (`StructuralReference`: the arguments of `mri_robust_template`) | Apache-2.0 |
| `templates.py` | niworkflows 1.15.4 `utils/misc.py` (`get_template_specs`), `anat/ants.py` (the template's files); sMRIPrep 0.19.2 `interfaces/templateflow.py` (`fetch_template_files`), `workflows/outputs.py` (`_combine_cohort`) | Apache-2.0 |
| `derivatives.py` | sMRIPrep 0.19.2 `workflows/outputs.py` and fMRIPrep 25.2.6 `workflows/bold/outputs.py`, `interfaces/bids.py` (the data sinks' entities and metadata) | Apache-2.0 |
| `bold.py` | fMRIPrep 25.2.6 `workflows/bold/reference.py`, `hmc.py`, `stc.py`, `registration.py` (`init_fsl_bbr_wf`, `init_bbreg_wf`, `compare_xforms`); niworkflows 1.15.4 `func/util.py` (`init_enhance_and_skullstrip_bold_wf`), `utils/images.py` (`dseg_label`), `interfaces/itk.py` (`MCFLIRT2ITK`); nipype 1.12.0 `algorithms/rapidart.py` (`_calc_norm_affine`) | Apache-2.0 |
| `series.py`, `functional.py`, `distortion.py`, `grayordinates.py`, `onsurface.py` | fMRIPrep 25.2.6 `workflows/base.py`, `workflows/bold/base.py`, `fit.py`, `apply.py`, `t2s.py`, `outputs.py`, `resampling.py`; niworkflows 1.15.2 `interfaces/cifti.py` (`GenerateCifti`), `interfaces/surf.py` (`GiftiSetAnatomicalStructure`), `interfaces/freesurfer.py` (`medial_wall_to_nan`) | Apache-2.0 |
| `reconall.py` | sMRIPrep 0.19.2 `workflows/surfaces.py` (`init_surface_recon_wf`, `init_autorecon_resume_wf`, `_check_cw256`); niworkflows 1.15.2 `interfaces/freesurfer.py` (`detect_inputs`, `inject_skullstripped`). It calls `recon-all` by its public options and holds nothing of FreeSurfer's | Apache-2.0 |
| `surfaces.py` | sMRIPrep 0.19.2 `workflows/surfaces.py`, `workflows/anatomical.py` (`init_anat_fit_wf`'s stages 5 to 11, the T2w image's among them), `interfaces/surf.py` (`normalize_surfs`, `make_ribbon`), `interfaces/gifti.py` (`MetricMath`), `interfaces/cifti.py` (`GenerateDScalar`); niworkflows 1.15.2 `interfaces/freesurfer.py` (`refine_aseg`, `grow_mask`) | Apache-2.0 |
| `_gifti.py`, `_cifti.py` | nibabel 5.4.2 `gifti/gifti.py`, `gifti/parse_gifti_fast.py`, `cifti2/cifti2.py`, `cifti2/cifti2_axes.py` | MIT |
| `_lta.py` | nitransforms 25.1.0 `io/lta.py`; nibabel 5.4.2 `freesurfer/mghformat.py` (`get_affine`) | MIT |
| `participants.py`, `run.py`, `cli.py` | fMRIPrep 25.2.6 `config.py` (`_create_processing_groups`), `utils/bids.py`, the words of `cli/parser.py` | Apache-2.0 |
| `settings.py` | fMRIPrep 25.2.7 `config.py` (`_set_ants_seed`) | Apache-2.0 |
| `data/antsBrainExtraction_*.json`, `data/t1w-mni_registration_*.json` | niworkflows 1.15.4 `data/`, copied unchanged (the same in 1.15.2) | Apache-2.0 |
| `report/` | larmorx's own; what a figure of fMRIPrep's report shows was read in nireports (commit e4ef786c, `upstream.tsv`; `assembler`, `reportlets/`) and fMRIPrep 25.2.6 `interfaces/reports.py`, `data/reports-spec.yml`, and two of its rules are followed: which twenty signals the correlations show (`gather.Gatherer._correlated`: nireports `reportlets/nuisance.py`, `confounds_correlation_plot`), and the words of the phase encoding (`functional._facts`: fMRIPrep `get_world_pedir`). The cost of a registration is the boundary-based one, written from its article (Greve and Fischl, 2009). `report/assets/*.js`, `report.css`: written here; the lit cortex, the cut through a surface and the colours of paper and ink follow this project's documentation site (`larmorx_documentation`, `static/js/surface.js`, `surface-cut.js`, `static/css/site.css`), no library is in them | Apache-2.0 |
| `fieldmaps.py`, `estimators.py`, `confounds.py` | fMRIPrep 25.2.7: `crates/larmorx-transform/PROVENANCE.md`, `crates/larmorx-sdcflows/PROVENANCE.md`, `crates/larmorx-confounds/PROVENANCE.md` | Apache-2.0 |

niworkflows, sMRIPrep, fMRIPrep and nipype: Copyright the NiPreps developers and the nipype developers. nilearn: Copyright the Nilearn developers.
nibabel: Copyright the nibabel developers; nitransforms: Copyright the NiPreps developers.
`work.py`, `tools.py`, `parallel.py`, `_images.py` and `data/bbr.sch` (from larmorx's own specification of `flirt`) are larmorx's own. Fetched at the first use, not
in the package: six files of the HCP pipelines 5.0.0, the ones sMRIPrep brings with it (`templates.ATLAS`, `templates.FINE`; Copyright the Human Connectome Project and the Connectome Coordination Facility, their licence).
`surfaces.refine_by_folds` runs larmorx's own registration (`crates/larmorx-surface-registration/PROVENANCE.md`) where sMRIPrep runs MSM; nothing of MSM is in it.
