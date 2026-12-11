"""Summarize Task 7 measurements using its recorded sampling plan."""
import argparse
from collections import Counter, defaultdict
import csv
import json
import math
from pathlib import Path
import statistics


def table(path):
    with path.open() as stream:
        for line in stream:
            if line.startswith(("fixture,mode,", "candidate,budget,")):
                yield from csv.DictReader([line, *(row for row in stream if row.count(",") == line.count(","))])
                return
    raise ValueError(f"No measurements in {path}")


def percentile(samples, fraction):
    return sorted(samples)[math.ceil(fraction * len(samples)) - 1]


def runtime(path):
    groups = defaultdict(list)
    counters = ("scouts", "researches", "aspiration_failures", "exchanges", "reductions",
                "null_probes", "null_verifications", "null_cutoffs")
    for row in table(path):
        groups[row.get("candidate", "Scalar"), row["fixture"], row["mode"]].append(row)
    results = []
    for (candidate, fixture, regime), rows in sorted(groups.items()):
        cold, *warm = sorted(rows, key=lambda row: int(row["sample"]))
        assert int(cold["sample"]) == 0
        assert [int(row["sample"]) for row in warm] == list(range(1, 31))
        elapsed = [float(row["elapsed_ms"]) for row in warm]
        entry = {
            "candidate": candidate, "fixture": fixture, "regime": regime,
            "cold_ms": float(cold["elapsed_ms"]), "samples": len(warm),
            "p50_ms": round(statistics.median(elapsed), 3), "p95_ms": percentile(elapsed, 0.95),
            "p50_nps": statistics.median(float(row["nps"]) for row in warm),
            "depth_range": [min(int(row["depth"]) for row in warm), max(int(row["depth"]) for row in warm)],
            "nodes_range": [min(int(row["nodes"]) for row in warm), max(int(row["nodes"]) for row in warm)],
            "tt_hits_p50": statistics.median(int(row["tt_hits"]) for row in warm),
            "search_reservation_bytes": max(int(row["memory_bytes"]) for row in warm),
            "tt_bytes": max(int(row["tt_bytes"]) for row in warm),
            "status": dict(Counter(row["status"] for row in warm)),
        }
        if "scouts" in cold:
            entry["activity"] = {key: sum(int(row[key]) for row in warm) for key in counters}
        results.append(entry)
    return results


def elo(p):
    if p == 0:
        return "-inf"
    if p == 1:
        return "+inf"
    return round(400 * math.log10(p / (1 - p)), 1)


def matches(path):
    groups = defaultdict(lambda: defaultdict(list))
    for row in table(path):
        groups[row["candidate"], row["budget"]][row["variant"], row["seed"]].append(row)
    answers = []
    for (candidate, regime), pairs in sorted(groups.items()):
        assert len(pairs) == 12
        counts, variants = Counter(), defaultdict(Counter)
        for (variant, _), pair in pairs.items():
            assert len(pair) == 2 and {row["candidate_color"] for row in pair} == {"White", "Black"}
            assert pair[0]["opening_uci"] == pair[1]["opening_uci"]
            for row in pair:
                assert row["result"] in {"W", "D", "L", "U"}
                counts[row["result"]] += 1
                variants[variant][row["result"]] += 1
        low = (counts["W"] + counts["D"] / 2) / (2 * len(pairs))
        high = low + counts["U"] / (2 * len(pairs))
        radius = math.sqrt(math.log(40) / (2 * len(pairs)))
        answers.append({
            "candidate": candidate, "regime": regime, "pairs": len(pairs),
            "outcomes": {key: counts[key] for key in "WDLU"},
            "by_variant": {variant: {key: vals[key] for key in "WDLU"} for variant, vals in sorted(variants.items())},
            "score_identification_elo": [elo(low), elo(high)],
            "paired_95_elo": [elo(max(0, low - radius)), elo(min(1, high + radius))],
        })
    assert len(answers) == 10
    return answers


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path)
    args = parser.parse_args()
    files = {
        "baseline_native": "scalar-native.csv", "baseline_browser": "scalar-browser.log",
        "ablation_native": "candidate-native.csv", "ablation_browser": "candidate-browser.log",
    }
    summary = {key: runtime(args.logs / file) for key, file in files.items()}
    summary["matches"] = matches(args.logs / "matches.csv")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
