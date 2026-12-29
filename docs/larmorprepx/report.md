# The report of a participant: how it is made (a pilot)

One HTML file a participant, `sub-01_report.html`, that opens from a disk without a network, and its numbers beside it, `sub-01_report.json`. It is made from the folder of derivatives alone, larmorprepx's or
fMRIPrep's, so it can be made again at any time:

```
larmorprepx BIDS OUT participant ... --report-pilot        # after the run
larmorprepx BIDS OUT participant --reports-only            # from a finished OUT, and nothing else
python -m larmorx.pipelines.larmorprepx.report OUT --participant-label 01 -o FOLDER
```

It is a pilot: nothing makes it unless it is asked for, and its form may change. The code: `python/larmorx/pipelines/larmorprepx/report/`.

## What was looked at, and what is done otherwise

- **fMRIPrep's** (25.2.6; the recorded reports and the code that draws them, nireports): a page that points to 27 to 35 pictures in a folder beside it. Three rows of seven cuts, two of them laid over each other where a registration is judged (the second appears
  under the pointer), a carpet with its traces, two figures about the confounds. Everything a rater needs is there, but only the cuts that were drawn: a place between two of them cannot be seen, nor a volume that a trace
  makes suspicious. It says what each figure is, and nothing about what is usual or too much.
- **MRIQC's** (its documentation): the same kind of pictures, and numbers of quality for one image, without the values of others beside them on a participant's page; for a group a page of its own.
- **XCP-D's and tedana's** (their documentation): a second page for a quick look; in tedana's the figures are linked, a click on a component shows its course, its map and its spectrum. That idea is taken here, for the volumes, the voxels and the runs.

What follows from it: (1) the data go into the page instead of pictures of them, so every cut, volume and vertex can be looked at; (2) one place in the head and one volume for the whole page; (3) each number stands among the same number of recorded runs, with a
verdict only where a limit was measured; (4) one file, which can be sent, and which the browser itself keeps from asking any computer for anything (a Content-Security-Policy that allows no address).

## The parts

| fMRIPrep's report | Here | What is added |
|---|---|---|
| Summary: images, runs, spaces, FreeSurfer | *Overview* | who made it, when, time and memory; *Step by step*: eleven numbers, each among the recorded runs, with a verdict or the words that no limit was measured |
| Anatomical conformation | *Anatomy*, the facts; *Overview* (images left out) | volumes of the brain and the tissues |
| Brain mask and tissue segmentation | *Anatomy*: three cuts through any place, or 21 at once as fMRIPrep's | zoom, brightness, each outline on or off, FreeSurfer's structures and parcels in colour, the name of the place under the cross and its place in the template |
| Spatial normalization (one picture for each template) | *On the template*: a bar drawn across, or switching | *Misfit*: how far each part would have to move to fit the template best |
| Surface reconstruction (outlines) | *Anatomy*: white and outer surface, on every cut | *The cortex*: both halves in space, outer, white and inflated, with folds, curvature, thickness, parcels and the steadiness of a run on it; thickness, area, mended holes |
| B0 field mapping, each map | *Field maps* | the value at a place in Hz; what it was made from and which runs use it |
| A run's summary | *Functional runs*, the facts | voxels, echoes, the program that registered it and how far from its first step, the header's faults |
| Field map on the run (`fmapCoreg`) | *On the T1w*: "Field map and run" | the same viewer, so any two of the run, the T1w, the run before the correction and the field map |
| Distortion before and after (`sdc`) | "Before and after the correction" | the field in colour on it |
| Run on the T1w (`coreg`) | "Run and T1w" | the distance to a better place nearby, in mm; how much of the brain the run covers |
| T2* of several echoes: a map, a histogram of the grey matter (`t2scomp`, `t2starhist`) | *T2\** in colour on the run; *T2\* of the grey matter* | the value at a place |
| Regions of the components (`rois`) | "Where the components come from" | each kind on or off; fluid and white matter apart |
| Variance of the components (`compcorvar`) | *Components of the noise* | one figure in place of four, the rim's curve as well (fMRIPrep's picture lacks it: PIPE-42), and a table |
| Carpet with global signals, DVARS, displacement | *Over time* | the head's six movements, any other column of the table, the voxel under the cross; the marked volumes; a volume chosen anywhere is chosen everywhere, and its image is shown; a line of the carpet leads to its place in the head |
| Correlations of the confounds (`confoundcorr`) | *How the signals go together* | the value of each pair |
| Header warnings (`validation`) | the facts of the anatomy and of each run | |
| Methods, with references | *Methods* | written from what ran: which program, in which port |
| Errors | *Overview* (when there is one) and *Messages* | warnings; which known errors of the original programs were met, and what was done; what the page could not show |
| About: version, command, date | *Files* | for each file of the output: the programs that made it, their port, package and version, the step's time and memory; the command to make all of it, or this part, again |

