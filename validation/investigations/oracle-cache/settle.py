# SPDX-License-Identifier: Apache-2.0
"""Settles the oracle cache's open disputes: each is read, gets its reason, and is served again only when nothing of
the result differed.

Usage::

    python -P settle.py [--cache DIR] [--apply] [KEY...]

A dispute's record keeps both results. They are compared again by today's rules (``rerun.recorded_differences``: nothing
runs); no difference left: resolved. The others fall under one of ``REASONS``, by the program, the suite and what
differs; three things can happen to them: ``resolve`` (what differs is no result, and the reason says what it is),
``fresh`` (the stored run should not have had this key: the fresh one takes its place, both stay in the record) and
``explain`` (the original's own result varies, or its key misses something the program reads: the entry stays
unserved, every call of it runs the original, and the reason stands beside it). A dispute no rule names is printed and
left alone. Without ``--apply`` nothing is written.

Used on 2026-12-24 (track G, relay 10) for the 219 disputes then open (``docs/validation/oracle-cache.md``, "The
disputes settled").
"""

from __future__ import annotations

import argparse
import collections
import json
import re
import sys
from pathlib import Path

from larmorx_validation.oracle_cache import cli
from larmorx_validation.oracle_cache.rerun import recorded_differences
from larmorx_validation.oracle_cache.store import Store

MASKED = (
    "only lines about the run differed (the clock, the memory's peak, process numbers, dates, which of two inputs of one "
    "name stands for it): left out of every comparison since 2026-12-24"
)
CLOSED = (
    "two cases with one key: the same call in a folder it may not write into; the key says so since 2026-12-24 "
    "(parts.closed)"
)
PROBE_MEMORY = (
    "the unit oracle's probe prints what FreeSurfer's readers leave in memory never written, addresses in their messages, "
    "or a case that ends by its time limit on a busy machine: it varies from run to run"
)
HALF_BUILT = (
    "the case's folder was still being filled when one of the two runs began (files written that are its neighbours' "
    "inputs, or missing): the fresh run is the whole one"
)

#: (action, program, suite, what differs, reason): regular expressions, the first that fits.
REASONS: tuple[tuple[str, str, str, str, str], ...] = (
    ("resolve", r"mri_segment", r"", r"now 'error: mghWrite\(out", CLOSED + "; the stored run is the open folder's"),
    ("fresh", r"mri_pretess|mri_fill|mri_edit_wm_with_aseg", r"", r"stored 'error: mghWrite\(out", CLOSED + "; the stored run was the closed folder's"),
    ("resolve", r"mri_fill", r"", r"now 'error: mghWrite\(left_ventricle", CLOSED + "; the stored run is the open folder's"),
    ("fresh", r"mri_ca_register", r"", r"GCAMwrite\(out\.m3z\): could not open", CLOSED + "; the stored run was the closed folder's"),
    ("explain", r"setarch|fs_maths_probe|fssurfio", r"", r"", PROBE_MEMORY),
    ("explain", r"mri_convert", r"", r"'valid   : ", "FreeSurfer prints a field of the header it never set (mri_convert's 'valid'): memory; the files are the same"),
    ("explain", r"mri_watershed", r"", r"main basin size", "FS-1656: the basin's size is read from memory never written; the files are the same"),
    ("explain", r"mri_surf2volseg", r"", r"", "FS-1954: a line of RelabelSegVox prints memory never written; the files are the same"),
    ("explain", r"mri_ca_register", r"", r"label_intensities", "the intensities file holds memory never written for labels the image does not have (FS-1354; its suite never caches such a run since)"),
    ("explain", r"mris_autodet_gwstats", r"", r"stdout: line 3: stored 'cd ", "FreeSurfer prints its working directory from a buffer already given back: memory"),
    ("explain", r"mri_diff", r"", r"", "mri_diff --merge-edits on volumes of two sizes reads past the smaller one: memory (FS-2102)"),
    ("explain", r"compute_vox2vox", r"", r"", "the program finds its 4dfp header by its stem and the suite did not name it as an input (inputs=): two images, one key"),
    ("explain", r"mri_convert", r"dicomread", r"", "FreeSurfer reads the DICOM file's whole folder and the suite did not name its files as inputs (inputs=): two folders, one key"),
    ("fresh", r"mri_em_register|fscalabel", r"", r"", HALF_BUILT),
    ("explain", r"fs_temp_file|fs_temp_dir", r"", r"", "the program makes a new random name at every call"),
    ("explain", r"pctsurfcon|bbregister", r"", r"", "the script's temporary folder, named after its process number, is among its files or its lines"),
    ("resolve", r"label-cortex", r"", r"^lf\.log: log: 23 of 34 lines differ; the first, line 5: 'cd \{DIR\}/case-0' vs 'cd \{DIR\}/case-25'$", "the log names the case's folder (case-0, case-25) and the clock; the labels are the same"),
    ("resolve", r"mris_defects_pointset|mri_info", r"", r"^stdout: line \d+: stored .*LX:(in0name|cwd)", "one input named from the working directory in one run and by its whole path in the other: the program prints it as given; the files are the same"),
    ("resolve", r"mris_fix_topology", r"", r"^files written: \[\('d1'.*now", "the same files under two names of their folder (a place of its own since the later run's rules)"),
    ("resolve", r"t2smap", r"original-fmriprep", r"", "the same files under two names of their folder (an output folder declared, then not)"),
    ("explain", r"t2smap", r"", r"Matplotlib created", "Matplotlib names a new temporary folder at every call when its own is not writable"),
    ("explain", r"mri_add_xform_to_header", r"", r"noext|no extension found", "a file name without an extension told from the text of its path: the suite's first runs were keyed without it (policy.path_text): two calls, one key"),
    ("explain", r"mri_add_xform_to_header", r"", r"inv\.xfm|sub/t\.xfm", "the program writes the transform's name into its output, and the key does not hold the names of inputs of one content: two calls, one key"),
    ("explain", r"Atropos|antsRegistration|ResampleImage|ResampleImageBySpacing|MultiplyImages|ImageMath|3dTshift|mcflirt", r"", r"", "found by the verify run of 2026-10-28 and explained in docs/findings/machine-move-proof.md: keyed by rules corrected that day, or a run the rules never cache since; its suite keys it anew"),
)  # fmt: skip


