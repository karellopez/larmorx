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

