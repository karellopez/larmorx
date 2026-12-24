# SPDX-License-Identifier: Apache-2.0
"""``python -m larmorx_validation oracle-cache <command>``.

- ``verify --sample N``: re-run N cached entries chosen at random and check that they give the
  same result (the drift detector: a changed oracle changes the key, this catches what the key
  misses). Exit status 1 when one differs: a finding, kept in ``disputes/`` and
  ``findings.jsonl``, never overwritten.
- ``confirm``: re-run the entries above one thread that are not yet served (they need
  ``CONFIRMATIONS`` identical runs), until they are or one differs.
- ``stats``: what the cache holds.
- ``disputes``: the entries a run disagreed with.
- ``resolve KEY... --reason TEXT``: serve disputed entries again when their difference was none
  (something that changes from run to run the comparison did not mask); logged, never silent.
- ``explain KEY... --reason TEXT``: say why a dispute stands (the original's result varies, its key
  missed something): the entry stays unserved, its reason beside it (``disputes`` shows it).
"""

from __future__ import annotations

import argparse
import random
import re
import sys
from collections import Counter
from pathlib import Path

from larmorx_validation.oracle_cache.rerun import Outcome, rerun_many
from larmorx_validation.oracle_cache.store import Store


def _store(args: argparse.Namespace) -> Store:
    return Store(Path(args.cache) if args.cache else None)


def _complete(store: Store) -> list[dict]:
    return [
        e
        for e in store.entries()
        if not e.get("disputed") and e.get("confirmations", 0) >= e.get("required", 1)
    ]


def _print(o: Outcome) -> None:
    mark = {"differs": "DIFFERS"}.get(o.status, o.status)
    text = f"{mark:8s} {o.key[:16]} {o.seconds:8.1f} s"
    print(text + (f"  {o.detail}" if o.detail else ""), flush=True)


def _named(store: Store, names: list[str]) -> list[dict]:
    """The entries whose keys start with one of ``names`` (``@file``: one per line, the first
    word of each), disputed or not."""
    prefixes: list[str] = []
    for n in names:
        if n.startswith("@"):
            # one per line: the first word that is a key (a verify log's lines start with
            # their status: "DIFFERS  e31916d11348aa28  0.0 s ...")
            for ln in Path(n[1:]).read_text(encoding="utf-8").splitlines():
                words = [w for w in ln.split() if re.fullmatch(r"[0-9a-f]{8,64}", w)]
                prefixes += words[:1]
        else:
            prefixes.append(n)
    found = {}
    for e in store.entries():
        if any(e["key"].startswith(p) for p in prefixes):
            found[e["key"]] = e
    missing = [p for p in prefixes if not any(k.startswith(p) for k in found)]
    if missing:
        print(f"no entry for {len(missing)} key(s): {' '.join(missing[:10])}", file=sys.stderr)
    return sorted(found.values(), key=lambda e: e["key"])


def cmd_verify(args: argparse.Namespace) -> int:
    store = _store(args)
    # named entries, disputed ones too: does a dispute still reproduce? (a rerun that agrees
    # adds "verified" to its history; the dispute stays until `resolve`)
    entries = _named(store, args.keys) if args.keys else _complete(store)
    if args.program:
        entries = [e for e in entries if e["parts"]["oracle"].get("program") in args.program]
    if args.max_seconds is not None:
        entries = [e for e in entries if e.get("seconds", 0.0) <= args.max_seconds]
    rng = random.Random(args.seed)
    if args.keys and args.sample is None:
        chosen = entries
    else:
        chosen = rng.sample(entries, min(args.sample or 10, len(entries)))
    print(f"oracle cache {store.root}: {len(entries)} entries served; re-running {len(chosen)}")
    outcomes = rerun_many(
        store, [e["key"] for e in chosen], jobs=args.jobs, timeout=args.timeout, progress=_print
    )
    counts = Counter(o.status for o in outcomes)
    print(", ".join(f"{v} {k}" for k, v in sorted(counts.items())) or "nothing to verify")
    if counts["unsure"]:
        print(
            f"{counts['unsure']} unsure: stored before 2026-12-24, laid out again from what their "
            "entries say, not disputed; their suite with `refresh` decides",
            file=sys.stderr,
        )
    if counts["differs"]:
        print(
            f"VERIFY FOUND {counts['differs']} DIFFERENCE(S): the entries are disputed (never "
            f"served again) and kept with the new results in {store.root / 'disputes'}; see "
            f"{store.root / 'findings.jsonl'}",
            file=sys.stderr,
        )
        return 1
    return 0


