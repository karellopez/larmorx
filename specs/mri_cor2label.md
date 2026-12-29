# `mri_cor2label` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-05). Written by the replica's author (track F, relay 3) as the spec writer, for the clean room, which works from this file, the library modules' specs
and black-box runs of the official program only: `specs/freesurfer-surfio.md` (the surface read, labels grown, eroded and cleaned on a surface), `specs/freesurfer-io.md` (volumes, labels),
`specs/freesurfer-core.md` (the version options, matrices printed).

"Prints" is standard output; "reports" is standard error. recon-all runs it inside `label-cortex`: `mri_cor2label --i <mask> --l <label> --surf-path <white surface> --id 1 --thresh 0.5`.

## 1. The command line

The version options first; no argument: the usage printed, status 1. Options in order:

| Option | Meaning |
|---|---|
| `--i`, `--c <volume>` | the input: a volume, or an overlay of a surface |
| `--id <n>` | the value looked for (a voxel's value cut to a whole number) |
| `--thresh <x>` | the values at or above `x` instead; sets the id to 1 |
| `--stat` | every value that is not 0, kept as the points' value |
| `--l <file>`; `--v <file>` | the label; a text file of its volume. One at least |
| `--m <volume> <n>` | the label as an overlay of `int` of the value `n` (prints `<volume> <n>` at once; an `<n>` that is no number: 1) |
| `--surf <subject> <hemi> [<surface>]` | the surface `<SUBJECTS_DIR>/<subject>/surf/<hemi>.<surface>` (`white`; the third value taken when it does not start with `--`) |
| `--surf-path <surface>` | the surface's file (FS-1955, FS-1956, FS-2515, FS-2516); of this and `--surf` the last counts |
| `--sd <folder>` | sets `SUBJECTS_DIR` |
| `--opt <target> <step> <map>` | the input made 0 and 1 first (step 2); sets the id to 1 |
| `--remove-holes-islands`; `--dilate <n>`; `--erode <n>`; `--ring <n>` | on a surface only |
| `--verbose`; `--synthlabel` | each point printed; no effect |
| `--help`, `--version` (any case) | the usage and the help printed; the version reported; status 1 |

A missing value reports `ERROR: <option> flag needs <n> argument(s)`, status 255 (`--surf` with none: 3; `--m`: 2); an unknown option reports `ERROR: Option <option> unknown`, status 255. A number that cannot be read changes nothing. The checks:
reported, status 1: `ERROR: must supply an input`; `ERROR: must supply a label or volume file`; `ERROR: must supply a label id or --stat or --thresh` (an id of -1 too); `ERROR: cannot supply both label id and --stat`; printed, status 1:
`ERROR: --dilate requires a surface`, `--erode`, `--remove-holes-islands` (FS-1957).

## 2. The run

1. Prints the version, reports `Loading mri <input>`; the input read (FS-1958).
2. `--opt`: prints `Computing optimal threshold`; the map read (status 1 when it cannot). Of the thresholds `step`, `2 step`, ... below 1 (each the last plus `step`, in double), the first whose voxels at or above it sum up in the map closest to `target`
   (the voxels by column, then row, then slice; 0 at first with a difference of 1e11); it stops after a threshold that keeps no voxel. Prints `GetOptThresh: optThresh=<%g>, optSumVal=<%g>, targetSumVal=<%g>, errmin=<%g>` and `Binarizing at <%g>`; the
   input becomes 0 below it (as a `float`), 1 elsewhere, in its own type (FS-1959).
3. Without `--surf`: prints `------- Vox2RAS of input volume -----------` and the tkregister matrix. With a surface: prints `Loading surf <file>`; read (status 1 after the reader's messages); its number of vertices must be the input's number of voxels:
   `ERROR: dim mismatch between surface (<vertices>) and input (<voxels>)`, status 1.
4. (The label is made first: on a surface without `SUBJECTS_DIR` the program ends here, FS-2516.) Reports `Scanning the volume`. The voxels slice by slice, row by row; each one taken gives a point: on a surface the vertex of its number and its position, else vertex -1 and the voxel's tkregister RAS; the value 0, or the voxel's with `--stat`. A voxel
   that is not a number passes `--thresh` and `--stat`. `--verbose` prints `%5d   %3d %3d %3d   %6.2f %6.2f %6.2f ` (the point, the voxel, the position). Prints `Found <n> label voxels`.
5. `--v`: prints `Writing volume to  <file>`; the file holds `<n> x` the voxel's size (`float`) as `%f` and a new line (`ERROR: could not open  <file>`, status 1). Without `--l` it ends here, status 0.
6. No point: prints `ERROR: found no voxels matching id <id> `, status 1.
7. On a surface: `--remove-holes-islands` (prints `Removing holes and islands`: the largest patch of the vertices outside kept as the outside, then the largest patch of the label kept); `--dilate` (`Dilating label <n> times `); `--erode` (`Eroding label <n>
   times`); `--ring` above 0: the label grown `n` times, without what it was (nothing printed; after `--erode` what was taken off belongs to neither the label nor its ring).
8. Prints `Writing label file <file>`; the label written (a name without `/` into the subject's `label` folder); prints `Centroid: %6.2f  %6.2f  %6.2f ` (the mean of step 4's points, `float` sums). `--m`: prints `Creating binary mask <volume>`; written with the
   input's colour table and times (whole numbers; degrees of freedom 1; without the input's intent and version).
9. Reports `mri_cor2label completed SUCCESSFULLY`; status 0 (FS-1960).

**In one pipe** (both streams together, as a script's log has them): the program writes out what it printed after step 3's matrix, then keeps the rest to its end: `Scanning the volume` and `mri_cor2label completed SUCCESSFULLY` (reported) stand before `Loading surf ...`, `Found ...` and all after them (printed) **(observed)**.

## 3. Threads

One.

## 4. The defects (`larmorx_core::defects`)

- FS-1955: `--surf-path` moves on by as many arguments as the option before it: after an option of one value it is right; after `--stat` its surface is an unknown option; after `--m`, `--surf` or `--opt` the next arguments are lost; first of all, it is read for ever. larmorx takes its value.
- FS-1956: `--surf <subject>` at the end: the matrix is printed as without a surface, and the surface's name is empty, or `--surf-path`'s when that came before (status 1); `--surf-path` at the end: a crash (status 139 **(observed)**); larmorx: the missing value's message, status 255.
- FS-1957: `--ring` and `--m` without a surface: ignored; larmorx refuses them as the others.
- FS-1958: an input that cannot be read: a crash (status 139 **(observed)**); larmorx status 1.
- FS-1959: `--opt` with a step not above 0 never ends; with a map smaller than the input it reads outside it; larmorx prints an error, status 1.
- FS-1960: a label or an overlay that cannot be written: status 0; larmorx status 1.
- FS-2515: `--surf-path` after `--surf`: the subject is lost, `<SUBJECTS_DIR>//surf/<hemi>.<surface>` is read, status 1; larmorx reads the file that `--surf-path` names.
- FS-2516: `--surf-path` where `SUBJECTS_DIR` is not set: an error (status 252), though nothing of a subject is read; larmorx writes the label.
- FS-1961: a surface's name of 2,000 bytes or more: `*** buffer overflow detected ***: terminated` on standard error, status 134: with `--surf-path` while the options are read (nothing printed yet), with `--surf` when the whole name is put together (step 1's input read, step 3 before `Loading surf`); larmorx keeps the name.

## 5. Validation plan (for the clean room)

- `label-cortex`'s call and its forms on the recorded runs' thickness and white surfaces (114 calls): the official program's status, streams and files.
- Black-box cases on volumes of 9 by 7 by 5 and 6 by 5 by 4 voxels (labels; quarters below and above 0, one voxel not a number) and overlays of a surface of 482 vertices (a patch with holes and islands, a probability, an area): every option, the failures.
- Speed at one thread against the official program, alternating; memory against its peak (FreeSurfer makes a place for every voxel of the input).
