# fs-careg: mri_ca_register's library calls, one at a time

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and follows
`mri_ca_register`'s `main()`; the open comparison of the whole program is track E's
`validation/investigations/freesurfer-mri-ca-register-compare/`).

`mri_ca_register` runs for an hour per head (3,660 s at 4 threads on ds000005's recorded call), so
its replica is checked piece by piece: each piece of the program (the morph's initialisation from
the atlas, the energies, the gradient's terms, one integration step, the renormalisation) is called
on the recorded heads' own inputs by FreeSurfer's code and by the port, and the two states are
compared bit for bit before the next piece is ported (track A relays 64 onwards).

- `fscareg.cpp` -> `<workspace>/oracles/freesurfer-8.2.0-probes/fs-careg/fscareg`
  (`build.sh [<workspace>]`, inside `scripts/orchestration/boxed.sh`; the unit oracle must be built
  first): `fscareg <input> <mask|-> <gca> <transform|-> <op> ...`. The set-up is the program's
  default path up to its first registration (the input masked by `-mask`, the atlas without its
  Gibbs priors and with unified variances, `-T`'s transform inverted, `GCAMalloc` on the prior grid,
  `GCAMinit` from the atlas); then each op in order: `hash` (per-field FNV-1a 64 hashes of the
  morph's two million nodes and one of its header), `dump <file>` (the same as a raw record per
  node, about 540 MB), `write <file>` (`GCAMwrite`), `pos <morph>` (current positions from a morph
  file), `jitter <k>` (the probe's own exact move of every node), `metric`, `orig`, `store`,
  `reset`, `maxprior`, `labels`, `energy` (the log-likelihood, Jacobian, smoothness and label
  energies' bits), `llscan` (each node's own log-likelihood energy), `sse`, `rms`,
  `smooth <sigma>`, `clear`, `tsmooth`, `tjac`, `tll`, `tlabel`, `grad`, `fots` (the time-step
  search: the step it returns and the time step after it), `level` (one level of the registration
  on the smoothed input), `register` (the whole registration), `unfold` (`GCAMremoveNegativeNodes`:
  the folds smoothed away, then the Jacobian-only descent if any are left), `lattice <s>` (every
  node's position its indices times `s`), `set` / `nudge <x> <y> <z> <px> <py> <pz>` (one node's
  position set to or moved by three numbers), `parm <name> <value>` (the
  parameters start as `main()`'s defaults; `gcam_write_grad` sets the library's global). The file's header comment lists the dump's
  layout.
- `check.py [--set init] [--runs <prefixes>] [--port <careg_probe>] [--threads N] [--dump]
  [--json out]`: the recorded classic runs' inputs (each run's `mri_ca_register` step:
  `norm.mgz`, `brainmask.mgz`, `transforms/talairach.lta`, and its output `talairach.m3z` as a
  realistic deformed state) copied from the recordings' blobs into
  `<workspace>/oracles/inputs/fs-careg/<run>/`; an op set (`SETS`) through `fscareg` by the
  oracle-output cache (`OMP_NUM_THREADS` = `--threads`) and through the port's example
  `crates-freesurfer/larmorx-freesurfer-gca/examples/careg_probe.rs` (`careg_probe <mode>
  <threads> <same arguments>`) in both modes; every printed line and every written file compared.
  `--dump` locates the first nodes and fields that differ (both sides re-run with full dumps,
  uncached). `--small` runs the official test's small synthetic case instead (an atlas of 10 x 8
  x 8 prior points, a 24 x 20 x 18 byte image, a voxel-to-voxel transform: written by the port's
  `careg_probe small <dir>`, `tests/careg/probe.rs`) and prints the official streams' SHA-256,
  which `tests/careg_official.rs` pins (op set `small`). At several threads the lines whose last
  bits follow FreeSurfer's thread count (`smooth`, `sse`: FS-1402) are compared apart (`fs1402`:
  how many differ). `--self` compares the port at `--threads` with the port at one thread instead
  (no official run: for the sets whose steps follow FreeSurfer's thread count through FS-1402,
  `fots`, `level`, `register`). Each set works in its own folders, so several sets can run at once;
  `register`'s two timings are masked. Run it inside `boxed.sh` (12 GiB; 20 GiB at four threads).

