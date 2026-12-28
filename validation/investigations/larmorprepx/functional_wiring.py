# SPDX-License-Identifier: Apache-2.0
"""Two things fMRIPrep's functional workflow does unseen, shown with its own functions (PIPE-103 and
PIPE-104).

    apptainer exec --cleanenv --contain -B FOLDER:/export -B .:/code fmriprep-25.2.6.sif python /code/functional_wiring.py

- PIPE-103: a workflow for one run with a field map is built with ``--fallback-total-readout-time 0.05``: the
  nodes that look for the readout time are listed with the fallback each was given.
- PIPE-104: a run of two echoes as fMRIPrep's data collection returns it, how many workflows that makes, and the
  name of the file each writes.
"""

import json
import tempfile
from pathlib import Path


def dataset(folder: Path) -> Path:
    import nibabel as nb
    import numpy as np

    func = folder / "sub-01" / "func"
    func.mkdir(parents=True)
    (folder / "dataset_description.json").write_text('{"Name": "t", "BIDSVersion": "1.8.0"}')
    image = nb.Nifti1Image(np.zeros((8, 8, 6, 12), np.int16), np.diag([3, 3, 3, 1]))
    for name, more in (
        ("task-one_bold", {}),
        ("task-two_echo-1_bold", {"EchoTime": 0.013}),
        ("task-two_echo-2_bold", {"EchoTime": 0.03}),
    ):
        nb.save(image, func / f"sub-01_{name}.nii.gz")
        about = {"RepetitionTime": 2.0, "PhaseEncodingDirection": "j-", "TaskName": "t", **more}
        (func / f"sub-01_{name}.json").write_text(json.dumps(about))
    return folder


def main() -> None:
    from fmriprep import config
    from fmriprep.interfaces import DerivativesDataSink
    from fmriprep.utils.bids import dismiss_echo
    from fmriprep.workflows.bold.base import init_bold_wf
    from fmriprep.workflows.tests import mock_config
    from niworkflows.utils.bids import collect_data
    from niworkflows.utils.connections import listify

    root = dataset(Path(tempfile.mkdtemp()))
    with mock_config(bids_dir=root):
        config.workflow.run_reconall = False
        config.workflow.bold2anat_init = "t1w"
        config.workflow.cifti_output = False
        config.workflow.fallback_total_readout_time = 0.05
        one = str(root / "sub-01/func/sub-01_task-one_bold.nii.gz")
        wf = init_bold_wf(bold_series=[one], fieldmap_id="auto_00000")
        print("PIPE-103: the fallback readout time each part was given (asked for: 0.05)")
        for name in wf.list_node_names():
            if name.endswith("distortion_params"):
                print(f"  {name}: {wf.get_node(name).inputs.fallback}")
        found = collect_data(config.execution.layout, "01", bids_filters=None)[0]["bold"]
        two = [run for run in found if "task-two" in str(run)]
        print(f"PIPE-104: a run of two echoes gives {len(two)} workflows:")
        for run in two:
            series = listify(run)
            sink = DerivativesDataSink(
                in_file=series[0], source_file=series[0], base_directory=tempfile.mkdtemp(),
                desc="preproc", compress=True, dismiss_entities=dismiss_echo(),
            )  # fmt: skip
            written = Path(sink.run().outputs.out_file).name
            print(f"  {Path(series[0]).name} ({len(series)} echo): {written}")


if __name__ == "__main__":
    main()
