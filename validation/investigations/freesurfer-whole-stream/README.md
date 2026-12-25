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
| `corrections.py` | every recorded step made again from the recording's own inputs, with larmorx's corrections alone and with its default: which corrections move which files |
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

`tree --fix NAME` gives one program larmorx's default while the others `reproduce`, and `run --from-step N` starts with the subject as the recording
held it before its step N, with recon-all's flags from there on (`--flags`, by default `-autorecon2-wm -autorecon3`, from step 24, `mri_fill`): together, what one
correction of one program does to a finished head.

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

### A head from its DICOM files, `-autorecon1` (2026-12-24, track A relay 86)

`recon-all -i <one of the files> -autorecon1` on a public DICOM head (`dcm_qa_mprage`, 192 files), larmorx's own `recon-all` and every program larmorx's, against FreeSurfer's own run recorded for it: with `reproduce` every one of
the 31 files of the finished subject is FreeSurfer's; by default `brainmask.mgz` differs in 40 of 16,777,216 voxels, by at most 6 units (N4's exactly rounded `exp`, and the Talairach matrix of the clean room, entries within
0.0002 and shifts within 0.0022 mm of FreeSurfer's). 140 s against 920 at 4 threads, a first estimate. The steps one by one: [the record](../../../docs/validation/freesurfer-dicom-series.md).

- larmorx's `recon-all` gives its options to the programs it starts since 2026-12-24, so the two-line `larmorx` above has to look past them:
  `while [ $# -gt 0 ] && [ "$1 $2" != "freesurfer talairach_avi" ]; do shift; done; shift 2 && exec talairach_avi "$@"`.
- `run` takes a recording of `-base` and `-long` too: the other subjects it read are copied beside its own.

### The longitudinal stream, `-base` and `-long` (2026-12-24 and 25, track A relays 86 and 87)

One person's two scans (ds000114 sub-01, test and retest; the classic stream, 4 threads): larmorx's own `recon-all -base` and `recon-all -long`, every program larmorx's but `talairach_avi` (which `-long` does not
run), each on copies of the subjects FreeSurfer had made, against FreeSurfer's own runs recorded for it (`validation/investigations/freesurfer-oracle/run_longitudinal.sh`).

**With `reproduce` every file is FreeSurfer's:**

| | Files | The same bytes | The same but for provenance | Logs and command lines | A table of colours that varies in FreeSurfer too | Programs whose lines are FreeSurfer's | Hours, larmorx and FreeSurfer (busy machine) |
|---|---|---|---|---|---|---|---|
| the base | 331 | 213 | 111 | 6 | 1 | 190 of 195 | 1.26, 5.82 |
| `-long` of the first scan | 304 | 204 | 94 | 6 | 0 | 179 of 183 | 0.63, 1.75 |

The programs whose lines differ print a number FreeSurfer reads from memory, the number its Talairach check loses to the machine's language (FS-1679), or the date and size of the tree's own scripts (`ls -l` of `label-cortex`, `rca-surfreg`, `fs-check-version`).

**By default** (what a user gets), the distance from FreeSurfer's:

| | the base by default against FreeSurfer's | `-long` by default against FreeSurfer's |
|---|---|---|
| Structures of 200 mm3 and more, volume: median, largest | 1.17, 14 % (Left-Inf-Lat-Vent) | 0.18, 2.51 % (Left-Inf-Lat-Vent) |
| BrainSegVol | +0.0658 % | +0.00403 % |
| CortexVol | +0.334 % | -0.0576 % |
| CerebralWhiteMatterVol | -0.112 % | -0.00797 % |
| SubCortGrayVol | +0.227 % | +0.0507 % |
| lhSurfaceHoles | +33.3 % | - |
| rhSurfaceHoles | +14.3 % | - |
| SurfaceHoles | +23.1 % | - |
| eTIV | -0.00126 % | +0 % |
| lh mean thickness | +30.5 um | -1.85 um |
| lh white surface's area | +0.341 % | +0.00672 % |
| rh mean thickness | -19.5 um | -0.13 um |
| rh white surface's area | -0.222 % | -0.09 % |
| aparc: parcels' thickness: median, largest | 0.03, 0.302 mm (rh entorhinal) | 0.0065, 0.063 mm (lh entorhinal) |
| aparc: parcels' area: median, largest | 1.17, 8.73 % (lh frontalpole) | 0.211, 5.59 % (lh entorhinal) |
| aparc: parcels' volume: median, largest | 1.38, 12.6 % (rh entorhinal) | 0.207, 3.03 % (rh isthmuscingulate) |
| aparc.a2009s: parcels' thickness: median, largest | 0.033, 0.303 mm (rh S_suborbital) | 0.008, 0.098 mm (lh G_cingul-Post-ventral) |
| aparc.a2009s: parcels' area: median, largest | 2.45, 36.1 % (rh S_suborbital) | 0.279, 4.26 % (rh S_pericallosal) |
| aparc.a2009s: parcels' volume: median, largest | 3, 46.2 % (rh Lat_Fis-ant-Vertical) | 0.333, 3.94 % (rh S_pericallosal) |
| aparc.DKTatlas: parcels' thickness: median, largest | 0.024, 0.346 mm (rh entorhinal) | 0.0065, 0.049 mm (rh isthmuscingulate) |
| aparc.DKTatlas: parcels' area: median, largest | 0.954, 5.39 % (rh entorhinal) | 0.182, 5.32 % (rh isthmuscingulate) |
| aparc.DKTatlas: parcels' volume: median, largest | 1.37, 18.5 % (rh entorhinal) | 0.177, 3.13 % (rh isthmuscingulate) |
| lh.orig: mean, 95 %, largest distance | 0.0758, 0.25, 2.47 mm | 0, 0, 0 mm |
| rh.orig: mean, 95 %, largest distance | 0.0712, 0.23, 2.16 mm | 0, 0, 0 mm |
| lh.white: mean, 95 %, largest distance | 0.0619, 0.193, 1.93 mm | 0.0369, 0.125, 2.55 mm |
| rh.white: mean, 95 %, largest distance | 0.0652, 0.202, 4.06 mm | 0.0359, 0.121, 3.59 mm |
| lh.pial: mean, 95 %, largest distance | 0.0887, 0.266, 4.58 mm | 0.0856, 0.272, 4.6 mm |
| rh.pial: mean, 95 %, largest distance | 0.0867, 0.262, 4.72 mm | 0.0869, 0.275, 3.96 mm |
| aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9788, 0.9704, 0.783 (label 62) | 0.9923, 0.9961, 0.951 (label 62) |
| ribbon.mgz: overlap (Dice) of all labels, median, lowest | 0.9800, 0.9790, 0.968 (label 42) | 0.9916, 0.9916, 0.987 (label 42) |
| wm.mgz: overlap (Dice) of all labels, median, lowest | 0.9936, 0.9936, 0.994 (label 1) | 0.9964, 0.9964, 0.996 (label 1) |
| aparc+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9693, 0.9473, 0.783 (label 62) | 0.9906, 0.9861, 0.951 (label 1006) |
| aparc.a2009s+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9554, 0.9136, 0.350 (label 11156) | 0.9896, 0.9832, 0.919 (label 12167) |
| wmparc.mgz: overlap (Dice) of all labels, median, lowest | 0.9572, 0.9469, 0.753 (label 4006) | 0.9893, 0.9887, 0.939 (label 4032) |

- The base is as far from FreeSurfer's as a single head is (below: `fix`), and for the same reasons: its first steps, the Talairach matrix of the clean room and N4's exactly rounded `exp`, `mri_ca_normalize`'s control points (FS-1461).
- `-long` starts from the base's surfaces and labels, FreeSurfer's here, so what the default moves has no time to grow: the white surfaces are 0.037 mm away on average, the median structure 0.18 %, the parcels'
  thickness 0.007 mm. FreeSurfer's own results for this person's two scans differ by 4.4 % and 0.081 mm (medians of the same measures).
- In the call of `mri_fuse_segmentations` no voxel of 16,777,216 has a weight of 0 for every time point (`docs/findings/freesurfer-longitudinal.md`, "Kept").

