# SPDX-License-Identifier: Apache-2.0
"""The histogram functions of specs/freesurfer-maths.md (§5, §21) that the options of mri_ca_label use, on float arrays."""

from __future__ import annotations

import math

import numpy as np

F = np.float32


def nint(x) -> int:
    x = float(x)
    return int(x + 0.5) if x >= 0 else int(x - 0.5)


def fill_holes(c: np.ndarray) -> None:
    n = len(c)
    full = [b for b in range(1, n - 1) if c[b] > 0]
    lo, hi = (min(full), max(full)) if full else (n, 0)
    was = set(full)
    k = 0
    while True:
        biggest = 0.0
        for b in range(lo, hi + 1):
            if b in was:
                continue
            new = float(F(F(c[b - 1] + c[b + 1]) / F(2)))
            ch = 1.0 if c[b] == 0 else abs(new - float(c[b])) / abs(float(c[b]))
            c[b] = F(new)
            biggest = max(biggest, ch)
        k += 1
        if not (biggest > 0.01 and k <= 100):
            break
    if c[0] == 0:
        c[0] = c[1]
    if c[n - 1] == 0:
        c[n - 1] = c[n - 2]


def smooth(c: np.ndarray, sigma: float) -> np.ndarray:
    s = F(sigma)
    size = nint(F(8) * s) + 1
    size += size % 2 == 0
    half = size // 2
    two = F(2) * s
    ker = []
    for x in range(size):
        fx = F(x - half)
        if abs(fx) <= two:
            k = F(math.exp(float(F(F(-fx * fx) / F(two * s)))))
        elif abs(fx) <= F(4) * s:
            a = F(F(1) / F(F(16) * F(math.e * math.e)))
            k = F(a * F((4.0 - float(abs(fx)) / float(s)) ** 4.0))
        else:
            k = F(0)
        ker.append(k)
    norm = F(0)
    for k in ker:
        norm = F(norm + k)
    ker = [F(k / norm) for k in ker]
    out = np.zeros(len(c), F)
    for b in range(len(c)):
        total = norm = F(0)
        for x in range(size):
            j = b + x - half
            if 0 <= j < len(c):
                norm = F(norm + ker[x])
                total = F(total + F(ker[x] * c[j]))
        out[b] = F(total / norm)
    return out


def highest(c: np.ndarray, lo: int = 0, hi: int | None = None) -> int:
    hi = len(c) - 1 if hi is None or hi >= len(c) else hi
    best, at = F(0), -1
    for b in range(max(lo, 0), hi + 1):
        if c[b] > best:
            best, at = c[b], b
    return at


def current_peak(c: np.ndarray, b0: int, window: int, share: float) -> int:
    n = len(c)
    top = highest(c)
    if top < 0:
        return -1
    least = F(F(share) * c[top])
    half = (window - 1) // 2
    before = after = F(0)
    for b in range(b0 - half, b0 + half + 1):
        if 0 <= b < n:
            if b < b0:
                before = F(before + c[b])
            elif b > b0:
                after = F(after + c[b])
    if after > before:
        for b in range(max(b0 - half, 0), n):
            if c[b] < least:
                continue
            if all(c[w] <= c[b] for w in range(b, min(b + half, n - 1) + 1)):
                return b
    else:
        for b in range(min(b0, n - 1), -1, -1):
            if c[b] < least:
                continue
            if all(c[w] <= c[b] for w in range(max(b - half, 0), min(b + half, n - 1) + 1)):
                return b
    return -1


def previous_peak(c: np.ndarray, b0: int, half: int) -> int:
    if b0 > len(c) - 2:
        return b0
    for b in range(b0 - 1, half - 1, -1):
        if all(c[w] <= c[b] for w in range(b - half, b + half + 1) if w < len(c)):
            return b
    return -1


def next_peak(c: np.ndarray, b0: int, half: int) -> int:
    if b0 > len(c) - 2:
        return b0
    for b in range(b0 + 1, len(c) - half + 1):
        if all(c[w] <= c[b] for w in range(b - half, b + half + 1) if w < len(c)):
            return b
    return -1
