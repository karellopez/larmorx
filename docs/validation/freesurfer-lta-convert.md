# Parity: FreeSurfer lta_convert: the clean room

**All cases agree.** 31 cases on the `standard` tier: 31 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer lta_convert (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's lta_convert, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-lta-convert --tier standard`
- **Original programs:** 4000 runs: 0 from the oracle cache, 4000 run (4000 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 658 chosen lines (every option, format, message and failure), seeded lines, and recon-all's and fMRIPrep's own calls on the recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 27):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `--inlta identity.nofile --src rawavg.mgz --trg orig.mgz --outlta out.lta --subject bert` | 111 | 3 | 40.9 times less |
| `--src orig.mgz --trg orig.mgz --inxfm transforms/talairach.xfm --outlta out.lta --subject fsaverage --ltavox2vox` | 121 | 3 | 43.0 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 11 | 11 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (00dfae12a4e2) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/lta_convert.md` and runs of FreeSurfer's program. Where FreeSurfer crashes, `reproduce` gives the crash's exit status and the default an error that names the defect.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: versions, help, unknown options, words |
| `values` | pass | 2/2 | every option that takes a value, given last |
| `lta` | pass | 2/2 | FreeSurfer's own transforms, of every type |
| `fsl` | pass | 2/2 | FSL's and tkregister's matrices |
| `minc` | pass | 2/2 | MINC's transforms |
| `niftyreg` | pass | 2/2 | NiftyReg's matrices |
| `itk` | pass | 2/2 | ITK's text |
| `voxels` | pass | 2/2 | a matrix between voxels |
| `volumes` | pass | 2/2 | the volumes' names and what is in them |
| `outputs` | pass | 2/2 | every output from three kinds of input, and those that cannot be written |
| `geometry` | pass | 2/2 | the volumes conformed and sampled anew |
| `random-smoke` | pass | 2/2 | 150 seeded lines |
| `random-standard` | pass | 2/2 | 3000 seeded lines |
| `calls-ds000005-sub-01-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 10/10 | recon-all's and fMRIPrep's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 12/12 | recon-all's and fMRIPrep's calls on a recorded head |
