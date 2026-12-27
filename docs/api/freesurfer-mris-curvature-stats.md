<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_curvature_stats.toml: edit that. -->
# mris_curvature_stats (how much a surface bends as a whole)

`lx.freesurfer.mris_curvature_stats` (command line `larmorx freesurfer mris_curvature_stats`) is FreeSurfer 8.2.0's `mris_curvature_stats`. Measures how a whole surface bends: the mean, the extremes and the integrals of curvature files and of the surface's own curvatures.

The surface's own curvatures are those of the polyhedron it is, or of a curved sheet fitted around each vertex: the Gaussian and the mean curvature, the two principal ones and what is made of them
(sharpness, curvedness, bending energy, folding and shape index). recon-all runs it once a hemisphere (`?h.curv.stats`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-curvature-stats.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_curvature_stats.md`](../../specs/mris_curvature_stats.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-curvature-stats.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its tables and curvatures are FreeSurfer's: those of recon-all's calls on the recorded heads, and of every option; by default they differ only where a defect below is corrected, and in the
last bits of the curvatures (their angles correctly rounded; `upstream_defects="reproduce"`: FreeSurfer's).

## Python

`lx.freesurfer.mris_curvature_stats(subject, hemisphere, table=None, *, surface=None, own=False, discrete=None, signed_principals=False, shape_index=False, label=None, extremes=False, averages=None, scale=None, low=None, high=None, normalize=False, zero_vertex=None, post_scale=None, below=None, from_size=None, gaussian_below=None, gaussian_from=None, filter_label=None, regional_percentages=False, over_area=False, times_area=False, over_area_share=False, times_area_share=False, write_curvatures=False, bins=None, bins_in_shares=None, bin_size=None, bins_from=None, bins_to=None, max_ulps=None, curvatures=(), subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_curvature_stats("sub-01", "lh", curvatures=["curv", "sulc"], own=True, extremes=True)
print(r.table)                                                                   # recon-all's lh.curv.stats
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisCurvatureStatsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `table` | `str` or `Path` | The table: added to the end of a file that is there; the curvatures' files are written too (`write_curvatures`). |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_curvature_stats [options] <subject> <hemisphere> <curvatures>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_curvature_stats` | Python | Meaning |
|---|---|---|
| `-o` | `table` | The table: added to the end of a file that is there; the curvatures' files are written too (`write_curvatures`). Without a name it comes back in memory. |
| `-F` | `surface` | The surface, by its name in the subject's folder (`smoothwm`). |
| `-G` | `own=True` | The surface's own curvatures. |
| `--discrete`; `--continuous` | `discrete=True`; `False` | Those of the polyhedron (they are); else of a curved sheet fitted around each vertex. |
| `--signedPrincipals` | `signed_principals=True` | The first principal curvature is the greater one, not the one of greater size. |
| `--shapeIndex` | `shape_index=True` | The shape index too. |
| `-l` | `label` | Only the vertices of this label. |
| `-m` | `extremes=True` | The smallest and the largest value, and where. |
| `-a` | `averages` | Averages a file's values over neighbours so many times (0). |
| `-c` | `scale` | Multiplies a file's distances from its mean. |
| `-d` | `low` | With `high`: a file's values are stretched to this range. |
| `-e` | `high` | The other end of that range. |
| `-n` | `normalize=True` | A file's values less their mean, over their deviation. |
| `-z` | `zero_vertex` | This vertex counts as 0. |
| `--postScale` | `post_scale` | Multiplies the integrals' means. |
| `--lowPassFilter` | `below` | Only values smaller than this, whatever their sign. |
| `--highPassFilter` | `from_size` | Only values at least as large as this, whatever their sign. |
| `--lowPassFilterGaussian` | `gaussian_below` | Only where the Gaussian curvature is smaller than this. |
| `--highPassFilterGaussian` | `gaussian_from` | Only where the Gaussian curvature is at least as large as this. |
| `--filterLabel` | `filter_label` | The vertices that count, as a label. |
| `--regionalPercentages` | `regional_percentages=True` | Shares of the vertices that count, not of the whole surface. |
| `--vertexAreaNormalize` | `over_area=True` | Values over the vertex's area. |
| `--vertexAreaWeigh` | `times_area=True` | Values times the vertex's area. |
| `--vertexAreaNormalizeFrac` | `over_area_share=True` | Values over the vertex's share of the whole area. |
| `--vertexAreaWeighFrac` | `times_area_share=True` | Values times the vertex's share of the whole area. |
| `--writeCurvatureFiles` | `write_curvatures=True` | The curvatures as files beside the surface (`?h.smoothwm.K.crv` and its kin). |
| `-h` | `bins` | A histogram of so many bins. |
| `-p` | `bins_in_shares` | The same in shares of the vertices. |
| `-b` | `bin_size` | The size of a bin. |
| `-i` | `bins_from` | Where the histogram begins. |
| `-j` | `bins_to` | Where it ends. |
| `-q` | `max_ulps` | A value this many steps of a float beside a bin counts in it (0). |
| `<subject>` | `subject` | The subject's name in the folder of the subjects. |
| `<hemisphere>` | `hemisphere` | The hemisphere. |
| `<curvatures>` | `curvatures` | Curvature files, by their names in the subject's folder (`curv`). As many as wanted. |
| `-s` | | No effect in FreeSurfer either. |
| `-v` | | The version. |
| `-?`, `-u`, `--help` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_curvature_stats`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-119**: column printing of a status text of 16,378 bytes or more (mris_curvature_stats' and mris_calc's messages, which show file and surface names) ends the program with a buffer-overflow abort (signal 6) before anything is printed.
- **FS-375**: the principal curvatures and their functions as a surface's curvature (MRISuseK1Curvature, MRISuseK2Curvature, MRISusePrincipalCurvatureFunction; mris_curvature_stats) give a range that includes the first vertex's previous curvature value, which no vertex has any more (a range wider than the values, or not a number).
- **FS-1623**: mris_curvature_stats with an option missing its value at the end of the arguments reads a NULL argument and crashes (signal 11; -h prints the help instead); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1624**: mris_curvature_stats -b (the size of a histogram's bins) has no effect: the size is always the range over the number of bins; larmorx uses the size given by default, and refuses one that is not above 0 or whose bins pass the range's end, as the help says (reproduce: the range over the number).
- **FS-1625**: mris_curvature_stats' filters (--lowPassFilter and its kin) are not applied to the map at hand, as the help says: with -G alone they test curvatures that are all 0, after curvature files they keep the vertices those files left (each file adding to the last one's), and the Gaussian filters test values not yet computed; the filtered count and area reported also hold the vertices just left out. larmorx filters each map by its own values and by the Gaussian curvature by default (reproduce: FreeSurfer's order and counts).
- **FS-1626**: mris_curvature_stats -z (a vertex's curvatures set to 0) is lost with -G, which computes the Gaussian and mean curvatures after it, and never used without a curvature file; larmorx sets the vertex's curvature, Gaussian and mean curvature to 0 after they are computed too by default (reproduce: only the curvature files').
- **FS-1627**: mris_curvature_stats -z with the number of vertices or a negative number writes outside the surface's memory; larmorx ends with FreeSurfer's message for a vertex out of range and its status 250 by default (reproduce: status 139 for a negative number; nothing set for the number of vertices, noted).
- **FS-1628**: mris_curvature_stats with a label or a filter starts the extremes from the surface's first vertex even when it is left out, and counts the vertices left out in the histograms; larmorx takes only the region's vertices by default (reproduce: FreeSurfer's).
- **FS-1629**: mris_curvature_stats reports the mean and the area-normalized integral over exactly one vertex as 0; larmorx reports them by default (reproduce: 0).
- **FS-1630**: mris_curvature_stats -o with -h or -p does not write a curvature file's histogram: <stem>.<hemi>.<surface>.raw.hist is never created, and the norm.hist and scaled.hist of -n, -c, -d and -e stay empty; larmorx writes it to the file of the last step asked for by default (reproduce: FreeSurfer's).
- **FS-1631**: mris_curvature_stats ends with status 0 when a curvature or label file cannot be written, after the writer's messages; larmorx finishes the report and ends with status 1 by default (reproduce: status 0).
- **FS-1632**: mris_curvature_stats with a surface or label file name of 65,536 bytes or more aborts (a checked buffer), and with more than 1,000 maps writes past an array; larmorx keeps the names whole and needs no such array by default (reproduce: the abort; the maps past 1,000 as the others, noted).
- **FS-1633**: mris_curvature_stats -p with a number of bins below 1 reports a histogram without bins (-h refuses it); larmorx ends with -h's message and status 252 by default (reproduce: no bins).
- **FS-1634**: mris_curvature_stats -h and -p refuse a histogram whose last bin ends a rounding error above the largest value (Invalid <binSize> and <bins> combination, status 250): values above about 1e5, as the folding index of a real surface has, meet it by chance; larmorx checks only a size given by -b, with room for the rounding, by default (reproduce: the refusal).
- **FS-2436**: mris_curvature_stats -G with no vertex to look at (an empty label, filters that leave none) stops with a failed assertion about distances (signal 11); corrected: an error, status 1; reproduce: the assertion.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