- `program.py` (relay 68): the whole program, `mri_ca_register` (the official program
  `$FREESURFER_HOME/bin/mri_ca_register` through the oracle cache at one thread) against
  `larmorx-freesurfer freesurfer mri_ca_register` (the release build) in both modes, case by case
  in folders of their own under `<workspace>/oracles/inputs/fs-careg-program/`: the exit status,
  both streams (times, peak memory and the thread count's line masked; the port's notices taken
  apart) and every file written. `--cases small` runs 33 command lines on the small case
  (`SMALL` in the script); `--cases heads [--runs ...] [--args "..."]` runs recon-all's call
  without `-align-after` (default `-nobigventricles -levels 1 -n 1`) on the recorded heads;
  `--pins` prints the official SHA-256 values `tests/mri_ca_register_official.rs` (the atlas
  crate's) pins. No case passes `-diag` or `-V` (the licence check). Run it inside `boxed.sh`
  (6 GiB for the small cases, 9 GiB for a head).

      python -P validation/probes/fs-careg/program.py --cases small [--only default,mask] [--threads N]
      python -P validation/probes/fs-careg/program.py --cases heads --runs ds000005 --args "-nobigventricles -levels 2 -n 4" --threads 4

## -histo-norm's runs

`histo_runs.sh <workspace> <folder> [n]` (relay 74): FreeSurfer's own `-histo-norm` on ds000005's
recorded inputs, n runs one after the other, each in its own folder, without the oracle cache; then
the label intensities files and the morphs compared.

    scripts/orchestration/boxed.sh 8 bash validation/probes/fs-careg/histo_runs.sh <workspace> <scratch>/histo 2

- 2026-12-20 (relay 74): two runs, and relay 73's direct run: three different label intensities
  files (106 of 5,308 lines differ, labels 4406 to 5058: FS-1354's memory lines); the lines
  `program.py` keeps (`histo_defined`, 52) and the morph identical in all three. So `program.py`
  never caches an official `-histo-norm` run (its policy names FS-1354).

## Measured

- 2026-12-10 (relay 64): sets `init` (GCAMinit's state, its `.m3z`, the energies at the start and
  on the recorded `talairach.m3z`'s positions, the SSE) and `terms` (the smoothness, Jacobian and
  log-likelihood terms on the recorded positions) on the 12 recorded classic runs (the six heads at
  4 threads and at one thread: their inputs differ), and set `small`: see the results below.
  - `init` and `terms` at one and at four threads (`--threads 4`, FreeSurfer's OpenMP and the
    port's threads): 48 of 48 identical in both modes (the GCAMinit state's 48 field hashes, the
    written `.m3z` byte for byte, the energies, the SSE, the terms' gradients); at four threads the
    smoothness energy and the SSE differ in their last bits on every run (FS-1402: FreeSurfer's
    four groups; the port gives the one-thread value, which FreeSurfer gives at one thread).
  - `small` (with the integration step `apply`, `undo`, `nomomentum`): identical in both modes at one
    and three threads; its official streams pinned in `tests/careg_official.rs` (stdout
    `86ebe404...`, stderr `49b0f6aa...`, the `.m3z` `94f9bf94...`).
  - Two of the port's mistakes the probe found on the way: the log-likelihood term of a node without
    a class divides by gcamorph.cpp's own `MIN_VAR` (4, not gca.cpp's 25: `llscan` located the 39
    nodes of the small case), and the smoothness energy is the compiled faster variant (`float`
    displacements).
  - Speed of the ported pieces (`time_pieces.sh`, 2 rounds alternating, means; tracks C and E ran
    beside, load about 8 of 32): the set-up (inputs, atlas, `GCAMinit`, one hash) 8.8 / 8.0 / 8.1 s
    for FreeSurfer and 9.6 / 9.2 / 9.3 s for the port at 1 / 4 / 8 threads; the pieces (10 energy
    evaluations, 5 smoothness and Jacobian terms, the smoothing and 5 log-likelihood terms on the
    recorded positions) 12.3 / 5.6 / 4.1 s for FreeSurfer and 16.8 / 6.9 / 5.2 s for the port: the
    port is SLOWER, to be profiled and fixed (track A's next item).
- 2026-12-10 (relay 65): sets `label` (the label term at GCAMinit's and the recorded final
  positions, the label energy after each) and `grad` (`gcamComputeGradient` and `GCAMcomputeRMS` at
  both) added; `small` extended with two gradients (the second with `navgs` 2 and `max_grad` 0.001)
  and re-pinned (stdout `0e9fde16...`). After the speed changes: `init`, `terms` at one and four
  threads, `label` at one and four, `grad` at one and four, on the 12 recorded classic runs, all
  identical in both modes (at four threads the RMS lines too are counted apart: FS-1402 through the
  SSE); `small` at one and three threads identical. `time_pieces.sh` gained the op sets `G` (three
  gradients) and `L` (three label terms) and an argument naming the sets; its results are in
  `docs/findings/freesurfer-mri-ca-register.md` ("Speed (relay 65)").
- 2026-12-13 (relay 66): sets `fots` (one gradient and `gcamFindOptimalTimeStep` at GCAMinit's and
  the recorded final positions, then a time step of 0 with `gcam_write_grad` 2), `fotsneg` (the
  search with `SHOW_NEG`), `level` (`GCAMregisterLevel`: three steps, then six with a tolerance
  that makes every step small), `levelcheck` (a level with `GCAM_CHECK`) and `register`
  (`GCAMregister`: two levels of two blurs, then three levels from four averages) added; `small`
  extended with the search, two levels and the registration and re-pinned (stdout `c84385b2...`,
  stderr `5e97c12c...`; the registration's two timings masked). Results, both modes identical in
  every run: `fots` 12 of 12 at one thread and 12 of 12 with `--self` at four, `fotsneg` 6 of 6,
  `level` 6 of 6 at one thread and 6 of 6 `--self` at four, `levelcheck` 3 of 3, `register` 3 of 3
  (ds000005, ds000228, ds002422; the other three heads not run: about 16 minutes each), `init`,
  `terms`, `grad` at one and four threads 12 of 12 after the energies' speed changes; after the
  Jacobian energy's correction (a `float` quotient: `docs/findings/freesurfer-mri-ca-register.md`)
  `small`, `levelcheck`, `init` (12) and `fots` (6) again identical. Timings: the findings' "Speed
  (relay 66)".
- 2026-12-13 (relay 67): ops `unfold`, `lattice`, `set`, `nudge` and sets `unfold` (one nudged node,
  two nudged nodes, a folded corner node on an exact lattice, jitter's 16,224 folds on ds000005)
  and `levelfold` (two levels from nudged folds, `noneg` 1 then 0) added; `small` extended with
  jitter's folds and their removal (24 folds, 9 rounds) and re-pinned (stdout `911c0be0...`; stderr
  and morph unchanged). Results, both modes identical in every run: `small` 1 of 1, `unfold` 6 of 6
  at one thread and 3 of 3 `--self` at four, `levelfold` 3 of 3, after the metric properties' new
  loops `init` 12 of 12 and `grad` 6 of 6 at four threads, `fots` 3 of 3 at one, `level` 3 of 3
  `--self` at four. The Jacobian-only descent and its `neg @` line were reached by none of these
  states. Timings: the findings' "Speed (relay 67)".
- 2026-12-16 (relay 71): set `descent` (run with `--small`): `parm levels 0 register` (the morph's
  `exp_k` set as the registrations set it), the whole lattice reflected along x (`lattice 2` and
  640 `set` ops, `reflected_lattice()`), `unfold` with `orig_dt` 0, then a reflection of 0.003
  times the spacing and `unfold` with `orig_dt` 1e-6: 594 folds, 583 left after the 1,000
  smoothing rounds, the Jacobian-only descent reached (one step, `dt=0.000000`: the rounds collapse
  the lattice). Official and port identical in both modes at one thread and at four (stdout
  `ead5c812...` at one thread).
- 2026-12-16 (relay 71): `program.py`'s `renorm2-*` cases (`careg_probe renorm2`: the
  renormalization case with a second input of the reversed contrast and a two-input atlas):
  `default`, `short`, `align`, `align-short`, `one`; `--pins` also prints the official `short` and
  `align-short` hashes (`tests/mri_ca_register_official.rs`). All 44 small cases identical in
  `reproduce` with the port at 4 threads (official at 1); `fix` 31 identical, 13 noted (FS-279 in
  `renorm2-align`/`align-short`). `race_inputs.sh <out>` (FS-1346): the official program on the
  two-input case at 1, 4, 4, 4, 8, 8 threads: six different morphs.
- 2026-12-16 (relay 71): `record.py` writes `docs/validation/freesurfer-mri-ca-register.{json,md}` from
  `program.py --json` summaries, `check.py --json` summaries, the replay tool's reports (one folder per
  mode), the memory test's printed lines and `time_ca_register.sh` logs (several logs of one head
  merged per thread count; medians, the port's slowest and FreeSurfer's fastest run). Run it from a
  clean commit once the heads' replays and the timings at 1, 4 and 8 threads are in (`--out` writes
  elsewhere for a trial).