def cmd_confirm(args: argparse.Namespace) -> int:
    store = _store(args)
    pending = [
        e
        for e in store.entries()
        if not e.get("disputed") and e.get("confirmations", 0) < e.get("required", 1)
    ]
    if args.program:
        pending = [e for e in pending if e["parts"]["oracle"].get("program") in args.program]
    pending = pending[: args.max] if args.max else pending
    keys = [k for e in pending for k in [e["key"]] * (e["required"] - e.get("confirmations", 0))]
    print(f"oracle cache {store.root}: {len(pending)} entries to confirm ({len(keys)} runs)")
    # Each entry's runs one after the other (a run that differs stops its entry's next ones).
    by_entry: dict[str, int] = Counter(keys)
    order = sorted(by_entry)
    outcomes: list[Outcome] = []
    for _ in range(max(by_entry.values(), default=0)):
        batch = [k for k in order if by_entry[k] > 0]
        for o in rerun_many(store, batch, jobs=args.jobs, timeout=args.timeout, progress=_print):
            outcomes.append(o)
            by_entry[o.key] = by_entry[o.key] - 1 if o.status == "same" else 0
    counts = Counter(o.status for o in outcomes)
    print(", ".join(f"{v} {k}" for k, v in sorted(counts.items())) or "nothing to confirm")
    return 1 if counts["differs"] else 0


def cmd_stats(args: argparse.Namespace) -> int:
    store = _store(args)
    entries = list(store.entries())
    by_program: Counter = Counter(e["parts"]["oracle"].get("program") for e in entries)
    served = len(_complete(store))
    pending = sum(
        1 for e in entries if not e.get("disputed") and e.get("confirmations", 0) < e["required"]
    )
    disputed = sum(1 for e in entries if e.get("disputed"))
    size = sum(p.stat().st_size for p in (store.root / "blobs").glob("*/*")) if entries else 0
    seconds = sum(e.get("seconds", 0.0) for e in entries)
    print(f"oracle cache {store.root}")
    print(
        f"{len(entries)} entries: {served} served, {pending} awaiting confirmation, "
        f"{disputed} disputed; blobs {size / 2**30:.2f} GiB; the original runs took "
        f"{seconds / 3600:.2f} h"
    )
    for program, n in by_program.most_common():
        print(f"  {n:6d}  {program}")
    return 0


def cmd_disputes(args: argparse.Namespace) -> int:
    store = _store(args)
    found = [e for e in store.entries() if e.get("disputed")]
    explained = sum(1 for e in found if e["disputed"].get("reason"))
    if args.unexplained:
        found = [e for e in found if not e["disputed"].get("reason")]
    for e in found:
        d = e["disputed"]
        print(f"{e['key'][:16]} {e['parts']['oracle'].get('program')} ({e.get('case', '')})")
        print(f"    {e.get('command', '')[:200]}")
        for line in d.get("differences", []):
            print(f"    - {line}")
        print(f"    record: {d.get('record')}")
        if d.get("reason"):
            print(f"    why: {d['reason']}")
    print(f"{len(found)} disputed entries shown; {explained} explained")
    return 0


def cmd_resolve(args: argparse.Namespace, store: Store | None = None) -> int:
    """A dispute found to be no difference of the result (something that changes from run to
    run the comparison did not mask, fixed since): the entry is served again. The dispute's
    record stays, and the resolution is logged next to it (``findings.jsonl``) and in the
    entry's history: nothing is silently overwritten."""
    import json

    from larmorx_validation.oracle_cache.store import now

    store = store or _store(args)
    status = 0
    for prefix in args.keys:
        found = [e for e in store.entries() if e["key"].startswith(prefix) and e.get("disputed")]
        if len(found) != 1:
            print(f"{prefix}: {len(found)} disputed entries match", file=sys.stderr)
            status = 1
            continue
        entry = found[0]
        if args.recorded:
            from larmorx_validation.oracle_cache.rerun import recorded_differences

            left = recorded_differences(store, entry)
            if left is None or left:
                print(f"{prefix}: not resolved, still different: {left or 'no record'}")
                status = 1
                continue
        if args.check:
            from larmorx_validation.oracle_cache.rerun import rerun

            outcome = rerun(store, entry, timeout=args.timeout)
            if outcome.status != "same":
                print(
                    f"{prefix}: not resolved, running it again: {outcome.status} {outcome.detail}"
                )
                status = 1
                continue
        with store.lock(entry["key"]):
            entry = store.read(entry["key"])
            dispute = entry.pop("disputed")
            event = {"date": now(), "event": "resolved", "reason": args.reason, "dispute": dispute}
            if args.take_fresh:
                record = store.root / "disputes" / entry["key"] / Path(dispute["record"]).name
                kept = json.loads(record.read_text(encoding="utf-8"))
                entry["result"] = kept["fresh"]  # the stored one stays in the dispute's record
                event["took"] = "the fresh result"
            entry.setdefault("history", []).append(event)
            store.write(entry)
        with (store.root / "findings.jsonl").open("a", encoding="utf-8") as f:
            f.write(json.dumps({"key": entry["key"], **event}, sort_keys=True) + "\n")
        print(f"resolved {entry['key'][:16]}: {args.reason}")
    return status


