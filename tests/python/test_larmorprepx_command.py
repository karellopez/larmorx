# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's command and what it reads of a dataset, without images: the words, the messages, the
participants. The command on a made-up head is in test_larmorprepx_anatomy.py."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

import larmorx as lx
from larmorx import _fetch
from larmorx.pipelines.larmorprepx import cli, participants, run
from larmorx.pipelines.larmorprepx.estimators import fmriprep_layout
from larmorx.pipelines.larmorprepx.functional import Options
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Versions
from larmorx.pipelines.larmorprepx.templates import Space, TemplateError, parse_spaces, templates_of


def _dataset(folder: Path, *names: str) -> Path:
    """A dataset of empty images."""
    folder.mkdir(parents=True, exist_ok=True)
    about = {
        "Name": "made up",
        "BIDSVersion": "1.9.0",
        "DatasetDOI": "doi:10.1/x",
        "License": "CC0",
    }
    (folder / "dataset_description.json").write_text(json.dumps(about))
    for name in names:
        path = folder / f"{name}.nii.gz"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"")
    return folder


def _templates(folder: Path) -> Path:
    for name in (
        "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-01_T1w",
        "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-01_desc-brain_mask",
        "tpl-MNIPediatricAsym/cohort-1/tpl-MNIPediatricAsym_cohort-1_res-1_T1w",
        "tpl-MNIPediatricAsym/cohort-2/tpl-MNIPediatricAsym_cohort-2_res-1_T1w",
    ):
        path = folder / f"{name}.nii.gz"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"x")
    return folder


# -- the participants ----------------------------------------------------------------------------


def _names(group: participants.Group, kind: str = "t1w") -> list[str]:
    return [p.name.removesuffix(".nii.gz") for p in group.images[kind]]


def test_one_group_a_participant_or_a_session(tmp_path):
    data = _dataset(
        tmp_path / "d",
        "sub-01/ses-a/anat/sub-01_ses-a_run-2_T1w",
        "sub-01/ses-a/anat/sub-01_ses-a_run-1_T1w",
        "sub-01/ses-a/anat/sub-01_ses-a_part-phase_T1w",
        "sub-01/ses-a/anat/sub-01_ses-a_T2w",
        "sub-01/ses-b/anat/sub-01_ses-b_T1w",
        "sub-01/ses-b/func/sub-01_ses-b_task-rest_bold",
        "sub-02/anat/sub-02_T1w",
        "sub-02/anat/sub-02_label-lesion_roi",
    )
    layout = fmriprep_layout(data)
    whole = participants.groups(layout, ["01", "02"])
    assert [(g.name, g.sessions) for g in whole] == [("sub-01", ("a", "b")), ("sub-02", None)]
    one, two = (participants.collect(layout, g) for g in whole)
    assert _names(one) == ["sub-01_ses-a_run-1_T1w", "sub-01_ses-a_run-2_T1w", "sub-01_ses-b_T1w"]
    assert _names(one, "t2w") == ["sub-01_ses-a_T2w"] and len(one.images["bold"]) == 1
    assert one.lesion is None and two.lesion is not None

    alone = participants.groups(layout, ["01", "02"], sessionwise=True)
    assert [g.name for g in alone] == ["sub-01_ses-a", "sub-01_ses-b", "sub-02"]
    assert _names(participants.collect(layout, alone[1], chosen=True)) == ["sub-01_ses-b_T1w"]

    (chosen,) = participants.groups(layout, ["01"], sessions=["b"])
    assert _names(participants.collect(layout, chosen, chosen=True)) == ["sub-01_ses-b_T1w"]
    with pytest.raises(participants.ParticipantError, match="sub-02 has no session b"):
        participants.groups(layout, ["02"], sessions=["b"])


def test_a_t1w_beside_the_sessions(tmp_path):
    """PIPE-96: fMRIPrep 25.2 finds no T1w here (collect_data asks for the sessions' images)."""
    data = _dataset(
        tmp_path / "d",
        "sub-01/anat/sub-01_T1w",
        "sub-01/ses-1/func/sub-01_ses-1_task-rest_bold",
        "sub-01/ses-2/func/sub-01_ses-2_task-rest_bold",
    )
    layout = fmriprep_layout(data)
    (group,) = participants.groups(layout, ["01"])
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-96.*sub-01_T1w"):
        found = participants.collect(layout, group)
    assert _names(found) == ["sub-01_T1w"] and len(found.images["bold"]) == 2
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-96"):
        theirs = participants.collect(layout, group, upstream_defects="reproduce")
    assert _names(theirs) == [] and len(theirs.images["bold"]) == 2


