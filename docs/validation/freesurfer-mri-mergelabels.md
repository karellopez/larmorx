# Validation: FreeSurfer's `mri_mergelabels` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-30; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/mri_mergelabels.rs: the script) on the shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_mergelabels ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_mergelabels) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/scripts_golden.rs`: 38 cases on label files with and without a last new line, a count with blanks, files that are no labels, folders, an output among the inputs: every option, the failures; on every platform: `reproduce` `526676c7dca982764307eb83b122df6cc02084204e04ae8f9de3f76c98860ff6`; the official program's value on the same inputs (one thread): `526676c7dca982764307eb83b122df6cc02084204e04ae8f9de3f76c98860ff6` (the same); case by case: 38 of 38 the same. The default (with the cases FreeSurfer cannot be compared on) `ab0c5514785815412f544ab983571540a161add3f9f6af7449eb4cf4ba37387a`.

## Linux-only cases

The official program against the port in both modes:

- folder-stack: `reproduce` the same; the default differs.
- backslashes: `reproduce` the same; the default differs.
- missing-folder: `reproduce` the same; the default differs.
