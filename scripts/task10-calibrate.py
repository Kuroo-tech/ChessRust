"""Fixed-sample offline comparison using Stockfish and the shipped compat worker."""
import argparse
from collections import Counter
import hashlib
from itertools import product
import json
import math
from pathlib import Path
import random
import runpy
from statistics import mean, median
from time import perf_counter

import chess
import chess.engine
from playwright.sync_api import sync_playwright

WIRE = runpy.run_path("scripts/task10-wire.py")
TARGETS = (600, 1000, 1400, 1800, 2200)
VARIANTS = ("standard", "chess960")
MAX_PLIES = 36
NODE_CAP = 8000
JOB_MS = 45
# Two full color pairs per cell. No early stop based on score. This run is
# diagnostic. An initial anchor would require 100 fully resolved pairs per
# configuration, a paired 95% score-interval width <= 0.20, and no adjacent
# tier inversion outside uncertainty, before common-scale pilot validation.


def percentile(v, fraction):
    return sorted(v)[round((len(v) - 1) * fraction)] if v else None


def fen(board):
    return board.fen(shredder=board.chess960, en_passant="fen")


def starts(variant):
    is_960 = variant == "chess960"
    return [
        (chess.Board.from_chess960_pos(314) if is_960 else chess.Board(), 11, 1),
        (chess.Board("6k1/5pp1/7p/8/8/1Q6/5PPP/6K1 w - - 0 1", chess960=is_960), 29, 2),
    ]


def emit(value):
    print(json.dumps(value, sort_keys=True), flush=True)


def decision(send, variant, board, target, seed, **limits):
    start = perf_counter()
    message = WIRE["request"](variant, fen(board.root()),
        [board.uci(mv, chess960=board.chess960) for mv in board.move_stack],
        target=target, seed=seed, **limits)
    reply = send(message)
    elapsed = (perf_counter() - start) * 1000
    if reply["kind"] == "error":
        assert reply["payload"]["code"] == "deadline", reply
        return None, elapsed
    assert reply["kind"] == "bot_decision", reply
    return reply["payload"], elapsed


def match(send, engine, variant, initial, seed, reference_profile, target, regime, bot_side):
    board = initial.copy()
    increment = 0 if regime == "fixed-node" else 2_000
    base = 60_000 if regime == "fixed-node" else 180_000
    remaining = [base, base]
    history = []
    result = "*"
    for _ in range(MAX_PLIES):
        outcome = board.outcome()
        if outcome:
            result = outcome.result()
            break
        side = board.turn
        if side == bot_side:
            limit = {"nodes": NODE_CAP} if regime == "fixed-node" else {"job_ms": JOB_MS}
            payload, elapsed = decision(send, variant, board, target, seed,
                                        clocks=(remaining[side], remaining[not side]), **limit)
            if payload is None:
                # Job watchdog misses are unresolved, since the real game clock
                # may still be live and the adapter has made no game transition.
                history.append({"bot": True, "error": "deadline", "elapsed_ms": round(elapsed, 3)})
                break
            action = payload["action"]
            if action["kind"] == "claim_draw":
                assert board.can_claim_draw()
                result = "1/2-1/2"
                break
            if action["kind"] == "resign":
                result = "0-1" if bot_side == chess.WHITE else "1-0"
                break
            assert action["kind"] == "play", action
            move = board.parse_uci(action["move"])
            charged = payload["play_at_ms"]
            history.append({"bot": True, "uci": action["move"], "elapsed_ms": round(elapsed, 3),
                            **{field: payload[field] for field in
                               ("play_at_ms", "search_ms", "nodes", "completed_depth", "partial_fallback")}})
        else:
            limit = (chess.engine.Limit(nodes=(1600 if reference_profile == 1 else NODE_CAP)) if regime == "fixed-node"
                     else chess.engine.Limit(time=(15 if reference_profile == 1 else JOB_MS) / 1000))
            start = perf_counter()
            result_move = engine.play(board, limit, options={"Skill Level": 20}, game=history)
            charged = math.ceil((perf_counter() - start) * 1000)
            move = result_move.move
            history.append({"bot": False, "uci": board.uci(move), "elapsed_ms": charged})
        if charged >= remaining[side]:
            result = ("1/2-1/2" if board.has_insufficient_material(not side)
                      else "0-1" if side == chess.WHITE else "1-0")
            break
        remaining[side] += increment - charged
        board.push(move)
    if (outcome := board.outcome()) is not None:
        result = outcome.result()
    score = (None if result == "*" else 0.5 if result == "1/2-1/2"
             else float((result == "1-0") == bot_side))
    return {"score": score, "result": result, "plies": len(board.move_stack), "moves": history,
            "initial_fen": fen(initial), "seed": seed, "reference_profile": reference_profile,
            "bot_side": "white" if bot_side else "black"}


