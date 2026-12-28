# `recon-all` inside larmorprepx: beside fMRIPrep's reconstructions, and FreeSurfer 8.2.0's own of the same images

fMRIPrep 25.2.6 reconstructs the cortex with FreeSurfer 7.3.2; larmorx's programs are FreeSurfer 8.2.0's. To tell what larmorprepx adds from what
FreeSurfer changed between the two, FreeSurfer 8.2.0 itself is run here as fMRIPrep runs it: the same T1w references, the same brain masks, the same
calls (`docs/larmorprepx/design.md`; the results: `docs/larmorprepx/comparison.md`, "The reconstruction itself").

| File | What it does |
|---|---|
| `record.sh <freesurfer home> <licence> <T1w reference> <its brain> <subject> <out> <threads> <python>` | one participant: `recon-all -no-v8` in fMRIPrep's nine calls, the mask injected after the first; every step recorded by the recorder of [`../freesurfer-oracle`](../freesurfer-oracle/README.md), whose README says what a recording holds |
| `queue.sh <workspace> <licence> <threads> [<run> ...]` | the three recorded runs of fMRIPrep with surfaces, one after the other, into `<workspace>/oracles/freesurfer-8.2.0/fmriprep-inputs/<run>/` |
| `inject_mask.py` | the injection: niworkflows' own `inject_skullstripped` (1.15.3; with it the recorded `brainmask.mgz` of the three runs comes out voxel for voxel from their recorded `T1.mgz`) |
| `reconstruct.py <workspace> <run> <work>` | larmorprepx's reconstruction (`reconall.reconstruct`) from what fMRIPrep gave its own |
| `compare_heads.py <reference> <other> --average <fsaverage>` | two reconstructions by what is in them: voxels, labels, surfaces, maps and parcels, tables; `heads.json` holds the numbers of the page |
| `same_folder.py <reference> <other>` | the same two folders file by file, what FreeSurfer writes about time, computer and folders left out |
| `t2pial_check.py <workspace> <rebuilt step>` | the call that places the outer surface by a T2w image, on a recorded head, against FreeSurfer's |
| `interrupted.py <finished> <work> --keep 4 --stops 8 -- <reconstruct.py ...>` | a reconstruction that is killed again and again; then `same_folder.py` |

```
scripts/orchestration/boxed.sh 6 nice -n 10 validation/investigations/larmorprepx-recon-all/queue.sh <workspace> <licence file> 4
export FREESURFER_HOME=<FreeSurfer 8.2.0> LARMORX_FREESURFER_BIN=<larmorx-freesurfer>        # larmorx on the PATH
scripts/orchestration/boxed.sh 6 python -P validation/investigations/larmorprepx-recon-all/reconstruct.py <workspace> ds000005-sub-01 <a short folder> --threads 2
```

FreeSurfer takes 1.7 to 3 hours a participant on 4 threads, larmorx's replica 40 to 50 minutes on 2. Keep the working folder's name short: with `--upstream-defects reproduce` the programs end on file names of 215 bytes, as FreeSurfer's do. The recordings stay private, as every other.
