# Validation: FreeSurfer's `mri_label2label` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `0dd4cc856f5f` with `validation/probes/fs-label2label/record.py` (queue item 3.4-29; the whole program but `--usepathfiles`, `--srcmask` and `--baryfill`); the binary measured was built from `e53cfa10`.

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mri_label2label/) on larmorx-freesurfer-surf (cortexlabel.rs, labelmap.rs, the surface reader, hash tables and label functions), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_label2label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_label2label) and its recon-all runs' recorded mri_label2label steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's 74 calls per head (72 `fsaverage` labels mapped by the surface registration, two `--label-cortex`) replayed by the replay tool on each recorded run (the written labels compared), one thread:

- `reproduce`: 888 steps of 12 runs, **888 reproduced**, 0 not.
- `fix`: 888 steps of 12 runs, **888 reproduced**, 0 not.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_label2label_golden.rs`: 48 cases on two tessellated balls as subjects (`fs_label2label_golden`: labels with vertices, without, at the vertex count, far, in scanner RAS; transforms, a registration, an LTA, a segmentation with ventricle, putamen, thalamus and lesion), every option the port runs and the errors, on every platform: `reproduce` `ce74b4cc21c515c2153e71356e0ce0498e9d9a915cd86d0af50cb88b5107742b`; the official program's value on the same inputs (`prog.py --golden`): `ce74b4cc21c515c2153e71356e0ce0498e9d9a915cd86d0af50cb88b5107742b` (the same; case by case `--compare`: 0 differ); the default `10caaed9266e60afaf13aea6fcddeda4a952777fb7d16818fc3adb93a84650db` (FS-1453, FS-1454, FS-1456, FS-1458 corrected).

## Memory

`tests/parity/test_memory_peak.py::test_mri_label2label_replica_needs_no_more_memory_than_freesurfer` (recon-all's calls on the recorded heads' files, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_label2label map ds000005-sub-01-classic (reproduce): 461.5 MiB, FreeSurfer 514.0 MiB.
- mri_label2label map ds000005-sub-01-classic (fix): 462.2 MiB, FreeSurfer 514.0 MiB.
- mri_label2label cortex ds000005-sub-01-classic (reproduce): 295.6 MiB, FreeSurfer 297.8 MiB.
- mri_label2label cortex ds000005-sub-01-classic (fix): 293.8 MiB, FreeSurfer 297.8 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (reproduce): 311.0 MiB, FreeSurfer 314.3 MiB.
- mri_label2label cortex ds005454-sub-16-v8 (fix): 311.3 MiB, FreeSurfer 314.3 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py` (FreeSurfer's program and the port alternating in each round, the same thread count on both sides, medians; seconds, FreeSurfer then the port): 2026-12-20 01:56-02:04, beside the clean room's relay 34 and track A's relay 73 (load 18 to 23 on 32 threads)

- 1 thread(s), 4 steps, 3 rounds: FreeSurfer 31.65 s, port 12.62 s (per step 12.03 / 2.7, 5.27 / 4.06, 9.81 / 2.33, 4.54 / 3.52); faster in every step: True.
- 4 thread(s), 4 steps, 3 rounds: FreeSurfer 25.87 s, port 9.91 s (per step 9.35 / 1.82, 4.0 / 3.16, 9.03 / 2.1, 3.49 / 2.83); faster in every step: True.
- 8 thread(s), 4 steps, 3 rounds: FreeSurfer 25.93 s, port 10.29 s (per step 9.08 / 2.03, 3.77 / 3.12, 9.59 / 2.17, 3.49 / 2.98); faster in every step: True.

Not ported yet: `--usepathfiles`, `--srcmask`, `--baryfill` (each ends with `is not ported yet`, status 1). Findings: `docs/findings/freesurfer-mri-label2label.md`.
