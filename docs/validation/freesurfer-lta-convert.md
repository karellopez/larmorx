# Parity: FreeSurfer lta_convert: the clean room

**1 case(s) fail.** 31 cases on the `standard` tier: 30 pass, 0 rejected by both, 0 expected divergences, 1 failures.

- **Validated:** larmorx freesurfer lta_convert (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's lta_convert, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-lta-convert --tier standard`
- **Original programs:** 3993 runs: 0 from the oracle cache, 3993 run (3993 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 651 chosen lines (every option, format, message and failure), seeded lines, and recon-all's and fMRIPrep's own calls on the recorded heads: exit status, both streams and every file written.

**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and writing included (medians of 5 calls in turns; a first estimate: the machine's load was 72):

| Call | FreeSurfer, ms | larmorx, ms | processor's time |
|---|---|---|---|
| `--inlta identity.nofile --src rawavg.mgz --trg orig.mgz --outlta out.lta --subject bert` | 130 | 4 | 40.3 times less |
| `--src orig.mgz --trg orig.mgz --inxfm transforms/talairach.xfm --outlta out.lta --subject fsaverage --ltavox2vox` | 199 | 7 | 46.9 times less |

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 11 | 11 | 0 | 0 | 0 |
| random | 2 | 1 | 0 | 0 | 1 |
| recorded | 18 | 18 | 0 | 0 | 0 |

## Failures

### `random-standard`

3000 seeded lines

- **3000 lines** (count = 2, threshold 0): 'FSLOUTPUTTYPE=NIFTI_GZ --inmni plain.xfm --outreg o-reg.lta --trg ob.mgz --subject bert --src big.mgz': reproduce: file o-reg.lta at 69: b' UNKNOWN on Tue Dec 22 19:49:25 2026\n\ntype      = 14 # REGISTER_DAT\nnxforms   = 1\nmean    ' / b' UNKNOWN on Tue Dec 22 19:49:24 2026\n\ntype      = 14 # REGISTER_DAT\nnxforms   = 1\nmean    '; 'FSLOUTPUTTYPE=NIFTI_GZ --trgconform --inreg two.lta --outlta o-lta.xfm --trg cor.mgz': reproduce: out at 260: 'COR types with c_(r,a,s) = 0.\n' / 'COR types with c_(r,a,s) = 0.\nregio_read_register: loading lta\n'

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (6f514fda9ee5) |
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
| `random-standard` | fail | 1/2 | 3000 seeded lines |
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
