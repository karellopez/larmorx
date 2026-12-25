# The robust programs as black boxes: the sentences no list of calls would show

`facts.py` asks FreeSurfer 8.2.0's official `mri_robust_register` and `mri_robust_template` on small made heads whether 37
sentences of their specifications hold (`specs/freesurfer-robust.md`, `specs/mri_robust_register.md`,
`specs/mri_robust_template.md`): what an option does not do, where a count begins again, which image gives a type or a place,
which calls never end. It holds no FreeSurfer code and is open to FreeSurfer clean-room implementers; a clean room checks its
own program with calls of its own and may take these.

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-robust-probe/facts.py [--endless]

- One line a sentence: `holds`, or `WRONG` with what was met. Exit status 0 when all hold. About 3 minutes the first time (the
  runs go through the oracle-output cache), 2 minutes with `--endless` after that: three calls that never end, each stopped after
  30 seconds.
- No call holds `--debug` (an official program never gets a debugging option). Never give `mri_robust_template --inittp` a number far beyond
  the inputs: it prints memory without end.
- **(observed)** 2026-12-25: 37 hold.
