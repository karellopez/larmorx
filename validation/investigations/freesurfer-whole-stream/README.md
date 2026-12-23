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
| `nudge.py` | the head's T1w with 1 % of its voxels one intensity unit up or down: a whole run of it, compared with the unchanged one's, is FreeSurfer's own spread (the programs with `reproduce` stand for FreeSurfer's: they give its files) |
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

### `reproduce`: every file FreeSurfer's, on all six recorded heads (2026-12-23)

The classic stream (`-no-v8`) at 4 threads, main at batch 170 (bc44e207c):

| Head | Steps | Files written | The same bytes | The same but for provenance | The environment's dump, and a log with a number from memory (twice) | The first step that differs |
|---|---|---|---|---|---|---|
| ds000005 sub-01 (an adult) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds000228 sub-pixar008 (a child of 3.5 years) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds002422 sub-02 (1.5 T) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds004173 sub-603309 (strong motion) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds005003 sub-RS001 (a glioma) | 192 of 192 | 352 | 215 | 133 | 3 | none |
| ds005454 sub-16 (its atlas registration fails, in FreeSurfer and here alike) | 192 of 192 | 352 | 215 | 133 | 3 | none |

The remaining file of each head, `defect2seg`'s `surface.defects.mgz`, has the same voxels; its table of colours changes from
run to run in FreeSurfer too. The step-by-step tables: [ds000005](results/ds000005-reproduce.md), [ds000228](results/ds000228-reproduce.md),
[ds002422](results/ds002422-reproduce.md), [ds004173](results/ds004173-reproduce.md), [ds005003](results/ds005003-reproduce.md),
[ds005454](results/ds005454-reproduce.md).

- **Whose programs.** Of the 62 programs the stream starts for its steps (the ones its scripts start included), 48 are larmorx's.
  FreeSurfer's own: the script `talairach_avi` and what it starts (Washington University's `analyzeto4dfp`, `gauss_4dfp`, `ifh2hdr`
  and `imgreg_4dfp`, of which larmorx has a clean room only; `mpr2mni305`, `compute_vox2vox`), the scripts `label-cortex`, `rca-surfreg`,
  `vertexvol`, `pctsurfcon`, `UpdateNeeded` and `fsr-getxopts`, and `mri_vol2surf`. On ds000005 the six placements of the
  surfaces ran FreeSurfer's `mris_place_surface`; on the other five heads larmorx's (track D's build c63d0ee53).
- **Messages.** On each head, of the 195 programs that ended under `fs_time`, 192 printed FreeSurfer's lines; the other three
  (`mri_convert --conform`, `mri_nu_correct.mni`, `mri_watershed`) print a number FreeSurfer reads from memory it never set, which changes from
  run to run. In twelve of the 192 a line of standard error stands at another place among those of standard output.
- **FreeSurfer's own runs** at 1 and at 4 threads hold the same files on both heads (`compare` of the two recordings): the
  classic stream does not depend on the thread count.
- **Time**, a first estimate (other work ran on the machine both times; these runs at loads of 20 to 50 on 32 threads): ds000005 1.46 h against FreeSurfer's 2.83, ds000228 1.64 h against 2.52,
  ds002422 1.03 against 3.51, ds004173 1.25 against 2.72, ds005003 1.19 against 3.04, ds005454 1.15 against 2.24. In the tables of the first two five programs take longer
  than the recording's (`mri_fill`, `seg2cc`, `mris_inflate`, `mris_sphere -q`, `mri_label2label`); run side by side with FreeSurfer's in turns none
  does (ds000005, load 32 to 39: `mri_fill` 58 against 66 s, `mri_cc` 29 against 31, `mris_inflate` 16 against 20 at 4 threads,
  `mri_label2label` 4.3 against 5.3; `mris_sphere -q` 39 against 55 at 4 threads on 2026-12-22, `validation/probes/fs-speed/time-sphere-inflate-r75.log`).

A second run of ds000005 with larmorx's `mris_place_surface` in all six placements gives the recording's files too
([table](results/ds000005-reproduce-2.md)).

### `reproduce` with larmorx's own `recon-all` (2026-12-23)

The same head, ds000005, with nothing of the script's left: larmorx's port of `recon-all` runs the stream in its own process, every program
larmorx's (main at batch 172, d8a90bfb5, with track C's relay 82), FreeSurfer's files its data. **Every file of the finished subject is the
recording's**: 214 the same bytes, 115 but for provenance, 6 logs or command lines, `defect2seg`'s table of colours; status 0, 2.07 h beside
other work (load 35 to 48).

