# freesurfer-dicom-series-probe: FreeSurfer's programs on DICOM series as black boxes (open)

An **open probe** for the clean rooms of `mri_convert` and `mri_info` (`specs/freesurfer-dicom-series.md`): FreeSurfer 8.2.0's official programs and a
candidate on the same small DICOM series, their statuses, streams and files compared (`larmorx_validation.freesurfer.blackbox`). It holds no FreeSurfer code.

    scripts/orchestration/boxed.sh 12 python -P validation/investigations/freesurfer-dicom-series-probe/compare.py [--program mri_info] \
        --candidate '<program> --upstream-defects {mode} freesurfer mri_convert' [--random 200] [--seed 1]

Each case makes its series itself, from a seed, with `validation/investigations/dcm2niix/made_series.py` (one to three series of any maker in one folder: tilted
gantries, uneven or missing slices, scales that differ from file to file, mosaics, diffusion, contradictions, a few damaged bytes). `mri_convert` is given a list of
the files, or one file, because FreeSurfer takes a folder's files in the order the disk lists them. What is masked is in the script's first lines.

- Where a signal ends the official program, only the exit status counts: what it had printed and not yet sent is lost.
- About one call in a hundred gives what the official program's memory held (a damaged file, a header without its numbers): `DIFFERS` here, *undefined* in random testing, by the
  notice (`larmorx_validation.difftest.runner.UNDEFINED_DEFECTS`).

Random testing runs it as `freesurfer-mri-convert-dicom` and `freesurfer-mri-info-dicom` (`docs/validation/difftest.md`, "FreeSurfer's programs"): some 12 calls a second at two jobs.
