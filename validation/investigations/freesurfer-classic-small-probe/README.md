# The classic stream's small programs on drawn calls (open probe)

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs, never reads
them. `compare.py --program <name>` compares a candidate with FreeSurfer 8.2.0's `talairach_afd`,
`mri_matrix_multiply` or `extract_talairach_avi_QA.awk` on calls and files drawn at random (transforms near and far
from the training set, matrices in every text format, numbers in every form C reads, made logs); the behaviour is
`specs/freesurfer-classic-small.md`'s. The same draws serve random testing (`docs/validation/difftest.md`,
"FreeSurfer's programs": `freesurfer-talairach-afd`, `freesurfer-mri-matrix-multiply`, `freesurfer-avi-qa`).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
scripts/orchestration/boxed.sh 3 python -P validation/investigations/freesurfer-classic-small-probe/compare.py \
    --program mri_matrix_multiply --random 100 \
    --candidate '<larmorx-freesurfer> --n-threads 1 --upstream-defects {mode} freesurfer mri_matrix_multiply'
```

A matrix in an MNI file has no fourth row, and FreeSurfer inverts it with whatever stands there: the message about a
matrix that cannot be inverted then prints a name from memory (FS-1676), so such a case may differ with
`reproduce`; random testing counts it as *undefined*.
