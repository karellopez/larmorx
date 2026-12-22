# Validation: FreeSurfer's `mri_ca_label` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `26c62a33eb61` with `validation/probes/fs-calabel/record.py` (the whole program: recon-all's call and every option).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_label/) on the atlas functions of larmorx-freesurfer-gca (the labelling, its Markov field, the topology rule, the renormalization by structure alignment), the volume and filter functions of larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program (`larmorx-freesurfer [--n-threads N] [--upstream-defects reproduce|fix] freesurfer mri_ca_label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_label), its own source's functions one at a time (the fs-calabel probe), and recon-all's recorded calls on the FreeSurfer reference heads.

## recon-all's recorded step

The replay tool (`larmorx_validation freesurfer-replay`): `-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz`, replayed with the port; the labels, the label intensities' file and the exit status compared:

- `reproduce`: 6 of 6 steps reproduced.
- `fix`: 6 of 6 steps reproduced.

Voxels whose label the default changes from FreeSurfer's: ds000005-sub-01-classic-1thread 0, ds000228-sub-pixar008-classic-1thread 0, ds002422-sub-02-classic-1thread 0, ds004173-sub-603309-classic-1thread 0, ds005003-sub-RS001-classic-1thread 0, ds005454-sub-16-classic-1thread 0. (The default differs in the last bits of the logarithms; no label of these heads depends on them.)

## The whole program against the official one

`validation/probes/fs-calabel/program.py`: command lines on small synthetic atlases and images (up to 32^3; with and without neighbour statistics, with hypointensities, as a temporal lobe's, of two inputs, with gradient inputs), every option, its messages and failures; the official program at one thread through the oracle-output cache, the port at the thread count given; exit status, both streams (times, peak memory and the thread count masked) and every file written. Not compared: the extra volumes of `-debug`, ported from the source only (no official run sets a diagnostic flag):

- the port at 1 thread: 188 cases (the official program succeeds in 126, ends with an error in 34 and crashes in 28: there the files and messages before its end are compared); `reproduce` 188 identical, 0 different, 0 not ported; `fix` 124 identical, 64 different with a notice, 0 without one.
- the port at 4 threads: 188 cases (the official program succeeds in 126, ends with an error in 34 and crashes in 28: there the files and messages before its end are compared); `reproduce` 188 identical, 0 different, 0 not ported; `fix` 124 identical, 64 different with a notice, 0 without one.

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

- `recon-all-short` (reproduce): larmorx 1739.2 MiB, FreeSurfer 1756.1 MiB.
- `recon-all-short` (fix): larmorx 1745.0 MiB, FreeSurfer 1756.1 MiB.

## Speed

`validation/probes/fs-speed/time_ca_label.sh`: recon-all's whole call on ds000005, both programs one after the other in one memory box, the same thread count on both sides (FreeSurfer runs it on one thread whatever the count); first figures of build 4b6df8b7, one run each beside other agents' work (load 22 to 41 on 32 threads), to be taken again on a quiet machine:

- 1 thread (reproduce): FreeSurfer 1558.2 s, larmorx 104.8 s (1 run; peaks 2045.4 and 1738.1 MiB).
- 4 threads (reproduce): FreeSurfer 1757.8 s, larmorx 122.2 s (1 run; peaks 2078.2 and 1757.0 MiB).
- 8 threads (reproduce): FreeSurfer 1944.3 s, larmorx 112.7 s (1 run; peaks 2044.5 and 1757.0 MiB).

## Defects

FS-1424 to FS-1440 and FS-1800 to FS-1804 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-ca-label.md`), with FS-01, FS-271, FS-291, FS-1352, FS-1353 and FS-1378 from the library modules.