def cmd_explain(args: argparse.Namespace, store: Store | None = None) -> int:
    """Why a dispute stands: the entry stays unserved (every call of it runs the original anew),
    the reason is kept in the entry and logged (``findings.jsonl``)."""
    import json

    from larmorx_validation.oracle_cache.store import now

    store = store or _store(args)
    status = 0
    for prefix in args.keys:
        found = [e for e in store.entries() if e["key"].startswith(prefix) and e.get("disputed")]
        if len(found) != 1:
            print(f"{prefix}: {len(found)} disputed entries match", file=sys.stderr)
            status = 1
            continue
        key = found[0]["key"]
        event = {"date": now(), "event": "explained", "reason": args.reason}
        with store.lock(key):
            entry = store.read(key)
            entry["disputed"]["reason"] = args.reason
            entry.setdefault("history", []).append(event)
            store.write(entry)
        with (store.root / "findings.jsonl").open("a", encoding="utf-8") as f:
            f.write(json.dumps({"key": key, **event}, sort_keys=True) + "\n")
        print(f"explained {key[:16]}: {args.reason}")
    return status


def add_arguments(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--cache", help="the cache (default: LARMORX_ORACLE_CACHE, else <workspace>/oracles/cache)"
    )
    sub = parser.add_subparsers(dest="oracle_command", required=True)
    v = sub.add_parser("verify", help="re-run random cached entries; any difference is a finding")
    v.add_argument("--sample", type=int, default=None, help="how many (default 10)")
    v.add_argument(
        "--keys",
        nargs="+",
        help="these entries instead of a sample (key prefixes, or @file with one per line), "
        "disputed ones included",
    )
    v.add_argument("--seed", type=int, default=None, help="the sample's seed (default: random)")
    v.add_argument("--program", nargs="+", help="only these programs (their names)")
    v.add_argument(
        "--max-seconds",
        type=float,
        default=None,
        help="only entries whose stored run took at most this long (a quick check)",
    )
    v.add_argument("--jobs", type=int, default=1)
    v.add_argument("--timeout", type=float, default=4 * 3600)
    v.set_defaults(oracle_func=cmd_verify)
    c = sub.add_parser("confirm", help="run the confirmations runs above one thread still need")
    c.add_argument("--max", type=int, default=0, help="at most this many entries")
    c.add_argument("--program", nargs="+", help="only these programs (their names)")
    c.add_argument("--jobs", type=int, default=1)
    c.add_argument("--timeout", type=float, default=4 * 3600)
    c.set_defaults(oracle_func=cmd_confirm)
    s = sub.add_parser("stats", help="what the cache holds")
    s.set_defaults(oracle_func=cmd_stats)
    d = sub.add_parser("disputes", help="the entries a run disagreed with")
    d.add_argument("--unexplained", action="store_true", help="only those without a reason yet")
    d.set_defaults(oracle_func=cmd_disputes)
    x = sub.add_parser(
        "explain", help="write why a dispute stands: the entry stays unserved, with its reason"
    )
    x.add_argument("keys", nargs="+", help="the entries' keys (a unique prefix)")
    x.add_argument("--reason", required=True, help="why the two runs differ")
    x.set_defaults(oracle_func=cmd_explain)
    r = sub.add_parser(
        "resolve",
        help="serve disputed entries again, when their difference was no difference of the "
        "result (the reason is logged; the dispute's record stays)",
    )
    r.add_argument("keys", nargs="+", help="the entries' keys (a unique prefix)")
    r.add_argument("--reason", required=True, help="why the difference was none")
    r.add_argument(
        "--check",
        action="store_true",
        help="run each entry again first, and resolve it only if it gives the same result",
    )
    r.add_argument(
        "--recorded",
        action="store_true",
        help="compare the dispute's two kept results again by today's rules first (nothing runs), "
        "and resolve it only if nothing differs any more",
    )
    r.add_argument(
        "--take-fresh",
        action="store_true",
        help="the dispute's fresh result takes the entry's place (the stored one was the run that "
        "should not have had this key); the dispute's record keeps both",
    )
    r.add_argument("--timeout", type=float, default=4 * 3600)
    r.set_defaults(oracle_func=cmd_resolve)


def main(args: argparse.Namespace) -> int:
    return args.oracle_func(args)


__all__ = ["add_arguments", "main"]
