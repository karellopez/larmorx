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
  In `Template_Deformation` nine more stages (`UNIT S <stage>`: the surface's positions and normals, its
  regions, the source volume, the tissues' values by region, the sphere's marks and values, the
  template's fields). `WS_NOCONFORM=1` takes an input that is not conformed as it is, `WS_QUIET=1`
  prints no stage (`golden.py`). A second harness `ws_unit_own` averages the sphere's own marks
  (FS-1664 corrected): what the official program never reaches.
- The port's side: the example `fs_watershed_unit`
  (`cargo build --release -p larmorx-freesurfer-classic --example fs_watershed_unit`) runs the
  port's `main` with the same hooks; `LARMORX_UPSTREAM_DEFECTS=reproduce` for the reproduce mode,
  `WS_OWN_MARKS=1` against `ws_unit_own`, `WS_THREADS`, `WS_TIME=1` (the stages' times instead).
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

- `golden.py <fs_watershed_golden>`: the golden cases' value from FreeSurfer's code (`ws_unit`), the port's
  text beside it, one and four threads.
- `input_spread.py <larmorx-freesurfer>`: how far FreeSurfer's own brain moves when some voxels of its
  input change by one unit; `corrections.py <fs_watershed_unit>`: FS-1661, FS-1663 and FS-1664 corrected one at a
  time, against the v8 stream's brain mask; `record_spread.py` puts both into the validation record.
- `against_fmriprep.py <fs_watershed_unit>`: what the corrections do to the brain, against fMRIPrep's
  masks of the same heads.
- `tanh_spread.sh <scratch> <fs_watershed_unit>`: how far the last bit of `tanh` alone moves the brain (findings §5).
- `compare_mgz.py`, `compare_surf.py`: two volumes, two surfaces.
- `record.py`: the validation record from one run's log.
- The whole program against the official one: the open probe
  `validation/investigations/freesurfer-mri-watershed-probe/`.

## Results

Relay 1 (2026-12-22): recon-all's call on the six heads the same through the watershed; `-wat` end to end on
eight cases. Relay 2 (the same day): recon-all's call the same end to end on the six heads (194 to 209
UNIT lines each), twenty option calls on ds005454-sub-16 (the atlas or not, `-less`, `-more`, `-wat+temp`,
`-first_temp`, `-surf`, `-LABEL`, `-useSRAS`, `-brainsurf`, `-shk_br_surf`, `-surf_debug`, `-man`, `-dark`, `-c`, `-r`,
`-atlas`, nu and a dimmed volume), four against `ws_unit_own` (the refused shape's correction included).