def rule(entry: dict, left: list[str]) -> tuple[str, str]:
    program = entry["parts"]["oracle"].get("program", "")
    suite = f"{entry.get('runner', '')} {entry.get('case', '')}"
    text = "; ".join(left)
    for action, p, s, d, reason in REASONS:
        if re.fullmatch(p, program) and re.search(s, suite) and re.search(d, text):
            return action, reason
    return "", ""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("keys", nargs="*", help="only these (prefixes); default: every open dispute")
    ap.add_argument("--cache")
    ap.add_argument("--apply", action="store_true", help="write what is decided")
    a = ap.parse_args()
    store = Store(Path(a.cache) if a.cache else None)
    found = []
    if a.keys:
        for k in a.keys:
            found += [
                json.loads(p.read_text()) for p in (store.root / "entries" / k[:2]).glob(k + "*")
            ]
    else:
        found = list(store.entries())
    counts: collections.Counter = collections.Counter()
    left_alone = 0
    for e in found:
        if not e.get("disputed") or e["disputed"].get("reason"):
            continue
        left = recorded_differences(store, e)
        action, why = ("resolve", MASKED) if left == [] else rule(e, left or [])
        program = e["parts"]["oracle"].get("program")
        counts[(action or "none", program, why[:70])] += 1
        if not action:
            left_alone += 1
            print(e["key"][:12], program, e.get("runner"), "; ".join(left or ["no record"])[:300])
            continue
        if not a.apply:
            continue
        ns = argparse.Namespace(
            cache=a.cache,
            keys=[e["key"]],
            reason=why,
            recorded=False,
            check=False,
            take_fresh=action == "fresh",
            timeout=None,
        )
        # one key each: the commands look it up in every entry, so go straight to it
        one = _One(store, e)
        (cli.cmd_explain if action == "explain" else cli.cmd_resolve)(ns, one)
    for (action, program, why), n in sorted(counts.items()):
        print(f"{n:4d}  {action:8s} {program}: {why}")
    print(f"{sum(counts.values())} disputes, {left_alone} left alone")
    return 1 if left_alone else 0


class _One:
    """A store whose list of entries is one entry."""

    def __init__(self, store: Store, entry: dict):
        self._store, self._entry = store, entry

    def entries(self):
        return iter([self._entry])

    def __getattr__(self, name):
        return getattr(self._store, name)


if __name__ == "__main__":
    sys.exit(main())
