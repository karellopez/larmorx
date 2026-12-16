# FreeSurfer's `mris_extract_main_component`: findings of the replica (track C, relay 64)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mri_mc/mris_extract_main_component.cpp` and `utils/mrisurf_deform.cpp`; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_extract_main_component/` (queue
item 3.4-14) on fs.deform's `src/extract.rs` (`MRISextractMarkedVertices`,
`MRISextractMainComponent`). recon-all runs it twice per subject, right after `mri_tessellate`:
`mris_extract_main_component ../surf/lh.orig.nofix ../surf/lh.orig.nofix` (in place) and the same
with `rh.`.

## 1. How it runs

- `main`: fewer than three `argv` entries: `usage_exit(-1)` (the help on standard output, status
  255); no option parsing at all (no `handleVersionOption`, no `getAllInfo`). `MRISread(argv[1])`
  (with `dotkrRasConvert` true); `NULL`: `ErrorExit(ERROR_NOFILE, "%s: could not load surface %s")`.
  Then `MRISextractMainComponent(mris_in, 0, 1, 0)`, `MRISwrite(mris_out, argv[2])` with its answer
  ignored, both surfaces freed, `\ndone\n\n` on standard error, `return 0`.
- `MRISextractMainComponent` (verbose, `WHICH_OUTPUT` is `stderr`): `MRISclearMarks`, then for each
  vertex `vn0` in order whose `marked` is 0 a new number `count` is stored in its `marked`, and the
  loop `while (found)` sweeps over **every** vertex: an unmarked vertex whose 1-hop list
  (`vnum` entries of `v`) holds a vertex marked `count` takes `count`. The fixed point is the set
  of unmarked vertices from which a chain of "a neighbour in my own list" reaches `vn0`. The port
  gets the same set in one pass: a search from `vn0` over the reverse lists (for each vertex `s`,
  the vertices that list `s` among their 1-hop neighbours), taking only vertices still at 0. The
  read's lists are symmetric, so this is the ordinary component; the reverse lists keep the
  equality for any list. FreeSurfer's cost is a sweep over all vertices per growth step per
  component (and one more over all vertices and faces per component for the counts); the port's
  is linear.
- The counts of each component, as FreeSurfer computes them right after numbering it: the vertices
  whose `marked == count` (`nv`), `ne` the sum of their `vnum` then `/ 2` (integer division),
  `nf` the faces whose `v[0]` is marked `count`, the centre `cx += x` in `float` in vertex order then
  `cx /= nv` (a `float` division by the `int` converted). Later components never change an earlier
  component's marks, so the port sums every component in one pass in vertex order: the same
  additions in the same order.
- The main component is the first with the largest `ncpt` (`max_nbr < ncpt`). Then each vertex's
  mark becomes 0 when it equals `max_c`, else 1, and `MRISextractMarkedVertices` makes a new surface
  (`MRISalloc` with the input's counts): the unmarked vertices (coordinates, original coordinates
  through `MRISsetOriginalXYZ`, `t`, normals, `c`, the values and curvatures; `border` 0), the faces
  with no marked vertex, each kept vertex's faces (`triangleMarked` is any vertex marked) and 1-hop
  neighbours kept, `nsizeMax` 1 and `MRIS_setNsizeCur(.., 1)`; `useRealRAS`, `vg`, `status`,
  `origxyz_status` copied, `type` `MRIS_TRIANGULAR_SURFACE`; **not** the command lines, the
  Talairach transform or the group-average area. `mrisCheckVertexFaceTopology` is a macro that
  returns true. So the output holds no command-line tag (the input's `mri_tessellate` line is
  lost) and is always a triangle file (or the format of its name).

## 2. Defects (register rows in track C's HANDOFF, relay 64)

- **FS-1396** (class e, rule A): `MRISwrite`'s answer is ignored, so an output that cannot be
  written (a missing folder; an STL file, whose writer answers 0 for not written and says nothing)
  ends with `\ndone\n\n` and status 0 (golden cases 13 and 14). larmorx: status 1 after the writer's
  messages, noted; `reproduce` FreeSurfer's (as for `mri_segment`, `mri_cc`, `mri_make_uchar` and
  the other programs that ignore a failed write).
