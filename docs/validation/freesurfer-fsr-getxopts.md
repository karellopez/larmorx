# Validation: FreeSurfer's `fsr-getxopts` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-35; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/fsr_getxopts.rs: the script) on the shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer fsr-getxopts ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/fsr-getxopts) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/scripts_golden.rs`: 21 cases on three expert-options files (comments, a line that starts with blanks, a key twice, words the shell reads again, a last line without a new line); on every platform: `reproduce` `dca5b5cddb2daa5f9abe87688e9ed6262466c87fecd2bc717cf47ed90d6edf37`; the official program's value on the same inputs (one thread): `dca5b5cddb2daa5f9abe87688e9ed6262466c87fecd2bc717cf47ed90d6edf37` (the same); case by case: 21 of 21 the same. The default (with the cases FreeSurfer cannot be compared on) `e395b9b559c0ac2d4a35b15a006d885b68f202a25b397fab25e60302bd67accd`.

## Linux-only cases

The official program against the port in both modes:

- folder-stack: `reproduce` the same; the default differs.
- backslashes: `reproduce` the same; the default differs.
- no-new-line: `reproduce` the same; the default differs.
