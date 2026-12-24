# Validation: FreeSurfer's programs on DICOM series (replicas)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `177aabd6e` with `validation/probes/fs-dicom-series/record.py`; the further calls, the seeded cases and random testing from `c4d97b747`.

Every FreeSurfer program that is given a DICOM file reads its whole series with dcm2niix. In larmorx: crates-freesurfer/larmorx-freesurfer-io on the main package's port of dcm2niix (`docs/dcm2niix.md`); behaviour `specs/freesurfer-dicom-series.md`.

## Against FreeSurfer's programs, `reproduce`

Exit status, every line, every file and byte. FreeSurfer crashes, or gives memory contents (told by a second run with other memory): counted apart.

| what | runs | the same | FreeSurfer crashes | memory contents | different |
|---|---:|---:|---:|---:|---:|
| `mri_convert <file> o.mgz`, the public sets | 716 | 712 | 2 | 2 | 0 |
| `mri_info <file>`, the public sets | 716 | 714 | 2 | 0 | 0 |
| `mri_convert`, 18 ways to ask it, the public sets | 7,812 | 7,625 | 68 | 119 | 0 |
| 37 further calls (other programs, other names for the file, what follows the reading), four series | 148 | 116 | 27 | 5 | 0 |
| `mri_convert`, made-up series | 1,300 | 1,288 | 1 | 11 | 0 |
| the seeded cases, on every platform (`tests/fs_dicom_series_official.rs`) | 240 | 195 | 45, with memory contents | | 0 |

A second DICOM series in one run crashes FreeSurfer (FS-2106): so do `mri_mask`, `mri_diff`, `mri_segstats` with two DICOM files and `mri_concat` with one, which it reads twice.

## By default, against what the files say

On the public sets 771 of 1,432 runs of `mri_convert` and `mri_info` give FreeSurfer's result; 661 another one with a notice of the defect, 0 without.

`places.py`: is every slice at the voxels its own file puts it, with its values? A tilted gantry's image is set straight, its voxels must lie between their neighbours' values.

| series | FreeSurfer: slices | straightened voxels | larmorx: slices | straightened voxels |
|---|---:|---:|---:|---:|
| made up, their files agreeing with one another | 3,254 of 4,705 | 2,917 of 17,089 | 4,985 of 4,993 | 9,163 of 9,163 |
| the public sets, up to 24 files a folder | 2,959 of 3,276 | 1,180 of 5,840 | 3,135 of 3,279 | 12,121 of 12,131 |

The slices larmorx has not: volumes computed from others (a mean of a diffusion series), which dcm2niix leaves out; in the public sets also GE's reversed volumes, turned as dcm2niix turns them (48), slices at uneven distances, which no volume can hold (6), and series that give no volume, with an error (87): localizers in three planes, which FreeSurfer's settings stack (`--dcm2niix-no-ForceStackSameSeries` gives a volume of each plane), and a gantry tilted along the rows. The straightened voxels counted wrong lie at the edge of a CT's field of view, where dcm2niix takes the nearer value rather than one between it and the filling.

`gradients.py`, 14 diffusion series whose files tell their directions: in the axes the table names, the largest angle between a direction and the files' own is 0.00 degrees; FreeSurfer's 24.09 (dcm_qa_philips/In/Vanderbilt_2018/601_WIP_dti_ax, FS-2119).

## Whole heads

`heads.py`, the machine's load 51: first estimates of the times. `mri_convert` in seconds (1 thread, 4 threads) and MiB; `recon-all -i <file> -motioncor`, the classic stream: its volumes and status against FreeSurfer's with `reproduce` and by default.

| head | files | FreeSurfer, s | larmorx, s | FreeSurfer, MiB | larmorx, MiB | `recon-all` |
|---|---:|---:|---:|---:|---:|---|
| a T1-weighted head | 192 | 2.56, 2.17 | 1.86, 1.70 | 56 | 36 | ends: same, same |
| the HCP's T1-weighted protocol | 208 | 3.28, 3.41 | 2.65, 2.71 | 84 | 50 | ends: same, same |
| several echoes | 960 | 15.32, 12.37 | 9.89, 9.77 | 256 | 145 | refuses several frames: same, same |

## `recon-all -i <file> -autorecon1`

The first head above, the classic stream, from the DICOM files to `brainmask.mgz`: larmorx's own `recon-all` with every program larmorx's, against FreeSurfer's own recorded run (4 threads on both sides). With `reproduce` (FreeSurfer's own `talairach_avi`, of which larmorx has a clean room alone) every one of the 31 files of the finished subject is FreeSurfer's; by default 10 differ: the bias correction's `exp` rounded exactly (steps 5 and 8), the Talairach matrix of the clean room, and what is made of them: `brainmask.mgz`, voxels: 40 of 16777216 differ, by at most 6.

| step | program | FreeSurfer, s | larmorx, s: `reproduce`, default | the step alone from FreeSurfer's inputs: `reproduce` | default |
|---:|---|---:|---:|---|---|
| 1 | `mri_convert` | 2.6 | 1.7, 2.7 | the same files | the same files |
| 2 | `mri_convert` | 4.1 | 5.6, 7.0 | the same files | the same files |
| 3 | `mri_add_xform_to_header` | 1.2 | 0.7, 1.0 | the same files | the same files |
| 4 | `lta_convert` | 0.2 | 0.1, 0.1 | the same files | the same files |
| 5 | `mri_nu_correct.mni` | 175.1 | 8.1, 9.8 | the same files | mri/orig_nu.mgz: voxels: 46 of 16777216 differ, by at most 1 |
| 6 | `talairach_avi` | 22.5 | 32.6, 1.9 | – | – |
| 7 | `talairach_afd` | 0.0 | 0.0, 0.0 | the same files | the same files |
| 8 | `mri_nu_correct.mni` | 203.4 | 33.9, 27.8 | the same files | mri/nu.mgz: voxels: 40 of 16777216 differ, by at most 1 |
| 9 | `mri_add_xform_to_header` | 0.7 | 0.3, 0.2 | the same files | the same files |
| 10 | `mri_normalize` | 111.0 | 37.0, 36.4 | the same files | the same files |
| 11 | `mri_em_register` | 370.4 | 42.5, 38.2 | the same files | the same files |
| 12 | `mri_watershed` | 29.0 | 15.4, 14.5 | the same files | the same files |
| | all | 920 | 178, 140 | | |

The times are first estimates (a machine with much other work, each side once).

## Random testing

`freesurfer-mri-convert-dicom` and `freesurfer-mri-info-dicom` (`docs/validation/difftest.md`): series made for each call, one in six with damaged bytes, seed `20261229`, 6,867 calls: 5,619 agree, 1,131 name a correction that changed nothing, 112 are undefined (FreeSurfer's memory, crashes), 4 ended at the time limit (FreeSurfer hangs on an image it has freed, FS-2103), 1 differ, on damaged files: `validation/difftest/triage.toml` says why.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series_official.rs`: 240 small series under 24 calls: `reproduce` `1050c4115159938a5d9a24b8d700b6fa7a53e19c9c50253732aa1490ac2c28f3` (the official programs' own), default `e87fda3caef7082f22c5596c1b47b47846011111ed06f5997001464b91a453ef`.

## Defects

FS-2103 to FS-2126 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-dicom-series.md`), and dcm2niix's own (`DCM-01` and on).
