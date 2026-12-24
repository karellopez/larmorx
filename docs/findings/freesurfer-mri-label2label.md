# FreeSurfer's `mri_label2label`: findings of the replica (track C, relays 66 and 67)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mri_label2label/mri_label2label.cpp`, `utils/label.cpp`, `utils/mrisutils.cpp`,
`utils/mrisurf_defect.cpp`, `utils/icosahedron.cpp`, `utils/mri.cpp`, `utils/path.cpp`,
`utils/mrisurf_mri.cpp`; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mri_label2label/` (queue item
3.4-29), with its library pieces in fs.surf's new `cortexlabel.rs` and `labelmap.rs`. recon-all runs
it 74 times per subject: 72 `fsaverage` labels mapped to the subject (`--srcsubject fsaverage
--srclabel <SD>/fsaverage/label/?h.<L>.label --trgsubject <subject> --trglabel ./?h.<L>.label --hemi
?h --regmethod surface`, in `label/`) and two `--label-cortex ../surf/?h.white.preaparc
aseg.presurf.mgz 1 ../label/?h.cortex+hipamyg.label` (in `mri/`); `defect2seg --cortex` runs
`--label-cortex <surf> <aseg> 0 <label>`.

## 1. How it runs

- `main` prints an empty line first, then (after `handleVersionOption`) parses the options in order.
  Four options are programs of their own, run inside the parser where they stand and ending the
  process with their own status: `--surf-label2mask` (exactly three arguments must remain),
  `--label-cortex` (a fifth argument, the entorhinal segmentation, only when one follows and is not
  a flag: with exactly four left `pargv[4]` is `argv[argc]`, a null pointer), `--baryfill`,
  `--annot-fill-holes`. Options before them are set (`--Gdiag_no` among them), options after them
  never read.
- The surface mapping reads the source registration surface, its white coordinates
  (`MRISreadWhiteCoordinates(..., "white")`), fills the label's unassigned points
  (`LabelFillUnassignedVertices(..., WHITE_VERTICES)`, which always computes the vertex spacing
  statistics, hence the metric properties, of the source surface first), rescales it to a radius of
  100 (`MRISaverageRadius`, `MRISscaleBrain` about the origin: two subjects whose spheres are not
  centred alike are moved apart, which can leave a hash search empty: golden case 13), reads the
  target surface and registration, builds two vertex hash tables at `--hashres` (16) and maps: each
  source point's vertex to the closest target registration vertex (`MHTfindClosestVertexNo2`), then
  each unripped target vertex not yet in the label whose closest source vertex is in it
  (`LabelHasVertex`, a scan of the whole label per vertex in FreeSurfer). The positions are the
  target's `--trgsurf` surface's (white), plus `--projabs`/`--projfrac` along its normal
  (`--projfrac` reads `<SD>/<srcsubject>/surf/<srchemi>.thickness` into the target surface: the
  source subject's thickness, as FreeSurfer's own comment doubts). Duplicates are flagged
  (`LabelRemoveDuplicates`), then the inversions, ring, dilation, erosion, opening and closing,
  `--outmask`/`--outstat`, the label written.
- `MRIScortexLabel` (`--label-cortex`): its OpenMP loop is `if_ROMP(serial)`, so it always runs on
  one thread (its loop variables are shared: it could not run on more). `MRIsurfaceRASToVoxel` builds
  the tkregister vox2ras and inverts it at every call (26 calls per vertex): the same matrix each
  time. `MRISsegmentMarked` allocates a label of `nvertices` places per segment and its copy, and
  `LabelFillMarked` revisits every point of the label at each of its passes (a pass per breadth of
  the segment): FreeSurfer's step spends most of its 10 s in those.
- The volume mapping prints `Reading in xmf file <name>` without a new line; `--reg` inverts the
  registration in place (`MatrixInverse(R, R)`) before `--xfm-invert` may invert it back.

## 2. The port

- Everything FreeSurfer computes, in its order, with its messages; standard output buffered as the
  C library's (`mri_mask`'s `Cout`, for the crash cases of `reproduce`).
- The same answers by faster means (measured identical on the 888 recorded steps and the golden
  cases): `LabelHasVertex` through a first-point index per vertex (the label only grows at its end,
  with vertices not yet in it); `MHTfindClosestVertexNo2` through the table surface's positions taken
  once (`find_closest_vertex_no_xyz_at`: the probe is the vertex's current position, the tables'
  position set); the aseg's surface-RAS-to-voxel matrix made once (each call when the verbose
  diagnostic is on, as it then prints it); `MRISsegmentMarked`'s fill as one queue (a point visited
  once finds no neighbour marked 1 when revisited: the same points, order and marks) and its search
  resumed at the last seed; `MRIlabelsInNbhd` of windows inside a byte, `int` or `float` volume and
  `MRIlabelBoundingBox` read straight from the voxel buffer (fs.volume's `IntFrame`; values within
  2^24, the general path beyond and for NaNs), the thalamus and cortex windows counted in one pass.
- Not ported yet (each ends with `mri_label2label: <what> is not ported yet (larmorx)`, status 1):
  `--usepathfiles` (`utils/path.cpp`'s tksurfer path files), `--srcmask` (`MRISloadSurfVals`,
  `MaskSurfLabel`), `--baryfill` (`LabelBaryFill`).

## 3. Defects

| ID | What FreeSurfer does | larmorx by default (`reproduce`: FreeSurfer's) |
|---|---|---|
| FS-1451 | `MRIScortexLabel` returns no label when no vertex is left as cortex; `MRIScortexLabelDECC` erodes it (`LabelMark` of a null label): crash, status 139 | `MRIScortexLabelDECC: no vertex of the surface is cortex`, status 1 (rule B: the crash is never reproduced by default) |
| FS-1452 | after the erosion and dilation no segment has an area of 1 mm2 or more: `labels[0]` of an array of null pointers is read: crash | `MRIScortexLabelDECC: no cortex segment of area 1 or more`, status 1 |
| FS-1453 | `LabelFillUnassignedVertices` counts a point with `vno >= nvertices` as unassigned but skips it in the loop that assigns (`vno <= nvertices`): a point at exactly the vertex count is left, and the mapping then stops at it (`ERROR: there is a vertex in the label that cannot be matched`, status 1; golden case 14) | assigned as the others (rule A), noted |
| FS-1454 | `--to-scanner` reads its template's header but never sets `ToScannerCoords`: the label is never converted | converted as the help says (rule A; golden case 25), noted |
| FS-1455 | `--label-cortex`'s `KeepHipAmyg01` read by `sscanf("%d")` into an uninitialised `int`: a word that is not a number leaves stack contents | a clear error, status 1 (rule B); `reproduce` 0, noted |
| FS-1456 | `--paint` skips the points farther than `dmax` (`continue`) but the target label keeps `n_points = srclabel->n_points`: the places after the painted points stay as `LabelAlloc` left them (vertex -1 at 0, 0, 0; all but the first then flagged as duplicates, so one such point is written), and each painted point takes `srclabel->lv[m].stat` (its place in the shorter list, not its own point's) | only the painted points, each with its own statistic (rule A; golden cases 15, 16), noted |
| FS-1457 | `--paint` uses the painted surface's vertex number in the source registration surface: a number beyond it (a painted surface with more vertices) or -1 (none found) reads outside the vertices | a clear error, status 1; `reproduce` status 139 |
| FS-1458 | `--sample`'s `ErrorExit(ERROR_NOFILE, "%s: could not load sampling surface %s", sample_surf_file)` passes one argument for two `%s`: on this machine glibc prints `error: <file>: could not load sampling surface (null) ` (the second argument a null pointer), status 255 (golden case 27) | `<program>: could not load sampling surface <file>`; `reproduce` the observed line |
| FS-1459 | a label that cannot be written: `ERROR: writing label file`, then `mri_label2label: Done`, status 0 | status 1 after the error line |
| FS-1460 | a missing object the next step dereferences: `--xfm` unreadable (`lta_transform->xforms`), `--surf-label2mask` or `--outmask`/`--outstat` with a vertex beyond the surface (`MRIwrite(NULL)`, `MRIsetVoxVal(NULL)`), an inversion that fails (`MRISlabelInvert`'s null), `--annot-fill-holes` with a hole label that cannot be made, `--baryfill` with a label vertex beyond the surface (`LabelBaryFill`'s `MRIgetVoxVal` of the null mask): crash | a clear error, status 1; `reproduce` status 139 |
| FS-1491 | `PathReadMany`'s point-line error branches `free(path)` and then `if (path) free(path)` again (and leave `points` behind): glibc 2.35 aborts with `free(): double free detected in tcache 2` (the 112-byte `PATH` block is a tcache block), status 134, before the `ErrorReturn` message; standard output's buffer is lost (golden case 51) | the message and `ERROR reading <f>`, status 1 (rule B: a crash is never reproduced by default); `reproduce` the abort |
| FS-1492 | `PathAlloc` refuses a negative count; the `ErrorReturn` format `size %d / line number %d` is given `num_points, fname, line_number`: the second `%d` prints the low 32 bits of `fname`'s address (a stack address: ASLR changes it; measured -1455653558, 1535262026, -1933386422 in three runs, `prog.py --extra`) | the line number, both modes, noted (memory contents never reproduced) |
| FS-1493 | `version` is an uninitialised `int` until a `VERSION` line: a path before it goes through `switch (version)` with no case taken: no point line is checked and each point takes the uninitialised `x, y, z, vno` (measured: vertex -1 and positions that the mapping could assign in one run and not in the next, so the program ended with status 1 or 0 with a path written) | `... no VERSION line before the path`, status 1 (rule B); `reproduce` vertex -1 and NaN positions (from their bits), noted; not a golden case (it varies) |
| FS-1494 | `PathIsPathFileStream`'s `line` is `malloc(1024)` never written when the first `getline` fails (an empty file: its first byte is memory contents, then not `#`); a folder: `fopen` succeeds, every `getline` fails with `EISDIR` without setting end-of-file, and `while (!feof(fp) && !found)` never ends (an `ErrorPrintf` each time) | the empty buffer taken as empty (not a path file); a folder an error, status 1, both modes |
| FS-1495 | `srcmaskfmt` stays `NULL` when `--srcmask` has no third argument: `MRISloadSurfVals` prints `as (null)` and `strcmp(typestring, "curv")` dereferences it: crash, status 139 (golden case 64) | the format from the file's name (`MRI_VOLUME_TYPE_UNKNOWN`: `mri_identify`), rule A; `reproduce` the crash |
| FS-1496 | `MRISloadSurfVals` sets `subjectsdir` from the environment only when it is given no surface; with `SrcSurfReg` it builds the curvature name from a null `subjectsdir`: `(null)/<subject>/surf/<hemi>.<file>` (golden case 65) | `SUBJECTS_DIR` from the environment (the function's own comment: "If the subjectsdir string is NULL, then it reads SUBJECTS_DIR from the environment"), rule A |
| FS-1497 | the `paint`/`w` branch ignores `MRISreadValues`' status: an unreadable file leaves `val` as `MRISread` set it (0) and the mask is all zeros (golden case 67: at threshold 0.5 no point is kept: `WARNING: MaskSurfLabel: no overlap between label and mask`, status 1) | `ERROR: could not read <file>`, status 1 (rule B) |
| FS-1498 | `MaskSurfLabel` copies `x, y, z, stat` from `lbl->lv[noverlap]` instead of `lbl->lv[n]` (the vertex from `lv[n]`): after the first point left out, each kept point carries an earlier point's position and statistic (golden cases 61-63, 66, 72; real head x1, x2) | each point's own (rule A), noted when they differ |
| FS-1499 | `if (numpathsread > 0)` prints the multiple-paths warning for any path; with none `paths` is `NULL` and `PathConvertToLabel(paths[0])` crashes (golden case 55) | the warning for more than one path (rule A, a message); no path `ERROR: <f> holds no path`, status 1 |
| FS-1500 | `LabelBaryFill(mris, srclabel, delta)` never uses `delta`: its loops step by the literal `.1` | steps of `delta` (rule A: the help and the printed `delta = ` say it controls the fill; no recon-all or fMRIPrep call uses `--baryfill`), noted; a step not above 0 an error in both modes (it would never end) |
| FS-1501 | `double delta;` uninitialised; `sscanf("%lf")` of a word leaves it, and `printf("delta = %lf\n", delta)` prints stack contents | an error, status 1 (rule B); `reproduce` `delta = 0.000000` (the fill never reads it), noted |
| FS-1502 | `MRISlabel2Mask` sets `MRIsetVoxVal(mask, -1, 0, 0, 0, 1)` for a point at vertex -1: 4 bytes before the mask's voxels (the high half of the heap block's size field); `MRIfree` then makes glibc abort, `double free or corruption (out)`, status 134 (golden case 81; real head x6, 130,000 vertices: the same message) | the point left out of the mask (rule B), `reproduce` the abort (its message measured for both sizes) |

