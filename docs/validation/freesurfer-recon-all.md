# Validation: FreeSurfer's `recon-all`, its helpers and `mri_seg_diff` (replica)

Status `experimental`. Generated 2026-12-30 on Linux x86_64 from commit `1630c661eb7a` with
`validation/probes/fs-recon-all/record.py` (queue items 3.7-01 to 3.7-13).

- **Replica:** `crates-freesurfer/larmorx-freesurfer-recon`, the larmorx-freesurfer program (`larmorx-freesurfer
  [--upstream-defects reproduce|fix] freesurfer recon-all ...`).
- **Reference:** FreeSurfer 8.2.0's official scripts and `mri_seg_diff` (Ubuntu 22.04, `/bin/tcsh` 6.21.00).
- **Not in this record:** the programs themselves: each has its own record; whole heads with larmorx's programs:
  `validation/investigations/freesurfer-whole-stream`. The longitudinal stream's own programs: `freesurfer-longitudinal.md`;
  a whole head through that stream has not been compared yet.

## Against the official programs

`reproduce` must give FreeSurfer's result; the default may differ only where it names a defect it corrects. "Not
reproduced": tcsh's trace of its own lines (`-debug`, `-verbose`, `-echo`), a name with a blank, which FreeSurfer splits, and the links of `-curvHK -parallel`, which FreeSurfer now and then loses (FS-1833). In the whole runs (all sets but the last three) every file's mode is compared too.

| Set | What is compared | Cases | `reproduce` identical | not reproduced | different | default identical | different, with a notice | without |
|---|---|---|---|---|---|---|---|---|
| `helpers` | UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version, rca-config, rca-config2csh, csvprint and mri_seg_diff: every option, message and failure; the status, both streams and every file | 264 | 263 | 1 | 0 | 241 | 20 | 3 |
| `records` | recon-all from its first line to its last without a step: the subject's folders and records, -clean and -superclean, the points, the guards, -onlyversions; the status, both streams and every file | 57 | 57 | 0 | 0 | 48 | 9 | 0 |
| `steps` | recon-all's first steps (-i, -T2, -FLAIR, -xmask, -motioncor), with -dontrun and run on small volumes; the status, both streams and every file | 23 | 23 | 0 | 0 | 8 | 15 | 0 |
| `volumes` | every step on the volumes (from -synthstrip to -fill), printed with -dontrun: on a new subject, on one an earlier run made and on one with newer files, with every flag of theirs, both streams, sMRIPrep's calls; and real runs that end at their first program; the same | 281 | 281 | 0 | 0 | 215 | 66 | 0 |
| `surfaces` | every step on the surfaces, printed with -dontrun: on a new subject, on one an earlier run made and on one with newer files, with every flag of theirs; the same | 143 | 143 | 0 | 0 | 132 | 11 | 0 |
| `last` | whole streams (-all) and the last steps (from -curvstats to -termscript), printed with -dontrun, sMRIPrep's calls among them; the same | 90 | 90 | 0 | 0 | 83 | 7 | 0 |
| `runs` | whole real runs with stand-ins in the programs' places (each writes down its call and makes its files): both streams, the retries of the Talairach check, edits, a failure at the first and at the second call of every program; the same, and each program's arguments, folder and thread counts | 212 | 212 | 0 | 0 | 205 | 7 | 0 |
| `surface-runs` | real runs of the steps on the surfaces with stand-ins: one hemisphere after the other and side by side, the second fix of the topology, a person's points, a failure at three calls of every program; the same | 167 | 164 | 3 | 0 | 95 | 72 | 0 |
| `last-runs` | real runs with stand-ins of recon-all -all from the image to the last table, and of the last steps, a failure at three calls of every program; the same | 103 | 103 | 0 | 0 | 102 | 1 | 0 |
| `random-runs` | random real runs with stand-ins: a subject in one of five states, one to six flags, a program that fails in a third of them, a quarter with -dontrun; the same | 1200 | 1200 | 0 | 0 | 1137 | 63 | 0 |
| `random-surfaces` | the same for the steps on the surfaces | 900 | 900 | 0 | 0 | 875 | 25 | 0 |
| `random-last` | the same for the groups of steps and the last ones | 400 | 400 | 0 | 0 | 387 | 13 | 0 |
| `long` | the scripts of the longitudinal stream's start (rca-long-tp-init, rca-base-init, longmc, mri_add_new_tp, make_upright, fname2stem) with stand-ins for their programs: every option, message and failure; the status, both streams, every file and its mode | 192 | 192 | 0 | 0 | 153 | 37 | 2 |
| `long-runs` | recon-all -base, -long, -long-samseg, -addtp and -restart with stand-ins: a base made, a time point from it, both again after edits, a failure at their programs; the same | 49 | 48 | 1 | 0 | 14 | 35 | 0 |
| `random-long` | random calls of -base and -long with the steps' flags, a program that fails in a third of them; the same | 800 | 800 | 0 | 0 | 640 | 160 | 0 |
| `edits` | recon-all -show-edits on a subject edited by hand, with FreeSurfer's and larmorx's own mri_compile_edits, and SET_FS_CMD_TIMING's two files; the same | 14 | 14 | 0 | 0 | 10 | 4 | 0 |
| `sbatch` | recon-all -sbatch with a program in the queue's place that writes down what it is given: the account, the job's name, the threads, no account, no queue, a queue that fails; the status, both streams and every file | 20 | 20 | 0 | 0 | 5 | 15 | 0 |
| `calls` | recon-all's calls: sMRIPrep's and the reference runs', the longitudinal stream's, every refusal; the status, the messages and every variable of the script once its checks are done | 148 | 148 | 0 | 0 | 131 | 17 | 0 |
| `flags` | every flag of recon-all by each of its names and every parameter, in both streams; the same | 1028 | 1022 | 6 | 0 | 1006 | 22 | 0 |
| `random` | random calls of three to eight flags; the same | 400 | 400 | 0 | 0 | 367 | 33 | 0 |

