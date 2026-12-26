# Provenance: larmorx-workbench

**Clean-room implementation. No Connectome Workbench code was used.**

Connectome Workbench is distributed under the GNU GPL (version 2 or later), so larmorx's main package carries a clean
room of the commands of `wb_command` that fMRIPrep runs (CLAUDE.md rule 1, `docs/licensing.md`); the exact replica is the
`larmorx-gpl` package's. This crate was written from 2026-12-24 by implementers who never opened Workbench's source
(`reference_src/workbench/`, `tags/workbench-*`, the official build's folder `oracles/workbench-*/build/`, its repository
on the web), Qt's (`tags/qt5compat-*`, `tags/qtbase-*`), the replica (`crates-gpl/`), the findings written from the source
(`docs/findings/workbench.md`, the restricted sections of `docs/findings/upstream-defects.md`), `docs/parts/`, or what the
replica's author wrote to judge a clean room (`parity/workbench_ties.py`, `workbench_values.py`, `workbench_content.py`,
`workbench_single.py` and `validation/investigations/workbench/`: run, never read; of the last folder `lines.py`, `chain.py`
and `timing.py`, which start the suites' lines, were open until 2026-12-25). Its only inputs were:

| Input | What it gave |
|---|---|
| `specs/wb-command.md` and the thirteen `specs/wb-<command>.md` (Workbench 2.2.1) | the behaviour: the command line, files, messages, what each command computes, the thresholds it is judged by |
| `docs/api/workbench.md`, `docs/findings/workbench-versions.md`, the texts of `larmorx_core::defects` for WB-01 to WB-40 | the options in words, the defects by what one sees of them |
| Black-box runs of the official program 2.2.1 for Linux (`oracles/workbench-2.2.1/official/`): its answers to small files made for a question (`validation/investigations/workbench-cleanroom/`) | what the XML reader accepts (references, line ends, declarations, attributes given twice), palettes' texts one by one, label tables, completion hints, the structures' names (`texts.py`); the single-precision arithmetic of a triangle's nearest place, bit for bit, the order in which edges and triangles are asked, the cells a search begins in, how spheres are scaled (`triangle.py`); marked "(observed)" or "(measured)" in the code; how matrices are inverted and places taken to voxels (`places.py`, `matrices.py`), the step along a surface across an edge (`across.py`), the order in which approximate distances spread, where the points stand that a voxel of the ribbon is divided into (`points.py`), each bit for bit; from which voxels a half-line is asked (`reach.py`), which triangle decides the side of a voxel nearest to a vertex (`signs.py`), the queue of the approximate distances (`ways.py`), the search behind `-linear` (`hidden.py`), a triangle's area by the program's own `-surface-vertex-areas` (`areas.py`), when a leaning grid gets a qform (`qforms.py`), and the order and precision in which weights and means are worked out, by trying variants until no bit differed (2026-12-25) |
| The suites' open modules (`larmorx_validation.parity.workbench*`: command lines and the small files they run on), and, until 2026-12-25, `lines.py`, `chain.py`, `timing.py` | the lines the crate is judged on |
| Published descriptions: textbook geometry (the nearest place of a triangle by its regions; boxes in a tree; Morton's curve), XML 1.0 (W3C), RFC 1950, 1951, 1952 and 4648, the GIFTI format 1.0, the NIfTI-1 and NIfTI-2 headers, Unicode's character data; cubic B-spline interpolation (Unser 1999), shortest ways from many starts (Dijkstra 1959), sets joined and found (Tarjan 1975) | the file formats and the methods |
| larmorx's own Apache-2.0 code: `larmorx-core`, `larmorx-io`, the local time of `larmorx-fs-core` (a clean room too) | C's number formats, vectors, threads, notices, gzip, the date in a volume's extension |

## Choices of its own

- `deflate`: a compressor for arrays of 4-byte numbers (codes by frequency, runs of one number, copies of the upper three
  bytes of whole numbers), textbook methods (Huffman 1952; RFC 1951). The compressed bytes differ from Workbench's.
- `nearest`: a tree of boxes, eight to a node, over triangles put in order by halving their box across its longest side;
  neighbouring points look for the boxes near them together, each begins with its neighbour's leaf. Workbench's own
  search divides space into eight again and again; the two give the same triangle, but where several are equally near and
  their answers differ, or one counts that reaches out of its own corners. For those points alone `cells` asks in Workbench's
  order, as the specification describes it (`specs/wb-surface-sphere-project-unproject.md` §5.3).
- `queue`: one heap for everything that waits with a number (voxels, vertices), with the moves that the specification gives
  for the search's cells, because they decide between equal ones.
- `ops/dilate`: for `-linear` the pairs of vertices are looked at from the steepest on, and only a pair that could count is
  searched for.
- `gifti`: one pass over a file's text, then its arrays decoded side by side; written in pieces that are compressed and
  put into base64 side by side.
- `ops/region`: the parts of a region by joining the two ends of each edge, one pass over the edges.
- `geodesic`: the ways along a surface from many vertices at once, each search with its own small tables; `weights`: the
  dilation and the resampling both make lists of vertices and weights once and use them for every column.
- `ops/distance`: exact distances in blocks of neighbouring voxels; the approximate ones by two passes over the volume, row
  by row, where the band of exact distances keeps inside and outside apart (else voxel by voxel in Workbench's order).
- `ribbon`, `ops/mapping`: the points of a voxel are tested against a face together; each vertex's voxels and weights are found
  once and used for every volume, which are read and summed side by side.