- **FS-1397** (class c, rule A): the component numbers are stored in `VERTEX::marked`, a `short`
  (`include/mrisurf_FACE_VERTEX_MRIS_generated.h`), and compared with the `int` `count`. From
  `count` 32,768 on the stored number is `count - 65,536` (negative), so the sweep's
  `vp2->marked == count` never holds: the component keeps its first vertex only (`ncpt` 1), the
  counts' pass finds no vertex (`nv` 0, so `0.0f / 0` gives the x86 default NaN, printed `-nan`)
  and each later vertex becomes a component of its own. At 65,536 the stored number is 0 (the
  vertex stays unmarked but the outer loop has passed it); from 65,537 the stored numbers equal
  earlier components' (1, 2, ...), and the last step keeps every vertex whose stored number equals
  `max_c`. So the main component is the largest of the first 32,767, and a large component whose
  first vertex comes later is shattered. Measured (`validation/probes/fs-extract-main/prog.py
  --extra`, case `many`: 32,769 tetrahedra, then an octahedron of 6 vertices): see §3. larmorx:
  whole numbers by default (the octahedron kept), noted when a surface has more than 32,767
  components; `reproduce` FreeSurfer's (the same streams and output as the official program).

- The licence check (`chklc`) of FreeSurfer's first surface read leaves `errno` at 0 (reading the
  licence file), after `__MRISapplyFSGIIread` has looked for `<input>.gii` (an `ENOENT`): so an
  error of the read (a coordinate that is not finite: `<argv[0]>: vertex <v> y coordinate nan!`,
  status 251) has no `strerror` line before it. fs.surf's read and write called the check without
  the environment, which leaves `errno` (made for the surface probe's harness, which sets the side
  door `SURFER_SIDEDOOR`); relay 64 makes both take the environment (`chklc_env`: 0 at the first
  check unless the side door is set), with fs.surf's tests unchanged. The program's name
  (`Progname`) is set from `argv[0]` before the read: its errors name it.

## 3. Validation

- The 24 recorded steps (12 runs, both hemispheres): REPRODUCED in both modes (one component each:
  the outputs' bytes but the `created by` line). The standard error of ds000005 sub-01's left
  hemisphere is FreeSurfer's (119,308 vertices, `X=-14`).
- 16 golden cases (`tests/mris_extract_main_component_golden.rs`): `reproduce` gives the official
  program's value `cb3f975b...` (`prog.py --golden`); the default `aef56a72...` (FS-1396 in
  cases 13 and 14).
- `prog.py --extra`: the cases the golden test cannot hold (see the validation record).

## 4. Speed and memory

The read (`MRISread`: the 3-hop neighbourhoods and their distances) is fs.surf's and takes most of
the time: 0.35 s of the port's 0.41 s on ds000005 sub-01's `lh.orig.nofix` (119,308 vertices) at
one thread (`examples/fs_extract_main_phases.rs`, relay 64). FreeSurfer's `MRISextractMarkedVertices`
allocates a second surface of the input's counts (`MRISalloc`) and copies the kept vertices into
it; a faithful copy cost the port 0.116 s and 115 MiB (its records are larger than C's: a vertex
496 bytes, its topology 112 with four `Option<Vec>`s, a face 80), so the program needed 0.48 s and
276 MiB against FreeSurfer's 0.45 s and 230 MiB (over the memory rule's 262 MiB). The program
therefore makes the main component in the input's own arrays (`extract_marked_vertices_owned`:
each kept vertex, its topology and each kept face moved to its new place, everything the copy does
not copy reset, the places past the kept ones reset): the same surface field by field
(`tests/extract_owned.rs`, both modes), 0.057 s and 1 MiB, the whole program 0.41 s and 160 MiB;
each vertex's face and neighbour lists then filtered in their own buffers (no allocation per
vertex): 0.04 s.
Releasing only the input's distances before the copy saved 20 MiB but cost 0.05 s (the freed
small buffers returned to the system, then the copy's pages faulted in again): not kept. The
figures at 1, 4 and 8 threads on the recorded calls and the memory test are in the validation
record `docs/validation/freesurfer-mris-extract-main-component.md`.