445,541 variables compared in the last three sets. Masked on both sides: dates, process numbers, temporary names, the
system's name, limits and memory, `ls -l`'s lines, the figures of `fs_time`.

Recorded: `tests/recon_official.rs` (the digests of the official runs; the default's on every system).

## The recorded runs

Six heads, each recorded three times (the classic stream with 4 threads and with 1, FreeSurfer 8's stream), a seventh with its
T2-weighted image, and an eighth longitudinally (two time points, their base, one of them again from the base). larmorx's recon-all ran from the
T1-weighted image with every program played from the recording (`recorded.py steps`): 23 of 23 runs without a difference in 4431
recorded calls: the program, its arguments, folder and environment, every file of the subject's folder before the call, the list of commands and the
state at the end. (Not compared: the environment's dump, `touch/nu.touch`'s date, the logs that hold a run's times (`rca-base-init.log`, `rca-long-tp-init.log`, `orig_nu.log`), and `talairach_avi_QA.log`, which the
recorded session's language made `0,00000`: FS-1679.)

`-dontrun` on the finished recorded subjects (`recorded.py dontrun`: every name, link and time), twelve calls each, sMRIPrep's among them, against
the official script: 204 of 204 identical, output and folder.

## sMRIPrep's calls one after the other

sMRIPrep (0.20) runs recon-all in nine calls and, before each, looks at the subject's files and their times to leave out what is there. Its own interface asked for the
calls, once on a subject FreeSurfer's script works on and once on larmorx's (`smriprep_calls.py`, the programs replaced by stand-ins): 31 scenarios (one image or two, a T2 or a FLAIR image,
voxels under 1 mm, a wide field of view, both streams, everything again on the finished subject, a failure at one of 20 programs and a second run that goes on), 349 calls with
`reproduce`: 31 of 31 scenarios the same, each call's command, status, streams, files and modes. The default goes on where FreeSurfer 8.2.0 stops for images with voxels under 1 mm (FS-1834).

## `mri_seg_diff` on the recorded heads

recon-all runs it only on a second run after a person's edit, which no recording has: here with recon-all's own relabelling
of the hypointensities in the place of the edit, on the six classic recordings (the difference of two equal segmentations,
of two different ones, and the difference merged back): 18 of 18 calls give FreeSurfer's volumes, voxels and header, in
both modes. Wall times, medians of the six heads, one run each beside other jobs (a first estimate): equal: FreeSurfer 5.44 s, larmorx 0.89 s; diff: FreeSurfer 5.61 s, larmorx 1.05 s; merge: FreeSurfer 5.64 s, larmorx 1.21 s. (Measured by
relay 81 on `b0be2a30e`, the program unchanged since.)

## Memory

- mri_seg_diff diff (reproduce): larmorx 200.5 MiB, FreeSurfer 205.8
- mri_seg_diff diff (fix): larmorx 200.5 MiB, FreeSurfer 205.8
- mri_seg_diff merge (reproduce): larmorx 200.0 MiB, FreeSurfer 205.8
- mri_seg_diff merge (fix): larmorx 200.8 MiB, FreeSurfer 205.8
- recon-all's last 29 programs: larmorx 652 MiB, FreeSurfer 822
