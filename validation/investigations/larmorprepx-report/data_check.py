# SPDX-License-Identifier: Apache-2.0
"""Does the browser read from a report the numbers that were written into it?

    data_check.py REPORT.html

Every part of the data is unpacked here (``pack.unpacked``) and by the page's own scripts in headless Chrome (``look.mjs``), and their SHA-256 are
compared. It needs Node 22 and Google Chrome.
"""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import numpy as np

from larmorx.pipelines.larmorprepx.report.pack import unpacked

ASK = """
const expected = %s, specs = {}, walk = (x) => { if (x && typeof x === 'object') { if (typeof x.blob === 'string') specs[x.blob] = x; Object.values(x).forEach(walk); } };
walk(LX.doc); let same = 0; const other = [];
for (const [name, digest] of Object.entries(expected)) {
  const v = await LX.data(specs[name]), d = new Uint8Array(await crypto.subtle.digest('SHA-256', v.buffer.slice(v.byteOffset, v.byteOffset + v.byteLength)));
  if (Array.from(d, (b) => b.toString(16).padStart(2, '0')).join('') === digest) same++; else other.push(name);
}
return `${same} of ${Object.keys(expected).length} parts the same${other.length ? '; not: ' + other.join(', ') : ''}`;
"""


def specs(value: Any) -> Iterator[dict[str, Any]]:
    if isinstance(value, dict):
        if isinstance(value.get("blob"), str):
            yield value
        for v in value.values():
            yield from specs(v)
    elif isinstance(value, list):
        for v in value:
            yield from specs(v)


def main() -> int:
    path = Path(sys.argv[1])
    page = path.read_text("utf-8")
    doc = json.loads(re.search(r'id="doc">(.*?)</script>', page, re.DOTALL)[1])  # type: ignore[index]
    texts = dict(re.findall(r'id="b-([^"]+)">([^<]*)<', page))
    digests = {}
    for spec in specs(doc):
        v = unpacked(spec, texts[spec["blob"]])
        flat = v.ravel(order="F" if spec["type"] in ("volume", "labels") else "C")
        kind = {"i1": np.int8, "f8": np.float64}.get(spec["type"], np.int32)
        digests[spec["blob"]] = hashlib.sha256(flat.astype(kind).tobytes()).hexdigest()
    assert set(digests) == set(texts), "a part of the data that nothing on the page names"
    with tempfile.TemporaryDirectory() as folder:
        shots = Path(folder) / "ask.json"
        shots.write_text(json.dumps([{"name": "data", "do": ASK % json.dumps(digests), "photo": False}]), "utf-8")  # fmt: skip
        look = Path(__file__).with_name("look.mjs")
        done = subprocess.run(["node", str(look), str(path), folder, "--shots", str(shots)], text=True, stdout=subprocess.PIPE, check=False)  # fmt: skip
    print(done.stdout.strip())
    return done.returncode or int("; not:" in done.stdout or "parts the same" not in done.stdout)


if __name__ == "__main__":
    sys.exit(main())
