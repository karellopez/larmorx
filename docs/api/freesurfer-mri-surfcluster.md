<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surfcluster.toml: edit that. -->
# mri_surfcluster (the clusters of a map on a surface)

`lx.freesurfer.mri_surfcluster` (command line `larmorx freesurfer mri_surfcluster`) is FreeSurfer 8.2.0's `mri_surfcluster`. Finds the clusters of a map on a surface, connected vertices whose value passes a threshold, and lists them with their size, their place and their probability.

A map of a group analysis (mostly -log10 of a probability at each vertex) is cut at a threshold (`thmin`, or a false discovery rate, `fdr`); vertices above it
that are neighbours make a cluster. The table lists each cluster's largest value and its vertex, its area in mm², where the largest value is in Talairach space,
the count of its vertices and, with an annotation, the region the largest value is in.

A cluster's probability is counted in simulations of noise that `mri_glmfit --sim` made (`csd`: the share of them whose largest cluster was at least as large), or
comes from the theory of Gaussian random fields for a map of a known smoothness (`fwhm`). The clusters can be written as maps, as labels and as an annotation.
`mri_glmfit-sim` runs it for every contrast of a group analysis.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_surfcluster.md`](../../specs/mri_surfcluster.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-surfcluster.md)).
A replica, FreeSurfer's program translated to Rust, is to be written for the package `larmorx-freesurfer`.

Its table, maps, labels and lines are FreeSurfer's: on three real heads and `fsaverage` the clusters of the thickness and of the depth of the folds, counted in simulations and
judged by random fields, one of them a whole hemisphere: every file is the same, to the last bit. By default it differs only where a defect below is corrected. The most visible
one: with `fwhm` FreeSurfer sorts its table by the probabilities, but the numbers of the maps, the labels and the annotation keep the order of the areas (FS-2377); here cluster 5 of the
table is cluster 5 of the map.

**Speed.** First estimates on a busy machine, both programs on one thread, on four and on eight: the clusters of a map on `fsaverage` with simulations and every output 2.2, 1.6 and 1.4 s for
FreeSurfer's program, 0.10 s here for any number of threads; on a head's surface 0.6 to 3.8 s against 0.03 to 0.2. It holds 20 to 36 MiB, FreeSurfer's 110 to 220. FreeSurfer measures all there is
of a surface and grows each cluster vertex by vertex; here the triangles are gone through once.

A map whose cluster is so large that FreeSurfer's program crashes (FS-901: above some 100,000 vertices in one line of growth) is done as any other.

## Python

`lx.freesurfer.mri_surfcluster(values, output=None, *, subject=None, hemisphere=None, surf=None, surfpath=None, frame=None, thmin=None, thmax=None, sign=None, no_adjust=False, fdr=None, fdr_log10=None, minarea=None, nclusters_max=None, clabel=None, cortex=False, mask=None, mask_thresh=None, mask_sign=None, mask_inv=False, csd=(), csd_out=False, csdpdf=False, fwhm=None, fwhmdat=None, fwhm_map=None, bonferroni=None, cwpvalthresh=None, annot=None, centroid=False, sig2p_max=False, bonferroni_max=None, thresholded=False, ocn=False, cwsig=False, vwsig=False, vwsigmax=False, labels=None, oannot=False, pointset=False, maxareafile=False, maxcwpval=False, xfm=None, fixmni=None, use_avg_vertex_area=None, no_fix_vertex_area=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_surfcluster("glm/age/sig.mgh", subject="fsaverage", hemisphere="lh", csd=["glm/csd/mc-z.abs.th13-age.csd"],
                                  annot="aparc", cwsig="age.cluster.mgh", subjects_dir="derivatives/freesurfer")
print(r.output)                                                        # the clusters, the most certain first
lx.freesurfer.mri_surfcluster("sig.mgh", subject="fsaverage", hemisphere="rh", fdr=0.05, sign="pos", ocn="clusters.mgh",
                              output="clusters.txt", subjects_dir="derivatives/freesurfer")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSurfclusterResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `str` or `Path` | The table of the clusters. |
| `csd_out` | `str` or `Path` or `None` | Those files put together as one. |
| `csdpdf` | `str` or `Path` or `None` | How the largest clusters and values of the simulations are spread, as a table. |
| `thresholded` | `np.ndarray` or `Path` or `None` | The map with 0 outside the clusters. |
| `ocn` | `np.ndarray` or `Path` or `None` | The number of each vertex' cluster. |
| `cwsig` | `np.ndarray` or `Path` or `None` | Four frames: -log10 of the cluster's probability with the sign of its largest value, the map, the map inside the clusters, the clusters' numbers. It needs `csd` or `fwhm`. |
| `vwsig` | `np.ndarray` or `Path` or `None` | Each vertex' own significance, corrected by the simulations' largest values; it needs `csd`. |
| `vwsigmax` | `str` or `Path` or `None` | The largest of those. |
| `oannot` | `Annotation` or `Path` or `None` | The clusters as an annotation of random colours. |
| `pointset` | `str` or `Path` or `None` | Where the largest values are, for freeview. |
| `maxareafile` | `str` or `Path` or `None` | The first cluster's area. |
| `maxcwpval` | `str` or `Path` or `None` | The first cluster's probability; 1.0 without a cluster. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_surfcluster [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_surfcluster` | Python | Meaning |
|---|---|---|
| `--in`, `--src` | `values` | The map: a value a vertex, in a volume or as an array. |
| `--subject`, `--srcsubj` | `subject` | The subject whose surface the map is on (`fsaverage`). |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--sum` | `output` | The table of the clusters. Without a name it comes back in memory. |
| `--surf`, `--srcsurf` | `surf` | The surface (`white`). |
| `--surfpath` | `surfpath` | A surface of its own instead of a subject's; the places in the table are then the surface's own. |
| `--frame`, `--srcframe` | `frame` | The map's frame (0). |
| `--thmin` | `thmin` | The threshold: values of at least this size. |
| `--thmax` | `thmax` | And of at most this size. |
| `--sign`, `--thsign` | `sign` | Which values count: by their size (`abs`), the positive or the negative ones. |
| `--no-adjust` | `no_adjust=True` | Takes the threshold as it is for one sign too. Without it log10(2) is taken off: the map is read as -log10 of a two-sided test's probability. |
| `--fdr` | `fdr` | The threshold by this false discovery rate instead of `thmin`; the map holds -log10 of probabilities. |
| `--fdr-log10` | `fdr_log10` | The same, the rate given as its -log10. |
| `--minarea` | `minarea` | Leaves out clusters smaller than this, in mm²; not with `csd`. |
| `--nclusters-max` | `nclusters_max` | Only the largest clusters, at most so many. |
| `--clabel` | `clabel` | Looks only at the vertices of this label. |
| `--cortex` | `cortex=True` | Looks only at the subject's cortex. |
| `--mask` | `mask` | Looks only where this map's values are above `mask_thresh`. |
| `--mask-thresh` | `mask_thresh` | The mask's threshold (0.5). |
| `--mask-sign` | `mask_sign` | Whether the mask's values count by their size or by their sign. |
| `--mask-inv` | `mask_inv=True` | Looks outside the label or the mask instead. |
| `--csd` | `csd` | Files of simulations of `mri_glmfit --sim`: each cluster gets its probability with its 90 % limits. As many as wanted. |
| `--csd-out` | `csd_out` | Those files put together as one. `True`: in memory. |
| `--csdpdf` | `csdpdf` | How the largest clusters and values of the simulations are spread, as a table. `True`: in memory. |
| `--fwhm` | `fwhm` | The map's smoothness in mm: each cluster gets its probability by the theory of random fields. |
| `--fwhmdat` | `fwhmdat` | The same, the first number of a file. |
| `--fwhm-map` | `fwhm_map` | A map of the smoothness: areas count less where it is smoother than its mean. |
| `--bonferroni` | `bonferroni` | Corrects the probabilities for so many maps (2 for two hemispheres). |
| `--cwpvalthresh` | `cwpvalthresh` | Leaves out clusters with a larger probability. |
| `--annot` | `annot` | Names the region of each cluster's largest value by this annotation (`aparc`). |
| `--centroid` | `centroid=True` | The table has the mean place of each cluster's vertices, not that of its largest value. |
| `--sig2p-max` | `sig2p_max=True` | The table has each largest value as a probability. |
| `--bonferroni-max` | `bonferroni_max` | Those probabilities times this number. |
| `--o` | `thresholded` | The map with 0 outside the clusters. `True`: in memory. |
| `--ocn` | `ocn` | The number of each vertex' cluster. `True`: in memory. |
| `--cwsig`, `--ocp` | `cwsig` | Four frames: -log10 of the cluster's probability with the sign of its largest value, the map, the map inside the clusters, the clusters' numbers. It needs `csd` or `fwhm`. `True`: in memory. |
| `--vwsig` | `vwsig` | Each vertex' own significance, corrected by the simulations' largest values; it needs `csd`. `True`: in memory. |
| `--vwsigmax` | `vwsigmax` | The largest of those. `True`: in memory. |
| `--olab` | `labels` | Writes a label for each cluster: `<this>-0001.label` and on; without a folder into the subject's. |
| `--oannot` | `oannot` | The clusters as an annotation of random colours. `True`: in memory. |
| `--pointset` | `pointset` | Where the largest values are, for freeview. `True`: in memory. |
| `--maxareafile` | `maxareafile` | The first cluster's area. `True`: in memory. |
| `--maxcwpval` | `maxcwpval` | The first cluster's probability; 1.0 without a cluster. `True`: in memory. |
| `--xfm` | `xfm` | The transform to Talairach space in the subject's `mri/transforms` (`talairach.xfm`). |
| `--fixmni`; `--nofixmni` | `fixmni=True`; `False` | Turns the MNI305 places into Talairach's (it does). |
| `--use-avg-vertex-area`; `--no-use-avg-vertex-area` | `use_avg_vertex_area=True`; `False` | Every vertex counts the surface's mean area. |
| `--no-fix-vertex-area` | `no_fix_vertex_area=True` | A vertex' area is half its triangles', not a third, as in older versions. |
| `--sd`, `--subjectsdir` | `subjects_dir` | |
| `--clabelinv` | `mask_inv` | |
| `--no-fixmni` | `fixmni=False` | |
| `--csdpdf-only` | | Ends after `csdpdf`: use the command line. |
| `--really-use-average7` | | For a subject of older versions. |
| `--nth`, `--synth` | | Read, and without an effect. |
| `--debug`, `--diag` | | Text for the program's authors. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_surfcluster`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-901**: growing a cluster on a surface (sclustMapSurfClusters, sclustGrowSurfCluster, sclustGrowByDist; mri_surfcluster, mri_glmfit's simulations, label hole and island removal, mris_remove_intersection's hole filling, mri_fieldsign) crashes the program (a stack overflow, signal 11) when the cluster is large enough: its growth's path through the vertices passes what the program's 8 MiB stack holds (about 104,000 vertices; a whole hemisphere's cluster on a surface of 120,000 to 150,000 vertices goes 71,000 to 87,000 deep, so high-resolution surfaces of more than about 175,000 vertices crash).
- **FS-904**: pruning surface clusters by their clusterwise p-value (sclustPruneByCWPval; mri_surfcluster --cwpvalthresh) writes past its renumbering table for more than 10,000 clusters: memory corrupted.
- **FS-906**: saving surface clusters as a point set (sclustSaveAsPointSet; mri_surfcluster --pointset) crashes the program when the file cannot be created.
- **FS-2376**: mri_surfcluster --csd with a file that holds no simulation (or its header alone): the probabilities are divided by 0 (inf, nan in the table) under messages of a mathematical library; larmorx ends with an error by default (rule B), noted; reproduce: the same numbers.
- **FS-2377**: mri_surfcluster --fwhm (random fields): when the probabilities put the clusters in another order than their areas did, only the table is sorted again: the numbers of --ocn, the annotation and the labels are those of the first order, --cwsig gives a cluster another's significance, a label has another's vertices; corrected: one numbering, the table's, noted; reproduce: the two orders.
- **FS-2378**: mri_surfcluster --olab after FS-2377's two orders: a label of more vertices than the table's cluster of that number has is written past its memory: mostly a crash (status 134), by the C library's own messages, now and then a label cut short; larmorx's labels are whole by default (one order); reproduce: status 134 at such a label.
- **FS-2381**: mri_surfcluster --csd: the lower limit of the probability of a cluster that every simulation passes (a probability of 1) is -1 over the number of simulations, a number below 0; corrected: 1, noted; reproduce: the number below 0.
- **FS-2382**: mri_surfcluster --maxcwpval writes 1.0 when exactly one cluster is found, however certain that cluster is; corrected: its own probability, noted; reproduce: 1.0.
- **FS-2383**: mri_surfcluster --maxareafile without any cluster writes an area read from memory that is not the program's (mostly 0); larmorx writes 0 in both modes, noted.
- **FS-2384**: mri_surfcluster --cwsig without simulations (--csd) or a smoothness (--fwhm): every cluster gets the significance 50 (or -50), as if it were certain; larmorx ends with an error by default (rule B), noted; reproduce: the map of 50.
- **FS-2385**: mri_surfcluster --mask-sign pos or neg has no effect: the mask's values are always taken by their size; corrected: by their sign, noted; reproduce: by their size.
- **FS-2386**: mri_surfcluster --surfpath with a file that cannot be read: the message names memory never written instead of the file; larmorx names the file in both modes, noted.
- **FS-2387**: mri_surfcluster --clabel or --mask with a vertex that the surface does not have (a label of another subject, a label's points without vertices): the program writes outside the surface; larmorx ends with an error that names the vertex in both modes, noted.
- **FS-2388**: mri_surfcluster --olab after --ocn or --cwsig: the labels' statistic is not the map's value but the cluster's number or its significance, by which other output was asked for; corrected: always the value, noted; reproduce: the other output's.
- **FS-2389**: mri_surfcluster --csd with a file whose simulations come before their count (nrepetitions) or outnumber it: the program writes where it owns no memory (a crash, or numbers from elsewhere); larmorx ends with an error by default, noted; reproduce: status 139 without a count, the simulations beyond the count left out.
- **FS-2390**: mri_surfcluster ends with status 0 although an output could not be written (--csdpdf, --o, --ocn, --cwsig, --vwsig, --olab, --oannot), or crashes (--maxcwpval, --maxareafile, --vwsigmax in a folder that is not there); corrected: the message and status 1, noted; reproduce: FreeSurfer's end.
- **FS-2391**: mri_surfcluster --vwsig: a vertex whose value is beyond every simulation gets an infinite significance (a probability of 0), while a cluster's probability is at least that of one simulation; kept in both modes (rule C), noted.
- **FS-2392**: mri_surfcluster with --surfpath alone (no subject, so no transform): every place in the table is 0.0 0.0 0.0; corrected: the places on the surface itself, noted; reproduce: zeros.
- **FS-2393**: mri_surfcluster --fwhm: with a threshold below 0.30103 (a probability above a half) the formula gives numbers without a meaning (far below 0), and the doubling for a two-sided test can pass 1; corrected: an error for such a threshold, at most 1 after the doubling, noted; reproduce: FreeSurfer's numbers.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
