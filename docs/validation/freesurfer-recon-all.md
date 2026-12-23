# Validation: FreeSurfer's `recon-all` (command line, records, first steps), its helpers and `mri_seg_diff` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `d183567cf31a` with
`validation/probes/fs-recon-all/record.py` (queue items 3.7-01, 3.7-07 to 3.7-13 and the start of 3.7-02).

- **Replica:** `crates-freesurfer/larmorx-freesurfer-recon`, the larmorx-freesurfer program (`larmorx-freesurfer
  [--upstream-defects reproduce|fix] freesurfer recon-all ...`).
- **Reference:** FreeSurfer 8.2.0's official scripts and `mri_seg_diff` (Ubuntu 22.04, `/bin/tcsh` 6.21.00).
- **Not in this record:** the steps after `orig.mgz`: recon-all's port stops before it writes anything when a call asks
  for one, and names it.

## Against the official programs

`reproduce` must give FreeSurfer's result; the default may differ only where it names a defect it corrects. "Not
reproduced": tcsh's trace of its own lines (`-debug`, `-verbose`, `-echo`) and `-umask`.

| Set | What is compared | Cases | `reproduce` identical | not reproduced | different | default identical | different, with a notice | without |
|---|---|---|---|---|---|---|---|---|
| `helpers` | UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version, rca-config, rca-config2csh and mri_seg_diff: every option, message and failure; the status, both streams and every file | 222 | 221 | 1 | 0 | 208 | 14 | 0 |
| `records` | recon-all from its first line to its last without a step: the subject's folders and records, -clean and -superclean, the points, the guards, -onlyversions; the status, both streams and every file | 57 | 56 | 1 | 0 | 48 | 9 | 0 |
| `steps` | recon-all's first steps (-i, -T2, -FLAIR, -xmask, -motioncor), with -dontrun and run on small volumes; the status, both streams and every file | 23 | 23 | 0 | 0 | 8 | 15 | 0 |
| `calls` | recon-all's calls: sMRIPrep's and the reference runs', the longitudinal stream's, every refusal; the status, the messages and every variable of the script once its checks are done | 148 | 148 | 0 | 0 | 131 | 17 | 0 |
| `flags` | every flag of recon-all by each of its names and every parameter, in both streams; the same | 1028 | 1022 | 6 | 0 | 1006 | 22 | 0 |
| `random` | random calls of three to eight flags; the same | 400 | 400 | 0 | 0 | 367 | 33 | 0 |

445,541 variables compared in the last three sets. Masked on both sides: dates, process numbers, temporary names, the
system's name, limits and memory, `ls -l`'s lines, the figures of `fs_time`.

Recorded: `tests/recon_official.rs` (the digests of the official runs; the default's on every system).

## `mri_seg_diff` on the recorded heads

recon-all runs it only on a second run after a person's edit, which no recording has: here with recon-all's own relabelling
of the hypointensities in the place of the edit, on the six classic recordings (the difference of two equal segmentations,
of two different ones, and the difference merged back): 18 of 18 calls give FreeSurfer's volumes, voxels and header, in
both modes. Wall times, medians of the six heads, one run each beside other jobs (a first estimate): equal: FreeSurfer 6.23 s, larmorx 1.25 s; diff: FreeSurfer 7.04 s, larmorx 1.56 s; merge: FreeSurfer 7.07 s, larmorx 1.56 s.

## Memory

- mri_seg_diff diff (reproduce): larmorx 200.5 MiB, FreeSurfer 205.8
- mri_seg_diff diff (fix): larmorx 200.0 MiB, FreeSurfer 205.8
- mri_seg_diff merge (reproduce): larmorx 199.5 MiB, FreeSurfer 205.8
- mri_seg_diff merge (fix): larmorx 200.5 MiB, FreeSurfer 205.8
