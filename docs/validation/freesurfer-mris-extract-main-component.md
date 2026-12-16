# Validation: FreeSurfer's `mris_extract_main_component` (replica)

Status `experimental`. Generated 2026-12-16 on Linux x86_64 from commit `a4055efe6dd5` with `validation/probes/fs-extract-main/record.py` (queue item 3.4-14; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_extract_main_component/) on larmorx-freesurfer-deform (src/extract.rs: MRISextractMainComponent, MRISextractMarkedVertices) and larmorx-freesurfer-surf (MRISread, MRISwrite), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_extract_main_component ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_extract_main_component) and its recon-all runs' recorded mris_extract_main_component steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`../surf/lh.orig.nofix ../surf/lh.orig.nofix`, in place, and the same with `rh.`) replayed by the replay tool on each recorded run (the written surfaces compared, FreeSurfer's provenance aside: the triangle file's `created by` line), one thread:

- `reproduce`: 24 steps of 12 runs, **24 reproduced**, 0 not; 10.6 s in all (recorded 18.3 s, FreeSurfer at 4 threads).
- `fix`: 24 steps of 12 runs, **24 reproduced**, 0 not; 10.4 s in all (recorded 18.3 s, FreeSurfer at 4 threads).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_extract_main_component_golden.rs`: 16 cases on surfaces made with integer arithmetic (written by the example `fs_extract_main_golden`: the tessellations of a 32^3 volume holding seven separate pieces (two balls, a 2^3 cube, a lone voxel, two voxels meeting at an edge, two at a corner, a ring) and of one ball, in tkregister and in scanner space, and a triangle file of a lone vertex, two tetrahedra and a strip (a tie); the ASCII, GIFTI, STL and VTK outputs, recon-all's call in place, the help with no argument and with one, a missing input, a volume as the input, an output into a missing folder as a triangle file and as STL (FS-1396), an argument more), on every platform: `reproduce` `cb3f975b9821be37207927c414c8d6e572de6be253efdc387ecdcdf2bf1081fc`; the official program's value on the same inputs (`prog.py --golden`): `cb3f975b9821be37207927c414c8d6e572de6be253efdc387ecdcdf2bf1081fc` (the same); the default `aef56a723390b1e5749246040cea15eca3cffd2e2f6b21ce21d454397d45baa8`.

## Cases the golden test cannot hold

`validation/probes/fs-extract-main/prog.py --extra`: the official program and the port (`reproduce`) side by side; exit status, both streams and each output's digest compared (`many`: 32,769 tetrahedra, then an octahedron, FS-1397; `nan`: a coordinate that is a NaN, built from its bits; `longname`: an output name of 1,100 bytes; `fsgii`: `FS_GII=.gii`):

- `many`: SAME (exit 0 official, 0 port; 32789 lines of standard error and output).
- `nan`: SAME (exit 251 official, 251 port; 2 lines of standard error and output).
- `longname`: SAME (exit 134 official, 134 port; 13 lines of standard error and output).
- `fsgii`: SAME (exit 0 official, 0 port; 17 lines of standard error and output).
- `many` with the default (FS-1397 corrected): exit 0, outputs differ; 32778 lines; 32770 components have been found | keeping component #32770 with 6 vertices.

## Memory

`tests/parity/test_memory_peak.py::test_mris_extract_main_component_replica_needs_no_more_memory_than_freesurfer` (recon-all's two calls on ds000005 sub-01's classic surfaces as `mri_tessellate` wrote them, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_extract_main_component lh (reproduce): 156.7 MiB, FreeSurfer 231.6 MiB.
- mris_extract_main_component lh (fix): 156.1 MiB, FreeSurfer 231.6 MiB.
- mris_extract_main_component rh (reproduce): 154.8 MiB, FreeSurfer 229.0 MiB.
- mris_extract_main_component rh (fix): 155.0 MiB, FreeSurfer 229.0 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: the recorded steps of four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each step's median over the rounds, summed. Beside the timings: track A's relay 71 (mri_ca_register's one-thread timing, one thread busy throughout), the spec writer's relay 35 (specs) and this relay's own reading of FreeSurfer's source; the timings from 2026-12-16 14:22:03 to 14:23:54 (the files' times), within the run that also replayed the steps, from the build of a4055efe (batch 155, with track D's surface-read work).

- 1 thread: 8 steps, 5 rounds; FreeSurfer 4.13 s, port **3.28 s** (each step 0.38 to 0.46 s against 0.46 to 0.58 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 8 steps, 5 rounds; FreeSurfer 3.70 s, port **2.76 s** (each step 0.32 to 0.38 s against 0.40 to 0.50 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 8 threads: 8 steps, 5 rounds; FreeSurfer 3.40 s, port **2.72 s** (each step 0.32 to 0.37 s against 0.38 to 0.47 s; the port faster in every step: yes; exit statuses as recorded: yes).
