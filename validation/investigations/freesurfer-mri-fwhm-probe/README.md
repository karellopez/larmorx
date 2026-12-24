# freesurfer-mri-fwhm-probe: `mri_fwhm` as a black box (open)

An **open probe** for `mri_fwhm`'s clean room (`specs/mri_fwhm.md`): FreeSurfer 8.2.0's official program and a candidate on the
same calls, their statuses, streams and files compared (`larmorx_validation.freesurfer.blackbox`). It holds no FreeSurfer code.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/freesurfer-mri-fwhm-probe/compare.py \
        --candidate '<program> --upstream-defects {mode} freesurfer mri_fwhm' [--random 200] [--seed 1] [--no-big]

The inputs, the cases and what is masked are in the script's first lines. Three cases compare the exit status only with `reproduce`
(the official program reads or writes memory there: `median-2`, `median-short`, `text-x`). The `big` cases need larmorx-testdata's
`ds000005` (its first functional run, 40 volumes). The official program is never given `--gdiag`.

Observed (2026-12-23, the replica): 152 calls of its own and some 1,000 drawn at random (seeds 100, 1000, 2000, 5000), all the
same with `reproduce`; by default the same, or different with a notice.
