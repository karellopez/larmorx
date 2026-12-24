# Validation: FreeSurfer's `mris_fix_topology` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `752be1fe56cb` with `validation/probes/fs-fix-topology/record.py` (queue items 3.4-09 and 3.4-18 to 3.4-24: the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_fix_topology/: the program) on larmorx-freesurfer-defect (utils/mrisurf_defect.cpp: the defects, the corrected surface, the statistics, the genetic, random and greedy searches, -save's files, the end of MRIScorrectTopology), larmorx-freesurfer-surf and larmorx-freesurfer-deform (MRISsmoothOnSphere, mrisAddFace, MRISremoveRippedSurfaceElements, MRISremoveIntersections), the larmorx-freesurfer program; the whole program: every option (-mappings, which always crashes in FreeSurfer 8.2.0, is an error by default: FS-1579) (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_fix_topology ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_fix_topology) and its recon-all runs' recorded mris_fix_topology steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`-threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <subject> lh` and `rh`) replayed by the replay tool on each recorded run (`?h.orig.premesh` and the three defect files compared, FreeSurfer's provenance aside: the creation stamp), one thread:

- `reproduce`: 26 steps of 13 runs, **26 reproduced**, 0 not; 22591.8 s in all (recorded 18260.4 s, FreeSurfer at 1 thread: recon-all's `-threads 1`).
- `fix`: 38 steps of 19 runs, **0 reproduced**, 38 not; 21708.4 s in all (recorded 22918.8 s, FreeSurfer at 1 thread: recon-all's `-threads 1`).
- The messages (standard output and error, merged) against recon-all.log's (as multisets of lines; paths, times and larmorx's notices aside; `cmplog.py`): **26 of 26** the same.
- `fix` is the default: it computes with the C library's own functions, as FreeSurfer's build does (the user's decision of 2026-12-23). One correction changes these steps: the faces that cut each other are taken out of the surface that is written (FS-1756, below). The defect files are FreeSurfer's in every step.
- `reproduce` leaves out the runs at one thread (`-1thread`): their calls and inputs are the classic runs'.
- With the exactly rounded functions (`--rounding exact`; the default until then; the surface against `reproduce`'s, `surfdiff.py`): 24 of 36 the same surface, 0 the same faces with vertices moved, 12 another retessellation (the genetic search's path follows the last bit of a fitness).

## The faces that cut each other (FS-1756)

FreeSurfer's last step takes them out of other positions than those it writes, so its files hold them: 11 to 1418 faces in the 38 recorded files, 89 in the middle. larmorx's default takes them out of the file. `crossings.py`: its surface is the one that FreeSurfer's own program `mris_remove_intersection` makes of FreeSurfer's file, within 0.0001 mm at every vertex, in **38 of 38**. 25 files hold none any more; in the others FreeSurfer's method gives up with 10 to 142 left, fewer than there were. 26 to 2020 vertices of 76,338 to 166,307 moved, by 0.44 to 1.17 mm in the middle and 26.8 at most (the point of a spike).

The program's default (no `-ga`: the greedy search, then `-add`'s division of long edges), which recon-all never calls, on the same steps' rebuilt inputs (`greedy.py`, the official program against the port, one thread): **24 of 24** the same with `reproduce` (exit status, messages and the four outputs), the outputs the same in the default mode too on 4, where there is nothing to take out, and all but the surface (FS-1756) on the others (the official runs served by the oracle-output cache: not timed).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_fix_topology_golden.rs`: 3 cases on a subject made with exact arithmetic (written by the example `fs_fix_topology_golden`: a 98-vertex sphere with a handle, genus 1, as white, inflated and sphere surfaces; 32^3 brain and white-matter volumes): recon-all's call with `-niters 3 -patches 4` (one defect retessellated), a missing subject, no hemisphere; on every platform: `reproduce` `8cabc48aa3771bb54b23f8291e0658e534f31b58d980cb3c4797a1ad141b0613`; the official program's value on the same inputs (`prog.py --golden`, one thread): `8cabc48aa3771bb54b23f8291e0658e534f31b58d980cb3c4797a1ad141b0613` (the same); case by case (`prog.py --compare`): 3 of 3 the same. The default `f754d0e3dba621be03cc31cc468b825757e1e0760fc3232c8009752fadb2ac7e`. Further cases (`prog.py --extra --compare`: the verbose modes, `-intersect 1`, `-correct_defect 0`, `-wi -suffix .x`, `-int`, recon-all's whole call, `-patches 3`, `-eliminate 0`, `-select 0`, `-unmri 0`, `-seed 7`, `-generations 2`, `-smooth 1 -match 0`, `-diagonly`, the greedy and random searches, `-variable 1`, `-patches 0`): 34 of 34 the same as the official program.

Three more golden tests on the same inputs: `mris_fix_topology_crossing_golden.rs` (a white surface that crosses itself, without and with `-int`; the official program's value `d724d6186a65cf33ad837d6863c23ffb045786a92378148e3c391ab0a1fb4902`, 2 of 2 cases the same; the default another surface without the crossings), `mris_fix_topology_greedy_golden.rs` (the greedy search; the official program's value `064e85deadcf464b7131f01e67002f2287b3a637b2c6b5a8331c9a9cb7ffd20b`, 2 of 2 cases the same) and `mris_fix_topology_save_golden.rs` (`-save`, `-movie`, `-mappings`; `3a9075e89a2a6789ede884f38f27e3d357359167ec78f2324fc08b5a39c9c0bf`, 2 of 2).

`-save`, `-movie` and `-mappings` case by case (`save_cases.py`, every file either side writes compared): 27 of 27 cases the same (1057 files, up to 285 in one run; the end's orientation files on inputs with a face turned inside out; `-mappings` with FreeSurfer's status 139). The environment's switches (`env_cases.py`: `FS_DEBUG_PATCH`, `FREESURFER_intersectDefectEdges_stats`, `_old`, `_new`): 6 of 6 the same. The genetic search's diagnostic snapshot (bit 0x1000000) has the port's own test only: no official program runs with a diagnostic level, since its licence check would print the licence file.

## Memory

`tests/parity/test_memory_peak.py::test_mris_fix_topology_replica_needs_no_more_memory_than_freesurfer` (recon-all's right-hemisphere call on ds000005 sub-01's classic inputs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_fix_topology ds000005-rh (reproduce): 431.8 MiB, FreeSurfer 698.4 MiB.
- mris_fix_topology ds000005-rh (fix): 432.2 MiB, FreeSurfer 698.4 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recorded steps (recon-all's call with `-threads <n>`), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`-threads`, `OMP_NUM_THREADS` for FreeSurfer, whose volume term runs on OpenMP threads; `--n-threads` and `-threads` for the port), each step's median over the rounds, summed. Beside the timings: 2026-12-24 14:59-15:19, nothing else of track C's; the other agents' relays and builds; load 38 to 42: a first estimate.

- 1 thread: 1 steps, 3 rounds; FreeSurfer 153.43 s, port **87.21 s** (each step 87.21 to 87.21 s against 153.43 to 153.43 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 1 steps, 3 rounds; FreeSurfer 93.58 s, port **59.64 s** (each step 59.64 to 59.64 s against 93.58 to 93.58 s; the port faster in every step: yes; exit statuses as recorded: yes).
