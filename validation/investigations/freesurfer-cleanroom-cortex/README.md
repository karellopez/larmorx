# The clean rooms between images and the cortex, compared with FreeSurfer 8.2.0

`larmorx-fs-cortex` ([`crates/larmorx-fs-cortex/`](../../../crates/larmorx-fs-cortex/PROVENANCE.md)): `mri_segreg`, `tkregister2_cmdl`,
`bbregister`, `mri_vol2surf`, `mri_surf2surf`, `mri_label2vol`, `mris_preproc` and `mri_surfcluster`, each written from its specification ([`mri_segreg`](../../../specs/mri_segreg.md), [`tkregister2_cmdl`](../../../specs/tkregister2_cmdl.md),
[`bbregister`](../../../specs/bbregister.md), [`mri_vol2surf`](../../../specs/mri_vol2surf.md), [`mri_surf2surf`](../../../specs/mri_surf2surf.md), [`mri_label2vol`](../../../specs/mri_label2vol.md), [`mris_preproc`](../../../specs/mris_preproc.md), [`mri_surfcluster`](../../../specs/mri_surfcluster.md)) alone, beside FreeSurfer's programs as black boxes.

- `golden.py`: the golden cases of `crates/larmorx-fs-cortex/tests/segreg.rs`, `vol2surf.rs`, `surf2surf.rs`, `label2vol.rs`, `preproc.rs` and `surfcluster.rs` beside FreeSurfer's programs.
- `heads.py`: `bbregister`'s two calls of `mri_segreg` on five real heads (four functional reference images of fMRIPrep's runs, one
  T2-weighted image): `make` copies the heads and runs FreeSurfer's `bbregister` once on each, `compare` runs both calls again by a candidate
  (every file and every printed line), `speed` runs the second call by both programs in turns; `whole-make` and `whole` do the same with whole runs of
  `bbregister`, as fMRIPrep and sMRIPrep call it. Two of them begin with `--init-fsl`: they need FreeSurfer's own copy of FLIRT on the `PATH`, which the tool sets, and FSL
  in the home folder for its BET (`fsl-6.0.7.23` or `fsl`).
- `samples.py`: `mri_vol2surf`'s real calls on three of these heads: fMRIPrep's of a whole functional series on the subject's own vertices, on fsaverage5's
  and on fsaverage's, of the reference image, and `pctsurfcon`'s two: every file and line (`compare`), times and memory (`speed`).
- `page_times.py`: the seconds of nine whole calls by both programs in turns on 1, 4 and 8 threads, for the evidence pages of these programs (`page_times.json`; `--quiet` on a machine
  with nothing else to do). The pages themselves: `larmorx_validation.evidence`'s `freesurfer_registration`, `freesurfer_image_surface`, `freesurfer_groups` and `freesurfer_smoothness`.