- The one exception is `talairach_avi`: larmorx has a clean room of it alone, whose matrix is not FreeSurfer's to the last digit (0.6 s against 19;
  entries within 0.0003 of FreeSurfer's, the shifts within 0.0009 mm on this head), so FreeSurfer's own script answered here, by a two-line
  `larmorx` in the tree's `bin/`: `[ "$1 $2" = "freesurfer talairach_avi" ] && shift 2 && exec talairach_avi "$@"`.
- **Messages:** of 195 programs 187 printed FreeSurfer's lines (twelve of them with a line of standard error at another place); the other
  eight: the three with numbers from memory (`mri_convert`, `mri_nu_correct.mni`, `mri_watershed`), the date and size of the tree's scripts in four, and `TalAviQA: 0,00000` in FreeSurfer's log,
  where its script lost the number to a comma of the machine's language (FS-1679).

```
python -P whole_stream.py run ds000005-sub-01-classic <out> --tree <tree> --threads 4 \
    --recon-all "<larmorx-freesurfer> --n-threads 4 --upstream-defects reproduce freesurfer recon-all"
python -P whole_stream.py finished ds000005-sub-01-classic <out>/subjects/sub-01 --home <tree>/home
```

### `fix`: what a user gets

How far the finished subject is from FreeSurfer's, and beside it FreeSurfer's own spread: its programs (larmorx's with `reproduce`, which
give its files) on the same head with 1 % of the voxels that are not 0 one unit up or down (ds000005: 54,401 of 5,898,240 voxels; ds000228: 41,811,
of which 41,768 change `orig/001.mgz`).

**These columns are larmorx's default as it was until 2026-12-23, every program with the exactly rounded functions.** Since then
`mri_watershed`, `mris_fix_topology` and `mris_register` take the C library's by default (`--rounding`, docs/architecture.md) and give FreeSurfer's
files wherever no defect is corrected; the runs with that default follow.

