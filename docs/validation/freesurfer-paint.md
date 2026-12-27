# Parity: FreeSurfer mrisp_paint: the clean room

**All cases agree.** 16 cases on the `standard` tier: 16 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mrisp_paint (the clean room, crates/larmorx-fs-measures)
- **Reference:** FreeSurfer 8.2.0's mrisp_paint, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-paint --tier standard`
- **Original programs:** 473 runs: 0 from the oracle cache, 473 run (473 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 253 chosen lines (every option, format and failure) and seeded maps with seeded calls: exit status, both streams and the file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the file written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0 and the last bits that correctly rounded angles give, or the spec's answer with the defect named |
| recon-all's calls | every file it left with `reproduce`, by default no value farther than 0.00001; every line it said |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (ad6623af3de7) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mrisp_paint.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, what is lacking |
| `maps` | pass | 2/2 | the map: its frame, its format, the sphere it is seen from |
| `images` | pass | 2/2 | maps in files that hold no floats, or are no TIFF files |
| `pictures` | pass | 2/2 | maps in MATLAB's, JPEG's and SGI's files, and in TIFF files of bits and colours |
| `frames` | pass | 2/2 | a frame that the map does not have |
| `options` | pass | 2/2 | averages, normalization, square roots |
| `coords` | pass | 2/2 | the map as positions |
| `variance` | pass | 2/2 | the map beside a subject's own field |
| `random-smoke` | pass | 2/2 | 20 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 200 lines drawn with volumes made for them |
| `recorded-ds000005-sub-01-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 5/5 | recon-all's calls on a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 5/5 | recon-all's calls on a recorded head |
