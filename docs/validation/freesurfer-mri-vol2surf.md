# Validation: FreeSurfer's `mri_vol2surf` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-04; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mri_vol2surf/: the program) on larmorx-freesurfer-surf (vol2surf: the sampling; look: the surface read; resample and surfsmooth: another subject's vertices, the smoothing) and larmorx-freesurfer-volume, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_vol2surf ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_vol2surf) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded calls, official against the port

The recorded call on every recorded run (and `pctsurfcon`'s two calls and `label-cortex`'s, both hemispheres, on every run; on the heads fMRIPrep ran too, its reference volume through a transform, six points across the cortex averaged, on the subject's own vertices and fsaverage5's, and a whole series on one run) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 169 calls on 18 runs (30 fmriprep average, 30 fmriprep own, 36 grey, 36 inwards, 1 series, 36 white): **169 of 169 the same** in the official program and `reproduce`; the default the same in 169;
- no recorded step runs it alone: there is no file of the runs to compare with.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_vol2surf_golden.rs`: 213 cases on a surface of 482 vertices partly outside a volume of 8 by 7 by 5 voxels and three frames (one voxel not a number, one infinite), a volume of labels, registrations of every kind, a voxel-shift map, volume fractions, a second subject: every option, the failures; on every platform: `reproduce` `f5c207ad79214994398538f6c6dbc109547d09aade626cb606decfe9e7bcdfe1`; the official program's value on the same inputs (one thread): `f5c207ad79214994398538f6c6dbc109547d09aade626cb606decfe9e7bcdfe1` (the same); case by case: 213 of 213 the same. The default (with the cases FreeSurfer cannot be compared on) `c973d5563224387adfbec356b34edd749e16e28ffe38385cba619e561f42f254`.

## Linux-only cases

The official program against the port in both modes:

- missing-volume: `reproduce` the same; the default differs.
- missing-registration: `reproduce` the same; the default differs.
- missing-reference: `reproduce` the same; the default differs.
- missing-thickness: `reproduce` the same; the default is the same.
- missing-shift: `reproduce` the same; the default differs.
- mni-registration: `reproduce` the same; the default differs.
- icosahedron: `reproduce` the same; the default is the same.
- icosahedron-reshaped: `reproduce` the same; the default is the same.
- icosahedron-unknown: `reproduce` the same; the default differs.
- icosahedron-smoothed: `reproduce` the same; the default is the same.
- subjects-folder: `reproduce` the same; the default differs.
- long-reference: `reproduce` the same; the default differs.
- long-surface: `reproduce` the same; the default differs.
- profile-missing: `reproduce` the same; the default is the same.
- label-missing: `reproduce` the same; the default differs.
- shift-missing: `reproduce` the same; the default differs.
- closest-missing: `reproduce` the same; the default differs.
- fractions-missing: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (the volume 1 mm inside the white surface on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_vol2surf ds000005 (reproduce): 139.3 MiB, FreeSurfer 200.7 MiB.
- mri_vol2surf ds000005 (fix): 139.4 MiB, FreeSurfer 200.7 MiB.
- mri_vol2surf ds004173 (reproduce): 159.7 MiB, FreeSurfer 235.1 MiB.
- mri_vol2surf ds004173 (fix): 159.7 MiB, FreeSurfer 235.1 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: a first estimate: other agents' builds and tests and this track's own gates (load 25 to 65, 2026-12-23 03:01 to 03:37).

- 1 thread: 22 calls, 3 rounds; FreeSurfer 79.87 s, port **35.50 s** (each call 0.635 to 7.496 s against 1.690 to 16.888 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 22 calls, 3 rounds; FreeSurfer 76.56 s, port **34.47 s** (each call 0.582 to 5.526 s against 1.650 to 11.673 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 22 calls, 3 rounds; FreeSurfer 47.62 s, port **18.59 s** (each call 0.465 to 3.098 s against 0.826 to 10.776 s; the port faster in every call: yes; exit statuses 0: yes).
