# Validation: FreeSurfer's programs on DICOM series (replicas)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `a3fb0725a` with `validation/probes/fs-dicom-series/record.py`.

Every FreeSurfer program that is given a DICOM file reads its whole series with dcm2niix. In larmorx: crates-freesurfer/larmorx-freesurfer-io on the main package's port of dcm2niix (`docs/dcm2niix.md`); behaviour `specs/freesurfer-dicom-series.md`.

## Against FreeSurfer's programs, `reproduce`

Exit status, every line, every file and byte. FreeSurfer crashes, or gives memory contents (told by a second run with other memory): counted apart.

| what | runs | the same | FreeSurfer crashes | memory contents | different |
|---|---:|---:|---:|---:|---:|
| `mri_convert <file> o.mgz`, the public sets | 716 | 712 | 2 | 2 | 0 |
| `mri_info <file>`, the public sets | 716 | 714 | 2 | 0 | 0 |
| `mri_convert`, 18 ways to ask it, the public sets | 7,812 | 7,626 | 67 | 119 | 0 |
| 36 further calls (other programs, other names for the file, what follows the reading), four series | 144 | 113 | 27 | 4 | 0 |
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

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series_official.rs`: 240 small series under 24 calls: `reproduce` `1050c4115159938a5d9a24b8d700b6fa7a53e19c9c50253732aa1490ac2c28f3` (the official programs' own), default `d6da3d35803366f75891fbe6038cdec1e3cf5f97ecb2e03086a81268a79d6588`.

## Defects

FS-2103 to FS-2124 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-dicom-series.md`), and dcm2niix's own (`DCM-01` and on).
