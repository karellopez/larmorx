# Validation: FreeSurfer's `mni152reg` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `76e3709a2ef5` with `validation/probes/fs-blackbox-golden/record.py` (queue item bbregister's `--feat` (mni152reg, the whole script)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mni152reg/`) on larmorx-freesurfer-volumes' `script`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mni152reg ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mni152reg).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-fslregister-probe/compare.py` (its README): every option on the made subject of `fslregister`'s probe, made volumes in the place of FSL's MNI152 brains; the exit status, both streams and every file: `reproduce` 23 the same, 0 different; `fix` 20 the same, 3 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mni152reg_golden.rs`: eleven calls: the command line and what must be there, on the inputs of `fslregister`'s golden cases, on every platform: `reproduce` `40abeef9093c3bc519ecc0126f08c4cb43cdfabf86e17e38bda83321960769e1` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `d45e6db105051f2701b5e20da9c5ee31ead85548d8d9d8b86d9713400324fe54`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB): `fslregister`'s, which it runs.


## Defects

Those of `fslregister`, which it runs, and those of all scripts (FS-1274, FS-1277, FS-1278) (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-bbregister.md`).