- `lines.py`: the lines of a suite of these programs, or lines given, FreeSurfer's program beside a candidate, every difference shown.
- `formulas.py`: `tkregister2_cmdl`'s registrations by default beside the specification's formulas in double precision.
- `gaussian.py`: `mri_surf2surf --conv`'s Gaussian in NumPy beside FreeSurfer's output, weight by weight: how its arithmetic and its order were found.
- `models.py`: three of `mri_vol2surf`'s rules in NumPy beside FreeSurfer's outputs (the averages on a surface, the voxels `--projopt` fits, `--profile`'s derivative): how they were found.
- `shares.py`: how `mri_surfcluster --csdpdf` counts and adds up its shares, in NumPy beside FreeSurfer's files.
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
| the same, the volume in memory pages of 2 MiB (kept, relay 2) | the same | 17 % less time on one thread, 40 % on four (each program four times, in turns) |
| the same, the voxels of eight packs read before their sums (`tried/eight-packs.patch`) | the same | the same |

## `tkregister2_cmdl` (2026-12-25): equal

Every source of a registration with every form it is written in, on three kinds of targets, every option, message and failure: 230 chosen lines and
300 drawn ones (`lines.py freesurfer_tkregister2 --groups all --random 300`), all FreeSurfer's with `reproduce`. Which product of matrices is made first shows in
the last digits; the orders were found by comparing (the comments in the code say them). By default the registrations are the formulas' of the
specification within 0.0002 mm (`formulas.py`: 7 sources, 4 targets, 2 moving volumes, 4 forms).

## `bbregister` (2026-12-25): equal

133 chosen lines and 100 drawn ones on the made subject; the two streams go into one pipe there, so the order in which FreeSurfer's programs flush them
is compared too. Whole runs on real heads (`heads.py whole`), every file, the log and every line, on one, four and eight threads. First timings (load about
24 on 32 threads; seconds):

| run | FreeSurfer, 1 thread | clean room, 1 thread | 4 threads | 8 threads |
|---|---|---|---|---|
| sub-01, functional, begun with `mri_coreg` | 86.6 | 2.9 | 1.5 | 1.3 |
| sub-02, functional, begun with the scanner's coordinates, 9 parameters | 40.0 | 2.1 | 1.2 | 0.8 |
| sub-16, functional, begun with an array | 33.1 | 1.9 | 1.0 | 0.8 |
| sub-CTS203, T2-weighted, begun with `mri_coreg` | 152.6 | 7.8 | 3.2 | 2.1 |

On the same threads (`--threads`, which FreeSurfer's script gives to `mri_coreg` alone; load 29 to 37): sub-01 begun with `mri_coreg` 59.8 s and 2.2 s on four threads, 55.1 and
1.8 s on eight; sub-CTS203's T2-weighted image 87.1 and 4.1 s on four, 77.2 and 10.7 s on eight (this image waits for the memory when others use it: 2.1 s in a calmer
moment). 1,929 cases drawn at random (`difftest --tools freesurfer-bbregister-clean-room,freesurfer-mri-segreg-clean-room,freesurfer-tkregister2-clean-room`, half
an hour): no difference.

## `mri_vol2surf` (2026-12-25): equal

470 chosen lines and some 4,000 drawn ones on two small made subjects, the 21 golden cases (`golden.py`), and 18 real calls on three heads at 1, 4 and 8
threads (`samples.py compare`): with `reproduce` every file and line is FreeSurfer's, the bits of what is no number too; by default the same or the defect
named. First timings (a busy machine, load 40 to 65 on 32 threads; whole runs, the reading and the writing of the files included; FreeSurfer's program works
on one thread):

| fMRIPrep's call | FreeSurfer | clean room, 1 thread | 4 threads | 8 threads | memory, FreeSurfer and clean room |
|---|---|---|---|---|---|
| sub-01, 240 volumes of 64 x 64 x 34 voxels, own vertices | 17 s | 2.8 s of the processor (4.8 s) | 1.1 s | 0.7 s | 497 and 305 MiB |
| the same on fsaverage5's vertices | 10 to 15 s | 0.9 s | 0.4 s | 0.3 s | 567 and 303 MiB |
| the same on fsaverage's | 23 s | 4.0 s | 1.3 s | 1.0 s | 880 and 306 MiB |
| sub-16, 280 volumes of 160 x 160 x 96 voxels (2.5 GB), fsaverage5's | 33 s | 12.7 s | 9.2 s | 6.8 s | 2,980 and 2,861 MiB |
| sub-01, the reference image, own vertices | 0.8 s | 0.17 s | 0.08 s | 0.08 s | 140 and 50 MiB |

**The design.** The frames are the long side of a series: the voxels the cortex touches are gathered into a table in which a voxel's frames lie side by side, and
a vertex's points are weighted sums of its rows, sixteen frames at a time; the volume is read once, from end to end. The values go straight to their
places (FreeSurfer keeps each point's beside their sum). The compressed GIFTI file took most of what was left: every thread now takes a frame, and by default zlib-rs finds the
same matches (level 2: files as large as zlib's level 6 makes them, 136.6 MB; level 1 158 MB in 0.7 s less). For the largest series the reading of the
2.5 GB file is what is left.

**A long series as a stream** (2026-12-27, `mri_vol2surf/stream.rs`; on one thread). Where the points fall is known from the series' header, the registration and the surface: they are
found first, in silence, then the file goes by two megabytes at a time and leaves the touched voxels' values in the table. sub-16's series on `fsaverage5`'s vertices, a calmer moment (load
28 on 32 threads):

| sub-16, 280 volumes of 160 x 160 x 96 voxels | 1 thread | 4 threads | 8 threads | memory |
|---|---|---|---|---|
| the volume read whole | 7.4 s (6.4 s of the processor and 1.0 of the system) | 3.4 s | 1.8 s | 2,862 MiB |
| the stream (kept on one thread) | 7.5 s (6.9 and 0.5) | 7.2 s | 7.1 s | 233 MiB |

The library unpacks a file on several threads, each piece straight into its place in the volume; a stream can be unpacked on one only until the library hands such pieces on. A thread of
its own for the unpacking gained nothing (7.1 s): what the other one does is little.

## `mri_surf2surf` (2026-12-27): equal

580 chosen lines and some thousands of drawn ones on three small made subjects, the open probe (`freesurfer-mri-surf2surf-probe`: `COMPARE-PASS` with 400 drawn calls), the 26
golden cases (`golden.py`), and 29 real calls on three heads and `fsaverage` at 1 and 4 threads (`samples.py compare --program mri_surf2surf`): with `reproduce` every file and line is
FreeSurfer's, the bits of what is no number too; by default the same or the defect named. First timings (a busy machine, load 34 to 44 on 32 threads; whole runs, both programs on
as many threads):

| Call | FreeSurfer, 1, 4, 8 threads | clean room, 1, 4, 8 threads | memory |
|---|---|---|---|
| sub-01's thickness on `fsaverage` | 5.6, 5.0, 3.8 s | 0.20, 0.12, 0.12 s | 356 and 47 MiB |
| a series of 240 time points on `fsaverage` | 7.2, 6.0, 6.2 s | 0.52, 0.47, 0.53 s | 619 and 304 MiB |
| the same smoothed by 6 mm on its own surface, within the cortex | 21.1, 13.8, 12.5 s | 1.4, 0.7, 1.6 s | 514 and 150 MiB |
| `recon-all -qcache`'s smoothing of the thickness by 25 mm on `fsaverage` | 4.0, 2.2, 2.3 s | 0.8, 0.3, 0.3 s | 397 and 47 MiB |

**The design.** The spheres' vertices stand in the order of a grid's cells, so a search reads a few pieces of memory (`nearest.rs`), and the way between two surfaces is a list of
pairs found once for all frames (`mapping.rs`). The averages with the neighbours' take sixteen frames side by side; a mask is a shorter list of neighbours, made once (`blur.rs`). The
Gaussian on the sphere walks from a vertex over its neighbours once and applies the weights to every frame (`gaussian.rs`).

## `mri_label2vol` (2026-12-27): equal

489 chosen lines and some 4,500 drawn ones on two small made subjects, the 21 golden cases (`golden.py`), and 36 real calls on three heads at 1 and 4 threads
(`samples.py compare --program mri_label2vol`; recon-all's own two, the defects of either surface as a volume, among them): with `reproduce` every file and line is FreeSurfer's; by
default the same or the defect named. First timings (a busy machine, load 21 to 38 on 32 threads; whole runs in larmorx's default mode, the better of two, both programs on as many
threads; FreeSurfer's works on one):

| Call (sub-01) | FreeSurfer, 1, 4, 8 threads | clean room, 1, 4, 8 threads | memory |
|---|---|---|---|
| `aparc+aseg` on a functional image's grid, with counts and parts | 2.5, 2.5, 2.5 s | 0.30, 0.15, 0.13 s | 839 and 77 MiB |
| the same by kinds of tissue | 2.6, 2.4, 3.0 s | 0.17, 0.09, 0.07 s | 844 and 79 MiB |
| on the anatomical grid | 3.0, 2.9, 3.0 s | 0.34, 0.18, 0.13 s | 650 and 202 MiB |
| `--new-aseg2vol` on the functional grid, 110 labels a frame each | 1.8, 1.6, 1.6 s | 0.12, 0.06, 0.04 s | 200 and 111 MiB |
| the same for sub-16 (904,000 voxels a frame) | 10.1, 11.6, 10.4 s | 1.16, 0.25, 0.18 s | 200 and 138 MiB |
| `--new-aseg2vol --ttype --resmm 0.5` on the anatomical grid | 5.7, 4.9, 4.5 s | 0.27, 0.13, 0.10 s | 337 and 128 MiB |
| `aparc` along the normals, 11 depths, on the anatomical grid | 5.4, 5.4, 5.8 s | 0.14, 0.10, 0.08 s | 242 and 76 MiB |
| the same on the functional grid | 0.7, 0.6, 0.6 s | 0.09, 0.08, 0.06 s | 141 and 37 MiB |
| the cortex' label by its places, functional grid | 0.05 s | 0.02 s | 10 and 16 MiB |
| the ribbon filled, with the label's numbers | 10.8, 11.6, 11.2 s | 0.51, 0.21, 0.18 s | 330 and 101 MiB |
| recon-all's defects of the left surface | 1.3, 1.1, 1.2 s | 0.13, 0.11, 0.10 s | 220 and 105 MiB |

With `reproduce` the runs that write large `.mgz` files take longer (sub-16's parts 3.2 s): the compressed bytes are then zlib's own, on one thread.

**The design.** The labels' points are few beside a volume's voxels: each gives its voxel and its label as one number, and the sorted list takes the place of FreeSurfer's volume a label
(`hits.rs`). A segmentation's voxels go straight into the output, which keeps each voxel's first label and its count; only what differs goes to a list (`onto.rs`), and every thread
has slices of the output of its own. The parts of a voxel are asked for a row at a time, only where the segmentation has labels, and a voxel whose points all meet one label is told by
comparing rows (`shares.rs`). The ribbon's voxels look for their nearest vertex from their neighbour's (`nearest.rs`). A volume of many frames is held only where something is written.

## `mris_preproc` (2026-12-27): equal

325 chosen lines and some 1,300 drawn ones on small made subjects (FS-FAST's sessions among them), the ten golden cases (`golden.py`), and six groups of real heads on
`fsaverage` at 1 and 4 threads (`samples.py compare --program mris_preproc`): with `reproduce` every file, every line and the log are the script's; by default the same or the defect
named. Both streams into one pipe, as a script's log has them, are in the same order too, for `mri_surf2surf`, `mri_vol2surf` and `mri_label2vol` as well. First timings (a busy machine,
load 24 to 31 on 32 threads; the better of two; larmorx's default mode; both on as many threads, of which the script's programs use one):

| Call | FreeSurfer, 1, 4, 8 threads | clean room, 1, 4, 8 threads | memory (8 threads) |
|---|---|---|---|
| one head's thickness (`recon-all -qcache`'s call) | 3.1, 2.4, 3.0 s | 0.14, 0.09, 0.13 s | 361 and 54 MiB |
| three heads' thickness | 7.5, 6.9, 7.1 s | 0.27, 0.13, 0.13 s | 391 and 93 MiB |
| the same, the mean smoothed by 10 mm | 9.7, 10.3, 11.2 s | 0.49, 0.34, 0.31 s | 396 and 105 MiB |
| their areas | 16.3, 13.5, 13.4 s | 0.91, 0.40, 0.36 s | 390 and 201 MiB |
| three functional images by their registrations | 14.3, 11.9, 12.1 s | 0.49, 0.23, 0.24 s | 384 and 101 MiB |
| 24 heads' thickness | 107, 92, 76 s | 2.62, 0.76, 0.51 s | 390 and 220 MiB |

**The design.** What the script says and makes of a subject is known before its first step (`Plan`), so the subjects are taken on several threads and their lines said in the subjects'
order; a subject that fails ends the run as in FreeSurfer, and what later ones had made is taken back. The steps share what they read of the common subject: its sphere with the grid of
its vertices, its label, the passes of a smoothing (`shared.rs`); a file written since is read again.

## `mri_surfcluster` (2026-12-27): equal

460 chosen lines and some 9,000 drawn ones on small made subjects with made files of simulations, the fifteen golden cases (`golden.py`), the specification's open probe
([`../freesurfer-mri-surfcluster-probe/`](../freesurfer-mri-surfcluster-probe/README.md)) with 300 drawn calls, and four calls on each of three real heads and `fsaverage` at 1 and 4 threads
(`samples.py compare --program mri_surfcluster`; the clusters of the thickness, of the folds' depth with 1,000 simulations and every output, by random fields, one cluster of a whole hemisphere):
with `reproduce` every file and every line are FreeSurfer's; by default the same or the defect named. First timings (a busy machine, load 32 to 43 on 32 threads; the better of two; larmorx's
default mode; both on as many threads):

| Call | FreeSurfer, 1, 4, 8 threads | clean room, 1, 4, 8 threads | memory (8 threads) |
|---|---|---|---|
| `fsaverage`: simulations, every output | 2.23, 1.60, 1.42 s | 0.10, 0.10, 0.09 s | 222 and 36 MiB |
| `fsaverage`: random fields | 1.40, 0.99, 0.88 s | 0.07, 0.09, 0.06 s | 217 and 34 MiB |
| `fsaverage`: one cluster of a hemisphere | 1.24, 0.87, 0.75 s | 0.08, 0.07, 0.07 s | 217 and 34 MiB |
| sub-02: thickness, regions, maps | 3.81, 3.09, 2.76 s | 0.09, 0.10, 0.07 s | 197 and 33 MiB |
| sub-16: thickness, regions, maps | 1.26, 1.14, 1.15 s | 0.05, 0.05, 0.05 s | 130 and 23 MiB |

**The design.** Nearly all the time was the measures FreeSurfer computes of a surface; only the areas are asked for here, and the distances between neighbours for a random field. Two
corners of a triangle that both pass belong to one cluster: the triangles are gone through once, and each set of vertices is known by its first one, which gives FreeSurfer's numbering at
once (`clusters.rs`). A cluster's sums are one pass over the vertices in FreeSurfer's order. The simulations are sorted once, so that a probability is a search and not a count (a million
comparisons for `--vwsig` on 1,000 simulations otherwise). The work is some 40 to 60 ms of one processor on `fsaverage`, the reading of the files included.

**A defect that the clean room found** (FS-2377): with `--fwhm` the table is sorted by the probabilities, the maps, labels and the annotation keep the numbers of the first order, by the areas.