def test_filters(tmp_path):
    data = _dataset(
        tmp_path / "d",
        "sub-01/ses-1/anat/sub-01_ses-1_acq-high_T1w",
        "sub-01/ses-1/anat/sub-01_ses-1_T1w",
    )
    layout = fmriprep_layout(data)
    (group,) = participants.groups(layout, ["01"])

    def chosen(text: str) -> participants.Group:
        path = tmp_path / "filter.json"
        path.write_text(text)
        return participants.collect(layout, group, filters=participants.read_filters(path))

    assert _names(chosen('{"t1w": {"acquisition": "high"}}')) == ["sub-01_ses-1_acq-high_T1w"]
    assert _names(chosen('{"t1w": {"acquisition": null}}')) == ["sub-01_ses-1_T1w"]
    assert _names(chosen('{"t1w": {"acquisition": "*"}}')) == ["sub-01_ses-1_acq-high_T1w"]
    with pytest.raises(participants.ParticipantError, match="asks for session 9"):
        chosen('{"t1w": {"session": "9"}}')
    for wrong, message in (("{", "not valid JSON"), ("[1]", "one object"), ('{"t3w": {}}', "t3w")):
        with pytest.raises(ValueError, match=message):
            chosen(wrong)


def test_only_a_lesion_is_a_lesion(tmp_path):
    """PIPE-98: a mask of something else is not left out of the registration."""
    masks = [f"sub-01/anat/sub-01_label-{label}_roi" for label in ("lesion", "hippocampus")]
    masks += ["sub-02/anat/sub-02_label-hippocampus_roi", "sub-03/anat/sub-03_roi"]
    masks += [f"sub-04/anat/sub-04_run-{i}_label-lesion_roi" for i in "12"]
    layout = fmriprep_layout(_dataset(tmp_path / "d", *masks))

    def found(label: str, mode: str = "fix") -> participants.Group:
        (group,) = participants.groups(layout, [label])
        return participants.collect(layout, group, upstream_defects=mode)

    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-98.*hippocampus.*not used"):
        assert found("01").lesion.name == "sub-01_label-lesion_roi.nii.gz"
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-98"):
        assert found("02").lesion is None
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-98.*taken for a lesion"):
        assert found("02", "reproduce").lesion.name == "sub-02_label-hippocampus_roi.nii.gz"
    assert found("03").lesion.name == "sub-03_roi.nii.gz"
    with pytest.raises(participants.ParticipantError, match="2 lesion masks"):
        _ = found("04").lesion


# -- the output spaces ---------------------------------------------------------------------------


def test_words_for_spaces(tmp_path):
    assert parse_spaces("A:cohort-1:cohort-2:res-1:res-2") == [
        Space("A", c, r) for c in "12" for r in "12"
    ]
    assert parse_spaces("A") == [Space("A")] and parse_spaces("T1w")[0].template == "T1w"
    with pytest.raises(ValueError, match="takes no cohort"):
        parse_spaces("func:res-2")
    t = templates_of(_templates(tmp_path))
    t.check(Space("MNIPediatricAsym", "2", "1"))
    for space, message in (
        (Space("MNIPediatricAsym"), "cohort-1 to cohort-2"),
        (Space("MNIPediatricAsym", "7"), "no cohort 7: its cohorts are 1, 2"),
        (Space("MNI152NLin2009cAsym", "1"), "it has no cohorts"),
        (Space("MNI152NLin2009cAsym", None, "2mm"), "TemplateFlow's number"),
        (Space("MNI999"), "no template MNI999"),
    ):
        with pytest.raises(TemplateError, match=message):
            t.check(space)


# -- the command ---------------------------------------------------------------------------------


