# The clean room of recon-all beside FreeSurfer's: whole heads

recon-all is a script: what it does by itself is to choose steps, give each its command line, folder and files, and keep records. **That work** is compared
by a suite, `python -m larmorx_validation parity freesurfer-recon-all-clean-room`, with the package `larmorx_validation.recon_all`: FreeSurfer's
official 8.2.0 script and larmorx's, both over small stand-ins in the place of every program, a whole run in seconds. The script's text is never read, nor
the copies of it in a subject's `scripts`.

```
python -m larmorx_validation.parity.freesurfer_recon_all "done -s sub -no-v8 -autorecon3 -hemi lh"     # one call (the scene, then recon-all's words)
python -m larmorx_validation.recon_all.draw <stand-in> <larmorx's recon-all, one program> --seed 1 --count 200 [--long]
```

Every such run has a folder and a `/tmp` of its own (bubblewrap): the official script's `-onlyversions` takes `/tmp` itself for the subject (FS-1815; found
on 2026-12-29, when `/tmp/mri`, `/tmp/surf`, ... changed what another test saw). And each has a memory limit of its own: a flag may start a real program that
has no stand-in (`-subfields` started the real segmentation scripts once; they have stand-ins since).

**Here** are the tools for real heads:

| File | What it does |
|---|---|
| `chain.py` | Two finished subjects compared: which files each has, how far the volumes, surfaces, labels and tables lie apart; `--against` a third for FreeSurfer's own spread. |
| `peak.py` | The most memory a whole run holds, all its processes together, seen from outside. |
| `heads.py` | The tables of `chain.py --out` of several heads as one, a line for each. |
| `moved.py` | An image with a hundredth of its voxels one unit up or down: what a method makes of it beside what it makes of the image is its own spread on that head. |
| `traces.py`, `traced_program.sh` | Every file that a program of a whole run opened, asked for, wrote, moved or removed (strace), held against the table of files that says what may run side by side. |
| `schedule.py` | The plan of a run (`LARMORX_RECON_ALL_PLAN=<file>`): what ran when, on how many threads. |
| `without_freesurfer.sh`, `fill_cache.py` | A whole head with every FreeSurfer of the computer hidden, on a data cache filled by copies. |

## Side by side

`crates/larmorx-fs-recon/src/files.rs` says for every program of the steps what it reads and writes; `engine.rs` runs a command when what it needs is there. Three
checks hold that up:

1. **The table against the programs** (`traces.py`). A folder with `traced_program.sh` under every program's name takes the place of larmorx's workers
   (`LARMORX_RECON_ALL_PROGRAMS=<folder>`, with `LX=<larmorx>` and `TRACES=<folder for the traces>`), and the run writes its plan:

   ```
   LARMORX_RECON_ALL_PLAN=<plan.tsv> larmorx --implementation clean-room freesurfer recon-all -s <subject> -i <image> -all -no-v8 -openmp 4
   python -P traces.py <folder of the traces> --subject <the subject's folder> --plan <plan.tsv>
   ```

   On 2026-12-29: a new head (201 calls), a finished head worked again (186), a T2w image (139), a base (190) and a time point's longitudinal stream (170).
   What the first runs showed is in the table now: `rca-surfreg` looks for the curvature of an earlier run, `mri_ca_register` writes two small volumes.
2. **The run against itself, one command after the other** (`python -m larmorx_validation.recon_all.together <larmorx's recon-all>`): the suite's calls and drawn
   ones over stand-ins that take a time of their own, so that they end in another order than they began. The same status, texts, log, calls and files; a run that
   fails ends at the same place with the same record. On 2026-12-29 all 277 kept calls in both modes and 327 of 330 drawn
   ones; in the other three a stand-in's failure is counted in the order of time (`@fail=<program>@1`), so another hemisphere's program failed.
3. **Whole heads**: every file on 4 and on 8 threads holds what the steps give one after the other (three logs with times apart).

## How far is near?

A surface is measured from its points to the nearest place ON the other surface (`to_surface` in `chain.py`, checked against every triangle). Until 2026-12-29
the nearest POINT was taken, which adds the spacing of the points: 0.32 mm for a white surface that lies 0.09 mm away.

Nine heads from their images alone, default mode, beside FreeSurfer's recorded runs (2027-01-01, commit 6781be03e, in which `mri_ca_register` goes its quick
way; before it most heads lay as far away within a few hundredths of a millimetre, `sub-CTS203` 0.1 mm farther: this file's history):

