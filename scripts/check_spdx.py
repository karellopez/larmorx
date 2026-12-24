# SPDX-License-Identifier: Apache-2.0
"""Check that every source file carries the SPDX licence header of its licence family.

docs/licensing.md: each licence family lives in its own directories, and every source file
names its licence on one of its first lines (after a shebang):

- Apache-2.0 directories (`crates/`, `python/`, `tests/`, `validation/`, `scripts/`): the
  expression must contain `Apache-2.0` and must not contain GPL or FSL terms. Files
  translated from MIT or BSD code say so, e.g. `Apache-2.0 AND MIT`.
- The AFNI replicas (`crates/larmorx-afni-replica/`, since 2026-10-29): `Apache-2.0`, or with
  the licence of what a file translates: `Apache-2.0 AND CC-BY-4.0` (the Medical College of
  Wisconsin's code, which AFNI 26.3.05 releases under CC BY 4.0: every file whose header names
  it), `Apache-2.0 AND MIT` (Arm's routines), `Apache-2.0 AND SunPro` (fdlibm). CC BY 4.0 is
  allowed nowhere else.
- `crates-gpl/`: the expression must start with `GPL-3.0-or-later`; in tedana's replica
  (`crates-gpl/larmorx-gpl-tedana/`, translated from tedana's LGPL-2.1-only code under its
  section 3) it is `GPL-3.0-only`, and in Workbench's (`crates-gpl/larmorx-gpl-workbench/`, since
  2026-12-23) either: its translation of Qt's XML parser is `GPL-3.0-only`.
- `crates-nc/`: the expression must contain `LicenseRef-FSL`; in CorTechs' program
  (`crates-nc/larmorx-nc-tkregister2/`, a program of its own that holds no FSL code: P-11) it is
  `LicenseRef-FreeSurfer-CorTechs`, allowed nowhere else.
- `crates-freesurfer/`: the expression must contain `LicenseRef-FreeSurfer` (FreeSurfer's licence,
  since 2026-11-12).

Usage:
    python scripts/check_spdx.py          # report files without a correct header; exit 1 if any
    python scripts/check_spdx.py --fix    # add the header to Apache-2.0 files that lack one
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SUFFIXES = {".rs": "//", ".py": "#", ".pyi": "#", ".sh": "#"}
APACHE_DIRS = ("crates", "python", "tests", "validation", "scripts")
SKIP_PARTS = {"target", ".venv", "__pycache__", "build", "dist", ".git"}
SPDX = re.compile(r"SPDX-License-Identifier:\s*(.+?)\s*$")

# Apache-2.0 files that are translations of code under another permissive licence (or, for
# Eigen's file, MPL-2.0's file-level terms). The original notice is reproduced in each file
# and in NOTICE.
MIXED = {
    "crates/larmorx-core/src/math/acos.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/asin.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/atan2.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/cbrt.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/cbrtf.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/exp.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/log.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/sin.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/cos.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/dint.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/expf.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/logf.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/sinf.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/tanhf.rs": "Apache-2.0 AND MIT",
    # glibc 2.35's functions from Arm's Optimized Routines (MIT) and fdlibm (Sun's notice), for
    # reproduce and the replicas (2026-11-04).
    "crates/larmorx-core/src/math/sincosf_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/logf_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/expf_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/powf_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/exp_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/log_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/pow_glibc.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-core/src/math/atanf_glibc.rs": "Apache-2.0 AND LicenseRef-fdlibm",
    "crates/larmorx-core/src/math/tanh_glibc.rs": "Apache-2.0 AND LicenseRef-fdlibm",
    "crates/larmorx-core/src/eigen_sym.rs": "Apache-2.0 AND MPL-2.0",
    "crates/larmorx-core/src/lapack_zgees.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_eigen.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_fixed.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_matrix.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_qr.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_svd.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-core/src/vnl_svd_f32.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/btree.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/checksum.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/dataset.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/datatype.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/file.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/filters.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/group.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/heap.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/lib.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/message.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/object.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/superblock.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/alloc.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/btree.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/dense.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/encode.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/gheap.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/mod.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-hdf5/src/write/ohdr.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-image/src/vnl_fft.rs": "Apache-2.0 AND BSD-3-Clause",
    # expat 2.0.1's parser, translated (MIT): the XML parser under GIFTI
    "crates/larmorx-io/src/xml/mod.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-io/src/xml/tok.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-io/src/xml/role.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-io/src/xml/nametab.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-interp/src/vnl.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-interp/src/ndimage/mod.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-interp/src/ndimage/splines.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-interp/src/ndimage/geometric.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-transform/src/nitransforms.rs": "Apache-2.0 AND MIT",
    "crates/larmorx-transform/src/openblas.rs": "Apache-2.0 AND BSD-3-Clause",
    "crates/larmorx-transform/src/resample_series.rs": "Apache-2.0 AND MIT",
    "python/larmorx/ndimage.py": "Apache-2.0 AND BSD-3-Clause",
    "python/larmorx/transforms/chain.py": "Apache-2.0 AND MIT",
    "python/larmorx/transforms/resample.py": "Apache-2.0 AND MIT",
    # Since 2026-11-04 a re-export of larmorx_core::math's copy (no Arm code of its own).
    "crates/larmorx-afni-replica/src/sincosf.rs": "Apache-2.0",
    "crates/larmorx-afni-replica/src/fdlibm.rs": "Apache-2.0 AND SunPro",
}

#: The AFNI replicas' crate and the expressions its files may carry.
AFNI_REPLICA = "crates/larmorx-afni-replica/"
AFNI_REPLICA_EXPRESSIONS = {
    "Apache-2.0",
    "Apache-2.0 AND CC-BY-4.0",
    "Apache-2.0 AND MIT",
    "Apache-2.0 AND SunPro",
}
MCW = "Medical College of Wisconsin"

#: tedana's replica: GPL version 3 only (tedana names no later LGPL version; docs/licensing.md).
TEDANA_REPLICA = "crates-gpl/larmorx-gpl-tedana/"
#: Workbench's replica: Workbench is GPL-2.0-or-later, Qt's XML parser in it GPL-3.0-only.
WORKBENCH_REPLICA = "crates-gpl/larmorx-gpl-workbench/"


#: FreeSurfer's tkregister2_cmdl, under the FreeSurfer/CorTechs agreement: never with FSL's licence.
CORTECHS_REPLICA = "crates-nc/larmorx-nc-tkregister2/"
CORTECHS = "LicenseRef-FreeSurfer-CorTechs"


def family(rel: Path) -> str | None:
    top = rel.parts[0]
    if top in APACHE_DIRS:
        return "apache"
    if top == "crates-gpl":
        return "gpl"
    if top == "crates-nc":
        return "nc"
    if top == "crates-freesurfer":
        return "freesurfer"
    return None


def header(path: Path) -> str | None:
    with path.open(encoding="utf-8") as f:
        for _, line in zip(range(3), f, strict=False):
            m = SPDX.search(line)
            if m:
                return m.group(1)
    return None


def problem(fam: str, expr: str | None) -> str | None:
    if expr is None:
        return "no SPDX-License-Identifier in the first 3 lines"
    if fam == "apache" and ("Apache-2.0" not in expr or "GPL" in expr or "FSL" in expr):
        return f"'{expr}' is not an Apache-2.0 expression"
    if fam == "gpl" and not expr.startswith("GPL-3.0-or-later"):
        return f"'{expr}' does not start with GPL-3.0-or-later"
    if fam == "nc" and "LicenseRef-FSL" not in expr:
        return f"'{expr}' does not name LicenseRef-FSL"
    if fam == "freesurfer" and "LicenseRef-FreeSurfer" not in expr:
        return f"'{expr}' does not name LicenseRef-FreeSurfer"
    return None


def cortechs_problem(rel: str, expr: str | None) -> str | None:
    """CorTechs' terms on every file of their one program, and on no other file."""
    if expr is None:
        return None
    inside = rel.startswith(CORTECHS_REPLICA)
    if inside and expr != CORTECHS:
        return f"'{expr}' is not {CORTECHS}"
    if not inside and "CorTechs" in expr:
        return f"'{expr}': CorTechs' code belongs in {CORTECHS_REPLICA}"
    return None


