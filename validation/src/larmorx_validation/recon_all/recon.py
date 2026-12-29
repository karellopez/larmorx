# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``recon-all`` and larmorx's clean room of it, with stand-ins in the place of the programs they start: the
calls each makes (folder, threads, words), what each prints and every file it leaves, side by side. Black box only."""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import subprocess
import tempfile
from collections.abc import Iterator, Sequence
from dataclasses import dataclass, field
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace

HOME = workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"
#: The programs that recon-all starts, as stand-ins; its own small helpers run as they are.
PROGRAMS = [
    "AntsDenoiseImageFs",
    "bbregister",
    "defect2seg",
    "fs-synthmorph-reg",
    "label-cortex",
    "lta_convert",
    "make_upright",
    "mri_add_new_tp",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_brainvol_stats",
    "mri_ca_label",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_compile_edits",
    "mri_concat",
    "mri_concatenate_lta",
    "mri_convert",
    "mri_deface",
    "mri_diff",
    "mri_edit_wm_with_aseg",
    "mri_em_register",
    "mri_entowm_seg",
    "mri_fill",
    "mri_fuse_segmentations",
    "mri_gcut",
    "mri_info",
    "mri_label2label",
    "mri_label2vol",
    "mri_log_likelihood",
    "mri_map_cpdat",
    "mri_mask",
    "mri_mcadura_seg",
    "mri_normalize",
    "mri_nu_correct.mni",
    "mri_pretess",
    "mri_relabel_hypointensities",
    "mri_remove_neck",
    "mri_robust_register",
    "mri_robust_template",
    "mri_seg_diff",
    "mri_segment",
    "mri_segstats",
    "mri_stopmask",
    "mri_surf2surf",
    "mri_surf2volseg",
    "mri_synthseg",
    "mri_synthstrip",
    "mri_tessellate",
    "mri_vol2surf",
    "mri_vol2vol",
    "mri_vsinus_seg",
    "mri_watershed",
    "mris_anatomical_stats",
    "mris_autodet_gwstats",
    "mris_ca_label",
    "mris_compute_lgi",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_euler_number",
    "mris_expand",
    "mris_extract_main_component",
    "mris_fix_topology",
    "mris_inflate",
    "mris_jacobian",
    "mris_label2annot",
    "mris_place_surface",
    "mris_preproc",
    "mris_register",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_reposition_surface",
    "mris_smooth",
    "mris_sphere",
    "mris_surf2vol",
    "mris_topo_fixer",
    "mris_volmask",
    "mris_volsmooth",
    "mrisp_paint",
    "mri_aparc2aseg",
    "pctsurfcon",
    "predict_v1.sh",
    "rca-surfreg",
    "rca-talairach",
    "run_samseg",
    "samseg",
    "samseg2recon",
    "seg2cc",
    "talairach",
    "talairach_afd",
    "talairach_avi",
    "vertexvol",
    "vno_match_check",
]
#: The memory that one process of a call may ask for, bytes.
MOST = 3 << 30
#: Never a word that makes an official program watch or trace itself (it prints the licence file).
REFUSED = re.compile(r"debug|diag|^-v$|^-W$|^-w$", re.IGNORECASE)


@dataclass
class Ran:
    """One call of recon-all: its exit status, its texts, the calls it made and the files of the subjects folder after it."""

    status: int
    out: str
    err: str
    calls: list[tuple[str, ...]]
    files: dict[str, str]


@dataclass
class Scene:
    """A folder of subjects before the first call."""

    files: dict[str, str] = field(default_factory=dict)
    env: dict[str, str] = field(default_factory=dict)
    #: Seconds by which a file is younger than the others.
    ages: dict[str, float] = field(default_factory=dict)


@contextlib.contextmanager
def stands(program: Path) -> Iterator[Path]:
    """A folder with the stand-in under every program's name."""
    with tempfile.TemporaryDirectory(prefix="lx-stand-") as d:
        for name in PROGRAMS:
            os.link(program, Path(d) / name) if os.stat(program).st_dev == os.stat(d).st_dev else (
                Path(d) / name
            ).symlink_to(program)
        yield Path(d)


def above(where: Path) -> dict[str, str]:
    """The files beside the subjects' folder (a subject named ``..``)."""
    return {
        f"../{k}": v
        for k, v in tree(where.parent).items()
        if not k.startswith(f"{where.name}/") and k != where.name
    }


def alone(*folders: Path | str) -> list[str]:
    """The words before a command that give it a ``/tmp`` of its own (bubblewrap), with the ``folders`` below it that it needs: the official
    script's ``-onlyversions`` takes ``/tmp`` itself for the subject (FS-1815: ``mri``, ``surf``, ``scripts`` ... appeared there on 2026-12-29, and
    a test of another part looked at them), and its small files lie there."""
    words = ["bwrap", "--dev-bind", "/", "/", "--tmpfs", "/tmp", "--die-with-parent"]
    for f in dict.fromkeys(os.path.realpath(f) for f in folders):
        if f.startswith("/tmp/"):
            words += ["--bind", f, f]
    return words


