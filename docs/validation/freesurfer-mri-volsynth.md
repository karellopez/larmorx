# Validation: FreeSurfer's `mri_volsynth` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `f2b7b33b5437` with `validation/probes/fs-cortex/record.py` (queue item none: `fscalc` runs it; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_volsynth/: the program) on larmorx-freesurfer-volume (synth: the random fields, the shapes), larmorx-freesurfer-filter (fft: the Fourier smoothing; gauss: the smoothing in space) and larmorx_core::ranlux (the clean room of the random numbers and distributions FreeSurfer takes from GSL), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_volsynth ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_volsynth) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded calls, official against the port

No recorded step runs it. On every classic and v8 run's `orig.mgz` as the template: a constant and smoothed Gaussian noise, an overlay of numbers on the left surface, and on every third run the voxels' numbers, smoothed chi-squared noise rescaled and an F-ratio in shorts, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 54 calls on 12 runs (6 F-ratio, 6 chi2, 12 constant, 12 curv, 6 indices, 12 noise): **54 of 54 the same** in the official program and `reproduce`; the default the same in 54;
- no recorded step runs it alone: there is no file of the runs to compare with.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_volsynth_golden.rs`: 317 cases on volumes and a small surface: every distribution with its parameters, every shape, the smoothing in space and by the Fourier transform, rescaling, masks, precisions, the options together, the usage, the failures; on every platform: `reproduce` `b7bb4c518ec0e8a18d8562080bc63b3736b743c1504efbd48aae06198af24a0f`; the official program's value on the same inputs (one thread): `b7bb4c518ec0e8a18d8562080bc63b3736b743c1504efbd48aae06198af24a0f` (the same); case by case: 317 of 317 the same. The default (with the cases FreeSurfer cannot be compared on) `a1ddd3631a1292b9e455f62d3bf63fecd5bf35af4feda6f233047ffce57c38c8`.

## Linux-only cases

The official program against the port in both modes:

- missing-template: `reproduce` the same; the default differs.
- missing-mask: `reproduce` the same; the default differs.
- missing-residuals: `reproduce` the same; the default differs.
- long-names: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (smoothed noise on ds000005 sub-01's and ds004173 sub-603309's `orig.mgz`, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_volsynth ds000005 (reproduce): 77.5 MiB, FreeSurfer 70.6 MiB.
- mri_volsynth ds000005 (fix): 77.5 MiB, FreeSurfer 70.6 MiB.
- mri_volsynth ds004173 (reproduce): 77.2 MiB, FreeSurfer 70.4 MiB.
- mri_volsynth ds004173 (fix): 77.5 MiB, FreeSurfer 70.4 MiB.

## Speed

The calls above on some runs, FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose smoothing has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: up to 40 jobs of other work (a first estimate; load 34 to 39 on 32 threads).

- 1 thread: 6 calls, 3 rounds; FreeSurfer 64.10 s, port **15.27 s** (each call 0.474 to 6.979 s against 0.487 to 25.902 s; the port faster in every call: no; exit statuses 0: yes).
- 4 threads: 6 calls, 3 rounds; FreeSurfer 49.39 s, port **15.49 s** (each call 0.462 to 7.035 s against 0.520 to 24.596 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 6 calls, 3 rounds; FreeSurfer 44.76 s, port **14.90 s** (each call 0.475 to 7.182 s against 0.509 to 24.056 s; the port faster in every call: no; exit statuses 0: yes).
