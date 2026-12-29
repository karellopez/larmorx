# Parity: FreeSurfer mris_place_surface: the clean room

**All cases agree.** 46 cases on the `standard` tier: 46 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_place_surface (the clean room, crates/larmorx-fs-surfaces)
- **Reference:** FreeSurfer 8.2.0's mris_place_surface, run beside larmorx in a folder made for the case; recon-all's own files and log
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-place --tier standard`
- **Original programs:** 971 runs: 0 from the oracle cache, 971 run (971 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 490 chosen lines on 25 made heads (voxels of 0.7 to 2 mm, oblique volumes, volumes of whole and of real numbers, surfaces that cross themselves), seeded heads with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical, or the spec's answer with the defect named |
| recon-all's calls | every coordinate, face and tag of the surfaces, every value of the maps and every line of the log |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 27 | 27 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (b14ccfe395eb) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md` and runs of FreeSurfer's program. Equality is the rule: one last digit of the input moves FreeSurfer's own pial surface by 0.14 mm on average, so nothing looser would show a wrong term.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options, missing values, the checks in their order |
| `first` | pass | 2/2 | the first placement on every kind of head |
| `second` | pass | 2/2 | the second placement, with labels, the basal ganglia and a surface to look from |
| `pial` | pass | 2/2 | the pial placement |
| `host` | pass | 2/2 | the computer's name as the variable HOST gives it, five letters of it |
| `weights` | pass | 2/2 | other weights, averages, distances and smoothing |
| `statistics` | pass | 2/2 | the intensities' statistics: files that are not whole, the limits given one by one |
| `volume` | pass | 2/2 | the volume made ready otherwise |
| `start` | pass | 2/2 | the surface to begin with |
| `times` | pass | 2/2 | more than one positioning a scale |
| `named` | pass | 2/2 | which vertices stay, by regions |
| `annotation` | pass | 2/2 | the regions in a volume or a GIFTI file, found by a short name, not there, of another surface, none at all |
| `still` | pass | 2/2 | which vertices stay |
| `outputs` | pass | 2/2 | the volume, the flags, the local maxima, the targets |
| `formats` | pass | 2/2 | volumes in other formats, read and written, and one that cannot be written |
| `folder` | pass | 2/2 | the subjects' folder, which some steps ask for |
| `targets` | pass | 2/2 | the targets looked for otherwise |
| `forces` | pass | 2/2 | springs of other kinds, and hinges between faces |
| `fit` | pass | 2/2 | a surface moved by its edges' forces alone |
| `contrast` | pass | 2/2 | the pial surface on a T2 or a FLAIR volume |
| `ends` | pass | 2/2 | the search on a second volume past the volumes' ends |
| `subject` | pass | 2/2 | a subject's files by their names (--s), and the statistics made from them |
| `points` | pass | 2/2 | points the surface shall pass through (--tps) |
| `refine` | pass | 2/2 | the pial surface on several volumes (--mm-refine), and a second volume's weights without one |
| `elsewhere` | pass | 2/2 | targets from elsewhere, large triangles, the longest way to a place |
| `maps` | pass | 2/2 | the curvature, areas and thickness of finished surfaces |
| `files` | pass | 2/2 | names, and what cannot be read or written |
| `random-smoke` | pass | 2/2 | 12 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 150 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 18/18 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 16/16 | recon-all's calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 16/16 | recon-all's calls on a recorded head |
