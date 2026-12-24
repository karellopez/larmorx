# SPDX-License-Identifier: Apache-2.0
"""``python -P ours.py <method name> [--program FILE] [--threads N] [--jobs N] [--weight cortex]
[--changed bit|turn] [-- <options of the program>]``: larmorx's own registration of every head, from the sphere before any
registration, to ``heads/<head>/<L|R>/<method>.surf.gii``; its options, its printed stages and its
seconds go to ``<method>.json``. ``--changed`` starts from a sphere that differs by nothing real
(``common.changed``). ``--also curv:ref-avg_curv`` aligns a second map too: ``<head>/<L|R>/
curv.shape.gii`` on ``smriprep/<L|R>.ref-avg_curv.shape.gii``.

The program is the crate's example (``cargo build --release -p larmorx-surface-registration
--example surface_register``)."""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

from common import (
    HEMIS,
    HERE,
    WORK,
    changed,
    folder,
    load_head,
    named,
    ref_sphere,
    ref_sulc,
    save_json,
    write_map,
)

PROGRAM = HERE.parents[2] / "target/release/examples/surface_register"


def one(head: str, hemi: str, a: argparse.Namespace, options: list[str]) -> str:
    d = folder(head, hemi)
    extra = []
    sphere = d / "sphere.surf.gii"
    if a.changed:
        sphere = changed(sphere, a.changed, hemi)
    if a.weight:
        path = d / f"{a.weight}.shape.gii"
        if not path.is_file():
            write_map(path, load_head(head, hemi).maps[a.weight].astype(float), hemi, a.weight)
        extra = ["--weight", str(path)]
    command = [a.program, sphere, d / "sulc.shape.gii", ref_sphere(hemi)]
    own = WORK / "smriprep" / f"{hemi}.{a.reference}.shape.gii"
    command += [own if a.reference else ref_sulc(hemi), d / f"{a.name}.surf.gii"]
    command += ["--threads", a.threads]
    command += ["--structure", {"L": "CortexLeft", "R": "CortexRight"}[hemi], *extra, *options]
    for pair in a.also:
        name, reference = pair.split(":")
        command += ["--maps", f"{d / name}.shape.gii,{WORK}/smriprep/{hemi}.{reference}.shape.gii"]
    if a.reference_weight:
        command += ["--reference-weight", f"{WORK}/smriprep/{hemi}.{a.reference_weight}.shape.gii"]
    if a.measure:
        command += ["--cortex", d / f"{a.cortex}.surf.gii"]
        command += ["--reference-measure", f"{WORK}/smriprep/{hemi}.{a.measure}.f32"]
    command = [str(c) for c in command]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(f"{' '.join(command)}\n{done.stdout}\n{done.stderr}")
    seconds = float(re.search(r"^seconds (\S+)", done.stdout, re.M)[1])
    save_json(d / f"{a.name}.json", {"command": command, "printed": done.stdout, "s": seconds})
    return f"{head} {hemi} {seconds:.2f} s"


def main() -> None:
    argv = sys.argv[1:]
    cut = argv.index("--") if "--" in argv else len(argv)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("name")
    p.add_argument("--program", default=PROGRAM)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--weight")
    p.add_argument("--also", action="append", default=[], metavar="MAP:REFERENCE")
    p.add_argument("--reference", metavar="NAME", help="another sulcal average (own_standard.py)")
    p.add_argument("--reference-weight", metavar="NAME", help="own_standard.py")
    p.add_argument(
        "--measure", metavar="NAME", help="the price begins from the cortex's own measure"
    )
    p.add_argument("--cortex", default="middle", metavar="SURFACE")
    p.add_argument("--changed", choices=("bit", "turn"))
    p.add_argument("--heads", nargs="*", help="heads or groups of them (common.named)")
    a = p.parse_args(argv[:cut])
    with ThreadPoolExecutor(a.jobs) as pool:
        heads = named(a.heads)
        whom = [(h, x) for h in heads for x in HEMIS if (folder(h, x) / "sphere.surf.gii").exists()]
        jobs = [pool.submit(one, h, x, a, argv[cut + 1 :]) for h, x in whom]
        print(a.name, "; ".join(j.result() for j in jobs))


if __name__ == "__main__":
    main()
