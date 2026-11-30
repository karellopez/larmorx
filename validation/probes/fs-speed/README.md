# fs-speed: the timings and profiles behind track A's speed relay (relay 60)

**Closed to FreeSurfer clean-room implementers** (it runs the replica and names FreeSurfer's
functions).

What it shows: the wall time of FreeSurfer 8.2.0's programs and the replica on the recorded heads,
one call at a time, and where the replica spends its time (a sampling profile through `gdb`: the
machine does not allow `perf`). The findings: `validation/probes/fs-surfio/README.md` ("Measured
2026-11-30"), `docs/findings/freesurfer-mri-label2vol.md`
("Threads"), `docs/findings/freesurfer-convert.md` ("Speed"), `docs/findings/freesurfer-mri-vol2vol.md`
(§5) and `docs/findings/freesurfer-mri-concat.md` ("Speed and memory"). The outputs' identity is the
hash tests' and the real-call probes' (`validation/probes/fs-surfio/real.py --mki`,
`validation/probes/fs-label2vol/real.py --threads N`); `cmp_outputs.py` checks the timed calls'.

Every script runs inside a memory box (`scripts/orchestration/boxed.sh`), one timing at a time on a
quiet machine; none sets a diagnostic level above 0 on an official program. In a worktree set
`LARMORX_WORKSPACE` to the workspace.

- `time_calls.sh <larmorx-freesurfer> <rounds> <name filter> <work>`: `mri_convert` (the conform step,
  a NIfTI), `mri_vol2vol` (the vsinus prior through its `.lta`, nearest, trilinear, cubic) and
  `mri_concat` (four frames, mean, standard deviation, `--mul`, the dura sum) on ds000005, FreeSurfer
  and the port in both modes alternately.
- `cmp_outputs.py <work>`: those calls' outputs against FreeSurfer's (an MGH volume's header and
  voxels, a NIfTI's header but `vox_offset` and voxels).
- `time_aseg_threads.sh <larmorx-freesurfer> <rounds> <work>`: `mri_label2vol --new-aseg2vol --ttype
  --resmm 0.5` at 1 and 8 threads (FreeSurfer's `OMP_NUM_THREADS`, the port's `--n-threads`).
- `surf_cases.sh <fs_surfio_probe> <cases> <first> <last> <work>`: each line of an fs-surfio case file
  alone, FreeSurfer's `fssurfio` and the port's probe; `flr dvs <surface> 0 0000000000000000` lines
  time a surface's read.
- `sample.sh [--fork] <work> <program> [arguments]`: the profile (16 frames every 10 ms into
  `<work>/gdb.out`; `--fork` follows the program's first child, as FreeSurfer's probes run each case);
  `incl.py <work>/gdb.out` the functions' inclusive shares, `lines.py <work>/gdb.out <path part>
  [<function>]` the lines of a build with line tables (`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`
  and its own `CARGO_TARGET_DIR`).

Relay 60 (2026-11-30, one thread unless said): `real.py --mki` FreeSurfer 80.1 s, the port 90.1 s
before and 84.4 s after (the reads: `MRISread` of ds000005's left pial 0.61 -> 0.51 s by the port's
example `fs_read_timing`, FreeSurfer's read and empty dilation 0.43 s); `--new-aseg2vol` 2.5 s on one
thread and 0.84 s on eight (FreeSurfer 2.6 s on both); `mri_convert --conform` 3.3 -> 1.65 s
(FreeSurfer 1.17 s).

    scripts/orchestration/boxed.sh 16 validation/probes/fs-speed/time_calls.sh crates-freesurfer/target/release/larmorx-freesurfer 2 . <work>
    python3 validation/probes/fs-speed/cmp_outputs.py <work>
    scripts/orchestration/boxed.sh 8 validation/probes/fs-speed/sample.sh <work> crates-freesurfer/target/release/larmorx-freesurfer --n-threads 1 freesurfer mri_convert <in> <out> --conform

Relay 60 of track D (the timings and profiles behind `docs/findings/freesurfer-mri-normalize.md`
§4, `freesurfer-filter.md` §19, `freesurfer-mri-segment.md`, `freesurfer-mri-make-uchar.md` §4 and
`freesurfer-mri-concat.md`; the same thread count on both sides, `OMP_NUM_THREADS` and larmorx's
`--n-threads`):

- `build_symbols.sh [<workspace>] <folder>/<file>.cpp...`: FreeSurfer's programs from the pinned
  tag, built against the unit oracle as `validation/probes/fs-normalize/build.sh` builds its probe,
  with their function names kept (the official binaries are stripped), into
  `<workspace>/oracles/freesurfer-8.2.0-probes/fs-speed/` with a `BUILD_INFO.txt`: `sample.sh` of
  them shows FreeSurfer's own functions (`mri_segment`'s output equal to the official program's,
  provenance aside).
- `nan_threads.sh <larmorx-freesurfer> <work>`: FS-1304, the reader's `NaN found at voxel` line at
  1, 2, 4 and 8 OpenMP threads (FreeSurfer) and at 1 and 8 (the port).

    validation/probes/fs-speed/build_symbols.sh <workspace> mri_segment/mri_segment.cpp mri_convert/mri_make_uchar.cpp mri_concat/mri_concat.cpp
    scripts/orchestration/boxed.sh 4 validation/probes/fs-speed/nan_threads.sh crates-freesurfer/target/release/larmorx-freesurfer <work>