Where both show a number they show the same one: on fMRIPrep's own folder of ds000228-sub-pixar008 the twenty signals of the correlations are those of its picture, in its order, and the components needed for 50, 70 and 90 % of the variance are its (6, 14 and 48 for the fluid; 32, 61 and 110 for the white
matter). The regions and curves of the components are made again from the derivatives, by the pipeline's own steps: the shares agree with the run's table to its last written digit (5 decimals).

## The data in the file

An image is kept on its own voxels, with the matrix that lays it in the T1w's space: the page cuts it where the reader looks, so a run is seen as it was measured, not resampled. Nothing is lost where a number is read:

| What | How it is kept |
|---|---|
| Signals of the confounds' table | the file's own numbers, bit for bit |
| Labels, masks | whole |
| Field (Hz), steadiness, misfit (mm) | in steps of the last digit that is shown (0.1) |
| Surfaces | every vertex and triangle, to 0.01 mm; thickness and curvature to 0.001, depth to 0.01 |
| Pictures (T1w, references, template) | 255 greys: they are looked at, no number is read from them |
| A run's film | each voxel's change from its mean in every volume, in % of the brain's mean, in steps of half the run's own noise (its rounding adds 1 % to a voxel's variance); when that is more than 14 million numbers, voxels are joined within their slice first, and the page says so |

The arrays are written as differences of neighbours, compressed (zlib) and in base64. `data_check.py` unpacks them in Python and in the browser and compares.

**The head's skin.** fMRIPrep's cuts show the face in part; a whole T1w in a file would let anybody make the face in 3D. So the T1w and the field map's reference are kept within 10 mm of the brain, and nothing else of the head is in the file: enough to see whether the mask has
missed something. `face_check.py` makes the head in 3D from a report's own data: what comes out has the shape of the brain, without a forehead, eyes, nose or ears. The runs' own images are kept whole, as ghosts and signal outside the brain are what they are looked at for; skin gives little signal in
them, at voxels of 2 to 4 mm. The page draws nothing of the head in space but the cortex.

**Private things.** No folder, computer or account, mail address or address of a server: every text of a run goes through `private.py`, and a page that still holds one is not written (an error, not a warning). Of the images' metadata only named fields are shown (repetition and echo times, phase encoding); a header's personal fields are never read.

## The verdicts

A limit is a claim, so it is there only where it was measured. `data/report_limits.json` holds, for every number, its value in fMRIPrep's recorded runs (17 heads, 26 functional runs of public data, among them two children, a stroke, a glioma and a T1w with strong motion; none of 7 tesla), and for three of them a limit:

| Number | How it is measured | The recorded runs | Made wrong on purpose | Limit |
|---|---|---|---|---|
| Brain mask | overlap with the template's brain once the T1w lies on the template (Dice) | 0.982 to 0.987 (26) | grown or shrunk by 2 or 4 mm, a ball of 30 mm missing at its side: 0.876 to 0.974 (130) | 0.978 |
| Place on the template | how far a part of the brain would have to move to fit the template best, the median over the brain | 0.35 to 1.38 mm (26; the furthest is the stroke) | moved by 2, 4 or 6 mm, or laid there by the affine part of its way alone: 2.25 to 8.5 mm (260) | 1.8 mm |
| Place on the T1w | how far a better place for the run lies | 0 to 1.07 mm (43) | moved by 2, 3, 4, 6 or 10 mm, turned as well: 1.5 to 20 mm (1,290) | 1.3 mm |

None of the good results lies beyond a limit, and none of the wrong ones within it. (The numbers in brackets: how many results. They count every recording, also those of one head with another field map or with FreeSurfer; the page shows each head and run once.) That the good ones are good was looked at, each of them (`sheet.py`).
What this does not show: the errors were made by hand, one at a time; a real failure may look otherwise, and such a run is not among the recorded.

The last two ask whether *a better place lies nearby*, so they need no opinion about how good an image should look. For a run: the step from white to grey matter, across the T1w's own border of them, is looked at in the run's image (FreeSurfer's boundary-based cost), and the run is moved about, by 4 mm at first and
0.25 at last, until it is clearest. It finds a run that was moved by 2 to 10 mm to within 0.14 mm (median; 95 %: 0.6). For the T1w on the template: a box of 20 mm around each voxel is compared with the template while it is moved by up to 6 mm along each axis.

The other eight numbers have no limit, and the page says so: contrast, thickness, mended holes, the misfit's worst parts, how much of the brain a run covers, the gain by the correction, motion and steadiness depend on the images and on what they are for. They are shown among the recorded runs. Beside each number of the anatomy stands how far it moves by itself: between fMRIPrep's recordings of one head, whose threads alone differ (8 heads, 26 recordings), the mask's overlap by up to 0.001, the place on the template by up to 0.2 mm, the contrast by up to 0.03.
The cortex moves more: of ds002422-sub-02, whose T1w and brain fMRIPrep made twice, larmorx's replica of `recon-all` (FreeSurfer's to the last bit on the first of them) makes a mean thickness of 2.21 mm and of 2.08 mm. The two T1w differ by 0.2 of 255 greys on average; what grows it is the balance of the intensities and the white
matter's segmentation after it. (One head so far, with very large ventricles; five more reconstructions are being made.)
A verdict says *Good* or *Look here*, and where; never that data cannot be used.

## What it costs

| | ds000005-sub-01 (3 runs of 240 volumes) | ds002422-sub-02 (3 runs of 210, 210 and 200 volumes, 2 field maps) |
|---|---|---|
| The file | 29.3 MB (22 MB compressed) | 33.6 MB (25 MB compressed) |
| fMRIPrep's report | 15.9 MB in 28 files | 25.1 MB in 36 files |
| To make it (2 threads, a busy machine) | 1 min, 1.3 GB of memory | 1 min, 1.2 GB |
| To open it, from a disk | the words and tables in half a second, each image when it comes on the screen | the same |

Three fifths of it are the films: 5 to 7 MB a run of some 200 volumes at 3 to 4 mm. A long run costs no more than 10 MB, as its voxels are joined; twenty runs share 60 million numbers, about 40 MB.

## What is not there yet

- When a run is not written in its own space (`--output-spaces func`), its volumes are not in the derivatives: no film, no carpet, no steadiness, and of the components' regions no voxels of most variance. fMRIPrep's report has them, as it draws while it runs. The command should leave what the report needs in
  the output (`figures/`: a few MB a run), whatever spaces are asked for.
- Sessions processed apart (`--subject-anatomical-reference sessionwise`): one page a participant takes the first session's anatomy; it should be a page a session.
- A page for a whole dataset, with every participant's numbers side by side and links to their pages.
- Notes and ratings of the reader, kept in a file beside the page.
- Without FreeSurfer the carpet has grey matter, white matter and fluid, and not the cerebellum apart: fMRIPrep takes that from an atlas in the template's space.