| Head | `aseg`: voxels that differ, % | Dice, mean | White surface, mm (left / right) | 95 % | Outer surface, mm | 95 % | Thickness by region, mean difference, mm | bias, mm | r | Volumes in `aseg.stats`, median, % |
|---|---|---|---|---|---|---|---|---|---|---|
| ds000005 sub-01 | 0.25 | 0.903 | 0.083 / 0.084 | 0.24 / 0.24 | 0.105 / 0.103 | 0.33 / 0.32 | 0.035 / 0.022 | -0.027 / +0.003 | 0.9952 | 1.12 |
| ds000114 sub-01, test | 0.25 | 0.875 | 0.083 / 0.084 | 0.26 / 0.26 | 0.096 / 0.095 | 0.29 / 0.30 | 0.032 / 0.033 | -0.018 / +0.009 | 0.9939 | 2.95 |
| ds000114 sub-01, retest | 0.22 | 0.924 | 0.076 / 0.087 | 0.23 / 0.26 | 0.093 / 0.112 | 0.28 / 0.33 | 0.036 / 0.043 | +0.019 / +0.017 | 0.9920 | 1.52 |
| ds000228 sub-pixar008 (3.5 years) | 0.21 | 0.944 | 0.064 / 0.084 | 0.21 / 0.29 | 0.097 / 0.098 | 0.30 / 0.30 | 0.027 / 0.041 | -0.007 / +0.012 | 0.9927 | 1.72 |
| ds000256 sub-CTS203 (with a T2w image) | 0.88 | 0.901 | 0.403 / 0.430 | 1.74 / 1.99 | 0.398 / 0.428 | 1.63 / 1.73 | 0.099 / 0.126 | +0.052 / -0.053 | 0.8076 | 2.44 |
| ds002422 sub-02 | 0.38 | 0.917 | 0.141 / 0.148 | 0.47 / 0.49 | 0.116 / 0.124 | 0.42 / 0.44 | 0.046 / 0.056 | +0.008 / +0.043 | 0.9884 | 2.11 |
| ds004173 sub-603309 | 0.58 | 0.912 | 0.214 / 0.246 | 0.67 / 0.80 | 0.210 / 0.230 | 0.73 / 0.81 | 0.054 / 0.065 | +0.008 / +0.044 | 0.9775 | 1.93 |
| ds005003 sub-RS001 | 0.37 | 0.921 | 0.105 / 0.079 | 0.31 / 0.25 | 0.131 / 0.086 | 0.39 / 0.27 | 0.039 / 0.022 | -0.013 / -0.012 | 0.9939 | 1.42 |
| ds005454 sub-16 | 0.30 | 0.926 | 0.116 / 0.157 | 0.46 / 0.82 | 0.164 / 0.219 | 0.73 / 1.17 | 0.047 / 0.144 | -0.012 / +0.026 | 0.9060 | 2.18 |
| ds000114, base | 0.34 | 0.875 | 0.142 / 0.139 | 0.34 / 0.34 | 0.150 / 0.144 | 0.37 / 0.35 | 0.043 / 0.049 | +0.031 / +0.002 | 0.9861 | 1.73 |
| ds000114, test, longitudinal | 0.39 | 0.882 | 0.151 / 0.146 | 0.39 / 0.36 | 0.163 / 0.162 | 0.42 / 0.42 | 0.034 / 0.061 | +0.030 / -0.030 | 0.9838 | 1.60 |
| **FreeSurfer against itself, ds000005** | 0.26 | 0.891 | 0.088 / 0.089 | 0.26 / 0.27 | 0.103 / 0.108 | 0.35 / 0.34 | 0.027 / 0.030 | -0.001 / -0.008 | 0.9952 | 1.47 |
| larmorx against itself, ds000005-sub-01 | 0.29 | 0.903 | 0.089 / 0.094 | 0.26 / 0.28 | 0.111 / 0.125 | 0.35 / 0.38 | 0.043 / 0.054 | -0.016 / -0.047 | 0.9897 | 1.73 |
| larmorx against itself, ds000256-sub-CTS203 | 0.87 | 0.871 | 0.329 / 0.360 | 1.31 / 1.45 | 0.380 / 0.383 | 1.43 / 1.42 | 0.099 / 0.117 | -0.035 / -0.028 | 0.8488 | 2.49 |
| larmorx against itself, ds004173-sub-603309 | 0.56 | 0.903 | 0.212 / 0.204 | 0.72 / 0.70 | 0.207 / 0.208 | 0.72 / 0.72 | 0.059 / 0.051 | +0.021 / -0.018 | 0.9809 | 2.17 |
| larmorx against itself, ds005454-sub-16 | 0.46 | 0.908 | 0.294 / 0.197 | 1.46 / 1.03 | 0.362 / 0.276 | 2.17 / 1.59 | 0.032 / 0.166 | -0.006 / -0.030 | 0.8884 | 2.81 |

