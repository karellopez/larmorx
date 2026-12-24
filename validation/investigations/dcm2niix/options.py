# SPDX-License-Identifier: Apache-2.0
"""Every option of dcm2niix with the port's state beside it: the table in ``docs/dcm2niix.md``.

    python -P validation/investigations/dcm2niix/options.py            write the table
    python -P validation/investigations/dcm2niix/options.py --check    fail when it is not up to date

The options are read from the program's own source (the workspace's ``tags/dcm2niix-v1.0.20241211``):
the arguments ``main_console.cpp`` compares with, the file-name codes of ``nii_createFilename``, the
settings file's keys, the environment variables and the build's own options. ``options.toml`` holds,
for each, what it does and the port's state; an option of the source without an entry there, or an
entry the source does not have, is an error. Without the source only the table is checked.
"""

from __future__ import annotations

import os
import re
import sys
import tomllib
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DOC = ROOT / "docs/dcm2niix.md"
BEGIN, END = "<!-- options: begin (options.py) -->", "<!-- options: end -->"
KINDS = {
    "option": "Arguments",
    "name": "File-name codes (`-f`)",
    "setting": "The settings file (`~/.dcm2nii.ini`; on Windows the registry)",
    "environment": "Environment variables",
    "build": "Build options (what the program is compiled with)",
}


def source() -> Path | None:
    workspace = Path(os.environ.get("LARMORX_WORKSPACE", ROOT.parent))
    folder = workspace / "tags/dcm2niix-v1.0.20241211/console"
    return folder if folder.is_dir() else None


def found(folder: Path) -> dict[str, list[str]]:
    """The options the source knows, per kind."""
    text = (folder / "main_console.cpp").read_text("latin-1")
    main = text[text.index("int main(") :]
    options = [f"-{c}" for c in re.findall(r"argv\[i\]\[1\] == '(\w)'", main)]
    options += [f"-b{c}" for c in re.findall(r"argv\[i\]\[2\] == '(\w)'", main)]
    options += re.findall(r'strcmp\(argv\[i\], "(--[\w-]+)"\)', main)
    options.append("-1..-9")
    batch = (folder / "nii_dicom_batch.cpp").read_text("latin-1")
    names = batch[
        batch.index("int nii_createFilename(") : batch.index("void nii_createDummyFilename(")
    ]
    cmake = (folder / "CMakeLists.txt").read_text("latin-1")
    everything = "".join(p.read_text("latin-1") for p in sorted(folder.glob("*.cpp")))
    return {
        "option": list(dict.fromkeys(options)),
        "name": [f"%{c.lower()}" for c in dict.fromkeys(re.findall(r"f == '(\w)'", names))],
        "setting": list(dict.fromkeys(re.findall(r'strcmp\(Setting, "(\w+)"\)', batch))),
        "environment": list(dict.fromkeys(re.findall(r'getenv\("(\w+)"\)', everything))),
        "build": re.findall(r"option\((\w+)", cmake),
    }


def table(entries: dict[str, dict]) -> str:
    states = Counter(
        e["state"].split(":")[0].split(" (")[0] for kind in entries.values() for e in kind.values()
    )
    counts = ", ".join(f"{n} {state}" for state, n in states.most_common())
    out = [BEGIN, f"{sum(states.values())} entries: {counts}.", ""]
    for kind, title in KINDS.items():
        out += [f"**{title}**", "", "| | What it does | The port |", "|---|---|---|"]
        out += [f"| `{name}` | {e['what']} | {e['state']} |" for name, e in entries[kind].items()]
        out.append("")
    return "\n".join([*out, END])


def main() -> int:
    entries = tomllib.loads((HERE / "options.toml").read_text("utf-8"))
    folder = source()
    bad = 0
    for kind, names in (found(folder) if folder else {}).items():
        for name in names:
            if name not in entries[kind]:
                print(f"options.toml has no {kind} {name}")
                bad += 1
        for name in entries[kind]:
            if name not in names:
                print(f"the source has no {kind} {name}")
                bad += 1
    text = DOC.read_text("utf-8")
    begin, end = text.index(BEGIN), text.index(END) + len(END)
    new = text[:begin] + table(entries) + text[end:]
    if "--check" in sys.argv:
        if new != text:
            print(f"{DOC.relative_to(ROOT)}: the options' table is not up to date")
            bad += 1
    else:
        DOC.write_text(new, "utf-8")
    return min(bad, 1)


if __name__ == "__main__":
    sys.exit(main())
