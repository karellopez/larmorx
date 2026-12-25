# Validation: FreeSurfer's `mri_label2label` (replica)

Status `experimental`. Generated 2026-12-25 on Linux x86_64 from commit `3d2d3ec9dafd` with `validation/probes/fs-label2label/record.py` (queue item 3.4-29; the whole program: every option, message and exit status); the binary measured was built from `547ea127f`.

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mri_label2label/) on larmorx-freesurfer-surf (cortexlabel.rs, labelmap.rs, the surface reader, hash tables and label functions), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_label2label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_label2label) and its recon-all runs' recorded mri_label2label steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's 74 calls per head (72 `fsaverage` labels mapped by the surface registration, two `--label-cortex`) replayed by the replay tool on each recorded run (the written labels compared), one thread:

- `reproduce`: 962 steps of 13 runs, **962 reproduced**, 0 not.
- `fix`: 962 steps of 13 runs, **962 reproduced**, 0 not.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_label2label_golden.rs`: 93 cases on two tessellated balls as subjects (`fs_label2label_golden`: labels with vertices, without, at the vertex count, far, in scanner RAS; transforms, a registration, an LTA, a segmentation with ventricle, putamen, thalamus and lesion; path files, masks of each kind, an annotation and its volume, an octahedron as the icosahedron of order 0), every option and the errors, on every platform: `reproduce` `40ec72533787d6db9583b29e584707c43dcdb66c6104b6d84d6be3ea6ba5e871`; the official program's value on the same inputs (`prog.py --golden`): `40ec72533787d6db9583b29e584707c43dcdb66c6104b6d84d6be3ea6ba5e871` (the same; case by case `--compare`: 0 differ); the default `bf59a697924c3c9623189e10ba758e0f719a0e78c519454cdf7494bd7c274535` (FS-1453, FS-1454, FS-1456, FS-1458, FS-1491, FS-1495 to FS-1502 corrected).

## Real-head cases

`prog.py --extra` on `ds000005-sub-01-classic` (its subjects folder read in place, FreeSurfer's own home; the official program against the port's `reproduce`, the default beside): x1 a mask of `lh.w-g.pct.mgh`, x2 `lh.thickness` as a paint mask with `pos`, x3 the icosahedron of order 7, x4 `--direct` of `lh.aparc.annot` onto `fsaverage`, x5 `--baryfill` of `lh.BA1_exvivo.label`, x6 `--baryfill` of a label with a point at vertex -1 (FS-1502), x7 a path file of that label:

- x1: official exit 0, **SAME**; the default differs (exit 0).
- x2: official exit 0, **SAME**; the default differs (exit 0).
- x3: official exit 0, **SAME**; the default same.
- x4: official exit 0, **SAME**; the default same.
- x5: official exit 0, **SAME**; the default same.
- x6: official exit 134, **SAME**; the default differs (exit 0).
- x7: official exit 0, **SAME**; the default differs (exit 0).

## Memory

`tests/parity/test_memory_peak.py::test_mri_label2label_replica_needs_no_more_memory_than_freesurfer` (recon-all's calls on the recorded heads' files, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_label2label map ds000005-sub-01-classic (reproduce): 386.5 MiB, FreeSurfer 514.8 MiB.
- mri_label2label map ds000005-sub-01-classic (fix): 386.8 MiB, FreeSurfer 514.8 MiB.
- mri_label2label cortex ds000005-sub-01-classic (reproduce): 298.8 MiB, FreeSurfer 297.8 MiB.
- mri_label2label cortex ds000005-sub-01-classic (fix): 299.3 MiB, FreeSurfer 297.8 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (reproduce): 315.0 MiB, FreeSurfer 314.6 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (fix): 314.9 MiB, FreeSurfer 314.6 MiB.
- mri_label2label mask ds000005-sub-01-classic (reproduce): 417.6 MiB, FreeSurfer 557.4 MiB.
- mri_label2label mask ds000005-sub-01-classic (fix): 416.5 MiB, FreeSurfer 557.4 MiB.
- mri_label2label bary ds000005-sub-01-classic (reproduce): 160.6 MiB, FreeSurfer 149.9 MiB.
- mri_label2label bary ds000005-sub-01-classic (fix): 161.7 MiB, FreeSurfer 149.9 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py` (FreeSurfer's program and the port alternating in each round, the same thread count on both sides, medians; seconds, FreeSurfer then the port; the binary built from `547ea127f`): other work (load 40 to 80)

- 1 thread(s), 4 steps, 2 rounds: FreeSurfer 26.48 s, port 9.78 s (per step 7.24 / 2.23, 6.53 / 3.61, 7.28 / 2.08, 5.43 / 1.87); faster in every step: True.
- 4 thread(s), 4 steps, 2 rounds: FreeSurfer 23.94 s, port 7.29 s (per step 7.56 / 1.73, 5.88 / 1.52, 4.93 / 2.31, 5.57 / 1.73); faster in every step: True.

Findings: `docs/findings/freesurfer-mri-label2label.md`.
