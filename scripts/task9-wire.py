"""Cross-check handwritten v1 JSON Schema against the Rust worker DTO and semantics."""

import argparse
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess

from jsonschema import Draft202012Validator

SCHEMA = Draft202012Validator(json.loads(Path("SCHEMAS/worker-protocol.v1.schema.json").read_text()))
START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
SAFE = (1 << 53) - 1


def position_key(variant, fen, history):
    domain = b"ChessRust/worker-position/v1\0" + bytes([variant == "chess960"])
    return hashlib.sha256(domain + b"\0".join(x.encode() for x in [fen, *history]) + b"\0").hexdigest()


def search(variant="standard", fen=START, history=(), counter=1):
    return {
        "protocol_version": 1,
        "request_id": f"request-{counter}",
        "game_id": "fixture-game",
        "position_key": position_key(variant, fen, history),
        "generation": counter,
        "kind": "search",
        "payload": {
            "variant": variant, "initial_fen": fen, "history": list(history),
            "budget": {"max_nodes": 3200, "max_depth": 4, "deadline_ms": None, "multi_pv": 3,
                       "memory_cap_bytes": 1310720, "thread_cap": 4},
        },
    }


def fixtures():
    ep = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"
    promotions = "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1"
    mate = "7k/6Q1/6K1/8/8/8/8/8 b - - 0 1"
    repeat = ["g1f3", "g8f6", "f3g1", "f6g8"]
    cases = [
        search(),
        search(history=repeat * 3),
        search(history=repeat * 4),
        search(fen="4k3/8/8/8/8/8/8/4K2R w K - 0 1", history=["e1g1"]),
        search("chess960", "4k3/8/8/8/8/8/8/5KR1 w G - 0 1", ["f1g1"]),
    ]
    for variant in ("standard", "chess960"):
        cases.extend([search(variant, ep, ["e5d6"]), search(variant, mate)])
        cases.extend(search(variant, promotions, [f"a7b8{piece}"]) for piece in "qrbn")
    for index, case in enumerate(cases, 1):
        case["request_id"] = f"case-{index}"
        case["generation"] = index
    return cases


def run_native(binary, objects, mode=None):
    lines = [item if isinstance(item, str) else json.dumps(item) for item in objects]
    command = [str(binary), *([mode] if mode else [])]
    outcome = subprocess.run(command, input="\n".join(lines) + "\n",
                             text=True, capture_output=True, check=True)
    replies = outcome.stdout.splitlines()
    assert len(replies) == len(objects), outcome.stderr
    return [line if line.startswith("reject:") else json.loads(line) for line in replies]


def replacements(message, key, values):
    for value in values:
        copy = deepcopy(message)
        copy[key] = value
        yield copy