**Every step alone** (`corrections.py run --short`: each recorded step made again from the recording's own inputs by default, and once more with the corrections alone where the default moves
it; `talairach_avi` and `-long`'s twelve plain copies aside):

| | Steps | The default gives FreeSurfer's files | The corrections alone give them |
|---|---|---|---|
| the base | 191 | 180 | 186 |
| `-long` | 169 | 162 | 168 |

[The eighteen steps that move](results/ds000114-corrections.md). With the corrections alone: `mri_ca_normalize`'s control points (FS-1461; in the base), the two surfaces of `mris_fix_topology` without faces that cut
each other (FS-1756; in the base) and small islands of `mris_ca_label` (FS-1685; 1 to 10 vertices). The exact rounding adds N4's `exp` (21 to 35 voxels), and the last digits of `mrisp_paint` and
`mris_curvature_stats`. The programs of the longitudinal stream itself (`mri_robust_template`, `longmc`, `mri_fuse_segmentations`, `mri_ca_register` from the base's morph, the placements from the base's surfaces) give
FreeSurfer's files by default.

- The base's whole run is of relay 86's build, before FS-1756 was corrected (batch 175); its steps, and both runs of `-long`, are of today's.

### `fix`: what a user gets

How far the finished subject is from FreeSurfer's, and beside it FreeSurfer's own spread: its programs (larmorx's with `reproduce`, which
give its files) on the same head with 1 % of the voxels that are not 0 one unit up or down (ds000005: 54,401 of 5,898,240 voxels; ds000228: 41,811,
of which 41,768 change `orig/001.mgz`).

The default is the one of 2026-12-23: `mri_watershed`, `mris_fix_topology` and `mris_register` take the C library's functions, the other programs
the exactly rounded ones (`--rounding`, docs/architecture.md).

| | ds000005: larmorx's default | ds000005: FreeSurfer on the nudged T1w | ds000228: larmorx's default | ds000228: FreeSurfer on the nudged T1w |
|---|---|---|---|---|
| Structures of 200 mm3 and more, volume: median, largest | 1.36, 10.6 % (Left-Amygdala) | 1.61, 12.9 % (Right-choroid-plexus) | 1.02, 13.6 % (CC_Mid_Anterior) | 1.5, 15 % (Right-Inf-Lat-Vent) |
| BrainSegVol | -0.585 % | -0.665 % | +0.271 % | +0.142 % |
| CortexVol | -0.758 % | -1.1 % | -0.0125 % | +0.138 % |
| CerebralWhiteMatterVol | -0.645 % | -0.879 % | +0.772 % | +0.223 % |
| SubCortGrayVol | +0.362 % | -0.196 % | +0.689 % | +1.38 % |
| lhSurfaceHoles | -12.5 % | +0 | -15 % | +15 % |
| rhSurfaceHoles | -21.4 % | +7.14 % | -4 % | +0 |
| SurfaceHoles | -18.2 % | +4.55 % | -8.89 % | +6.67 % |
| eTIV | -0.00359 % | -0.00689 % | -0.00121 % | +0.0144 % |
| lh mean thickness | -19.4 um | -18.6 um | +12.3 um | +23.7 um |
| lh white surface's area | -0.176 % | -0.159 % | +0.913 % | +0.243 % |
| rh mean thickness | -15.6 um | -32.9 um | -29.2 um | -17.1 um |
| rh white surface's area | -0.446 % | -0.773 % | +1.12 % | +0.439 % |
| aparc: parcels' thickness: median, largest | 0.026, 0.184 mm (lh frontalpole) | 0.0295, 0.151 mm (lh frontalpole) | 0.025, 0.136 mm (rh inferiorparietal) | 0.0275, 0.23 mm (lh rostralanteriorcingulate) |
| aparc: parcels' area: median, largest | 1.06, 10.5 % (rh transversetemporal) | 1.5, 11.4 % (lh rostralanteriorcingulate) | 1.63, 7.33 % (rh entorhinal) | 1.61, 20.9 % (lh rostralanteriorcingulate) |
| aparc: parcels' volume: median, largest | 1.66, 16.3 % (rh entorhinal) | 2.38, 10.2 % (rh entorhinal) | 1.61, 22.2 % (rh entorhinal) | 1.79, 22.4 % (rh entorhinal) |
| aparc.a2009s: parcels' thickness: median, largest | 0.032, 0.321 mm (rh G_insular_short) | 0.034, 0.347 mm (rh G_insular_short) | 0.0275, 0.297 mm (rh G_pariet_inf-Angular) | 0.0355, 0.348 mm (rh G_subcallosal) |
| aparc.a2009s: parcels' area: median, largest | 2.43, 21 % (rh G_subcallosal) | 2.78, 25.8 % (lh S_occipital_ant) | 3.08, 41 % (lh S_orbital_lateral) | 2.95, 45.9 % (rh S_orbital_lateral) |
| aparc.a2009s: parcels' volume: median, largest | 3.05, 29.5 % (rh S_front_middle) | 3.06, 24.4 % (lh S_occipital_ant) | 3.47, 62.3 % (lh S_orbital_lateral) | 3.21, 63.1 % (rh S_orbital_lateral) |
| aparc.DKTatlas: parcels' thickness: median, largest | 0.0255, 0.132 mm (rh transversetemporal) | 0.0335, 0.104 mm (rh transversetemporal) | 0.02, 0.173 mm (rh inferiorparietal) | 0.022, 0.124 mm (rh inferiorparietal) |
| aparc.DKTatlas: parcels' area: median, largest | 1.02, 13.7 % (rh entorhinal) | 1.21, 9.8 % (rh entorhinal) | 1.4, 5.94 % (rh supramarginal) | 1.79, 8.67 % (rh parsorbitalis) |
| aparc.DKTatlas: parcels' volume: median, largest | 1.21, 15.9 % (rh entorhinal) | 1.53, 6.55 % (rh entorhinal) | 1.4, 15.1 % (rh entorhinal) | 1.69, 16.3 % (rh entorhinal) |
| lh.orig: mean, 95 %, largest distance | 0.0823, 0.288, 4.74 mm | 0.0902, 0.304, 4.82 mm | 0.0852, 0.298, 2.78 mm | 0.0866, 0.307, 3.16 mm |
| rh.orig: mean, 95 %, largest distance | 0.08, 0.282, 3.6 mm | 0.0966, 0.324, 4.88 mm | 0.122, 0.474, 5.03 mm | 0.106, 0.375, 4.88 mm |
| lh.white: mean, 95 %, largest distance | 0.0831, 0.246, 4.41 mm | 0.0902, 0.268, 4.22 mm | 0.0693, 0.233, 3.29 mm | 0.0678, 0.225, 3.26 mm |
| rh.white: mean, 95 %, largest distance | 0.0811, 0.242, 5.75 mm | 0.0982, 0.289, 5.04 mm | 0.0866, 0.304, 3.62 mm | 0.082, 0.277, 3.63 mm |
| lh.pial: mean, 95 %, largest distance | 0.103, 0.327, 3.24 mm | 0.114, 0.373, 3.39 mm | 0.107, 0.326, 4.78 mm | 0.109, 0.336, 4.74 mm |
| rh.pial: mean, 95 %, largest distance | 0.106, 0.328, 5.75 mm | 0.134, 0.428, 6.06 mm | 0.102, 0.313, 3.32 mm | 0.101, 0.308, 3.6 mm |
| aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9726, 0.9601, 0.667 (label 72) | 0.9678, 0.9396, 0.000 (label 72) | 0.9744, 0.9584, 0.800 (label 62) | 0.9749, 0.9700, 0.830 (label 31) |
| ribbon.mgz: overlap (Dice) of all labels, median, lowest | 0.9764, 0.9751, 0.963 (label 42) | 0.9743, 0.9736, 0.958 (label 42) | 0.9769, 0.9774, 0.970 (label 42) | 0.9773, 0.9779, 0.971 (label 42) |
| wm.mgz: overlap (Dice) of all labels, median, lowest | 0.9909, 0.9909, 0.991 (label 1) | 0.9907, 0.9907, 0.991 (label 1) | 0.9866, 0.9866, 0.987 (label 1) | 0.9872, 0.9872, 0.987 (label 1) |
| aparc+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9635, 0.9366, 0.667 (label 72) | 0.9591, 0.9326, 0.000 (label 72) | 0.9598, 0.9421, 0.689 (label 2006) | 0.9597, 0.9457, 0.631 (label 2006) |
| aparc.a2009s+aseg.mgz: overlap (Dice) of all labels, median, lowest | 0.9506, 0.9063, 0.667 (label 72) | 0.9467, 0.8994, 0.000 (label 72) | 0.9418, 0.9091, 0.672 (label 12152) | 0.9394, 0.9089, 0.731 (label 12163) |
| wmparc.mgz: overlap (Dice) of all labels, median, lowest | 0.9512, 0.9405, 0.667 (label 72) | 0.9470, 0.9371, 0.000 (label 72) | 0.9488, 0.9411, 0.689 (label 2006) | 0.9489, 0.9444, 0.631 (label 2006) |

**In plain words.** Run a head through FreeSurfer twice, the second time with one voxel in a hundred one intensity unit brighter or darker (far
less than the scanner's noise), and the two results differ: a surface by 0.07 to 0.13 mm on average, a middling structure by 1.5 %. larmorx's default
differs from FreeSurfer by about as much, no more: 0.07 to 0.11 mm and 1.0 to 1.4 %. recon-all is a chain of 193 steps, each of which reads what the
one before wrote, and several of them search for the best of many near-equal answers; any difference at the start, however small, grows along the
chain to this size and then stays there.

- **On both heads the two distances are of one size.** ds000005: the white and pial surfaces 0.081 to 0.106 mm on average against FreeSurfer's own 0.090
  to 0.134, the labels nearer in all six volumes (their overlap), the median structure 1.4 % against 1.6. ds000228: 0.069 to 0.107 mm against
  0.068 to 0.109, the overlap of all labels within 0.0025 in each volume, the median structure 1.0 % against 1.5. Larger than the nudge's are the white matter's volume and the
  white surfaces' areas of ds000228 (+0.8 %, +0.9 and +1.1 % against +0.2, +0.2 and +0.4) and the holes before the topology's correction on both.
- Each head has one draw of the spread, so the columns show the size of the two, not that they are equal.
- The default of before 2026-12-23, with the exactly rounded functions in every program, was as far away (0.077 to 0.105 mm on ds000005): which functions
  three later programs take does not shorten a distance that is made before them.
- **Nothing of FreeSurfer's programs** (ds000005: larmorx's own `recon-all`, every program larmorx's, its clean room of `talairach_avi`; FreeSurfer's atlases
  its only files): status 0, and the finished subject is the default's of the table in 161 of the 164 numbers compared; the other three are the
  head's estimated size (eTIV, 0.00015 % apart) and its two ratios, from the clean room's Talairach matrix.

**Which corrections move a head** (`corrections.py`; ds000005). Each of the 190 steps made again from FreeSurfer's own inputs:

- With larmorx's corrections alone (`--rounding original`: the C library's functions everywhere) **187 of 190 steps give FreeSurfer's files**. Two corrections
  move the other three: **FS-1461**, `mri_ca_normalize`'s control points (164 of them; `norm.mgz` differs in 0.36 % of the voxels, by at most 2 units of
  255), and **FS-1685**, `mris_ca_label`'s small islands (4 of 121,436 vertices of two of the six parcellations). Everything after step 14 reads
  `norm.mgz` or what was made of it, so FS-1461 alone moves the whole head.
