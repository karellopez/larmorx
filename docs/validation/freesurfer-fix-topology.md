# Parity: FreeSurfer mris_fix_topology: the clean room

**All cases agree.** 22 cases on the `standard` tier: 22 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_fix_topology (the clean room, crates/larmorx-fs-topology)
- **Reference:** FreeSurfer 8.2.0's mris_fix_topology, run beside larmorx in a folder made for the case; recon-all's own files and log
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-fix-topology --tier standard`
- **Original programs:** 260 runs: 0 from the oracle cache, 260 run (260 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 132 chosen lines on 10 made subjects, seeded subjects with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named |
| recon-all's calls | every vertex and face of the corrected surface, every byte of the defects' files, every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 8 | 8 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 12 | 12 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (264e91dd255e) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_fix_topology.md`, `specs/freesurfer-mris-fix-topology.md` and runs of FreeSurfer's program. Not compared: `-diag`, `-diagonly` and `-v`, with which FreeSurfer's licence check may print the licence file, and `-mappings`, which always ends FreeSurfer's program with a crash. Not there: the counters of FreeSurfer's own data structure (`FREESURFER_intersectDefectEdges_stats`). **Open:** one patch in about a thousand has another fitness than FreeSurfer's, in its last digits or by up to a few tenths (5 of 6,012 first patches of three large defects): FreeSurfer turns the corners of one thin triangle of it round, by a rule not found yet; no patch that is kept on the recorded hemispheres is touched, one line of the search's report is on three of them, and the seeded lines have at most 8 generations for it. With `-sphere_smooth 0` such triangles are common on the made balls, and patches differ: not compared. A surface with triangles of no area (the greedy search on a surface of whole half millimetres) may have other counts in the lines about crossing faces (644 for 681 at the first step on one recorded hemisphere): the corrected surface is FreeSurfer's.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing values and files, names |
| `recon-all` | pass | 2/2 | recon-all's call on every subject |
| `genetic` | pass | 2/2 | the genetic search's options |
| `smoothing` | pass | 2/2 | the kinds of smoothing, with and without the matching |
| `searches` | pass | 2/2 | the greedy and the random search, long edges divided, the soap bubble |
| `crossings` | pass | 2/2 | the table of crossing edges, and patches that use some of the vertices |
| `saved` | pass | 2/2 | the files of a search |
| `environment` | pass | 2/2 | the environment's switches |
| `random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `call-ds000005-sub-01-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds000005-sub-01-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds000228-sub-pixar008-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds000228-sub-pixar008-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds002422-sub-02-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds002422-sub-02-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds004173-sub-603309-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds004173-sub-603309-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds005003-sub-RS001-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds005003-sub-RS001-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds005454-sub-16-classic-lh` | pass | 11/11 | recon-all's call on a recorded head |
| `call-ds005454-sub-16-classic-rh` | pass | 11/11 | recon-all's call on a recorded head |
