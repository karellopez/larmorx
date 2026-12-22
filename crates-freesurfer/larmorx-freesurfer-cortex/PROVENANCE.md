# Provenance: larmorx-freesurfer-cortex

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.5's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): placement, registration, parcellation and statistics (`mris_place_surface`, `mris_register`, `mris_ca_label`, `mris_anatomical_stats`, ...), fMRIPrep's surface programs and `bbregister` with `mri_segreg`. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

| Here | From FreeSurfer 8.2.0 | Notes |
|---|---|---|
| `src/mris_register/main.rs` | `mris_register/mris_register.cpp` 1-1416 but `gcsaSSE` and `initParms` (queue items 3.5-13 and 3.5-14, relay 78 of track C) | the options, the reads, `-1`'s template, `-annot`, `-keep-label`, `-multi_scale`, the jacobian; the registration is fs.deform's `register`; FS-1581 to FS-1590 |
| `src/mris_register/mris_register.help.xml` | `mris_register/mris_register.help.xml` | copied as it is (the help's text) |
| `src/stdout.rs` | (no FreeSurfer code) | the run's standard output with what had been flushed before a crash |

## Changes from the originals

- `mris_register`: FS-1581, FS-1582, FS-1584, FS-1585 and FS-1589 follow D13; FS-1583, FS-1587, FS-1588 and FS-1590
  (searches and rounds without end, memory) are corrected or refused in both modes.
