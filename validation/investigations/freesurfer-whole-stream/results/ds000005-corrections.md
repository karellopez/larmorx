| Step | Program | With the corrections alone | Its notices | With the default |
|---|---|---|---|---|
| 5 | `mri_nu_correct.mni` | the recording's | FS-1053, FS-1335 | `mri/orig_nu.mgz` (103 of 16,777,216 values, by at most 1) |
| 8 | `mri_nu_correct.mni` | the recording's | FS-1335 | `mri/nu.mgz` (103 of 16,777,216 values, by at most 2) |
| 14 | `mri_ca_normalize` | `mri/ctrl_pts.mgz` (164 of 100,663,296 values, by at most 110.512), `mri/norm.mgz` (60,803 of 16,777,216 values, by at most 2) | FS-1461 | `mri/ctrl_pts.mgz` (164 of 100,663,296 values, by at most 110.512), `mri/norm.mgz` (60,803 of 16,777,216 values, by at most 2) |
| 65 | `mrisp_paint` | the recording's |  | `surf/lh.avg_curv` (106,698 of 123,004 values, by at most 2.5928e-06) |
| 66 | `mrisp_paint` | the recording's |  | `surf/rh.avg_curv` (105,323 of 121,436 values, by at most 3.63588e-06) |
| 85 | `mris_curvature_stats` | the recording's | FS-1571, FS-375 | `stats/lh.curv.stats`, `surf/lh.smoothwm.BE.crv` (263 of 123,004 values, by at most 0.00195312), `surf/lh.smoothwm.C.crv` (231 of 123,004 values, by at most 1.90735e-05), 5 more |
| 86 | `mris_curvature_stats` | the recording's | FS-1571, FS-375 | `surf/rh.smoothwm.BE.crv` (306 of 121,436 values, by at most 6.10352e-05), `surf/rh.smoothwm.C.crv` (263 of 121,436 values, by at most 1.90735e-06), `surf/rh.smoothwm.FI.crv` (325 of 121,436 values, by at most 6.10352e-05), 4 more |
| 89 | `mris_ca_label` | `label/rh.aparc.a2009s.annot` (4 of 121,436 vertices) | FS-1685 | `label/rh.aparc.a2009s.annot` (4 of 121,436 vertices) |
| 91 | `mris_ca_label` | `label/rh.aparc.DKTatlas.annot` (4 of 121,436 vertices) | FS-1685 | `label/rh.aparc.DKTatlas.annot` (4 of 121,436 vertices) |

with the corrections alone, 187 of 190 steps give the recording's files; with the default, 181 of 190 steps give the recording's files
