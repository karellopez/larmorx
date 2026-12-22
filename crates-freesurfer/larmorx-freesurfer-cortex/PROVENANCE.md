# Provenance: larmorx-freesurfer-cortex

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.5's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): placement, registration, parcellation and statistics (`mris_place_surface`, `mris_register`, `mris_ca_label`, `mris_anatomical_stats`, ...), fMRIPrep's surface programs and `bbregister` with `mri_segreg`. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

The crate was created empty by queue item 3.1-01 (`docs/freesurfer/queue.md`); each item that brings code adds its
files and functions here, with the third-party code it found in them (CLAUDE.md rule 3: each ported file is audited
for third-party code first; none found so far: the files below are MGH's own).

| larmorx | FreeSurfer 8.2.0 | Notes |
|---|---|---|
| `src/autodet.rs` | `utils/mrisurf_mri.cpp` 6703-6861 (`MRIScomputeClassModes`), 7833-7969 (`AutoDetGWStats::AutoDetectStats()`), 7999-8054 (`AutoDetGWStats::Print`, `Write`); `include/mrisurf.h` 2554-2612 (`class AutoDetGWStats`: its members and their initial values) (queue item 3.5-06, relay 1 of track F) | the class's arithmetic in C's types (`float` limits, `double` placement values; `docs/findings/freesurfer-mris-autodet-gwstats.md` §1); `MRIclipBrightWM` (fs.volume), `MRIbinarize`, `MRIvalRange` (fs.volume), `MRIcomputeClassStatistics` (fs.filter), the saved vertex sets, the metric properties and the cached conversion to voxels (fs.surf), `MRIsampleVolume` (fs.volume), the histograms (fs.core); the CSF branch of the class modes translated too (reachable from `mris_make_surfaces` only); FS-1600 (a sample outside the histograms left out), FS-22 (no peak: 0). Not translated yet: `AutoDetectStats(subject, hemi)`, `Read`, `ReadStream` (`mris_place_surface`'s, with its item) |
| `src/mris_autodet_gwstats/main.rs` | `mris_make_surfaces/mris_autodet_gwstats.cpp` 1-361 (`main`, `parse_commandline`, `check_options`, `print_usage`, `print_help`, `usage_exit`, `print_version`; `dump_options` is never called) (queue item 3.5-06, relay 1 of track F) | the options (six without case, the rest exactly), the checks, the header, the reads, the statistics (`src/autodet.rs`), the output; standard output kept until the end and lost on an abort as FreeSurfer's buffer would be (after its `fflush`); FS-1601 to FS-1603 |

## Changes from the originals

- The class modes' outside samples are left out (FS-1600, both modes); the working folder's line, `--s`'s paths and
  an output that cannot be opened follow D13 (FS-1601 to FS-1603).
- The volumes and surfaces are released by the process's end, as FreeSurfer's `exit(0)` leaves them.
