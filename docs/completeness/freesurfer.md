# FreeSurfer's programs: what is complete and what is missing

Every program of FreeSurfer 8.2.0 that larmorx replicates, and what is still missing of it. Made by
`validation/investigations/completeness/freesurfer.py` from the programs' own parsers and from runs of both programs; not
edited by hand. A row is an option, an alias, a value or a file format; it counts as shown only when FreeSurfer accepted
a call with it and larmorx gave the same exit status, the same files and the same text (`--upstream-defects reproduce`).
A program's name leads to its rows. What is not looked at here: pairs of options, and what a program does with damaged
inputs (the programs' own validation records and the random testing hold those).

103 programs have a replica in larmorx; 101 of them do everything looked at here, 2 still have an open row; 4420 of 4424 rows are shown, 2788 of them on a whole head too (0 differ there). 24 programs have a clean room; 18 of them take every row. A program is complete when both columns say so.

| Program | Replica complete | Rows shown | On a whole head | What the replica lacks | Clean room | What the clean room lacks |
|---|---|---|---|---|---|---|
| [recon-all](freesurfer/recon-all.md) | **no** | 485 of 486 | - | not shown yet: `-sbatch` (2 diagnostic settings are never compared) | no clean room |  |
| [rca-config](freesurfer/rca-config.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [rca-config2csh](freesurfer/rca-config2csh.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [fsr-getxopts](freesurfer/fsr-getxopts.md) | yes | 1 of 1 | 1 of 1 | nothing | no clean room |  |
| [fsr-checkxopts](freesurfer/fsr-checkxopts.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [UpdateNeeded](freesurfer/UpdateNeeded.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [fs-check-version](freesurfer/fs-check-version.md) | yes | 8 of 8 | - | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [fs-check-os](freesurfer/fs-check-os.md) | yes | 7 of 7 | - | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [getfullpath](freesurfer/getfullpath.md) | yes | 1 of 1 | - | nothing | 1 of 1 | nothing |
| [fs_temp_file](freesurfer/fs_temp_file.md) | yes | 8 of 8 | - | nothing | 8 of 8 | nothing |
| [fs_temp_dir](freesurfer/fs_temp_dir.md) | yes | 6 of 6 | - | nothing | no clean room |  |
| [csvprint](freesurfer/csvprint.md) | yes | 12 of 12 | 7 of 7 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [fscalc](freesurfer/fscalc.md) | yes | 20 of 20 | 15 of 15 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_convert](freesurfer/mri_convert.md) | **no** | 390 of 393 | 319 of 319 | another result: `--createBIDS`, `-dcm2niix-createBIDS`, `--dcm2niix-createBIDS` (3 diagnostic settings are never compared) | 302 of 352 | it says no to: `-ot minc`, `-ot mnc`, `-ot gdf`, `-ot mat`, `-ot svs`, `-ot tif`, `-ot tiff`, `-ot jpg` and 18 more; it fails at: `-createBIDS`, `--first-dicom`, `-it spm`, `-it minc`, `-it mnc`, `-it spm`, `-it gca`, `-it siemens` and 13 more; not asked yet: 3 |
| [mri_info](freesurfer/mri_info.md) | yes | 69 of 69 | 68 of 68 | nothing (2 diagnostic settings are never compared) | 69 of 69 | nothing |
| [mri_concat](freesurfer/mri_concat.md) | yes | 67 of 67 | 65 of 65 | nothing (1 diagnostic settings are never compared) | 67 of 67 | nothing |
| [mri_robust_template](freesurfer/mri_robust_template.md) | yes | 54 of 54 | 48 of 48 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_add_xform_to_header](freesurfer/mri_add_xform_to_header.md) | yes | 13 of 13 | 6 of 6 | nothing | 13 of 13 | nothing |
| [mri_nu_correct.mni](freesurfer/mri_nu_correct.mni.md) | yes | 40 of 40 | 12 of 12 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [AntsN4BiasFieldCorrectionFs](freesurfer/AntsN4BiasFieldCorrectionFs.md) | yes | 20 of 20 | 20 of 20 | nothing | 20 of 20 | nothing |
| [AntsDenoiseImageFs](freesurfer/AntsDenoiseImageFs.md) | yes | 6 of 6 | 6 of 6 | nothing | 6 of 6 | nothing |
| [mri_make_uchar](freesurfer/mri_make_uchar.md) | yes | 13 of 13 | 11 of 11 | nothing | 13 of 13 | nothing |
| [mri_binarize](freesurfer/mri_binarize.md) | yes | 81 of 81 | 80 of 80 | nothing (1 diagnostic settings are never compared) | 81 of 81 | nothing |
| [avi2talxfm](freesurfer/avi2talxfm.md) | yes | 1 of 1 | 1 of 1 | nothing | no clean room |  |
| [lta_convert](freesurfer/lta_convert.md) | yes | 46 of 46 | 45 of 45 | nothing | 46 of 46 | nothing |
| [talairach_afd](freesurfer/talairach_afd.md) | yes | 16 of 16 | 14 of 14 | nothing | no clean room |  |
| [extract_talairach_avi_QA.awk](freesurfer/extract_talairach_avi_QA.awk.md) | yes | 1 of 1 | 1 of 1 | nothing | no clean room |  |
| [mri_normalize](freesurfer/mri_normalize.md) | yes | 60 of 60 | 57 of 57 | nothing (2 diagnostic settings are never compared) | 54 of 60 | it says no to: `-nonmax_suppress`, `-checknorm`, `-MASK_SIGMA`, `-MASK_ORIG`, `-SURFACE`, `-INTERIOR` |
| [mri_em_register](freesurfer/mri_em_register.md) | yes | 81 of 81 | 5 of 5 | nothing (5 diagnostic settings are never compared) | 57 of 79 | it says no to: `-bigvent`, `-var`, `-robust`, `-flash`, `-baby`, `-insert`, `-amask`, `-vent_spacing` and 13 more; it fails at: `-exvivo` |
| [mri_watershed](freesurfer/mri_watershed.md) | yes | 42 of 42 | 41 of 41 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_ca_normalize](freesurfer/mri_ca_normalize.md) | yes | 41 of 41 | 40 of 40 | nothing (5 diagnostic settings are never compared) | no clean room |  |
| [mri_ca_register](freesurfer/mri_ca_register.md) | yes | 119 of 119 | 30 of 30 | nothing (6 diagnostic settings are never compared) | 104 of 117 | it says no to: `-GSMOOTH`, `-TWM`, `-write_gca`, `-RENORM_MAP`, `-TL`, `-AMASK`, `-EXAMPLE`, `-RENORM` and 5 more |
| [mri_ca_label](freesurfer/mri_ca_label.md) | yes | 93 of 93 | 21 of 21 | nothing (6 diagnostic settings are never compared) | 59 of 90 | it says no to: `-fcd`, `-WM`, `-SURF`, `-WMSA`, `-NORMPD`, `-bigventricles`, `-write_probs`, `-write_likelihood` and 20 more; it fails at: `-sa-aqueduct`, `-SA-VENT-FIX`, `-cross_sequence-new` |
| [mri_cc](freesurfer/mri_cc.md) | yes | 24 of 24 | 19 of 19 | nothing (1 diagnostic settings are never compared) | 24 of 24 | nothing |
| [seg2cc](freesurfer/seg2cc.md) | yes | 24 of 24 | 22 of 22 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_mask](freesurfer/mri_mask.md) | yes | 40 of 40 | 36 of 36 | nothing (1 diagnostic settings are never compared) | 40 of 40 | nothing |
| [mri_segment](freesurfer/mri_segment.md) | yes | 50 of 50 | 50 of 50 | nothing (5 diagnostic settings are never compared) | 50 of 50 | nothing |
| [mri_edit_wm_with_aseg](freesurfer/mri_edit_wm_with_aseg.md) | yes | 28 of 28 | 28 of 28 | nothing (1 diagnostic settings are never compared) | 28 of 28 | nothing |
| [mri_pretess](freesurfer/mri_pretess.md) | yes | 13 of 13 | 8 of 8 | nothing (2 diagnostic settings are never compared) | 13 of 13 | nothing |
| [mri_fill](freesurfer/mri_fill.md) | yes | 41 of 41 | 40 of 40 | nothing (1 diagnostic settings are never compared) | 41 of 41 | nothing |
| [mri_tessellate](freesurfer/mri_tessellate.md) | yes | 17 of 17 | 15 of 15 | nothing | no clean room |  |
| [mris_extract_main_component](freesurfer/mris_extract_main_component.md) | yes | 1 of 1 | 1 of 1 | nothing | no clean room |  |
| [mris_smooth](freesurfer/mris_smooth.md) | yes | 25 of 25 | 20 of 20 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_inflate](freesurfer/mris_inflate.md) | yes | 49 of 49 | 44 of 44 | nothing (2 diagnostic settings are never compared) | 49 of 49 | nothing |
| [mris_sphere](freesurfer/mris_sphere.md) | yes | 69 of 69 | 6 of 6 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_fix_topology](freesurfer/mris_fix_topology.md) | yes | 62 of 62 | 10 of 10 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_topo_fixer](freesurfer/mris_topo_fixer.md) | yes | 7 of 7 | 1 of 1 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_euler_number](freesurfer/mris_euler_number.md) | yes | 13 of 13 | 8 of 8 | nothing | no clean room |  |
| [mris_remesh](freesurfer/mris_remesh.md) | yes | 10 of 10 | 5 of 5 | nothing | no clean room |  |
| [mris_remove_intersection](freesurfer/mris_remove_intersection.md) | yes | 15 of 15 | 10 of 10 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_defects_pointset](freesurfer/mris_defects_pointset.md) | yes | 11 of 11 | 8 of 8 | nothing | no clean room |  |
| [defect2seg](freesurfer/defect2seg.md) | yes | 19 of 19 | 12 of 12 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_autodet_gwstats](freesurfer/mris_autodet_gwstats.md) | yes | 28 of 28 | 27 of 27 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_place_surface](freesurfer/mris_place_surface.md) | yes | 131 of 131 | 49 of 49 | nothing (3 diagnostic settings are never compared) | no clean room |  |
| [mris_curvature](freesurfer/mris_curvature.md) | yes | 41 of 41 | 36 of 36 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_curvature_stats](freesurfer/mris_curvature_stats.md) | yes | 43 of 43 | 40 of 40 | nothing | no clean room |  |
| [mris_register](freesurfer/mris_register.md) | yes | 82 of 82 | 3 of 3 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_jacobian](freesurfer/mris_jacobian.md) | yes | 14 of 14 | 9 of 9 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mrisp_paint](freesurfer/mrisp_paint.md) | yes | 20 of 20 | 13 of 13 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_ca_label](freesurfer/mris_ca_label.md) | yes | 25 of 25 | 4 of 4 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_volmask](freesurfer/mris_volmask.md) | yes | 25 of 25 | 13 of 13 | nothing | no clean room |  |
| [mri_label2label](freesurfer/mri_label2label.md) | yes | 69 of 69 | 64 of 64 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [label-cortex](freesurfer/label-cortex.md) | yes | 27 of 27 | 25 of 25 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_mergelabels](freesurfer/mri_mergelabels.md) | yes | 7 of 7 | 5 of 5 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_label2annot](freesurfer/mris_label2annot.md) | yes | 31 of 31 | 29 of 29 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_cor2label](freesurfer/mri_cor2label.md) | yes | 25 of 25 | 23 of 23 | nothing | no clean room |  |
| [mris_anatomical_stats](freesurfer/mris_anatomical_stats.md) | yes | 32 of 32 | 30 of 30 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_relabel_hypointensities](freesurfer/mri_relabel_hypointensities.md) | yes | 12 of 12 | 9 of 9 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_surf2volseg](freesurfer/mri_surf2volseg.md) | yes | 36 of 36 | 31 of 31 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_brainvol_stats](freesurfer/mri_brainvol_stats.md) | yes | 4 of 4 | 4 of 4 | nothing | no clean room |  |
| [mri_segstats](freesurfer/mri_segstats.md) | yes | 100 of 100 | 90 of 90 | nothing (1 diagnostic settings are never compared) | 88 of 97 | it says no to: `--o`, `--annot`, `--surf`, `--slabel`, `--label-thresh`, `--segbase`, `--annot aparc`, `--annot lh` and 1 more |
| [mri_seg_diff](freesurfer/mri_seg_diff.md) | yes | 15 of 15 | 14 of 14 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mergeseg](freesurfer/mergeseg.md) | yes | 16 of 16 | 9 of 9 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [vertexvol](freesurfer/vertexvol.md) | yes | 14 of 14 | 14 of 14 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [pctsurfcon](freesurfer/pctsurfcon.md) | yes | 31 of 31 | 29 of 29 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mris_calc](freesurfer/mris_calc.md) | yes | 67 of 67 | 61 of 61 | nothing (1 diagnostic settings are never compared) | 67 of 67 | nothing |
| [mris_convert](freesurfer/mris_convert.md) | yes | 73 of 73 | 65 of 65 | nothing | no clean room |  |
| [rca-surfreg](freesurfer/rca-surfreg.md) | yes | 36 of 36 | 36 of 36 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_vol2surf](freesurfer/mri_vol2surf.md) | yes | 93 of 93 | 85 of 85 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_surf2surf](freesurfer/mri_surf2surf.md) | yes | 106 of 106 | 102 of 102 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_vol2vol](freesurfer/mri_vol2vol.md) | yes | 78 of 78 | 73 of 73 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_label2vol](freesurfer/mri_label2vol.md) | yes | 43 of 43 | 36 of 36 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_volsynth](freesurfer/mri_volsynth.md) | yes | 81 of 81 | 77 of 77 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_matrix_multiply](freesurfer/mri_matrix_multiply.md) | yes | 12 of 12 | 12 of 12 | nothing | no clean room |  |
| [mri_robust_register](freesurfer/mri_robust_register.md) | yes | 69 of 69 | 66 of 66 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_coreg](freesurfer/mri_coreg.md) | yes | 77 of 77 | 76 of 76 | nothing (4 diagnostic settings are never compared) | no clean room |  |
| [mri_segreg](freesurfer/mri_segreg.md) | yes | 102 of 102 | 100 of 100 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [bbregister](freesurfer/bbregister.md) | yes | 114 of 114 | 10 of 10 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [fslregister](freesurfer/fslregister.md) | yes | 44 of 44 | 10 of 10 | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mni152reg](freesurfer/mni152reg.md) | yes | 14 of 14 | - | nothing (1 diagnostic settings are never compared) | no clean room |  |
| [mri_fwhm](freesurfer/mri_fwhm.md) | yes | 64 of 64 | 60 of 60 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mris_expand](freesurfer/mris_expand.md) | yes | 35 of 35 | 3 of 3 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [rca-base-init](freesurfer/rca-base-init.md) | yes | 17 of 17 | - | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [rca-long-tp-init](freesurfer/rca-long-tp-init.md) | yes | 25 of 25 | - | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [longmc](freesurfer/longmc.md) | yes | 22 of 22 | - | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_add_new_tp](freesurfer/mri_add_new_tp.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [mri_diff](freesurfer/mri_diff.md) | yes | 46 of 46 | 45 of 45 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_concatenate_lta](freesurfer/mri_concatenate_lta.md) | yes | 14 of 14 | 14 of 14 | nothing | no clean room |  |
| [mri_map_cpdat](freesurfer/mri_map_cpdat.md) | yes | 11 of 11 | 11 of 11 | nothing | no clean room |  |
| [mri_fuse_segmentations](freesurfer/mri_fuse_segmentations.md) | yes | 15 of 15 | 14 of 14 | nothing (2 diagnostic settings are never compared) | no clean room |  |
| [mri_compile_edits](freesurfer/mri_compile_edits.md) | yes | 8 of 8 | 6 of 6 | nothing | no clean room |  |
| [make_upright](freesurfer/make_upright.md) | yes | 1 of 1 | - | nothing | no clean room |  |
| [fname2stem](freesurfer/fname2stem.md) | yes | 1 of 1 | - | nothing | no clean room |  |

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
| help only | yes | FreeSurfer's help names it, its program does not know it; larmorx refuses it alike |
| diagnostic | never compared | a diagnostic or debugging setting, or a voxel or vertex to watch: no official program is ever given one (many make its licence check print the licence file), so it is written from the source and not compared |

On a whole head:

| State | Complete | Meaning |
|---|---|---|
| yes | yes | both programs ran it on a whole head's files (a volume of 256 x 256 x 256, surfaces of 120,000 vertices) and gave the same |
| differs | no | on a whole head larmorx's result is another one |
| long | never compared | FreeSurfer needs more than the time given here for one call on a head: the recorded heads' own steps, replayed, show the program there |
| refused | never compared | FreeSurfer refuses the call on a head's files (what it said is given) |
| - | never compared | the call reads no file a head has, or it only prints |

The clean room's:

| State | Complete | Meaning |
|---|---|---|
| same | yes | it ran the same call and wrote the same bytes |
| near | yes | it ran the same call; its results differ by the numbers given (its own validation record judges them) |
| refused | no | it says that it does not do this yet |
| fails | no | it failed where FreeSurfer did not |
| not asked | no | FreeSurfer accepted no call yet, so there was none to give it |
