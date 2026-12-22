# Provenance: larmorx-freesurfer-classic

**Replica: translated from FreeSurfer's source.** This crate holds wave 3.6's programs of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the classic stream's own programs (`mri_watershed`, `talairach_afd`, `mri_matrix_multiply`, `fs_temp_dir`, the scripts of the Talairach chain; Washington University's 4dfp tools have a clean room only, in the main package). It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

Each item that brings code adds its files and functions here, with the third-party code it found
in them (CLAUDE.md rule 3: each ported file is audited for third-party code first:
`mri_watershed/mri_watershed.cpp` holds none; `include/affine.hpp` is FreeSurfer's own, Richard
Edgar's, under FreeSurfer's notice).

| FreeSurfer 8.2.0 file and lines (queue item, relay) | What | Where |
|---|---|---|
| `mri_watershed/mri_watershed.cpp` 90-126, 572-997, 998-1400 (queue items 3.6-02, track G relay 1) | `main` (the copy, `-sa-xmask`, `-keep`, `-mask`, `-xthresh`, `-xmask` paths, the atlas's defaults; FS-1655), `get_option` (FS-1654), `usageHelp`, `Error`, `ApplyXMasks`; the program `mri_watershed` of `larmorx-freesurfer` | `src/mri_watershed/main.rs` |
| `mri_watershed/mri_watershed.cpp` 129-405, 1407-1551 (3.6-02, relay 1) | `STRIP_PARMS`, `MRI_variables`, `Cell`, `BasinCell`, `CreateBasinCell`, `init_parms`, `init_variables` (the basin table as one vector of cells with tagged links) | `src/mri_watershed/types.rs` |
| `mri_watershed/mri_watershed.cpp` 1218-1250, 1553-1666, 3105-3355; `include/affine.hpp` (3.6-02, 3.6-03, relay 1) | the atlas's three prior maps (`main`), `MRI_weight_atlas`, `DistanceToSeeds`, `AnalyzeCerebellum`, `FindSeedPrior`; `Freesurfer::AffineMatrix<float>` and `AffineVector<float>` (the SSE products, the official build's `FAST_GCAsourceVoxelToPrior` branch) through `larmorx_freesurfer_core::affine` | `src/mri_watershed/atlas.rs` |
| `mri_watershed/mri_watershed.cpp` 1981-2932, 2939-3102, 3390-3430, 11353-11400 (3.6-02, 3.6-03, relay 1) | `AnalyzeT1Volume`, `FindMainWmComponent`, `Allocation`, `calCSFIntensity`, `calCOGMAX`, `calBrainRadius`, `Pre_CharSorting` (FS-1650, FS-1652), `analyseWM` (FS-1653), `Decision`, `findMaxIndex`, `findHalfMin`, `findHalfMax` (`DebugCurve` prints nothing in the official build) | `src/mri_watershed/presort.rs` |
| `mri_watershed/mri_watershed.cpp` 3437-3803 (3.6-03, relay 1) | `CharSorting` (its tables as one array grouped by value), `sqroot`, `Analyze` (FS-1656), `FindBasin`, `Lookat`, `Test` | `src/mri_watershed/analyze.rs` |
| `mri_watershed/mri_watershed.cpp` 3807-4196, 4198-4603 (3.6-03, relay 1) | `TypeVoxel`, `AroundCell`, `MergeRoutine` (on a copy of the cell, as FreeSurfer), `Merge`, `AddVoxel`, `TRY`, `TRYMERGE`, `BASIN_PRIOR`, `PostAnalyze` (FS-1657, FS-1658), `Save` | `src/mri_watershed/postanalyze.rs` |
| `mri_watershed/mri_watershed.cpp` 1681-1975 (3.6-02, relay 1) | `MRIstripSkull` (the watershed alone, `-wat`, whole; the template deformation not yet), `Watershed` | `src/mri_watershed/strip.rs` |
| `include/mri.h` `MRIvox` | the byte of frame 0 at a voxel | `src/mri_watershed/vox.rs` |
| `mri_watershed/mri_watershed.help.xml` (3.6-02) | the help text `usageHelp` renders (FreeSurfer's file, copied unchanged) | `src/mri_watershed/mri_watershed.help.xml` |

Not translated yet (later relays of track G): `Template_Deformation` and everything it reaches
(3.6-03 to 3.6-06: the surfaces, `local_params`, the validation against the atlas's TIFF, the fine
segmentation), the surfaces' output (`-surf`, `-brainsurf`, `-LABEL`, `-shk_br_surf`), a transform
that is not voxel to voxel (`GCAreinit`).

## Changes from the originals

- The basin table (`Cell ***Basin` with untyped `next` pointers) is one vector of cells whose link
  is tagged: another voxel's cell, a basin record, or an entry of `intbasin` (`PostAnalyze`'s
  `intbasin + value`); FreeSurfer compares links as pointers, the port compares the tags, which
  gives the same answers (distinct objects, distinct tags). Freed basin records stay in the
  vector, unused.
- `CharSorting`'s square tables per value are one array of coordinates grouped by value in scan
  order: `Analyze` tests the same voxels in the same order.
- The defects' switches (`larmorx_core::defects` FS-1650, FS-1652 to FS-1658), the mechanisms in
  `docs/findings/freesurfer-mri-watershed.md`.