def test_fmripreps_command_line_is_understood():
    """The words of the recorded runs, and an option of every kind."""
    line = "/data /out participant --participant-label sub-02 01 -w /work --fs-license-file /l.txt "
    line += "--skip-bids-validation --notrack --stop-on-first-crash --nprocs 6 --omp-nthreads 4 "
    line += "--random-seed 0 --skull-strip-fixed-seed --output-spaces MNI152NLin2009cAsym:res-2 T1w func "
    line += "--fs-no-reconall --anat-only --mem 16000 --ignore slicetiming fieldmaps --medial-surface-nan"
    args = cli.build_parser().parse_args(line.split())
    assert args.no_meaning == [
        "--fs-license-file", "--skip-bids-validation", "--notrack", "--skull-strip-fixed-seed",
    ]  # fmt: skip
    assert args.medial_surface_nan and args.fs_no_reconall and args.msm is None
    assert args.participant_label == ["02", "01"] and args.mem == 16
    request = cli._request(args, [])
    assert request.settings.n_threads == 4 and request.settings.random_seed == 0
    assert request.spaces == (Space("MNI152NLin2009cAsym", None, "2"),)
    assert request.skull_strip == "force" and request.reference == "first-lex"
    assert request.functional is None  # --anat-only
    # A second parser starts anew
    again = cli.build_parser().parse_args(["d", "o", "participant"])
    assert again.no_meaning == []


def test_words_about_the_functional_images():
    def options(*words: str):
        args = cli.build_parser().parse_args(["d", "o", "participant", *words])
        return cli._request(args, [])

    plain = options()
    assert plain.functional == Options() and not plain.native and not plain.in_t1w
    assert plain.spaces == (Space("MNI152NLin2009cAsym"),)
    line = "--output-spaces T1w func MNI152NLin2009cAsym:res-2 --task-id task-rest --echo-idx 2 --dummy-scans 0 "
    line += "--ignore sbref slicetiming fieldmaps fmap-jacobian --force no-bbr syn-sdc --bold2anat-dof 9 "
    line += "--slice-time-ref start --fallback-total-readout-time 0.05 --use-syn-sdc --me-t2s-fit-method loglin "
    line += "--me-output-echos --return-all-components --fd-spike-threshold 0.2 --dvars-spike-threshold 2"
    r = options(*line.split())
    assert r.native and r.in_t1w and len(r.spaces) == 1
    assert r.functional == Options(
        task="rest", echo=2, sbref=False, dummy_scans=0, slice_timing=False, slice_time_ref=0.0, dof=9,
        boundary=False, fieldmaps=False, without_fieldmap="error", also_without=True, jacobian=False,
        fallback_readout=0.05, fit="loglin", save_echoes=True, all_components=True, fd_threshold=0.2,
        dvars_threshold=2.0,
    )  # fmt: skip
    old = options("--force-bbr", "--force-syn", "--fallback-total-readout-time", "estimated")
    assert old.functional.boundary is True and old.functional.also_without
    assert old.functional.fallback_readout == "estimated"
    assert options("--force", "fmap-jacobian").functional.jacobian is True
    assert options("--output-spaces").spaces == ()  # no functional series at all, as fMRIPrep


def test_whose_releases_the_steps_follow():
    """The newest, fMRIPrep's when its errors are kept, and either when it is said."""

    def versions(*words: str):
        args = cli.build_parser().parse_args(["d", "o", "participant", *words])
        return cli._request(args, []).settings.versions

    assert (
        versions()
        == Versions()
        == versions("--releases", "newest", "--upstream-defects", "reproduce")
    )
    assert versions("--upstream-defects", "reproduce") == FMRIPREP_25_2_6
    assert versions("--releases", "fmriprep-25.2.6") == FMRIPREP_25_2_6 != Versions()


def test_words_about_the_surfaces(tmp_path, caplog):
    def request(*words: str):
        args = cli.build_parser().parse_args(["d", "o", "participant", *words])
        return cli._request(args, [])

    heads = ["--fs-subjects-dir", str(tmp_path)]
    assert request("--fs-no-reconall").reconstructions is None and request().cifti is None
    made = request(*heads, "--cifti-output")
    assert made.reconstructions == tmp_path.absolute() and made.cifti == "91k"
    assert request(*heads, "--cifti-output", "170k").cifti == "170k"
    assert not made.functional.good_voxels
    assert request(*heads, "--cifti-output", "--project-goodvoxels").functional.good_voxels
    with pytest.raises(ValueError, match="needs --cifti-output, or onavg:den-10k"):
        request(*heads, "--project-goodvoxels")
    made = request(*heads, "--project-goodvoxels", "--output-spaces", "onavg:den-10k")
    assert made.functional.good_voxels and made.surfaces == ("onavg:den-10k",)
    assert request(*heads, "--fs-no-reconall").reconstructions is None
    # MSM's place: larmorx's own registration unless it is told not to
    assert request(*heads).folds == request(*heads, "--msm").folds == "gentle"
    assert request(*heads, "--fslr-distortion", "moderate").folds == "moderate"
    assert request(*heads, "--no-msm").folds is None
    spaces = ["--output-spaces", "fsnative", "fsaverage:den-10k:den-164k", "fsaverage5", "T1w", "--medial-surface-nan"]  # fmt: skip
    made = request(*heads, *spaces)
    assert made.surfaces == ("fsnative", "fsaverage5", "fsaverage") and made.in_t1w and made.spaces == ()  # fmt: skip
    assert made.functional.wall_nan and not request(*heads).functional.wall_nan
    with pytest.raises(ValueError, match="the surfaces there are fsaverage, fsaverage6"):
        request(*heads, "--output-spaces", "fsaverage3")
    with pytest.raises(ValueError, match="needs the cortex' surfaces, and --fs-no-reconall"):
        request("--cifti-output", "--fs-no-reconall")
    # (fMRIPrep's --fs-no-reconall leaves them out as well, and says nothing)
    with caplog.at_level("INFO", logger="larmorx.larmorprepx"):
        assert request(*spaces, "--fs-no-reconall").surfaces == ()
    assert "fsnative, fsaverage5, fsaverage: left out, as --fs-no-reconall" in caplog.text
    assert "--medial-surface-nan: no effect" in caplog.text


