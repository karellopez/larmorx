# FreeSurfer's programs: what is complete and what is missing

Every program of FreeSurfer 8.2.0 that larmorx replicates, and what is still missing of it. Made by
`validation/investigations/completeness/freesurfer.py` from the programs' own parsers and from runs of both programs; not
edited by hand. A row is an option, an alias, a value or a file format; it counts as shown only when FreeSurfer accepted
a call with it and larmorx gave the same exit status, the same files and the same text (`--upstream-defects reproduce`).
A program's name leads to its rows. What is not looked at here: pairs of options, and what a program does with damaged
inputs (the programs' own validation records and the random testing hold those).

101 programs have a replica in larmorx; 82 of them do everything looked at here, 19 still have an open row; 4034 of 4081 rows are shown. 24 programs have a clean room; 18 of them take every row. A program is complete when both columns say so.

| Program | Replica complete | Rows shown | What the replica lacks | Clean room | What the clean room lacks |
|---|---|---|---|---|---|
| [recon-all](freesurfer/recon-all.md) | **no** | 439 of 444 | another result: `-verbose`, `-echo`, `-debug`; not shown yet: `-sbatch`, `-grp` (1 diagnostic settings are never compared) | no clean room |  |
| [rca-config](freesurfer/rca-config.md) | yes | 1 of 1 | nothing | no clean room |  |
| [rca-config2csh](freesurfer/rca-config2csh.md) | yes | 1 of 1 | nothing | no clean room |  |
| [fsr-getxopts](freesurfer/fsr-getxopts.md) | yes | 1 of 1 | nothing | no clean room |  |
| [fsr-checkxopts](freesurfer/fsr-checkxopts.md) | yes | 1 of 1 | nothing | no clean room |  |
| [UpdateNeeded](freesurfer/UpdateNeeded.md) | yes | 1 of 1 | nothing | no clean room |  |
| [fs-check-version](freesurfer/fs-check-version.md) | **no** | 8 of 10 | another result: `--test-debug`, `--debug` | no clean room |  |
| [fs-check-os](freesurfer/fs-check-os.md) | **no** | 6 of 7 | another result: `--debug` | no clean room |  |
| [getfullpath](freesurfer/getfullpath.md) | yes | 1 of 1 | nothing | 1 of 1 | nothing |
| [fs_temp_file](freesurfer/fs_temp_file.md) | yes | 6 of 6 | nothing | 6 of 6 | nothing |
| [fs_temp_dir](freesurfer/fs_temp_dir.md) | yes | 4 of 4 | nothing | no clean room |  |
| [csvprint](freesurfer/csvprint.md) | yes | 13 of 13 | nothing | no clean room |  |
| [fscalc](freesurfer/fscalc.md) | **no** | 15 of 16 | another result: `--debug` | no clean room |  |
| [mri_convert](freesurfer/mri_convert.md) | **no** | 384 of 388 | not ported: `-it mat`, `-it svs`, `-it jpg`, `-it jpeg` (2 diagnostic settings are never compared) | 299 of 349 | it says no to: `-ot minc`, `-ot mnc`, `-ot gdf`, `-ot mat`, `-ot svs`, `-ot tif`, `-ot tiff`, `-ot jpg` and 6 more; it fails at: `-createBIDS`, `--createBIDS`, `-dcm2niix-createBIDS`, `--dcm2niix-createBIDS`, `--first-dicom`, `-it spm`, `-it ae`, `-it sae` and 24 more; not asked yet: 4 |
| [mri_info](freesurfer/mri_info.md) | yes | 67 of 67 | nothing (1 diagnostic settings are never compared) | 67 of 67 | nothing |
| [mri_concat](freesurfer/mri_concat.md) | yes | 65 of 65 | nothing | 65 of 65 | nothing |
| [mri_robust_template](freesurfer/mri_robust_template.md) | yes | 51 of 51 | nothing | no clean room |  |
| [mri_add_xform_to_header](freesurfer/mri_add_xform_to_header.md) | yes | 9 of 9 | nothing | 9 of 9 | nothing |
| [mri_nu_correct.mni](freesurfer/mri_nu_correct.mni.md) | **no** | 33 of 34 | another result: `--debug` | no clean room |  |
| [AntsN4BiasFieldCorrectionFs](freesurfer/AntsN4BiasFieldCorrectionFs.md) | yes | 20 of 20 | nothing | 20 of 20 | nothing |
| [AntsDenoiseImageFs](freesurfer/AntsDenoiseImageFs.md) | yes | 6 of 6 | nothing | 6 of 6 | nothing |
| [mri_make_uchar](freesurfer/mri_make_uchar.md) | yes | 9 of 9 | nothing | 9 of 9 | nothing |
| [mri_binarize](freesurfer/mri_binarize.md) | yes | 79 of 79 | nothing | 79 of 79 | nothing |
| [avi2talxfm](freesurfer/avi2talxfm.md) | yes | 1 of 1 | nothing | no clean room |  |
| [lta_convert](freesurfer/lta_convert.md) | yes | 42 of 42 | nothing | 42 of 42 | nothing |
| [talairach_afd](freesurfer/talairach_afd.md) | yes | 13 of 13 | nothing | no clean room |  |
| [extract_talairach_avi_QA.awk](freesurfer/extract_talairach_avi_QA.awk.md) | yes | 1 of 1 | nothing | no clean room |  |
| [mri_normalize](freesurfer/mri_normalize.md) | yes | 57 of 57 | nothing | 51 of 57 | it says no to: `-nonmax_suppress`, `-checknorm`, `-MASK_SIGMA`, `-MASK_ORIG`, `-SURFACE`, `-INTERIOR` |
| [mri_em_register](freesurfer/mri_em_register.md) | yes | 78 of 78 | nothing (4 diagnostic settings are never compared) | 54 of 76 | it says no to: `-bigvent`, `-var`, `-robust`, `-flash`, `-exvivo`, `-baby`, `-insert`, `-amask` and 14 more |
| [mri_watershed](freesurfer/mri_watershed.md) | yes | 39 of 39 | nothing | no clean room |  |
| [mri_ca_normalize](freesurfer/mri_ca_normalize.md) | yes | 38 of 38 | nothing (4 diagnostic settings are never compared) | no clean room |  |
| [mri_ca_register](freesurfer/mri_ca_register.md) | yes | 114 of 114 | nothing (5 diagnostic settings are never compared) | 100 of 113 | it says no to: `-GSMOOTH`, `-TWM`, `-write_gca`, `-RENORM_MAP`, `-TL`, `-AMASK`, `-EXAMPLE`, `-RENORM` and 5 more |
| [mri_ca_label](freesurfer/mri_ca_label.md) | yes | 88 of 88 | nothing (2 diagnostic settings are never compared) | 57 of 88 | it says no to: `-fcd`, `-WM`, `-SURF`, `-WMSA`, `-NORMPD`, `-bigventricles`, `-write_probs`, `-write_likelihood` and 20 more; it fails at: `-sa-aqueduct`, `-SA-VENT-FIX`, `-cross_sequence-new` |
| [mri_cc](freesurfer/mri_cc.md) | yes | 21 of 21 | nothing | 21 of 21 | nothing |
| [seg2cc](freesurfer/seg2cc.md) | **no** | 23 of 24 | another result: `--debug` | no clean room |  |
| [mri_mask](freesurfer/mri_mask.md) | yes | 38 of 38 | nothing | 38 of 38 | nothing |
| [mri_segment](freesurfer/mri_segment.md) | yes | 47 of 47 | nothing (5 diagnostic settings are never compared) | 47 of 47 | nothing |
| [mri_edit_wm_with_aseg](freesurfer/mri_edit_wm_with_aseg.md) | yes | 25 of 25 | nothing | 25 of 25 | nothing |
| [mri_pretess](freesurfer/mri_pretess.md) | yes | 10 of 10 | nothing (1 diagnostic settings are never compared) | 10 of 10 | nothing |
| [mri_fill](freesurfer/mri_fill.md) | yes | 39 of 39 | nothing | 39 of 39 | nothing |
| [mri_tessellate](freesurfer/mri_tessellate.md) | yes | 14 of 14 | nothing | no clean room |  |
| [mris_extract_main_component](freesurfer/mris_extract_main_component.md) | yes | 1 of 1 | nothing | no clean room |  |
| [mris_smooth](freesurfer/mris_smooth.md) | yes | 21 of 21 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_inflate](freesurfer/mris_inflate.md) | yes | 47 of 47 | nothing (1 diagnostic settings are never compared) | 47 of 47 | nothing |
| [mris_sphere](freesurfer/mris_sphere.md) | yes | 65 of 65 | nothing (4 diagnostic settings are never compared) | no clean room |  |
| [mris_fix_topology](freesurfer/mris_fix_topology.md) | yes | 58 of 58 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_topo_fixer](freesurfer/mris_topo_fixer.md) | yes | 1 of 1 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_euler_number](freesurfer/mris_euler_number.md) | yes | 10 of 10 | nothing | no clean room |  |
| [mris_remesh](freesurfer/mris_remesh.md) | yes | 10 of 10 | nothing | no clean room |  |
| [mris_remove_intersection](freesurfer/mris_remove_intersection.md) | yes | 12 of 12 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_defects_pointset](freesurfer/mris_defects_pointset.md) | yes | 11 of 11 | nothing | no clean room |  |
| [defect2seg](freesurfer/defect2seg.md) | yes | 20 of 20 | nothing | no clean room |  |
| [mris_autodet_gwstats](freesurfer/mris_autodet_gwstats.md) | yes | 26 of 26 | nothing | no clean room |  |
| [mris_place_surface](freesurfer/mris_place_surface.md) | yes | 121 of 121 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_curvature](freesurfer/mris_curvature.md) | yes | 37 of 37 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_curvature_stats](freesurfer/mris_curvature_stats.md) | yes | 39 of 39 | nothing | no clean room |  |
| [mris_register](freesurfer/mris_register.md) | yes | 78 of 78 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_jacobian](freesurfer/mris_jacobian.md) | yes | 9 of 9 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mrisp_paint](freesurfer/mrisp_paint.md) | yes | 15 of 15 | nothing (4 diagnostic settings are never compared) | no clean room |  |
| [mris_ca_label](freesurfer/mris_ca_label.md) | yes | 22 of 22 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_volmask](freesurfer/mris_volmask.md) | yes | 14 of 14 | nothing | no clean room |  |
| [mri_label2label](freesurfer/mri_label2label.md) | yes | 66 of 66 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [label-cortex](freesurfer/label-cortex.md) | **no** | 26 of 27 | another result: `--debug` | no clean room |  |
| [mri_mergelabels](freesurfer/mri_mergelabels.md) | **no** | 2 of 5 | another result: `-verbose`, `-echo`, `-debug` | no clean room |  |
| [mris_label2annot](freesurfer/mris_label2annot.md) | yes | 28 of 28 | nothing | no clean room |  |
| [mri_cor2label](freesurfer/mri_cor2label.md) | yes | 21 of 21 | nothing | no clean room |  |
| [mris_anatomical_stats](freesurfer/mris_anatomical_stats.md) | **no** | 29 of 30 | not shown yet: `-l ./` (1 diagnostic settings are never compared) | no clean room |  |
| [mri_relabel_hypointensities](freesurfer/mri_relabel_hypointensities.md) | yes | 10 of 10 | nothing | no clean room |  |
| [mri_surf2volseg](freesurfer/mri_surf2volseg.md) | yes | 35 of 35 | nothing | no clean room |  |
| [mri_brainvol_stats](freesurfer/mri_brainvol_stats.md) | yes | 4 of 4 | nothing | no clean room |  |
| [mri_segstats](freesurfer/mri_segstats.md) | yes | 96 of 96 | nothing | 86 of 95 | it says no to: `--o`, `--annot`, `--surf`, `--slabel`, `--label-thresh`, `--segbase`, `--annot aparc`, `--annot lh` and 1 more |
| [mri_seg_diff](freesurfer/mri_seg_diff.md) | yes | 13 of 13 | nothing | no clean room |  |
| [mergeseg](freesurfer/mergeseg.md) | **no** | 16 of 17 | another result: `--debug` | no clean room |  |
| [vertexvol](freesurfer/vertexvol.md) | **no** | 14 of 15 | another result: `--debug` | no clean room |  |
| [pctsurfcon](freesurfer/pctsurfcon.md) | **no** | 27 of 28 | another result: `--debug` | no clean room |  |
| [mris_calc](freesurfer/mris_calc.md) | yes | 65 of 65 | nothing | 65 of 65 | nothing |
| [mris_convert](freesurfer/mris_convert.md) | yes | 70 of 70 | nothing | no clean room |  |
| [rca-surfreg](freesurfer/rca-surfreg.md) | **no** | 36 of 37 | another result: `--debug` | no clean room |  |
| [mri_vol2surf](freesurfer/mri_vol2surf.md) | yes | 87 of 87 | nothing (5 diagnostic settings are never compared) | no clean room |  |
| [mri_surf2surf](freesurfer/mri_surf2surf.md) | yes | 103 of 103 | nothing | no clean room |  |
| [mri_vol2vol](freesurfer/mri_vol2vol.md) | yes | 75 of 75 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_label2vol](freesurfer/mri_label2vol.md) | yes | 39 of 39 | nothing | no clean room |  |
| [mri_volsynth](freesurfer/mri_volsynth.md) | yes | 82 of 82 | nothing | no clean room |  |
| [mri_matrix_multiply](freesurfer/mri_matrix_multiply.md) | yes | 8 of 8 | nothing | no clean room |  |
| [mri_robust_register](freesurfer/mri_robust_register.md) | yes | 66 of 66 | nothing | no clean room |  |
| [mri_coreg](freesurfer/mri_coreg.md) | yes | 75 of 75 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mri_segreg](freesurfer/mri_segreg.md) | yes | 100 of 100 | nothing | no clean room |  |
| [bbregister](freesurfer/bbregister.md) | **no** | 103 of 105 | another result: `--debug`; not shown yet: `--feat` | no clean room |  |
| [mri_fwhm](freesurfer/mri_fwhm.md) | yes | 55 of 55 | nothing (7 diagnostic settings are never compared) | no clean room |  |
| [mris_expand](freesurfer/mris_expand.md) | yes | 29 of 29 | nothing (4 diagnostic settings are never compared) | no clean room |  |
| [rca-base-init](freesurfer/rca-base-init.md) | **no** | 16 of 19 | not shown yet: `-nolog`, `-debug`, `--debug` | no clean room |  |
| [rca-long-tp-init](freesurfer/rca-long-tp-init.md) | **no** | 21 of 27 | not shown yet: `-subject`, `-subjid`, `-sid`, `-no-log`, `-debug`, `--debug` | no clean room |  |
| [longmc](freesurfer/longmc.md) | **no** | 14 of 24 | not shown yet: `-longitudinal`, `--s`, `--sd`, `--conf2hires`, `--no-conf2hires`, `-force-update`, `--no-log`, `--tmpdir`, `-debug`, `--debug` | no clean room |  |
| [mri_add_new_tp](freesurfer/mri_add_new_tp.md) | yes | 1 of 1 | nothing | no clean room |  |
| [mri_diff](freesurfer/mri_diff.md) | yes | 43 of 43 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_concatenate_lta](freesurfer/mri_concatenate_lta.md) | yes | 10 of 10 | nothing | no clean room |  |
| [mri_map_cpdat](freesurfer/mri_map_cpdat.md) | **no** | 5 of 7 | another result: `--tomni305`, `--frommni305` | no clean room |  |
| [mri_fuse_segmentations](freesurfer/mri_fuse_segmentations.md) | yes | 13 of 13 | nothing | no clean room |  |
| [mri_compile_edits](freesurfer/mri_compile_edits.md) | yes | 4 of 4 | nothing | no clean room |  |
| [make_upright](freesurfer/make_upright.md) | yes | 1 of 1 | nothing | no clean room |  |
| [fname2stem](freesurfer/fname2stem.md) | yes | 1 of 1 | nothing | no clean room |  |

