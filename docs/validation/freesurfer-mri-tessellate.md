# Validation: FreeSurfer's `mri_tessellate` (replica)

Status `experimental`. Generated 2026-12-16 on Linux x86_64 from commit `0e01743fb488` with `validation/probes/fs-tessellate/record.py` (queue item 3.4-13; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mri_tessellate/) on larmorx-freesurfer-deform (src/tess.rs: MRIStessellate) and larmorx-freesurfer-surf (MRISwrite), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_tessellate ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_tessellate) and its recon-all runs' recorded mri_tessellate steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's two calls in both streams (`../mri/filled-pretess255.mgz 255 ../surf/lh.orig.nofix` and the same with `127` and `rh.`) replayed by the replay tool on each recorded run (the written surfaces compared, FreeSurfer's provenance aside: the surface's command-line tag), one thread:

- `reproduce`: 24 steps of 12 runs, **24 reproduced**, 0 not; 4.8 s in all (recorded 16.7 s, FreeSurfer at 4 threads).
- `fix`: 24 steps of 12 runs, **24 reproduced**, 0 not; 4.8 s in all (recorded 16.7 s, FreeSurfer at 4 threads).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_tessellate_golden.rs`: 22 cases on 32^3 volumes made with integer arithmetic (written by the example `fs_tessellate_golden`: recon-all's two calls, the label from the output's name, `-a`, `-n`, `-h` on hippocampal labels, a `float` input changed to bytes, `-new` (the library's tessellation), a label without voxels, the vertex limit reached and a negative one (FS-174), `-seed` then an unknown option, a label that is not a number (FS-1339), a name starting with `h.` (FS-1338) and one without a hemisphere, a missing input, an output into a missing folder, no arguments, `-u`, `-maxv` without its value (FS-1337), `--VERSION`), on every platform: `reproduce` `3de8f49cd25b756239aec83110db61adcaf293cbe9974c3f76de25f846012b36`; the official program's value on the same inputs (`prog.py --golden`): `3de8f49cd25b756239aec83110db61adcaf293cbe9974c3f76de25f846012b36` (the same); the default `11f90ffb410e9c3cac1017b364673d13dfabd67de9872d9593789ae29d72aa08`.

## Cases the golden test cannot hold

`validation/probes/fs-tessellate/prog.py --extra`: the official program and the port (`reproduce`) side by side; exit status, both streams (masked as the golden test masks them) and each output's digest compared:

- `longname`: SAME (exit 134 official, 134 port).
- `bigslice`: SAME (exit 0 official, 0 port).
- `fsgii`: SAME (exit 0 official, 0 port).
- `nonew`: SAME (exit 0 official, 0 port).

## Memory

`tests/parity/test_memory_peak.py::test_mri_tessellate_replica_needs_no_more_memory_than_freesurfer` (recon-all's two calls on ds000005 sub-01's classic `filled.mgz`, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_tessellate lh (reproduce): 27.2 MiB, FreeSurfer 34.0 MiB.
- mri_tessellate lh (fix): 26.8 MiB, FreeSurfer 34.0 MiB.
- mri_tessellate rh (reproduce): 26.5 MiB, FreeSurfer 34.0 MiB.
- mri_tessellate rh (fix): 26.8 MiB, FreeSurfer 34.0 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: the recorded steps of four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (FreeSurfer's `mri_tessellate` has no threads of its own; its `OMP_NUM_THREADS` and the port's `--n-threads` set alike), each step's median over the rounds, summed. Beside the timings: track D's relay 66 (fs.surf, its builds and timings) and the spec writer's relay 34 ran on the machine (timings 2026-12-16 09:08-09:09, the build of 8f6dc9f5, whose mri_tessellate is 0e01743f's).

- 1 thread: 8 steps, 5 rounds; FreeSurfer 4.99 s, port **1.81 s** (each step 0.21 to 0.24 s against 0.60 to 0.66 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 4 threads: 8 steps, 5 rounds; FreeSurfer 4.53 s, port **1.78 s** (each step 0.21 to 0.23 s against 0.55 to 0.58 s; the port faster in every step: yes; exit statuses as recorded: yes).
- 8 threads: 8 steps, 5 rounds; FreeSurfer 4.41 s, port **1.75 s** (each step 0.22 to 0.22 s against 0.54 to 0.56 s; the port faster in every step: yes; exit statuses as recorded: yes).
