# Parity: FreeSurfer's small programs around the cortex's first surface: the clean rooms

**All cases agree.** 35 cases on the `standard` tier: 35 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_tessellate, mris_extract_main_component, mris_euler_number and mris_defects_pointset (the clean rooms, crates/larmorx-fs-topology)
- **Reference:** FreeSurfer 8.2.0's programs of these names, run beside larmorx in a folder made for the case; recon-all's own files and log
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-27 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-first-surface --tier standard`
- **Original programs:** 842 runs: 0 from the oracle cache, 842 run (842 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 194 chosen lines and seeded ones of the four programs on small made volumes and surfaces, and recon-all's calls on the recorded heads.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, every file | identical with `reproduce` |
| the default | identical, or the specification's answer with the defect named |
| recon-all's calls | every byte of the files but their dates and users, every line of the counts |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 8 | 8 | 0 | 0 | 0 |
| recorded | 22 | 22 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3413596a13b6) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean rooms were written from `specs/mri_tessellate.md`, `specs/mris_extract_main_component.md`, `specs/mris_euler_number.md` and `specs/mris_defects_pointset.md`, the library's texts and runs of FreeSurfer's programs. A surface without a face, or one whose text file says that vertices are taken out, ends FreeSurfer's programs with a failed assertion while they read it: larmorx says so and ends with status 1 (FS-03). More than 32,767 pieces of a surface (FS-1397) were compared once by hand, on three surfaces of up to 65,919 pieces (`validation/investigations/freesurfer-cleanroom-topology/many_pieces.py`): FreeSurfer needs a minute for one.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `mri_tessellate-usage` | pass | 2/2 | mri_tessellate: the help, versions, options that lack a value or are unknown, labels and names |
| `mri_tessellate-surfaces` | pass | 2/2 | mri_tessellate: labels, every option, every kind of volume, the limits, the library's surface and its formats |
| `mri_tessellate-random-smoke` | pass | 2/2 | mri_tessellate: 12 lines drawn with volumes made for them |
| `mri_tessellate-random-standard` | pass | 2/2 | mri_tessellate: 150 lines drawn with volumes made for them |
| `mris_extract_main_component-surfaces` | pass | 2/2 | mris_extract_main_component: one piece, several, a tie, every kind of file, outputs that cannot be written, what is mis… |
| `mris_extract_main_component-random-smoke` | pass | 2/2 | mris_extract_main_component: 12 lines drawn with volumes made for them |
| `mris_extract_main_component-random-standard` | pass | 2/2 | mris_extract_main_component: 150 lines drawn with volumes made for them |
| `mris_euler_number-surfaces` | pass | 2/2 | mris_euler_number: the counts, the holes' file, the steep edges taken out, options without a value, what is missing |
| `mris_euler_number-random-smoke` | pass | 2/2 | mris_euler_number: 12 lines drawn with volumes made for them |
| `mris_euler_number-random-standard` | pass | 2/2 | mris_euler_number: 150 lines drawn with volumes made for them |
| `mris_defects_pointset-surfaces` | pass | 2/2 | mris_defects_pointset: numbers of every kind, labels, both formats, what is missing or does not fit |
| `mris_defects_pointset-random-smoke` | pass | 2/2 | mris_defects_pointset: 12 lines drawn with volumes made for them |
| `mris_defects_pointset-random-standard` | pass | 2/2 | mris_defects_pointset: 150 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000005-sub-01-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000228-sub-pixar008-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds002422-sub-02-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds004173-sub-603309-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005003-sub-RS001-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005454-sub-16-classic-1thread` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 14/14 | recon-all's calls of the four programs on a recorded head |
