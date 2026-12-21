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
| `volume` | `utils/mrisurf_defect.cpp` 5291-5562 (`mriDefectVolume`, `defectVolumeWM`, `defectVolumeLikelihood`); `include/mrisurf_metricProperties.h` 58-68 (`iVOL`, `xSURF`, ...) | the volumes as plain arrays with FreeSurfer's geometry fields (no `MRI`); FS-1529 (a bin outside the histogram), FS-1530 (a byte outside 0 to 255) |
| `dvs` | `utils/mrisurf_defect.cpp` 175-394 (`mrisRecordVertexState`, `mrisRestoreOneVertexFaceState`, `mrisRestoreOneVertexState`, `mrisRestoreFaceVertexState`, `mrisRestoreVertexState`); `include/mrisurf_base.h` 286 (`MRIS_FIX_TOPOLOGY_ERROR_MODE` 1) | the record's static hash clock is a value the caller keeps (`HashClock`); a vertex whose lists are shorter than the hash reads gets no hash (FreeSurfer reads past them) |
| `patch` | `utils/mrisurf_defect.h` 35-71 (`EDGE_TABLE`, `DEFECT_PATCH`), 146-156 (`RANDOM_PATCH`); `utils/mrisurf_defect.cpp` 404-421 (the search's constants), 11718-11850 (`NTRY`, `mrisMutateDefectPatch`, `mrisCopyDefectPatch`, `defectPatchRank`), 12258-12319 (the crossing lists) | a patch holds its order, fitness, rank, mode and patch; the defect, its table and volumes are passed beside it |
| `segmentation` | `utils/mrisurf_defect.cpp` 4088-4706 (`SEGMENTATIONalloc`, `findSegment`, `compatibility`, `addEdgeToSegment`, `mergeSegmentToSegment`, `segmentEdge`, `segmentIntersectingEdges`), 4765-4848 (`generateOrdering`) | the vertices' `vp` edge lists are a map; FS-1562 (the fixed lists grow) |
| `optimal` | `utils/mrisurf_defect.cpp` 12132-12450 (`mrisComputeOptimalRetessellation_wkr`'s head and its first patches' orders) | the function statics (`first_time`, `dno`, `nmovies`) are a value the caller keeps (`GaStatics`); FS-1561 (the weights' messages) |
| `greatarc` | `utils/realm.cpp` 1700-2527 (`GreatArcSet`: `makeGreatArcSet`, `insertGreatArc`, `decideProjection`, `disperseGreatArcsIntoCells`, `greatArcSet_project`, `greatArcSet_getCellCoords`, `possiblyIntersectingCell`, `possiblyIntersectingGreatArcs`) | the pair hash table is a set (membership only); the "large defect" remark's static flag is the caller's |
| `retess` | `utils/mrisurf_defect.cpp` 3253-3312 (`IntersectDefectEdgesContext`), 6472-6650 (`detectDefectFaces`, `computePatchEulerNumber`, `orientDefectFaces`), 7038-7393 (`retessellateDefect_wkr`, `USE_ALL_VERTICES`), 7491-7505 (the state put back), 14094-14653 (`isHit`, the callback, `intersectDefectEdges`, `intersectDefectConvexHullEdges`) | `-retessellation_mode`, `FREESURFER_intersectDefectEdges_stats` and `_old` with `_new` stop with "not ported yet" |
| `fitness` | `utils/mrisurf_defect.cpp` 851-1068 (`computeDefectTangentPlaneAtVertex`, `computeDefectSecondFundamentalForm`), 1196-1199 (the weights), 1259-1272 (`mrisCheckDefectFaces`), 1421-1496 (`mrisComputeDefectMRILogLikelihood`, `mrisComputeDefectLogLikelihood`), 440-458 (`DefectFacesCache`), 5139-5204 (`updateVertexStatistics`), 5832-6158 (`defectMatch`, `defectSmooth`), 6281-6374 (`defectMaximizeLikelihood`, `_new`), 6652-6734 (`computeDefectFaceNormals`, `computeDefectVertexNormals`), 7395-7512 (`computeDisplacement`, `mrisDefectPatchFitness`) | the statics (`first_time`, the weights) a value the caller keeps (`GaStatics.ll`); the caller's watch hook (the probes' records); `tanh` of a `float` is `tanhf` (glibc's with `reproduce`); FS-1563 (kept) |
| `unlikelihood` | `utils/mrisurf_defect.cpp` 1632-3136 (`mrisComputeDefectMRILogUnlikelihood`, its worker; the per-thread pseudo-normal cache is unused in 8.2.0's build); `utils/mrisurf_metricProperties.cpp` 11079-11170 (`makePerThreadMRIDistance`, `updateDistanceElt`, `updateDistanceEltFromSignArgAndSquareNoLockNeeded`) | every face tested with the exact box test in face order instead of `realm.cpp`'s tree (the same set of faces: identical on the 36 recorded steps); the distances' threads split the volume's columns (one answer for any count) |

## Changes from the originals

None in what is translated so far beyond the defects' switches (FS-1524, FS-1528) and the
`log`/`logf` choice above; the volume term finds its faces without the realm tree (above).
