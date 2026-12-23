# SPDX-License-Identifier: LicenseRef-FreeSurfer
"""recon-all's flags and first settings as tables: `src/recon_all/flags.rs` and `defaults.rs`, made from
the script itself.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's script).

Reads the `case` blocks between `parse_args:` and the `default:` of FreeSurfer 8.2.0's
`scripts/recon-all` and writes one table row per block: its names, how many arguments it asks for, and
what it does, step by step. A block that only sets variables is a row of plain steps; any other names a
function of `src/recon_all/special.rs`, written by hand. The settings are the `set` lines before the
script reads its arguments. `--check` compares the committed files with new ones.

    python -P validation/probes/fs-recon-all/flags.py [--check]
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
DIR = REPO / "crates-freesurfer/larmorx-freesurfer-recon/src/recon_all"

HEAD = """// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's flags (`scripts/recon-all` 6033-8198), a row each: made from the script by
//! `validation/probes/fs-recon-all/flags.py` (its `--check` compares), never edited by hand.
//! What a row's steps mean: [`Step`]; the flags with a function of their own: `special.rs`.

use super::parse::{Flag, Special, Step};

use Step::{Call, Env, Off, On, Say, Set, Take, Take3, TakeEnv, Unset};

/// Every flag, in the script's order.
#[rustfmt::skip]
pub const FLAGS: &[Flag] = &[
"""

SETTINGS_HEAD = """// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's settings before it reads its arguments (`scripts/recon-all` 16-401): made from the
//! script by `validation/probes/fs-recon-all/flags.py` (its `--check` compares), never edited by hand.
//! `$FREESURFER_HOME` stands for the variable's value. The parameters of `recon-config.yaml` come after
//! them (`rca-config`).

/// Each setting's name and words, in the script's order (a repeated name keeps the last).
#[rustfmt::skip]
pub const SETTINGS: &[(&str, &[&str])] = &[
"""


def script() -> list[str]:
    ws = REPO
    while not (ws / "tags" / "freesurfer-8.2.0").is_dir():
        ws = ws.parent
    return (ws / "tags/freesurfer-8.2.0/scripts/recon-all").read_text().split("\n")


def settings() -> str:
    lines = script()
    lines = lines[: next(i for i, x in enumerate(lines) if x.startswith("setenv LANG C"))]
    text = "\n".join(lines).replace("\\\n", " ").split("\n")
    rows: dict[str, str] = {}
    left = []
    for raw in text:
        line = re.sub(r"(^|\s)#.*$", "", raw).strip().rstrip(";").strip()
        m = re.match(r'set\s+(\w+)\s*=\s*(\(.*\)|"[^"]*"|\S+)$', line)
        if not m or "`" in line:
            if line.startswith("set "):
                left.append(line)
            continue
        value = m.group(2)
        if value.startswith("("):
            ws = words(value[1:-1])
        else:
            ws = [value.strip('"').replace("${FREESURFER_HOME}", "$FREESURFER_HOME")]
        rows.pop(m.group(1), None)
        rows[m.group(1)] = quoted(ws)
    print("settings by hand:", "; ".join(left))
    return SETTINGS_HEAD + "".join(f'    ("{k}", {v}),\n' for k, v in rows.items()) + "];\n"


def source() -> list[str]:
    text = script()
    a = text.index("parse_args:")
    b = next(i for i in range(a, len(text)) if text[i].strip() == "default:" and "case" not in text[i]
             and "unrecognized." in "".join(text[i : i + 3]))  # fmt: skip
    # (the -watershed flag has a default of its own, with another message)
    while "Flag $flag unrecognized" not in "".join(text[b : b + 3]):
        b += 1
    return text[a:b]


def blocks(lines: list[str]) -> list[tuple[list[str], list[str]]]:
    """(the names, the lines) of each case block; a block without `breaksw` holds the next one's too."""
    out: list[tuple[list[str], list[str]]] = []
    names: list[str] = []
    body: list[str] = []
    depth = 0
    falls = 0

    def close(final: bool) -> None:
        nonlocal names, body, falls
        if names:
            for _, b in out[len(out) - falls :]:
                b.extend(body)
            out.append((names, body[:]))
            falls = 0 if final else falls + 1
        names, body = [], []

    for raw in lines:
        line = re.sub(r"(^|\s)#.*$", "", raw).strip().rstrip(";").strip()
        if not line:
            continue
        m = re.match(r'case "(.*?)":?$', line)
        if m and depth == 0:
            if body:
                close(False)
            names.append(m.group(1))
            continue
        if line.startswith("switch(") and names:
            depth += 1
        if line == "endsw":
            depth -= 1
        if depth == 0 and re.search(r"(^|;\s*)breaksw$", line):
            line = re.sub(r";?\s*breaksw$", "", line).strip().rstrip(";").strip()
            if line:
                body.append(line)
            close(True)
            continue
        if names:
            body.append(line)
    return out


def words(text: str) -> list[str]:
    return [w.strip('"') for w in text.strip().split()]


def quoted(ws: list[str]) -> str:
    return (
        "&[" + ", ".join('"' + w.replace("\\", "\\\\").replace('"', '\\"') + '"' for w in ws) + "]"
    )


def camel(flag: str) -> str:
    return "".join(p.capitalize() for p in re.split(r"[^A-Za-z0-9]+", flag) if p)


def row(names: list[str], body: list[str]) -> str:
    steps: list[str] = []
    needs = 0
    left = body[:]
    special = False
    while left:
        parts = [p.strip() for p in left.pop(0).split(";") if p.strip()]
        for p in parts:
            m = re.match(r"if\s*\(\s*\$#argv\s*<\s*(\d)\s*\)\s*goto arg(\d)err$", p)
            if m:
                needs = int(m.group(1))
                special |= m.group(1) != m.group(2)
                continue
            m = re.match(r"set\s+(\w+)\s*=\s*\(\s*\$argv\[1\]\s+\$argv\[2\]\s+\$argv\[3\]\s*\)$", p)
            if m:
                steps.append(f'Take3("{m.group(1)}")')
                continue
            m = re.match(r'set\s+(\w+)\s*=\s*\(?\s*((?:-\w+ )?)"?\$argv\[1\]"?\s*\)?$', p)
            if m:
                before = m.group(2).strip()
                steps.append(f'Take("{m.group(1)}", "{before}")')
                continue
            m = re.match(r"setenv\s+(\w+)\s+\$argv\[1\]$", p)
            if m:
                steps.append(f'TakeEnv("{m.group(1)}")')
                continue
            if p == "shift":
                continue
            m = re.match(r"set\s+(\w+)\s*=\s*\((.*)\)$", p) or re.match(
                r"set\s+(\w+)\s*=\s*([^\s$`()]+)$", p
            )
            if m and "$" not in m.group(2) and "`" not in m.group(2):
                ws = words(m.group(2))
                if ws == ["1"] or ws == ["0"]:
                    kind = "On" if ws == ["1"] else "Off"
                    if steps and steps[-1].startswith(kind + "("):
                        steps[-1] = steps[-1][:-2] + f', "{m.group(1)}"])'
                    else:
                        steps.append(f'{kind}(&["{m.group(1)}"])')
                else:
                    steps.append(f'Set("{m.group(1)}", {quoted(ws)})')
                continue
            m = re.match(r"setenv\s+(\w+)(?:\s+([^\s$`]+))?$", p)
            if m:
                steps.append(f'Env("{m.group(1)}", "{m.group(2) or ""}")')
                continue
            m = re.match(r"unsetenv\s+(\w+)$", p)
            if m:
                steps.append(f'Unset("{m.group(1)}")')
                continue
            m = re.match(r'echo "([^"$`\\]*)"$', p)
            if m:
                steps.append(f'Say("{m.group(1)}")')
                continue
            special = True
    if special:
        steps = [f"Call(Special::{camel(names[0])})"]
    return f"    Flag {{ names: {quoted(names)}, needs: {needs}, does: &[{', '.join(steps)}] }},\n"


def main(argv: list[str]) -> int:
    rows = [row(n, b) for n, b in blocks(source())]
    wrong = 0
    for name, text in {
        "flags.rs": HEAD + "".join(rows) + "];\n",
        "defaults.rs": settings(),
    }.items():
        cmd = ["rustfmt", "--edition", "2024"]
        text = subprocess.run(cmd, input=text, capture_output=True, text=True).stdout or text
        if "--check" in argv:
            same = (DIR / name).read_text() == text
            wrong += not same
            print(f"{name}: {'' if same else 'NOT '}the script's")
        else:
            (DIR / name).write_text(text)
    if "--check" in argv:
        return int(wrong > 0)
    text = "".join(rows)
    special = sorted(set(re.findall(r"Special::(\w+)", text)))
    print(
        f"{len(rows)} rows, {sum(len(n) for n, _ in blocks(source()))} names; by hand: {' '.join(special)}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
