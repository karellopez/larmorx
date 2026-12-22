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
`mri_watershed/mri_watershed.cpp`, `talairach_afd.cpp`, `mri_matrix_multiply.cpp`, `fs_temp_dir.cpp` and
the two scripts hold none (FreeSurfer's own notices; `avi2talxfm` calls Washington University's
`talairach_avi`'s output, not its code); `include/affine.hpp` is FreeSurfer's own, Richard
Edgar's, under FreeSurfer's notice).

| FreeSurfer 8.2.0 file and lines (queue item, relay) | What | Where |
|---|---|---|
| `mri_watershed/mri_watershed.cpp` 90-126, 572-997, 998-1400 (queue items 3.6-02, track G relay 1) | `main` (the copy, `-sa-xmask`, `-keep`, `-mask`, `-xthresh`, `-xmask` paths, the atlas's defaults; FS-1655), `get_option` (FS-1654), `usageHelp`, `Error`, `ApplyXMasks`; the program `mri_watershed` of `larmorx-freesurfer` | `src/mri_watershed/main.rs` |
| `mri_watershed/mri_watershed.cpp` 129-405, 1407-1551 (3.6-02, relay 1) | `STRIP_PARMS`, `MRI_variables`, `Cell`, `BasinCell`, `CreateBasinCell`, `init_parms`, `init_variables` (the basin table as one vector of cells with tagged links) | `src/mri_watershed/types.rs` |
| `mri_watershed/mri_watershed.cpp` 1218-1250, 1553-1666, 3105-3355; `include/affine.hpp` (3.6-02, 3.6-03, relay 1) | the atlas's three prior maps (`main`), `MRI_weight_atlas`, `DistanceToSeeds`, `AnalyzeCerebellum`, `FindSeedPrior`; `Freesurfer::AffineMatrix<float>` and `AffineVector<float>` (the SSE products, the official build's `FAST_GCAsourceVoxelToPrior` branch) through `larmorx_freesurfer_core::affine` | `src/mri_watershed/atlas.rs` |
| `mri_watershed/mri_watershed.cpp` 1981-2932, 2939-3102, 3390-3430, 11353-11400 (3.6-02, 3.6-03, relay 1) | `AnalyzeT1Volume`, `FindMainWmComponent`, `Allocation`, `calCSFIntensity`, `calCOGMAX`, `calBrainRadius`, `Pre_CharSorting` (FS-1650, FS-1652), `analyseWM` (FS-1653), `Decision`, `findMaxIndex`, `findHalfMin`, `findHalfMax` (`DebugCurve` prints nothing in the official build) | `src/mri_watershed/presort.rs` |
| `mri_watershed/mri_watershed.cpp` 3437-3803 (3.6-03, relay 1) | `CharSorting` (its tables as one array grouped by value), `sqroot`, `Analyze` (FS-1656), `FindBasin`, `Lookat`, `Test` | `src/mri_watershed/analyze.rs` |
| `mri_watershed/mri_watershed.cpp` 3807-4196, 4198-4603 (3.6-03, relay 1) | `TypeVoxel`, `AroundCell`, `MergeRoutine` (on a copy of the cell, as FreeSurfer), `Merge`, `AddVoxel`, `TRY`, `TRYMERGE`, `BASIN_PRIOR`, `PostAnalyze` (FS-1657, FS-1658), `Save` | `src/mri_watershed/postanalyze.rs` |
| `mri_watershed/mri_watershed.cpp` 1681-1975 (3.6-02, relay 1) | `MRIstripSkull`, `Watershed` | `src/mri_watershed/strip.rs` |
| `mri_watershed/mri_watershed.cpp` 1095-1194 (3.6-02, relay 2) | `main`'s conversion of an atlas transform that is not voxel to voxel (FS-1668, FS-1669), with fs.gca's `GCAreinit` | `src/mri_watershed/main.rs` |
| `mri_watershed/mri_watershed.cpp` 560-567, 5020-5081, 6810-6824 and what its deformation loops repeat (3.6-03 to 3.6-06, relay 2) | `myWorldToVoxel` and `myVoxelToWorld` (the matrix made once), `init_direction`, `find_normal`, `mean`; the neighbours' mean vector, the step's momentum and limit, the last positions' spread, the convergence measure | `src/mri_watershed/geom.rs` |
| `mri_watershed/mri_watershed.cpp` 980-992, 4618-4788, 4792-5017, 6261-6512 (3.6-03, relay 2) | `writeSurface`, `Template_Deformation`, `read_geometry`, `brain_params`, `init_surf_to_image`, `write_image`, `MRISpeelBrain`, `shrinkstep` | `src/mri_watershed/template.rs` |
| `mri_watershed/mri_watershed.cpp` 6514-6803, 6829-6893, 6927-7334, 10678-11283 (3.6-04, 3.6-06, relay 2) | `MRIShighlyTesselatedSmoothedSurface`, `MRISsmooth_surface`, `MRISshrink_surface`, `MRISshrink_Outer_Skin`, `calcForce1`, `calcForce2`, `FitShape` | `src/mri_watershed/fit.rs` |
| `mri_watershed/mri_watershed.cpp` 5084-5757, 5761-6256, 11397-11435 (3.6-04, relay 2) | `MRIScomputeCloserLabel` (FS-1661), `region_to_name`, `local_params` (FS-1660), `AtlasToRegion`, `analyseCSF`, `analyseGM` (FS-1662, FS-1663), `lisse`, `FindWM`, `findMaxIndex`, `findHalfMin` | `src/mri_watershed/local.rs` |
| `mri_watershed/mri_watershed.cpp` 257-337, 7534-8386, 8471-8886 (3.6-05, relay 2) | `Sphere`, `SphereAverageVals` (FS-1664), `ValidationSurfaceShape`, `SphereCenterCOG`, `SphereScale`, `Sphereadius`, `initSurfaces`, `MRISdistanceToCOG`, `mrisComputeCorrelationErrorLocal`, `mrisRigidBodyAlignGlobal` (its default mode), `mrisLocalizeErrors`, `MRISscaleFields`, `mrisAverageGradients`, `MRISCorrectSurface` | `src/mri_watershed/validate.rs` |
| `mri_watershed/mri_watershed.cpp` 8889-9675, 9679-10538 (3.6-06, relay 2) | `MRISComputeLocalValues`, `estimateNRG`, `computeGradient`, `computeCOG`, `generateFinalMRI`, `MRISFineSegmentation` (without its gradient branch, which never runs), `MRISgoToClosestDarkestPoint` | `src/mri_watershed/fine.rs` |
| `mri_watershed/mri_watershed.cpp` 7336-7415 (3.6-06, relay 2) | `label_voxels` (FS-1665); the surfaces' names (FS-1666) | `src/mri_watershed/strip.rs` |
| `include/mri.h` `MRIvox` | the byte of frame 0 at a voxel | `src/mri_watershed/vox.rs` |
| `talairach_afd/talairach_afd.cpp` 46-677, `talairach_afd.help.xml` (3.6-11, relay 2) | the whole program (FS-1672, FS-1673, FS-1674, FS-1680) | `src/talairach_afd/` |
| `mri_matrix_multiply/mri_matrix_multiply.cpp` (3.6-12, relay 2) | the whole program (FS-1675 to FS-1678) | `src/mri_matrix_multiply.rs` |
| `io/fs_temp_dir.cpp`, `fs_temp_dir.help.xml` (3.6-13, relay 2) | the whole program | `src/fs_temp_dir/` |
| `scripts/avi2talxfm` (3.6-20, relay 2) | the script, its programs run in the process | `src/avi2talxfm.rs` |
| `scripts/extract_talairach_avi_QA.awk` (3.6-21, relay 2) | the script (FS-1679) | `src/extract_talairach_avi_qa.rs` |
| none: larmorx's own code | the small programs' streams (standard output kept as the C library's buffer) | `src/small.rs` |
| `mri_watershed/mri_watershed.help.xml` (3.6-02) | the help text `usageHelp` renders (FreeSurfer's file, copied unchanged) | `src/mri_watershed/mri_watershed.help.xml` |

Taken early in other crates for this program: `utils/mrisp.cpp`'s `MRISPfunctionVal`
(larmorx-freesurfer-surf's `mrisp_val`, on track F's `mrisp`, which reads the map), `utils/gca.cpp`'s `GCAreinit`
(larmorx-freesurfer-gca's `reinit`).

Not in the port, because the official build never runs it: `calcBrainSize` (`#ifndef __OPTIMIZE__`),
the `WRITE_SURFACES`, `NO_SELF_INTERSECTION` and `OUTPUT_CURVES` blocks, `MRISFineSegmentation`'s
gradient branch, the `VERBOSE_MODE` messages. `FREESURFER_reportLogicErrors`' lines keep the source
lines of the moves (`MRISsetXYZ`).

## Changes from the originals

- The basin table (`Cell ***Basin` with untyped `next` pointers) is one vector of cells whose link
  is tagged: another voxel's cell, a basin record, or an entry of `intbasin` (`PostAnalyze`'s
  `intbasin + value`); FreeSurfer compares links as pointers, the port compares the tags, which
  gives the same answers (distinct objects, distinct tags). Freed basin records stay in the
  vector, unused.
- `CharSorting`'s square tables per value are one array of coordinates grouped by value in scan
  order: `Analyze` tests the same voxels in the same order.
- The defects' switches (`larmorx_core::defects` FS-1650 to FS-1680), the mechanisms in
  `docs/findings/freesurfer-mri-watershed.md`.
- `MRISpeelBrain`'s filling (whole-volume sweeps until nothing changes) is a fill by rows from the
  same voxel: the set of voxels joined to it is the same.
- The deformation loops run their vertices on the run's threads (one in FreeSurfer): each vertex reads
  what the pass began with and writes its own step; the means are summed in vertex order.
- The template's four fields are kept as values, not as four copies of the surface; without `-atlas`
  their weight in the forces is 0, and the surface's curvatures and the fields' scaling, computed for
  them alone, are left out (the fields' scaling is still made, for the unit checks).
- `MRISFineSegmentation` and `FitShape` keep the last steps and positions in arrays of their own, not in
  the vertices.
- Each surface-to-voxel conversion uses the volume's matrix made once (FreeSurfer inverts a matrix at
  every call with `-useSRAS`: the same values).
