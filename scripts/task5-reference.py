"""Independent Decimal reference for the shared Elo policy and golden rounding."""

import csv
from decimal import Decimal, ROUND_HALF_UP, localcontext
import io
import subprocess
import sys


def proposal(rating, games, score, expected):
    k = 32 if games < 30 else 24 if rating < 2100 else 16
    raw = (Decimal(k) * (score - expected)).to_integral_value(rounding=ROUND_HALF_UP)
    return k, max(100, min(4000, rating + int(raw))) - rating


def main():
    rows = csv.DictReader(io.StringIO(subprocess.check_output([sys.argv[1], "--elo-vectors"], text=True)))
    checked = 0
    with localcontext() as ctx:
        ctx.prec = 60
        for row in rows:
            rating, opponent, games, score_twice, k, left, right = (
                int(row[key]) for key in ("rating", "opponent", "games", "score_twice", "k", "white_delta", "black_delta")
            )
            win = 1 / (1 + Decimal(10) ** (Decimal(opponent - rating) / 400))
            score = Decimal(score_twice) / 2
            assert proposal(rating, games, score, win) == (k, left), row
            assert proposal(opponent, games, 1 - score, 1 - win)[1] == right, row
            checked += 1
    assert checked == 2053
    print(f"{checked} live-domain proposals and {checked * 2} complementary human deltas matched the 60-digit Decimal reference.")


if __name__ == "__main__":
    main()
