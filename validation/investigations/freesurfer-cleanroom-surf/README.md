# The clean room of FreeSurfer's surfaces, compared with FreeSurfer 8.2.0

`larmorx-fs-surf` ([`crates/larmorx-fs-surf/`](../../../crates/larmorx-fs-surf/PROVENANCE.md)), written from
[`specs/freesurfer-surfio.md`](../../../specs/freesurfer-surfio.md) alone, beside FreeSurfer's compiled library as a black box: the prebuilt probe
`fs_surfio_probe` through the open folder [`../freesurfer-surfio-probe/`](../freesurfer-surfio-probe/README.md), whose `compare.py` runs both under the same
commands (§170 of the spec).

`candidate/` is a small program over the crate that takes the probe's commands (they are the crate's own test module,
`crates/larmorx-fs-surf/tests/surf_cmd/`, which its golden cases run too).

```sh
cd validation/investigations/freesurfer-cleanroom-surf/candidate && cargo build --release
P=<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-surfio-probe/compare.py compare \
  --probe $P --candidate <the candidate> --scratch <scratch>/surf --mode reproduce --seed 7   # then --mode fix; seeds 13 and 101
```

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