- The exact rounding, which most programs have by default, moves six more: `mri_nu_correct.mni` twice (103 of 16,777,216 voxels, by 1 or 2 units of 255, `exp` in
  its bias correction), `mrisp_paint` and `mris_curvature_stats` on both hemispheres (the last digits of their values). In a whole run the first of them comes
  before FS-1461, at step 5.
- `mri_ca_register`, left out here for its 40 minutes, gives FreeSurfer's files with the default on all six heads
  ([its record](../../../docs/validation/freesurfer-mri-ca-register.md)). The other corrections that the notices name change no file of this head.
- **FS-1756** (since 2026-12-24, after this table): `mris_fix_topology` takes the faces that cut each other out of the file it writes. It changes that step's file on every
  head; alone, it moves a finished head's surfaces by 0.03 to 0.08 mm, and leaves none of the crossings that FreeSurfer's finished left surfaces of
  ds002422 have (three heads from step 24: [the numbers](../../../docs/findings/freesurfer-mris-fix-topology.md), section 10). The columns of `fix` above were
  made before it.
- [The nine steps](results/ds000005-corrections.md). The steps of the two whole runs: [ds000005](results/ds000005-fix.md),
  [ds000228](results/ds000228-fix.md).

- Two earlier nudged runs were void, by mistakes of `nudge.py`: the first image had come out unchanged, the second had lost the scale its
  numbers are stored with. It now reads its file again and compares the values a program gets with the given image's.
