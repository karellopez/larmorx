# Validation: FreeSurfer's `mris_topo_fixer` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `a156e6ac0c32` with `validation/probes/fs-topo-fixer/record.py` (queue items 3.4-26 to 3.4-28: the whole program and every option but the debugging output of `-V` and `-verbose`, which the official program cannot be given here).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_topo_fixer/: the program, its own surface, the loop finder, the cuts, the patches and their correction) on larmorx-freesurfer-defect (the defects' identification, their statistics and volumes, the fitness and the matching to the intensities), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_topo_fixer ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_topo_fixer). recon-all runs it only when `mris_fix_topology` leaves a defect, so no recording holds a call: the comparisons run it on the recorded inputs of `mris_fix_topology`.

## recon-all's call on the six reference heads

`check.py --heads`: `-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234` on both hemispheres of the six heads (their recorded `orig.nofix`, `qsphere.nofix`, `brain.mgz` and `wm.mgz`), the official program at one thread; exit status, both streams (the minutes masked) and the three files (`<hemi>.input`, `<hemi>.defects`, `<hemi>.orig.premesh`, their provenance aside):

- `reproduce`: 12 of 12 identical;
- the default: 12 of 12 identical.

## The whole program against the official one

`check.py` (`reproduce`): recon-all's call, a subject whose sphere folds one defect into another, a surface without defects, every option, missing values and inputs, a self-intersecting surface, no and a too long SUBJECTS_DIR: 15 cases identical, 0 different (CHECK-PASS).

## Its parts against FreeSurfer's library

- The fitness (`cmp_ident.sh --fit`): every defect's statistics, volumes, initial fitness, one cut per loop with its fitness, the matching and the fitness again, on the 36 recorded `orig.nofix` surfaces (six heads, both streams, 11 to 107 defects each): 36 identical, 0 different.
- The loop finder and the cuts (`cmp_unit.sh --cut`) on small surfaces of high genus (`make_handles.py`): 2799 identical, 1 different (lh.handles0279: FreeSurfer follows a number it never set, FS-1547).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_topo_fixer_golden.rs`: recon-all's call on a sphere with a handle (98 vertices, 32^3 volumes; the surface intersects itself, so the program stops) and the same without the intersection checks, on every platform: `reproduce` `c6daa0c853f1d132ea9bdf1a3e1d505e5e7308dc299d191c4ac62edf5e1713b2` (the official program's value on the same inputs, `check.py --golden`: 3 cases identical, one more there), `fix` `c6daa0c853f1d132ea9bdf1a3e1d505e5e7308dc299d191c4ac62edf5e1713b2`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_TOPO_FIXER_CASES`: recon-all's call on ds000005's left surface, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `ds000005-lh` (reproduce): larmorx 251.1 MiB, FreeSurfer 652.0 MiB.
- `ds000005-lh` (fix): larmorx 250.5 MiB, FreeSurfer 652.0 MiB.

## Speed

`time_heads.py`: recon-all's call, both programs alternating in one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the medians of the rounds in seconds (the processor's seconds in brackets), the surfaces identical in every round; other tracks' runs beside them, none of track D's:

- ds000005-sub-01-lh, 1 thread: FreeSurfer 204.9 (187.6), larmorx 81.8 (77.5), 3 runs each, load 22.9 to 37.5.
- ds000005-sub-01-lh, 4 threads: FreeSurfer 183.7 (228.5), larmorx 58.3 (59.2), 3 runs each, load 18.1 to 27.0.
- ds000005-sub-01-lh, 8 threads: FreeSurfer 195.8 (321.7), larmorx 66.7 (67.3), 3 runs each, load 20.4 to 26.9.
- ds000228-sub-pixar008-rh, 1 thread: FreeSurfer 228.5 (226.5), larmorx 83.2 (83.1), 2 runs each, load 17.1 to 23.0.
- ds000228-sub-pixar008-rh, 4 threads: FreeSurfer 252.8 (334.8), larmorx 88.5 (90.2), 2 runs each, load 18.5 to 25.4.
- ds000228-sub-pixar008-rh, 8 threads: FreeSurfer 281.0 (568.9), larmorx 104.4 (104.5), 2 runs each, load 22.2 to 32.9.

## Defects

FS-1541 to FS-1548 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-topo-fixer.md`), with FS-01 and FS-627 from the library modules.
