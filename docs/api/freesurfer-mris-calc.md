# mris_calc (arithmetic on volumes and curvature files)

`lx.freesurfer.mris_calc` (command line `larmorx freesurfer mris_calc`) is FreeSurfer 8.2.0's `mris_calc`: an action on
every value of a volume or of a curvature file (one value per vertex of a surface), or on every pair of values of two,
and the statistics of the values. recon-all scales N4's output with it and makes the area of the middle surface;
FreeSurfer's `fscalc` runs it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mris_calc.md`](../../specs/mris_calc.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-calc.md)), what is no number and infinite values included. By default it differs
only where a defect below is corrected, and in the last bit of some results of `pow`, `atan2`, `bcor`, `sig2p`, `log10`
and `log`, which are correctly rounded (GLIBC-07).

**Speed.** The values are worked on in the memory's order, many at a time, on as many threads as it is given: a
volume scaled takes about an eighth of FreeSurfer's processor time, reading and writing included. **Formats.** `.mgz`,
`.mgh` and NIfTI files, ANALYZE pairs, bshort and bfloat slices; curvature files of the new format.

## Python

`lx.freesurfer.mris_calc(image, action, other=None, output=None, *, label=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

`lx.freesurfer.mris_calc_stats(image, *, label=None, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

scaled = lx.freesurfer.mris_calc("mri/orig.mgz", "mul", 1.09, "scaled.mgz")
# recon-all's area of the middle surface
area = lx.freesurfer.mris_calc("surf/lh.area", "add", "surf/lh.area.pial")
area = lx.freesurfer.mris_calc(area, "div", 2)
print(lx.freesurfer.mris_calc_stats("surf/lh.thickness", label="label/lh.cortex.label").mean)
```

`image` and `other` are volumes (files, or images in memory), curvature files, or arrays of one dimension with a value
per vertex; `other` may be a number. It returns an `Image` of `float32`, or an array for curvature files.
`mris_calc_stats` returns a `CalcStatistics` with the numbers FreeSurfer prints.

## Options

`mris_calc [options] <input 1> <action> [<input 2> | <number>]`

| `mris_calc` | Python | Meaning |
|---|---|---|
| `mul div mod add sub pow` | `action` | the arithmetic; a division by 0 gives 0 |
| `sub0 sratio pctdiff pctdiff0 sqd mag` | `action` | a difference that is 0 where a value is; the signed ratio; the difference in per cent of the mean; its square; `sqrt(a^2 + b^2)` |
| `eq lt lte gt gte masked and or upperlimit lowerlimit` | `action` | the first value where the comparison holds, else 0; masks; limits |
| `andbw orbw atan2 bcor` | `action` | the bits of whole numbers; an angle; a significance corrected for a number of comparisons |
| `sqr sqrt not sig2p log10 log abs inv sign norm` | `action` | of one value |
| `set` | | the second input written over the first one's file |
| `stats size min max mean std sum prod` | `mris_calc_stats` | the statistics |
| `ascii` | | the values as text |
| `-o <file>`, `--output` | `output` | the output (`out.mgz` or `out.crv` without it) |
| `-l <file>`, `--label` | `label` | the label's vertices alone; the others become 0 |
| `-e`, `--strictExtensions` | | an ending is added to an output's name that has not its type's |
| `--verbosity <n>` | | more messages |
| `-threads <n>` | | nothing (`--n-threads` gives larmorx its threads: `n_threads`) |
| `-u`, `--help`; `-v`, `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mris_calc`

- **FS-1119**: names longer than 65,535 bytes abort it. The name is used whole.
- **FS-1120**: an output that cannot be written: exit status 0. An error, exit status 252.
- **FS-1121**: two volumes of other dimensions with as many values are combined. An error, exit status 10.
- **FS-1122**: an action of two values without a second input crashes it. An error, exit status 10.
- **FS-1123**: an option without its value crashes it. An error, exit status 1.
- **FS-1124**: `-threads` with a word prints memory contents. `nthreads 0`, in both modes.
- **FS-1125**: a label's vertex outside the values is written outside the program's mask. An error, exit status 10.
- **FS-1126**: past 16,777,216 values the least value's index, the counts and a label's vertices are rounded. Exact.
- Kept: `stats` with `-o` leaves the product alone in the file; the output's header is the last volume's.
