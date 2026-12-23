# Validation: FreeSurfer's `bbregister` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `2c893cc612e9` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-34 (bbregister, the whole script)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/bbregister/`) on larmorx-freesurfer-volumes' `script`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer bbregister ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/bbregister).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-bbregister-probe/compare.py` (its README): every option on the made subject of `mri_segreg`'s probe with an anatomical volume, FSL's and SPM's first registrations and `--init-best` among them, and fMRIPrep's two calls (from an LTA, from the scanner's coordinates) on a recorded head with its BOLD reference; `tkregister2_cmdl`, a program of another licence, is FreeSurfer's own on both sides (with larmorx-nc's replica of it instead, fMRIPrep's calls on both subjects and nine other cases are the same too, without any program of FreeSurfer's); the exit status, both streams and every file: `reproduce` 131 the same, 0 different; `fix` 122 the same, 9 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/bbregister_golden.rs`: fourteen calls that need no `tkregister2_cmdl`, on the inputs of `mri_segreg`'s golden cases, on every platform: `reproduce` `1b390f70e70fccdcd577b1fc71fbb910b62d93dc0f2f9310b2a01229d26a8781` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `41984102bb097691852152e93412985ce946ed245338d36ee7f813bf6cae4503`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `bbregister` (reproduce): larmorx 144.0 MiB, FreeSurfer 618.0 MiB.
- `bbregister` (fix): larmorx 143.4 MiB, FreeSurfer 618.0 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); a first estimate (the program as of 2b79174b, the evaluation unchanged since), two rounds beside other jobs (load 33 to 75 on 32 threads; the quiet machine's figures come later). FreeSurfer's script runs its programs on `FS_OMP_NUM_THREADS` threads, of which only `mri_coreg` has any use; larmorx's `mri_segreg` runs on them too.

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| fMRIPrep's call | 35.26 / 10.76 | 27.05 / 5.06 | 24.91 / 3.66 |
| sMRIPrep's kind (mri_coreg first) | 67.11 / 52.06 | 46.9 / 24.87 | 48.91 / 25.69 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.61; 4 threads 0.40; 8 threads 0.40.

## Defects

FS-2054 to FS-2056, FS-1926 and FS-1931 through `mri_segreg`, and those of all scripts (FS-1274, FS-1277, FS-1278) (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-bbregister.md`).
