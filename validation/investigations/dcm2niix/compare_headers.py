# SPDX-License-Identifier: Apache-2.0
"""Compare larmorx's DICOM header reader with dcm2niix's, field by field.

    python -P validation/investigations/dcm2niix/compare_headers.py [--data FOLDER ...] [options]

Every file of the folders goes through the harness built from dcm2niix's own release
(``scripts/build_dcm2niix_oracle.sh``) and through larmorx's reader
(``cargo build --release -p larmorx-dcm2niix --example header_fields``). Compared: every field of
the program's structures, floating point by its bits, and what both print; with ``--image`` also each
valid file's NIfTI header and a hash of each slice, as loaded, scaled and turned. The harness runs twice,
the second time with its uninitialised memory filled with a pattern: a field that differs between
the two runs was never set by the program and is counted apart.

``--theirs <oracle>/bin/header_dump_fs82 --freesurfer`` compares with FreeSurfer 8.2.0's own library.

``--reproduce`` (the default) compares larmorx with the defects reproduced; ``--fix`` counts, per
defect, the files a correction changes. ``--freesurfer`` compares the reader as FreeSurfer builds it,
``--verbose N`` what it prints then, ``--per-folder N`` at most N files of each folder, evenly
spread. Exit status 1 when a file differs.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import itertools
import os
import re
import subprocess
import sys
from pathlib import Path

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
SKIPPED = (".json", ".bval", ".bvec", ".md", ".sh", ".bat", ".txt", ".py", ".gz", ".tsv", ".yml")

# Defects by which the program's answer is other memory of its own; the second in the voxels only.
HEADER_MEMORY = {"DCM-13", "DCM-19", "DCM-21", "DCM-41"}
VOXEL_MEMORY = {"DCM-26", "DCM-30", "DCM-31", "DCM-34", "DCM-39"}
# ... which leave values of the header or of a frame unset, and so of the image made with them.
OTHER = {"DCM-11", "DCM-18", "DCM-20", "DCM-38"}


def files(folders: list[Path], most: int) -> list[Path]:
    found = []
    for root in folders:
        by_folder = collections.defaultdict(list)
        for path in sorted(p for p in root.rglob("*") if p.is_file()):
            if path.suffix.lower() not in SKIPPED and path.name[0] != ".":
                by_folder[path.parent].append(path)
        for group in by_folder.values():
            if most and len(group) > most:
                group = [group[round(i * (len(group) - 1) / (most - 1))] for i in range(most)]
            found += dict.fromkeys(group)
    return found


def run(command: list[str], batch: list[Path], perturb: int = 0) -> dict[str, tuple]:
    """Per file: what was printed on each stream, and the fields in order."""
    env = dict(os.environ)
    if perturb:  # without the small blocks' cache, which would hand them out unfilled
        env |= {"MALLOC_PERTURB_": str(perturb), "GLIBC_TUNABLES": "glibc.malloc.tcache_count=0"}
    names = "".join(f"{p}\n" for p in batch).encode()
    try:
        most = 120 + 2 * len(batch)  # a damaged frame's length can send the program round for ever
        done = subprocess.run(command, input=names, capture_output=True, env=env, timeout=most)
    except subprocess.TimeoutExpired:
        return {"": ("no end", len(batch), b"")}
    if done.returncode != 0:
        return {"": (done.returncode, len(batch), done.stderr[-300:])}
    out = {}
    errors = {}
    for part in re.split(rb"^=== ", done.stderr, flags=re.M)[1:]:
        name, _, rest = part.partition(b"\n")
        lines = [x for x in rest.splitlines(True) if not x.startswith(b"larmorx: ")]
        noted = [x.decode() for x in rest.splitlines() if x.startswith(b"larmorx: ")]
        errors[name] = (b"".join(lines), noted)
    for part in re.split(rb"^=== ", done.stdout, flags=re.M)[1:]:
        name, _, rest = part.partition(b"\n")
        printed, _, fields = rest.partition(b"--- fields\n")
        fields, _, image = fields.partition(b"--- image\n")
        pairs = [line.partition(" ")[::2] for line in fields.decode().splitlines()]
        out[name.decode()] = (printed + image, *errors[name], pairs)
    return out


def compare(batch: list[Path], args: argparse.Namespace) -> tuple:
    home = args.oracle / "bin"
    name = "header_dump_fs" if args.freesurfer else "header_dump"
    options = ["--verbose", str(args.verbose), "--compress", str(int(args.jpeg2000))]
    options += ["--ignore-trigger-times", str(int(args.ignore_trigger_times))]
    options += ["--image", str(int(args.image)), "--volumes", str(int(not args.no_volumes))]
    port = [str(args.port), *options, "--freesurfer", str(int(args.freesurfer))]
    zeros = run([str(home / name), *options], batch)
    theirs = run([str(args.theirs), *options], batch) if args.theirs else zeros
    pattern = run([str(home / f"{name}_pattern"), *options], batch, 165)
    ours = run([*port, "--reproduce", str(int(not args.fix))], batch)
    unset, different, noted, same = collections.Counter(), [], collections.Counter(), 0
    if any("" in of for of in (zeros, theirs, pattern, ours)):
        if len(batch) == 1:
            if "" in ours:
                return unset, [(str(batch[0]), [("larmorx ended", ours[""])])], noted, 0
            return unset, [], collections.Counter({"the program crashed": 1}), 0
        half = len(batch) // 2  # the file that ended it, by halves
        results = [compare(part, args) for part in (batch[:half], batch[half:])]
        for u, d, n, s in results:
            unset, different, noted, same = unset + u, different + d, noted + n, same + s
        return unset, different, noted, same
    for path in map(str, batch):
        z, a, p, b = zeros[path], theirs[path], pattern[path], ours[path]
        changed, masked = [], set()
        for what, i in (("printed", 0), ("errors", 1)):
            for line in itertools.zip_longest(*(t[i].splitlines() for t in (a, b, z, p))):
                if line[0] == line[1]:
                    continue
                if line[2] == line[3]:
                    first, second = (v or b"" for v in line[:2])
                    pairs = enumerate(zip(first, second, strict=False))
                    at = next((k for k, c in pairs if c[0] != c[1]), 0)
                    show = [
                        v[:40] + b" ... " + v[max(40, at - 8) : at + 40] if at > 40 else v
                        for v in (first, second)
                    ]
                    changed.append((what, *show))
                    break
                first, *others = (v or b"" for v in line)
                name = first.split(b" ")[1].split(b"[")[0].decode() if first[:1] == b"@" else what
                masked.add(name)
                if len({len(first), *map(len, others)}) == 1 and len(first) > 700:
                    # A NIfTI header, byte by byte: some of it was set.
                    at = [
                        k
                        for k, c in enumerate(zip(first, *others, strict=True))
                        if c[0] != c[1] and c[2] == c[3]
                    ]
                    if at:
                        changed.append((name, f"byte {(at[0] - len(name) - 3) // 2}"))
        said, found, zero, filled = (dict(t[3]) for t in (a, b, z, p))
        for field in dict.fromkeys([*said, *found]):
            if said.get(field) == found.get(field):
                continue
            if zero.get(field) != filled.get(field):
                unset[re.sub(r"\[\d+\]", "", field)] += 1
            else:
                changed.append((field, said.get(field), found.get(field)))
        if changed and len(batch) > 1 and not args.fix:
            # Memory left by the file before it? Alone, the program begins with none.
            u, changed, _, _ = compare([Path(path)], args)
            unset["a value of the file read before"] += not changed
            changed = changed[0][1] if changed else []
        ids = {m.group() for line in b[2] if (m := re.search(r"DCM-\d+", line))}
        noted.update(ids)
        unset.update(f"a line of {name}" for name in masked)
        if masked - {"printed", "errors"} and not ids & (HEADER_MEMORY | VOXEL_MEMORY | OTHER):
            unset["an image, no defect noted: " + path] += 1
        # (DCM-31: a Huffman table of 32 codes and more goes on printing what it reads, and where a
        # stream that is too short "ends" depends on the bytes behind it: twice the same file, two ends.)
        memory = re.compile(r"b'@ |DHT combination|JPEG ends \d+@")
        voxels = all(memory.search(str(row[1:])) for row in changed)
        for kinds, only in ((HEADER_MEMORY, True), (VOXEL_MEMORY, voxels)):
            if changed and only and ids & kinds:  # memory of the program's own, noted
                unset["other memory (" + ", ".join(sorted(ids & kinds)) + ")"] += 1
                changed = []
        if changed:
            different.append((path, changed))
        else:
            same += 1
    return unset, different, noted, same


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    inputs = WORKSPACE / "oracles/inputs/dcm2niix"
    ap.add_argument("--data", nargs="+", type=Path, default=[inputs / "qa"])
    ap.add_argument("--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/header_fields")
    ap.add_argument("--theirs", type=Path, help="another build of the harness to compare with")
    ap.add_argument("--fix", action="store_true")
    ap.add_argument("--reproduce", action="store_true", help="the default")
    ap.add_argument("--freesurfer", action="store_true")
    ap.add_argument("--jpeg2000", action="store_true")
    ap.add_argument("--ignore-trigger-times", action="store_true")
    ap.add_argument("--image", action="store_true", help="the NIfTI headers and the voxels too")
    ap.add_argument("--no-volumes", action="store_true", help="... without the frames' own values")
    ap.add_argument("--verbose", type=int, default=0)
    ap.add_argument("--per-folder", type=int, default=0)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--show", type=int, default=12, help="differing files to show")
    args = ap.parse_args()
    paths = files(args.data, args.per_folder)
    batches = [paths[i : i + 200] for i in range(0, len(paths), 200)]
    unset, noted, same, different = collections.Counter(), collections.Counter(), 0, []
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for u, d, n, s in pool.map(lambda b: compare(b, args), batches):
            unset, noted, same = unset + u, noted + n, same + s
            different += d
    fields = collections.Counter(
        re.sub(r"\[\d+\]", "", f) for _, changed in different for f, *_ in changed
    )
    print(f"files {len(paths)}, the same {same}, different {len(different)}")
    print("different fields:", dict(fields.most_common()))
    print("never set by the program:", dict(unset.most_common()))
    print("defects noted:", dict(sorted(noted.items())))
    for path, changed in different[: args.show]:
        print(path)
        for row in changed[:6]:
            print("   ", *row)
    return int(bool(different) and not args.fix)


if __name__ == "__main__":
    sys.exit(main())
