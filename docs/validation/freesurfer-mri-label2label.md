# Validation: FreeSurfer's `mri_label2label` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `66b16db4a5dc` with `validation/probes/fs-label2label/record.py` (queue item 3.4-29; the whole program: every option, message and exit status); the binary measured was built from `b40459d6`.

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mri_label2label/) on larmorx-freesurfer-surf (cortexlabel.rs, labelmap.rs, the surface reader, hash tables and label functions), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_label2label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_label2label) and its recon-all runs' recorded mri_label2label steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's 74 calls per head (72 `fsaverage` labels mapped by the surface registration, two `--label-cortex`) replayed by the replay tool on each recorded run (the written labels compared), one thread:

- `reproduce`: 888 steps of 12 runs, **888 reproduced**, 0 not.
- `fix`: 888 steps of 12 runs, **888 reproduced**, 0 not.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_label2label_golden.rs`: 93 cases on two tessellated balls as subjects (`fs_label2label_golden`: labels with vertices, without, at the vertex count, far, in scanner RAS; transforms, a registration, an LTA, a segmentation with ventricle, putamen, thalamus and lesion; path files, masks of each kind, an annotation and its volume, an octahedron as the icosahedron of order 0), every option and the errors, on every platform: `reproduce` `40ec72533787d6db9583b29e584707c43dcdb66c6104b6d84d6be3ea6ba5e871`; the official program's value on the same inputs (`prog.py --golden`): `40ec72533787d6db9583b29e584707c43dcdb66c6104b6d84d6be3ea6ba5e871` (the same; case by case `--compare`: 0 differ); the default `bf59a697924c3c9623189e10ba758e0f719a0e78c519454cdf7494bd7c274535` (FS-1453, FS-1454, FS-1456, FS-1458, FS-1491, FS-1495 to FS-1502 corrected).

## Memory

`tests/parity/test_memory_peak.py::test_mri_label2label_replica_needs_no_more_memory_than_freesurfer` (recon-all's calls on the recorded heads' files, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_label2label map ds000005-sub-01-classic (reproduce): 462.2 MiB, FreeSurfer 514.2 MiB.
- mri_label2label map ds000005-sub-01-classic (fix): 462.3 MiB, FreeSurfer 514.2 MiB.
- mri_label2label cortex ds000005-sub-01-classic (reproduce): 295.9 MiB, FreeSurfer 296.9 MiB.
- mri_label2label cortex ds000005-sub-01-classic (fix): 295.6 MiB, FreeSurfer 296.9 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (reproduce): 312.4 MiB, FreeSurfer 314.0 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (fix): 312.1 MiB, FreeSurfer 314.0 MiB.
- mri_label2label mask ds000005-sub-01-classic (reproduce): 505.8 MiB, FreeSurfer 557.9 MiB.
- mri_label2label mask ds000005-sub-01-classic (fix): 505.5 MiB, FreeSurfer 557.9 MiB.
- mri_label2label bary ds000005-sub-01-classic (reproduce): 153.9 MiB, FreeSurfer 150.1 MiB.
- mri_label2label bary ds000005-sub-01-classic (fix): 154.1 MiB, FreeSurfer 150.1 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py` (FreeSurfer's program and the port alternating in each round, the same thread count on both sides, medians; seconds, FreeSurfer then the port; the binary built from `b40459d6`): track C's other runs none; beside: track D's relay 72 (mris_sphere builds and runs) and the spec writer's relay 37 (FreeSurfer's mri_ca_register runs); machine load 11 to 20; timings with build b72da8fd (the program's code unchanged in b40459d6), 11:57-12:02

- 1 thread(s), 4 steps, 3 rounds: FreeSurfer 24.2 s, port 9.15 s (per step 8.28 / 1.75, 3.66 / 2.51, 8.44 / 1.99, 3.82 / 2.9); faster in every step: True.
- 4 thread(s), 4 steps, 3 rounds: FreeSurfer 24.53 s, port 9.48 s (per step 8.68 / 1.67, 3.52 / 2.63, 8.85 / 2.27, 3.48 / 2.91); faster in every step: True.
- 8 thread(s), 4 steps, 3 rounds: FreeSurfer 23.35 s, port 8.49 s (per step 8.4 / 1.96, 3.21 / 2.41, 8.64 / 1.83, 3.09 / 2.29); faster in every step: True.

Findings: `docs/findings/freesurfer-mri-label2label.md`.
