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
  default mode, `LARMORX_ROUNDING=exact` for the exactly rounded functions), the same dump from the program's `prepare`,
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
  steps (18 runs x 2 hemispheres); `FIXTOPO_MODE=fix LARMORX_ROUNDING=exact` (larmorx's default until 2026-12-23, the correctly rounded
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
  `fitdiff.py <fs dump> <port dump>` measures how far the fitnesses lie apart (`LARMORX_ROUNDING=exact`'s correctly rounded
  maths against glibc's): patches differing, the largest absolute and relative differences, defects whose best first
  patch changes.
- Timing (relay 74): a replay wrapper that, on the rebuilt subject, runs `fsfixtopo state` (`OMP_NUM_THREADS=1`) and
  `fs_fixtopo_state` with `FIXTOPO_THREADS` 1, 4 and 8 alternately for 3 rounds, timing each and comparing each port
  dump with FreeSurfer's (`cmpdump.py`); `FIXTOPO_THREADS` sets the example's fitness thread count (default 1).
- Relay 75: `fsfixtopo search <dump> <sdir> <subject> <hemi>` runs the same head, then every defect in turn through
  FreeSurfer's own `mrisTessellateDefect` (the genetic search and the patch kept), printing the per-defect Euler
  lines; `FIXTOPO7` records each defect (its fitness, intersections, vertex states, the Euler numbers, the corrected
  surface's new faces, its defect vertices' flags and positions, the run's crossover, mutation and elimination counts)
  and the whole corrected surface at the end; `FIXTOPO_VERBOSE` sets the verbose mode. The port's side is the
  example's `FIXTOPO_SEARCH=1`; `cmpsearch.py <fs dump> <port dump>` compares them. On 6 recorded steps (ds000005's
  three runs, both hemispheres): `reproduce` SAME on 6 with the Euler lines equal to FreeSurfer's and recon-all.log's;
  the exactly rounded functions (the default until 2026-12-23) SAME on 4 (on ds000005 v8 the search's path changes at defect 12 (lh) and 4 (rh)).
- The whole program (relay 75): `wrap-prog2.sh` (track C's scratch) replays each recorded step with the port's
  program (`reproduce`, the replay comparing `?h.orig.premesh` and the defect files with the recording) and runs the
  default mode beside it on a copy of the inputs; `cmplog.py <recon-all.log> <hemi> <port output>` compares the
  port's messages with the recorded log's (as multisets of lines, paths, times and notices aside).
- Golden cases (relay 75): `prog.py --golden [--compare <larmorx-freesurfer>]` runs the official program on the
  inputs of the example `fs_fix_topology_golden` (a 98-vertex sphere with a handle, genus 1; 32^3 brain and
  white-matter volumes) through the oracle-output cache and prints the value `tests/mris_fix_topology_golden.rs`
  records; `--extra --compare <larmorx-freesurfer>` compares 18 further cases (the verbose modes and options) with the
  official program. `record.py` writes `docs/validation/freesurfer-mris-fix-topology.{json,md}` from the replays,
  the golden logs, the memory test's lines and `validation/probes/fs-speed/time_steps.py`'s timings.
- The other searches (relay 76): `prog.py --greedy --golden` (the greedy search's golden cases), `prog.py --extra` (34
  cases), `greedy.py` (the program's default on the recorded steps' inputs, or with `--ga --args "..."` other options on
  them), `env_cases.py` (the switches read from the environment).
- The saved files, the mappings and the snapshot (relay 77): `save_cases.py --port <larmorx-freesurfer>` runs 27 cases of
  `-save`, `-movie` and `-mappings` with the official program and the port and compares every file either side writes
  (four on inputs with one face turned inside out, for the end's orientation files); `prog.py --save --golden` gives the
  value `tests/mris_fix_topology_save_golden.rs` records. `build_mappings.sh` builds
  `mris_fix_topology_mappings`, the official source with `-mappings`' first two mistakes corrected (FS-1579): it shows
  what the option would do without its segmentation fault (a hole in the surface; the findings' section 7). The
  diagnostic snapshot (bit 0x1000000) has no official run: an official program never runs with a diagnostic bit (its licence
  check would print the licence file). `record.py` also takes these probes' logs since relay 77.

## Rule D's measurement

`rule_d.py` runs recon-all's recorded calls with a measuring build of the port
(`crates-freesurfer/larmorx-freesurfer-defect/tools/rule_d_patch.py` changes a copy of the sources) in which FS-1563, FS-1564, FS-1567
and FS-1568 can be corrected one by one, and compares the fitness of the patch each defect's search ends with; its `--report`
sums it up against the search's own spread (two other seeds). `rule-d.jsonl` holds the runs of
2026-12-23 (one line each); the answer, no better patches, is in the findings' section 8.

FS-627 changes the fitness itself (the distribution that the patch's normals are compared with), so its patches are compared term by term:
`rule_d.py --terms --report --out rule-d-627.jsonl` (the runs of 2026-12-24; section 9: no better patches either).
