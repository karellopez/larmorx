# FreeSurfer 8.2.0's `mris_register`: findings (track C, relay 78)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_register.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs

recon-all's `rca-surfreg` runs it once per hemisphere: `mris_register -curv -threads N <surf>/?h.sphere
<average>/?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif <surf>/?h.sphere.reg`. The template is an image of nine
frames of `float`, 256 columns (the angle from the +z pole) by 512 rows (the angle around z): for the inflated
surface's mean curvature, the sulcal depth and the smoothed white surface's mean curvature, a mean, a variance and a
count each.

`main`: the sphere read, projected onto the sphere of 100 mm (`MRIS_PARAMETERIZED_SPHERE`), the original (`smoothwm`)
and canonical (`sphere`) positions read, `MRISregister`, `MRISremoveOverlapWithSmoothing` (1,000 steps), `MRISwrite`.
`MRISregister` on recon-all's call: `sulc` (surface 1), then the mean curvature of `smoothwm` computed on the surface's
largest neighbourhood (surface 2, `IP_USE_CURVATURE`; the correlation's weight over 20, a spring of 0.5); for each
the widths 4, 2, 1 and 0.5: `MRIStoParameterization`, three `MRISPblur`s, two normalizations through the surface;
`MRISrigidBodyAlignGlobal` once; `mrisIntegrationEpoch` from 1,024 averages down by quarters to 0 (16,384 the first
time), each `MRISintegrate` with the nonlinear area, parametric area, distance and correlation terms by line
minimization; a last epoch when faces are negative. About 650 steps on the recorded heads before the removal of the
negative faces.

The port: fs.surf's `mrisp_make.rs` (maps, blur, samples), fs.deform's `corr.rs` (the correlation's error and
gradient), `rigid.rs`, `register.rs`, and the cortex crate's `mris_register/main.rs`; the rest is what `mris_sphere`
already used (the integration, the area and distance terms, the removal of negative faces).

## 2. Arithmetic worth knowing

- `mrisp.cpp` calls C++'s overloads: `atan2(float, float)` is `atan2f`, `sqrt(float)` is `sqrtf` (the object code's
  symbols); `MRISPblur` works in `double` with the library's `sin` and `exp`.
- `MRISPfunctionVal_radiusR` takes the azimuth from `fastApproxAtan2f` (a table of 100,001 values), the colatitude from
  `atan2f`; the bilinear sum is `float`, widened. `MRISfromParameterization` uses `atan2f` for both: the two ways of
  sampling a map differ slightly.
- `MRISPfunctionValTraceable` moves a point onto the sphere along its ray by a quadratic in `double` whose root is
  cut to `float` when its distance (`float`) is off by `FLT_EPSILON` or more: nearly every point.
- The correlation's error is a plain sum in vertex order: its OpenMP loop is `if_ROMP(fast)` and FreeSurfer is built at
  the level `assume_reproducible`, so it runs on one thread (the `ROMP_SUMREDUCTION` form is compiled out).
- `MRISregister` keeps `avg_nbrs` of the neighbourhood of 3 while the surface has a neighbourhood of 1: the distance
  term is divided by about 36 instead of 6 (`incorrect_avg_nbrs`, FreeSurfer's own comment; `MRIS_REGISTER_NEW_BEHAVIOR`
  in the environment turns it off).
- `makeCenteredSphere`: the bounding box's centre is a little off after the rigid rotation, so the warning `Sphere is
  not centered` can appear (it does on small synthetic spheres) and the surface is moved for the map only.

## 3. The rigid search

`MRISrigidBodyAlignGlobal_findMinSSE` searches a grid of 128 points a side (64 degrees in steps of 0.5) around the
identity: 9 x 9 x 9 points at a stride of 15, 7, 3 and 1, each point evaluated once, each stride repeated until the best
does not move. The template is turned around z instead of the surface. Its first best has the error -1 ("not known"):
a point more than a third of the side away cannot replace it, a nearer one can.

## 4. Defects

| ID | What FreeSurfer does | Here |
|---|---|---|
| FS-1581 | after the first epoch `MRISsetRegistrationSigmas(NULL, 0)` puts the default widths back: `-sigma`'s are lost (the loop goes on at its index through the default list) | rule A: the widths given are kept; `reproduce`: FreeSurfer's |
| FS-1582 | `MRISPblur`'s static weights are keyed by the map's size and the kernel's length (`nint(6 sigma) + 1`, odd), not by sigma | rule A: weights per width; `reproduce`: kept |
| FS-1583 | `findMinSSE`'s stride `(n + nangles - 1) / nangles - 1` is 0 for a grid of at most `nangles` points: the loop never ends | a stride of 1, both modes |
| FS-1584 | an option without its value reads `NULL` | rule B: named, status 1; `reproduce`: 139 |
| FS-1585 | `parms.base_name`, `-c`'s name and `-infname`'s in 1,024-byte buffers (`__strcpy_chk`) | whole; `reproduce`: 134 |
| FS-1586 | `MRISnonmaxSuppress` ends each vertex with `v->curv = src`, after setting 1, -1 or 0: nothing is suppressed (and with `-1` it is applied to the surface, not to the template) | rule D, then C: kept, noted |
| FS-1587 | `-vnum` of 200 rings or more writes past `int nbrs[MAX_NBHD_SIZE]` | an error, both modes |
| FS-1588 | `MRISripMedialWall` without a colour table compares with `int`s never set | an error, both modes |
| FS-1589 | `-keep-label` with a vertex outside the surface: `MRISlabel2Mask` returns `NULL`, then `MRIgetVoxVal(NULL)` | its message and status 1; `reproduce`: 139 |
| FS-1590 | `mrisIntegrationEpoch` ends its rounds at exactly `min_averages`; the inflated surface's is 256, which `-a 512` never meets (128, 32, 8, 2, 0, 0, ...) | the last round is the last with at least 256; both modes |
| FS-1760 | `MRISsampleDistances` leaves `vtotal` beyond the neighbourhood's own count; once a move has freed the current distances (`MRISrotate`, every gradient step), `MRISmakeDist` makes the list again with `mrisVertexVSize` places (the neighbourhood's), and `mrisComputeVertexDistances` writes `vtotal` values into it: over the next vertices' lists and the heap's own fields. On 642 vertices `malloc(): smallbin double linked list corrupted` (134) or a segmentation fault (139); on ds000228's left hemisphere (`-a 16 -n 1`) `-vnum 5 6` and `-vnum 7 8` end with status 0, and the surface lies up to 1.4 mm from the port's (every vertex; the curvatures differ from the first round on). `mris_sphere`'s default 7 rings do not meet it: its recorded calls are reproduced | the computation with whole lists, both modes, noted (`reproduce` cannot give a result that depends on the heap) |

FS-120 (the faces' angles that the metric properties leave as they were; kept until its effect here was known): no effect.
`mris_register` gives the angles no weight; only the angle error in the status lines of `-w` shows them.

Not a defect, but worth knowing: `max_passes` (`-p`) is printed and never used; `-ocorr` prints `dt_decrease`;
`-noinflated` prints that the inflated surface is used; `-overlay-dir`, `-e` and `-init` do nothing on this path.

## 5. Numbers (relay 78, 2026-12-22)

- **Pieces** (`validation/probes/fs-register/pieces.py`, FreeSurfer's library called function by function): the map, its blurs
  (a kept weight table included), the way back, the correlation's error and gradient, the best rotation: 72 synthetic spheres
  and four recorded hemispheres, every byte the same.
- **recon-all's call**: the 12 recorded classic hemispheres reproduced bit for bit with the same messages (`replay.py`, one thread
  against recordings made at four). FreeSurfer's own recordings at one and four threads are the same files on all six heads.
- **Options**: 67 calls on a subject of 162 vertices against the official program (`prog.py --extra`): 64 the same (status, messages,
  files); the three others are FreeSurfer's crashes with long-range distances (FS-1760).
- **The result hangs on last bits.** With the input's coordinates each moved by one last bit, ds000228's right hemisphere ends 0.034,
  0.11 and 0.26 mm away on average (three draws; at most 1.7 mm; `spread.py`). The port's default mode (correctly rounded `atan2f`,
  `sin`, `cos`, `exp`; no defect is corrected on this call) lies 0.022 mm away on average on the left hemisphere (at most 0.74) and
  0.65 mm on the right (99 % within 2.1, at most 4.2): of the same kind, but larger than the three draws there. More draws and
  hemispheres are needed before the default can be called within the program's spread.
- **Speed** on ds000228's left hemisphere, FreeSurfer and the port one after the other in one box (one round each, other agents'
  work beside them, loads 46 to 75: a first estimate, not final figures): one thread 512.2 and 497.9 s (processor time 482 and
  486 s: no faster there), 4 threads 527.5 and 470.0 s, 8 threads 503.6 and 367.7 s (processor time 1,959 and 886 s). Most of the
  time is the gradients' averaging (31 %) and the metric properties (35 %), both the library's.
- **Memory** (one step a round, one thread, ds000005's left hemisphere): FreeSurfer 232.7 MiB, the port 207.8 (default mode 208.7).
