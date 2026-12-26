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
- `time_ca_normalize.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work>`: `mri_ca_normalize`'s recorded
  call on one head, FreeSurfer and the port (`reproduce`) alternately at each thread count, the outputs compared
  (track D's relay 62; `XFORM=talairach.m3z`: the head's nonlinear morph in place of `talairach.lta`, relay 64).
- `time_surf_read_threads.sh <fs_surfio_probe> <rounds> <threads...> -- <head> <work>`: a surface read
  (`flr dvs <surface> 0 0000000000000000`) of the head's four white and pial surfaces, FreeSurfer's `fssurfio`
  (`OMP_NUM_THREADS`) and the port's probe (`FS_SURFIO_PROBE_THREADS`) alternately at each thread count, the outputs
  compared (relay 64 of track D: `validation/probes/fs-surfio/README.md`, "Measured 2026-12-15").
- `read_bench.cpp` and `build_read_bench.sh [<workspace>]` (relay 65 of track D): the surface read's stage bench,
  FreeSurfer's side of the port's example `fs_read_timing`: `read_bench <surface> [rounds] [stages]`
  (`OMP_NUM_THREADS`) prints the median seconds of the triangle file's read, `MRISreadOverAlloc`, `MRISread`, then
  on the read surface `MRIScomputeMetricProperties`, `MRIScomputeNormals` and `mrisComputeVertexDistances`
  (`stages`: a comma-separated choice of `mp`, `normals`, `dist`, the reads then timed once, for a profile of one
  stage), each surface freed after its clock stops, the FNV-1a digests, and where the vertices' lists lie in
  memory (`locality:`, the same line as the port's). Built with the unit oracle's compiler, flags and libraries
  and fs-surfio's `io_statics.o` into `<workspace>/oracles/freesurfer-8.2.0-probes/fs-speed/read_bench`.
  Relay 66 of track D added the stages `load` (`MRISMP_load`), `nbhd` (`MRISsetNeighborhoodSizeAndDist(3)` and
  `MRISresetNeighborhoodSize(1)` on a surface read by `MRISreadOverAlloc` outside the clock) and `sff`
  (`mris_smooth`'s calls: `MRIScomputeSecondFundamentalForm` at 2 hops, `MRISaverageCurvatures(10)`,
  `MRISaverageVertexPositions(10)`), six decimals, and digests that hash `vtotal` entries of each list on both
  sides (the port's hashed its whole lists before): the two sides' digests now compare.
- `read_stages.py <surface> <fs_read_timing> <runs> <threads,...> [rounds]` (relay 65 of track D): both stage
  benches alternately, `runs` times per thread count; each stage's median of the runs' medians on both sides and
  the port's digests (the same in every run, or `DIFFER`), and whether FreeSurfer's are the same (relay 66: the
  same on ds000005's `lh.white` for every stage). Inside a memory box.
- `time_vol2vol_threads.sh <rounds> <threads list> <name filter> <work> <label=larmorx-freesurfer>...`: FreeSurfer's
  `mri_vol2vol` (`OMP_NUM_THREADS`) and the port's builds (`--n-threads`, `fix`) alternately on ds000005's v8
  volumes at each thread count (the vsinus prior, nearest, trilinear, cubic, sinc with a half-width of 3 on the
  aligned and the oblique transform), the medians per call, side and count, and each output's header and voxels
  against FreeSurfer's (relay 62 of track C: `docs/findings/freesurfer-mri-vol2vol.md` §7).
- `time_ca_register.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work> [<options>]`: `mri_ca_register`'s
  recorded call (recon-all's, the classic stream) with the options given first (`-levels 1 -n 1`: a short
  schedule) on one recorded head, FreeSurfer and the port (reproduce; `LX_UPSTREAM_DEFECTS=fix` for the default
  mode, relay 72) alternately at each thread count, with the morph and the label intensities compared (track A's
  relay 69). `VENTRICLES=-bigventricles` replaces the call's `-nobigventricles` (relay 76).
- `step_folder.py <run> <step> <dest> <threads>`: one recorded step's folder rebuilt with a `run.sh` (the
  step's environment and folder; `run.sh fs` runs FreeSurfer's program, `run.sh port <bin>` the port) to profile
  either side with `sample.sh` (relay 61 of track C).
- `gsample.sh <work> <program> [arguments]`: a profile of where a long run waits on one thread: gdb runs the
  program and the outer loop stops it once a second (`PERIOD`), recording the program's CPU seconds
  (`<work>/cpu.tsv`) and, at each stop, the live thread count and the main thread's 14 frames (`<work>/gdb.out`);
  `gscat.py <work>` the samples per mri_ca_register function (one live thread or more), `gsan.py <work> [depth]
  [min]` per stack key; `cpumon.py <tsv> <out> -- <command>` the CPU seconds and threads every 0.5 s without gdb
  (track A's relay 70: recon-all's whole `mri_ca_register` call, 20 minutes, 1,200 samples). Inside a memory box.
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

Relay 61 of track A (the user's rule of 2026-11-30: every figure at the same thread count on both
sides; `docs/findings/freesurfer-io.md` Part 43, `freesurfer-convert.md` "At equal thread counts",
`freesurfer-mri-label2vol.md` "Threads", `validation/probes/fs-surfio/README.md` "Measured
2026-12-08"):

- `time_steps.py --bin <larmorx-freesurfer> --steps <step>... [--runs <run>...] [--threads 1 4 8]
  [--rounds 2] [--mode reproduce] --work <work> --json <file>`: recorded recon-all steps (the replay
  tool's step names, `mri_convert mri_convert:2`), each subject directory rebuilt once at the thread
  count, then FreeSurfer's program (its launcher, uncached) and the port alternately; the faster round
  of each and the totals per thread count. mri_convert's 24 steps: FreeSurfer 35.1 / 34.4 / 34.3 s, the
  port 39.2 / 39.0 / 39.0 s at 1 / 4 / 8 threads.
- `sample.sh` waits `SAMPLE_START` seconds (default 0.6) before its first interrupt: GDB 12.1 ended
  with an internal error when the first came at 0.2 s.

    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-speed/time_steps.py --bin crates-freesurfer/target/release/larmorx-freesurfer --steps mri_convert mri_convert:2 --work <work> --json <work>/times.json

    validation/probes/fs-speed/build_symbols.sh <workspace> mri_segment/mri_segment.cpp mri_convert/mri_make_uchar.cpp mri_concat/mri_concat.cpp
    scripts/orchestration/boxed.sh 4 validation/probes/fs-speed/nan_threads.sh crates-freesurfer/target/release/larmorx-freesurfer <work>

Relay 61 of track D (the thread rule in track D's programs; `docs/findings/freesurfer-mri-binarize.md`
§5, `freesurfer-mri-edit-wm-with-aseg.md` §5, `freesurfer-mri-normalize.md` §5,
`freesurfer-mri-segment.md`, `freesurfer-mri-segstats.md` §2-3, `freesurfer-filter.md` §20):

- `time_threads.py --bin <larmorx-freesurfer> --program <name> --call '<arguments>'... [--run <run>]
  [--threads 1 4 8] [--rounds 3] [--mode reproduce] --work <work> --json <file>`: a program's real
  calls on a recorded head (`{m}` its `mri` folder, `@x` a copy of `mri/x` in the call's folder),
  FreeSurfer (`OMP_NUM_THREADS=n`, uncached) and the port (`--n-threads n`) alternately, each in its
  own folder; the best round per call and the totals per thread count. `mri_binarize`'s nine
  `real.py` calls on ds000005 classic: FreeSurfer 8.34 / 5.60 / 5.51 s, the port 4.09 / 2.99 / 2.80 s
  at 1 / 4 / 8 threads (7.36 s at one thread before the relay).
- `probe_threads.py --probe <open probe folder> --program <name> --bin <larmorx-freesurfer> [--seed
  1] [--threads 1 2 3 5 8] --out <folder> [--reuse] [-- <the probe's options>]`: an open probe run
  with the port on each thread count; every case's row must be the first count's (a counted case's
  on the port's side only). `mri_binarize` (133 cases), `mri_edit_wm_with_aseg` (100 with
  `--heads`), `mri_segstats` (145): the same rows on 1, 2, 3, 5 and 8 threads.
- `time_steps.py --table <times.json>...`: such files as a table, a line per step (`time-slowest-r82.json`: the slowest programs of a head,
  relay 82 of track D, one round beside other work; the first tries of steps 85 and 102 are no timings: FreeSurfer's program ended with status -6, the work folder's name too long).
- `arenas.sh "<functions>" <stops> <larmorx-freesurfer> <arguments...>`: what the C library's allocator holds, arena by arena, at a
  function's calls: the holes long-lived lists leave (relay 82 of track D, `docs/findings/freesurfer-mris-sphere.md` §12).
- `time_steps.py --base <larmorx-freesurfer>`: a second port binary (the build before a change) in
  the same rounds. `mri_normalize`'s brain call (step 18 of ds000005 classic): FreeSurfer 71.4 /
  56.5 s, the port 33.6 -> 28.0 / 32.8 -> 26.8 s at 1 / 8 threads.
- `old_new_steps.py <old> <new> <scratch folder> --programs <names> --runs <runs>`: two builds of the
  port on the recorded steps of some programs, both modes, 1, 4 and 8 threads: what they write byte
  for byte, the seconds of each (track F relay 6: the smoothings, `docs/findings/freesurfer-filter.md`
  §21: 15 steps of two heads, 0 different).

    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-speed/time_threads.py --bin crates-freesurfer/target/release/larmorx-freesurfer --program mri_binarize --call '--i {m}/aseg.mgz --match 251 --o ccbin.mgh' --work <work> --json <work>/t.json
    scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-speed/probe_threads.py --probe freesurfer-mri-binarize-probe --program mri_binarize --bin crates-freesurfer/target/release/larmorx-freesurfer --out <work>

## Every step of a head beside FreeSurfer's (`stream_times.py`)

`stream-times-2026-12-25.json`: the 192 steps of ds000005 sub-01's classic stream, larmorx's default mode beside FreeSurfer's programs at 4
threads, one round, on a machine other work shared (load 16 to 46): **a first estimate**, to find the programs that are slower, not a
benchmark. 191 steps are larmorx's (`talairach_avi` is not). FreeSurfer ran again on 174 of them, side by side: 60 minutes for larmorx, 83 for
FreeSurfer (mri_ca_register is most of both); for the 17 long ones its recorded seconds stand (9 minutes against 84, made at another load,
so their ratios say little). Slower than FreeSurfer in this round: `talairach_afd` (0.02 s against 0.01,
the start of the program) and one of two calls of `mri_convert` (1.00 against 0.98). The nearest to FreeSurfer's time: `seg2cc` (25.1 s
against 25.5) and `mri_ca_register` (3,168 s against 3,455). The whole table: `stream_times.py --table <file>`.
