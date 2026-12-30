# Parity: FreeSurfer rca-surfreg: the clean room

**All cases agree.** 29 cases on the `standard` tier: 29 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer rca-surfreg (the clean room, crates/larmorx-fs-scripts)
- **Reference:** FreeSurfer 8.2.0's rca-surfreg, run beside larmorx in a folder made for the case; recon-all's own files
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-rca-surfreg-clean-room --tier standard`
- **Original programs:** 276 runs: 0 from the oracle cache, 276 run (276 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 146 chosen lines (every option, message and failure of the specification; the registration by a neural network, `--josa`, up to its command) and drawn ones on small made subjects, and recon-all's step on the recorded heads.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files and links, the log | identical with `reproduce`; where `mris_register`'s two streams meet in one pipe, its lines as a set |
| the default | identical but for FS-01's byte 0, or the defect named |
| recon-all's step with `reproduce` | every coordinate and face of the spheres it kept, every line of the script's log |
| recon-all's step by default | the same lines of the log; spheres as near to FreeSurfer's as the record of `mris_register` asks (2.89 mm on average; 5 mm on the one hemisphere where FreeSurfer's own runs end in two places) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 19 | 19 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (67764474e085) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/rca-surfreg.md` and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the usage, the version, unknown options, missing values, the checks and their order |
| `dry` | pass | 2/2 | every option without the registration |
| `ages` | pass | 2/2 | what is made already |
| `experts` | pass | 2/2 | files of options |
| `log` | pass | 2/2 | where the log goes and what it holds |
| `runs` | pass | 2/2 | small registrations worked out as FreeSurfer does, and their links |
| `random-smoke` | pass | 2/2 | 10 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `without-freesurfer` | pass | 6/6 | the atlases from larmorx's data cache |
| `calls` | pass | 1/1 | recon-all's own call on small spheres, and ends inside the program |
| `head-ds005454-sub-16-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `exact-ds005454-sub-16-classic` | pass | 6/6 | recon-all's step on a recorded head, with reproduce |
| `head-ds000114-sub-01-classic-tp1` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000256-sub-CTS203-classic-t2pial` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-base` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-long` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000114-sub-01-classic-tp2` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds005454-sub-16-v8` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000228-sub-pixar008-v8` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `exact-ds004173-sub-603309-classic` | pass | 6/6 | recon-all's step on a recorded head, with reproduce |
| `head-ds000228-sub-pixar008-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds000005-sub-01-v8` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds004173-sub-603309-v8` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-v8` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds002422-sub-02-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-classic` | pass | 8/8 | recon-all's step on a recorded head |
| `head-ds005003-sub-RS001-v8` | pass | 8/8 | recon-all's step on a recorded head |
