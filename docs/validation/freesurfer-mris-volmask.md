# Validation: FreeSurfer's `mris_volmask` (replica)

Status `experimental`. Generated 2026-12-27 on Linux x86_64 from commit `754498a462bc` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-19 (mris_volmask, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mris_volmask/`) on larmorx-freesurfer-surf's `distfield`, `obbtree` and `ribbonseg`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_volmask ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_volmask), and the calls recorded on the FreeSurfer reference heads (classic and v8 streams).

## The recorded steps

The cortical ribbon (`ribbon.mgz`, `lh.ribbon.mgz`, `rh.ribbon.mgz`; one call a run, both hemispheres, `--parallel`), replayed (`larmorx_validation freesurfer-replay`); the files and the exit status compared:

- `reproduce`: 23 of 23 the same (volumes by their contents: the times and command lines in them left out).
- `fix` (the default): 23 of 23; the corrections concern failures and refused inputs only, so the masks are FreeSurfer's.

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mris-volmask-probe/compare.py` (its README): every option, message and failure on a made subject of 642 vertices a surface (crossing surfaces, surfaces near, across and outside the volume's faces, other geometries), recon-all's call on a recorded head, and subjects drawn at random (`--verbose` alone is not compared: it sets a diagnostic flag, which the official programs are never given; it is written from the source); the exit status, both streams and every file: `reproduce` 120 the same, 0 different; `fix` 90 the same, 30 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_volmask_golden.rs`: fifteen cases on two hemispheres of a few hundred vertices in a volume of 26 x 22 x 20 voxels, made with exact coordinates, on every platform: `reproduce` `e95e71a87dd7d46217b57d5c5e4d90aec160dbe27bd4799b0d3bdb24ecee726d` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `fec704c7fc9690ac74b6414c576e5160d3da2d110f9eae9ca6970bc1297eff65`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mris_volmask` (reproduce): larmorx 259.1 MiB, FreeSurfer 1500.7 MiB.
- `mris_volmask` (fix): larmorx 258.6 MiB, FreeSurfer 1500.7 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: FreeSurfer, the replica and the clean room. First estimates (loads of 28 to 47): the replica (commit 754498a46) and the clean room (commit ddca90a5c) in turns, three rounds each, beside other work; FreeSurfer's seconds are those of its own recorded runs of recon-all, on one thread and on four. FreeSurfer starts four threads with --parallel whatever OMP_NUM_THREADS says.

- recon-all's call, ds000005-sub-01: 1 thread: FreeSurfer 145.7 s, larmorx 5.81 s, the clean room 0.69 s (3 runs of each port, FreeSurfer's own recorded one); 4 threads: FreeSurfer 181.47 s, larmorx 2.99 s, the clean room 0.32 s (3 runs of each port, FreeSurfer's own recorded one).

## Defects

FS-1698, FS-1699 and FS-1900 to FS-1910 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-volmask.md`).