def plain(text: str, where: Path) -> str:
    """A text without what differs from run to run: folders, dates, process numbers, seconds, the machine."""
    text = text.replace(str(where), "<SD>").replace(str(HOME), "<FS>")
    text = text.replace(str(where.parent), "<UP>")
    text = re.sub(r"\b\w{3}\.? +\d{1,2} \w{3} \d{4} \d\d:\d\d:\d\d \w+", "<DATE>", text)
    text = re.sub(r"\b\w{3} \w{3} +\d+ \d\d:\d\d:\d\d \w+ \d{4}", "<DATE>", text)
    text = re.sub(r"/tmp/tmp\.\w+", "<TMP>", text)
    text = re.sub(r"(?m)^(@#@FSTIME +)\S+ (\S+ N \d+) .*$", r"\1\2 *", text)
    text = re.sub(r"(?m)^(@#@FSLOADPOST )\S+ (\S+ N \d+) .*$", r"\1\2 *", text)
    text = re.sub(r"(?m)^pid \d+$", "pid *", text)
    text = re.sub(r"(Run-Time-\w+) [\d.]+", r"\1 *", text)
    return text


def tree(where: Path) -> dict[str, str]:
    """Every file, link and folder below ``where`` as text."""
    out = {}
    for p in sorted(where.rglob("*")):
        name = str(p.relative_to(where))
        if p.is_symlink():
            out[name] = f"-> {os.readlink(p)}".replace(str(where), "<SD>").replace(
                str(HOME), "<FS>"
            )
        elif p.is_dir():
            out[name + "/"] = ""
        elif p.is_file():
            out[name] = plain(p.read_bytes().decode("utf-8", "replace"), where)
    return out


class Recon:
    """Both scripts in a folder each. ``program``: the stand-in; ``ours``: larmorx's command (none: FreeSurfer's alone)."""

    def __init__(self, program: Path, ours: Sequence[str] | None = None) -> None:
        self.program, self.ours = program, ours

    def run(
        self,
        who: str,
        scene: Scene,
        calls: Sequence[Sequence[str]],
        fail: str = "",
        say: str = "",
        mode: str = "reproduce",
        keep: Path | None = None,
    ) -> list[Ran]:
        out = []
        with tempfile.TemporaryDirectory(prefix="lx-recon-") as d, stands(self.program) as stand:
            # (deep enough that a subject named `..` or `../..` stays in this folder)
            where = Path(os.path.realpath(d)) / "one/two/sd"
            where.mkdir(parents=True)
            for name, text in scene.files.items():
                p = where / name
                if name.endswith("/"):
                    p.mkdir(parents=True, exist_ok=True)
                    continue
                p.parent.mkdir(parents=True, exist_ok=True)
                if text.startswith("-> "):
                    p.symlink_to(text[3:].replace("<FS>", str(HOME)))
                    continue
                p.write_text(text)
                os.utime(p, (1.6e9 + scene.ages.get(name, 0),) * 2)
            listed = Path(d) / "list"
            env = {
                k: os.environ[k]
                for k in (
                    "HOME",
                    "USER",
                    "LANG",
                    "XDG_RUNTIME_DIR",
                    "DBUS_SESSION_BUS_ADDRESS",
                    "LD_LIBRARY_PATH",
                )
                if k in os.environ
            }
            env |= {"FREESURFER_HOME": str(HOME), "FREESURFER": str(HOME), "SUBJECTS_DIR": str(where), "FS_LICENSE": "/usr/local/freesurfer/license.txt",
                    "PATH": f"{stand}:{HOME}/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
                    "STAND_LIST": str(listed), "STAND_FAIL": fail, "STAND_SAY": say}  # fmt: skip
            env |= scene.env
            for args in calls:
                if any(REFUSED.search(a) for a in args):
                    raise ValueError(f"never asked of FreeSurfer's programs: {args}")
                args = [a.replace("<SD>", str(where)) for a in args]
                listed.write_text("")
                if who == "freesurfer":
                    argv = [str(HOME / "bin/recon-all"), *args]
                    e = env
                else:
                    argv = [*self.ours, *args]
                    e = env | {
                        "LARMORX_UPSTREAM_DEFECTS": mode,
                        "LARMORX_RECON_ALL_PROGRAMS": str(stand),
                        "LARMORX_OFFLINE": "1",
                        # (where this larmorx is, when it is no installed one)
                        **{k: os.environ[k] for k in ("PYTHONPATH",) if k in os.environ},
                    }
                # (the script and its stand-ins need little; a program that is none would take what it wants)
                r = subprocess.run(
                    [
                        *alone(Path(d), stand, self.program, *(self.ours or [])[:1]),
                        "prlimit",
                        f"--as={MOST}",
                        *argv,
                    ],
                    cwd=where,
                    env=e,
                    capture_output=True,
                    stdin=subprocess.DEVNULL,
                    timeout=300,
                    check=False,
                )
                made = [
                    tuple(plain(w, where) for w in line.split("\t"))
                    for line in listed.read_text().splitlines()
                ]
                out.append(
                    Ran(
                        r.returncode,
                        plain(r.stdout.decode("utf-8", "replace"), where),
                        plain(r.stderr.decode("utf-8", "replace"), where),
                        made,
                        tree(where) | above(where),
                    )
                )
            if keep:
                shutil.copytree(where, keep, symlinks=True)
        return out
