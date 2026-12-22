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

State (relay 75 of track D, part 1 of the port): the cases before the defects' identification are
compared in full; `recon` (recon-all's call) and `overlap` (`make_overlap.py`'s subject: a defect inside
a later one, FS-1545) up to the port's stop after `lh.defects`, with `lh.input` and `lh.defects`; the
overlap case also without `reproduce` (the other defects kept).
Relay 75's result (the port at 5627be22): 15 cases, CHECK-PASS (recon and overlap the same up to the
stop, `lh.defects` bit for bit; overlap without `reproduce`: 20 defects kept, FS-1545 noted).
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

## The identification, unit by unit

`topo_unit --identify <surface> <sphere>` (the same build) runs FreeSurfer's `MRISidentifyDefects` after
reading the surface with 10 % room and the sphere's positions (centred, saved as canonical) and prints
every defect (number, vertex, status, border and edge digests, centroid, area and normal bits) and the
vertices' state; `cmp_ident.sh <fs_topo_unit> <surface> <sphere> ...` compares it, both streams, with the
port's example `fs_topo_unit --identify`. Relay 75: the 36 recorded `orig.nofix` surfaces with their
`qsphere.nofix` (six heads, classic and v8, both hemispheres, the 1-thread runs' copies; 11 to 107
defects, no overlap removal) and the overlap subject (FreeSurfer: `-removing defect 19 (overlapping
defect 20)`, no defect left): IDENT-PASS.

## Part 2: the loop cuts and the patches, unit by unit

`topo_unit --cut <surface>` (`cmp_unit.sh --cut <fs_topo_unit> <surface>...`): the surface as the
fixer's own with the program's four disks; after `setRandomSeed(1234)`, `CutPatch` five times (seeds
drawn, 10 attempts, the small disks every other time, the minimal-loop mode last) on the whole surface
and on its first half of faces; each result, Euler number and digest. `topo_unit --patch <surface>
<sphere>` (`cmp_ident.sh --patch ...`): the program's way to its defects, then every defect's patch
(`MRISgetEuler`, `MRIPextractFromMRIS`), each of its loops cut (`CutPatch`, the minimal-loop mode
first), back to a FreeSurfer surface (`SurfaceToMRIS`, `MRIScopyHeader`), duplicated
(`MRISduplicateOver`) and put back (`MRISaddMRIP`); digests of every surface and Euler numbers, both
streams. Relay 75: `--cut` on fsaverage4 lh.white and lh.sphere, fsaverage5 rh.pial and the 36
recorded `orig.nofix` (Euler numbers 2 to -248): UNIT-PASS; `--patch` on the 36 recorded surfaces with
their `qsphere.nofix` (every defect, 11 to 107 a surface): IDENT-PASS. Part 3 (the fitness) is not in
these sequences: the first cut of each loop is kept.

## Part 3: the fitness and the whole program (relay 76)

- `topo_unit --fit <surface> <sphere> <brain> <wm>` / `fs_topo_unit --fit ...` (`cmp_ident.sh --fit <fs_topo_unit>
  <surface> <sphere> ...`, the volumes taken from the subject's `mri/` beside its `surf/`): the program's parameters,
  `MRISinitTopoFixParameters`, then every defect's statistics, histograms and volumes, the initial fitness, one cut per
  loop with its fitness, the matching and the fitness again, `MRISprintInfo`, the patch put back. The 36 recorded
  `orig.nofix` surfaces: every line and both streams the same (relay76/fit-all.log of track D).
- `check.py <larmorx-freesurfer>`: every case now runs to the end (the `recon` case: recon-all's call on
  ds000005-sub-01 lh, 2.8 minutes for the official program at one thread).
- `check.py <larmorx-freesurfer> --heads [--jobs N]`: recon-all's call on the six heads' classic `orig.nofix`, both
  hemispheres (12 runs).
- `check.py <larmorx-freesurfer> --golden <inputs>`: the golden cases of
  `crates-freesurfer/larmorx-freesurfer-topology/tests/mris_topo_fixer_golden.rs` (inputs written by its
  `print_digests` test with `LARMORX_TOPO_FIXER_GOLDEN_DIR=<inputs>`) and a third (`-minimal -asc -int -errors`,
  defect 1) against the official program.

## The loop finder's odd shapes, and speed (relay 77)

- `make_handles.py <folder> [--count N] [--seed S] [--divide D]`: small closed surfaces of high genus (an icosahedron
  divided 0 to 3 times, up to 60 handles), then `cmp_unit.sh --cut <fs_topo_unit> <folder>/lh.*`. Relay 77: 400 of 400
  (`--seed 77`) and 2,399 of 2,400 (`--seed 78`) the same; `lh.handles0279` of seed 78 is FS-1547 (FreeSurfer follows a
  number never set). With `LARMORX_TOPO_UNIT_NOTES=1` the port's example counts, on standard error, the loops that met
  what FreeSurfer leaves undefined.
- `time_heads.py`: recon-all's call timed at equal thread counts, both programs alternating, the outputs compared.
- `check.py --heads` runs the port with `reproduce` and by default (`(fix)`).
- `record.py`: the validation record from the logs.
