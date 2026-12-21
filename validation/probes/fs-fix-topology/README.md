# fs-fix-topology: FreeSurfer 8.2.0's topology fixer against the port, part by part

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and copies the
order of their calls; running `fsfixtopo` is a black-box run of FreeSurfer's code).

`mris_fix_topology` is ported in parts (`docs/freesurfer/queue.md` 3.4-18 to 3.4-24); each part's
state is compared here with FreeSurfer's own functions before the next part is built.

- `fsfixtopo.cpp` → `<workspace>/oracles/freesurfer-8.2.0-probes/fs-fix-topology/fsfixtopo`
  (`build.sh <workspace>`): FreeSurfer's `utils/mrisurf_defect.cpp` compiled into the probe with
  its own compile command from the unit oracle's build (so its file-local functions can be called),
  linked as the official programs are. `fsfixtopo state <dump> <sdir> <subject> <hemi>` runs
  `mris_fix_topology`'s head (the recorded call's names) and `MRIScorrectTopology` up to its three
  defect files (lines 7848-8150, the diagnostic branches left out), then dumps every vertex's
  positions (current, original, canonical, temporary), normal, values (`val`, `val2`, `val2bak`),
  curvature, areas, mark and rip flag; the defects (vertices, status, border, convex hull, area,
  centroid, normal); the ambiguous faces' lists; the three histograms (`h_k1`, `h_k2`, `h_dot`)
  and the 100 x 100 principal-curvature image, as 32-bit little-endian words.
- The port's side: `crates-freesurfer/larmorx-freesurfer-topology/examples/fs_fixtopo_state.rs`
  (`fs_fixtopo_state <dump> <mris_fix_topology's arguments...>`, `FIXTOPO_MODE=fix` for larmorx's
  default mode), the same dump from the program's `prepare`,
  `larmorx_freesurfer_defect::correct::correct_topology`, `defect_distributions` and
  `tessellate::tessellate_defect_head`.
- `cmpdump.py <fs dump> <port dump>`: `SAME <n> records`, or the first differences by section,
  record and field.

## Running it on the recorded heads

The replay tool rebuilds each recorded `mris_fix_topology` step's subject; a wrapper given as its
`--command` runs both dumps on that subject, compares them, then runs the port with `-diagonly`
(so the replay also compares the three defect files):

    wrap-state.sh:  fsfixtopo state <dump.fs> $SUBJECTS_DIR <subject> <hemi>
                    fs_fixtopo_state <dump.port> <the step's arguments>
                    python -P cmpdump.py <dump.fs> <dump.port>
                    larmorx-freesurfer --n-threads 1 --upstream-defects fix freesurfer \
                      mris_fix_topology -diagonly <the step's arguments>
    python -m larmorx_validation freesurfer-replay run <run> <step> --command wrap-state.sh \
      --work <scratch> --json <report>

Run inside a memory box (`scripts/orchestration/boxed.sh 24 ...`), with
`FS_DISABLE_LANG=1` for the probe and never a diagnostic level (`DIAG`, `-V`, `Gdiag_no`).

## Record

- Relay 72 (2026-12-20): the dump `FIXTOPO3` covers part 1 (to the defect files), part 2 (the
  corrected surface's first form, the joint histogram, the initial statistics, the per-defect
  distributions, each defect in turn without retessellation between them) and part 3a (per defect
  the statistics and the edge table). `reproduce` (the example's default): SAME on all 36 recorded
  steps (18 runs x 2 hemispheres); `FIXTOPO_MODE=fix` (larmorx's default, the correctly rounded
  `logf`): SAME on 34, and on ds005454-sub-16 lh (classic and 1-thread) one record differs (defect
  1's `white_mean_ll`, a last bit of glibc's `logf`; `docs/findings/freesurfer-mris-fix-topology.md`
  §2). The three defect files identical in all 36 steps in both modes (the replays with
  `-diagonly`). The wrapper takes the mode in its own text: the replay tool passes recon-all's
  recorded environment to its command, not the caller's.
- Relay 73 (2026-12-21): the dump `FIXTOPO4` adds, per defect after its edge table, the genetic search's start
  (`-seed 1234`'s `setRandomSeed` at the probe's start, `-ga`'s parameters): its limits, the three defect volumes
  (extent, geometry, every voxel), the recorded vertex states, the clusters of the original edges and the first
  `max_patches` orders (the random draws in the search's order; the fitness, which draws nothing, left out).
  `reproduce`: SAME on all 36 steps. `FIXTOPO5` adds each first patch's retessellation as the fitness begins
  (`retessellateDefect`, `detectDefectFaces`, `computePatchEulerNumber`, `orientDefectFaces`: Euler number, counts,
  edges, vertices with `undefval`, oriented faces, the surface's face count) and the state put back after it (the
  face count). The all-steps result of both modes is in track C's NOTES (relay 73). Never edit `cmpdump.py` while a
  run compares with it (relay 73's first fix-mode run was spoiled that way).
- Relay 74: `FIXTOPO6` scores each first patch with FreeSurfer's `mrisDefectPatchFitness` (`probe_fitness`, its body
  with records: the retessellation, the fitness and terms, the patch vertices' positions, normals and curvatures, the
  defect vertices' displacements, the use counts and vertex fitnesses; the signed distance volume per defect), with
  `-ga`'s `smooth` 2 and `match` 1. `reproduce`: SAME on all 36 steps (5.2 to 11.4 million records each).
  `fitdiff.py <fs dump> <port dump>` measures how far the fitnesses lie apart (the default mode's correctly rounded
  maths against glibc's): patches differing, the largest absolute and relative differences, defects whose best first
  patch changes.
- Timing (relay 74): a replay wrapper that, on the rebuilt subject, runs `fsfixtopo state` (`OMP_NUM_THREADS=1`) and
  `fs_fixtopo_state` with `FIXTOPO_THREADS` 1, 4 and 8 alternately for 3 rounds, timing each and comparing each port
  dump with FreeSurfer's (`cmpdump.py`); `FIXTOPO_THREADS` sets the example's fitness thread count (default 1).
