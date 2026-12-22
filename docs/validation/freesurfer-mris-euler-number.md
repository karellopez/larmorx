# Validation: FreeSurfer's `mris_euler_number` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `fb3c117bfb74` with `validation/probes/fs-euler-number/record.py` (queue item 3.4-25; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_euler_number/: the program and MRISremoveTopologicalDefects) on larmorx-freesurfer-surf (MRISread, MRIScomputeEulerNumber, MRIStopologicalDefectIndex, mrisComputeTangentPlanes, mrisRemoveLink, MRISwritePatch), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_euler_number ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_euler_number) and the text its recon-all runs' logs hold for recon-all's calls (oracles/freesurfer-8.2.0/runs/).

## The recorded calls

recon-all's two calls in both streams (`mris_euler_number ../surf/lh.orig.premesh` and the same with `rh.`; they write no file, their text goes into recon-all's log) run on each recorded run's surface by the official program and the port in both modes (`validation/probes/fs-euler-number/prog.py --real`, one thread), the exit status and both streams compared, and the official text against the log's; on every third run also `-p -o holes.txt` on the same surface (the patch's and the holes file's bytes), the counts of the surface before the topology fix (`?h.orig.nofix`, with `-o`) and `-p` on it:

- 72 calls on 18 runs (12 nofix, 12 nofix-p, 12 patch, 36 recorded): **72 of 72 the same** in the official program, `reproduce` and the default (no defect is reached);
- the official text equals recon-all's log for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_euler_number_golden.rs`: 28 cases on triangle files made with exact arithmetic (written by the example `fs_euler_number_golden`: the boundaries of unit-voxel sets, two triangles per square: a 6 x 6 x 6 cube, a slab with one hole, a slab with two holes, the cube without two triangles, the cube with a spike): the counts of each, `-o` (twice), `-p` with the default threshold, `-t 0.25`, `-T 100` and `-t abc`, with `-o`; the help in its spellings, `-help`, no argument, `-o` alone, an unknown option, `-version`, `--version` alone and before a surface, a missing surface, extra arguments, `-t` without its value (FS-1516), `-o` into a missing folder with and without `-p` (FS-1517); on every platform: `reproduce` `8a2d9c18e539cddd6762a172227f41723a9d7efc2a9225f7289d817a5d3a8aeb`; the official program's value on the same inputs (`prog.py --golden`, one thread): `8a2d9c18e539cddd6762a172227f41723a9d7efc2a9225f7289d817a5d3a8aeb` (the same); case by case (`prog.py --compare`): 28 of 28 the same. The default `b8aac889ae1aefad23852145e32b6c672a23559e5ce1f787e179adf43f6d4d27`.

## Linux-only cases

`prog.py --extra`, the official program against the port in both modes:

- patch-is-a-folder: `reproduce` the same; the default differs.
- name-1018: `reproduce` the same; the default is the same.
- name-1019: `reproduce` the same; the default differs.
- name-1019-o: `reproduce` the same; the default differs.

Measured on the official program alone (the surface read's own limit, fs.surf's FS-356): a 999-byte name exits 0, a 1000-byte name exits 134 (their folders 991 and 992 bytes).

## Memory

`tests/parity/test_memory_peak.py::test_mris_euler_number_replica_needs_no_more_memory_than_freesurfer` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic surfaces and `-p` on the latter, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_euler_number ds000005 (reproduce): 139.0 MiB, FreeSurfer 134.4 MiB.
- mris_euler_number ds000005 (fix): 138.8 MiB, FreeSurfer 134.4 MiB.
- mris_euler_number ds004173 (reproduce): 136.7 MiB, FreeSurfer 133.2 MiB.
- mris_euler_number ds004173 (fix): 137.5 MiB, FreeSurfer 133.2 MiB.
- mris_euler_number ds004173-p (reproduce): 137.1 MiB, FreeSurfer 132.6 MiB.
- mris_euler_number ds004173-p (fix): 135.6 MiB, FreeSurfer 132.6 MiB.

## Speed

`prog.py --time`: recon-all's call on four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: 2026-12-22 08:36-09:01, nothing else of track C's: four other agents' relays (track A's relay 79, the spec writer's relay 38, the clean room's relay 37 with its mri_ca_register speed run at 8 and 4 threads); load 15 to 20.

- 1 thread: 8 calls, 5 rounds; FreeSurfer 4.08 s, port **3.53 s** (each call 0.395 to 0.510 s against 0.469 to 0.540 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 8 calls, 5 rounds; FreeSurfer 3.44 s, port **3.20 s** (each call 0.365 to 0.438 s against 0.385 to 0.494 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 8 calls, 5 rounds; FreeSurfer 3.31 s, port **3.13 s** (each call 0.349 to 0.461 s against 0.367 to 0.440 s; the port faster in every call: no; exit statuses 0: yes).
