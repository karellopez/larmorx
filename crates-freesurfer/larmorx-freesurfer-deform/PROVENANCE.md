# Provenance: larmorx-freesurfer-deform

**Replica: translated from FreeSurfer's source.** This crate holds `fs.deform` (wave 3.4) of the FreeSurfer
replica (`docs/freesurfer/waves.md` section 4): surface deformation: the time steps, the integration, the gradients and the SSE terms. It is distributed under FreeSurfer's
licence (`LicenseRef-FreeSurfer`, `../LICENSE`: the FreeSurfer Software License with its required
preface), as part of the `larmorx-freesurfer` package (`docs/licensing.md`).

The upstream is FreeSurfer 8.2.0 (GitHub's `v8.2.0` archive, SHA-256
`bb1699f7655ebf0f3790db6a78af9532ea7c832c97fe5f71bfd9f0e9526d7e78`; `docs/freesurfer-plan.md`),
built for the official binaries with GCC 8.4.0 (`docs/freesurfer/variation.md`).

## FreeSurfer files and functions translated

| Rust module | FreeSurfer file | Functions and data |
|---|---|---|
| `project` | `utils/mrisurf_deform.cpp` 142-386 (`mris_project_point_into_face`, `mrisProjectOntoSurface`, `mrisSurfaceProjector<MRIS>` and `<MRIS_MP>` with `canDo` and `project`, `mrisProjectSurface` for `MRIS` and `MRIS_MP`, `mrisProjectSurface_CanDo`), 2172-2335 (`MRISflattenPatch`); `utils/mrisurf_deform.h` 48-61 (`transform`) (queue item 3.4-06, taken early, relay 44 of track D) | the projection of a surface back onto its kind, the flattening of a patch (the official build's `float` arithmetic and operand orders, `docs/findings/freesurfer-surfio.md` §43; FS-1001 to FS-1005) |
| `intersect` | `utils/mrisurf_deform.cpp` 4009-4083 (`MAX_INT_REMOVAL_NEIGHBORS`, `MRISremoveIntersections`) (queue item 3.4-06, taken early, relay 44 of track D) | the removal of self-intersections by soap-bubble smoothing (fs.surf's `mrisMarkIntersections`, `MRISsoapBubbleVertexPositions`) |
| `terms` | `utils/mrisurf_deform.cpp` 642-695 (`MRISmarkedSpringTerm`) (queue item 3.4-06, relay 66 of track D, for `mris_smooth -g`) | the marked vertices' pull towards their unripped 1-hop neighbours (sums in `float`, the weight's product in double stored as `float`) |
| `timestep` | `utils/mrisurf_timeStep.cpp` 888-998 (`MRISmomentumTimeStep`); `utils/mrisurf_timeStep.h` 31 (`MAX_MOMENTUM_MM`) (queue item 3.4-07, relay 66 of track D, for `mris_smooth -g`) | the rigid body's rotation and every other surface's step (the second product in `float`, the sum in double stored as `float`, the length limited to 1 mm) with the projection back onto its kind; a spherical patch's step (`mrisApplyTopologyPreservingGradient`) is not ported yet: an error ends the program |
| `tess` | `utils/mrisurf_timeStep.cpp` 1310-2043 (`MRIStessellate`, `TESSaddFace`, `TESScheckFace`, `TESSaddVertex`, `TESSfacep`); `include/mrisurf_base.h` 211-212 (`MAXVERTICES`, `MAXFACES`), `include/mrisurf_aaa.h` 51 (`WHICH_FACE_SPLIT`); `utils/mri2.cpp` 5740-5871 (`MRIvolTopoFix`) (queue item 3.4-06's tessellation, taken early for `mri_binarize`, relay 48 of track D) | the tessellation of a volume's boundary faces and the topology fix by dilation, protected erosion and topological erosion (FS-1021, FS-1022, FS-1027); FreeSurfer's lists, allocated at their limits and never freed, grow with what they hold and are released; its unread vertex table is not kept |
| `extract` | `utils/mrisurf_deform.cpp` 2874-3012 (`MRISextractMarkedVertices`), 3014-3156 (`MRISextractMainComponent`); `utils/mrisurf_vals.cpp` 1759 (`triangleMarked`), `include/mrisurf.h` 2199 (`mrisCheckVertexFaceTopology`, a macro that returns true), `include/mrisurf_base.h` 289 (`WHICH_OUTPUT`: standard error), `include/mrisurf_FACE_VERTEX_MRIS_generated.h` (the vertex's `marked`, a `short`) (queue item 3.4-06's pieces for `mris_extract_main_component`, queue item 3.4-14, taken early by relay 64 of track C) | the unmarked vertices and faces copied to a new triangle surface with their 1-hop topology; the connected components numbered by a search from each first vertex over the vertices that list it among their 1-hop neighbours (one pass, the sets FreeSurfer's repeated sweeps over all vertices reach), their counts and centres from one pass in vertex order (the order of FreeSurfer's per-component sums); `extract_marked_vertices_owned` and `extract_main_component_owned` give the copy's surface field by field in the input's own arrays (the program's memory and time); FS-1397 |
| `hinges` | `utils/mrisurf_deform.cpp` 4085-4144 (`MRISremoveHighAngleHinges`) (for `mris_remove_intersection -remove-hah`, queue item 3.4-33, taken by relay 69 of track C) | the vertices of high-angle hinges marked (fs.surf's `MRISmarkEdge`, metric 2), dilated, soap-bubble smoothed with the rest fixed until none is left, 6 steps without progress or step 100; its messages on standard output, flushed at each step as FreeSurfer's `fflush` |

No third-party code in these lines (CLAUDE.md rule 3: FreeSurfer's own, Bruce Fischl's and Bevin
Brett's).
The `extract` lines are Florent Segonne's (`MRISextractMainComponent`) and FreeSurfer's own.

## Changes from the originals

- C's pointers are Rust values, as in `larmorx-freesurfer-surf` (its PROVENANCE): the surface's face
  table `mris->mht` is fs.surf's `Opaque` holding an `Mht`; a read through a null pointer that
  FreeSurfer would make is a noted defect (an error by default, status 139 with `reproduce`).
- The `MRIS_MP` projection and `canDo`'s `static int shown` are a function returning FreeSurfer's
  failed assertion and a mask the caller keeps.
