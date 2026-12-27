# Parity: FreeSurfer mris_convert: the clean room

**All cases agree.** 19 cases on the `standard` tier: 19 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_convert (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mris_convert, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-surface-convert --tier standard`
- **Original programs:** 1285 runs: 0 from the oracle cache, 1285 run (1285 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 704 chosen lines (every option, format and failure), surfaces drawn with calls for them, and 26 calls on each recorded head's own surfaces: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` (a GIFTI file's data unpacked; its user, date and the time in its command lines aside) |
| the default | identical but for FS-01's byte 0 and the last bits of correctly rounded angles (`--angle`), or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 11 | 11 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| whole | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3aff42bd6d65) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_convert.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, what does not go together |
| `surfaces` | pass | 2/2 | a surface in every format |
| `changes` | pass | 2/2 | a surface that is changed on its way |
| `normals` | pass | 2/2 | the normals after a move |
| `finer` | pass | 2/2 | a surface cut finer |
| `overlays` | pass | 2/2 | numbers of the vertices |
| `annotations` | pass | 2/2 | regions and labels |
| `texts` | pass | 2/2 | normals, neighbours, places, paint files, two surfaces as one |
| `measures` | pass | 2/2 | what ends the program at once |
| `patches` | pass | 2/2 | a part of a surface cut out |
| `split` | pass | 2/2 | the overlays of a GIFTI file, each in a file of its own |
| `random-smoke` | pass | 2/2 | 25 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 400 lines drawn with volumes made for them |
| `whole-ds000005-sub-01-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
| `whole-ds000228-sub-pixar008-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
| `whole-ds002422-sub-02-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
| `whole-ds004173-sub-603309-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
| `whole-ds005003-sub-RS001-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
| `whole-ds005454-sub-16-classic` | pass | 1/1 | sMRIPrep's and vertexvol's calls on a recorded head's surfaces |
