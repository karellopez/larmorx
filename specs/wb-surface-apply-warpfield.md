# `wb_command -surface-apply-warpfield` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 3) as the spec writer. The command line, the files,
volumes with their values (§9.1, §9.2) and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-surface-apply-warpfield <in-surf> <warpfield> <out-surf> [-fnirt <forward-warp>]`

Moves each vertex by a field of displacements. A surface needs the inverse of the field that moves the volume it lies in.
sMRIPrep has an interface for it; none of fMRIPrep 25.2's workflows runs it.

1. *in-surf* is read. With `-fnirt`, the headers of *warpfield* and then of *forward-warp*: for each its matrix and FSL's
   coordinates (`wb-command.md` §9, with the WARNINGs of the matrix twice: both ask for it).
2. *warpfield* is read with its values. Other than three maps: `volume file '<x>' has the wrong number of subvolumes for a
   warpfield`; several components: `volume file '<x>' has multiple components, which is not allowed in a warpfield`.
3. With `-fnirt` the field's numbers are displacements in FSL's coordinates of its own grid, towards the image
   *forward-warp* is on: for each voxel, its place in the field's FSL coordinates plus the three numbers is a place in
   *forward-warp*'s FSL coordinates, which that image's matrix (sform times the inverse of the FSL one) brings to
   millimetres; less the voxel's own place in millimetres this is the displacement. Without the option the numbers are
   displacements in millimetres along x, y and z.
4. Each vertex plus the displacement at its place: trilinear, for each of the three maps (the enclosing voxel's in a
   volume of one slice). A vertex outside (more than 0.01 voxels beyond the outermost centres): `surface exceeds the
   bounding box of the warpfield`, and nothing is written.
5. *out-surf*: *in-surf* with the new coordinates, everything else kept (`wb-command.md` §7.2).

Judging a clean room. Decided 2026-12-24 (`specs/wb-command.md` §10): every coordinate within 1e-4 mm, on the suite's lines. Most of the time is the files.