The last lines are the yardstick: FreeSurfer's own run on `ds000005` with a hundredth of the image's voxels one unit up or down, and larmorx's on four heads moved in
the same way, beside larmorx's on the image itself. Three heads lie farther from FreeSurfer's than the others: a child who moved (`sub-CTS203`), a person who moved
(`sub-603309`) and a head whose right side is hard to segment (`sub-16`). On these a change of one unit in a hundredth of the voxels moves larmorx's own surfaces almost
as much or more: it is the image that leaves the answer open. FreeSurfer's own spread on them is not measured (some hours each).

## With `reproduce`: FreeSurfer's heads

The same nine heads with `--upstream-defects reproduce`, each from its image alone on its own files (2027-01-01, commit 6781be03e): **every volume, surface, map of values,
annotation and label holds FreeSurfer's numbers**, on all nine. `chain.py` compares 209 files a head (213 with the T2w image): `mri/*.mgz`, the surfaces and
maps of `surf/`, the annotations and labels, the tables of `stats/`; not the transforms and the logs. In 14 of the tables one value is another (in `aseg.stats` with its two ratios): the
estimated intracranial volume, which comes from larmorx's own Talairach step (1,269,064 in place of 1,269,109 mm³ on `ds000005`). 7 to 17 minutes a head on four threads, six
heads at once. `heads.json` holds all of these numbers, for the evidence page; it is made by

```
python -P heads.py <name>=<near.json> ... --spread <name>=<file> --own <name>=<file> ... --reproduce <name>=<file> ... --json heads.json
```

## Other images

Whole heads by default on four threads, 2026-12-30 (a machine busy with other work: first estimates), exit status 0 each. FreeSurfer has no recorded run of these.

| Head | Call | Time | Memory of all processes | What it shows |
|---|---|---|---|---|
| ds003592 sub-280 | `-FLAIR <image> -FLAIRpial` | 4 min 16 s | 2.1 GiB | a second image; two outer surfaces are placed on it at once |
| ds005752 sub-ON01016 | `-cw256` | 3 min 36 s | 1.0 GiB | a field of view of 269 mm |
| ds006736 sub-004 | `-hires` | 5 min 17 s | 1.5 GiB | voxels of 0.8 mm kept: 320 a side |

**The second image beside FreeSurfer's.** On copies of the first head without what came from the FLAIR image, the official `recon-all -FLAIR <image> -FLAIRpial` and
larmorx's: the registration, the three volumes and the left outer surface hold the same numbers to the last bit, by default and with `reproduce`. The right one is not
compared: FreeSurfer's run ended at its time limit of 90 minutes while it placed it. FreeSurfer placed the left one in 54 minutes (1.9 GB), larmorx in 42 s (1.2 GB) beside the
right one, on a machine busy with other work.

**The queue and the restart for real**: a stand-in `sbatch` that runs the job's text (a motion correction and a Talairach transform from a file with a blank in
its name), and `-calabel -restart <file>` followed by a second call that begins from the file: the segmentation and its table are those of the whole run.

**Left out on purpose** by larmorx's recon-all: FreeSurfer 8's own stream and its networks, and `-mail` (each refused, or without its
effect, with a message), the lines of `program versions used` in the log (larmorx's programs are not FreeSurfer's builds: its own version and the names of
its programs stand there), `recon-all.local-copy`, the
folders that `-onlyversions` makes in `/tmp`. **Open:** `-csurfdir <installation>` takes that installation for everything, in both modes (FS-1816).

## A file of expert options with a line for every program

`expert.txt` holds an option for each program of the classic stream that knows one. It was given to a whole head with a FLAIR image (ds003592, 2026-12-30):

    larmorx --implementation clean-room freesurfer recon-all -s sub -i <T1w> -FLAIR <FLAIR> -FLAIRpial -all -jacobian_dist0 -no-v8 -openmp 4 -expert expert.txt

Every program got its words and took them (a word after `CortexLabelHA` is the name of the entorhinal segmentation; the line in the first run was wrong and the
run went on from there). `mris_topo_fixer`, which runs after a failed correction or with `-use-new-fixer`, was run on another head (ds005040), as `mri_pretess -nocorners`
leaves a surface that it refuses; `rca-long-tp-init`, `longmc` and `rca-base-init` on ds000114. The registration of the surfaces is the step that ended every
such run before (FS-1834, FS-2458); its test is `tests/parity/test_freesurfer_recon_all.py`.
