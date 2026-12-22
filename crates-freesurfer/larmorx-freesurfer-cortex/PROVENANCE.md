# Provenance: larmorx-freesurfer-cortex

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.5's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): placement, registration, parcellation and statistics (`mris_place_surface`, `mris_register`, `mris_ca_label`, `mris_anatomical_stats`, ...), fMRIPrep's surface programs and `bbregister` with `mri_segreg`. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

Each item adds its files and functions here (`docs/freesurfer/queue.md`), with the third-party code it found in
them (CLAUDE.md rule 3: each ported file is audited for third-party code first; none in the files below).

| Here | From (`tags/freesurfer-8.2.0/`) | What |
|---|---|---|
| `src/program.rs` | (no FreeSurfer code; `include/version.h`'s and `utils/diag.cpp`'s callers' order; relay 2 of track F) | what the programs share around their `main` |
| `src/stdout.rs` | (no FreeSurfer code) | the run's standard output with what had been flushed before a crash |
| `src/mris_ca_label/main.rs` | `mris_ca_label/mris_ca_label.cpp` 1-615 (`main`, `get_option`, `usage_exit`, `print_help`, `print_version`, `relabel_unknowns_with_cortex_label`) (queue item 3.5-17, relay 3 of track G) | the options, the run and the cortex label's correction, on fs.surf's `gcsa` |
| `src/mris_ca_label/mris_ca_label.help.xml` | `mris_ca_label/mris_ca_label.help.xml` | copied as it is (the help's text) |

## Changes from the originals

- `mris_ca_label`: FS-1681 to FS-1697 follow D13; `-A`, `-NORM` and `-SULC` are compiled out of FreeSurfer's program and
  unknown options here too.
