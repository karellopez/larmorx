# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's derivatives of fMRIPrep's own results, against the ones fMRIPrep wrote: the names, the
data, the header fields and the JSON files.

    python derivatives_check.py ds005003-sub-RS001 ds004173-sub-603309
"""

import json
import logging
import sys
import tempfile
import warnings
from pathlib import Path

from larmorx_validation.prep import steps
from larmorx_validation.prep.record import Recorded
from larmorx_validation.stages.compare import compare_files, header_diff

from larmorx.pipelines.larmorprepx import anatomy, brain
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.templates import parse_space

warnings.simplefilter("ignore")
logging.disable(logging.WARNING)
settings = Settings("replica", "reproduce", n_threads=4, versions=FMRIPREP_25_2_6)
space = parse_space(steps.SPACE)


def check(name: str, folder: Path) -> None:
    run = Recorded(name)
    register = run.file(f"{steps.REGISTER}/registration")
    several = len(run.t1w) > 1
    grid = steps._grid_recorded(run)
    made = anatomy.Anatomy(
        anatomy.Reference(
            run.reference,
            tuple(run.t1w),
            tuple(run.outputs(f"{steps.TEMPLATE_WF}/concat_xfms", "out_xfm")) if several else (),
            (),
            grid["zooms"],
            grid["shape"],
            None,
        ),
        brain.Brain(**steps._brain_recorded(run)),
        anatomy.Tissues(**steps._tissues_recorded(run)),
        (
            anatomy.Normalization(
                space.name,
                register / "ants_t1_to_mniComposite.h5",
                register / "ants_t1_to_mniInverseComposite.h5",
                "",
            ),
        ),
        False,
    )
    templates = steps._templates(run)
    out = Derivatives(folder / "out", templates, settings, run.run.mounts["/data"])
    written, _ = out.anatomy(made)
    (folder / "standard").mkdir()
    volumes = anatomy.standard_volumes(
        written.brain.t1w,
        written.brain.mask,
        written.tissues,
        written.normalization(space).to_template,
        space,
        templates.head(space, 2).head,
        out_dir=folder / "standard",
        settings=settings,
    )
    out.standard(volumes, made.reference.sources)

    theirs = run.run.root / "out"
    a = {p.relative_to(theirs) for p in theirs.rglob("*.*") if p.parent.name == "anat"}
    b = {p.relative_to(out.folder) for p in out.folder.rglob("*.*") if p.is_file()}
    print(f"{name}: {len(a)} files, {len(a - b)} missing here; {len(b - a)} more here (JSON)")
    assert all(p.suffix == ".json" for p in b - a)
    images, fields, values = 0, set(), {}
    for p in sorted(a & b):
        x, y = theirs / p, out.folder / p
        if p.name.endswith(".nii.gz"):
            images += compare_files(x, y).identical
            fields |= set(header_diff(x, y)["fields"])
        elif p.suffix == ".json":
            old, new = json.loads(x.read_text()), json.loads(y.read_text())
            new.pop("GeneratedBy")
            assert set(old) == set(new), p
            values |= {k: (old[k], new[k]) for k in old if old[k] != new[k]}
        else:
            assert x.read_bytes() == y.read_bytes(), p
    print(f"  {images} images with the same data; header fields that differ: {sorted(fields)}")
    for k, (old, new) in values.items():
        print(f"  {k}: {old} against {new}")


for run_name in sys.argv[1:]:
    with tempfile.TemporaryDirectory() as tmp:
        check(run_name, Path(tmp))
