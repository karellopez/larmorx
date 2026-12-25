# The clean room of FreeSurfer's surfaces, compared with FreeSurfer 8.2.0

`larmorx-fs-surf` ([`crates/larmorx-fs-surf/`](../../../crates/larmorx-fs-surf/PROVENANCE.md)), written from
[`specs/freesurfer-surfio.md`](../../../specs/freesurfer-surfio.md) alone, beside FreeSurfer's compiled library as a black box: the prebuilt probe
`fs_surfio_probe` through the open folder [`../freesurfer-surfio-probe/`](../freesurfer-surfio-probe/README.md), whose `compare.py` runs both under the same
commands (§170 and §171 of the spec).

`candidate/` is a small program over the crate that takes the probe's commands (they are the crate's own test module,
`crates/larmorx-fs-surf/tests/surf_cmd/`, which its golden cases run too).

```sh
cd validation/investigations/freesurfer-cleanroom-surf/candidate && cargo build --release
P=<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-surfio-probe/compare.py compare \
  --probe $P --candidate <the candidate> --scratch <scratch>/surf --mode reproduce --seed 7   # then --mode fix; seeds 13 and 101
```

`forms.py` (the same options) compares the other formats as other programs may write them: text, VTK, `.geo`, `.tri`/`.ico` and STL files with comments, other layouts, vertices taken out, numbers missing or too many.
2026-12-24: 500 files a seed: seeds 5, 7, 13, 101 and 909 in both modes and 6, 8 to 12 with `reproduce`: none unexplained; the probe's groups `sgwr`, `scwr` and `sgii` (its seeds 7, 13, 101): none either.

## Results (2026-12-23)

Every line identical, but where FreeSurfer crashed or read memory it never wrote, and where the candidate noted a corrected defect (the plan's
rule). Each cell: identical / allowed (a defect noted) / FreeSurfer did not finish or its line depends on memory; unexplained: 0 in all.

| group | calls | seed 7, `reproduce` | seed 7, `fix` | seed 13, `reproduce` | seed 13, `fix` | seed 101, `reproduce` | seed 101, `fix` |
|---|---|---|---|---|---|---|---|
| `stri`, triangle files read | 260 | 253 / 6 / 1 | 231 / 28 / 1 | 256 / 4 / 0 | 232 / 28 / 0 | 256 / 4 / 0 | 229 / 31 / 0 |
| `squa`, quadrangle files read | 200 | 179 / 0 / 21 | 151 / 28 / 21 | 177 / 0 / 23 | 148 / 29 / 23 | 175 / 0 / 25 | 147 / 28 / 25 |
| `snam`, names | 251 | 244 / 1 / 6 | 231 / 14 / 6 | the same | the same | the same | the same |
| `swri`, surfaces written | 225 | 225 / 0 / 0 | 217 / 8 / 0 | 225 / 0 / 0 | 215 / 10 / 0 | 225 / 0 / 0 | 221 / 4 / 0 |
| `srwt`, read and written again | 140 | 139 / 1 / 0 | 139 / 1 / 0 | 140 / 0 / 0 | 140 / 0 / 0 | 140 / 0 / 0 | 137 / 3 / 0 |
| `spos`, positions alone | 125 | 125 / 0 / 0 | 81 / 44 / 0 | 124 / 1 / 0 | 90 / 35 / 0 | 124 / 1 / 0 | 81 / 44 / 0 |
| `srules`, fixed cases | 98 | 83 / 3 / 12 | 63 / 20 / 15 | the same | the same | the same | the same |
| `sreal`, two heads' surfaces | 36 | 36 / 0 / 0 | 36 / 0 / 0 | the same | the same | the same | the same |