def test_the_choices_of_a_run_of_fmripreps(tmp_path, monkeypatch, capsys):
    """fMRIPrep's configuration file: its choices are this command's, and what the command line says goes before them."""
    file = tmp_path / "fmriprep.toml"
    file.write_text(
        """[execution]
bids_dir = "/data"
participant_label = [ "01", "02",]
output_spaces = "MNI152NLin2009cAsym:res-2 T1w func"
debug = []
fs_subjects_dir = "/out/sourcedata/freesurfer"
[workflow]
anat_only = false
cifti_output = "91k"
hires = true
ignore = [ "slicetiming",]
force = []
level = "full"
run_msmsulc = false
run_reconall = true
skull_strip_t1w = "force"
slice_time_ref = 0.25
use_syn_sdc = false
regressors_fd_th = 0.3
[nipype]
nprocs = 64
[seeds]
master = 7
ants = 50495
"""
    )
    asked = []
    monkeypatch.setattr(run, "run", lambda request: asked.append(request) or [])
    line = ["d", "o", "participant", "--config-file", str(file)]
    assert cli.main([*line, "--n-threads", "2"]) == 0
    assert "from fmriprep.toml: --participant-label 01 02" in capsys.readouterr().err
    (r,) = asked
    assert r.participants == ("01", "02") and r.in_t1w and r.native and r.spaces == (Space("MNI152NLin2009cAsym", None, "2"),)  # fmt: skip
    assert r.cifti == "91k" and r.folds is None and r.reconstruct and r.submillimetre
    assert r.dataset.name == "d" and r.reconstructions == Path("o").absolute() / "sourcedata/freesurfer"  # fmt: skip
    assert not r.functional.slice_timing and r.functional.slice_time_ref == 0.25
    assert r.functional.fd_threshold == 0.3 and r.functional.without_fieldmap is False
    assert r.settings.random_seed == 7 and r.settings.n_threads == 2
    assert cli.main([*line, "--participant-label", "03", "--output-spaces", "T1w", "--msm"]) == 0
    assert asked[1].participants == ("03",) and asked[1].spaces == () and asked[1].folds == "gentle"
    for text, message in (("[a", "no TOML file"), ("[other]", "no configuration file"), ('[execution.bids_filters]\nbold = {task = "a"}', "--bids-filter-file")):  # fmt: skip
        file.write_text(text)
        with pytest.raises(SystemExit):
            cli.main(line)
        assert message in capsys.readouterr().err


@pytest.mark.parametrize(
    ("words", "message"),
    [
        (["--slice-time-ref", "2"], "a number from 0 to 1"),
        (["--fallback-total-readout-time", "no"], "a time in seconds"),
        (["--config-file", "x", "--anat-only"], "No such file"),
        (["--derivatives", "a=x"], "there is no folder x"),
        (["--derivatives", "raw=."], "'raw' cannot be a name here"),
        (["--debug", "all"], "does not have --debug"),
        (["--anat-only", "--mem", "much"], "no amount of memory"),
        (["--anat-only", "--n-threads", "0"], "not 1 or more"),
    ],
)
def test_words_it_refuses(tmp_path, capsys, words, message):
    with pytest.raises(SystemExit) as stop:
        cli.main([str(tmp_path / "d"), str(tmp_path / "o"), "participant", *words])
    assert stop.value.code == 2 and message in capsys.readouterr().err
    assert list(tmp_path.iterdir()) == []


