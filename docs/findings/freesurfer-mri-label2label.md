# FreeSurfer's `mri_label2label`: findings of the replica (track C, relay 66)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mri_label2label/mri_label2label.cpp`, `utils/label.cpp`, `utils/mrisutils.cpp`,
`utils/mrisurf_defect.cpp`, `utils/icosahedron.cpp`, `utils/mri.cpp`; `docs/freesurfer/README.md`).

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
| FS-1460 | a missing object the next step dereferences: `--xfm` unreadable (`lta_transform->xforms`), `--surf-label2mask` or `--outmask`/`--outstat` with a vertex beyond the surface (`MRIwrite(NULL)`, `MRIsetVoxVal(NULL)`), an inversion that fails (`MRISlabelInvert`'s null), `--annot-fill-holes` with a hole label that cannot be made: crash | a clear error, status 1; `reproduce` status 139 |

Also kept as FreeSurfer has them (the program's behaviour, documented): `--direct` with too few
arguments says `needs 1 argument` though it takes two; the volume mapping's `printf` of the xfm name
has no new line; `--surf-label2mask` refuses any further argument (`nargc != 3`).

## 4. Measurements

- Replays: every recorded `mri_label2label` step of the 12 heads (888), both modes: see the record
  (`docs/validation/freesurfer-mri-label2label.md`).
- Golden: 48 cases (every option the port runs, the errors), the official program's value
  `ce74b4cc...` equals the port's `reproduce` (`validation/probes/fs-label2label/prog.py --golden
  --compare`: 0 cases differ).
- Speed (2026-12-20 01:0x-01:2x, `validation/probes/fs-speed/time_steps.py`, both sides alternating
  in one boxed loop, 3 rounds, medians; two other agents' runs on the machine, load 14-22): steps
  `--label-cortex` and the first `fsaverage` label on ds000005 (classic) and ds005454 (v8), totals
  FreeSurfer 34.1 / 30.7 / 32.0 s against the port's 19.3 / 17.6 / 17.6 s at 1 / 4 / 8 threads
  (before the `float` segmentation's fast path: the v8 cortex step 8.3 s against 11.3). The
  phases (example `fs_label2label_phases`): the surface reads dominate the mapping (about 0.6 to
  1.0 s each under that load, three per step); `MRIScortexLabel` 7.2 s at first, 1.2 s with the
  matrix made once, the windows from the buffer and the queue fill; the reverse searches 4.1 s
  through the vertices, 0.8 s through the positions.
