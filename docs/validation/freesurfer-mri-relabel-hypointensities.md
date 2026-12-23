# Validation: FreeSurfer's `mri_relabel_hypointensities` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `416a3dba00b9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-01; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mri_relabel_hypointensities/: the program) on larmorx-freesurfer-surf (MRISread, the vertices' hash table) and larmorx-freesurfer-volume, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_relabel_hypointensities ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_relabel_hypointensities) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mri_relabel_hypointensities aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **18 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **13 reproduced**, 5 differing (skipped for disk space: 0).

The default makes hypointensities of cortex voxels deep inside the surface (FS-1647: 450 voxels of the output differ on ds005003 sub-RS001's classic runs, 225 on its v8 run, 5 on ds002422 sub-02's classic runs; the difference is that of the two labels, 3 and 77): the size below.

## Whether the correction is right

FreeSurfer leaves as cortex the voxels labelled cortex inside the white surface without a vertex within 8 mm, though its own comment takes them for hypointensities (FS-1647, corrected by rule A: the input makes sense and the result is wrong). Whether the corrected labels are the right ones, measured with `validation/probes/fs-cortex/deep_cortex.py` on every recorded run (the intensity in `norm.mgz`, white matter about 100):

- ds005003 sub-RS001 (a glioma), classic runs: 240 voxels are changed for this reason and 210 beside them stay hypointensities (FreeSurfer makes a hypointensity next to cortex cortex again), 450 in all, 6.1 to 10.6 mm from the closest vertex of the white surface. The ribbon says white matter for all 450, so none can be cortex. Their median intensity is 80 (quartiles 75 to 83): the head's white matter has 100 (93 to 104), its hypointensities 82 (75 to 86), its cortex 73.
- The same head's v8 run: 95 changed, 225 in all, median 82 (77 to 86); white matter 99 (94 to 104), hypointensities 76 (72 to 81).
- ds002422 sub-02, classic runs: 1 changed, 5 in all, median 67 (66 to 79); white matter 99, hypointensities 75.
- The other recorded runs: none.

So the corrected label, dark white matter, is the right one of the program's labels: the voxels are inside the white matter and three quarters of them are darker than three quarters of it. In FreeSurfer's final `aseg.mgz` the next step (`mri_surf2volseg` with the ribbon) has made all of these voxels plain white matter (2); it keeps a hypointensity the ribbon calls white matter, so with the correction they would stay hypointensities (77). After this step the glioma's classic run has 8,729 of them instead of 8,279, 5 % more.

## The recorded calls, official against the port

The recorded call on every recorded run (and the right hemisphere alone on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 24 calls on 18 runs (18 recorded, 6 right): **24 of 24 the same** in the official program and `reproduce`; the default the same in 19, its largest difference 74 (values up to 255; at most 0.29 of a file's largest; the recorded calls);
- the official files equal the run's own for **18 of 18** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_relabel_hypointensities_golden.rs`: 19 cases on a segmentation of 28 by 26 by 24 voxels of 2 mm and spheres of 5 to 25 mm made with exact arithmetic: the call, the hemispheres, the usage, the failures; on every platform: `reproduce` `3f45fdb0c9254f582e36ff2b1c408e9f4cf92af326fffa2257da9e3b87eb4639`; the official program's value on the same inputs (one thread): `3f45fdb0c9254f582e36ff2b1c408e9f4cf92af326fffa2257da9e3b87eb4639` (the same); case by case: 19 of 19 the same. The default (with the cases FreeSurfer cannot be compared on) `fbd8d98ac642f2af179bd0a2fb998e67ca3fa995ce411816ff5283c32fc18f44`.

## Linux-only cases

The official program against the port in both modes:

- missing-segmentation: `reproduce` the same; the default differs.
- no-output: `reproduce` the same; the default differs.
- output-in-missing-folder: `reproduce` the same; the default differs.
- long-folder: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_relabel_hypointensities ds000005 (reproduce): 226.5 MiB, FreeSurfer 447.7 MiB.
- mri_relabel_hypointensities ds000005 (fix): 368.4 MiB, FreeSurfer 447.7 MiB.
- mri_relabel_hypointensities ds004173 (reproduce): 222.5 MiB, FreeSurfer 447.1 MiB.
- mri_relabel_hypointensities ds004173 (fix): 373.5 MiB, FreeSurfer 447.1 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops (the relabelling none); `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and that relay's own probes and builds (relay 2 of track F, the same program); machine load 45.49 to 39.01 (3 rounds).

- 1 thread: 3 calls, 3 rounds; FreeSurfer 45.09 s, port **32.76 s** (each call 9.415 to 12.144 s against 14.173 to 15.903 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 3 calls, 3 rounds; FreeSurfer 43.74 s, port **22.65 s** (each call 6.397 to 8.278 s against 14.389 to 14.900 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 3 calls, 3 rounds; FreeSurfer 42.74 s, port **18.36 s** (each call 4.840 to 7.168 s against 13.182 to 15.223 s; the port faster in every call: yes; exit statuses 0: yes).
