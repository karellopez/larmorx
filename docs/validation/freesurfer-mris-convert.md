# Validation: FreeSurfer's `mris_convert` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `416a3dba00b9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-22; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_convert/: the program) on larmorx-freesurfer-surf (the surface readers and writers, overlay, upsample, surfvol, look), larmorx-freesurfer-io and larmorx-freesurfer-volume, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_convert ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_convert) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded calls, official against the port

The recorded call on every recorded run (and a surface and an overlay as GIFTI, as sMRIPrep asks for them, on every run; the surface in scanner coordinates, in text, its areas, an annotation as GIFTI and two overlays in one file on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 168 calls on 18 runs (12 annotation, 12 area, 36 gifti, 12 merged, 36 overlay, 12 scanner, 12 text, 36 volume): **168 of 168 the same** in the official program and `reproduce`; the default the same in 168;
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_convert_golden.rs`: 157 cases on a subject whose surfaces are the boundary of a ball of unit voxels moved to a sphere, with a volume geometry, overlays, an annotation, labels, patches in text and binary, GIFTI files in text, paint files: every format, every option, the failures; on every platform: `reproduce` `9a5fe0c8379778135a3e330fa7521b968c1a1f6976c1599cf8e424e03a85da7e`; the official program's value on the same inputs (one thread): `9a5fe0c8379778135a3e330fa7521b968c1a1f6976c1599cf8e424e03a85da7e` (the same); case by case: 157 of 157 the same. The default (with the cases FreeSurfer cannot be compared on) `36e2dc6921ac6030bf50e0d111e72084e38296240947fa28fe73b7baadc49c6d`. These values are of 2026-12-25: a case more, statistics overlays (FS-394, FS-2145); nothing else of this record changes with it.

## Linux-only cases

The official program against the port in both modes:

- missing-volume: `reproduce` the same; the default differs.
- missing-annotation: `reproduce` the same; the default is the same.
- missing-label: `reproduce` the same; the default differs.
- missing-overlay-volume: `reproduce` the same; the default differs.
- missing-geometry: `reproduce` the same; the default differs.
- split-without-a-surface: `reproduce` the same; the default differs.
- long-patch: `reproduce` the same; the default differs.
- one-line-to-paint: `reproduce` the same; the default differs.
- angle-without-geometry: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (`vertexvol`'s call on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_convert ds000005 (reproduce): 210.8 MiB, FreeSurfer 274.6 MiB.
- mris_convert ds000005 (fix): 210.3 MiB, FreeSurfer 274.6 MiB.
- mris_convert ds004173 (reproduce): 202.6 MiB, FreeSurfer 274.6 MiB.
- mris_convert ds004173 (fix): 202.9 MiB, FreeSurfer 274.6 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own gates (a first estimate; the final figures on a quiet machine); machine load 45.54 to 48.77 (3 rounds).

- 1 thread: 12 calls, 3 rounds; FreeSurfer 22.32 s, port **11.33 s** (each call 0.488 to 1.385 s against 1.205 to 2.783 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 12 calls, 3 rounds; FreeSurfer 27.27 s, port **13.85 s** (each call 0.529 to 1.659 s against 1.251 to 3.794 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 12 calls, 3 rounds; FreeSurfer 17.47 s, port **9.33 s** (each call 0.414 to 1.140 s against 0.829 to 2.177 s; the port faster in every call: yes; exit statuses 0: yes).
