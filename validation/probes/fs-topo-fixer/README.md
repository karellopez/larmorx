# fs-topo-fixer: `mris_topo_fixer`, the official program against the port

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

`check.py` runs FreeSurfer 8.2.0's official `mris_topo_fixer` (through the oracle-output cache, one
thread) and the port (`larmorx-freesurfer --upstream-defects reproduce freesurfer mris_topo_fixer`)
on the same cases and compares the exit status, both streams and every file written (see the
module's text for the subjects it makes and the cases).

    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> [--only <case,...>]

Run it inside a memory box (`scripts/orchestration/boxed.sh 8 ...`). The inputs are made under
`<workspace>/oracles/inputs/fs-topo-fixer/cases/` (ds000005-sub-01-classic's recorded
`lh.orig.nofix`, `lh.qsphere.nofix`, `brain.mgz`, `wm.mgz`; fsaverage4's `lh.white`).

State (relay 74 of track D, part 1 of the port): the cases before the defects' identification are
compared in full; `recon` (recon-all's call) up to `identify defects...` and the `lh.input` surface.
Relay 74's result (the port at ce05787f): 14 cases, CHECK-PASS (`recon` the same up to the identification, its `lh.input` the same; FS-1541 and FS-1543 reproduced). FS-1542 (no subject or hemisphere: FreeSurfer reads the environment's first variable) has no case: the port names `(null)` by design.

## The classes, unit by unit

`build_unit.sh` builds FreeSurfer's own classes (the tag's `mris_topo_fixer/*.cpp` but the program)
with `topo_unit.cpp` against the unit oracle into
`<workspace>/oracles/freesurfer-8.2.0-probes/fs-topo-fixer/topo_unit`; `cmp_unit.sh
<fs_topo_unit> <surface>...` runs it and the port's example `fs_topo_unit`
(`cargo build --release -p larmorx-freesurfer-topology --example fs_topo_unit`) on each surface:
`MRIStoSurface`, the Euler numbers (whole, by mark, by a list of faces), the marks' expansion, the
three smoothings, centring, scaling, `Clone`, `Expand`, `PrintDefectInfo` and an open surface (half
the faces), `IsSurfaceValid` on the closed and the open surface, one digest line per step; then on a fresh surface with every face in the defect,
`FastLoop` (the loop finder): `FindLoop` from three seeds (both loops' faces in order) and
`FindMinimalLoop` with three attempts after `setRandomSeed(1234)`; first, the four disks of `PatchDisk` (and patch 4, which is patch 3) with their rings.

Relay 74: fsaverage4's lh.white and lh.sphere, fsaverage5's rh.pial, ds000005-sub-01's
lh.orig.nofix and lh.qsphere.nofix, ds005454-sub-16's (v8) rh.orig.nofix, the self-intersecting `x`
surface, and the lh and rh orig.nofix of ds000228-sub-pixar008-classic, ds005454-sub-16-classic and
ds002422-sub-02-v8 (13 surfaces, Euler numbers 2 to -100): UNIT-PASS (every line the same, the loops
included).
