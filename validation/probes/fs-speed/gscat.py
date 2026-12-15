# SPDX-License-Identifier: Apache-2.0
"""gscat.py <gsample folder>: each sample of `gsample.sh` given the category of its main thread's innermost frame
that names one of the listed mri_ca_register functions; per category the samples with one live thread and with
more (track A's relay 70)."""

import collections
import re
import sys

D = sys.argv[1]
cats = [
    "gcam_label_term",
    "gcam_smooth_gradient",
    "gcam_limit_gradient_magnitude",
    "gcam_log_likelihood_energy",
    "gcam_jacobian_energy",
    "gcam_smoothness_energy",
    "gcam_compute_metric_properties",
    "gcam_compute_sse",
    "gcam_log_likelihood_term",
    "gcam_jacobian_term",
    "gcam_smoothness_term",
    "gcam_apply_gradient",
    "gcam_undo_gradient",
    "gcam_compute_gradient",
    "gcam_find_optimal_time_step",
    "gcam_remove_negative",
    "gca_map_renormalize",
    "renorm",
    "gcam_register_level",
    "gcam_compute_labels",
    "gcam_init",
    "gcam_write",
    "gcam_register",
    "main",
]
fr = re.compile(r"^#\d+\s+(?:0x[0-9a-f]+ in )?(\S+)")
samples = []
cur = None
with open(f"{D}/gdb.out", errors="replace") as fh:
    for line in fh:
        if line.startswith("NTHREADS"):
            cur = [int(line.split()[1]), None]
            samples.append(cur)
        elif cur is not None and cur[1] is None and line.startswith("#"):
            m = fr.match(line)
            if m and "larmorx" in m.group(1):
                f = m.group(1)
                for c in cats:
                    if c in f:
                        cur[1] = c
                        break
agg = collections.defaultdict(lambda: [0, 0])
for n, c in samples:
    agg[c or "(other)"][0 if n == 1 else 1] += 1
tot = len(samples)
print(f"samples {tot} (one per second)")
for c, (a, b) in sorted(agg.items(), key=lambda kv: -sum(kv[1])):
    print(f"{a + b:5d} {100 * (a + b) / tot:5.1f}%  one thread {a:5d}  more {b:5d}  {c}")