- 2026-12-17 (relay 72): `program.py` cases `gsmooth`, `gsmooth-tiny`, `gsmooth-wide` (`-gsmooth`),
  `nogcs-tiny`, `nogcs-wide` (an atlas flagged `GCA_NO_GCS`: FS-1350), `renorm2-gsmooth` (two inputs),
  `longmorph`, `longmorph2` (`-l` with a morph as the registration: FS-1351), `relabelinit`, `relabel`,
  `prevrelabel` (`GCAMcomputeLabels`); `--pins` also prints `small-gsmooth`'s hashes. All 72 small cases
  identical in `reproduce` at 4 threads (official at 1). `fs1482_trial.sh <program> <json>`: FS-1482's
  rule D measurement through track E's `compare.py trial` (the measuring setting
  `LARMORX_MEASURE_FS1482=morph-inverse`, removed after the measurement: the findings name the commit
  that still has it).
- 2026-12-20 (relay 75): `program.py` cases for `-bigventricles` (`bigvent`, `renorm-bigvent`,
  `mapren-bigvent`, `mapren-bigvent-prev`, `-W`, `-write_grad`), `-W` (`W`, `W-from-atlas`,
  `renorm-W`, `-mean`, `-nocomp`, `-ygrad`, `-align`, `-align-from-atlas`, `renorm2-W`), `write-grad`
  and `-uncompress` (`uncompress`, `uncompress-r`, `renorm-uncompress`, `renorm-uncompress-W`); the
  masks of the `#GCMRL#` line's times and of `TIMER_INTERVAL_END`'s line. **The licence guard**: every
  official run whose options set `DIAG_WRITE` (`-W`, `-write_grad`) is never cached and has its
  standard output, standard error and every written file (`.gz`/`.mgz` decompressed) scanned for the
  licence file's lines (SHA-256 of each line; lines of 8 bytes or more as substrings) before anything
  keeps or prints it; a match deletes the case folder and stops with the counts only (FreeSurfer prints
  the licence only with a diagnostic level above 0, which these options never set: the findings).
  `--pins` also prints `mapren-bigvent`'s hashes (`v.mgz` included). `time_bigvent.sh <workspace>
  <larmorx-freesurfer> [rounds] [threads]`: `-bigventricles` on the mapren case, FreeSurfer and the port
  alternating.
- 2026-12-20 (relay 76): `fscareg`'s op `mlvs <label> <border>` (and the port's): `-align`'s structure
  volume (`GCAbuildMostLikelyVolumeForStructure` into clones of the input, with its labels volume), both
  volumes' FNV-1a 64 printed; `check.py --set mlvs` runs 21 label / border pairs (`--small`: identical in
  both modes). `time_bigvent.sh` at 1, 4 and 8 threads after the relay's speed work: the port faster at
  every count (the findings, "Speed of -bigventricles (relay 76)").
- 2026-12-22 (relay 79): `program.py`'s verdicts in one function (`classify`); the cases whose
  official outcome depends on memory (`MEMORY_IF_CRASH`, FS-1420) count an official hang as "memory"
  like an abort or a crash, and their official runs stop after 10 minutes (`HANG_LIMIT`; FreeSurfer's
  runs of them that end take seconds; one hung four hours in the orchestrator's check of relay 78).
  A hang is never cached (the cache keeps no timed-out run). Its test:
  `python -P -m pytest -q -p no:cacheprovider validation/probes/fs-careg/test_program.py`.
- 2026-12-23 (relay 84): `program.py` cases `dist`, `area`, `map`, `likelihood`, `likelihood-only`, `terms`, `terms-node`,
  `terms-W`, `terms-blur` and the two-input `renorm2-term-map`, `renorm2-term-likelihood` (`-dist`, `-area`, `-map`, `-likelihood`:
  the last options without a port); `--pins` also prints `small-terms-node`'s hashes. All identical in `reproduce` at 1 and 4 threads;
  `--cases heads --runs ds000005` (one level, one step) identical in both modes at 4 threads after the change.
