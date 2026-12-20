# Validation: FreeSurfer's `mris_remesh` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `ca94f0a91646` with `validation/probes/fs-remesh/record.py` (queue item 3.4-32; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_remesh/: the program and its Remesher) on larmorx-freesurfer-surf (MRISread, MRIScomputeMetricProperties, MRISalloc, mrisAttachFaceToVertices, mrisCompleteTopology, MRIScopyMetadata, the quality statistics, MRISwrite) and larmorx-freesurfer-deform (MRISremoveIntersections), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_remesh ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_remesh) and its recon-all runs' recorded mris_remesh steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`--remesh --iters 3 --input ../surf/lh.orig.premesh --output ../surf/lh.orig` and the same with `rh.`) replayed by the replay tool on each recorded run (the written surfaces compared, FreeSurfer's provenance aside: the creation stamp), one thread:

- `reproduce`: 36 steps of 18 runs, **36 reproduced**, 0 not; 566.7 s in all (recorded 1490.9 s, FreeSurfer at 4 threads, or 1 in the one-thread runs).
- `fix`: 36 steps of 18 runs, **36 reproduced**, 0 not; 646.4 s in all (recorded 1490.9 s, FreeSurfer at 4 threads, or 1 in the one-thread runs).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_remesh_golden.rs`: 31 cases on triangle files made with exact arithmetic (written by the example `fs_remesh_golden`: the surface of a 6 x 6 x 6 cube, the cube with its top face's centre pushed through its bottom face, two such cubes overlapping, the cube with one unit square open, the cube with a vertex in no triangle): recon-all's call on the cube, the dent and the two cubes; `--remesh` with the default and with no iterations; `--nvert` below and above the vertex count, with one iteration and a target the contractions cannot reach (FS-1520), negative, with no iterations (FS-1520); `--edge-len` short, long, negative, NaN; `--desired-face-area`, negative, 0 (FS-1521); the open cube (FS-535's crash in the corners), the free vertex; to ASCII, into a missing folder (FS-1522); two targets, none, a missing input, a bad number, an unknown option, the help, no argument, a missing output, `--version`; on every platform: `reproduce` `58a649dfaf833dd28fe68898f22299b0ec2bad0ff8481154aa3d136eeb164619`; the official program's value on the same inputs (`prog.py --golden`, one thread): `58a649dfaf833dd28fe68898f22299b0ec2bad0ff8481154aa3d136eeb164619` (the same); case by case (`prog.py --compare`): 31 of 31 the same. The default `fd4fc793e2080162f928b84b99a8370f6374952558b02ae63a2829030867a812`.

## Memory

`tests/parity/test_memory_peak.py::test_mris_remesh_replica_needs_no_more_memory_than_freesurfer` (recon-all's left-hemisphere call on ds000005 sub-01's and ds004173 sub-603309's classic surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_remesh ds000005 (reproduce): 578.1 MiB, FreeSurfer 642.1 MiB.
- mris_remesh ds000005 (fix): 579.0 MiB, FreeSurfer 642.1 MiB.
- mris_remesh ds004173 (reproduce): 559.4 MiB, FreeSurfer 645.4 MiB.
- mris_remesh ds004173 (fix): 559.2 MiB, FreeSurfer 645.4 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: the recorded steps of three runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; `--n-threads` for the port), each step's median over the rounds, summed. Beside the timings: track D's relay 73 and the spec writer's relay 37 (FreeSurfer runs), the orchestrator's checks; this relay's NaN-trap tests, Windows cross-build and one profiling run in the first 10 minutes; load average 12 to 24.

- 1 thread: 6 steps, 3 rounds; FreeSurfer 216.97 s, port **102.73 s** (each step 8.82 to 41.38 s against 23.96 to 58.87 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 6 steps, 3 rounds; FreeSurfer 201.20 s, port **90.93 s** (each step 8.59 to 38.09 s against 23.44 to 63.70 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 8 threads: 6 steps, 3 rounds; FreeSurfer 175.39 s, port **79.24 s** (each step 6.74 to 36.77 s against 20.19 to 55.50 s; the port faster in every step: yes; exit statuses as recorded: yes).
