# SPDX-License-Identifier: Apache-2.0
"""Make the source distribution of larmorx-nc, larmorx-gpl or larmorx-nc-tkregister2.

`maturin sdist` cannot make it in `crates-nc/` or `crates-gpl/`: their crates use the root
workspace's crates by path (`../crates/larmorx-core`, ...), so maturin roots the sdist at the
repository and then puts both workspaces' `Cargo.toml` at the same place ("File ... was already
added"). Here the repository's tracked files that a build can need (the root workspace's manifests,
`crates/`, the companion's directory, the licences) are copied into a staging directory, with the
companion's `pyproject.toml` moved to its root and every path in it given the companion's
directory as prefix; `maturin sdist` there makes an sdist that builds the same program, with the
wheel data and every licence file, FSL's original source for larmorx-nc included.

`crates-nc/` holds two packages under licences that never meet: larmorx-nc (FSL's) and
larmorx-nc-tkregister2 (CorTechs', on FreeSurfer's library crates). Each one's staging copy has its
own crates only: the workspace's `members` without the other's, and `Cargo.lock` cut to what is
left by cargo itself, every package kept at the version and checksum of the repository's.

The files are taken from the working tree (``git ls-files``: tracked files only, as they are now),
so that a description rewritten for PyPI before the build (`scripts/release/pypi_readme.py`) is the
one packaged. The sdist is checked afterwards: the companion's licences, notices and the sources of
its program's crates (for larmorx-nc FSL's original source and the wheel data too) are in it, and
nothing of what is never distributed (`crates-gpl/tools/`, the verification tools) or of the other
package.

Usage:
    python -P scripts/release/companion_sdist.py nc --out dist [--maturin PATH]
    python -P scripts/release/companion_sdist.py gpl --out dist
    python -P scripts/release/companion_sdist.py tkregister2 --out dist
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
#: What the staging copy holds besides the companion's directory.
SHARED = ("Cargo.toml", "Cargo.lock", "LICENSE", "NOTICE", "LICENSES/", "crates/")
#: ... and besides: FreeSurfer's library crates, which larmorx-nc-tkregister2 links.
ALSO = {"nc": (), "gpl": (), "tkregister2": ("crates-freesurfer/",)}
#: Each package's directory (its pyproject.toml's) and its Cargo workspace's.
DIRECTORY = {
    "nc": "crates-nc",
    "gpl": "crates-gpl",
    "tkregister2": "crates-nc/larmorx-nc-tkregister2",
}
WORKSPACE = {"nc": "crates-nc", "gpl": "crates-gpl", "tkregister2": "crates-nc"}
#: The crates of ``crates-nc`` that are larmorx-nc-tkregister2's; the others are larmorx-nc's.
TKREGISTER2 = ("larmorx-nc-tkregister2",)
#: Files of the companion's directory each sdist must hold (globs relative to it), and those it
#: must not (never distributed).
REQUIRED = {
    "nc": (
        "LICENSE",
        "NOTICE",
        "PYPI.md",
        "LICENSES/*",
        "Cargo.toml",
        "Cargo.lock",
        "fsl-source/**/*",
        "wheel-data/**/*",
        "larmorx-nc-[a-s]*/Cargo.toml",
        "larmorx-nc-[a-s]*/src/**/*",
        "larmorx-nc-topup/Cargo.toml",
        "larmorx-nc-topup/src/**/*",
        # the program's version in PEP 440's form (it includes crates/larmorx-core/src/pep440.rs)
        "larmorx-nc-cli/build.rs",
    ),
    "gpl": (
        "LICENSE",
        "NOTICE",
        "PYPI.md",
        # The program's licences (LICENSES/LGPL-2.1.txt is the verification tools' glibc text).
        "LICENSES/LGPL-2.1-tedana.txt",
        "LICENSES/Apache-2.0.txt",
        "LICENSES/NOTICE-larmorx.txt",
        "LICENSES/third-party-rust.txt",
        "Cargo.toml",
        "Cargo.lock",
        "larmorx-gpl-*/Cargo.toml",
        "larmorx-gpl-*/src/**/*",
        # the program's version in PEP 440's form (it includes crates/larmorx-core/src/pep440.rs)
        "larmorx-gpl-cli/build.rs",
    ),
    "tkregister2": (
        "LICENSE",
        "NOTICE",
        "PYPI.md",
        "LICENSES/*",
        "Cargo.toml",
        "PROVENANCE.md",
        "src/*",
        # the program's version in PEP 440's form (it includes crates/larmorx-core/src/pep440.rs)
        "build.rs",
    ),
}
#: What an sdist must not hold (prefixes of its paths, from the repository's root).
FORBIDDEN = {
    "nc": ("crates-nc/larmorx-nc-tkregister2/", "crates-freesurfer/"),
    "gpl": ("crates-gpl/tools/",),
    # (FSL's code and data: every directory of crates-nc but the package's own)
    "tkregister2": ("crates-nc/fsl-source/", "crates-nc/wheel-data/", "crates-nc/LICENSE"),
}


def git(*args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True,
        encoding="utf-8",
    ).stdout  # fmt: skip


def tracked() -> list[str]:
    return [p for p in git("ls-files", "-z").split("\0") if p]


def staged_pyproject(text: str, sub: str) -> str:
    """The companion's pyproject.toml with its paths relative to the repository's root."""

    def prefix(m: re.Match[str]) -> str:
        return f'{m.group(1)}"{sub}/{m.group(2)}"'

    text = re.sub(r'(?m)^(readme = )"([^"]+)"', prefix, text)
    text = re.sub(r'(?m)^(manifest-path = )"([^"]+)"', prefix, text)
    text = re.sub(r'(?m)^(data = )"([^"]+)"', prefix, text)
    text = re.sub(r'(\{ ?path = )"([^"]+)"', prefix, text)

    def files(m: re.Match[str]) -> str:
        return m.group(1) + re.sub(r'"([^"]+)"', rf'"{sub}/\1"', m.group(2)) + m.group(3)

    # (the list ends at a line that begins with "]": a glob may hold a range, "[a-s]")
    return re.sub(r"(?s)(\nlicense-files = \[)(.*?)(\n\])", files, text)


def others_crate(pkg: str, rel: str) -> bool:
    """Whether ``rel`` is a file of ``crates-nc`` that belongs to the other package there."""
    parts = rel.split("/")
    if parts[0] != "crates-nc" or pkg == "gpl":
        return False
    mine = len(parts) > 2 and parts[1] in TKREGISTER2
    if pkg == "tkregister2":  # besides its directory, the workspace's two files
        return not (mine or rel in ("crates-nc/Cargo.toml", "crates-nc/Cargo.lock"))
    return mine


#: The head of the workspace's manifest in larmorx-nc-tkregister2's sdist (the repository's
#: speaks of FSL's crates).
TKREGISTER2_HEAD = """\
# SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
# The Cargo workspace of larmorx-nc-tkregister2's source distribution: the program and, by path,
# FreeSurfer's library crates (../crates-freesurfer/, FreeSurfer's licence) and larmorx's
# (../crates/, Apache-2.0). Cut from the repository's crates-nc/Cargo.toml by
# scripts/release/companion_sdist.py.
"""


def own_members(pkg: str, text: str) -> str:
    """``crates-nc/Cargo.toml`` with the members of ``pkg`` only."""
    if pkg == "tkregister2":
        text = TKREGISTER2_HEAD + text[text.index("[workspace]\n") :]
        text = text.replace(
            'license = "LicenseRef-FSL"', 'license = "LicenseRef-FreeSurfer-CorTechs"'
        )
    m = re.search(r"(?s)(\nmembers = \[\n)(.*?)(\n\]\n)", text)
    if m is None:
        raise ValueError("crates-nc/Cargo.toml has no `members = [...]` list")
    kept = [
        line
        for line in m[2].splitlines()
        if (line.strip().strip('",').split("/")[0] in TKREGISTER2) == (pkg == "tkregister2")
    ]
    return text[: m.start(2)] + "\n".join(kept) + text[m.end(2) :]


def lock_entries(text: str) -> set[tuple[str, str, str]]:
    """The packages of a ``Cargo.lock``: (name, version, checksum)."""
    return {
        (p["name"], p["version"], p.get("checksum", ""))
        for p in tomllib.loads(text).get("package", [])
    }


def split_workspace(pkg: str, workspace: Path) -> None:
    """The staged ``crates-nc`` cut to the package's own crates: its manifest and its lock file
    (cargo drops the packages nothing needs any more; it may change no other)."""
    manifest, lock = workspace / "Cargo.toml", workspace / "Cargo.lock"
    manifest.write_bytes(own_members(pkg, manifest.read_text(encoding="utf-8")).encode("utf-8"))
    before = lock_entries(lock.read_text(encoding="utf-8"))
    command = ["cargo", "metadata", "--format-version", "1", "--manifest-path", str(manifest)]
    for extra in (["--offline"], []):  # the crates' cache first, else crates.io
        done = subprocess.run([*command, *extra], capture_output=True, text=True, check=False)
        if done.returncode == 0:
            break
    else:
        raise RuntimeError(f"cargo metadata in the staged workspace: {done.stderr.strip()}")
    added = lock_entries(lock.read_text(encoding="utf-8")) - before
    if added:
        raise RuntimeError(f"cargo changed the staged Cargo.lock: {sorted(added)}")


def stage(pkg: str, where: Path) -> Path:
    """Copy what the build needs into ``where``; returns the staging root."""
    sub, workspace = DIRECTORY[pkg], WORKSPACE[pkg]
    wanted = (*SHARED, *ALSO[pkg], f"{workspace}/")
    for rel in tracked():
        if not any(rel == w or (w.endswith("/") and rel.startswith(w)) for w in wanted):
            continue
        if others_crate(pkg, rel):
            continue
        src = ROOT / rel
        if not src.is_file():
            continue  # deleted in the working tree
        dst = where / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    pyproject = where / sub / "pyproject.toml"
    (where / "pyproject.toml").write_bytes(
        staged_pyproject(pyproject.read_text(encoding="utf-8"), sub).encode("utf-8")
    )
    pyproject.unlink()
    if workspace == "crates-nc":
        split_workspace(pkg, where / workspace)
    return where


def glob_regex(pattern: str) -> re.Pattern[str]:
    """A glob of ``/``-separated paths as a regular expression: ``**/`` any directories, ``*``
    any name part, ``[a-s]`` a character of the range (Python 3.12's ``PurePath.match`` has no
    recursive ``**``)."""
    out = ""
    for part in re.split(r"(\*\*/|\*|\[\w-\w\])", pattern):
        known = {"**/": "(?:[^/]+/)*", "*": "[^/]*"}
        out += part if part.startswith("[") else known.get(part, re.escape(part))
    return re.compile(out + r"\Z")


def check_sdist(pkg: str, sdist: Path) -> list[str]:
    """What the sdist lacks or must not hold; empty if complete."""
    sub = DIRECTORY[pkg]
    with tarfile.open(sdist) as tar:
        held = {n.split("/", 1)[1] for n in tar.getnames() if "/" in n}
    problems = []
    for pattern in REQUIRED[pkg]:
        rx = glob_regex(f"{sub}/{pattern}")
        want = {rel for rel in tracked() if rx.match(rel)}
        if not want:
            problems.append(f"no tracked file matches {sub}/{pattern}")
        problems += [f"missing {rel}" for rel in sorted(want - held)]
    for prefix in FORBIDDEN[pkg]:
        problems += [
            f"not this package's, but in it: {n}" for n in sorted(held) if n.startswith(prefix)
        ]
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "package",
        choices=sorted(REQUIRED),
        help="nc (larmorx-nc), gpl (larmorx-gpl) or tkregister2 (larmorx-nc-tkregister2)",
    )
    parser.add_argument("--out", type=Path, required=True, help="where the sdist is written")
    parser.add_argument(
        "--maturin", default="maturin", help="the maturin program (default: maturin)"
    )
    args = parser.parse_args(argv)
    sub = DIRECTORY[args.package]
    name = tomllib.loads((ROOT / sub / "pyproject.toml").read_text(encoding="utf-8"))["project"][
        "name"
    ]
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    before = set(out.glob("*.tar.gz"))
    with tempfile.TemporaryDirectory(prefix=f"larmorx-{args.package}-sdist-") as tmp:
        root = stage(args.package, Path(tmp))
        result = subprocess.run([args.maturin, "sdist", "--out", str(out)], cwd=root, check=False)
        if result.returncode != 0:
            print(f"companion_sdist: maturin sdist failed for {name}", file=sys.stderr)
            return result.returncode
    made = (
        sorted(set(out.glob("*.tar.gz")) - before)
        or sorted(out.glob(f"{name.replace('-', '_')}-*.tar.gz"), key=lambda p: p.stat().st_mtime)[
            -1:
        ]
    )
    if not made:
        print(f"companion_sdist: no sdist of {name} in {out}", file=sys.stderr)
        return 1
    problems = check_sdist(args.package, made[-1])
    for p in problems:
        print(f"companion_sdist: {made[-1].name}: {p}", file=sys.stderr)
    if not problems:
        print(f"companion_sdist: {made[-1]} (complete)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
