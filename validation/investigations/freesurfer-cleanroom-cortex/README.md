# The clean rooms between images and the cortex, compared with FreeSurfer 8.2.0

`larmorx-fs-cortex` ([`crates/larmorx-fs-cortex/`](../../../crates/larmorx-fs-cortex/PROVENANCE.md)): `mri_segreg`, written from
[`specs/mri_segreg.md`](../../../specs/mri_segreg.md) alone, beside FreeSurfer's program as a black box.

- `golden.py`: the golden cases of `crates/larmorx-fs-cortex/tests/segreg.rs` beside FreeSurfer's program.
- `heads.py`: `bbregister`'s two calls of `mri_segreg` on five real heads (four functional reference images of fMRIPrep's runs, one
  T2-weighted image): `make` copies the heads and runs FreeSurfer's `bbregister` once on each, `compare` runs both calls again by a candidate
  (every file and every printed line), `speed` runs the second call by both programs in turns.
- `made.py`: the suite's made subject (`larmorx_validation.parity.freesurfer_segreg.fill`) with 2,562 vertices a hemisphere: for questions asked
  by hand, which FreeSurfer's program answers in a second.
- The open probe of the specification, [`../freesurfer-mri-segreg-probe/`](../freesurfer-mri-segreg-probe/README.md), holds the options, messages
  and failures, and calls drawn at random.

`crates/larmorx-fs-cortex/examples/program.rs` runs the crate's programs without the rest of larmorx.

```sh
cargo build --release -p larmorx-fs-cortex --example program
C='env LARMORX_UPSTREAM_DEFECTS={mode} OMP_NUM_THREADS=1 <target>/release/examples/program mri_segreg'
export PYTHONPATH=python:validation/src LARMORX_WORKSPACE=<workspace>
B="scripts/orchestration/boxed.sh 8 python -P validation/investigations"
$B/freesurfer-mri-segreg-probe/compare.py --random 300 --candidate "$C"
$B/freesurfer-cleanroom-cortex/heads.py make                       # once
$B/freesurfer-cleanroom-cortex/heads.py compare --candidate '<target>/release/examples/program mri_segreg'
$B/freesurfer-cleanroom-cortex/heads.py speed --threads 1,4,8 --candidate '<target>/release/examples/program mri_segreg'
FS_CORTEX_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-cortex --test segreg golden && $B/freesurfer-cleanroom-cortex/golden.py <folder>
```

## `mri_segreg` (2026-12-25): equal

| what | cases | the same |
|---|---|---|
| bbregister's two calls on the five real heads, at 1 and at 4 threads: every file, every printed line | 20 | 20 |
| the open probe: every option, message and failure on its made subject, `bbregister`'s calls on a recorded head, 300 calls drawn at random | 582 | 582 with `reproduce`; by default 348 the same, 234 with the defect named |
| the suite `freesurfer-segreg` ([record](../../../docs/validation/freesurfer-segreg.md)): chosen and drawn lines, the real heads | the record's | the record's |
| the golden cases | 7 | 7 |

**First timings** (2026-12-25, a busy machine: load about 45 on 32 threads; the whole second call of `bbregister`, start-up included; both
programs in turns; FreeSurfer runs it on one thread):

| head | FreeSurfer, 1 thread | clean room, 1 thread | 4 threads | 8 threads |
|---|---|---|---|---|
| sub-01 (functional) | 23.8 s | 2.5 s | 1.4 s | 1.4 s |
| sub-02 (functional) | 23.0 s | 2.4 s | 1.7 s | 1.4 s |
| sub-16 (functional, 160 x 160 x 96) | 32.0 s | 2.8 s | 1.3 s | 1.1 s |
| sub-RS001 (functional) | 25.2 s | 2.6 s | 1.8 s | 1.7 s |
| sub-CTS203 (T2-weighted, 224 x 256 x 256) | 59.1 s | 15.1 s | 4.8 s | 3.5 s |

An evaluation of the cost reads the volume at two points of each of some 230,000 vertices. Sixteen vertices go side by side from the matrix to
glibc's `tanh`; the sum of the costs runs over the vertices one after the other, as FreeSurfer's, because its last bits steer Powell's search.
What was tried for the reading, an evaluation in the program (first figures, one thread, the same busy machine):

| the eight voxels around a point | functional image (64 x 64 x 34) | T2-weighted image (224 x 256 x 256) |
|---|---|---|
| kept beside each vertex, read again when it changes cell | 4.2 to 5.1 ms | 3.3 to 4.6 ms, 11 ms in the search, whose steps change the cells |
| each voxel's cell of eight kept (32 bytes a voxel) | 2.9 to 3.5 ms | 10 ms |
| read where they stand, two at a time (kept) | 3 to 4 ms | 5 to 13 ms, by what the other jobs leave of the memory |
| the same, the volume in tiles of 4 x 2 x 2 voxels (`tried/tiles.patch`) | the same | the same |
| the same, the vertices of a piece sorted by their places (`tried/sorted-vertices.patch`) | the same | the same |
