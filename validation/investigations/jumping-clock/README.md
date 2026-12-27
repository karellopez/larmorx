# Tests that depend on the second

FreeSurfer's formats keep the time a file was written in, and its scripts print how long they ran. A test that makes two files
and compares their bytes passes nearly always, and fails when the second changes between the two: once in some hundred runs, on
the slowest machine first. On 2026-12-27 it was GitHub's macOS (`dicomread_golden.rs`, `personal_details_are_removed`), in a push
that had not touched that program.

`run.sh <output folder> . crates-gpl crates-freesurfer` runs every Rust test with a clock (`jumping_clock.c`, LD_PRELOAD) whose
every answer lies one second after the one before. A test of that kind then fails every time.

On 9cff72c7f (2026-12-27): root workspace 2,474 passed, crates-gpl 61 passed, crates-freesurfer 1,056 passed and 10 failed. The ten
are no such tests; they fail for the clock's own extremes:

- `larmorx-freesurfer-recon`, `recon_official.rs` (8): a run "takes" more than ten minutes, and the digits of `...-Run-Time-Min nn.nn` are counted;
- `larmorx-freesurfer-cortex`, `scripts_golden.rs` (2): `label-cortex` compares its start with its files' own times, which the system
  writes by the true clock: the start lies in their future, and it says `no changes made`.

Before the mend, `personal_details_are_removed` failed with a pause of 1.1 seconds between its two runs, on Linux too.
