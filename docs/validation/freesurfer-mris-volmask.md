# Validation: FreeSurfer's `mris_volmask` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `177ec04e4e8e` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-19 (mris_volmask, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mris_volmask/`) on larmorx-freesurfer-surf's `distfield`, `obbtree` and `ribbonseg`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_volmask ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_volmask), and the calls recorded on the six FreeSurfer reference heads (classic and v8 streams).

## The recorded steps

The cortical ribbon (`ribbon.mgz`, `lh.ribbon.mgz`, `rh.ribbon.mgz`; one call a run, both hemispheres, `--parallel`), replayed (`larmorx_validation freesurfer-replay`); the files and the exit status compared:

- `reproduce`: 18 of 18 the same (volumes by their contents: the times and command lines in them left out).
- `fix` (the default): 18 of 18; the corrections concern failures and refused inputs only, so the masks are FreeSurfer's.

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mris-volmask-probe/compare.py` (its README): every option, message and failure on a made subject of 642 vertices a surface (crossing surfaces, surfaces near, across and outside the volume's faces, other geometries), recon-all's call on a recorded head, and subjects drawn at random (`--verbose` alone is not compared: it sets a diagnostic flag, which the official programs are never given; it is written from the source); the exit status, both streams and every file: `reproduce` 140 the same, 0 different; `fix` 110 the same, 30 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_volmask_golden.rs`: fifteen cases on two hemispheres of a few hundred vertices in a volume of 26 x 22 x 20 voxels, made with exact coordinates, on every platform: `reproduce` `e95e71a87dd7d46217b57d5c5e4d90aec160dbe27bd4799b0d3bdb24ecee726d` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `fec704c7fc9690ac74b6414c576e5160d3da2d110f9eae9ca6970bc1297eff65`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mris_volmask` (reproduce): larmorx 255.6 MiB, FreeSurfer 1500.7 MiB.
- `mris_volmask` (fix): larmorx 255.7 MiB, FreeSurfer 1500.7 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); a first estimate, one round (at one thread the faster of two), load average 45 to 64 from other work on the machine. FreeSurfer starts four threads with `--parallel`, whatever `OMP_NUM_THREADS` says, and one without it: its one-thread time is that of the same call without `--parallel`, and it has no more than four, so the 8-thread column compares its four with eight of larmorx's.

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| ds000005-sub-01-classic 0087-mris_volmask | 651.4 / 12.66 | 193.93 / 6.06 | 225.22 / 6.81 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.02; 4 threads 0.03; 8 threads 0.03.

## Defects

FS-1698, FS-1699 and FS-1900 to FS-1910 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-volmask.md`).
