# `mris_ca_label` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-17; track G relay 3, 2026-12-22). Written by the replica's author
as the spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which
works from this file, the library modules' specs (`specs/freesurfer-surfio.md` for surfaces, curvature
files, annotations and icosahedra, `freesurfer-io.md` for volumes, labels and colour tables,
`freesurfer-core.md` for the version options, error messages, the random numbers and `errno`,
`freesurfer-mri.md` for voxels and geometry) and black-box runs of the official program only.

The program gives every vertex of a cortical surface a label (an annotation) from an atlas: a prior
for each label at each place of the sphere, a Gaussian of the surface's inputs (its mean curvature,
and for some atlases its sulcal depth and thickness) for each label, and, for each label, how often each
other label lies beside it. The most likely label of each vertex is first taken alone, then
relabelled with its neighbours until nothing changes; small islands are given to their neighbours.

Conventions: `%d`, `%f` are C's formats; "standard output" unless said otherwise; it is a pipe's or a
file's buffer of 4,096 bytes, flushed after the version lines, at each vertex classified (§4) and by
each error message (a crash loses what came after the last flush). **ErrorExit(code, text)** prints
`errno`'s text when it is not 0 and then the text, and ends with the code's low byte
(`freesurfer-core.md`). `float` sums and products are rounded at each step; "log", "exp" and "sqrt" are
the `double` functions. An annotation is red + 256 green + 65536 blue.

## 1. The command line

`mris_ca_label [options] <subject> <hemi> <canonical surface> <classifier> <output file>`.

1. The version options (`freesurfer-core.md` §13); only those: status 0.
2. The options while the next argument starts with `-`, compared without case:

| option | effect | message |
|---|---|---|
| `--help`, `--usage`, `-h...`, `-u...` | the help, status **1** | the help text |
| `--version` | status 1 | the version on standard error |
| `-ml-annot <gcs> <order> <annot>` | §8, ends the program | |
| `-sdir <dir>` | the subjects' folder | `using <dir> as subjects directory` |
| `-aseg <volume>` | the segmentation of §5 | `using <volume> aseg volume to correct midline`; not read: ErrorExit(-5, `mris_ca_label: could not open <volume>`) |
| `-surf_dir <name>` | the folder of the surface (`surf`) | `using <name> instead of surf for subdirectory search` |
| `-minarea <x>` | the islands' share (0.1), 0 to 1 | `setting minimum area threshold for connectivity to <%2.2f>`; outside, after that line: ErrorExit(-4, `mris_ca_label: MIN_AREA_PCT must be in [0,1]\n`) |
| `-orig <name>` | the surface read (`smoothwm`) | `using <name> as original surface` |
| `-long` | relabel what `-r` read | `will refine the initial labeling read-in from -R ` |
| `-novar` | every covariance the identity | `setting all covariance matrices to the identity...` |
| `-nbrs <n>` | the neighbourhood of the curvature (2) | `using neighborhood size=<n>` on standard error |
| `-seed <n>` | the random numbers' seed | `setting seed for random number generator to <n>` on standard error |
| `-f... <n>` | the mode filter's passes (10) | `applying mode filter <n> times before writing...` |
| `-l... <label>` | the cortex label of §7 | not read: ErrorExit(-1, empty text) after the reader's messages |
| `-t... <file>` | the program's annotation table | not read: ErrorExit(-5, `mris_ca_label: could not read annotation file <file>...\n`) |
| `-v... <n>` | vertex `n` told step by step | `printing diagnostic information about vertex <n>` |
| `-w... <n> <prefix>` | snapshots of §5 every `n` passes | `writing out snapshots of gibbs process every <n> iterations to <prefix>` |
| `-r... <annot>` | an annotation read instead of §4 to §6 | `reading precomputed parcellation from <annot>...` |
| `-p... <volume>` | the probabilities of §4 written | `saving vertex label probability to <volume>...` |

   (`-f...`: any option whose first letter is that one and that no name above matches.) Anything else:
   `unknown option <argument>` on standard error, status 1. Without a seed the random numbers come from
   the clock (FS-04: by default from a fixed seed). An option without its value, as the last word (FS-1689): `-surf_dir`, `-orig`, `-r` and `-p` say `(null)` in their message,
   and the help follows, status 1; `-sdir`, `-aseg`, `-minarea`, `-nbrs`, `-seed`, `-f`, `-l`, `-t` crash (status 139). `-nbrs 0`: a failed assertion of the
   neighbourhood's own setting (FS-1689's kind). `-l` with a label that does not read: `error: Invalid argument` twice when nothing went to standard error before (`specs/freesurfer-io.md`'s `errno`).
3. Without `-sdir`, `SUBJECTS_DIR` must be set: ErrorExit(-4, `mris_ca_label: SUBJECTS_DIR not defined in
   environment`). Then fewer than five arguments: the help, status 1.
4. The run, in this order: two version lines (`<version>`, then the same after two blanks; flushed); the atlas
   and its repair (§2); the surface, its table and its directions (§3.1, §3.2), the inputs (§3.3); `-novar`'s identity
   (each class's covariance, repaired or not; its determinant is 1 then); the sphere (§3.4); §4 to §6, or §7.1 with `-r`;
   the mode filter (§7.2, with `-r` too), the cortex label (§7.3), the file (§7.4).

**The official program is never run with `-v`** (it can print the licence file): what this text says of it is from the
source and is compared with nothing.

## 2. The atlas file (`.gcs`)

Big-endian 4-byte integers and `float`s, but the matrices, which are text (`1 <rows> <cols>` and a line
per row; `freesurfer-core.md`):

1. the magic number `0xababcdcd`; the inputs' count N (1 to 10; FS-1683); the order C of the icosahedron
   that carries the likelihoods; the order P of the one that carries the priors;
2. per input: its type, its name's length and name, the averages of its curvature, its flags (1:
   normalized);
3. per vertex of the order C sphere: the count of its labels, a training count, and per label: the
   annotation, its training count, the means (N x 1), the covariance (N x N);
4. per vertex of the order P sphere: the count of its labels, a training count, and per label: the
   annotation, the prior, and for each of four directions: a count, the count of neighbour labels
   (kept as a 16-bit number), each label with its prior;
5. tags until the end: 1, a colour table (`reading color table from GCSA file....`), kept when it has
   entries and a name.

`reading atlas from <file>...` first. Not opened: `GCSAread(<file>): could not open file`; another magic
number: `GCSAread(<file>): file magic #<x> != GCSA_MAGIC (ababcdcd)`; both then ErrorExit(-1,
`mris_ca_label: could not read classifier from <file>`). The spheres are
`$FREESURFER_HOME/lib/bem/ic<order>.tri`, each vertex moved to radius 100 (`freesurfer-surfio.md` §152.2, its centring included). A file that ends early: FS-1682.

**Covariances made usable.** With K = N (N + 1) / 2 + N, a class is "well trained" when its training count
times N exceeds 2.5 K, or when the count is 0 and its determinant above 1. With at least one: the
mean variance s_i of each input over those classes (`average std = `, each root as `%2.1f `, `  using min
determinant for regularization = <%2.3f>`); the bound B is the product of the s_i over 100^N; without
one B is 1e-7 and FreeSurfer ends in an error (FS-1684). Then, node by node and class by class, each class whose determinant is not above 0 or
that has no inverse has s_i added to its i-th variance ("singular"), or, when it is ill-conditioned (count
times N below 2 K and determinant below 0.1; or determinant below B and count below 4 K),
likewise ("ill-conditioned"). One still at 1e-7 or below, or without an inverse: `warning:
regularization of node (<node>) label <name> failed`, the name from the program's annotation table (which
loads the default table: FS-978's setting). At the end `<a> singular and <b> ill-conditioned covariance
matrices regularized`. `-novar`'s identity comes after all this, so these lines are the file's own. Without a well-trained class the program ends at a matrix
without an inverse (`error: MatrixInverse: NULL input matrix!` and an empty line, status 252: FS-1684). **Whose inverse (FS-1684)**: larmorx asks by default whether the class itself has one;
FreeSurfer (`reproduce`) asks it for every class of **the last well trained class of the file**, as that class stands at the moment: once the walk has come to it and made it usable, its new covariance is asked for the classes after it (so a file whose last well trained class has no inverse counts every class up to and including it as
singular, those after it by their own determinants: "590 singular and 1 ill-conditioned" for 591 and 0 **(observed)**). By default an atlas without a well trained class goes on: B is 1e-7, every s_i is 0, so nothing is added; the notice tells it. A file cut before a matrix's size: `error: MatrixAsciiReadFrom: could not scanf parms`,
then a crash (FS-1682).

## 3. The surface and its inputs

1. `reading surface from <subjects>/<subject>/<surf_dir>/<hemi>.<orig>...`; not read: ErrorExit(-1,
   `mris_ca_label: could not read surface file <file> for <subject>`). Its neighbourhood set to
   `-nbrs` hops; the atlas's colour table becomes the surface's and, unless `-t` gave one, the program's
   annotation table (`set_atable_from_ctable(): <n> entries`).
2. The second fundamental form (principal directions and curvatures) at its positions, which are kept as
   the original ones. The canonical surface's positions read (a name without a folder is taken in
   the surface's folder); not read: ErrorExit(-1, `mris_ca_label: could not read spherical coordinate
   system from <name> for <subject>`), or a crash when the file is not there (FS-1696).
3. `GCSA::load_default_data(): ninputs=<N>  sulc_only=0 which_norm=0`; N above 3: `GCSA::load_default_data():
   ninputs=<N>  must be 1,2,3`, status 1. Input 1: the mean curvature, averaged over the neighbours as
   many times as the atlas says, normalized with its flag (`GCSA::load_default_data(): normalizing #1,
   which_norm=0`, then the normalization's own line). Input 2 (and 3): the curvature file the atlas names,
   normalized with its flag (`#2`, `#3`); averages asked for them: FS-1687. A file that cannot be read ends
   the program with the reader's code. All inputs are `float`.
4. The vertices are put at their canonical positions, moved to radius 100 by `freesurfer-surfio.md` §152.2: the surface does
   not count as a sphere here, so **the middle of its box is moved to 0 first** (a shift of a few thousandths of a
   millimetre, which changes the node of one vertex in a thousand: observed). Each vertex's **prior node** is
   the vertex of the order P sphere nearest to it, and its **class node** the vertex of the order C sphere
   nearest to that prior node (the surface hash's search, `freesurfer-surfio.md` §148.1 with one shell, in a table whose
   voxel is twice that sphere's longest edge; FS-1688). **Of equally near ones the first found counts**, and there are many: with
   P 7 and C 4 many a prior node lies in the middle between two class nodes. Neither changes again.

## 4. Each vertex alone

`labeling surface...`. For each vertex, over its prior node's labels in their order, with the class of that
label at its class node: d = (m - x) . (S^-1 (m - x)), each sum from 0 in `float` (x the inputs, m and S the class's), L =
exp(-0.5 d) / sqrt(det S), and p = prior times L. The label is the one of the largest p (the first of equals).
A label without a class there is passed over after `GCSANclassify: could not find GCS for node <k>!` on standard
error (k its place; an error of FreeSurfer's C-style form: `error: <errno's text>`, then `error: <the text>`: the first one shows what the surface's reading left, `No such file or directory`,
a later one `Numerical result out of range` once a density has underflowed to 0). The label is -1 when none is left. The three probabilities `-p` writes (a `float` volume of
one voxel per vertex, 3 frames; the sums over the labels that have a class): p over the sum of p, L over the sum of L, and the prior, of the label taken
(a sum of 0 taken as 10e10).

`-v`: per label `#@# vno=<v> n=<k> annot=<label> in=<x1> mu=<m1>; cvar=<S11>;  d=<m1 - x1>; det=<det>; proj=<d>;
pl=<L>; ppost=<p>; prior=<prior>` (each `%8.4f`); with two inputs `v <v>: inputs (<%2.2f>, <%2.2f>), label=<name>
(<index>, <label>)`; then per label `label <name> (<k>) [<label>], p=<%2.4f>, means:` and the means (FS-1697); then,
after this and each later step, `vertex <v>: label <name>`.

## 5. With the neighbours

1. With `-aseg`: §5.3. `relabeling using gibbs priors...`.
2. Passes until one changes nothing. In each, the vertices in a random order (each place in turn exchanged
   with place floor(r), r a random number from 0 to n - 0.0001); every vertex the first time, later
   those that changed in the last pass and their neighbours; a vertex whose prior node has one label or none
   is only counted. A vertex takes the label with the largest likelihood among its present one first, then its
   prior node's in their order (a later one only when larger). The likelihood of a label is the sum, over the
   vertex and then each of its neighbours (here and in §6 the first ring, whatever `-nbrs` says; the mode filter of §7.2 takes `-nbrs` rings), of

   -0.5 d - 0.5 log(det S) + sum over that vertex's neighbours of log q + log(prior),

   with the label's class and prior at that vertex (-10,000,000 in all when the label has no prior or no class
   there), d with **the centre vertex's inputs** (for the neighbours too: the same number for every label
   tried), each vertex's term computed as (-0.5 d - 0.5 log(det S)) + (the sum over its neighbours, then log(prior)) in `double`, and q the prior of the neighbour's label in the edge's direction: list 0 when the edge, between the
   original positions, runs more along the vertex's first principal direction than along the second (by
   the absolute values of the two projections), else list 2; -10,000,000 for a q not in the list or below
   1.2e-7. After each pass `<%03d>: <%6d> changed, <n> examined...`.
   Snapshots (`-w n prefix`, n not 0): `<prefix>000.annot` before the first pass, `<prefix><%03d>.annot` after
   each pass whose number n divides, `<prefix>_post.annot` after §6, each with `writing snapshot to <name>...`.
3. **The aseg** (before and after step 2): each vertex's original position in the aseg, the nearest voxel.
   In the corpus callosum (251 to 255) the vertex gets the colour table's `corpuscallosum`, or `Medial_wall`
   when there is none; in a lateral ventricle (4, 5, 43, 44), the thalamus (10, 49) or a caudate (11, 50)
   `Medial_wall`, or `unknown`; elsewhere a vertex labelled `corpuscallosum` gets §4's label without that one.
   `<n> labels changed using aseg`. Without a colour table: FS-1686. **A vertex outside the volume** (`-orig` with another surface, a volume of another size): FreeSurfer reads
   memory there, two runs of one call give other counts (33 and 45, **observed**: FS-340); larmorx takes it as in no structure, in both modes, noted.

## 6. The small islands

Up to six times, while a vertex changes: the connected pieces of one annotation (vertices with annotation 0
left out, and only those: the vertices without a label, annotation -1, are a region like any other, make pieces, and may be what a small island's vertex takes), each from the first vertex not yet in one, in vertex order. The pieces are taken **annotation by annotation**, in the
order of each annotation's first piece, a piece counted under the annotation **its first vertex has at that moment** (an earlier
piece's change may have given it another). Of one annotation's pieces those whose area
(the sum in `double` of their vertices' areas **on the surface of §3.1 as it was read**, not on the sphere) is below `-minarea` (as a `float`) times that of the
largest: each vertex of the piece, in the piece's order (breadth first), takes, among its neighbours' annotations other
than the piece's, the one of the largest likelihood of §5.2 (the first of equals); again until a pass over the piece
changes nothing. A vertex changes once in a round, whatever pieces it is in. FS-1685: FreeSurfer cuts those likelihoods to whole numbers.
`<%03d>: <pieces> total segments, <small> labels (<n> vertices) changed`.

## 7. The end

1. With `-r`, §4 to §6 are left out: the annotation is read (a name without a folder in the subject's
   `label` folder; FS-1692), and with `-long` relabelled by the passes of §5.2 and by §6 (no line `relabeling using gibbs priors...`, nothing of §5.3).
   A colour table in the annotation's file replaces the atlas's from there on: it names the three regions of §7.3 and is written with the output, but the mode filter still
   counts by the program's own annotation table, the atlas's (FS-978: annotations it does not hold count for nothing, and most become 0).
2. The mode filter, `-f` passes: every vertex takes the annotation most frequent among its neighbours within
   the neighbourhood (`-nbrs` hops) and itself, its own at a tie, then the lower index; an annotation the table
   does not hold counts for nothing (0 when nothing counts); the table's first entry (index 0: `unknown` in recon-all's atlases) is never
   taken from the neighbours, only kept. The passes end after one that changes nothing. `<k> filter iterations complete (<n> requested,
   <c> changed)`: `k` the passes before that one (or all), `c` the vertices the last pass changed.
3. With `-l`: `rationalizing unknown annotations with cortex label`; for `Medial_wall`, `unknown` and
   `corpuscallosum`, each when the colour table has it, `relabeling <name> label...`. A vertex outside the
   label gets annotation 0. One inside with an annotation of 0 or below, or one of those three, gets §4's
   label without the three; those for which none is left take, in passes over the vertices, the annotation
   of their first neighbour that has a settled one. `<n> vertices marked for relabeling...`, `<n> labels changed in
   reclassification.`
4. `writing output to <file>...`; the format by the name (an annotation file, GIFTI, MGH); a name without a
   folder goes into the subject's `label` folder with the hemisphere's prefix. Not written: ErrorExit(-1,
   `mris_ca_label: could not write annot file <file> for <subject>`). With `-p`, `Writing probs to <file>`
   (FS-1693, FS-1694). `classification took <m> minutes and <s> seconds.`, status 0.

## 8. `-ml-annot <gcs> <order> <annot>`

Fewer than three values: `ERROR: -ml-annot requires 3 args: gcs icoorder outannot`, status 1. `ML Label: <gcs> <order>
<annot>`; the icosahedron of that order at radius 100 (`   Reading icosahedron <file>`, three blanks before it; without its file: `ICOreadOverAlloc(<file>): could not open file` as an error, `ERROR: ReadIcoByOrder: failed reading icosahedron file` on standard error, status 1); `Reading gcsa from $FREESURFER_HOME/average/<gcs>` and the atlas's own lines of §2; `Building most
likely labels`: each vertex the label of the largest prior at its prior node (the first of equals);
`Filtering labels`: two passes of §7.2; the annotation written; status 0. FreeSurfer always ends in a failed
assertion at the third step (FS-1681).

## 9. Known defects of the original

FS-1681 (`-ml-annot`), FS-1682 to FS-1684, FS-1686, FS-1687 (the atlas file), FS-1685 (the islands' whole numbers),
FS-1688, FS-1696 (the sphere), FS-1689 to FS-1695 (the command line and the files), FS-1697 (`-v`), and the
library's FS-978 and FS-979 (the mode filter's table), FS-04 (no seed), FS-340 (a vertex outside the aseg). Each with its `reproduce` switch as
`crates/larmorx-core/src/defects.rs` says.

## 10. Validation plan (for the clean room)

- `validation/investigations/freesurfer-mris-ca-label-probe/compare.py` (open; its README): the official program
  against a candidate, every option, message and failure, small atlases drawn at random.
- recon-all's recorded steps: `mris_ca_label -l ../label/lh.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234
  <subject> lh ../surf/lh.sphere.reg <atlas> ../label/lh.aparc.annot`, three atlases, both hemispheres, on the six
  reference heads and both streams (`larmorx_validation freesurfer-replay`): 72 steps. The random order decides
  a few labels: with the same random numbers the annotation is the same.
- The spread to judge a different design by: the official program with other seeds (`-seed`) labels 0.4 to 0.9 %
  of the vertices differently for `aparc` and `aparc.DKTatlas`, 1.6 to 2.4 % for `aparc.a2009s` (six heads, three
  seeds, observed).
- Where the time goes in FreeSurfer: every likelihood searches the two spheres and inverts a covariance again; none
  of it changes during the run (§3.4). The passes of §5.2 depend on their order, the rest does not.