| | ds000005: larmorx's default until 2026-12-23 | ds000005: FreeSurfer on the nudged T1w | ds000228: larmorx's default until 2026-12-23 | ds000228: FreeSurfer on the nudged T1w |
|---|---|---|---|---|
| Structures of 200 mm3 and more, volume: median, largest | 0.919, 16 % (Left-choroid-plexus) | 1.61, 12.9 % (Right-choroid-plexus) | 0.946, 18.4 % (Left-Inf-Lat-Vent) | 1.5, 15 % (Right-Inf-Lat-Vent) |
| BrainSegVol | -0.272 % | -0.665 % | +0.27 % | +0.142 % |
| CortexVol | -0.219 % | -1.1 % | +0.0723 % | +0.138 % |
| CerebralWhiteMatterVol | -0.118 % | -0.879 % | +0.613 % | +0.223 % |
| SubCortGrayVol | -0.656 % | -0.196 % | +0.881 % | +1.38 % |
| lhSurfaceHoles | -37.5 % | +0 | +10 % | +15 % |
| rhSurfaceHoles | -7.14 % | +7.14 % | +28 % | +0 |
| SurfaceHoles | -18.2 % | +4.55 % | +20 % | +6.67 % |
| eTIV | -0.00359 % | -0.00689 % | -0.00121 % | +0.0144 % |
| lh mean thickness | -3.62 um | -18.6 um | +18.7 um | +23.7 um |
| lh white surface's area | +0.426 % | -0.159 % | +0.556 % | +0.243 % |
| rh mean thickness | -19.2 um | -32.9 um | -24.4 um | -17.1 um |
| rh white surface's area | +0.0177 % | -0.773 % | +1.01 % | +0.439 % |
| aparc: parcels' thickness: median, largest | 0.02, 0.143 mm (lh frontalpole) | 0.0295, 0.151 mm (lh frontalpole) | 0.029, 0.191 mm (lh temporalpole) | 0.0275, 0.23 mm (lh rostralanteriorcingulate) |
| aparc: parcels' area: median, largest | 1.35, 10.8 % (rh entorhinal) | 1.5, 11.4 % (lh rostralanteriorcingulate) | 1.8, 8.99 % (rh parahippocampal) | 1.61, 20.9 % (lh rostralanteriorcingulate) |
| aparc: parcels' volume: median, largest | 1.68, 16.5 % (rh entorhinal) | 2.38, 10.2 % (rh entorhinal) | 1.69, 19.5 % (rh entorhinal) | 1.79, 22.4 % (rh entorhinal) |
| aparc.a2009s: parcels' thickness: median, largest | 0.023, 0.339 mm (rh G_subcallosal) | 0.034, 0.347 mm (rh G_insular_short) | 0.0335, 0.346 mm (rh G_pariet_inf-Angular) | 0.0355, 0.348 mm (rh G_subcallosal) |
| aparc.a2009s: parcels' area: median, largest | 3.04, 30.4 % (lh G_subcallosal) | 2.78, 25.8 % (lh S_occipital_ant) | 3.07, 35.3 % (rh S_interm_prim-Jensen) | 2.95, 45.9 % (rh S_orbital_lateral) |
| aparc.a2009s: parcels' volume: median, largest | 3.57, 32.6 % (lh G_subcallosal) | 3.06, 24.4 % (lh S_occipital_ant) | 3.8, 50.2 % (lh S_orbital_lateral) | 3.21, 63.1 % (rh S_orbital_lateral) |
| aparc.DKTatlas: parcels' thickness: median, largest | 0.0195, 0.103 mm (rh posteriorcingulate) | 0.0335, 0.104 mm (rh transversetemporal) | 0.0225, 0.145 mm (rh inferiorparietal) | 0.022, 0.124 mm (rh inferiorparietal) |
| aparc.DKTatlas: parcels' area: median, largest | 0.916, 17 % (rh entorhinal) | 1.21, 9.8 % (rh entorhinal) | 1.65, 11.9 % (rh parsorbitalis) | 1.79, 8.67 % (rh parsorbitalis) |
| aparc.DKTatlas: parcels' volume: median, largest | 1.2, 19.2 % (rh entorhinal) | 1.53, 6.55 % (rh entorhinal) | 1.74, 18.5 % (rh entorhinal) | 1.69, 16.3 % (rh entorhinal) |
| lh.orig: mean, 95 %, largest distance | 0.0768, 0.263, 4.9 mm | 0.0902, 0.304, 4.82 mm | 0.0819, 0.302, 3.32 mm | 0.0866, 0.307, 3.16 mm |
| rh.orig: mean, 95 %, largest distance | 0.0856, 0.293, 3.17 mm | 0.0966, 0.324, 4.88 mm | 0.117, 0.44, 4.88 mm | 0.106, 0.375, 4.88 mm |
| lh.white: mean, 95 %, largest distance | 0.077, 0.23, 4.69 mm | 0.0902, 0.268, 4.22 mm | 0.0663, 0.225, 2.64 mm | 0.0678, 0.225, 3.26 mm |
| rh.white: mean, 95 %, largest distance | 0.0796, 0.233, 3.85 mm | 0.0982, 0.289, 5.04 mm | 0.0839, 0.284, 3.86 mm | 0.082, 0.277, 3.63 mm |
| lh.pial: mean, 95 %, largest distance | 0.0931, 0.294, 4.44 mm | 0.114, 0.373, 3.39 mm | 0.106, 0.327, 4.75 mm | 0.109, 0.336, 4.74 mm |
| rh.pial: mean, 95 %, largest distance | 0.105, 0.328, 3.84 mm | 0.134, 0.428, 6.06 mm | 0.0996, 0.308, 3.56 mm | 0.101, 0.308, 3.6 mm |
| aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9729, 0.9608, 0.000 (label 72) | 0.9678, 0.9396, 0.000 (label 72) | 0.9753, 0.9676, 0.800 (label 62) | 0.9749, 0.9700, 0.830 (label 31) |
| ribbon.mgz: overlap (Dice) of all labels, median, lowest | 0.9781, 0.9774, 0.964 (label 42) | 0.9743, 0.9736, 0.958 (label 42) | 0.9774, 0.9780, 0.971 (label 42) | 0.9773, 0.9779, 0.971 (label 42) |
| wm.mgz: overlap (Dice) of all labels, median, lowest | 0.9911, 0.9911, 0.991 (label 1) | 0.9907, 0.9907, 0.991 (label 1) | 0.9868, 0.9868, 0.987 (label 1) | 0.9872, 0.9872, 0.987 (label 1) |
| aparc+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9642, 0.9432, 0.000 (label 72) | 0.9591, 0.9326, 0.000 (label 72) | 0.9599, 0.9446, 0.649 (label 2006) | 0.9597, 0.9457, 0.631 (label 2006) |
| aparc.a2009s+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9508, 0.9070, 0.000 (label 72) | 0.9467, 0.8994, 0.000 (label 72) | 0.9407, 0.9079, 0.703 (label 11175) | 0.9394, 0.9089, 0.731 (label 12163) |
| wmparc.mgz: overlap (Dice) of all labels, median, lowest | 0.9522, 0.9453, 0.000 (label 72) | 0.9470, 0.9371, 0.000 (label 72) | 0.9488, 0.9436, 0.649 (label 2006) | 0.9489, 0.9444, 0.631 (label 2006) |

