# Provenance: larmorx-freesurfer-defect

**Replica: translated from FreeSurfer's source.** This crate holds `fs.defect` (wave 3.4) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): the topology fixer's defect code. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

`utils/mrisurf_defect.cpp` is FreeSurfer's own code (no third-party code found in the parts
translated so far; its OpenMP loops are FreeSurfer's). Relay 72 of track C began the topology fixer
(queue items 3.4-09 and 3.4-18 to 3.4-24, `mris_fix_topology`): the parts below, in
`MRIScorrectTopology`'s call order; the rest (the searches, the retessellation, the patch fitness,
the volume terms and the end of the fixer) is listed in the track's plan.

| Rust module | FreeSurfer file | Functions and data |
|---|---|---|
| `types` | `include/topo_parms.h` (`EDGE` (fs.surf's `edges::Edge`), `FACE_DEFECT_LIST`, `DEFECT`, `DEFECT_LIST`, `MAX_DEFECTS`, `TESSELLATED_PATCH`); `include/mrisurf.h` 1381-1410 (the search modes, `TOPOLOGY_PARMS`); `utils/mrisurf_defect.h` 29-30; `utils/mrisurf_defect.cpp` 402-436, 7507, 9850-9851 (the marks and limits) | the defect list as a vector (FS-1524 past 25,000 defects); `TopologyParms::default` is `mris_fix_topology`'s `main` (lines 108-148) |
| `segment` | `utils/mrisurf_defect.cpp` 9005-9132 (`MRISmarkAmbiguousVertices`), 9134-9214 (`MRISsegmentDefects`), 9216-9366 (`mrisSegmentDefect`), 7514-7705 (`mrisMergeNeighboringDefects`), 9853-9947 (`mrisMarkRetainedPartOfDefect`, `mrisRipDefect`, `mrisMarkDefect`, `mrisMarkDefectConvexHull`, `mrisMarkDefectBorder`), 8974-9003 (`mrisMarkAllDefects`, `mrisRipAllDefects`), 14831-14946 (`mrisFindDefectConvexHull`, its `SMALL_CONVEX_HULL` branch), 14948-15065 (`mrisDefectRemoveNegativeVertices`, `...DegenerateVertices`, `...ProximalVertices`), 3539-3588 (`mrisFindGrayWhiteBorderMean`) | `ADD_EXTRA_VERTICES` and `FIND_ENCLOSING_LOOP` are 0 in FreeSurfer's build (their code not translated); the `float` sums through fs.core's `sse` helpers |
| `correct` | `utils/mrisurf_defect.cpp` 7825-8446 (`MRIScorrectTopology` to the per-defect distributions: the defect files, the diagnostic logs of `DIAG_WRITE`) | `MATRIX_ALLOCATION` 1 (the surface-RAS-to-voxel matrix kept in fs.surf's globals); the defect logs' loop ends after defect 0 as FreeSurfer's (its counter reused) |
| `corrected` | `utils/mrisurf_defect.cpp` 8155-8418 (the corrected surface's first form) | `mrisCheckVertexFaceTopology` is `returnTrue()` in FreeSurfer's build (no call); the greedy search's count of discarded vertices reads the defect after the last (zero: nothing subtracted) |
| `stats` | `utils/mrisurf_defect.cpp` 3471-3537 (`mrisComputeJointGrayWhiteBorderDistributions`), 15370-15426 (`mrisComputeSurfaceStatistics`), 1276-1419 (`mrisDefectFaceMRILogLikelihood`, `mrisDefectVertexMRILogLikelihood`), 1502-1623 (`mrisComputeDefectNormalDotLogLikelihood`, `mrisComputeDefectCurvatureLogLikelihood`), 15211-15368 (`mrisComputeGrayWhiteBorderDistributions`), 5564-5830 (`computeDefectStatistics`) | `log` of a `double` and the C++ `float` overload (`logf`) of a `float`: correctly rounded by default, glibc's in `reproduce`; FS-1528 (a bin one past the histogram) |
| `tessellate` | `utils/mrisurf_defect.cpp` 11140-11545 (`mrisTessellateDefect`, `compare_edge_length` and `mrisTessellateDefect_wkr` to its search: the edge table) | the edge loop is `if_ROMP(serial)` in FreeSurfer (serial); glibc's `qsort` is `larmorx_core::glibc_qsort` (the comparator never returns 0) |

## Changes from the originals

None in what is translated so far beyond the defects' switches (FS-1524, FS-1528) and the
`log`/`logf` choice above.
