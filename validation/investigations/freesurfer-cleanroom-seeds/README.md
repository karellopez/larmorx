# Other seeds and other numbers for the FreeSurfer clean rooms (fs.core, fs.maths, fs.mri, fs.volume)

The clean rooms of FreeSurfer 8.2.0's core services, mathematics, volume structure, volume functions and B-splines
were accepted on the seed 7 of their comparison loops. On 2026-12-22 and 23 every group ran with the seeds 13 and 101
too, in both modes, and the same lines ran again with numbers chosen to tell apart what the seeds leave alike.
Everything runs FreeSurfer's prebuilt probes as black boxes, through the open loops
(`../freesurfer-<module>-probe/compare.py`) and the oracle-output cache.

`seeds.py` (its docstring holds the calls) has six commands:

| Command | What it does |
|---|---|
| `run` | the module's `compare.py` in both modes |
| `diff` | its unexplained lines, gathered by the command and the places where the two answers differ |
| `nan` | the lines again with two to four NaNs of different payloads among their voxels, matrix numbers or arguments: which NaN each sum and product keeps |
| `scaled` | fs.maths' lines again with numbers of very different sizes in their matrices (1e-22 to 1e22, by the number, the row or the column), four in ten with a column of zeros or a repeated one: products that overflow, vanish or cancel |
| `args` | the lines again with special numbers (NaNs, infinities, -0, the edges of an `int`, 1e10, the number below a half) as a call's last arguments |
| `geometry` | the lines again with geometries whose voxel-to-RAS translation has other last bits when it is summed in single and in double precision: which of FreeSurfer's two ways a function takes |

```sh
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-cleanroom-seeds/seeds.py nan volume 7 all \
  --workspace <workspace> --candidates <folder of the candidates> --scratch <scratch>/nan
```

`nan` for fs.maths leaves out `eigen` and `svd` (name the other groups): FreeSurfer never returns on many matrices with
a NaN.

## The runs (2026-12-23)

Calls, then identical / FreeSurfer did not finish / memory / defect corrected / **unexplained**. fs.core counts its
166,556 calls in 397 runs: identical, allowed, unexplained.

| Module | Seed | Calls | reproduce | fix |
|---|---|---|---|---|
| fs.core | 7, 13, 101 | 397 runs each | 395 / 2 / **0** each | 304, 295, 301 / 91, 100, 94 / 2 each (the two of `../freesurfer-cleanroom-core/README.md`: FS-01 and FS-12, which the loop does not tag) |
| fs.maths | 7 | 28,740 | 27,257 / 1,122 / 361 / 0 / **0** | 23,121 / 1,122 / 502 / 3,995 / **0** |
| fs.maths | 13 | 28,778 | 27,275 / 1,105 / 398 / 0 / **0** | 23,125 / 1,106 / 547 / 4,000 / **0** |
| fs.maths | 101 | 28,730 | 27,240 / 1,110 / 379 / 1 / **0** | 23,129 / 1,109 / 521 / 3,971 / **0** |
| fs.mri | 7 | 9,519 | 9,094 / 263 / 135 / 27 / **0** | 6,692 / 263 / 202 / 2,362 / **0** |
| fs.mri | 13 | 9,519 | 9,061 / 299 / 116 / 43 / **0** | 6,639 / 299 / 202 / 2,379 / **0** |
| fs.mri | 101 | 9,519 | 9,106 / 269 / 106 / 38 / **0** | 6,701 / 269 / 169 / 2,380 / **0** |
| fs.volume, fs.bspline | 7 | 24,516 | 23,149 / 1,036 / 296 / 35 / **0** | 17,940 / 1,036 / 709 / 4,831 / **0** |
| fs.volume, fs.bspline | 13 | 24,516 | 23,151 / 1,033 / 298 / 34 / **0** | 17,887 / 1,033 / 675 / 4,921 / **0** |
| fs.volume, fs.bspline | 101 | 24,516 | 23,165 / 1,041 / 276 / 34 / **0** | 17,854 / 1,041 / 731 / 4,890 / **0** |

## What the other seeds showed

Before the corrections 43 lines differed (fs.maths 22, fs.mri 5, fs.volume 16). Mistakes of the clean room, corrected:

- **NaNs:** which of two NaNs a real number times a complex one, the approximate angle, `MRIsegFrameAvg`'s sums and (found by `nan`)
  `MRImultiply` and a cumulative histogram with a NaN bin keep; `MRImax` keeps a signalling NaN's bits; a warp point
  that is a NaN and a translation by a NaN along the rows or the slices are sampled, not skipped; a NaN range never fits `MRIchangeType`'s type.
- **Matrices:** a complex matrix multiplied into itself is copied as FreeSurfer copies it (FS-14); a binary matrix file cut
  inside its sizes takes the bytes of the number before (the specification had been amended, the code had not).
- **Volumes:** `LTAvoxelToRasXform` sums its geometries' translations in single precision; `MRIsubtract` and `MRIadd` count the
  slices of the second and the given volume over the first one's depth (FS-289 by default); `MRIscaleAndMultiply` clips
  before it rounds; `MRIcopy` into a volume of a type without values needs no voxels; `MRIcropAroundCRS` compares the
  voxel itself with its labels, not its whole part; `MRIsetLabelValues` walks the output's extent.
- **Messages:** the sinc and cubic samplers of one frame name themselves; the `.lta` reader's two lines with verbose
  diagnostics; `errno` after the original volume's names of `DevolveXFM` (which reads its header through fs.io now).

Lines that differ for a known reason, which the loops now allow: FreeSurfer's four runs agree though they read memory it does
not own (FS-60 in `headers`, FS-964 in `vbspline`, FS-53 in `vtopo`); one unit in the last place of glibc's `acos` in the two
angles (`specs/freesurfer-maths.md` §12), until glibc's `acos` is in the main package.

Every kind of line has a place in the loops' new fixed groups (`mseeds`, `seeds`, `vseeds`: the probe folders'
`seed_lines.txt`), so every seed meets it; the crate's golden tests hold the same lines (`other-seeds`) for the other platforms.

After the corrections: `nan` leaves no line of fs.maths (about 21,900 lines a seed, seeds 7 and 13; 7,900 more of `harith`, seeds 7, 13 and
101), one line a seed or none of fs.mri (about 490 a seed, seeds 7, 13 and 101: a line the sweep itself writes wrongly, a list where a number belongs) and
only memory defects of fs.volume (5,536, 5,674 and 5,511 lines: FS-266, FS-890, FS-964); `args` none of fs.maths (986), fs.mri (1,301) and fs.volume
(4,699, but FS-517's); `geometry` none of fs.volume (9,991, but one memory defect, FS-163).

fs.io ran its 89 groups with the same three seeds: one line of 33,334 a seed differed that no seed before had shown (a `.mat` file whose name length is
-1), corrected, with its own fixed group `ioseeds`: `../freesurfer-cleanroom-io/README.md`.

## The seed 909 (2026-12-23)

The orchestrator's own seed found three lines more: the path in VNL's message of `minverse`, the sign of the NaN of a rotation by an infinity, `errno` after a `filename` line of a
geometry block. All three corrected (`docs/findings/fs-maths-clean-room.md`, `fs-volume-clean-room.md`), with lines of their own in `mseeds` and `vseeds`; fs.volume's 24,516 calls with the seeds 7, 13 and 909: none
unexplained in either mode. fs.maths' 28,769 calls with the seed 909: none. `scaled` (above) gives none with the seeds 7, 13, 101 and 909.
