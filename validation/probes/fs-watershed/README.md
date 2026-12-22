# fs-watershed: `mri_watershed`'s replica against FreeSurfer 8.2.0 (closed)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it holds FreeSurfer's calls in their order and runs
the replica).

- `build_unit.sh [<workspace>]`: FreeSurfer's `mri_watershed/mri_watershed.cpp` from the pinned
  tag, patched by `sed`/`awk` (its `main` renamed `ws_orig_main`; `MRIstripSkull`'s call of
  `Watershed` replaced by `ws_unit_hook`, declared before `MRIstripSkull`), compiled with
  `ws_unit.cpp` against the unit oracle (Ubuntu's gcc-8 8.4.0, the official flags without
  `-Werror`, the official build's libraries) into
  `<workspace>/oracles/freesurfer-8.2.0-probes/fs-watershed/ws_unit` with a `BUILD_INFO.txt`. The
  hook runs `Watershed`'s steps and prints the state (`UNIT <stage>` lines: the parameters, the
  seeds, the transform, the atlas maps, the volumes, the variables, the tables and the basin table,
  as FNV-1a 64 digests of the bits) at `start`, `t1`, `alloc`, `presort`, `analyze` and `post`,
  then returns to `MRIstripSkull`: the official program runs on to its end.
- The port's side: the example `fs_watershed_unit`
  (`cargo build --release -p larmorx-freesurfer-classic --example fs_watershed_unit`) runs the
  port's `main` with the same hook (`Run::hook`); `LARMORX_UPSTREAM_DEFECTS=reproduce` for the
  reproduce mode.
- `cmp_unit.sh <fs_watershed_unit> <run>... [-- <extra options>]`: both on recon-all's call (or
  `WS_ARGS`' call) in copies of the recorded runs' `T1.mgz` (`nu.mgz`, `orig.mgz`, a dimmed
  `dim.mgz` with `WS_ARGS`); standard output compared (a prefix where the port stops at a step not
  ported yet), the volumes written compared with `compare_mgz.py`. Masked: the heap usage line and
  the main basin's printed size (FS-1656).

Every run in a memory box, one thread each; never a diagnostic setting on the official program.

    export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
    scripts/orchestration/boxed.sh 8 validation/probes/fs-watershed/build_unit.sh
    scripts/orchestration/boxed.sh 10 validation/probes/fs-watershed/cmp_unit.sh \
      <crates-freesurfer>/target/release/examples/fs_watershed_unit ds000005-sub-01-classic
    WS_ARGS="-wat nu.mgz o.mgz" scripts/orchestration/boxed.sh 10 \
      validation/probes/fs-watershed/cmp_unit.sh <fs_watershed_unit> ds000005-sub-01-classic

## Results (relay 1 of track G, 2026-12-22, the port at its relay-1 commits)

- recon-all's call on ds000005-sub-01, ds000228-sub-pixar008, ds002422-sub-02,
  ds004173-sub-603309, ds005003-sub-RS001, ds005454-sub-16 (classic): SAME through `PostAnalyze`
  (the port stops at the template deformation; 103 to 118 UNIT lines each). UNIT-PASS.
- `-wat` end to end, `o.mgz` identical: `T1.mgz`, `nu.mgz`, `orig.mgz`, `dim.mgz` (rescaled by
  `Decision`), the atlas with `-T1`, `-n`, `-t 50 -h 30`, `-xthresh 100`; the atlas with
  `-no_seedpt` in `reproduce` (FS-1659 differs in `fix` by design).
- Up to the port's stop: `T1.mgz` (the main 110 component), `-noT1`, `nu.mgz` with `-c` and `-r`,
  `-s` seeds with `-h`, the atlas with `-s` and `-no_seedpt`, the atlas on `nu.mgz` and `dim.mgz`.
