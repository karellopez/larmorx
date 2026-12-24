# `wb_command -surface-affine-regression` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-surface-affine-regression <source> <target> <affine-out>`

The affine that brings the vertices of *source* nearest to those of *target*, a surface on the same mesh:
least squares of the coordinates' differences. sMRIPrep uses it before MSM, to start the registration.

## 1. The arguments

`<affine-out>` is a text for the parser, not an output (it stands in no metadata and has no check of its
name). The surfaces must have the same mesh (`specs/wb-surface-sphere-project-unproject.md` §1): else
`input surfaces must have vertex correspondence`.

## 2. What it computes

The 3 x 4 matrix A that minimizes the sum over all vertices of |A (s, 1) - t|², from the normal equations:
the 4 x 4 matrix of the sums of products of (x, y, z, 1) of *source* and the 4 x 3 one of these with
*target*. Workbench multiplies in `float`, sums in `double`, eliminates in `double` with row pivots, and
keeps the result as `float`. Vertices that no triangle uses count.

**WB-17**: when *source* lies in a plane, or a coordinate is no number, the equations have no single
answer: Workbench writes whatever its elimination leaves (or `nan`) and succeeds. Corrected: an error,
`the source surface lies in a plane or has vertices that are no numbers: no affine can be computed from
it` (when a coordinate's part that the others do not explain is below 1e-9 of its sum of squares).

## 3. The output

A text of four rows of four numbers, the last `0 0 0 1`: ten decimals, two blanks between them, line feeds.
It is a world matrix, from millimetres to millimetres. An existing file is replaced, also one that may not be
written. What cannot be made: `error opening file '<name>' for writing`. **WB-16**: an empty folder of
that name is deleted and replaced by the file; corrected: that error.

## 4. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): each number within 1e-5 of the largest of its row, and the moved source's vertices within 1e-3 mm, on the
suite's lines whose source is no thinner than a hundredth of its width (a thinner one leaves an axis open: only that there is
an affine) and on three recorded heads. Workbench runs it on one thread; reading the two files is nearly all of its time.
