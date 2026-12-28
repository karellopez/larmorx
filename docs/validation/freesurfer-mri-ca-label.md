# Validation: FreeSurfer's `mri_ca_label` (replica)

Status `experimental`. Generated 2026-12-27 on Linux x86_64 from commit `754498a462bc` with `validation/probes/fs-calabel/record.py` (the whole program: recon-all's call and every option).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_label/) on the atlas functions of larmorx-freesurfer-gca (the labelling, its Markov field, the topology rule, the renormalization by structure alignment), the volume and filter functions of larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program (`larmorx-freesurfer [--n-threads N] [--upstream-defects reproduce|fix] freesurfer mri_ca_label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_label), its own source's functions one at a time (the fs-calabel probe), and recon-all's recorded calls on the FreeSurfer reference heads.

## recon-all's recorded step

The replay tool (`larmorx_validation freesurfer-replay`): `-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz`, replayed with the port; the labels, the label intensities' file and the exit status compared:

- `reproduce`: 12 of 12 steps reproduced.
- `fix`: 12 of 12 steps reproduced.

Voxels whose label the default changes from FreeSurfer's: ds000005-sub-01-classic 0, ds000005-sub-01-classic-1thread 0, ds000114-sub-01-classic-base 0, ds000114-sub-01-classic-long 0, ds000114-sub-01-classic-tp1 0, ds000114-sub-01-classic-tp2 0, ds000228-sub-pixar008-classic 0, ds000256-sub-CTS203-classic-t2pial 0, ds002422-sub-02-classic 0, ds004173-sub-603309-classic 0, ds005003-sub-RS001-classic 0, ds005454-sub-16-classic 0. (The default differs in the last bits of the logarithms; no label of these heads depends on them.)

## The whole program against the official one

`validation/probes/fs-calabel/program.py`: command lines on small synthetic atlases and images (up to 32^3; with and without neighbour statistics, with hypointensities, as a temporal lobe's, of two inputs, with gradient inputs), every option, its messages and failures; the official program at one thread through the oracle-output cache, the port at the thread count given; exit status, both streams (times, peak memory and the thread count masked) and every file written. Not compared: the extra volumes of `-debug`, ported from the source only (no official run sets a diagnostic flag):

- the port at 1 thread: 177 cases (the official program succeeds in 117, ends with an error in 34 and crashes in 26: there the files and messages before its end are compared); `reproduce` 177 identical, 0 different, 0 not ported; `fix` 113 identical, 64 different with a notice, 0 without one.
- the port at 4 threads: 177 cases (the official program succeeds in 117, ends with an error in 34 and crashes in 26: there the files and messages before its end are compared); `reproduce` 177 identical, 0 different, 0 not ported; `fix` 113 identical, 64 different with a notice, 0 without one.

11 more, with `-debug_voxel`, were the same on 2026-12-22 and are not run again: no official program is started with an option of debugging any more.

## The steps one at a time

`validation/probes/fs-calabel/check.py`: FreeSurfer's own functions against the port's on the recorded heads, every line compared (the labels', atlas's and images' hashes after each step, the messages). `aseg`: recon-all's call step by step, with the likelihood and the ordered probabilities of its labels; `options`, `options2`: the options' steps on the recorded labels; `temporal`: `-tl`'s step, FreeSurfer's function given the memory it lacks (FS-1440), against the default:

- `aseg` on ds000005-sub-01-classic-1thread, the port at 1 thread: `reproduce` identical; `fix` line 284: 'post c180a96eb356713f' != 'post c180a96eb3566526'; standard output: 2 of 315 lines differ, by first word: post 1, topn 1.
- `aseg` on ds000228-sub-pixar008-classic-1thread, the port at 1 thread: `reproduce` identical; `fix` line 287: 'post c1809f7ba2a90f0e' != 'post c1809f7ba2a90a05'; standard output: 2 of 319 lines differ, by first word: post 1, topn 1.
- `aseg` on ds005003-sub-RS001-classic-1thread, the port at 1 thread: `reproduce` identical; `fix` line 288: 'post c181a0c80a355709' != 'post c181a0c80a355638'; standard output: 2 of 323 lines differ, by first word: post 1, topn 1.
- `options` on ds000005-sub-01-classic-1thread, the port at 1 thread: `reproduce` identical; `fix` line 8: 'topn 2672fe26c35b7beb' != 'topn 685f849412e4fb8f'; standard output: 10 of 46 lines differ, by first word: topn 1, iter 1, labels 4, 0 1, fixed 1, 235739 1, 91316 1.
- `options2` on ds000228-sub-pixar008-classic-1thread, the port at 1 thread: `reproduce` identical; `fix` line 1: 'error: mri_ca_label: could not compute inverse covariance for Left_WM_hypointensities (78)\x00' != 'error: mri_ca_label: could not compute inverse covariance for Left_WM_hypointensities (78)'.
- `temporal` on ds000005-sub-01-classic-1thread, the port at 1 thread: `fix` identical.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_CA_LABEL_CASES`; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `recon-all-short` (reproduce): larmorx 1785.9 MiB, FreeSurfer 1756.1 MiB.
- `recon-all-short` (fix): larmorx 1786.6 MiB, FreeSurfer 1756.1 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's whole call, FreeSurfer, the replica and the clean room (FreeSurfer runs it on one thread whatever the count). First estimates (loads of 28 to 47): the replica (commit 754498a46) and the clean room (commit ddca90a5c) in turns, two rounds each, beside other work; FreeSurfer's seconds are those of its own recorded runs of recon-all, on one thread and on four.

- recon-all's call, ds000005-sub-01: 1 thread: FreeSurfer 1239.41 s, larmorx 119.46 s, the clean room 17.21 s (2 runs of each port, FreeSurfer's own recorded one); 4 threads: FreeSurfer 1121.7 s, larmorx 94.55 s, the clean room 10.73 s (2 runs of each port, FreeSurfer's own recorded one).

## Defects

FS-1424 to FS-1440 and FS-1800 to FS-1804 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-ca-label.md`), with FS-01, FS-271, FS-291, FS-1352, FS-1353 and FS-1378 from the library modules.