The counts of vertices, faces and edges (`count`, larmorx's own command) agree with numpy's distinct pairs on 958 random surfaces of these groups
and on the `orig.nofix` and `orig` of the two recorded heads (`euler.py`).

**What a read computes and the steps the surface programs repeat (§171)**, on the probe's build of the same day (`f5ebc294`), relay 9. Each cell as above: identical /
allowed / did not finish or memory; unexplained: 0 in all; the seed 909 too (`smread` 197, `smnbr` 166, `smkind` 221, `smstep` 230, `smrules` 79, `smreal` 20 identical).

| group | calls | seed 7, `reproduce` | seed 7, `fix` | seed 13, `reproduce` | seed 13, `fix` | seed 101, `reproduce` | seed 101, `fix` |
|---|---|---|---|---|---|---|---|
| `smread`, what a read leaves | 200 | 194 / 0 / 6 | the same | 191 / 0 / 9 | the same | 193 / 0 / 7 | the same |
| `smnbr`, neighbours | 200 | 168 / 6 / 26 | the same | 169 / 1 / 30 | the same | 164 / 3 / 33 | the same |
| `smkind`, every kind of surface | 240 | 225 / 0 / 15 | the same | 215 / 0 / 25 | the same | 225 / 0 / 15 | the same |
| `smstep`, the steps in any order | 240 | 229 / 1 / 10 | the same | 231 / 0 / 9 | 230 / 1 / 9 | 224 / 0 / 16 | 223 / 1 / 16 |
| `smrules`, fixed cases | 127 | 79 / 0 / 48 | the same | the same | the same | the same | the same |
| `smreal`, two heads' surfaces | 20 | 20 / 0 / 0 | the same | the same | the same | the same | the same |

The same six groups with `SURF_THREADS=4`, with `SURF_ARRANGED=1` (the vertices numbered along a curve while the steps run) and with both: the same lines, every one. (`compare.py`
starts a candidate with an environment of its own: a two-line script that sets the variables and runs the program is the candidate then.)

## Speed (first estimates, a busy machine, one thread on both sides)

One surface of 123,000 vertices (`lh.white` of a recorded head, 4.4 MB), the fastest of 20 calls:

| | larmorx | FreeSurfer 8.2.0 |
|---|---|---|
| read as `MRISread` (`mris_read`) | 14 ms | about 900 ms of processor time |
| the file's contents alone (`read_contents`) | 3 ms | (no such function) |
| vertices, faces and edges (`counts`) | 9 ms | about 900 ms (`MRISread`, then the count) |
| written (`mris_write`) | 4.5 ms | about 130 ms |

FreeSurfer's reader also computes every vertex's neighbours to 3 hops, distances, areas and normals; larmorx makes each when a program asks for it (but
the normals' sums, which decide whether a vertex moves). `fs-surf-candidate time read|contents|counts|write <times> <file>`; FreeSurfer's: a batch of six
`srd hash` lines less a batch of one.

**The steps** (`THREADS=<n> fs-surf-candidate time steps <times> <file>`; FreeSurfer's: `smp` lines with the step 1 and 6 or 11 times, processor time, `fssteps.py`), the same
surface, milliseconds, load 30 to 45:

| step | larmorx, 1 thread | 4 | 8 | FreeSurfer, 1 thread |
|---|---|---|---|---|
| read with every measure (`read_shape`) | 158 | 166 | 120 | about 780 |
| the metric properties | 13 to 33 | | | 116 |
| the vertex normals alone | 12 | | | 104 |
| three rings' distances | 12 to 26 | 8 | 7 | 196 (two of its steps) |
| onto a sphere | 4 to 10 | | | 31 |
| the metric properties of the sphere | 32 | | | 207 |
| a vector averaged, a pass | 0.27 | 0.24 | 0.19 | 0.94 |
| the positions averaged 10 times | 4 to 7 | 5 | 4 | 206 |

(The parts of the metric properties, the least of 20 runs: normals 4.9, box 0.2, distances 3.1, faces 2.2, vertices' areas 0.9, mean distance 1.6 ms.)

**Why the vertices are arranged as they are** (`layouts/`: `fs-surf-layouts <surface> <passes>`): a vector per vertex averaged over the first ring of the same surface, 64 passes, milliseconds a
pass, load about 36; every layout gives the same bits.

| layout | 1 thread | 4 | 8 |
|---|---|---|---|
| three columns, the file's order of vertices | 1.30 | 1.12 | 1.37 |
| four floats a vertex, the file's order | 0.93 | 1.00 | 0.87 |
| four floats, along a curve in space | 0.76 | 1.25 | 0.99 |
| the same, in blocks of 4,096 by the number of neighbours | **0.42** | 0.44 | 0.31 |
| the same, each block a tile with 8 rings around it, 8 passes at once | 0.69 | 0.32 | **0.18** |
| four floats, numbered by breadth | 0.93 | 1.34 | 3.05 |
