# `recon-all` inside larmorprepx: what fMRIPrep asks of it, and FreeSurfer 8.2.0's answer on record

fMRIPrep 25.2.6 reconstructs the cortex with FreeSurfer 7.3.2; larmorx's programs are FreeSurfer 8.2.0's. To tell what larmorprepx adds from what
FreeSurfer changed between the two, FreeSurfer 8.2.0 itself is run here as fMRIPrep runs it: the same T1w references, the same brain masks, the same
calls (`docs/larmorprepx/design.md`, "How it will be judged").

| File | What it does |
|---|---|
| `record.sh <freesurfer home> <licence> <T1w reference> <its brain> <subject> <out> <threads> <python>` | one participant: `recon-all -no-v8` in fMRIPrep's nine calls, the mask injected after the first; every step recorded by the recorder of [`../freesurfer-oracle`](../freesurfer-oracle/README.md), whose README says what a recording holds |
| `queue.sh <workspace> <licence> <threads> [<run> ...]` | the three recorded runs of fMRIPrep with surfaces, one after the other, into `<workspace>/oracles/freesurfer-8.2.0/fmriprep-inputs/<run>/` |
| `inject_mask.py` | the injection: niworkflows' own `inject_skullstripped` (1.15.3; with it the recorded `brainmask.mgz` of the three runs comes out voxel for voxel from their recorded `T1.mgz`) |

```
scripts/orchestration/boxed.sh 6 nice -n 10 validation/investigations/larmorprepx-recon-all/queue.sh <workspace> <licence file> 4
```

About three hours a participant on 4 threads. The recordings stay private, as every other.
