# The model behind `specs/Atropos.md`

**Closed to the implementer of ANTs' clean rooms** (the audit's rule R20): written by the spec writer, who has read ANTs' and ITK's source. `model.py` is section 4 of the specification as a few lines of numpy, laid beside ANTs 2.6.5; what it showed stands in the specification's section 9.

        export PYTHONPATH=<checkout>/python:<checkout>/validation/src LARMORX_WORKSPACE=<workspace>
        scripts/orchestration/boxed.sh 6 python -P validation/investigations/ants-atropos-spec-check/model.py small
        scripts/orchestration/boxed.sh 12 python -P validation/investigations/ants-atropos-spec-check/model.py real atropos-ds000228   # beside the kept runs of ants-head-compare
