| Steps | Program | Whose programs ran | FreeSurfer (s) | This run (s) | Files | The result |
|---|---|---|---|---|---|---|
| 1 | mri_convert | larmorx: mri_convert | 1 | 1 | 6 | same; a log differs |
| 2 | mri_convert | larmorx: mri_convert | 1 | 3 | 2 | same |
| 3 | mri_add_xform_to_header | larmorx: mri_add_xform_to_header | 1 | 1 | 2 | same |
| 4 | lta_convert | larmorx: lta_convert | 0 | 0 | 1 | same |
| 5 | mri_nu_correct.mni | larmorx: mri_nu_correct.mni | 130 | 8 | 2 | same; a log differs |
| 6 | talairach_avi | larmorx: avi2talxfm, getfullpath, lta_convert, mri_convert; FreeSurfer: analyzeto4dfp, compute_vox2vox, gauss_4dfp, ifh2hdr, imgreg_4dfp, mpr2mni305, talairach_avi | 21 | 29 | 4 | same |
| 7 | talairach_afd | larmorx: talairach_afd | 0 | 0 | 3 | same |
| 8 | mri_nu_correct.mni | larmorx: mri_nu_correct.mni | 148 | 29 | 4 | same; a log differs |
| 9 | mri_add_xform_to_header | larmorx: mri_add_xform_to_header | 1 | 1 | 1 | same |
| 10 | mri_normalize | larmorx: mri_normalize | 61 | 32 | 2 | same |
| 11 | mri_em_register | larmorx: mri_em_register | 158 | 113 | 3 | same |
| 12 | mri_watershed | larmorx: mri_watershed | 10 | 11 | 2 | same |
| 13 | mri_em_register | larmorx: mri_em_register | 135 | 90 | 4 | same |
| 14 | mri_ca_normalize | larmorx: mri_ca_normalize | 36 | 29 | 3 | same |
| 15 | mri_ca_register | larmorx: mri_ca_register | 3660 | 4031 | 3 | same |
| 16 | mri_ca_label | larmorx: mri_ca_label | 1122 | 171 | 3 | same |
| 17 | seg2cc | larmorx: seg2cc | 19 | 32 | 3 | same |
| 18 | mri_normalize | larmorx: mri_normalize | 75 | 67 | 3 | same |
| 19 | mri_mask | larmorx: mri_mask | 0 | 1 | 2 | same |
| 20 | AntsDenoiseImageFs | larmorx: AntsDenoiseImageFs | 21 | 9 | 2 | same |
| 21 | mri_segment | larmorx: mri_segment | 37 | 41 | 2 | same |
| 22 | mri_edit_wm_with_aseg | larmorx: mri_edit_wm_with_aseg | 16 | 14 | 1 | same |
| 23 | mri_pretess | larmorx: mri_pretess | 1 | 2 | 1 | same |
| 24 | mri_fill | larmorx: mri_fill | 35 | 74 | 3 | same |
| 25 | mri_pretess | larmorx: mri_pretess | 1 | 1 | 3 | same |
| 26 | mri_tessellate | larmorx: mri_tessellate | 1 | 1 | 1 | same |
| 27 | mris_extract_main_component | larmorx: mris_extract_main_component | 0 | 1 | 1 | same |
| 28 | mri_pretess | larmorx: mri_pretess | 1 | 1 | 2 | same |
| 29 | mri_tessellate | larmorx: mri_tessellate | 1 | 1 | 1 | same |
| 30 | mris_extract_main_component | larmorx: mris_extract_main_component | 0 | 1 | 1 | same |
| 31 to 32 | mris_smooth | larmorx: mris_smooth | 3 | 4 | 4 | same |
| 33 to 34 | mris_inflate | larmorx: mris_inflate | 16 | 40 | 4 | same |
| 35 to 36 | mris_sphere | larmorx: mris_sphere | 122 | 326 | 4 | same |
| 37 to 38 | mris_fix_topology | larmorx: mris_fix_topology | 380 | 333 | 9 | same |
| 39 | defect2seg | larmorx: defect2seg | 20 | 9 | 6 | same |
| 40 to 41 | mris_remesh | larmorx: mris_remesh | 64 | 37 | 2 | same |
| 42 to 43 | mris_remove_intersection | larmorx: mris_remove_intersection | 8 | 12 | 3 | same |
| 44 to 45 | mris_autodet_gwstats | larmorx: mris_autodet_gwstats | 5 | 7 | 4 | same |
| 46 to 47 | mris_place_surface | larmorx: mris_place_surface | 416 | 58 | 4 | same |
| 48 | label-cortex | larmorx: mri_label2label; FreeSurfer: UpdateNeeded, label-cortex | 11 | 4 | 3 | same |
| 49 | mri_label2label | larmorx: mri_label2label | 11 | 4 | 2 | same |
| 50 | label-cortex | larmorx: mri_label2label; FreeSurfer: UpdateNeeded, label-cortex | 9 | 4 | 3 | same |
| 51 | mri_label2label | larmorx: mri_label2label | 10 | 4 | 2 | same |
| 52 to 53 | mris_smooth | larmorx: mris_smooth | 5 | 6 | 4 | same |
| 54 to 55 | mris_inflate | larmorx: mris_inflate | 36 | 33 | 6 | same |
| 56 to 59 | mris_curvature | larmorx: mris_curvature | 66 | 63 | 16 | same |
| 60 to 61 | mris_sphere | larmorx: mris_sphere | 815 | 384 | 4 | same |
| 62 | rca-surfreg | larmorx: mris_register; FreeSurfer: UpdateNeeded, fsr-getxopts, rca-surfreg | 902 | 101 | 6 | same |
| 63 to 64 | mris_jacobian | larmorx: mris_jacobian | 4 | 2 | 3 | same |
| 65 to 66 | mrisp_paint | larmorx: mrisp_paint | 2 | 2 | 4 | same |
| 67 to 68 | mris_ca_label | larmorx: mris_ca_label | 23 | 8 | 4 | same |
| 69 to 77 | mris_place_surface | larmorx: mris_place_surface | 696 | 111 | 16 | same |
| 78 | vertexvol | larmorx: mris_calc, mris_convert; FreeSurfer: UpdateNeeded, vertexvol | 2 | 2 | 2 | same |
| 79 to 83 | mris_place_surface | larmorx: mris_place_surface | 35 | 9 | 5 | same |
| 84 | vertexvol | larmorx: mris_calc, mris_convert; FreeSurfer: UpdateNeeded, vertexvol | 3 | 2 | 2 | same |
| 85 to 86 | mris_curvature_stats | larmorx: mris_curvature_stats | 5 | 4 | 19 | same |
| 87 | mris_volmask | larmorx: mris_volmask | 181 | 7 | 4 | same |
| 88 to 91 | mris_ca_label | larmorx: mris_ca_label | 40 | 18 | 8 | same |
| 92 to 93 | pctsurfcon | larmorx: mri_concat, mri_segstats; FreeSurfer: mri_vol2surf, pctsurfcon | 5 | 7 | 9 | same |
| 94 | mri_relabel_hypointensities | larmorx: mri_relabel_hypointensities | 11 | 4 | 2 | same |
| 95 | mri_surf2volseg | larmorx: mri_surf2volseg | 5 | 4 | 2 | same |
| 96 | mri_brainvol_stats | larmorx: mri_brainvol_stats | 3 | 3 | 2 | same |
| 97 to 100 | mri_surf2volseg | larmorx: mri_surf2volseg | 233 | 18 | 7 | same |
| 101 | mri_segstats | larmorx: mri_segstats | 73 | 16 | 2 | same |
| 102 to 109 | mris_anatomical_stats | larmorx: mris_anatomical_stats | 13 | 13 | 17 | same |
| 110 | mri_segstats | larmorx: mri_segstats | 23 | 10 | 2 | same |
| 111 to 132 | mri_label2label | larmorx: mri_label2label | 71 | 82 | 23 | same |
| 133 | mris_label2annot | larmorx: mris_label2annot | 1 | 1 | 1 | same |
| 134 to 147 | mri_label2label | larmorx: mri_label2label | 41 | 52 | 14 | same |
| 148 to 149 | mris_label2annot | larmorx: mris_label2annot | 1 | 2 | 2 | same |
| 150 to 151 | mris_anatomical_stats | larmorx: mris_anatomical_stats | 3 | 3 | 4 | same |
| 152 to 173 | mri_label2label | larmorx: mri_label2label | 71 | 86 | 22 | same |
| 174 | mris_label2annot | larmorx: mris_label2annot | 1 | 1 | 1 | same |
| 175 to 188 | mri_label2label | larmorx: mri_label2label | 42 | 55 | 14 | same |
| 189 to 190 | mris_label2annot | larmorx: mris_label2annot | 1 | 2 | 2 | same |
| 191 to 192 | mris_anatomical_stats | larmorx: mris_anatomical_stats | 3 | 4 | 2 | same |