- **On ds000005 the default is about as far from FreeSurfer as FreeSurfer is from itself** when the image changes by far less than
  its noise. The surfaces are nearer (0.08 to 0.11 mm on average against 0.09 to 0.13), so are the labels of all six volumes, and
  the median structure (0.9 % against 1.6 %). Larger than the nudge's: the left hemisphere's holes before the topology's correction,
  the subcortical grey matter (-0.66 % against -0.20 %), the left white surface's area, and the largest changes of the small parcels
  (up to 33 % in volume against 24 %).
- **On ds000228 the two are of one size**: the white and pial surfaces 0.066 to 0.106 mm on average against 0.068 to 0.109, the six volumes'
  labels within 0.002 of each other in Dice, the median structure 0.9 % against 1.5 %. Larger than the nudge's: the brain's and the white
  matter's volume (+0.27 and +0.61 % against +0.14 and +0.22 %), the white surfaces' areas (+0.56 and +1.01 % against +0.24 and +0.44 %) and the right
  hemisphere's holes before the topology's correction (+28 % against none).
- Each head has one draw of the spread, so the columns show the size of the two, not that they are equal.
- The two streams part at step 5, the bias correction for the Talairach registration, on both heads: 103 and 100 of 16,777,216
  voxels of `nu.mgz` differ. By the program's notice its default there rounds `exp` correctly where FreeSurfer uses the C library's. Every
  later step starts from other files, so the table is the whole stream's distance, not one correction's (the steps:
  [ds000005](results/ds000005-fix.md), [ds000228](results/ds000228-fix.md)). The other corrections the notices name: FS-37 (`fs_lbfgs`
  keeps its best point), FS-1461 (`mri_ca_normalize`'s control points) and more functions rounded correctly; how much each one moves
  alone is in its own program's findings.
- Two earlier nudged runs were void, by mistakes of `nudge.py`: the first image had come out unchanged, the second had lost the scale its
  numbers are stored with. It now reads its file again and compares the values a program gets with the given image's.
