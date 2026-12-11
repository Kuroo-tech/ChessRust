"""Offline calibration screen and independent paired diagnostics for Task 8."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import random
from statistics import mean
import subprocess

import chess
import chess.engine
import chess.pgn

VARIANTS = ("standard", "chess960")
TACTICS = (
    ("mate", "6k1/4Q3/5K2/8/8/8/8/8 w - - 0 1"),
    ("capture", "3k4/8/8/8/2q5/2R5/8/4K3 w - - 0 1"),
)
VALUES = (0, 10, 20, 30, 40, 50)


def canonical(board):
    def key(position):
        return " ".join(position.shredder_fen().split()[:4])
    return min(key(board), key(board.mirror()))


def fen(board):
    return board.shredder_fen() if board.chess960 else board.fen()


def openings():
    rng = random.Random(812026)
    for variant in VARIANTS:
        for index in range(3):
            board = chess.Board() if variant == "standard" else chess.Board.from_chess960_pos(rng.randrange(960))
            for _ in range(6):
                board.push(rng.choice(sorted(board.legal_moves, key=lambda move: board.uci(move))))
            yield variant, index, board


def tactics():
    for variant in VARIANTS:
        for goal, text in TACTICS:
            board = chess.Board(text, chess960=variant == "chess960")
            for position in (board, board.mirror()):
                yield variant, goal, position


class QuietPgnBuilder(chess.pgn.GameBuilder):
    def handle_error(self, error):
        self.game.errors.append(error)


def corpus(path, variant, exclusions, skipped):
    outcomes = {"1-0": 1, "1/2-1/2": 0.5, "0-1": 0}
    count = 0
    with path.open() as stream:
        while count < 1500 and (game := chess.pgn.read_game(stream, Visitor=QuietPgnBuilder)) is not None:
            result = game.headers.get("Result")
            if game.errors:
                skipped[variant] += 1
                continue
            if (result not in outcomes or
                game.headers.get("Termination") != "Normal" or game.end().ply() < 24):
                continue
            board = game.board()
            assert board.chess960 == (variant == "chess960")
            site = game.headers["Site"]
            assert site.startswith("https://lichess.org/")
            group = sha256(f"chessrust-task8:{site}".encode()).hexdigest()
            bucket = int(group[:8], 16) % 100
            split = "train" if bucket < 60 else "validation" if bucket < 80 else "test"
            count += 1
            for ply, move in enumerate(game.mainline_moves(), 1):
                capture = board.is_capture(move)
                board.push(move)
                if ply in (24, 40, 56, 72) and not capture and not board.is_check() and not board.is_game_over():
                    key = canonical(board)
                    if key not in exclusions:
                        target = outcomes[result]
                        yield variant, split, group, key, fen(board), target if board.turn else 1 - target
    assert count == 1500, (path, count)


def loss(cp, feature, target, weight):
    return (1 / (1 + 10 ** (-(cp + feature * weight) / 400)) - target) ** 2


def screen(binary, source, match_log):
    exclusions = {canonical(board) for _, _, board in (*openings(), *tactics())}
    skipped = Counter()
    raw = [row for variant in VARIANTS
           for row in corpus(source / f"{variant}.pgn", variant, exclusions, skipped)]
    counts = Counter(row[3] for row in raw)
    rows = [row for row in raw if counts[row[3]] == 1]
    keys = {row[3] for row in rows}
    assert len(keys) == len(rows) and keys.isdisjoint(exclusions)
    played_keys = set()
    for line in match_log.read_text().splitlines():
        record = json.loads(line)
        if "moves" not in record:
            continue
        board = chess.Board(record["start"], chess960=record["variant"] == "chess960")
        played_keys.add(canonical(board))
        for move in record["moves"]:
            board.push_uci(move)
            played_keys.add(canonical(board))
    assert played_keys and keys.isdisjoint(played_keys)
    scores = subprocess.check_output(
        [binary], input="".join(f"score\t{variant}\t{position}\n" for variant, _, _, _, position, _ in rows),
        text=True,
    ).splitlines()
    assert len(scores) == len(rows)
    by_split = {}
    groups = {}
    for (variant, split, group, key, position, target), score in zip(rows, scores, strict=True):
        by_split.setdefault((variant, split), []).append((group, *map(int, score.split()), target))
        assert groups.setdefault(group, (variant, split)) == (variant, split)
    screened = {
        weight: mean(loss(cp, feature, target, weight)
                     for (variant, split), games in by_split.items() if split == "train"
                     for _, cp, feature, target in games)
        for weight in VALUES
    }
    selected = min(screened, key=screened.get)
    assessment = []
    test_groups = {}
    for (variant, split), items in sorted(by_split.items()):
        control = mean(loss(cp, bf, y, 0) for _, cp, bf, y in items)
        candidate = mean(loss(cp, bf, y, selected) for _, cp, bf, y in items)
        assessment.append(dict(variant=variant, split=split, games=len({row[0] for row in items}),
                               positions=len(items), baseline_loss=control, candidate_loss=candidate,
                               relative_gain=(control - candidate) / control))
        if split == "test":
            by_game = {}
            for group, cp, bf, y in items:
                by_game.setdefault(group, []).append(loss(cp, bf, y, 0) - loss(cp, bf, y, selected))
            test_groups[variant] = [(sum(values), len(values)) for values in by_game.values()]
    rng = random.Random(82026)
    draws = []
    for _ in range(2000):
        batch = [game for variant in VARIANTS
                 for game in rng.choices(test_groups[variant], k=len(test_groups[variant]))]
        draws.append(sum(total for total, _ in batch) / sum(size for _, size in batch))
    draws.sort()
    interval = [draws[50], draws[1949]]
    passed = interval[0] > 0 and all(row["relative_gain"] >= 0.01 for row in assessment
                                     if row["split"] == "validation")
    print(json.dumps(dict(python_chess=chess.__version__, positions=len(rows),
                          duplicate_rows_removed=len(raw) - len(rows), excluded_qualification_keys=len(exclusions),
                          malformed_games_skipped=skipped,
                          reference_trajectory_positions_checked=len(played_keys),
                          scored_positions_sha256=sha256(json.dumps(list(zip(rows, scores, strict=True)),
                                                                    separators=(",", ":")).encode()).hexdigest(),
                          train_mse=screened, selected_bonus_cp=selected, splits=assessment,
                          paired_game_bootstrap_95_mse_gain=interval, passed=passed), indent=2))


def scalar(process, board, nodes, time):
    replay = board.root()
    path = []
    for move in board.move_stack:
        path.append(replay.uci(move))
        replay.push(move)
    variant = "chess960" if board.chess960 else "standard"
    request = ["play", variant, fen(board.root()), str(nodes), str(time), *path]
    process.stdin.write("\t".join(request) + "\n")
    process.stdin.flush()
    reply = process.stdout.readline().rstrip().split("\t")
    move, entry_count, depth, elapsed, evaluation, claim = reply
    assert int(entry_count) <= nodes and move
    return board.parse_uci(move), int(depth), int(elapsed), claim == "true"


def mate_in_one(board, move):
    after = board.copy()
    after.push(move)
    return after.is_checkmate()


def reference(binary, stockfish):
    with (subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process,
          chess.engine.SimpleEngine.popen_uci(stockfish) as opponent):
        opponent.configure({"Threads": 1, "Hash": 8, "Move Overhead": 0})
        print(json.dumps(dict(oracle=opponent.id, python_chess=chess.__version__)))
        for variant, goal, board in tactics():
            found, depth, elapsed, _ = scalar(process, board, 12_000, 0)
            ref = opponent.play(board, chess.engine.Limit(nodes=20_000)).move
            if goal == "mate":
                correct = mate_in_one(board, found) and mate_in_one(board, ref)
            else:
                queen = next(iter(board.pieces(chess.QUEEN, not board.turn)))
                correct = found.to_square == ref.to_square == queen
            print(json.dumps(dict(variant=variant, goal=goal, root=fen(board), ours=board.uci(found),
                                  oracle=board.uci(ref), correct=correct, depth=depth, ms=elapsed)))
            assert correct, (goal, fen(board), found, ref)
        for regime in ("fixed-node", "fixed-time"):
            for variant, index, opening in openings():
                for ours in (chess.WHITE, chess.BLACK):
                    board = opening.copy()
                    token = object()
                    moves = []
                    nodes, time = (1200, 0) if regime == "fixed-node" else (500_000, 3)
                    limit = chess.engine.Limit(nodes=nodes) if time == 0 else chess.engine.Limit(time=time / 1000)
                    for _ in range(64):
                        if board.outcome(claim_draw=True):
                            break
                        if board.turn == ours:
                            move, _, _, _ = scalar(process, board, nodes, time)
                        else:
                            move = opponent.play(board, limit, game=token).move
                        assert move in board.legal_moves
                        moves.append(board.uci(move))
                        board.push(move)
                    outcome = board.outcome(claim_draw=True)
                    result = ("U" if outcome is None else "D" if outcome.winner is None
                              else "W" if outcome.winner == ours else "L")
                    print(json.dumps(dict(regime=regime, variant=variant, pair=index, ours="white" if ours else "black",
                                          result=result, start=fen(opening), moves=moves)))
        process.stdin.close()
        assert process.wait() == 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=("screen", "reference"))
    parser.add_argument("binary", type=Path)
    parser.add_argument("source", type=Path)
    parser.add_argument("--match-log", type=Path)
    args = parser.parse_args()
    if args.mode == "screen":
        if args.match_log is None:
            parser.error("screen requires --match-log for the fixture isolation check")
        screen(args.binary, args.source, args.match_log)
    else:
        reference(args.binary, args.source)


if __name__ == "__main__":
    main()
