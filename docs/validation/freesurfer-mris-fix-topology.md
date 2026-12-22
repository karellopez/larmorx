# Validation: FreeSurfer's `mris_fix_topology` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `fb3c117bfb74` with `validation/probes/fs-fix-topology/record.py` (queue items 3.4-09 and 3.4-18 to 3.4-24; the genetic search's path whole: the greedy and random searches, `-add`, `-mappings`, `-save` not ported yet).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_fix_topology/: the program) on larmorx-freesurfer-defect (utils/mrisurf_defect.cpp: the defects, the corrected surface, the statistics, the genetic search, the end of MRIScorrectTopology), larmorx-freesurfer-surf and larmorx-freesurfer-deform (MRISsmoothOnSphere, mrisAddFace, MRISremoveRippedSurfaceElements, MRISremoveIntersections), the larmorx-freesurfer program; the genetic search's path (-ga, recon-all's call) whole (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_fix_topology ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_fix_topology) and its recon-all runs' recorded mris_fix_topology steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`-threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <subject> lh` and `rh`) replayed by the replay tool on each recorded run (`?h.orig.premesh` and the three defect files compared, FreeSurfer's provenance aside: the creation stamp), one thread:

- `reproduce`: 36 steps of 18 runs, **36 reproduced**, 0 not; 7010.6 s in all (recorded 12836.7 s, FreeSurfer at 1 thread: recon-all's `-threads 1`).
- The messages (standard output and error, merged) against recon-all.log's (as multisets of lines; paths, times and larmorx's notices aside; `cmplog.py`): **36 of 36** the same.
- The default mode (larmorx's correctly rounded maths; its surface against `reproduce`'s, `surfdiff.py`): 24 of 36 the same surface, 0 the same faces with vertices moved, 12 another retessellation (the genetic search's path follows the last bit of a fitness).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_fix_topology_golden.rs`: 3 cases on a subject made with exact arithmetic (written by the example `fs_fix_topology_golden`: a 98-vertex sphere with a handle, genus 1, as white, inflated and sphere surfaces; 32^3 brain and white-matter volumes): recon-all's call with `-niters 3 -patches 4` (one defect retessellated), a missing subject, no hemisphere; on every platform: `reproduce` `8cabc48aa3771bb54b23f8291e0658e534f31b58d980cb3c4797a1ad141b0613`; the official program's value on the same inputs (`prog.py --golden`, one thread): `8cabc48aa3771bb54b23f8291e0658e534f31b58d980cb3c4797a1ad141b0613` (the same); case by case (`prog.py --compare`): 3 of 3 the same. The default `f754d0e3dba621be03cc31cc468b825757e1e0760fc3232c8009752fadb2ac7e`. Further cases (`prog.py --extra --compare`: the verbose modes, `-intersect 1`, `-correct_defect 0`, `-wi -suffix .x`, `-int`, recon-all's whole call, `-patches 3`, `-eliminate 0`, `-select 0`, `-unmri 0`, `-seed 7`, `-generations 2`, `-smooth 1 -match 0`, `-diagonly`): 18 of 18 the same as the official program.

## Memory

`tests/parity/test_memory_peak.py::test_mris_fix_topology_replica_needs_no_more_memory_than_freesurfer` (recon-all's right-hemisphere call on ds000005 sub-01's classic inputs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_fix_topology ds000005-rh (reproduce): 430.1 MiB, FreeSurfer 697.4 MiB.
- mris_fix_topology ds000005-rh (fix): 428.5 MiB, FreeSurfer 697.4 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recorded steps (recon-all's call with `-threads <n>`), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`-threads`, `OMP_NUM_THREADS` for FreeSurfer, whose volume term runs on OpenMP threads; `--n-threads` and `-threads` for the port), each step's median over the rounds, summed. Beside the timings: 2026-12-22 08:36-09:01, nothing else of track C's: four other agents' relays (track A's relay 79, the spec writer's relay 38, the clean room's relay 37 with its mri_ca_register speed run at 8 and 4 threads); load 15 to 20.

- 1 thread: 1 steps, 3 rounds; FreeSurfer 127.73 s, port **64.70 s** (each step 64.70 to 64.70 s against 127.73 to 127.73 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 1 steps, 3 rounds; FreeSurfer 71.90 s, port **56.49 s** (each step 56.49 to 56.49 s against 71.90 to 71.90 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 8 threads: 1 steps, 3 rounds; FreeSurfer 66.42 s, port **51.62 s** (each step 51.62 to 51.62 s against 66.42 to 66.42 s; the port faster in every step: yes; exit statuses as recorded: yes).
