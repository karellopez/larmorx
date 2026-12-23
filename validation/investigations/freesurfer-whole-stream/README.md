# A whole recon-all with larmorx's programs

Every replica of a FreeSurfer program is checked alone: a recorded step's inputs are FreeSurfer's,
and its outputs are compared with FreeSurfer's. This is the test of all of them together. The
official `recon-all` script (8.2.0) runs one head from the T1w image to the statistics; every
program it calls that larmorx has is larmorx's, the others are FreeSurfer's own; each program reads
what another of ours wrote. The finished subject is compared, step by step and file by file, with
FreeSurfer's own recorded run of the same head
([the reference runs](../freesurfer-oracle/README.md)).

- With `--defects reproduce` every file must be the recording's, except for provenance (the dates,
  the paths, the user's and the machine's names). The first file that is not names the step.
- With `--defects fix` (what a user gets) the results move where larmorx corrects FreeSurfer's
  defects; `distance.py` measures how far the finished subject moves.

| File | What it does |
|---|---|
| `whole_stream.py tree` | makes a `FREESURFER_HOME` of links to the official one (never written into), whose `bin/` holds a two-line script for every program: larmorx's where it has the program, FreeSurfer's elsewhere. Each script writes a line saying who ran what |
| `whole_stream.py run` | runs the official `recon-all` there, with the recording's T1w, options and environment, every step recorded by the reference runs' recorder |
| `whole_stream.py compare` | the steps of the run against the recording's: the files each step wrote, whose programs ran, the seconds. It may run while the head does (`--watch 30` prints each step as it ends) |
| `whole_stream.py finished` | a finished subject against the recording's, file by file, however it was made (larmorx's own `recon-all`: `run --recon-all "<larmorx-freesurfer> freesurfer recon-all"` starts it in the same place) |
| `whole_stream.py messages` | what every program printed, against the recording's `recon-all.out` |
| `nudge.py` | the head's T1w with 1 % of its voxels one unit up or down: a whole run of it, compared with the unchanged one's, is FreeSurfer's own spread (the programs with `reproduce` stand for FreeSurfer's: they give its files) |
| `distance.py` | two finished subjects of one head: the volumes of `aseg.stats`, the parcels' thickness and area, the surfaces' distance in mm, the labels' overlap |

## Running one head

```
export PYTHONPATH=<repo>/python:<repo>/validation/src
cd <repo>/validation/investigations/freesurfer-whole-stream
python -P whole_stream.py tree <workspace>/oracles/inputs/freesurfer-whole-stream/tree-reproduce \
    --larmorx <repo>/crates-freesurfer/target/release/larmorx-freesurfer --defects reproduce \
    --note "main <commit>"
<repo>/scripts/orchestration/boxed.sh 12 python -P whole_stream.py run ds000005-sub-01-classic \
    <workspace>/oracles/inputs/freesurfer-whole-stream/ds000005-reproduce \
    --tree <workspace>/oracles/inputs/freesurfer-whole-stream/tree-reproduce --threads 4
python -P whole_stream.py compare ds000005-sub-01-classic \
    <workspace>/oracles/inputs/freesurfer-whole-stream/ds000005-reproduce --watch 30 \
    --json steps.json --table steps.md
```

