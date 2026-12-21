# Validation: FreeSurfer's `mris_remove_intersection` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `64d877809ea9` with `validation/probes/fs-remove-intersection/record.py` (queue item 3.4-33; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_remove_intersection/) on larmorx-freesurfer-deform (src/intersect.rs: MRISremoveIntersections; src/hinges.rs: MRISremoveHighAngleHinges) and larmorx-freesurfer-surf (MRISread, mrisMarkIntersections, MRISmarkEdge, MRISwrite), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_remove_intersection ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_remove_intersection) and its recon-all runs' recorded mris_remove_intersection steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`../surf/lh.orig ../surf/lh.orig`, in place, and the same with `rh.`) replayed by the replay tool on each recorded run (the written surfaces compared, FreeSurfer's provenance aside: the creation stamp and the command-line records), one thread:

- `reproduce`: 36 steps of 18 runs, **36 reproduced**, 0 not; 239.1 s in all (recorded 362.5 s, FreeSurfer at 4 threads, or 1 in the one-thread runs).
- `fix`: 36 steps of 18 runs, **36 reproduced**, 0 not; 234.9 s in all (recorded 362.5 s, FreeSurfer at 4 threads, or 1 in the one-thread runs).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_remove_intersection_golden.rs`: 38 cases on triangle files made with exact arithmetic (written by the example `fs_remove_intersection_golden`: the surface of a 6 x 6 x 6 cube, the cube with its top face's centre pushed through its bottom face, two such cubes overlapping; a label of every vertex and one beyond the surface): the default path on each (removed; no progress and the best positions restored), with `-fill-holes`, `-V 0`, `-V -1`, to ASCII, in place; `-map` without and with a projection, without its map and alone (crashes, FS-1510); `-notches` with every vertex, with cluster limits and a pial surface, without the cluster volume, with a label beyond the surface (FS-1513), a missing label, outputs into a missing folder (FS-1512); `-remove-hah` to a triangle file, to STL (FS-1515), without the mask (a crash), the mask into a missing folder, a missing surface; the help in five spellings, no argument, one, an unknown option, `-version`, `--version`, `-V` without its value, a missing input, an output into a missing folder (FS-1509); on every platform: `reproduce` `b127ca642e3b140a65f0ec95b9ee858d9a98bf32c77e553343d1d7aa3a96a520`; the official program's value on the same inputs (`prog.py --golden`, one thread, `FREESURFER_SEED=1234`): `b127ca642e3b140a65f0ec95b9ee858d9a98bf32c77e553343d1d7aa3a96a520` (the same); case by case (`prog.py --compare`): 38 of 38 the same. The default `0b0be889f818ebc32170e3123f1b854083cf18b91843a02b98da274b855bb99d` (the same cases, then five on which FreeSurfer's answer depends on memory or the environment: FS-1510 past the list's end twice, FS-1511 twice, FS-1514).

## Memory

`tests/parity/test_memory_peak.py::test_mris_remove_intersection_replica_needs_no_more_memory_than_freesurfer` (recon-all's left-hemisphere call on ds000005 sub-01's and ds004173 sub-603309's classic surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_remove_intersection ds000005 (reproduce): 163.9 MiB, FreeSurfer 301.5 MiB.
- mris_remove_intersection ds000005 (fix): 163.2 MiB, FreeSurfer 301.5 MiB.
- mris_remove_intersection ds004173 (reproduce): 160.9 MiB, FreeSurfer 307.8 MiB.
- mris_remove_intersection ds004173 (fix): 160.8 MiB, FreeSurfer 307.8 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: the recorded steps of four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each step's median over the rounds, summed. Beside the timings: 2026-12-20 08:01-08:13, the clean room's relay 34 and track D's relay 71 running beside (load average 2.4 to 6.5); the port's build of 62c3778c (the same code paths as the record's commit, which adds only the process's name for -notches' unseeded colour table).

- 1 thread: 8 steps, 3 rounds; FreeSurfer 40.57 s, port **35.69 s** (each step 2.31 to 18.43 s against 2.70 to 20.07 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 8 steps, 3 rounds; FreeSurfer 39.45 s, port **35.27 s** (each step 2.29 to 18.80 s against 2.58 to 19.89 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 8 threads: 8 steps, 3 rounds; FreeSurfer 39.15 s, port **34.41 s** (each step 2.14 to 18.48 s against 2.64 to 19.91 s; the port faster in every step: yes; exit statuses as recorded: yes).