def paired_summary(games):
    pairs = [games[i:i + 2] for i in range(0, len(games), 2)]
    bounds = [(mean(0 if g["score"] is None else g["score"] for g in pair),
               mean(1 if g["score"] is None else g["score"] for g in pair))
              for pair in pairs]
    rng = random.Random(11010)
    bootstrap = [rng.choices(bounds, k=len(bounds)) for _ in range(4000)]
    counts = Counter(g["score"] for g in games)
    complete = [g["score"] for g in games if g["score"] is not None]
    return {
        "wins": counts[1.0], "draws": counts[0.5], "losses": counts[0.0],
        "unfinished": counts[None], "pairs": len(pairs),
        "observed_complete_score": mean(complete) if complete else None,
        "bounds_with_unfinished": [mean(b[0] for b in bounds), mean(b[1] for b in bounds)],
        "paired_bootstrap_95": [percentile([mean(b[0] for b in sample) for sample in bootstrap], .025),
                                percentile([mean(b[1] for b in sample) for sample in bootstrap], .975)],
        "qualification": "practice_only",
    }


def metric_suite(send, engine, runtime, variant, target):
    original = starts(variant)[0][0]
    positions = [original]
    for literal in [
        "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1",
        "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1",
        "4k3/P7/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
        "6k1/5pp1/7p/8/8/8/2Q2PPP/6K1 b - - 0 1",
        "6k1/5pp1/7p/8/8/8/2Q2PPP/6K1 w - - 0 1",
    ]:
        positions.append(chess.Board(literal, chess960=original.chess960))
    opening = Counter()
    normal_ms, scramble_ms, cpl, errors, rows = [], [], [], [], []
    for seed in range(30):
        p, wire_ms = decision(send, variant, original, target, seed, nodes=NODE_CAP)
        opening[p["action"]["move"]] += 1
        normal_ms.append(p["play_at_ms"])
        rows.append({"fixture": "opening", "seed": seed, "wire_ms": round(wire_ms, 3), **p})
        if seed < 10:
            p, wire_ms = decision(send, variant, original, target, seed, nodes=NODE_CAP,
                                  clocks=(5000, 20000))
            scramble_ms.append(p["play_at_ms"])
            rows.append({"fixture": "scramble", "seed": seed, "wire_ms": round(wire_ms, 3), **p})
    for board in positions:
        p, _ = decision(send, variant, board, target, 313, nodes=NODE_CAP)
        mv = board.parse_uci(p["action"]["move"])
        limit = chess.engine.Limit(nodes=18_000)
        best = engine.analyse(board, limit, options={"Skill Level": 20})["score"].pov(board.turn)
        chosen = engine.analyse(board, limit, root_moves=[mv],
                                options={"Skill Level": 20})["score"].pov(board.turn)
        if not best.is_mate() and not chosen.is_mate():
            cpl.append(max(0, best.score() - chosen.score()))
        outcome = ("missed_mate" if best.mate() is not None and best.mate() > 0
                   and (chosen.mate() is None or chosen.mate() <= 0)
                   else "allowed_mate" if (best.mate() is None or best.mate() > 0)
                   and chosen.mate() is not None and chosen.mate() < 0 else None)
        if outcome:
            errors.append(outcome)
        rows.append({"fixture": fen(board), "choice": board.uci(mv), "best": str(best),
                     "chosen": str(chosen), "mate_error": outcome})
    emit({"type": "metric_rows", "runtime": runtime, "variant": variant, "target": target, "rows": rows})
    return {"opening_first_moves": dict(opening), "opening_samples": 30,
            "cpl_mean": mean(cpl) if cpl else None, "cpl_samples": len(cpl),
            "mate_errors": dict(Counter(errors)), "reference_positions": len(positions),
            "regular_ms_p50_p95": [median(normal_ms), percentile(normal_ms, .95)],
            "scramble_ms_p50_p95": [median(scramble_ms), percentile(scramble_ms, .95)]}