`--program NAME=<build>` takes one program from another build (a track's branch before its merge);
`--freesurfer NAME` leaves one to FreeSurfer although larmorx has it. The licence file is read where
the recording's environment says (`FS_LICENSE`), by FreeSurfer's programs only; it is never linked
or copied, and no diagnostic variable is set. The recorded subjects are only read.

## Results

### `reproduce`: every file FreeSurfer's (2026-12-23)

The classic stream (`-no-v8`) at 4 threads, main at batch 170 (bc44e207c):

| Head | Steps | Files written | The same bytes | The same but for provenance | A log's line of memory contents | The first step that differs |
|---|---|---|---|---|---|---|
| ds000005 sub-01 (an adult) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds000228 sub-pixar008 (a child of 3.5 years) | 192 of 192 | 352 | 215 | 133 | 3 | none |

The remaining file of each head, `defect2seg`'s `surface.defects.mgz`, has the same voxels; its table of colours changes from
run to run in FreeSurfer too. The step-by-step tables: [ds000005](results/ds000005-reproduce.md), [ds000228](results/ds000228-reproduce.md).

- **Whose programs.** Of the 62 programs the stream starts for its steps (the ones its scripts start included), 48 are larmorx's.
  FreeSurfer's own: the script `talairach_avi` and what it starts (Washington University's `analyzeto4dfp`, `gauss_4dfp`, `ifh2hdr`
  and `imgreg_4dfp`, of which larmorx has a clean room only; `mpr2mni305`, `compute_vox2vox`), the scripts `label-cortex`, `rca-surfreg`,
  `vertexvol`, `pctsurfcon`, `UpdateNeeded` and `fsr-getxopts`, and `mri_vol2surf`. On ds000005 the six placements of the
  surfaces ran FreeSurfer's `mris_place_surface`; on ds000228 larmorx's (track D's build c63d0ee53).
- **Messages.** Of the 195 programs that ended under `fs_time`, 192 printed FreeSurfer's lines; the other three
  (`mri_convert --conform`, `mri_nu_correct.mni`, `mri_watershed`) print a number FreeSurfer reads from memory it never set, which changes from
  run to run. In twelve of the 192 a line of standard error stands at another place among those of standard output.
- **FreeSurfer's own runs** at 1 and at 4 threads hold the same files on both heads (`compare` of the two recordings): the
  classic stream does not depend on the thread count.
- **Time**, a first estimate (other work ran on the machine both times; these runs at loads of 20 to 50 on 32 threads): ds000005 1.46 h against FreeSurfer's 2.83, ds000228 1.64 h against 2.52. In the tables five programs take longer
  than the recording's (`mri_fill`, `seg2cc`, `mris_inflate`, `mris_sphere -q`, `mri_label2label`); run side by side with FreeSurfer's in turns none
  does (ds000005, load 32 to 39: `mri_fill` 58 against 66 s, `mri_cc` 29 against 31, `mris_inflate` 16 against 20 at 4 threads,
  `mri_label2label` 4.3 against 5.3; `mris_sphere -q` 39 against 55 at 4 threads on 2026-12-22, `validation/probes/fs-speed/time-sphere-inflate-r75.log`).

A second run of ds000005 with larmorx's `mris_place_surface` in all six placements gives the recording's files too
([table](results/ds000005-reproduce-2.md)).

### `fix`: what a user gets

| | larmorx's default against FreeSurfer (ds000005) |
|---|---|
| Structures of 200 mm3 and more, volume: median, largest | 0.919, 16 % (Left-choroid-plexus) |
| BrainSegVol | -0.272 % |
| CortexVol | -0.219 % |
| CerebralWhiteMatterVol | -0.118 % |
| SubCortGrayVol | -0.656 % |
| lhSurfaceHoles | -37.5 % |
| rhSurfaceHoles | -7.14 % |
| SurfaceHoles | -18.2 % |
| eTIV | -0.00359 % |
| lh mean thickness | -3.62 um |
| lh white surface's area | +0.426 % |
| rh mean thickness | -19.2 um |
| rh white surface's area | +0.0177 % |
| aparc: parcels' thickness: median, largest | 0.02, 0.143 mm (lh frontalpole) |
| aparc: parcels' area: median, largest | 1.35, 10.8 % (rh entorhinal) |
| aparc: parcels' volume: median, largest | 1.68, 16.5 % (rh entorhinal) |
| aparc.a2009s: parcels' thickness: median, largest | 0.023, 0.339 mm (rh G_subcallosal) |
| aparc.a2009s: parcels' area: median, largest | 3.04, 30.4 % (lh G_subcallosal) |
| aparc.a2009s: parcels' volume: median, largest | 3.57, 32.6 % (lh G_subcallosal) |
| aparc.DKTatlas: parcels' thickness: median, largest | 0.0195, 0.103 mm (rh posteriorcingulate) |
| aparc.DKTatlas: parcels' area: median, largest | 0.916, 17 % (rh entorhinal) |
| aparc.DKTatlas: parcels' volume: median, largest | 1.2, 19.2 % (rh entorhinal) |
| lh.orig: mean, 95 %, largest distance | 0.0768, 0.263, 4.9 mm |
| rh.orig: mean, 95 %, largest distance | 0.0856, 0.293, 3.17 mm |
| lh.white: mean, 95 %, largest distance | 0.077, 0.23, 4.69 mm |
| rh.white: mean, 95 %, largest distance | 0.0796, 0.233, 3.85 mm |
| lh.pial: mean, 95 %, largest distance | 0.0931, 0.294, 4.44 mm |
| rh.pial: mean, 95 %, largest distance | 0.105, 0.328, 3.84 mm |
| aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9729, 0.9608, 0.000 (label 72) |
| ribbon.mgz: overlap (Dice) of all labels, median, lowest | 0.9781, 0.9774, 0.964 (label 42) |
| wm.mgz: overlap (Dice) of all labels, median, lowest | 0.9911, 0.9911, 0.991 (label 1) |
| aparc+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9642, 0.9432, 0.000 (label 72) |
| aparc.a2009s+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9508, 0.9070, 0.000 (label 72) |
| wmparc.mgz: overlap (Dice) of all labels, median, lowest | 0.9522, 0.9453, 0.000 (label 72) |

- The two streams part at step 5, the bias correction for the Talairach registration: 103 of 16,777,216 voxels differ by 1. By the
  program's notice its default there rounds `exp` correctly where FreeSurfer uses the C library's. Every later step starts from other
  files, so this table is the whole stream's distance, not one correction's ([the steps](results/ds000005-fix.md)). The other
  corrections the notices name on this head: FS-37 (`fs_lbfgs` keeps its best point), FS-1461 (`mri_ca_normalize`'s control points) and
  more functions rounded correctly; how much each one moves alone is in its own program's findings.
- **Whether that is much is not known yet.** The measure to hold it against is FreeSurfer's own spread: the same head with 1 % of
  its T1w's voxels one unit up or down (`nudge.py`), run with `reproduce`. A first attempt was void: the image had come out
  unchanged, a mistake of `nudge.py` since corrected (it now compares the file it wrote with the image given). The runs
  are being made again.