def corpus(binary):
    jobs = fixtures()
    results = run_native(binary, jobs, "execute")
    assert all(result["kind"] == "result" for result in results), results
    assert any(result["payload"]["terminal"] for result in results)
    assert all(result["payload"]["runtime_profile"] == "compat" for result in results)

    base = search()
    widths = []
    for cap in (1, 2, 4):
        job = deepcopy(base)
        job["payload"]["budget"]["thread_cap"] = cap
        widths.append(job)
    caps = run_native(binary, widths, "execute")
    assert caps[0] == caps[1] == caps[2], caps
    one = deepcopy(base)
    one["payload"]["budget"]["max_nodes"] = 1
    bounded = run_native(binary, [one], "execute")[0]
    assert bounded["kind"] == "result" and bounded["payload"]["nodes"] == 1
    assert bounded["payload"]["outcome"] == "partial" and bounded["payload"]["completed_depth"] == 0
    assert bounded["payload"]["best_move"] and not bounded["payload"]["lines"]
    cancel = {**base, "kind": "cancel", "payload": {}}
    progress = {**base, "kind": "progress", "payload": {"nodes": 500, "completed_depth": 1}}
    error = {**base, "kind": "error", "payload": {"code": "test", "message": "Test error"}}
    mate_result = deepcopy(results[0])
    mate_result["payload"]["lines"][0]["eval"] = {"kind": "mate", "side": "white", "plies": 1}
    escaped = json.dumps(base).replace('"search"', '"sea\\u0072ch"')
    positive = [*jobs, *results, cancel, progress, error, mate_result, escaped]
    assert all(SCHEMA.is_valid(json.loads(item) if isinstance(item, str) else item) for item in positive)
    assert run_native(binary, positive) == [
        json.loads(item) if isinstance(item, str) else item for item in positive
    ]

    negative = []
    for selector, values in [
        ("protocol_version", [2, "1"]), ("generation", [-1, SAFE + 1]),
        ("request_id", ["", "X" * 129]), ("game_id", ["", "X" * 129]),
        ("position_key", ["a" * 63, "Z" * 64]), ("kind", ["ping"]),
        ("payload", [None, [], 1]),
    ]:
        negative.extend(replacements(base, selector, values))
    negative += [{**base, "extra": 1}, {**cancel, "payload": {"extra": 1}}]
    negative += [{k: v for k, v in base.items() if k != absent} for absent in base]
    for selector, values in [
        ("max_nodes", [0, SAFE + 1]), ("max_depth", [0, 129]),
        ("deadline_ms", [-1, SAFE + 1]), ("multi_pv", [0, 6]),
        ("memory_cap_bytes", [0, SAFE + 1]), ("thread_cap", [0, 5]),
        ("unknown", [1]),
    ]:
        for budget in replacements(base["payload"]["budget"], selector, values):
            negative.append({**base, "payload": {**base["payload"], "budget": budget}})
    for absent in base["payload"]["budget"]:
        budget = {k: v for k, v in base["payload"]["budget"].items() if k != absent}
        negative.append({**base, "payload": {**base["payload"], "budget": budget}})
    for selector, values in [
        ("initial_fen", ["", "x" * 257]), ("variant", ["Standard"]),
        ("history", [["a1a9"], ["a1a2Q"], ["a1a2"] * 100001]), ("extra", [1]),
    ]:
        negative.extend({**base, "payload": payload}
                        for payload in replacements(base["payload"], selector, values))
    reply = results[0]
    for selector, values in [
        ("best_move", ["a9a1"]), ("terminal", ["false"]), ("completed_depth", [129]),
        ("nodes", [-1, SAFE + 1]), ("elapsed_ms", [-1]), ("runtime_profile", ["auto"]),
        ("engine_version", [""]), ("eval_version", [""]), ("asset_version", [""]),
        ("outcome", ["timeout"]), ("lines", [reply["payload"]["lines"] * 3]), ("extra", [1]),
    ]:
        negative.extend({**reply, "payload": payload}
                        for payload in replacements(reply["payload"], selector, values))
    for absent in reply["payload"]:
        negative.append({**reply, "payload": {k: v for k, v in reply["payload"].items() if k != absent}})
    for bad_line in [
        {"pv": []}, {"pv": ["a1a2"] * 129}, {"bound": "unknown"},
        {"eval": {"kind": "cp", "value": 100001}},
        {"eval": {"kind": "mate", "side": "red", "plies": 2}}, {"extra": 1},
    ]:
        negative.append({**reply, "payload": {**reply["payload"],
                        "lines": [{**reply["payload"]["lines"][0], **bad_line}]}})
    negative.extend([{**progress, "payload": {"nodes": -1, "completed_depth": 0}},
                     {**error, "payload": {"code": "x", "message": "x" * 2049}}])
    assert all(not SCHEMA.is_valid(item) for item in negative)
    assert all(isinstance(reply, str) for reply in run_native(binary, negative))
    duplicate = [
        json.dumps(base).replace('"kind": "search"', '"kind": "search", "kind": "search"'),
        json.dumps(base).replace('"max_depth": 4', '"max_depth": 4, "max_depth": 4'),
        json.dumps(reply).replace('"kind": "cp"', '"kind": "cp", "kind": "cp"'),
        "{", " " * (1 << 20) + json.dumps(cancel),
    ]
    assert all(isinstance(reply, str) for reply in run_native(binary, duplicate))
    invalid_jobs = [
        (search(history=["e2e5"]), "invalid_history"),
        (search(history=["g1f3", "g8f6", "f3g1", "f6g8"] * 4 + ["e2e4"]), "invalid_history"),
        ({**base, "position_key": "0" * 64}, "invalid_position"),
        (search(fen=START[:-1] + "01"), "invalid_position"),
        (search(fen="bad FEN"), "invalid_position"),
        ({**base, "payload": {**base["payload"], "budget": {**base["payload"]["budget"],
            "memory_cap_bytes": 23}}}, "invalid_budget"),
        ({**base, "payload": {**base["payload"], "budget": {**base["payload"]["budget"],
            "deadline_ms": 0}}}, "deadline"),
    ]
    answers = run_native(binary, [job for job, _ in invalid_jobs], "execute")
    for (request, code), answer in zip(invalid_jobs, answers, strict=True):
        SCHEMA.validate(request)
        SCHEMA.validate(answer)
        assert answer["kind"] == "error" and answer["payload"]["code"] == code, answer
        assert answer["request_id"] == request["request_id"]
    print(json.dumps({"schema_positive": len(positive), "schema_negative": len(negative),
                      "raw_rejections": len(duplicate), "semantic_rejections": len(invalid_jobs),
                      "native_search_fixtures": len(jobs), "same_compat_result_with_caps": [1, 2, 4],
                      "single_node_limit_result": bounded["payload"]}))


def android(binary, android_binary, serial):
    device = ["adb", "-s", serial]
    remote = "/data/local/tmp/chessrust-task9-wire"
    def adb(*args, **kwargs):
        return subprocess.run([*device, *args], check=True, text=True, capture_output=True, **kwargs).stdout
    try:
        adb("push", str(android_binary), remote)
        adb("shell", "chmod", "700", remote)
        jobs = fixtures()
        expected = run_native(binary, jobs, "execute")
        payload = "\n".join(json.dumps(job) for job in jobs) + "\n"
        actual = [json.loads(line) for line in adb("shell", "-T", remote, "execute", input=payload).splitlines()]
        assert actual == expected
        for result in actual:
            SCHEMA.validate(result)
        print(json.dumps({"device": adb("shell", "getprop", "ro.product.model").strip(),
                          "api_level": adb("shell", "getprop", "ro.build.version.sdk").strip(),
                          "abi": adb("shell", "getprop", "ro.product.cpu.abi").strip(),
                          "binary_sha256": hashlib.sha256(android_binary.read_bytes()).hexdigest(),
                          "fixture_count": len(jobs), "identical_to_host": True}))
    finally:
        adb("shell", "rm", "-f", remote)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--android-binary", type=Path)
    parser.add_argument("--android-serial", default="emulator-5554")
    args = parser.parse_args()
    if args.android_binary:
        android(args.binary, args.android_binary, args.android_serial)
    else:
        corpus(args.binary)
