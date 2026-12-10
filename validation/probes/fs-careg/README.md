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
  file), `metric`, `orig`, `store`, `reset`, `maxprior`, `labels`, `energy` (the log-likelihood,
  Jacobian, smoothness and label energies' bits), `sse`, `rms`, `smooth <sigma>`, `clear`,
  `tsmooth`, `tjac`, `tll`, `tlabel`, `grad`, `parm <name> <value>` (the parameters start as
  `main()`'s defaults). The file's header comment lists the dump's layout.
- `check.py [--set init] [--runs <prefixes>] [--port <careg_probe>] [--threads N] [--dump]
  [--json out]`: the recorded classic runs' inputs (each run's `mri_ca_register` step:
  `norm.mgz`, `brainmask.mgz`, `transforms/talairach.lta`, and its output `talairach.m3z` as a
  realistic deformed state) copied from the recordings' blobs into
  `<workspace>/oracles/inputs/fs-careg/<run>/`; an op set (`SETS`) through `fscareg` by the
  oracle-output cache (`OMP_NUM_THREADS` = `--threads`) and through the port's example
  `crates-freesurfer/larmorx-freesurfer-gca/examples/careg_probe.rs` (`careg_probe <mode>
  <threads> <same arguments>`) in both modes; every printed line and every written file compared.
  `--dump` locates the first nodes and fields that differ (both sides re-run with full dumps,
  uncached). Run it inside `boxed.sh` (12 GiB).

## Measured

- 2026-12-10 (relay 64): the official side of set `init` on the 12 recorded classic runs (the six
  heads at 4 threads and at one thread: their inputs differ), each in about 17 s at one thread.
