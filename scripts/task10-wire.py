"""Task 10 closed protocol checks and transports for offline calibration."""
import json
from copy import deepcopy
from pathlib import Path
import runpy
import subprocess

WIRE = runpy.run_path("scripts/task9-wire.py")
SCHEMA = WIRE["SCHEMA"]
def browser_lab():
    return runpy.run_path("scripts/task9-browser.py")


def request(variant="standard", fen=WIRE["START"], moves=(), target=1200,
            seed=11, nodes=250_000, job_ms=None, clocks=None, counter=1,
            style="balanced"):
    message = WIRE["search"](variant, fen, moves, counter)
    search = message["payload"]
    search["budget"].update(max_nodes=nodes, max_depth=10, multi_pv=5,
                            deadline_ms=job_ms, thread_cap=1)
    flag, opponent = clocks if clocks else (None, None)
    return {**message, "kind": "bot_turn", "payload": {
        "search": search, "options": {
            "policy_version": 1, "target": target, "style": style, "seed": seed,
            "turn_started_ms": 0, "flag_at_ms": flag, "opponent_ms": opponent,
            "offered_draw": False, "previous": None,
        },
    }}


class NativeWire:
    def __init__(self, path, mode):
        self.process = subprocess.Popen([path, mode], text=True, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE)

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        self.process.stdin.close()
        assert self.process.wait(timeout=10) == 0
        self.process.stdout.close()

    def __call__(self, job):
        self.process.stdin.write((job if isinstance(job, str) else json.dumps(job)) + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline().strip()
        return line if line == "reject" else json.loads(line)


def open_worker(page, lab):
    page.evaluate("""async ({hello, loaded, ready}) => {
      window.botLab = new Worker('./compat-worker_loader.js', {type: 'module'});
      await new Promise((resolve, reject) => {
        const limit = setTimeout(() => reject(Error('handshake timeout')), 5000);
        botLab.onerror = reject;
        botLab.onmessage = ({data}) => {
          if (data === loaded) botLab.postMessage(hello);
          if (data === ready) { clearTimeout(limit); resolve(); }
        };
      });
    }""", {key.lower(): lab[key] for key in ("HELLO", "LOADED", "READY")})


def browser_job(page, job):
    return page.evaluate("""async job => {
      const origin = Math.floor(performance.timeOrigin + performance.now());
      const {options, search} = job.payload;
      options.turn_started_ms += origin;
      if (options.flag_at_ms !== null) options.flag_at_ms += origin;
      if (search.budget.deadline_ms !== null) search.budget.deadline_ms += origin;
      return await new Promise((resolve, reject) => {
        const limit = setTimeout(() => reject(Error('bot worker timeout')), 11000);
        botLab.onerror = reject;
        botLab.onmessage = ({data}) => {
          const reply = JSON.parse(data);
          if (reply.kind === 'progress') return;
          clearTimeout(limit);
          if (reply.kind === 'bot_decision') {
            reply.payload.play_at_ms -= origin;
            reply.payload.deadline_ms -= origin;
          }
          resolve(reply);
        };
        botLab.postMessage(JSON.stringify(job));
      });
    }""", job)


def cases():
    jobs = []
    for variant in ("standard", "chess960"):
        for target in (600, 1000, 1400, 1800, 2200):
            jobs.append(request(variant, WIRE["START"].replace("KQkq", "HAha") if variant == "chess960" else WIRE["START"], target=target, nodes=1600, counter=len(jobs) + 1))
        for fen, moves in (
            ("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", []),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", []),
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", []),
            (WIRE["START"], ["g1f3", "g8f6", "f3g1", "f6g8"] * 4),
        ):
            jobs.append(request(variant, fen.replace("KQkq", "HAha") if variant == "chess960" else fen, moves, nodes=1600, counter=len(jobs) + 1))
    jobs += [
        request(fen="4k3/8/8/8/8/8/8/4K2R w K - 0 1", moves=["e1g1"]),
        request("chess960", "4k3/8/8/8/8/8/8/5KR1 w G - 0 1", ["f1g1"]),
        request(nodes=1),
    ]
    return jobs


def validate(binary):
    positives = cases()
    with NativeWire(binary, "fixed-node") as native:
        replies = [native(message) for message in positives]
        assert all(m["kind"] == "bot_decision" for m in replies)
        for job, reply in zip(positives, replies, strict=True):
            assert reply["payload"]["deadline_ms"] == 10_000
            assert all(job[key] == reply[key] for key in
                       ("game_id", "request_id", "position_key", "generation"))
        assert replies[-1]["payload"]["partial_fallback"]
        assert replies[-1]["payload"]["nodes"] == 1

    job = positives[0]
    reply = replies[0]
    template = reply["payload"]
    replies += [{**reply, "payload": {**template, "action": action}} for action in [
        {"kind": "terminal"}, {"kind": "accept_draw"}, {"kind": "resign"},
        {"kind": "claim_draw", "claim": "ThreefoldRepetition", "proposed": "a2a4"},
        {"kind": "claim_draw", "claim": "FiftyMove", "proposed": None},
    ]]
    options = job["payload"]["options"]
    negative = []
    for field, value in [
        ("target", 99), ("target", 4001), ("target", "1200"), ("policy_version", 2),
        ("style", "unknown"), ("seed", -1), ("seed", WIRE["SAFE"] + 1),
        ("turn_started_ms", WIRE["SAFE"] + 1), ("flag_at_ms", -1), ("opponent_ms", "1000"),
        ("offered_draw", 1), ("previous", {"ply": 0, "losing_streak": 3}),
        ("previous", {"ply": 0, "losing_streak": 1, "other": 0}), ("extra", 1),
    ]:
        negative.append({**job, "payload": {**job["payload"], "options": {**options, field: value}}})
    for field in options:
        negative.append({**job, "payload": {
            **job["payload"], "options": {k: v for k, v in options.items() if k != field},
        }})
    for action in [
        {"kind": "terminal", "move": "a2a4"}, {"kind": "play", "move": "a2a9"},
        {"kind": "resign", "extra": 1}, {"kind": "claim_draw", "claim": "FiftyMove"},
        {"kind": "claim_draw", "claim": "invalid", "proposed": None},
    ]:
        negative.append({**reply, "payload": {**template, "action": action}})
    raw = json.dumps(job).replace('"seed": 11', '"seed": 11, "seed": 12')
    with NativeWire(binary, "decode") as native:
        for message in positives + replies:
            SCHEMA.validate(message)
            assert native(message) == message
        for message in negative:
            assert not SCHEMA.is_valid(message)
            assert native(message) == "reject", message
        assert native(raw) == "reject"
    expired = request(job_ms=0)
    forged = deepcopy(job)
    forged["position_key"] = "0" * 64
    stale = deepcopy(job)
    stale["payload"]["options"]["previous"] = {"ply": 0, "losing_streak": 1}
    bad_clock = deepcopy(job)
    bad_clock["payload"]["options"]["flag_at_ms"] = 90
    with NativeWire(binary, "fixed-node") as native:
        for message, code in [(expired, "deadline"), (forged, "invalid_position"),
                              (stale, "invalid_turn"), (bad_clock, "invalid_turn")]:
            SCHEMA.validate(message)
            result = native(message)
            assert result["kind"] == "error" and result["payload"]["code"] == code
    print(f"{len(positives) + len(replies)} positive, {len(negative)} structural negative, "
          "1 duplicate and 4 semantic negative cases passed")


if __name__ == "__main__":
    import sys
    validate(Path(sys.argv[1]))
