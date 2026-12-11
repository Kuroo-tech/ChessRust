"""Measure the release trainer fixture in one CPU affinity mask."""
import json
from math import ceil
import resource
import statistics
from subprocess import check_output
import sys
from time import perf_counter

EXAMPLE, = sys.argv[1:]
samples = []
for _ in range(31):
    start = perf_counter()
    result = check_output([EXAMPLE, "bench"], text=True)
    samples.append((perf_counter() - start) * 1000)
    assert json.loads(result) == [10_000, 5_000, 50]
warm = samples[1:]
print(json.dumps({
    "fixture": json.loads(result),
    "cold_ms": samples[0],
    "warm_ms": warm,
    "p50_ms": statistics.median(warm),
    "p95_ms": sorted(warm)[ceil(0.95 * len(warm)) - 1],
    "max_child_rss_kib": resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
}))
