"""V07, seed 23. Synthetic local data only. No external database argument."""
from collections import Counter
import base64
import os
from pathlib import Path
import random
import runpy
import subprocess
import sys
import tempfile

fixture = runpy.run_path("scripts/task22-server.py")


def journal():
    routes = [("b1","a3","c3"), ("g1","f3","h3"), ("b8","a6","c6"), ("g8","f6","h6")]
    rng = random.Random(23)
    state = [0]*4
    visits = Counter({(*state,0): 1})
    for index in range(132):
        color = index % 2
        choices = []
        for knight in (2*color, 2*color+1):
            for dest in ([1,2] if not state[knight] else [0]):
                after = state.copy()
                after[knight] = dest
                choices.append((visits[(*after,1-color)],knight,dest))
        rng.shuffle(choices)
        _, knight, dest = min(choices, key=lambda c:c[0])
        yield routes[knight][state[knight]] + routes[knight][dest]
        state[knight] = dest
        visits[(*state,1-color)] += 1


def model():
    for faults in (0,1,32):
        pending = list(range(64))
        for _ in range(100):
            pending = [i for i in pending[:32] if i < faults] + pending[32:]
        print("model only", faults, "persistent faults, healthy unfinished", len(pending)-faults)


if __name__ == "__main__":
    model()
    binary, pg = map(Path,sys.argv[1:3])
    with tempfile.TemporaryDirectory() as root, fixture["postgres"](Path(root),pg) as (_,url,sql):
        fixture["run"](binary, "migrate", env=dict(os.environ,DATABASE_URL=url("task22")))
        sql("CREATE TABLE disposable_deadline_fixture AS SELECT true AS allowed", "task22")
        env = dict(os.environ, CHESSRUST_DEADLINE_FIXTURE=url("task22"),
                   CHESSRUST_MOVES=" ".join(journal()), CHESSRUST_ROUNDS=sys.argv[3],
                   CHESSRUST_RECEIPT_SEED=base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("="))
        subprocess.run(["cargo","test","--config","profile.test.package.chess-core.opt-level=3","--locked","-p","chess-server","simultaneous_deadlines",
                        "--","--ignored","--nocapture"], env=env, check=True)
