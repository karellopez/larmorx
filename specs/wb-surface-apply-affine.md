# `wb_command -surface-apply-affine` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 1) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-surface-apply-affine <in-surf> <affine> <out-surf> [-flirt <source-volume> <target-volume>]`

| Name | Kind | Text |
|---|---|---|
| `in-surf` | surface file | the surface |
| `affine` | text | the affine's file |
| `out-surf` | surface file, output | the result |
| `-flirt` | texts `source-volume`, `target-volume` | the affine is FLIRT's between these two volumes |

The surface is read before the affine, the affine before the source volume, that before the target.

## 1. The affine's file

Text: twelve numbers, separated by white space, in rows of four (as C++'s streams read a `float`:
`specs/wb-command.md` §7, `ASCII`). Line ends count as white space, and what follows the twelve
numbers and the fourth row is ignored.

- no such file, or an empty name: `affine file '<name>' does not exist`; it cannot be opened: `error
  opening file '<name>' for reading`; fewer than twelve numbers, or a folder: `error while reading file
  '<name>'`.
- When a thirteenth number follows, the four are read, and unless they are 0 0 0 1 the WARNING `fourth
  row of affine '<name>' is not equal to 0 0 0 1`; they are never used.

## 2. The transform

Without `-flirt` the matrix M maps millimetres to millimetres (NIfTI's world coordinates). With it, for
FLIRT's matrix F, with S the volumes' matrices from indices to millimetres and L those from indices to
FLIRT's coordinates (`specs/wb-command.md` §9), in single precision:

M = S_target · L_target⁻¹ · F · L_source · S_source⁻¹

multiplied from the left; each product's element is the sum, in `double`, of four `float` products. The
inverses are Gauss-Jordan eliminations with row pivots in `float`. A singular matrix is not refused.

Each vertex p becomes x·p₀ + y·p₁ + z·p₂ + t, with x, y, z, t the columns of M, in `float`, added from
the left.

The output is the input's surface with the new coordinates and everything else as it was: metadata,
label table, triangles, order of the arrays. A mirroring matrix does not turn the triangles over.

Volumes: their headers' messages appear twice for each file (its two matrices are made one after the
other).

**Judging a clean room** (proposed): coordinates within 1e-5 of the largest coordinate's size (relative), which is
some 40 times the rounding of the arithmetic above; the replica gives them bit for bit. A singular or
not finite matrix: the same vertices are finite. Speed: 123,004 vertices take Workbench 0.5 s on any
number of threads, nearly all of it reading and writing.
