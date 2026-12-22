# `mri_watershed` (FreeSurfer 8.2.0): behaviour spec

Status: in progress (queue items 3.6-02 to 3.6-06; track G relay 1): the command line (§1), the
program's paths (§2), the watershed (§3) and the watershed-only strip (`-wat`, §4) are complete;
the template deformation that recon-all's call runs after the watershed (§5) and the surfaces'
outputs are to come (relays 2 and later). Written by the replica's author (track G) as the spec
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
     (§5; not yet specified).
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
     `k`); a coordinate beyond the volume: FS-1652.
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
   An option whose values run past the arguments: FS-1654.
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
   voxel to voxel is made voxel to voxel for the input (its RAS-to-RAS matrix printed, the
   voxel-to-voxel one printed; not yet specified: relay 2). Three prior maps of the atlas's prior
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
   volume, and its **height** as the slice count): the post value where it is below 2, else the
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
   (x, y, z) goes to the prior voxel `floor` of T (x, y, z, 1) (each coordinate, in `float`).
   Each voxel: its prior voxel clamped to the grid; when all three coordinates are above 0 and
   below 128, the value times `w + (1 - w) p` (in `float`; w the pre-weight, p the brain map's
   value there), else 0; written back as a byte (clamped, rounded).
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
   the others 0. For a T1 volume the white matter values are fixed (intensity, half bounds, max,
   min 110, variance 5); otherwise the peak of that table and its half-height bounds give the
   white matter's intensity, its bounds by least-squares line fits on each side (§7: the messages
   when they fail). White matter darker than c: a box of stars, `White matter intensity <w> is
   lower than CSF intensity <c>.`, `Please examine input images.  Will terminate ...`, and the
   strip fails (§2.6). The variance: the root of the mean (integer) of `(int)(count / table)` over
   the half-height bounds. Too dark (intensity + variance below 80): the volume scaled so that the
   white matter's maximum becomes 160 (`\nmean intensity too low !`, `\nModification of the image:
   intensity*<scale %2.2f>`; each voxel `min(255, scale v)` truncated) and §3.2 again; already
   scaled (scale within 0.1 % of 1): the strip fails.
4. **The global minimum and the seeds.** The cube voxel whose mean equals the white matter's
   upper half bound with the least variance mean becomes the global minimum (its value set to
   `Imax`; out of the volume: `\nWM coord (i, j, k) out of bounds (W, H, D), normalization
   failed?\n` and `Error("indices out of bounds\n")`). With the atlas's seed points: the
   cerebellum's mean and standard deviation (in `float`) over the voxels whose cerebellar prior is
   above 0; `\n      Looking for seedpoints `; two seeds in the cerebellum (value within half a
   deviation of the mean, cerebellar prior above 0.9, more than 10 voxels from the others), then
   seeds in the white matter (value within its bounds, brain prior above 0.995, more than 40
   voxels from every seed) up to 20 in all; `\n        <n> found in the cerebellum ` and
   `\n        <n> found in the rest of the brain `. Each seed's value becomes `Imax` and the seed
   joins the global minimum's basin; for a T1 volume, so does each voxel whose 3 x 3 x 3
   neighbourhood lies in the main 110 component. Then `\n      global maximum in x=.., y=..,
   z=.., Imax=..`, `\n      CSF=.., WM_intensity=.., WM_VARIANCE=..`, `\n      WM_MIN=..,
   WM_HALF_MIN=.., WM_HALF_MAX=.., WM_MAX=.. `; a variance above 20: `\n Possible problem with the
   variance too big` (it becomes 15); a minimum at most 2c: `\n Possible problem with WM_MIN too
   small` and new bounds. `\n      preflooding height equal to <h> percent`.
5. **Flooding.** The inner voxels above 0 by value, from `Imax - 1` down to 1, in scan order
   within a value: each looks at its six face neighbours' basins; with none, it starts a basin of
   its own (depth its value); else it joins the deepest, and the neighbouring basins whose depth
   is within the preflooding height (`100 (depth - value) < h Imax`) merge into it. With the
   watershed analysis on, a voxel whose 3 x 3 x 3 mean and variance (integer) lie in the white
   matter's bounds counts as ambiguous in an auxiliary basin. `\ndone.`, `\nAnalyze...\n`; then
   `\n      main basin size=<n %8ld> voxels, voxel volume =<v %.3f> ` and `\n                     =
   <n v %.0f> mmm3 = <n/1000 v %.3f> cm3` (FS-1656); the global minimum's and the seeds' values
   given back. `\ndone.`
6. **Post-analysis.** `\nPostAnalyze...`. A main basin under a fifth of the estimate:
   `\n      Main basin size probably too small...looking for complement...`, the largest auxiliary
   basin under twice the estimate met in a box above the centre joins the main basins (`OK`,
   `      Corrected main basin size = <n>`) or `Could not find a correcting basin` (FS-1657,
   FS-1658). With a basin prior: `Basin Prior`, each basin's prior (the sum of its voxels' brain
   priors), each auxiliary basin whose mean prior is above the basin prior merged into the main
   one, ` <n> basins merged thanks to atlas `. With the analysis on, the auxiliary basins whose
   voxels look like white matter (9 or more of a voxel's 27 neighbours, main or of the same basin,
   within the white matter's half bounds; 6 or more of its neighbours of the same basin so marked)
   and whose marked count reaches `t size^(1/3) / 100` merge, repeatedly until none does:
   `\n      ambiguous basin, merged: at least <a> ambiguous voxels; size: <s> voxels` each;
   `\n      ***** <n> basin(s) merged in <q> iteration(s)\n      ***** <m> voxel(s) added to the main
   basin\n`; the others `      ambiguous basin, non merged: <a> ambiguous voxels; size: <s>
   voxels`. `done.\n`

## 4. The watershed only (`-wat`)

After §3.6, each brain voxel with a face neighbour outside the brain gets the mean (integer) of
itself and its brain face neighbours; those brighter than c grow the brain three steps: each step
adds the voxels around (26 neighbours, byte coordinates) whose value is within 15 % of the border
value. The result is the input with every voxel outside the brain set to 0; then §2.7.

## 5. The template deformation (to come)

recon-all's call (`-T1 -brain_atlas <gca> <lta> T1.mgz brainmask.auto.mgz`) continues with the
template deformation, the atlas validation and the fine segmentation (relays 2 and later).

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

FS-1650 (the white matter cube outside the volume), FS-1652 (a seed beyond the volume), FS-1653
(the white matter fit below the histogram), FS-1654 (an option's values past the arguments),
FS-1655 (a 51st `-mask`), FS-1659 (`-no_ta`, `-no_seedpt`, `-no_wta` without effect), FS-1656 (the main basin size's heap addresses: printed numbers that
change from run to run), FS-1657 (the complement search's reading and crash), FS-1658 (searches
outside the volume). Each with its `reproduce` switch as `defects.rs` says.

## 9. Validation plan (for the clean room)

The open probe (to come with the program's completion) runs the official program and the clean
room on recon-all's call on the six recorded heads and on the option cases of §1 and §4 (T1, nu,
orig and a dimmed volume; `-n`, `-t`, `-h`, `-s`, `-c`, `-r`, `-xthresh`, the atlas with and
without its seeds), comparing standard output (the heap usage numbers and FS-1656's sizes masked)
and the volumes written.
