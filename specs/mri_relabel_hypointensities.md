# `mri_relabel_hypointensities` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-01). Written by the replica's author (track F, relay 2) as the spec writer, for the clean room, which works from this file, the
library modules' specs and black-box runs of the official program only: `specs/freesurfer-surfio.md` (the surface read, vertex normals, the table of vertices by
cells and its closest vertex, the signed distance to a surface), `specs/freesurfer-io.md` (volumes), `specs/freesurfer-volume.md` (a voxel in tkregister RAS),
`specs/freesurfer-core.md` (the version options, `ErrorExit`).

"Prints" is standard output; "reports" is standard error. recon-all runs `mri_relabel_hypointensities aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz` once a subject, in
`mri`: cortex labels inside the white surface are lesions or dark white matter, not cortex.

## 1. The command line

`mri_relabel_hypointensities [options] <segmentation> <surfaces' folder> <output>`. The version options first. Then the options while the next argument starts with `-`, without case:
`lh` or `lh-only` (prints `only processing left hemisphere`), `rh` or `rh-only` (`only processing right hemisphere`; with both, no hemisphere), `debug_voxel <x> <y> <z>` (prints `debugging voxel (<x>, <y>,
<z>)`, no other effect; FS-1645), `--version` (after others: the version reported, status 1), `--help` and any other option starting with `?` or `U`: the usage reported (`usage: <prog> [options]
<input aseg> <surface  directory> <output aseg>`), status 1; anything else reports `unknown option <argument>`, status 1. Fewer than two arguments left: the usage, status 1 (FS-1643). Arguments
after the third are ignored.

## 2. The run

1. The segmentation read (failure: `<prog>: could not read input segmentation <file>`, `ERROR_NOFILE`, status 255).
2. For `lh` (cortex 3), then `rh` (cortex 42), those asked for: prints `reading input surface <folder>/<hemi>.white...`; read (failure: `<prog>: could not read surface file <file>`, status 255); prints
   `relabeling <hemi> hypointensities...`; every voxel labelled 78 or 79 becomes 77; then each voxel of the hemisphere's cortex (its value cut to a whole number: 3.4 is 3) is tested on its own:
   - its tkregister RAS position `p` (doubles from a float product); the closest vertex among those in the 8 mm cells around it (`specs/freesurfer-surfio.md`: a table of the current positions at a
     resolution of 8, no global search);
   - with a vertex: `d = p - vertex` (each difference in double, kept as a float), `dot = normal . d`, `dist = |d|` in float; the voxel becomes 77 when `dot < 0` and `dist > 1`;
   - without one: FS-1647.
   (FreeSurfer computes the signed distance to the surface over the whole volume for each hemisphere asked for, needed or not: **a surface that does not cross the volume ends the program**, FS-608's messages, status 1, also where no voxel has its cortex's label.)
   Prints `<n> voxels changed to hypointensity...`.
3. Twice: every voxel labelled 77 with a voxel labelled 3 at one of its six faces becomes 3; otherwise one with a 42 becomes 42; the neighbours as they stood before the round (a face at the volume's border is
   the voxel itself). Prints `<n> hypointense voxels neighboring cortex changed` (both rounds').
4. The output written in the segmentation's type and geometry; status 0 (FS-1644).

## 3. Threads

FreeSurfer runs the relabelling on one thread; each voxel's test depends on nothing the program changes, so any order gives the same.

## 4. The defects (`larmorx_core::defects`)

- FS-1643: without the output: FreeSurfer does all its work and crashes writing it (status 139 **(observed)**); larmorx reports the usage, status 1; `reproduce` the crash.
- FS-1644: an output that cannot be written: status 0; larmorx status 1.
- FS-1645: `-debug_voxel` without its three numbers: a crash (status 139); larmorx reports `mri_relabel_hypointensities: option <option> needs a column, a row and a slice`, status 1.
- FS-1646: a surface's name of 1,024 bytes or more: an abort (status 134); larmorx keeps it.
- FS-1647: a cortex voxel without a vertex near (more than 8 to 16 mm from all): FreeSurfer computes the signed distance to the surface (negative inside) and asks for one that is at once not above 0 and
  above 1: such a voxel is never changed, though its comment says it is assumed to be a hypointensity. larmorx makes it 77 by default when the voxel lies inside the surface (rule A).
  **Inside is a matter of the surface alone** (decided in relay 58, for the ninth clean-room chain's question): a line from the voxel through the surface decides it, not FreeSurfer's distance volume, whose interior is filled in from outside **within the volume**: where a corner of the volume lies inside the surface the fill runs in there and no voxel counts as inside any more. Measured: on ds005003's segmentation, whole and cut through the hemisphere at six places (43,444 to 31,247 such voxels), both ways give the same labels; on made balls that hold a corner of the volume the
  distance volume changes none of 3,417 voxels, the line all of them; a volume that lies inside the surface altogether has no distance volume at all (FS-608). No recorded head has such a volume.

## 5. Validation plan (for the clean room)

- The 18 recorded calls: the file each run left (its bytes uncompressed) and the official program's streams; on every third run `-rh`.
- Black-box cases on a segmentation of 28 by 26 by 24 voxels of 2 mm with every label concerned and spheres of radius 25 and 20 mm (voxels deep inside), 10 and 5 mm: the hemispheres, the failures, the usage.
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against its peak.
