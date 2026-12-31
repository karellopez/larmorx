# `N4BiasFieldCorrection`, `Atropos` and `antsAI` with any program, beside ANTs' own spread

An **open** tool: it holds nothing of ANTs' source, runs ANTs 2.6.5 as a black box, and compares what programs give. The rules it serves are in section 7 of `specs/N4BiasFieldCorrection.md`, `specs/Atropos.md` and `specs/antsAI.md`.

- `compare.py`: fMRIPrep's recorded calls on four heads (N4's first and last correction of the head, the functional reference's, two field maps' magnitudes; Atropos; antsAI for the brain extraction and for the functional reference), run by ANTs or by a program you name, and the table of how far the results lie from ANTs' runs and those from each other.
- `command_line.py PROGRAM`: some thirty short calls of each program on made images: exit status, messages, files.

        export PYTHONPATH=<checkout>/python:<checkout>/validation/src
        B="scripts/orchestration/boxed.sh 12 python -P validation/investigations/ants-head-compare/compare.py"
        $B cases
        $B run n4-final-ds000228 --tag mine --program 'larmorx --n-threads {threads} --implementation clean-room ants {program}'
        $B table n4-final-ds000228 --candidate mine
        WORK=<a scratch folder> scripts/orchestration/boxed.sh 4 python -P validation/investigations/ants-head-compare/command_line.py N4BiasFieldCorrection --verbose --candidate '...'

A kind in place of a case (`n4-first`, `atropos`, `ai-head`) means its four heads. **Where the runs lie:** `<workspace>/oracles/inputs/ants-head-compare/<case>/<tag>/`. ANTs' runs, made once and kept: `ants-t<threads>`, `ants-p1` (the image changed in its last digit), for antsAI `ants-s<seed>`, for Atropos `ants-c1` (its clock's seed).

**N4 gets a mask of the voxels above 0** besides the recorded words (`--as-recorded` leaves it out): larmorx leaves voxels without a logarithm out of the fit by default (the register's ANTS-40), and with that mask ANTs does too, so that its result is a yardstick.
