# Validation: the longitudinal stream's last programs (FreeSurfer, replicas)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `2f825ded950f` with `validation/probes/fs-longitudinal/record.py`.

`mri_concatenate_lta`, `mri_map_cpdat` and `mri_fuse_segmentations` (`recon-all -long`, `-base`), `mri_diff` (`mri_add_new_tp`, `-base`) and `mri_compile_edits` (`-show-edits`): crates-freesurfer/larmorx-freesurfer-volumes, the larmorx-freesurfer program.

## Against FreeSurfer's programs

`check.py` (its README), seeds 1 (700 cases) and 2 (3,500 cases): exit status, both streams and every file. Not compared: FreeSurfer crashes, or reads memory it does not own. By default a result differs only with a notice that names the defect.

| program | cases | reproduce: same | not compared | different | default: different, noted | without a notice |
|---|---|---|---|---|---|---|
| `mri_concatenate_lta` | 947 | 769 | 178 | 0 | 255 | 0 |
| `mri_diff` | 1,310 | 1,280 | 30 | 0 | 152 | 0 |
| `mri_map_cpdat` | 932 | 930 | 2 | 0 | 36 | 0 |
| `mri_fuse_segmentations` | 953 | 947 | 6 | 0 | 56 | 0 |
| `mri_compile_edits` | 58 | 56 | 2 | 0 | 32 | 0 |

## On a head's own volumes

`real.py` on `ds000005-sub-01-classic`'s volumes (256 voxels a side), one thread on both sides, medians of 3 rounds, FreeSurfer and larmorx in turn; the machine's load 42 to 48: first estimates of the times.

| call | reproduce | default | FreeSurfer, s | larmorx, s | FreeSurfer, MiB | larmorx, MiB |
|---|---|---|---|---|---|---|
| `mri_diff --pix-only --ssd norm.mgz nu.mgz` | SAME | SAME | 3.29 | 0.49 | 39 | 44 |
| `mri_diff norm.mgz nu.mgz --diff o.mgz --log o.log --avg-diff o.avg --rms` | SAME | SAME | 7.71 | 3.65 | 104 | 108 |
| `mri_diff norm.mgz norm2.mgz` | SAME | SAME | 3.61 | 0.48 | 48 | 48 |
| `mri_diff aseg.mgz aseg.auto.mgz --segdiff 17 o.mgz --no-exit-on-diff` | SAME | SAME | 6.08 | 0.74 | 205 | 138 |
| `mri_diff t.m3z t2.m3z` | SAME | SAME | 5.77 | 4.43 | 1062 | 1064 |
| `mri_fuse_segmentations -a aseg.mgz aseg2.mgz -c nocc.mgz nocc2.mgz -n norm.mgz moved.mg...` | SAME | SAME | 16.69 | 8.68 | 436 | 442 |
| `mri_compile_edits -sdir . edited o.mgz` | SAME | SAME | 5.15 | 1.08 | 167 | 185 |
| `mri_concatenate_lta -invert1 back.lta back.lta o.lta` | SAME | SAME | 0.01 | 0.01 | 48 | 48 |

## Golden cases

`tests/longitudinal_golden.rs`: 13 cases on volumes of a few voxels, on every platform: `reproduce` `491a43476dfe1fc9babee75e44cb7fe7ddb6a84faeaf48ca3e2575852b3e7ff2` (FreeSurfer's programs on the same inputs), default `491a43476dfe1fc9babee75e44cb7fe7ddb6a84faeaf48ca3e2575852b3e7ff2`. `tests/fs_longitudinal_official.rs`: seed 1's 700 cases.

## Defects

FS-2086 to FS-2095, FS-2098, FS-2100 to FS-2102 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-longitudinal.md`).