def test_what_stops_a_run_before_any_work(tmp_path, capsys, no_replica, monkeypatch):
    data = _dataset(tmp_path / "d", "sub-01/anat/sub-01_T1w", "sub-02/anat/sub-02_T2w")
    twice = _dataset(tmp_path / "t", "sub-01/anat/sub-01_run-1_T1w", "sub-01/anat/sub-01_run-2_T1w")
    templates = ["--templates", str(_templates(tmp_path / "templates"))]
    out, work = tmp_path / "out", tmp_path / "work"

    def stopped(
        code: int, *words: str, dataset: Path = data, output: Path = out, surfaces: bool = False
    ) -> str:
        line = [str(dataset), str(output), "participant", "--anat-only", "-w", str(work)]
        alone = () if surfaces else ("--fs-no-reconall",)
        assert cli.main([*line, *alone, *templates, *words]) == code
        assert not out.exists() and not work.exists()
        return capsys.readouterr().err

    one = ("--participant-label", "01")
    # without --anat-only a participant needs functional images
    assert cli.main([str(data), str(out), "participant", *templates, *one]) == 2
    assert "no functional run to process (*_bold.nii.gz); --anat-only" in capsys.readouterr().err
    both = ("--force", "bbr", "no-bbr")
    assert "bbr or no-bbr, not both" in stopped(2, *one, *both)
    assert "is no BIDS dataset" in stopped(2, dataset=tmp_path)
    assert "is the dataset itself" in stopped(2, output=data)
    assert "inside the dataset" in stopped(2, "-w", str(data / "work"))
    assert "no participant 7; it has 01, 02" in stopped(2, "--participant-label", "7")
    assert "sub-02: no T1w image found" in stopped(2, "--participant-label", "02")
    assert "no template MNI999" in stopped(2, *one, "--output-spaces", "MNI999")
    assert "OASIS30ANTs" in stopped(2, *one)
    assert "No such file" in stopped(2, *one, "--bids-filter-file", str(tmp_path / "no.json"))
    # (two T1w images need no other package since FreeSurfer's average has its clean room: 2026-12-25)
    replica = ("--implementation", "replica")
    assert "mri_robust_template (2 T1w images" in stopped(127, *replica, dataset=twice)
    assert "larmorx-nc" in stopped(127, *one, "--implementation", "replica")

    # FreeSurfer's files, which recon-all reads, on a computer without a network
    def no(names, *, say):
        raise _fetch.FetchError("cannot fetch freesurfer-atlases")

    monkeypatch.setattr(_fetch, "fetch_sets", no)
    monkeypatch.delenv("FREESURFER_HOME", raising=False)
    said = stopped(127, *one, surfaces=True)
    assert "cannot fetch freesurfer-atlases" in said and "--fs-no-reconall" in said

    theirs = tmp_path / "fmriprep"
    theirs.mkdir()
    made = {"Name": "x", "GeneratedBy": [{"Name": "fMRIPrep", "Version": "25.2.6"}]}
    (theirs / "dataset_description.json").write_text(json.dumps(made))
    assert "holds the output of fMRIPrep 25.2.6" in stopped(2, *one, output=theirs)


def test_the_output_folder_describes_itself(tmp_path):
    data, out = _dataset(tmp_path / "raw data"), tmp_path / "derivatives" / "larmorprepx"
    out.mkdir(parents=True)
    args = cli.build_parser().parse_args([str(data), str(out), "participant", "--anat-only"])
    run.describe(cli._request(args, []))
    about = json.loads((out / "dataset_description.json").read_text())
    assert about["GeneratedBy"][0]["Name"] == "larmorprepx" and about["License"] == "CC0"
    assert about["SourceDatasets"] == [{"URL": "https://doi.org/10.1/x", "DOI": "10.1/x"}]
    assert about["DatasetLinks"]["raw"] == "../../raw data"
    assert "*.html" in (out / ".bidsignore").read_text().splitlines()
    assert {p.name for p in out.iterdir()} == {"dataset_description.json", ".bidsignore"}
    # Far apart, the way from one to the other would tell this computer's folders
    far = tmp_path / "a" / "b" / "out"
    assert run._link(tmp_path / "c" / "raw", far) is None
    assert run._link(tmp_path / "a", far) == "../.."