## Programs of recon-all without a replica

What recon-all (classic and version 8), fMRIPrep and sMRIPrep start, by the preparation's inventory:

| Program | Started by | State |
|---|---|---|
| mri_warp_convert | v8 | not ported yet |
| tkregister2_cmdl | fmriprep | in the package `larmorx-nc` (CorTechs' licence) |
| analyzeto4dfp | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| gauss_4dfp | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| imgreg_4dfp | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| compute_vox2vox | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| mri_synthstrip | v8 | FreeSurfer 8's networks: planned (docs/next-steps.md) |
| mri_synthseg | v8 | FreeSurfer 8's networks: planned (docs/next-steps.md) |
| mri_synthmorph | v8 | FreeSurfer 8's networks: planned (docs/next-steps.md) |
| mri_sclimbic_seg | v8 | FreeSurfer 8's networks: planned (docs/next-steps.md) |
| talairach_avi | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| mpr2mni305 | classic | a clean room only (Washington University's 4dfp tools: their source forbids a replica) |
| rca-talairach | v8 | not ported yet |
| fs-synthmorph-reg | v8 | not ported yet |
| mri_mcadura_seg | v8 | not ported yet |
| mri_vsinus_seg | v8 | not ported yet |
| mri_entowm_seg | v8 | not ported yet |

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | FreeSurfer accepted the call, and larmorx gave the same exit status, files and text |
| dead | yes | no value of it can work in FreeSurfer (why is said), and larmorx says no alike |
| differs | no | FreeSurfer accepted the call; larmorx's result is another one |
| refused | no | FreeSurfer does it; larmorx answers that it is not ported yet |
| not shown | no | nothing tried so far was accepted by FreeSurfer (what it said is given), or nothing was tried yet |
| diagnostic | never compared | a diagnostic setting: no official program is ever given one (its licence check would print the licence file), so it is written from the source and not compared |

The clean room's:

| State | Complete | Meaning |
|---|---|---|
| same | yes | it ran the same call and wrote the same bytes |
| near | yes | it ran the same call; its results differ by the numbers given (its own validation record judges them) |
| refused | no | it says that it does not do this yet |
| fails | no | it failed where FreeSurfer did not |
| not asked | no | FreeSurfer accepted no call yet, so there was none to give it |