def afni_replica_problem(path: Path, rel: str, expr: str | None) -> str | None:
    """CC BY 4.0 only in the AFNI replicas' crate, and there in every file whose header names the
    Medical College of Wisconsin's code; that crate's other expressions from its short list."""
    if expr is None:
        return None
    if not rel.startswith(AFNI_REPLICA):
        return f"'{expr}': CC BY 4.0 code belongs in {AFNI_REPLICA}" if "CC-BY" in expr else None
    if expr not in AFNI_REPLICA_EXPRESSIONS:
        return f"'{expr}' is not one of {sorted(AFNI_REPLICA_EXPRESSIONS)}"
    with path.open(encoding="utf-8") as f:
        head = "".join(line for _, line in zip(range(24), f, strict=False))
    if MCW in head and "Major portions" in head and expr != "Apache-2.0 AND CC-BY-4.0":
        return f"'{expr}': the header names {MCW}'s code, so 'Apache-2.0 AND CC-BY-4.0'"
    return None


def add_header(path: Path, expr: str) -> None:
    text = path.read_text(encoding="utf-8")
    line = f"{SUFFIXES[path.suffix]} SPDX-License-Identifier: {expr}\n"
    if text.startswith("#!"):
        first, _, rest = text.partition("\n")
        text = f"{first}\n{line}{rest}"
    else:
        text = line + text
    path.write_text(text, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--fix", action="store_true", help="add missing Apache-2.0 headers")
    args = parser.parse_args()
    bad = []
    for path in sorted(ROOT.rglob("*")):
        rel = path.relative_to(ROOT)
        if path.suffix not in SUFFIXES or not path.is_file() or SKIP_PARTS & set(rel.parts):
            continue
        fam = family(rel)
        if fam is None:
            continue
        expr = header(path)
        if args.fix and expr is None and fam == "apache":
            add_header(path, MIXED.get(rel.as_posix(), "Apache-2.0"))
            expr = header(path)
        if fam == "gpl" and rel.as_posix().startswith(TEDANA_REPLICA):
            msg = None if expr == "GPL-3.0-only" else f"'{expr}' is not GPL-3.0-only"
        elif rel.as_posix().startswith(WORKBENCH_REPLICA) and expr == "GPL-3.0-only":
            msg = None
        elif fam == "nc" and expr is not None and rel.as_posix().startswith(CORTECHS_REPLICA):
            msg = None  # cortechs_problem below
        else:
            msg = problem(fam, expr)
        msg = msg or cortechs_problem(rel.as_posix(), expr)
        if msg is None and rel.as_posix() in MIXED and expr != MIXED[rel.as_posix()]:
            msg = f"'{expr}' should be '{MIXED[rel.as_posix()]}'"
        if msg is None and fam == "apache":
            msg = afni_replica_problem(path, rel.as_posix(), expr)
        if msg:
            bad.append(f"{rel.as_posix()}: {msg}")
    for line in bad:
        print(line)
    if bad:
        print(f"{len(bad)} file(s) without a correct SPDX header (docs/licensing.md)")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
