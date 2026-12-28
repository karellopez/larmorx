# `mri_watershed` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue items 3.6-02 to 3.6-06; track G relays 1 and 2, 2026-12-22): the command
line (§1), the program's paths (§2), the watershed (§3), the watershed-only strip (`-wat`, §4), the
template deformation with the surfaces and labels (§5). Written by the replica's author (track G) as the spec
writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-classic`), which
works from this file, the library modules' specs (`specs/freesurfer-io.md` for reading and writing
volumes and transforms, `freesurfer-volume.md` for conforming, masking and type changes,
`freesurfer-mri.md` for voxels and geometry, `freesurfer-gca.md` for the atlas, `freesurfer-core.md`
for the version options and error messages) and black-box runs of the official program only.

Conventions: `%d`, `%f`, `%g`, `%ld` and `%.3f` are C's formats; "standard output" unless said
otherwise; standard output is a file's or a pipe's buffer of 4,096 bytes (a crash loses what was
printed since the last flush). **Error(text)** is `\nmri_watershed Error: <text>\n` on standard
output and exit status 1. A voxel is read and written as `MRIgetVoxVal` and `MRIsetVoxVal` do
(`specs/freesurfer-mri.md` §5); `(int) x` of a `float` or `double` is C's truncation, FS-17 for a
NaN or a value beyond `int`. "The inner region" of a volume of size W x H x D is the voxels
`2 <= i < W-2`, `2 <= j < H-2`, `2 <= k < D-2` (i the column, j the row, k the slice), visited
slice by slice, row by row, column by column ("scan order"). The volumes are `uchar` (bytes)
unless said otherwise.

## 1. The command line

`mri_watershed [options] <input> <output>`.

1. `getAllInfo`'s command line is kept for the output's history. The version options
   (`specs/freesurfer-core.md` §13) are taken out; when one was given and nothing else is left,
   status 0. Then an empty line (`\n`).
2. The options: while more than one argument is left and the next starts with `-`; its name is
   the text after the first dash, compared **with** case; a name of one letter is compared
   without case among `N S C B W R H T`. An option's values are the arguments after it, whatever
   they are. Messages (each with its newline unless said):
   - `-help`, `-usage` (so `--help`, `--usage`): the help (the program's help text), status 0.
   - `brain_atlas <gca> <transform>`: `Mode:          Use the information of atlas (default parms,
     --help for details)`; the atlas read (`Error("Cannot read the atlas\n")` when it cannot be),
     then the transform (`Error("Cannot read the transform\n")`).
   - `more`: the skull surface expanded; `Mode:          surface expanded` **without** a newline.
   - `debug_voxel x y z`: `debugging voxel (x, y, z)` (no other effect).
   - `T1`: the input is a T1 volume (white matter at 110); `Mode:          T1 normalized volume`.
   - `noT1`: no T1 detection (§3.1); `Mode:          no T1-segment-analysis is done`.
   - `useSRAS`: surfaces in surface RAS; `Mode:          use surfaceRAS to save surface vertex
     positions`.
   - `less`: the skull surface shrunk; `Mode:          surface shrunk`.
   - `copy`: copy only (§2.1); `Simply copying input to output`.
   - `wat+temp`, `first_temp`: template modes 2 and 3 (`Mode:          watershed algorithm +
     first template smoothing`, `... + local matching`).
   - `mask <in> <out>`: a volume to mask with the result (§2.8); `Mode:          masking volume
     <in> with brain mask and writing it to <out>...`; the 51st: FS-1655.
   - `xmask <file>`: `Reading <file>`, the volume read (status 1 if it cannot be); an exclusion
     mask (§2.6).
   - `sa-xmask <in> <out> <mask>...` (every later argument a mask): the input read (status 1 if
     not), `argc <n>` (n: the arguments from this option on, plus 1), `Reading <k> <mask>` for
     each (k from 4), the masks applied (§2.6; status 1 when a dimension differs), `writing to
     <out>`, the output written, `done`, the writer's status.
   - `rusage <file>`: the resource usage written to `<file>` at the end.
   - `LABEL`: tissue labels; the surfaces' name `./` if none; eight lines (`Mode:          Writing
     out tissue label into output volume`, `                       Assumption : no bias field and
     FGM`, then `                       0 -> exterior` ... `6 -> fat tissue`).
   - `surf_debug`, `brainsurf <name>`, `surf <name>`, `shk_br_surf <h> <name>`: surfaces' outputs
     (§5.9).
   - `dark <n>`: `Mode:          moving to closest darkest points during <n> iterations`.
   - `wat`: the watershed only (§4); `Mode:          Watershed algorithm only`.
   - `no_ta`, `no_wta`, `atlas`, `no_seedpt`: the atlas's region parameters off, its weighting in
     the template off, the atlas analysis on, its seed points off (messages `Mode:          no
     (Template deformation region params)`, `Mode:          preweight in template deformation`,
     `Mode:          Atlas analysis`, `Mode:          no (Seed points with atlas (2 in cbm))`).
   - `man <csf> <transition> <gm>`: `Mode:          Modification of the local parameters`.
   - `xthresh <t>` (`%lf`, unchanged when it does not convert): `Removing voxels above threshold
     of <t %g> from final mask`.
   - `keep <pre> <post> <new>`: each of the first two must open for reading, else `ERROR: volume
     <name> does not exist or is not readable`, status 1 (`(null)` for a missing name); `Keeping
     brain edits <pre> <post>`.
   - `-n`: no watershed analysis (§3.4); `Mode:          No watershed analyze`.
   - `-s i j k`: a seed point; 30 already: `Error("\ntoo many seed points\n")`; fewer than six
     arguments from the option on: `Error("\n-s option needs 3 seed points, input, output
     argument\n")`; a negative coordinate: `Error("\nseed value 'i' out of range 0-255 \n")` (`j`,
     `k`); a coordinate beyond the volume: FS-1652 (the voxels, and that bound, are the CONFORMED volume's).
   - `-c i j k`: `Mode:          Brain Center manually specified`, the centre (six arguments
     needed, else `Error("\n-c option needs 3 coordinate of the brain center, input, and output
     argument\n")`).
   - `-b p`: the basin prior (`atof`); `Mode:          Basin Prior  <p %f>` (three arguments
     needed, else `Error("\n-b option needs the value of the parameter \n")`).
   - `-w p`: the pre-weight (`Mode:          Pre-Weight <p %f> `; four arguments needed, else
     `Error("\n-w option needs the value of the parameter pre-weight\n")`; given twice:
     `Error("Double definition of the preweight\n")`).
   - `-r r`: `Mode:          Brain Radius manually specified`, the radius (four arguments, else
     `Error("\n-r needs radius, input, and output argument.\n")`).
   - `-h h`: `Mode:          Preflooding height manually specified`, the preflooding height kept
     as a byte (`h` modulo 256; four arguments, else `Error("\n-h needs preflooding height, input,
     and output argument.\n")`).
   - `-t t`: the analysis threshold; `Mode:          Threshold changed to <t>` (four arguments,
     else `Error("\n-t needs threshold, input, and output argument.\n")`).
   - anything else: `Mode:          unknown option <arg>`, the help, status 1.
   An option whose values run past the arguments: FS-1654 (`-brain_atlas` reads the atlas before it asks for the transform's name; `-rusage` without a value goes on with the name `(null)`; `-sa-xmask` with fewer than two crashes).
3. Fewer than two arguments left: the help, status 1. The input and the output are the last two
   arguments (others before them are ignored). Then
   `\n*********************************************************\nThe input file is <in>\nThe
   output file is <out>\n`.

Defaults: preflooding height 25 (%), template deformation on, watershed analysis on, threshold
100, no seed points, centre and radius estimated, pre-weight, template weight, seed prior, basin
prior and region parameters off.

## 2. The program's paths

1. `-copy`: `Info: simply copying input to output and exiting`, the input read (status 1 if not),
   written to the output, `mri_watershed done`, the writer's status.
2. A basin prior, pre-weight, template weight, seed prior or region option without an atlas:
   `Error("One of the flags you're using needs a registration file to be effective\n")`.
3. `-keep`: both volumes read first (status 1 if one cannot be). The input read
   (`Error("read failed\n")`); the command line added to its history.
4. With an atlas: the region parameters, the seed prior and the template weight each become 1
   when they are 0, else 0 (no option sets them to anything but 0, so they end on: FS-1659,
   `-no_ta`, `-no_seedpt` and `-no_wta` change nothing); the basin prior 0.32 and
   the pre-weight 0.82 unless given; a preflooding height of 25 becomes 10. A transform that is not
   voxel to voxel (type other than 0) becomes one: `INFO: original RAS-to-RAS transform`, its matrix
   printed (`MatrixPrint`), the product (in `float`) of the inverse voxel-to-RAS matrix of a volume
   with the input's geometry, that matrix, and the input's voxel-to-RAS matrix, `INFO: modified
   VOX-to-VOX transform`, printed; the atlas then takes that volume's geometry (a line `gca width
   modified from <a> to <b>` for each dimension that changes, `gca xsize modified from <%.3f> to
   <%.3f>` for each voxel size). FS-1668: that volume's centre; FS-1669: a morph. Three prior maps of the atlas's prior
   grid (`float`): at each prior voxel, the sum over its labels (in order, in `float`) of the label's
   prior times 1 when the label is brain (§6), of the prior times 1 when both the voxel's first
   label and the label are cerebellar white matter, and of the prior times 1 when the label is
   cerebellar white or grey matter.
5. An input not conformed (`specs/freesurfer-volume.md`'s test): `conforming input...`, the input
   conformed; with an atlas, `updating LTA to account for conformation` and the transform's matrix
   multiplied on the left by the resampling matrix, its source geometry the conformed volume's. A
   conformed input of another type than bytes: `changing type of input volume to 8 bits/voxel...`
   and the input changed to bytes (`MRIchangeType` with 0.0 and 0.999, no scaling flag).
6. The skull strip (§3 to §5) on the byte volume. When it fails:
   `\n**********************************************************\n         MRIstripSkull
   failed.\n************************************************************\n`, status 255.
7. With the template weight, a conformed or a retyped input: the input read again
   (`Error("read failed\n")`) and masked by the strip's result (`MRImask`, mask value 0, output
   value 0). `-xthresh t`: `Removing voxels over <t %g>`, every voxel at `t` or above set to 0,
   `Removed <n> voxels`. Exclusion masks: `Applying XMasks`; every voxel set to 0 where one of the
   masks (dimensions and frames equal to the result's, else `ERROR: ApplyXMasks(): dimension
   mismatch bet input and xmask <n>` and the masks not applied) is 0.5 or more;
   `ApplyXMasks(): nhits = <n>`.
8. `\n\n******************************\nSaving <out>\n`, the output written. `-keep`: `Keeping edits
   ...`, the result's copy where the pre and post volumes differ (the columns and rows of the pre
   volume; its **height** as the slice count: FS-1667): the post value where it is below 2, else the
   input's; `Saving kept edits to <new> .....`, written. `done`. Each `-mask`: the volume read
   (`ErrorExit(ERROR_NOFILE)`: `mri_watershed: could not read volume <in>`), masked by the result,
   `writing skull stripped volume to <out>...`, written. `-rusage`: the usage file.
   `mri_watershed done`, status 0.

## 3. The watershed

`\n*************************WATERSHED**************************`, then `\nSorting...`. The
volume the watershed works on is the input's copy, first weighted by the atlas when the
pre-weight is set (§3.0).

0. **Weighting.** `Weighting the input with atlas information before watershed`. The voxel-to-prior
   transform T is the atlas prior grid's RAS-to-voxel matrix times its Talairach grid's
   voxel-to-RAS matrix times the transform's voxel-to-voxel matrix, multiplied in `float` (each
   element as `((a0 b0 + a1 b1) + a2 b2) + a3 b3`, starting from the first product). A voxel
   (x, y, z) goes to the prior voxel `floor` of T (x, y, z, 1) (each coordinate, in `float`). **In two steps, here and wherever a voxel of the head is looked up in the prior grid** (seeds, basin prior, regions; relay 60, the fourth chain's): first the atlas volume's place (each row's three products and the translation, `float`), then the prior grid's place from that one: the one joined matrix has other last bits (9 voxels on one call, a whole fit on another).
   Each voxel: its prior voxel clamped to the grid; when all three coordinates are above 0 and
   below 128, the value times `w + (1 - w) p` (in `float`; w the pre-weight, p the brain map's
   value there), else 0; written back as a byte: clamped, and rounded **with a half going up** (`floor(v + 0.5)`). The place and the value left to right in `float`: a program of these lines gives all
   16,777,216 voxels of ds002422's weighted volume; with halves to the even number 16,368 of them are others (relay 58).
1. **T1 detection** (no pre-weight and no `-noT1`): in the inner region, the counts of the values
   100 to 119; a T1 volume when the count of 110 is more than five times the mean of the 19 others
   (in `double`). For a T1 volume (detected or `-T1`): `\n      T1-weighted MRI image`; a
   preflooding height of 25 becomes 15 (`\n      modification of the preflooding height to 15
   percent`); then `\n      Count how many 110 voxels are present :  <n>\n` (over the whole input),
   `\n      Find the largest 110-component...`, the largest 26-connected component of the voxels of
   110 (`specs/freesurfer-filter.md`'s maximum segment search, with its heap usage messages),
   `done\n      And identify it as the main brain basin...done`, `\n      Main component: <n>
   voxels`.
2. **First statistics.** The CSF value c: over the non-zero voxels of the inner region, the
   cumulative histogram; c is `k / 10 + 1` for the largest k (1 to 255) whose cumulative count
   times 100 is at most 99.8 times the count. The centre: the mean column, row and slice (in
   `double`) of the inner region's voxels above c (for a T1 volume, of those equal to 110); 100 or
   fewer such voxels: `Error("\n Problem in the COG calculation ")` (T1: the five-line message
   about normalized white matter, 110 and control points). Its voxel: each coordinate `(int)(x +
   0.5)`. `Imax`: the largest k whose cumulative count (voxels above c) times 100 is at most the
   count times 100 (integer product). Then each inner voxel at `Imax` or above becomes `Imax - 1`
   (as a byte), the histogram of the inner non-zero voxels is made, and the radius is the root
   mean square distance (in `double`, `(dx² + dy²) + dz²` summed in scan order) of the inner
   voxels above c to the centre (`Error("\n Problem with the radius calculation ")` when there is
   none). `\n      first estimation of the COG coord: x=<int> y=<int> z=<int> r=<int radius>`;
   `-c` replaces the centre (`\n      modification of the brain COG: x=.. y=.. z=..`), `-r` the
   radius (`\n      modification of the brain radius to <r>`). The estimated size is `(unsigned
   long)(4.19 r³)` (`pow`), `\n      first estimation of the main basin volume: <n> voxels`. When
   20 r >= 9 min(W, H) (r here half the radius, truncated): `\n main radius too high`.
3. **White matter statistics.** A cube of side 2r (r half the radius) around the centre: columns
   from `max(2, x - r - 1)` (then pulled back so that it ends by W-2), rows from
   `max(2, y - 2r - 1)` (shifted up, away from the neck), slices like columns (FS-1650 when it
   starts outside). For each voxel of the cube, the mean of the 3 x 3 x 3 block starting at it
   (offsets 0 to 2; the 27 values summed in `float`, the row offset outermost, then the slice
   offset, then the column), divided by 27; where the mean is above 2c and below `Imax - 1`, the variance of the
   block about it (in `float`, /27), else 1000. Then for each cube voxel not on the cube's faces,
   the mean (in `float`) of the 27 variances around it; the smallest such mean so far (a tie
   included) with a mean of 0 adds the voxel's rounded mean to a white matter sum; the counts and
   the variance sums per rounded mean; each value with at least 100 voxels gets `count² / sum`,
   the others 0 (counts of whole numbers, sums and the table in `double`; the voxels of 1000 count
   in the sums like the others). **The variance summed per rounded mean is the block's own**, not the mean of 27 (that one only finds the smallest). For a T1 volume the white matter values are fixed (intensity, half
   bounds, max, min 110, variance 5); otherwise §3.3a finds them in the table. White matter darker
   than c (a head whose commonest mean is 0 too): four line ends, three lines of 43, 47 and 47 stars, `White matter intensity <w> is
   lower than CSF intensity <c>.`, `Please examine input images.  Will terminate ...`, three lines of 47 stars, and the
   strip fails (§2.6). (§3.2's `T1-weighted MRI image` has no blank after its line's end.) The variance and the last word on the minimum: §3.3a, 6. Too dark (intensity + variance below 80): the volume scaled so that the
   white matter's maximum becomes 160 (`\nmean intensity too low !`, `\nModification of the image:
   intensity*<scale %2.2f>`; each voxel `min(255, scale v)` truncated) and §3.2 again; already
   scaled (scale within 0.1 % of 1): the strip fails.
4. **The global minimum and the seeds.** Of the cube's voxels not on its faces whose mean **equals** the
   white matter's upper half bound (a `float`, not rounded), the one with the least variance mean (it
   must lie below the largest of all; of equal ones the first by slice, row, column) becomes the
   global minimum: the voxel in the middle of its block (its value set to
   `Imax`; with none, the centre's own three numbers stand in for its place in the cube; out of the volume: `\nWM coord (i, j, k) out of bounds (W, H, D), normalization
   failed?\n` and `Error("indices out of bounds\n")`). With the atlas's seed points: the
   cerebellum's mean and standard deviation (in `float`) over the voxels whose cerebellar prior is
   above 0; `\n      Looking for seedpoints `; two seeds in the cerebellum (value within half a
   deviation of the mean, cerebellar prior above 0.9, more than 10 voxels from the others), then
   seeds in the white matter (value within its bounds, brain prior above 0.995, more than 40
   voxels from every seed) up to 20 in all (scan order, slices outermost; the distances only to the seeds **the atlas has found so far**, not to `-s`'s nor to the global minimum; the mean and the deviation over the inner region); `\n        <n> found in the cerebellum ` and
   `\n        <n> found in the rest of the brain `. Each seed's value becomes `Imax` and the seed
   joins the global minimum's basin; for a T1 volume, so does each voxel whose 3 x 3 x 3
   neighbourhood lies in the main 110 component. Then `\n      global maximum in x=.., y=..,
   z=.., Imax=..`, `\n      CSF=.., WM_intensity=.., WM_VARIANCE=..`, `\n      WM_MIN=..,
   WM_HALF_MIN=.., WM_HALF_MAX=.., WM_MAX=.. `; a variance above 20: `\n Possible problem with the
   variance too big` (it becomes 15); a minimum at most 2c: `\n Possible problem with WM_MIN too
   small`, the minimum becomes `(int)max(w / 2, w - 1.5 variance)` (w the intensity, w / 2 whole) and the
   lower half bound the larger of itself and w less the variance (both after the lines above). Where the
   smallest variance mean of the cube is 0, the mean of the rounded means there (whole) is 110 and the
   maximum is 110: intensity 110, variance 5, before the lines. `\n      preflooding height equal to <h> percent`.
5. **Flooding.** The inner voxels above 0 by value, from `Imax - 1` down to 1, in scan order
   within a value: each looks at its six face neighbours' basins; with none, it starts a basin of
   its own (depth its value); else it joins the deepest (**of equally deep ones the first in the order slice -1, slice +1, row -1, row +1, column -1, column +1**: another order gives 166 basins others on ds002422), and the neighbouring basins whose depth
   is within the preflooding height (`100 (depth - value) < h Imax`) merge into it. With the
   watershed analysis on, a voxel whose 3 x 3 x 3 mean and variance (integer) lie in the white
   matter's bounds counts as ambiguous in an auxiliary basin. **The basins' histogram B** (§5.4 step 5 reads it) is made here and only here: when a voxel's deepest neighbour lies at that moment in the global minimum's or a seed's basin, and its value (of the weighted volume) is above 0 and **not above the white matter's
   minimum** (step 4's last word, not yet widened), that value is counted once. A voxel that starts a basin, and every voxel of a basin that joins the main one later (here, thanks to the atlas, by likeness), is never counted. `\ndone.`, `\nAnalyze...\n`; then
   `\n      main basin size=<n %8ld> voxels, voxel volume =<v %.3f> ` and `\n                     =
   <n v %.0f> mmm3 = <n/1000 v %.3f> cm3` (FS-1656); the global minimum's and the seeds' values
   given back. `\ndone.`
6. **Post-analysis.** `\nPostAnalyze...`. A main basin under a fifth of the estimate:
   `\n      Main basin size probably too small...looking for complement...`, the largest auxiliary
   basin under twice the estimate met in a box above the centre joins the main basins (with `p = (int)(radius / 5)`, the radius of step 2: columns `(int)(x - p)` to `(int)(x + p) - 1`, rows `(int)(y - 2p)` to `(int)y - 1`, slices as the columns with z, the centre in `double`; columns outermost, then rows, then slices, the first of equals; what is asked at a voxel is the basin of the voxel it **points to**: FS-1657) (`OK`,
   `      Corrected main basin size = <n>`) or `Could not find a correcting basin` (FS-1657,
   FS-1658). With a basin prior: `Basin Prior`, each basin's prior (the sum of its voxels' brain
   priors), each auxiliary basin whose mean prior is above the basin prior merged into the main
   one, ` <n> basins merged thanks to atlas `. With the analysis on, the auxiliary basins whose
   voxels look like white matter merge (§3.7: the passes, exactly), repeatedly until none does:
   `\n      ambiguous basin, merged: at least <a> ambiguous voxels; size: <s> voxels` each;
   `\n      ***** <n> basin(s) merged in <q> iteration(s)\n      ***** <m> voxel(s) added to the main
   basin\n`; the others `      ambiguous basin, non merged: <a> ambiguous voxels; size: <s>
   voxels`. `done.\n`

### 3.7 The auxiliary basins' merging, pass by pass (relay 56)

**Thanks to the atlas** (the basin prior), exactly: each basin's prior is the `double` sum, in scan order over the inner volume, of the brain map's `float`s at its voxels' prior voxels: §3.0's T and `floor`, only where all three numbers are above 0 and below 128 (no clamping here). A basin is merged when that sum over its size (`double`) is **above the prior as a `float`**: without `-b` 0.32 is 0.319999992847..., so a mean of exactly 0.32 passes. The main basin's size grows by each; no other basin's numbers change.

**By their likeness to white matter** (the analysis on)

All passes go over the inner volume (2 voxels from each face) in scan order (slices outermost, then rows, then columns). A basin's **own voxel** is the one its record hangs on: the voxel that started it (of merged basins, the one they were merged into). Every other voxel points to it.
Each basin has a count `m`, 0 at first, **which is never set back**. A round:

1. **Marking.** Each voxel of an auxiliary basin that is not marked yet: of the 27 voxels around it (itself among them) those count that are the main basin's (as it stood before the merging began: voxels of basins merged since do not count), or that are **marked** and point to the same own voxel, and whose value lies within the white matter's half bounds (both included). With 9 or more it is marked, at once: the next voxels of the pass see it. (For an own voxel only the main basin's count:
   it points to no voxel, and the others of its basin do not see it either.)
2. **Merging.** Each marked voxel: when its basin was merged meanwhile, it joins. Else, when at least 6 of the 27 around it are marked and point to the same own voxel (never so for an own voxel), `m` grows by 1, and once `m >= t size^(1/3) / 100` (`pow`, `size` the basin's voxels) the basin is merged there and then, with its line. So the marked voxels of the rounds before count again in each round.
3. A round that merged none is the last; `<q>` counts it too.

Then the last pass, in scan order: a voxel whose own voxel is merged joins the main basin; a basin not merged goes, with its line when `m` is above 0 or its own voxel is marked, **but where its own voxel is marked that voxel joins the main basin, and so does every voxel of the basin that comes after it in scan order** (those before it do not): FS-2399 (by default the whole basin goes). On the six recorded heads no basin is refused, in recon-all's call and with `-wat` on T1 and on `nu.mgz`, and nothing changes **(observed)**.

### 3.3a The white matter's numbers from the table (no T1 volume)

`t(k)`, k from 0 to 255, is §3.3's table; halves and thirds are in `double`, `/` between whole numbers cuts towards 0.

0. After the volume was scaled (too dark): `t(k) = 0` from `k = (int)min(max x scale, 256)` on, `max` the number of
   step 4 in the first round, the product in `float`.
1. **The intensity w**: the first k with the largest t. Above 240: an error (§7).
2. **The floor.** From w downwards, to 1 at the lowest, as long as `t(k) >= t(w) / 2`: the last such k is `l`
   (1: an error). The mean of `t(0) ... t(l - 1)` (their sum over `l`) is **taken off the whole table**, and what falls
   below 0 becomes 0. **Everything from here on, the variance too, reads the lowered table.**
3. **The upper half bound H**: from w upwards, to 254 at the most, while `t(k) >= t(w) / 2` (254: an error).
4. **The maximum**: from H upwards, to 254 at the most, while `t(k) >= t(H) / 3` (254: an error): the last such k, M. When
   `w < M`: the least-squares line through the points `(k, t(k))` for k from w to `M + 1`, both counted; the maximum is
   the place where it crosses 0, cut to a whole number. A slope of 0 or none: an error.
5. **The lower half bound h**: from w downwards, to 2 at the lowest, while `t(k) >= t(w) / 2` (2: an error). **The minimum**:
   from h downwards, to 1 at the lowest, while `t(k) >= t(h) / 2`: one below the last such k, m (2: an error). When
   `w > m`: `m' = 3 m / 2 - w / 2` (each part cut), the line through the points from `m'` to w, and the minimum is
   where it crosses 0, at least 0, cut (a k below 0 counts as an empty value: FS-1653).
6. **The variance V**: for each k from h to H `(int)(count(k) / t(k))` with the lowered t; their sum over their number
   (whole), the square root, cut. Then the minimum becomes `(minimum + V) / 2`, and where that is at most `h - 3 V / 2` it
   is `h - 3 V / 2` (3 V first, then halved and cut).
7. When w and H both lie within 2 of 110 and V is below 3: minimum and h are at most 110, w and H are 110, the maximum
   is the larger of the minimum and 110.
8. `w + V` below 80 is "too dark".

A program written from this section alone gives FreeSurfer's eight numbers on 22 volumes of 22 (heads turned, cut, with noise and made darker; four of them "too dark" and scaled) **(observed)**.

## 4. The watershed only (`-wat`)

After §3.6, each brain voxel with a face neighbour outside the brain gets the mean (integer) of
itself and its brain face neighbours; those brighter than c grow the brain three steps: each step
adds the voxels around (26 neighbours, byte coordinates) whose value is within 15 % of the border
value. The result is the input with every voxel outside the brain set to 0; then §2.7.

## 5. The template deformation

recon-all's call (`-T1 -brain_atlas <gca> <lta> T1.mgz brainmask.auto.mgz`) and every call without
`-wat`. Numbers are IEEE single precision (`float`) unless `double` is said, each operation rounded
where it stands, in the order written, no fused operations; `sqrt` and `tanh` of a `float` are the
`float` functions. A `(int)` is C's truncation. The **source** is the byte volume the surface is
fitted to; the **input** is the byte volume the skull strip received.

### 5.0 The steps

1. The source becomes the input again (the atlas's first weighting undone); where §3.3 had scaled
   the volume by s, each voxel is `min(255, s v)` truncated. With the template weight:
   `Weighting the input with prior template \n` and the weighting of §3.0 on the source, **with `w` the pre-weight again (0.82), not the template weight's own number, which is only a switch**: the surface is fitted to the weighted volume, voxel for voxel the one the watershed worked on (where the second statistics scaled nothing).
2. `\n****************TEMPLATE DEFORMATION****************\n`. The coarse sphere
   `$FREESURFER_HOME/lib/bem/ic4.tri` is read (2,562 vertices; §5.9 for the surface files), then:
   the brain's centre and radius (§5.1), the first fit (§5.3), the tissues' values (§5.4), the
   peeling of the source (§5.2), the fine sphere `ic5.tri` (10,242 vertices; §5.1), the second fit
   (§5.5), the shape's validation (§5.6), the local values (§5.7), the last fit (§5.8).
   `-wat+temp` stops after the first fit; `-first_temp` replaces the second fit (§5.5).
3. The input is masked by the last surface: peeled (§5.2, value 0), then
   `\n\nBrain Size = <n %ld> voxels, voxel volume = <v %2.3f> mm3\n` and
   `           = <n v %.0f> mmm3 = <(float) n / 1000 v %.3f> cm3\n` (n the voxels kept, v the
   voxel volume). This is the strip's result (with `-surf_debug`: §5.10).

**An input that was conformed first** (§2 step 5) keeps the map of a new volume of 256³ voxels of 1 mm: cosines (-1, 0, 0), (0, 0, -1), (0, 1, 0), centre 0, whatever its own centre: it is fitted, and its surfaces are written, in tkregister coordinates, while their files say scanner coordinates (**FS-1851**; the mask is the same, the surfaces' files lie beside the head by the volume's centre). To the bit what `-useSRAS` gives on it (the fourth chain).

Without `FREESURFER_HOME`: `Error("\n\nCannot find the environment variable FREESURFER_HOME\n")`;
a sphere that cannot be read: `Could not open the file (null)\n` (status of `ERROR_NOFILE`).

**Coordinates.** A surface point goes to the volume by the inverse of the volume's scanner
voxel-to-RAS matrix (`-useSRAS`: of its tkregister matrix, `specs/freesurfer-mri.md`), in `float`:
each coordinate `((m0 x + m1 y) + m2 z) + m3`; its **voxel** is `(int)(t + 0.5)` per coordinate (in
`double`), outside the volume when any is below 0 or at the dimension or beyond.

### 5.1 The spheres' places

- **The brain's centre and radius:** over the voxels of the brain's basins, the mean column, row
  and slice (`double`); none: `Error("\n Problem of COG calculation")`. The radius is the largest
  of three truncated extents from the centre: along the columns the farther end, along the rows
  the nearest row (lowest index), along the slices the last slice only. Under 30:
  `Error("\n Watershed Error !\n")` when the white matter's intensity and maximum are 110 and its
  variance 5; else the line below and `Error("\n Watershed Error... Try with the T1-weighted
  volume\n")`. `\n      second estimation of the COG coord: x=<int>,y=<int>, z=<int>, r=<int>`.
  `-c`: `\n      modification of the brain COG: x=.. y=.. z=..`; `-r`: `\n      modification of the
  brain radius to <r>`.
- **The coarse sphere** (radius 1 in its file) is scaled by 0.8 times the radius (a `float`) and
  moved to the centre's surface coordinates; positions `(float)(s x + t)` in `double`.
- **The fine sphere:** from the coarse surface's vertices, the mean position (`double`) and, per
  axis, the bounds; the lower bound starts from the volume's dimension on that axis (width,
  height, depth) and the upper from 0; the half extent is the smaller of the two distances from the
  mean to the bounds. The sphere is scaled by the three half extents, moved to the mean. The
  brain's centre in voxels becomes the mean's (kept as three `float`s of voxels; where the skin's sphere starts, §5.9, it is turned back into surface coordinates in `float`).
  `\n      highly tesselated surface with <n> vertices`.

Vertex normals are those of `specs/freesurfer-surfio.md` §40 (the sum of the faces' unit **corner** normals, not weighted by
area). A **fit** computes them anew after each of its passes, and so does a move by h. A **smoothing** (n times) computes them at
the **start** of each of its passes and not after the last one: what follows it (a move by h, the tissues' or the local values)
takes normals that are one small move old (relay 57; the fourth chain's, to the bit on 10,242 vertices).

### 5.2 Peeling

Of a volume by a surface, for a value w: a scratch volume of the same dimensions; every triangle
(a, b, c) is drawn in it: with d0 = |b - a|, d1 = |c - b|, d2 = |a - c| and D the largest,
`nu = ceil(2 d0)`, `nv = ceil(2 D)`; for v = 0..nv, p = a + ((c - a) v) / nv and q = b + ((c - b) v)
/ nv, for u = 0..nu the point p + ((q - p) u) / nu; its voxel is marked. The outside is voxel
(1, 1, 1) (whatever it holds) and every unmarked voxel joined to it by voxel faces through unmarked
voxels, plus the volume's six faces. w = 0: the outside becomes 0, the answer the count of the
rest; w > 0: the rest becomes w, the answer the count of the outside. A distance h moves the
surface along its normals first (`h n + x`), only for the drawing. `\n      mri_strip_skull: done
peeling brain`.

### 5.3 Fitting

A **pass** moves every vertex at once from the positions the pass began with. For a vertex at x
with normal n and its 1-hop neighbours x_j (in the surface's order, k of them):

- S = (sum of (x_j - x)) / k, d = (sum of |x_j - x|) / k; c = S·n; Sn = c n; St = S - Sn.
- a displacement D (each fit's own). **Its products and its sum** (relay 57): in the first and the second fit all three factors are `double`, each product too, summed left to right and rounded once; in `-first_temp`'s fit, the last fit (§5.8) and the skin's (§5.9) only 0.8 St is a `double` product: the bend's (`0.5f Sn` or `q Sn`) and every force's `n f` are `float` products of `float` factors, each widened and added in the order written, the sum rounded once; in the shape's fit (§5.6) everything is `float`, sums too;
- the step is `0.8 previous + 0.9 D` (the previous step 0 at first), divided by its length when it is
  longer than 1; the vertex moves by it.

**Convergence.** After pass i (from 0), with n vertices: l = (sum of d, a `double` sum) / n and e = (sum over the
vertices of a quarter of the squared distances of their last four positions, before each move
(zeros at first), to those positions' mean, in `double`) / n. The last ten l and the last ten e
(zeros at first) are kept; V(t) = the sum of the squared differences of ten values to their mean
(the mean a sum of tenths); m = V(l) + 10 V(e); the measure is (m_previous + m) / 2 (m_previous 0
at first).

**The first fit:** the source is not read; "brain" is a voxel of the basins. St is divided by its
length when longer than 1. D = 0.8 St + 0.7 Sn + f n (each product and sum in `double`, then
`float`), f = 0.2 a + (b - 0.1) in `double`: a = 0 when any of the points x + h n, h = 10..1 mm
outside, is in a brain voxel, else -1; b = 1 when all the points x - h n, h = 1..14, are in brain
voxels, else 0. The passes go on until, after a pass i > 20, 10000 times the measure is below 5, or
i > 150; then nine passes more. `<n> iterations`.

**Samples.** For a vertex, n1 is the one of the 26 unit vectors to a voxel's neighbours (the offsets
(-1,-1,-1) to (1,1,1) in lexicographic order without the centre) with the least |n1·n| (the first
of equals), n2 the unit vector along n x n1. The 36 samples are the volume's bytes (0 outside) at
x - h n + a n1 + b n2, h = 0..3, a, b in -1..1 (left to right; in the second fit summed in `double` and rounded once to `float`, in the last fit and the skin's every step in `float`); the layer means M_h = (2 centre + the four samples
with |a| + |b| = 1) / 6.

### 5.4 The tissues' values

With the atlas's region parameters on, five **regions** beside the whole brain (GLOBAL): the right
and left cerebellum, the right and left cerebrum, OTHER. A voxel's region: its prior voxel (the
transform, then the atlas's Talairach-to-prior map, each coordinate rounded to nearest) and that
prior's most probable label (the first of equals): a cerebellar label is the right cerebellum's
when it is a right label, else the left's; then right, left; any other OTHER. A label is brain as in
§6; "either side" labels 14, 15, 16, 21 to 24, 72, 77, 80, 85; left: brain, not either side, below 40
or 73, 75, 78, 81, 83, 96; right: any other brain label.

1. **A vertex's region:** going in from the vertex, for h = 0..25, for c = 0..3, for a, b in -1..1,
   the point x - (h + c) n + a n1 + b n2: the first whose region is one of the four named ones; none:
   OTHER. **FS-1661**, a point on this way that lies in the volume but outside the prior grid, or on a prior point without a label (a wrong registration: ds005454's). By default it is passed over like an unnamed one. In FreeSurfer the search **ends** there and the vertex has *no region*; with `reproduce` (the replica gives the recorded brain of ds005454 so, byte for byte) such a vertex:
   - in step 2 counts in the whole brain's histogram alone and in no region's `nb` (13,608 of ds005454's 39,306 counts); and **each point it counts moves the third number of its n2 by one unit in the last place** (its bits as a whole number, plus 1), which the next points of the same nine are made with; n1 and n2 are fresh for each vertex in each of the two rounds, and in step 4;
   - in step 4 takes OTHER's **fluid peak** as its fluid half maximum, and its grey counts go into the whole brain's histogram and into **OTHER's fluid histogram** F (as step 3 left it), which OTHER's step 5 then reads;
   - in the second fit (§5.5) has the bounds M = OTHER's fluid half maximum H, t = OTHER's grey value g, g = OTHER's least grey value m (as §5.4 step 6 leaves them).
2. **The fluid's histograms** (the whole brain's and each region's; the source's bytes): for each
   vertex, the darkest value (below `Imax`, the first of equals; a place outside the volume is passed over, here and in the counts: it is not a 0) at x - h n, h = -2..1; when it is
   below three times the CSF value c, the nine values at x - h n + a n1 + b n2 are counted, in the
   whole brain's and the vertex's region's. The white matter's bounds are then widened by 10 on
   each side (`\n^^^^^^^^ couldn't find WM with original limits - expanding ^^^^^^\n`, always
   printed) and the same counts are added a second time.
3. **Each region's fluid** (regions with more than 10 counts above value 0; the others take the
   whole brain's bounds; the whole brain with fewer than 10 (counts above value 0: 54 zeros are none; with exactly 10 it goes on with what it had): `Error("\n GLOBAL region of the brain
   empty !")`; **both tests belong to the region parameters: without them nothing is tested**, and a brain with nothing but zeros around it goes on). The histogram is smoothed: each entry k from 2 to 253 becomes the sum of the fifths
   (whole numbers) of the five entries around it (k-2 to k+2) as they were; entries 0, 1, 254 and 255
   become 0. The **peak** p: the first largest entry below 3c; the **half maximum** H: the
   last entry from p on (below 3c) of a run at half the peak's count or more (whole-number halves);
   the largest value: 2 more than the last entry of the run from H on (**below 3c, as the two before it**) at half H's count or more
   (`\n Problem with CSF_MAX\n` past 255, unchanged). A line is fitted to the counts from p to the
   largest value (least squares over the values k, in `float` sums; slope a = (N Sxy - Sy Sx) / (N
   Sxx - Sx²), intercept b = -(a Sx - Sy) / N): the largest value becomes `(int)(-b / a)` when a is
   at least 1e-15 in size and finite and the answer is in 0..255; else `\n Problem with the least
   square interpolation for CSF_MAX` or `\n (2) Problem ...`. The least value: one less than the last
   entry of the run down from p at a tenth of its count or more, at least 0; then the mean of it and
   of the line's zero (at least 0) through the counts from it to p, truncated (`\n Problem with the
   least square interpolation for CSF_MIN`). From the largest value on the counts are cleared (at
   the largest value itself kept only where a rounding leaves the weight 1: `(unsigned long)(a k + b)`
   with a = 1 / (max - 3c), b = 3c / (3c - max), for k up to 3c; then 0). A place past 255 in these
   searches ends the program: `ERROR<n>: mri_watershed::analyseCSF - k outside array bounds`, status
   1 (3c above 256). (c is the value before this step, for every region; when the largest value lies at 3c or past it, everything from the largest value on is 0, its own count at exactly 3c too.)
   The CSF value becomes the whole brain's peak. One line per region:
   `\n <name>   CSF_MIN=.., CSF_intensity=.., CSF_MAX=.. , nb = <counts>` (names `  GLOBAL   `,
   ` RIGHT_CER `, ` LEFT_CER  `, `RIGHT_BRAIN`, `LEFT_BRAIN `, `   OTHER   `; FS-1660).
4. **The grey matter's histograms:** (the white matter's bounds as step 2 left them, 10 wider on each side, also in "below the white matter's minimum" and the like from here on) for each vertex, the first depth h = 0..25 at which the 36
   values at x - (h + c) n + a n1 + b n2 (c = 0..3) are white matter: their mean within the widened
   bounds, their standard deviation (the root of the mean square about the mean, over 36) at most the white matter's variance. Then back
   out: the first h' from h down whose value on the normal is below the white matter's minimum less
   half its variance (whole numbers); from h' the first h'' down whose value is below the region's
   fluid half maximum (either may pass the surface: -1). For each depth from h'' to h' - 1, the nine
   values across that lie above a quarter of the white matter's minimum and below its minimum less
   half its variance are counted (the whole brain's and the region's).
5. **Each region's grey matter** (more than 10 counts above value 0, else the whole brain's; the whole brain with fewer than 10: the same error as in 3; both tests with the region parameters alone; in the order GLOBAL,
   1 to 5), from its histogram G, its fluid's F (as step 3 left it) and the **basins' histogram** B
   (§3.6's counts of the main basins' values; it is changed by every region in turn):
   **c is now the whole brain's peak, for every region.** G is smoothed (as in 3); r = (the sum of G at c-2..c+2) / (that of F); G below c becomes 0, from c
   on `max(0, G - r F)` (each `(sum_G F) / sum_F`), truncated, all in `float`. B likewise, with its own sum. (**FS-1663**: where F holds nothing at c-2..c+2, 0 / 0: every value from c on of G, and of B where F is 0, becomes 2^63 in FreeSurfer; by default nothing is subtracted then. **FS-1662**: with c = 0 or 1 the places -1 and -2 are asked for. By default they are 0; with `reproduce`: of G, the entries 255 and 254 of the region before's G as it stands (GLOBAL's: OTHER's F); of F, those of the region before's F (0 once step 3 has worked on it, the raw counts where it had 10 or fewer), of GLOBAL's F 0 at -1 and at -2 the whole number `s5 + 256 s6 + 65536 s7 + 16777216 s8` of the values at (a, b) = (0, 1), (1, -1), (1, 0), (1, 1) in the deepest layer, c = 3, of the last 36 values step 4
   looked at (the last vertex, the last h it tried); of B, c itself at -1 and 0 at -2.) The peak g of B and its half minimum (the last entry of the run down from g, above 0, at
   half its count or more; 0 when g is 0): a line through B from there to g gives the least grey
   value (`(int) max(0, -b / a)`) or `\n Problem with the least square interpolation in GM_MIN
   calculation.`. When B's sum (a `float` sum of its entries: it does not wrap, 226 entries of 2^63 are not under it) is under 100,000 every entry of B becomes 1. T = B G (products of
   whole numbers of 64 bits, **which wrap**: 2^63 times an even count is 0; then a `double`): the grey value becomes T's first largest entry below the white
   matter's minimum (kept when T is 0 there); L = one less than the last entry of the run down from it
   at a quarter of its count or more (T's own numbers are `double`s: the quarter is not cut to a whole number; the peak is looked for with the largest so far kept as a `float`); L' = max(0, 3 L / 2 - g / 2) (whole-number quotients); a line
   through T from L' to g gives the least grey value again (`\n (2) Problem ...` when it cannot).
   **Checked whole** (relay 58, for the fourth chain's question 12; its reading of B "prepared once" and of another going-out value were ways round one missing sentence: what B counts, §3 step 5): a model of steps 2, 4 and 5 with FreeSurfer's own coarse surface and the weighted volume gives its histograms to 0 to 12 counts of 40,000 to 150,000 (the model's voxels in `double`; with the T1 itself a sixth of them are others), with H as step 3 says it (with H - 1 or H + 1 hundreds are off);
   and from FreeSurfer's F, G and B this step gives every number of it, g, its half minimum, L', both least values, for all 36 regions of six heads and for two calls without the atlas, B handed on from region to region. (One of them is FS-1663: ds004173's OTHER has no fluid at c - 2 to c + 2: G becomes 2^63 at every value from c on, B at every value where F is 0 and 0 where it is not.) All the numbers of these calls are in the fourth chain's folder `from-spec-writer/`.
   "Problem with the least square interpolation in GM_MIN calculation." is said where B's half minimum is its peak itself (one point: 0 / 0): GLOBAL in three of the six heads, where the peak stands beside the flood's limit.
   c is the whole brain's new peak; the white matter's minimum, for T's peak too, is the widened one (10 lower); a voxel outside the volume counts as 0 in the 36 values' mean and deviation and is left out of the histograms.
   *The lines' arithmetic*: the four sums are `float`s, each addition rounded (T's products and sums in `double` first), and so is everything after them (of 2,000 made histograms none gave another whole number in `double`).
6. **The bounds.** `\n   \n                     CSF_MAX  TRANSITION  GM_MIN  GM`; for each region (the
   whole brain alone without the regions), with F the fluid's peak, M its largest value, H its half
   maximum, m the least grey value, g the grey value, all whole numbers: the transition t = F + ((g -
   F)(M - F)) / (M + g - m - F) (a zero divisor: `\n Problem with MRI_var->TRANSITION_intensity\n`,
   t = 0). `\n  <name>  \n  before analyzing :    M,      t,        m,   g`. Then M = min(t, M); m =
   max(t, m, W/4) (W the white matter's minimum); g = max(g, m); and
   - by default: t = (2m + t)/3; H = min(F/2 + min(M, t)/2, H); when M = t, M = (H + t)/2; g = (g +
     3t)/4;
   - `-less`: when m = t: t = (3m + g)/4 and g = (g + m)/2; else t = m and g = (g + 2m)/3; H as above;
     M = (H + t)/2;
   - `-more`: when m = t: t = (F + 3t)/4 and g = min(m, (g + 3t)/4); else t = (m + t)/2 and g = (g +
     3t)/4; H = min((F + min(M, t))/2, H); when M >= t, M = (H + t)/2.
   `\n  after  analyzing :    M,      t,        m,   g`. `-man M t g`: `\n      Modification of the
   parameters manually`, the three replaced, `\n    after  analyzing :    M,      t,        g,   m`.

### 5.5 The second fit

`\n      matching...`; with the regions, the fine sphere's vertices get theirs (§5.4.1), **with the normals of the sphere as its file was read**, not those of the stretched one (the first pass is the first to make new ones); without,
every vertex is the whole brain's. D = 0.8 St + q Sn + f n (St limited to 1, the sums in `double`):

- q = (1 + tanh(F0 (1/R - E0))) / 2 in `double`, R = d² / (2 |c|) with c = S·n recomputed in
  `double`, E0 = (1/3.33 + 1/10) / 2, F0 = 6 / (1/3.33 - 1/10); c = 0: `Error("\n Problem with the
  normal component being zero")`.
- f = i + tanh(0.1 c), i from the 36 samples of the source and the region's M, t, g; v the first
  layer's centre: v = 0: -0.25; v <= M: -0.1; v < t: 0; else, with the layer means M_h: when M_1 and
  M_2 are below t: -0.1 if 100 M_0 > 90 M_1 and 100 M_1 > 90 M_2, else 0; else with G layers of mean g
  or more and T layers of mean below t: T >= 3: -0.2; G >= 3 and M_0 > t: 0.7; G = 2 and M_0 > t: 0.5;
  T = 0: 0.3; else over the 36 samples, G those at g or more, T those below t, N the rest (a sample that is both, where a vertex without a region has t above g (FS-1661), counts as G; in the layers' means' question above it counts in both): T >= 18:
  -0.3; G >= 18: 0.5; G >= 15: 0.3; G > 9 and T < 9: 0.5; N > 30: 0.1; else 0.

The passes end as the first fit's, with 1 in place of 5 and 100 in place of 150.
`<n> iterations`.

`-first_temp` instead of all this (nothing printed): D = 0.8 St (in `double`) + 0.5 Sn + f n, f = 0.25
where the source's voxel at the vertex is not 0, else -0.25; the passes end one pass after a pass
i > 10 with 10000 times the measure below 1, or after i > 60: the pass that meets the test is the
last.

### 5.6 The shape

`\n\n*********************VALIDATION*********************\n`.

1. The **template sphere**: `ic5.tri` read again, centred on its vertices' mean, scaled so that its
   root-mean-square radius (a `float`; 100 over it in `double`) is 100.
2. A copy of the surface is **smoothed** ten times (each vertex to the mean of itself and its
   neighbours' mean, all at once). Its **curvature field**: the mean curvature of the second
   fundamental form over the 2-hop neighbourhoods, averaged 20 times over the neighbours (here, in the distances, the pulls and the darkest point's e alike: a `float` sum, the vertex's own number first, then its neighbours in order, over their `float` count),
   normalized to mean 0 and deviation 1 (the library prints `curvature mean = .., std = ..`). Its
   **distance field**: the distance (`double`, then `float`) of each vertex to the mean position,
   averaged and normalized likewise (a second such line). The surface itself is smoothed the same way
   and stays so.
3. The template `$FREESURFER_HOME/average/rigidly_aligned_brain_template.tif` is read (the TIFF
   reader's line per page): six float images over the sphere, columns the polar angle, rows the
   azimuth (**the picture's last line is row 0**: `specs/freesurfer-io.md` §148 item 4); pages 0 and 1 the curvature field's mean and variance, 3 and 4 the distance field's. Its
   value in a direction is bilinear: **in an error** `specs/mris_register.md` §4's sampling B (radius 100), **at the vertices at the end** `specs/mrisp_paint.md` §3's sampling (the table's arctangent and the C library's: on one head the error is 5.604924, printed 5.60, with the first and 5.605053 with the second).
4. **The error** of a field: over the vertices (at the template sphere's positions), z = (value -
   mean) / deviation (all `double`; the variance's root; 4 where it is under 1.2e-7); those not finite or above 5.3 (the `float`; one far **below** 0 counts)
   left out; the mean of z² and the variance of z² (1000 when none is left). The two fields' errors
   averaged: `before rotation`. Without `-atlas`: `\nNo Rigid alignment: -atlas Mode Off (basic atlas
   / no registration)`. With it: `\nRigid alignment...`, for the ranges R = 32, 16, 8, 4 degrees the
   rotation of the sphere (three angles a, b, g from -R to R in steps of R/4, nine each, a outermost, g innermost; R in radians a `float`) with the
   least error (the two fields' mean; the first of equals), kept when it beats no rotation (`\n      scanning <R %5.2f> degree nbhd, min sse =
   <%5.2f> at (<%5.2f>, <%5.2f>, <%5.2f>)`, printed in every case: the angles 0 and the error so far where nothing is better), the fields' positions turned by it, **for good: the next range starts there**; `\ndone`. The turn: with the sines and cosines of the three angles as `float`s, `x' = (x cacb + z (-cacgsb - sasg)) + y (cgsa - casbsg)`, `y' = (-x cbsa + z (cgsasb - casg)) + y (cacg + sasbsg)`, `z' = (z cbcg + x sb) + y cbsg` (`cacgsb` is ca cg sb, and so on: products from left to right, everything `float`). The
   template's four fields are sampled at the vertices' (turned) positions. `\n      before rotation:
   sse = <%2.2f>, sigma = <%2.2f>\n      after  rotation: sse = .., sigma = ..` (sigma the root of the
   variance).
5. **Wrong vertices:** `\nLocalization of inacurate regions: Erosion-Dilation steps`; per vertex s =
   half the sum of the two fields' (value - mean)² / variance; wrong when s is 25 or more (the own fields at the turned positions). The marks
   (1 or 0) are averaged with the neighbours' three times and those under 1 cleared, averaged five
   times and set to 1 where they are above 0 and s is above 25, averaged three times; those above 0
   are wrong. FS-1664 (kept in both modes): the neighbours count as 0 in these averages, so none ever
   survives, and what follows for a refused shape never happens. `\n      the sse mean is <%5.2f>, its var is <%5.2f>   \n      before
   Erosion-Dilatation <%5.2f>% of inacurate vertices\n      after  Erosion-Dilatation <%5.2f>% of
   inacurate vertices` (the second number the root of the variance). More than 20 %: `\n            <p>%
   of 'positive' inacurate vertices\n            <q>% of 'negative' inacurate vertices` (farther from
   the centre than the template, nearer), `\n\n      The surface validation has detected a possible
   Error\n` and without `-atlas` `      If the final segmentation is not valid,\n      try using the
   option '-atlas'\n`: the shape is **refused**. Else `\n      Validation of the shape of the surface
   done.`.
6. `\nScaling of atlas fields onto current surface fields`: with `-atlas` the template's fields are
   scaled to the surface's own (curvature, then distance; without it they have no effect). The own fields are made anew from the smoothed surface: the curvature and the distance averaged 20 times as in 2, **not normalized**. With the
   own field's mean μ and variance v (v = the mean of the squares - μ²; σ its root) and the template mean field's μ', v', σ', the means become ((x - μ')
   σ)/σ' + μ and the variances x (v/v') (all `double`, stored as `float`s); then up to ten times, μ and v over the vertices with (own -
   mean)² / variance below 10 (that difference a `float`; **the sum of squares starts from the last variance**, not from 0; the sum of the values from 0, from 1 where the last variance is 0), the fields scaled
   again from the last μ, v, σ to the new ones, until q, 0.1 at first and then (q + |change of μ| / the new σ) / 2, is 0.01 or
   less.
   **Checked** (relay 59): a program of 4 and 6 (the folder `freesurfer-mri-watershed-spec-check`) gives FreeSurfer's error before the turn, 80 errors of 80 looked at during it, every turned position and all eight fields to the last bit on ds000005 with `-atlas`. Its ranges: 32 degrees (0, 0, -8), least error 3.4402; 16: (0, 0, -4), 3.4234; 8: (2, 0, 2), 3.2745; 4: (-1, -1, 0), 3.2730; the scaled curvature: 4 rounds, 9,956 vertices in the last, mean -0.0134725631, deviation 0.0125942765; the distance: 10 rounds, 8,559, 68.516997412, 5.304706872. (Without the atlas's registration, `-T1 -atlas`: (0, 0, -8), none, (2, 0, -2), none.)
7. (**Never reached**, as no mark survives 5: FS-1664. So are §5.8's words on a refused shape.) With `-atlas` and a refused shape: `\nCorrecting the shape of the surface...`, passes with D = ct
   St + q Sn + f n (all `float`): f = 0.5 tanh(2 (template distance - distance) / its deviation) at a
   wrong vertex (the distance to the vertices' mean), 0 elsewhere, averaged twice over the neighbours;
   ct 0.8 and q 0.5 where f or the last step is not 0, else 0.2 and 0.1; the step 0 where |f| is under
   1.2e-7; the steps averaged three times over the neighbours that do not point away. They end one
   pass after 10000 times the measure is below 1 past pass 10, or past pass 48. `<n> iterations`; the
   scaling of 6 again, with its line.

### 5.7 The local values

`\n\n********FINAL ITERATIVE TEMPLATE DEFORMATION********`, `\nCompute Local values csf/gray`.

1. For each vertex, at the distances e = 10, 9.5, ... , -9.5 mm along its normal, the input's
   trilinear samples at e, one mm further in (g) and one further out (f): where f < sample < g, f <
   min(2c, M) (M the whole brain's) and g > c, the image's derivative inwards (its direction one for a vertex: the place `V(x) - V(x + n)` in `float`, not divided by its length and not made anew for each e; the sample's own place is `V(x + e n)` in `float`; Gaussian-weighted
   differences, deviation 1 voxel, `specs/freesurfer-volume.md`): the steepest above 0 gives the
   vertex's fluid value f, grey value g and distance e. Kept when its derivative is above 5.
2. When fewer than three quarters of the vertices lack one: c = (int)((c + mean f) / 2), and the whole
   brain's grey value likewise. (Means over none are not numbers, and every comparison with them fails. With `-atlas`, which comes here every tenth pass, c can sink to 0: from then on no sample is below 2c, no vertex keeps a value of its own, and all take 0 and the grey value: a child's head without its registration, from the 21st pass on. **FS-2463**, kept in both modes.)
3. A kept vertex whose e differs by less than 3 mm (strictly) from the mean e of its kept neighbours has f, g and weight 1
   (weight 0.5 when no neighbour is kept); any other c, the whole brain's grey value and weight 0.2
   (with `-atlas`: L = (the scaled template distance - the vertex's own distance, averaged 20 times) / (the root of the scaled variance), all `float`. Where L is above 0 and the input's trilinear value at the vertex is above step 1's mean f (before 2) and below the white matter's intensity: the grey value is halfway to that value, the weight
   0.5 where L² is below 1, else 0.25; the fluid value stays c).
4. f and g are averaged with the neighbours' by their weights twice (the weight: the mean of the
   weights); then each vertex's mean and deviation of f and of g over itself and its neighbours, the
   deviations held within 5 and 20; then all four averaged by the weights five times; the
   **transition** is (f dev_g + g dev_f) / (dev_f + dev_g). **The arithmetic** (relay 59; a last bit moves a value across a whole number about once a head, and the last fit with it):
   - an average by the weights: the vertex's own value times weight a `double` product, each neighbour's a `float` product, widened; the sums own first, then the neighbours in order: those of f, g and the weights in `double`, **those of the two deviations in `float`**; the quotient by the sum of the weights in `double`, stored as `float`; the new weight that sum over their number;
   - the mean: a `float` sum over a `float` count; the deviation: the root of max(0, (the sum of the squares, each square and addition in `double`, stored as `float` after each) / count - mean²), the quotient, the square and the difference in `float`;
   - the transition: the two products and their sum in `double`, the sum of the two deviations in `float`, the quotient in `double`, stored as `float`.

   So 0 of 30,726 values differ in the last bit on each of four calls; wholly in `double` a third of them do.

### 5.8 The last fit

`\nFine Segmentation...`. The source is read (with `-atlas` and a refused shape: the input within the
surface, or near the faces with a wrong vertex as far as the template reaches; three lines of the
centre's search). D = 0.8 St (`double`) + q Sn + f n (+ the atlas's two pulls):

- q as in §5.5 but wholly in `float`, its constants too (E0 = (1 / 3.33f + 1 / 10f) / 2, F0 = 6 / (1 / 3.33f - 1 / 10f) = 29.955021), with R = d² / (2 (|c| + 0.00001)).
- f from the samples and the vertex's own values truncated (fluid F, transition t, grey g), v the
  first layer's centre, X the white matter's (widened) maximum + 25; **St is not limited here**: v = 0: -0.25; v <= F: -0.1; v < t: 0; v > X:
  -0.1; else going in 1 to 9 mm along the normal, at the first place where the value and the one
  before it are both below t (a refused shape only): -0.1; both above X: -0.2; else as §5.5's
  comparison of the layers with t and g, the last 0.1 being 0.15.
- With `-atlas` (weight w = 0.25; 1 for a refused shape) two pulls along n: p1 = (0.25 w (template distance - distance)) /
  variance in `double` (the distance too, unrounded), stored as `float` (the distance to the mean of the places the pass starts from, **not** averaged), then averaged twice over the neighbours; p2 = (-0.0002 w (template curvature - curvature)) / variance, that difference a `float`, the rest `double`, stored as `float` (the curvature at the pass's places, averaged 20 times as in §5.6.2), not averaged. They stand last in D: (((0.8 St + q Sn) + n f) + n p1) + n p2, each `n p` a `float` product. After the passes of number 10, 20, ... (from 0), with the places they
  leave: the scaling of §5.6.6 (distance, then curvature; from the scaled fields as they stand) and all of §5.7 again (c and the grey value move on from their last values); at the 30th a refused
  shape is checked again (§5.6), with its message.

The pass that meets 10000 times the measure below 1 past pass 10, or past pass 100, is the last.
`<n> iterations\n`.

Then **the darkest point**, `-dark` passes (10): at x + e n, e = -1, -0.5, 0, 0.5, 1, the input's
trilinear sample (1000 outside: a coordinate below 0 or at the dimension or beyond; between half a voxel past the last voxel's middle and the dimension the sampler's own outside value, 0, the darkest there is); e of the first darkest (0 when all are outside), averaged twice
over the neighbours, held within ±0.5: D = 0.8 St (`double`) + 0.5 Sn + e n (`0.5 Sn` and `e n` `float` products).

### 5.9 The surfaces' files

Written by the library (`specs/freesurfer-surfio.md`) with the input's geometry, in scanner
coordinates, or with `-useSRAS` in tkregister coordinates. FS-1666: a name of 512 bytes or more with
its ending.

- `-brainsurf <name>`: `<name>_brain_surface`, the last surface.
- `-shk_br_surf <h> <name>`: the same, smoothed 5 times (as §5.6.2) and moved in by h mm along its
  normals.
- `-brainsurf`, `-surf` and `-shk_br_surf` share ONE name, the last given. With `-shk_br_surf` the surfaces of `-surf` start from the shrunk one (smoothed 5 times, moved in, then moved out by 3 mm for the inner skull).
- With `-wat+temp` (the first fit alone): `-brainsurf`, `-shk_br_surf` and `-surf_debug` work on the first fit's surface (2,562 vertices); `-surf` and `-LABEL` write the brain's and the inner skull's from it, then always fail: `\n      outer skin surface matching...`, `Problem in find normal`, status 1, no volume (both modes).
- `-surf <name>` (and `-LABEL`): `_brain_surface` smoothed 5 times; `_inner_skull_surface`: that moved
  out by 3 mm, smoothed 5 times; `_outer_skin_surface`: `ic5.tri` scaled by 1.8 times the radius at
  the brain's centre, `\n      outer skin surface matching...`, fitted to the input (below), smoothed 3
  times; `_outer_skull_surface`: that smoothed 3 times, moved in 3 mm, smoothed 5 times.
- The skin's fit, exactly (relay 57): D = `(float)(((double) St * 0.8 + (double)(0.5f Sn)) + (double)(n f))`: **`n f` is a `float` product of its own, rounded before it is widened** (it makes no difference for f = -0.25, 0.5 or 0, and does for -0.2, -0.1, 0.1, 0.3, 0.7, -0.3, that is where the surface touches the image), f a `float`. B = min(white matter's intensity / 3, M), **a division of whole numbers**, then a `float` (B/2 too); t the
  whole brain's transition; v = 0: -0.25; v <= B/2: -0.1; M_0 and M_1 below B: -0.2; else §5.5's
  comparison with B in place of t and t in place of g (M_0 compared with t; 25 in place of T >= 18). It
  ends at the pass that meets the measure below 1 past pass 20, or past pass 200. `<n> iterations`.

### 5.10 Labels and the drawing

- `-LABEL`: `\n      tissue label process`; the volume 0; the four surfaces read back, each moved in 1
  mm and its inside filled (§5.2) with 1 (skin), 2 (outer skull), 3 (inner skull), 4 (brain), in that
  order; after the second, `\n\nSkull Size = <n %ld> voxels, voxel volume = <v %2.3f> mm3\n           =
  <%2.0f> mmm3 = <%2.3f> cm3\n`. Then a voxel of 4 whose input is below (2M + t)/3 becomes 3, above (g +
  W)/2 becomes 5; a voxel of 2 above (g + W)/2 becomes 6 (whole numbers, the whole brain's values; W the white matter's **widened least value**, 10 lower). The
  result is this volume. **FS-1665**: the files hold scanner coordinates, and reading one back gives tkregister coordinates (`specs/freesurfer-surfio.md`'s reader); FreeSurfer puts **those** through the scanner map (§5.0), so every label lies off by the volume's centre; that is `reproduce`. By default they go through the tkregister map. With `-useSRAS` both are one. (The normals the surfaces are moved along are those of the surface as read back.)
- `-surf_debug`: the result is the input with the surfaces drawn: after the first fit, after the last
  one, and each of `-surf`'s but its smoothed brain surface: 255 at the triangles' points (§5.2), 80 at the vertices' voxels. With `-LABEL` too the drawing is the result, not the labels.

## 6. Labels

Brain: a label that is not unknown and is below `Dura`, or a corpus callosum label
(`specs/freesurfer-volume.md`'s colour table). Cerebellar white matter: left or right cerebellum
white matter; cerebellar grey matter: left or right cerebellum cortex.

## 7. Messages of the white matter's analysis (no T1)

`Error("\nw=White Matter =Intensity too high (>240)...valid input ?")`, `Error("\n WM_HALF_MIN was
too low.(1)")`, `Error("\n WM_HALF_MAX was too high (254)")`, `Error("\n WM_MAX was too high
(254)")`, `Error("\n Interpolation problem in the white matter curve analysis\n")`, `Error("\n
Problem with WM_HALF_MIN too small")`, `Error("\n Problem with WM_MIN too small")`, `Error("\n
Interpolation problem in the white matter analysis")`, `Error("\n Problem with the variance
calculation ")`.

## 8. The defects (`larmorx_core::defects`)

FS-1650 (the white matter cube outside the volume), FS-1651 (11 seeds or more with the atlas's: every
seed is kept), FS-1652 (a seed beyond the volume), FS-1653
(the white matter fit below the histogram), FS-1654 (an option's values past the arguments),
FS-1655 (a 51st `-mask`), FS-1659 (`-no_ta`, `-no_seedpt`, `-no_wta` without effect), FS-1656 (the main basin size's heap addresses: printed numbers that
change from run to run), FS-1657 (the complement search's reading and crash), FS-1658 (searches
outside the volume). The template deformation's: FS-1660 (the printed counts), FS-1661 (a vertex
without a region), FS-1662 (values before the histograms), FS-1663 (a division of 0 by 0), FS-1664
(the marks' erosion: no switch, FreeSurfer's behaviour in both modes), FS-1665 (the labels' coordinates), FS-1666 (long surface names); the
program's: FS-1667 (`-keep`'s slices), FS-1668 and FS-1669 (the atlas's transform), FS-1670 (`-dark`
below 0), FS-1671 (more than 20 exclusion masks: a crash, status 139; every mask applied by default).
FS-2399 (§3.7: a basin refused joins in part). Each with its `reproduce` switch as `defects.rs` says.

## 9. Validation plan (for the clean room)

The open probe `validation/investigations/freesurfer-mri-watershed-probe/` (its README) runs the
official program and a candidate on recon-all's call on the six recorded heads and on the option
cases of §1, §2, §4 and §5, and compares the exit status, standard output (the heap usage numbers and
FS-1656's sizes masked), the masks' overlap and the volumes and surfaces written.

What to expect: with `reproduce` and the C library's own `tanh`, FreeSurfer's bytes. The fourth chain's clean room had them on 2026-12-28 for every form of `-wat`, for recon-all's call on the heads whose registration is right and for some sixty calls with the options of §1; where its arithmetic differed in one last bit anywhere, a few vertices moved. So a difference is a finding, not a tolerance. How far a single last bit reaches (observed, 2026-12-22): the fits compare bytes with thresholds at every pass, so the
last bit of one function moves the surface: the official program's result with its `tanh` correctly
rounded instead of the C library's differs from its own in 21 to 14,675 voxels of 1.3 to 2.1 million on
four of the six heads (Dice 0.9963 to 1.0000; on the other two a defect's correction changes the brain
as well). A result within Dice 0.996 of the official one is
within the program's own numerical spread on recon-all's call. With `-atlas` the spread is wider: the
last bit of the same functions and of `atan2f` moves the brain to Dice 0.993 (one head). Against fMRIPrep's brain masks of the same heads (another
method) the official results have Dice 0.936 to 0.957; ds005454-sub-16's strip fails in FreeSurfer
(Dice 0.52: its atlas registration is wrong there) and is no reference.
