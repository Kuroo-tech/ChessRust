"""Regenerate/check Rust FSRS vectors using dev-only Py-FSRS 6.3.0.

Install fsrs==6.3.0 into the external development environment (or use pip
--target on a directory outside tracked sources and point PYTHONPATH there).
"""
from datetime import datetime, timezone
from importlib.metadata import version
import json
from pathlib import Path
from random import Random
import sys

from fsrs import Card, Rating, Scheduler

PATH = Path("tests/fixtures/fsrs6.json")
DAY = 86400
EPOCH = 1741478400
PARAMETERS = [
    (0.90, 3650, None),
    (0.95, 7, None),
    (0.70, 3650, None),
    (0.99, 1, (20, 0.8)),
    (0.94, 3650, (0, 0.6096784162419391)),
    (0.90, 3650, (2, 2.5)),
    (0.90, 3650, (2, 3.5)),
]


def vectors():
    rng = Random(14)
    result = []
    for retention, maximum, change in PARAMETERS:
        scheduler = Scheduler(enable_fuzzing=False)
        weights = list(scheduler.parameters)
        if change:
            weights[change[0]] = change[1]
        scheduler = Scheduler(
            parameters=weights, desired_retention=retention, maximum_interval=maximum,
            learning_steps=(), relearning_steps=(), enable_fuzzing=False,
        )
        # All first grades, same-day grade transitions, exact day boundaries,
        # long lapses, and additional seeded histories.
        inputs = [
            [(0, grade), (60, 1), (DAY - 1, 2), (DAY, 3), (DAY + 1, 4),
             (90 * DAY, 2), (4 * DAY, 1), (2 * DAY, 4)]
            for grade in Rating
        ]
        inputs.extend(
            [(rng.choice((0, 1, DAY - 1, DAY, 7 * DAY, 365 * DAY)), rng.choice(list(Rating)))
             for _ in range(16)]
            for _ in range(2)
        )
        histories = []
        for sequence in inputs:
            card = Card(card_id=1)
            now = EPOCH
            history = []
            for delta, grade in sequence:
                now += delta
                timestamp = datetime.fromtimestamp(now, tz=timezone.utc)
                card, _ = scheduler.review_card(card, Rating(grade), timestamp)
                history.append([now, int(grade), card.difficulty, card.stability,
                                int(card.due.timestamp())])
            histories.append(history)
        result.append({
            "parameters": {
                "scheduler_version": 1, "weights": weights,
                "desired_retention": retention, "maximum_interval_days": maximum,
            },
            "histories": histories,
        })
    return result


if __name__ == "__main__":
    assert version("fsrs") == "6.3.0"
    cases = vectors()
    # One line per test history, so the provenance of an individual vector is easy to inspect.
    encoded = "[\n" + ",\n".join(
        json.dumps(case, separators=(",", ":")).replace('[[[', '[\n[[').replace(']],[[', ']],\n[[')
        for case in cases
    ) + "\n]\n"
    if sys.argv[1:] == ["--write"]:
        PATH.write_text(encoded)
    else:
        assert PATH.read_text() == encoded, "Run with --write to regenerate from the pinned reference"
    count = sum(len(history) for case in cases for history in case["histories"])
    print(f"Py-FSRS {version('fsrs')}: {count} vectors, {len(cases)} configurations")
