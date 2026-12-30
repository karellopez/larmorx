# `antsRegistration` with any program, beside ANTs' own spread

An **open** tool: it holds nothing of ANTs' source, runs ANTs 2.6.5 as a black box, and compares what programs give. The rules it serves are in `specs/antsRegistration.md`, section 7.

- `compare.py`: fMRIPrep's recorded calls of antsRegistration (the normalisation and the brain extraction of four heads, the BOLD mask's, the field map's, the two of the distortion without a field map) run by ANTs or by a program you name, and the table of how far the results lie from ANTs' runs and those from each other.
- `command_line.py`: fifty short calls on made images: exit status, messages, files.

        export PYTHONPATH=<checkout>/python:<checkout>/validation/src
        B="scripts/orchestration/boxed.sh 12 python -P validation/investigations/ants-registration-compare/compare.py"
        $B cases
        $B run norm-ds000228 --tag ants-t4-s1                                   # ANTs, 4 threads, fMRIPrep's seed
        $B run norm-ds000228 --tag mine --threads 4 --program 'larmorx --n-threads {threads} --implementation clean-room ants antsRegistration'
        $B table norm-ds000228 --candidate mine
        WORK=<a scratch folder> scripts/orchestration/boxed.sh 4 python -P validation/investigations/ants-registration-compare/command_line.py --verbose --candidate '...'

**Where the runs lie:** `<workspace>/oracles/inputs/ants-registration-compare/<case>/<tag>/` (the program's files, `log.txt`, `run.json`, the measures). ANTs' runs, made once and kept: `ants-t<threads>-s<seed>` (seed 1 stands for fMRIPrep's 50495) and `ants-t4-p1` (the moving image changed by at most half a unit of its last digit).
Runs above one thread are never served from the oracle cache (ANTs varies there), so they are kept here instead.

**What is measured:** where points of the brain (every 3 mm) go, both ways, in mm; how well the forward and the backward map undo each other; folded voxels and the spread of the volume change; the local correlation of fMRIPrep's own T1w with the template (windows of nine voxels); the overlap of its brain and tissues with the template's, and between two results;
for the linear calls the call's own metric on every voxel at the result, evaluated by ANTs.
