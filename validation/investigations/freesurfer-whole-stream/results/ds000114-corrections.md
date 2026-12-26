| Run | Step | Program | With the corrections alone | Its notices | With the default |
|---|---|---|---|---|---|
| base | 7 | `mri_nu_correct.mni` | the recording's | FS-1053, FS-1335 | `mri/orig_nu.mgz` (35 of 16,777,216 values, by at most 1) |
| base | 10 | `mri_nu_correct.mni` | the recording's | FS-1335 | `mri/nu.mgz` (35 of 16,777,216 values, by at most 3) |
| base | 16 | `mri_ca_normalize` | `mri/ctrl_pts.mgz` (549 of 100,663,296 values, by at most 112.842), `mri/norm.mgz` (101,925 of 16,777,216 values, by at most 3) | FS-1461 | `mri/ctrl_pts.mgz` (549 of 100,663,296 values, by at most 112.842), `mri/norm.mgz` (101,925 of 16,777,216 values, by at most 3) |
| base | 39 | `mris_fix_topology` | `surf/lh.orig.premesh` | FS-1756, FS-627 | `surf/lh.orig.premesh` |
| base | 40 | `mris_fix_topology` | `surf/rh.orig.premesh` | FS-1756, FS-627 | `surf/rh.orig.premesh` |
| base | 67 | `mrisp_paint` | the recording's |  | `surf/lh.avg_curv` (89,637 of 104,026 values, by at most 2.5183e-06) |
| base | 68 | `mrisp_paint` | the recording's |  | `surf/rh.avg_curv` (90,069 of 104,269 values, by at most 3.06964e-06) |
| base | 87 | `mris_curvature_stats` | the recording's | FS-1571, FS-375 | `surf/lh.smoothwm.BE.crv` (270 of 104,026 values, by at most 3.8147e-05), `surf/lh.smoothwm.C.crv` (245 of 104,026 values, by at most 1.43051e-06), `surf/lh.smoothwm.FI.crv` (310 of 104,026 values, by at most 3.8147e-05), 4 more |
| base | 88 | `mris_curvature_stats` | the recording's | FS-1571, FS-375 | `stats/rh.curv.stats`, `surf/rh.smoothwm.BE.crv` (256 of 104,269 values, by at most 5.72205e-06), `surf/rh.smoothwm.C.crv` (229 of 104,269 values, by at most 4.76837e-07), 5 more |
| base | 90 | `mris_ca_label` | `label/lh.aparc.a2009s.annot` (10 of 104,026 vertices) | FS-1685 | `label/lh.aparc.a2009s.annot` (10 of 104,026 vertices) |
| base | 91 | `mris_ca_label` | `label/rh.aparc.a2009s.annot` (1 of 104,269 vertices) | FS-1685 | `label/rh.aparc.a2009s.annot` (1 of 104,269 vertices) |
| `-long` | 16 | `mri_nu_correct.mni` | the recording's | FS-1335 | `mri/nu.mgz` (21 of 16,777,216 values, by at most 3) |
| `-long` | 18 | `mri_nu_correct.mni` | the recording's | FS-1053, FS-1335 | `mri/orig_nu.mgz` (22 of 16,777,216 values, by at most 1) |
| `-long` | 54 | `mrisp_paint` | the recording's |  | `surf/lh.avg_curv` (89,012 of 104,026 values, by at most 2.74181e-06) |
| `-long` | 55 | `mrisp_paint` | the recording's |  | `surf/rh.avg_curv` (90,731 of 104,269 values, by at most 4.61936e-06) |
| `-long` | 74 | `mris_curvature_stats` | the recording's | FS-1571, FS-375 | `surf/lh.smoothwm.BE.crv` (257 of 104,026 values, by at most 7.62939e-05), `surf/lh.smoothwm.C.crv` (231 of 104,026 values, by at most 1.90735e-06), `surf/lh.smoothwm.FI.crv` (281 of 104,026 values, by at most 7.62939e-05), 4 more |
| `-long` | 75 | `mris_curvature_stats` | the recording's | FS-1571 | `surf/rh.smoothwm.BE.crv` (251 of 104,269 values, by at most 9.15527e-05), `surf/rh.smoothwm.C.crv` (226 of 104,269 values, by at most 1.90735e-06), `surf/rh.smoothwm.FI.crv` (280 of 104,269 values, by at most 9.15527e-05), 4 more |
| `-long` | 77 | `mris_ca_label` | `label/lh.aparc.a2009s.annot` (4 of 104,026 vertices) | FS-1685 | `label/lh.aparc.a2009s.annot` (4 of 104,026 vertices) |
