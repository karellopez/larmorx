# Validation: FreeSurfer's `mris_defects_pointset` (replica)

Status `experimental`. Generated 2026-12-16 on Linux x86_64 from commit `fa79c9465b39` with `validation/probes/fs-defects-pointset/record.py` (queue item 3.4-30; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_defects_pointset/) on larmorx-freesurfer-surf (MRISread, MRISlabel2Mask) and larmorx-freesurfer-io (MRIread, LabelRead, the point-set writers), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_defects_pointset ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_defects_pointset) and the point sets its recon-all runs recorded (oracles/freesurfer-8.2.0/runs/, surf/?h.defects.pointset).

## The recorded calls

recon-all runs the program only inside `defect2seg --s <subject> --cortex` (`-s surf/<hemi>.orig.nofix -d surf/<hemi>.defect_labels -o surf/<hemi>.defects.pointset --label label/<hemi>.nofix.cortex.label`). `validation/probes/fs-defects-pointset/prog.py --real`: that call on each recorded run's own files, both hemispheres, the official program against the port with `reproduce` and with the default (exit status, both streams with the `#VMPC#` peak masked, the point set byte for byte), one thread; on three runs also without `--label` and with `-c`:

- 36 calls on 12 runs (control, nolabel, recorded): **36 the same** in both modes.
- The official point set equal to the run's recorded `surf/<hemi>.defects.pointset`: 24 of 24.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_defects_pointset_golden.rs`: 20 cases on inputs made with integer arithmetic (written by the example `fs_defects_pointset_golden`: `mris_extract_main_component`'s tessellated 32^3 volume with a valid geometry and its 13-vertex triangle surface without one; float, int and curvature overlays with defects 1, 2 and 4, numbers between 0 and 1 with and without whole defects (FS-1398), NaN from its bits, 3e9, -5, 2.5, -0.5 (FS-17); a label, a label beyond the surface (FS-1399), an output in a missing folder (FS-1400), `-c` and `--control`, a short overlay, missing surface, overlay and label, no argument, `-h`, a missing `-o`, an unknown option, `--version`, a geometry with voxel size 0), on every platform at 1 and 4 threads: `reproduce` `33870d86dfe88e984862f1946dfaac192dd470b27a0d028fc1a55d5319f37401`; the official program's value on the same inputs (`prog.py --golden`): `33870d86dfe88e984862f1946dfaac192dd470b27a0d028fc1a55d5319f37401` (the same); the default `e5ea10a093061d37c35345a8c4ea6ea37e9ee0e22d3a289d5c0336a70f1b69c7`.

## The case the golden test cannot hold

`prog.py --extra`: a defect number of 16,777,220 on the 13-vertex surface (FS-1398: FreeSurfer's `float` minus 1 rounds back up, the vertex is placed past its list of 16,777,220 defects):

- official: exit 0, 3 points.
- reproduce: exit 0, 3 points.
- fix: exit 0, 4 points.

## Memory

`tests/parity/test_memory_peak.py::test_mris_defects_pointset_replica_needs_no_more_memory_than_freesurfer` (`defect2seg`'s two calls on ds000005 sub-01's classic files, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- lh (reproduce): 158.3 MiB, FreeSurfer 142.0 MiB.
- lh (fix): 157.5 MiB, FreeSurfer 142.0 MiB.
- rh (reproduce): 156.9 MiB, FreeSurfer 141.0 MiB.
- rh (fix): 156.6 MiB, FreeSurfer 141.0 MiB.

## Speed

`prog.py --time`: the recorded call on four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: track A's relay 71 (mri_ca_register's timings, at about six threads during these rounds), the spec writer's relay 35 (its probe batches) and this relay's notes; the timings from 2026-12-16 14:48:15 to 14:49:53, from the build of fa79c946. The port is slower at every count: its surface read (fs.surf's MRISread) takes 0.31 s of the call's 0.35 s at one thread, FreeSurfer's whole program 0.34 s (the example fs_defects_pointset_phases).

- 1 thread: 8 calls, 5 rounds; FreeSurfer 3.77 s, port **3.95 s** (each call 0.450 to 0.546 s against 0.438 to 0.534 s; the port faster in every call: no; exit statuses 0: yes).
- 4 threads: 8 calls, 5 rounds; FreeSurfer 2.98 s, port **3.29 s** (each call 0.371 to 0.499 s against 0.340 to 0.445 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 8 calls, 5 rounds; FreeSurfer 2.87 s, port **3.01 s** (each call 0.341 to 0.439 s against 0.329 to 0.392 s; the port faster in every call: no; exit statuses 0: yes).

## Defects

FS-1398 (a number between 0 and 1, and one whose `float` minus 1 rounds up, placed in another defect than its count says), FS-1399 (a label beyond the surface: FreeSurfer crashes), FS-1400 (an unwritten point set ends with status 0); FS-17 for values beyond `int`. Each corrected by default, FreeSurfer's behaviour with `reproduce` (`docs/findings/freesurfer-mris-defects-pointset.md`, closed to clean-room implementers; the behaviour in `specs/mris_defects_pointset.md` §7).