Also kept as FreeSurfer has them (the program's behaviour, documented): `--direct` with too few
arguments says `needs 1 argument` though it takes two; the volume mapping's `printf` of the xfm name
has no new line; `--surf-label2mask` refuses any further argument (`nargc != 3`).

Relay 67 (2026-12-20): the golden cases of relay 66 named their labels without a folder, so
`LabelWrite` put them into `sd/<target subject>/label/` and the test hashed them as absent: its
hash covered the messages, not the labels (the 888 replays compared the labels). Every label output
is now named `./<name>` (one case keeps a plain name and is read from the subject's folder); the
mistake is the probe's, not the port's (the replays had compared every label byte for byte).

## 4. Measurements

- Replays (build `e53cfa10`, 2026-12-20 01:12-01:55): every recorded `mri_label2label` step of the 12
  heads, 888 steps, reproduced in `reproduce` and in the default (the labels byte for byte).
- Golden (relay 67): 93 cases (every option, the path files, the masks, `--baryfill`, `--direct`,
  `--annot-fill-holes`, the icosahedron, the errors), the official program's value `40ec7253...`
  equals the port's `reproduce`; `prog.py --extra` (7 cases on `ds000005-sub-01-classic`): all the
  official program's results. Relay 66's 48 cases: `ce74b4cc...` equal to the port's `reproduce` (`validation/probes/fs-label2label/prog.py --golden
  --compare`: 0 cases differ); Windows x64 the same (the cross-check, `TMP` behind a junction).
- Memory (one thread): 462 MiB against FreeSurfer's 514 for an `fsaverage` label; 294-311 against
  298-314 MiB for `--label-cortex` (ds000005 classic's `int` and ds005454 v8's `float` segmentation).
- Speed (2026-12-20 01:56-02:04, `validation/probes/fs-speed/time_steps.py`, both sides alternating in
  one boxed loop, 3 rounds, medians; the other agents' relays running, load 18-23): the cortex label
  and the first `fsaverage` label on ds000005 (classic) and ds005454 (v8), totals FreeSurfer 29.4 /
  25.3 / 25.1 s against the port's 11.1 / 9.6 / 9.4 s at 1 / 4 / 8 threads, the port faster in every
  step (cortex labels 4 to 5 times, `fsaverage` labels 1.2 to 1.4 times). Before this relay's speed
  work the port was slower (the cortex label 13.0 s against 9.3, a label 7.2 against 5.0 at one
  thread): `MRIScortexLabel` took 7.2 s (the per-call matrix inversion, the windows through the
  generic voxel reads, the segments' repeated passes), now 1.2 s; the reverse searches 4.1 s through
  the vertices, now 0.8 s through the positions (phases from the example `fs_label2label_phases`).
  The surface reads (three per `fsaverage` label, about 0.6 to 1.0 s each under that load) are now
  most of a label's time; fs.surf's reader is track D's.
- Speed again (2026-12-24, relay 83: a whole recon-all runs this program 74 times, 296 s of our stream's 4,724): the
  closest vertices come from the vertices kept by small cells of space (fs.surf's `nearest::VertexGrid`, the same vertex
  and distance), and the three surfaces are read for their positions, normals and neighbours alone (`look::read_to_look`).
  A label of `fsaverage` on ds000005 (BA1, left; both sides in turn, three rounds, medians, load 47): FreeSurfer 6.6 s,
  before 5.4 s, now 2.0 s; 385 MiB against 465 before and FreeSurfer's 512. The 72 recorded labels of each of two heads
  (ds000005, ds005454) are the recordings' files, byte for byte.
- Relay 82 of track D (2026-12-24): the reads (`freesurfer-surfio.md` §46) and the closest vertices by cells of 2 mm instead of 16 mm buckets
  (`nearest::VertexGrid`, the same answers) made an `fsaverage` label 1.9 s at 4 threads (load about 50), FreeSurfer's recorded step 3.0 s.
  Recon-all's classic stream runs the program 74 times.
