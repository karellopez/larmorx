# Validation: FreeSurfer's `mri_nu_correct.mni` (replica)

Status `experimental`. Generated 2026-12-10 on Linux x86_64 from commit `c9343722a7b8` with `validation/probes/fs-scripts/record_nu.py` (queue item 3.2-23).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_nu_correct/, src/script.rs), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_nu_correct.mni ...`).
- **Reference:** FreeSurfer 8.2.0's official script ($FREESURFER_HOME/bin/mri_nu_correct.mni, /bin/tcsh 6.21.00, GNU coreutils 8.32, GNU bc 1.07.1; MNI's nu_correct not on the PATH).

## recon-all's recorded steps

The 18 mri_nu_correct.mni steps of the recordings (the six heads; classic: `--no-rescale ... --ants-n4 --n 1 --proto-iters 1000 --distance 50` and the `--uchar` call; v8: the `--uchar` call), one thread (`replay.sh`, `STEPS=mri_nu_correct.mni` and, classic, `mri_nu_correct.mni:2`): the subject rebuilt before the step, the step run, `orig_nu.mgz` or `nu.mgz` and the log compared, FreeSurfer's provenance and the log's machine lines aside:

- `reproduce`: {'reproduced; a log differs': 18}.
- `fix`: {'differs': 6, 'reproduced; a log differs': 12}.

The default's differences are the last bits of AntsN4BiasFieldCorrectionFs's correctly rounded C library functions on two heads (ds000005, ds000228; `docs/findings/freesurfer-ants-n4.md` §7).

## The script against the official one

`validation/probes/fs-scripts/check.py` (mri_nu_correct.mni's cases of `crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_scripts/cases.rs`: every option, message and failure, the environment's variables, recon-all's calls, MNI's N3 path with nu_correct missing, NaN, zero and 4D inputs, bc's line length; 32^3 volumes, two cases conformed to 256^3): status, both streams, the log and every file written. 85 cases: `reproduce` {'identical': 81, 'unmodelled': 4}; the default {'fix-identical': 74, 'fix-explained': 7, 'fix-unmodelled': 4}. Not reproduced: FreeSurfer's N4 on several threads (its result depends on the thread count, FS-1332), `--debug`'s trace, and N4's two streams' order in the log for an input holding NaNs (the port writes N4's standard output at its end).

Recorded: `tests/fs_nucorrect_official.rs` (every case but the heavy ones `4b2e7476...`, a debug build's quick set with recon-all's call `cb3f412a...`).

## Speed at equal thread counts

`validation/probes/fs-speed/time_steps.py` on ds000005's three recorded calls (classic two, v8 one), FreeSurfer's script and the port alternately, medians of the rounds (FreeSurfer's script runs its N4 on one thread at every count; the port's N4 on the run's threads with the one-thread answer):

- 1 thread(s), 3 steps, 3 rounds: FreeSurfer 367.4 s, the port 71.0 s.
- 4 thread(s), 3 steps, 3 rounds: FreeSurfer 366.2 s, the port 43.8 s.
- 8 thread(s), 3 steps, 3 rounds: FreeSurfer 360.0 s, the port 38.8 s.

## Memory

`tests/parity/test_memory_peak.py::test_nu_correct_replica_needs_no_more_memory_than_freesurfer` (recon-all's v8 call on ds000005; at most 10 % above FreeSurfer's peak plus 8 MiB; the same output with `reproduce`):

- reproduce: larmorx 217.9 MiB, FreeSurfer 598.5 MiB (its largest program).
- fix: larmorx 222.1 MiB, FreeSurfer 598.5 MiB (its largest program).