def run_runtime(send, engine, runtime):
    bins = {}
    for variant, target in product(VARIANTS, TARGETS):
        for regime in ("fixed-node", "fixed-time"):
            games = [match(send, engine, variant, start, seed, reference_profile, target, regime, side)
                     for start, seed, reference_profile in starts(variant) for side in chess.COLORS]
            summary = paired_summary(games)
            bins[variant, target, regime] = summary
            emit({"type": "matches", "runtime": runtime, "variant": variant, "target": target,
                  "regime": regime, "summary": summary, "games": games})
        emit({"type": "metrics", "runtime": runtime, "variant": variant, "target": target,
              **metric_suite(send, engine, runtime, variant, target)})
    for variant, regime in product(VARIANTS, ("fixed-node", "fixed-time")):
        summaries = [bins[variant, target, regime] for target in TARGETS]
        scores = [s["observed_complete_score"] for s in summaries]
        inversions = [[a, b] for a, b in zip(TARGETS, TARGETS[1:])
                      if (p := bins[variant, a, regime]["observed_complete_score"]) is not None
                      and (q := bins[variant, b, regime]["observed_complete_score"]) is not None and p > q]
        emit({"type": "monotonicity", "runtime": runtime, "variant": variant, "regime": regime,
              "ordered_scores": scores, "point_inversions": inversions, "qualification": "practice_only"})


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("runtime", choices=["native", "compat"])
    parser.add_argument("stockfish", type=Path)
    parser.add_argument("binary_or_dist", type=Path)
    args = parser.parse_args()
    with chess.engine.SimpleEngine.popen_uci(args.stockfish.resolve()) as engine:
        engine.configure({"Threads": 1, "Hash": 8})
        emit({"type": "configuration", "engine": engine.id, "license": "GPLv3, offline test only",
              "engine_sha256": hashlib.sha256(args.stockfish.read_bytes()).hexdigest(),
              "runtime": args.runtime, "targets": TARGETS, "ply_cap": MAX_PLIES,
              "node_cap": NODE_CAP, "job_ms": JOB_MS, "pairs_per_cell": 2,
              "reference_nodes": [1600, NODE_CAP], "reference_ms": [15, JOB_MS],
              "qualification_min_resolved_pairs": 100, "qualification_max_ci_width": .20})
        if args.runtime == "native":
            with WIRE["NativeWire"](args.binary_or_dist.resolve(), "live") as native:
                run_runtime(native, engine, args.runtime)
        else:
            lab = WIRE["browser_lab"]()
            with lab["serve"](args.binary_or_dist) as url, sync_playwright() as playwright:
                browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
                page = browser.new_page()
                lab["startup"](page, url)
                WIRE["open_worker"](page, lab)
                emit({"type": "browser", "version": browser.version})
                run_runtime(lambda msg: WIRE["browser_job"](page, msg), engine, args.runtime)
                browser.close()


if __name__ == "__main__":
    main()
