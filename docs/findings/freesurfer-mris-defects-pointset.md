# FreeSurfer's `mris_defects_pointset`: findings of the replica (track C, relay 65)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mris_defects_pointset/mris_defects_pointset.cpp`, `utils/mrisurf_mri.cpp`'s `MRISlabel2Mask` and
`include/pointset.h`; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_defects_pointset/` (queue item
3.4-30). recon-all runs it only inside `defect2seg --s <subject> --cortex` (after
`mris_fix_topology`): `mris_defects_pointset -s <sd>/surf/lh.orig.nofix -d
<sd>/surf/lh.defect_labels -o <sd>/surf/lh.defects.pointset --label
<sd>/label/lh.nofix.cortex.label`, then `rh.` (the label written just before by `mri_label2label
--label-cortex`).

## 1. How it runs

- `ArgumentParser` with `-s/--surf`, `-d/--defects`, `-o/--out` (one string each, required),
  `-l/--label` (one string), `-c/--control` (no value), then `addHelp`; `parse`. The program never
  sets `Progname`: the library's messages carry `no name` (observed in `LabelRead`'s error).
- Each `std::cout << ... << std::endl` flushes standard output; `MRISlabel2Mask`'s vertex error is
  `printf` then `fflush(stdout)`, so it survives the crash that follows (the port's
  `labelsurf.rs` got that flush in this relay: fs.surf, track D's file, one line).
- `MRISread(surfpath)` (`dotkrRasConvert` true); `MRIread(defectpath)` (recon-all's
  `?h.defect_labels` is a "new" curvature file, magic `ff ff ff`, read as a 1-row float volume);
  `fs::fatal()` (code 1, `exit`, exceptions off) for each failure.
- `--label`: `LabelRead(NULL, path)`, `MRISlabel2Mask(surf, label, NULL)` (a new float mask of
  `nvertices x 1 x 1`, 1 at each label point's vertex), then `MRIsetVoxVal(overlay, v, 0, 0, 0, 0)`
  where `!MRIgetVoxVal(tmp, v, ...)` (exactly 0; a NaN mask value keeps the vertex, never made).
- `ndefects`: `int value = MRIgetVoxVal(...)` (`cvttss2si`), the maximum, starting from 0. Then
  `std::vector<std::vector<int>> defects(ndefects)` and for each vertex `int defect_idx =
  MRIgetVoxVal(...) - 1` (the subtraction in `float`, then `cvttss2si`), `if (defect_idx >= 0)
  defects[defect_idx].push_back(v)` with no upper check (FS-1398).
- Each non-empty defect: `fsPointSet::Point centroid` (`x = y = z = 0`, `value = 1`, `index =
  count = 0`), `centroid.x += surf->vertices[vnum].x` (`float` into `double`), `npoints++`, then
  `centroid.x /= npoints`. With `surf->vg.valid`: `sras2ras` (static matrix: `MRIallocHeader` of
  the geometry's extent, `MRIcopyVolGeomToMRI`, `RASFromSurfaceRAS_(tmp, NULL)`, made at the first
  call; `V3_X(v1) = point.x` rounds to `float`; `MatrixMultiply`; `Point(V3_X(v2), ..., value)`).
- `vox2ras` `scanner_ras` or `tkreg` by `vg.valid`; `save_as_ctrlpoint` with `-c`, else `save`
  (both `std::ofstream`, silent when the file does not open, return `true`); `MRIfree`, `MRISfree`;
  `#VMPC# mris_defects_pointset <GetVmPeak()>`, `mris_defects_pointset done`, `exit(0)`.

## 2. The port

- The defects' list is a map of the defects that have vertices (`BTreeMap`, in number order), the
  sums made per vertex in vertex order: the same additions in the same order as FreeSurfer's
  per-defect loops, without FreeSurfer's `ndefects` empty lists (24 bytes each: a defect number of
  10^8 costs FreeSurfer 2.4 GB, the port nothing).
- The point set's file is opened (create, truncate) before the writer runs, only to learn whether
  it can be written (FS-1400); the writer then writes it as FreeSurfer's does.
- Standard output is kept as the C library buffers it (`mri_mask`'s `Cout`: a crash in
  `reproduce` keeps only what was flushed).
- No threads of its own; the surface read's loops (fs.surf) run on the settings' threads, one
  answer for any count (the golden test at 1 and 4 threads).

## 3. Defects

- **FS-1398** (class c; rule A): the count truncates `value`, the placement truncates `value - 1`
  in `float`. For `0 < value < 1`: `(int) value = 0` but `(int)(value - 1) = 0` (toward zero), so
  the vertex joins defect 1; with `ndefects == 0` the vector is empty, `defects[0]` is a null
  `std::vector` and `push_back` reads through a null pointer: SIGSEGV (status 139; standard output's
  unflushed part lost: the `Reading in ...` lines survive, they were flushed). For a value of 2^24
  or more whose `float` minus 1 rounds to the value itself (16,777,220: `16777219` is a tie between
  16,777,218 and 16,777,220, which has the even mantissa), `defect_idx == ndefects`: a write one
  element past the vector (memory the program does not own; measured: no crash, the vertex never
  reached by the range loop, so left out). By default the place is `(int) value - 1`, consistent
  with the count; `reproduce` gives FreeSurfer's places, the crash for an empty list and the vertex
  left out past the end; a notice names the vertex where the two differ.
- **FS-1399** (class a; rule B): `MRISlabel2Mask` returns `NULL` for a label vertex `>=
  nvertices`; `MRIgetVoxVal(NULL, ...)` crashes (status 139). By default the error `the label
  <label> does not fit the surface <surface>`, status 1.
- **FS-1400** (class c; rule A): `save` and `save_as_ctrlpoint` return `true` when the file does not
  open; the program ends with status 0 and no output. By default the error `could not write
  <pointset>`, status 1.
- FS-17 for the conversions of NaN and values beyond `int` (both conversions use the same value;
  only the first is noted).

## 4. Measurements

- recon-all's 24 calls (12 runs, both hemispheres): the official program, the port's `reproduce`
  and default the same (exit status, both streams with `#VMPC#` masked, the point set), and the
  official point set equal to the recorded `surf/?h.defects.pointset` in 24 of 24; on 3 runs the
  forms without `--label` and with `-c` the same too (36 of 36;
  `validation/probes/fs-defects-pointset/prog.py --real`).
- 20 golden cases: the official value `33870d86...` equals the port's `reproduce` at 1 and 4
  threads (`prog.py --golden`).
- The extra case (16,777,220 on a 13-vertex surface): FreeSurfer 3 points (the vertex left out),
  `reproduce` the same, the default 4.
- Memory (`tests/parity/test_memory_peak.py`, ds000005 sub-01, one thread): 157.7 / 155.7 MiB
  against FreeSurfer's 142.3 / 140.6 MiB (lh / rh), within the rule's 10 % + 8 MiB; the
  difference is the surface read's (fs.surf).
