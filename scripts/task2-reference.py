"""Compare the Rust Standard boundary with development-only python-chess 1.11.2."""

import random
import subprocess
import sys

import chess

GOLDENS = [
    (chess.STARTING_FEN, [20, 400, 8902, 197281]),
    ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
     [48, 2039, 97862]),
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", [14, 191, 2812]),
    ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", [6, 264, 9467]),
]
SPECIALS = [
    "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 42 70000",
    "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
    "4k3/8/8/8/8/8/p7/1R2K3 b - - 0 1",
    "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
    "4k3/8/8/r4pPK/8/8/8/8 w - f6 0 2",
    "4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 2",
    "4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1",
    "7k/8/5KQ1/8/8/8/8/8 w - - 149 1",
]


def perft(board, depth):
    if depth == 1:
        return board.legal_moves.count()
    nodes = 0
    for move in board.legal_moves:
        board.push(move)
        nodes += perft(board, depth - 1)
        board.pop()
    return nodes


def compare(process, board):
    fen = board.fen(en_passant="fen")
    process.stdin.write(fen + "\n")
    process.stdin.flush()
    actual = {}
    while line := process.stdout.readline().rstrip("\n"):
        uci, san, after = line.split("\t")
        assert uci not in actual, (fen, uci)
        actual[uci] = san, after
    assert process.poll() is None, fen
    expected = {}
    for move in board.legal_moves:
        san = board.san(move)
        board.push(move)
        expected[move.uci()] = san, board.fen(en_passant="fen")
        board.pop()
    assert actual == expected, (fen, actual, expected)
    return len(expected)


def main():
    assert chess.__version__ == "1.11.2"
    print("python-chess", chess.__version__, "GPL-3.0-or-later, development only")
    print("Published fixtures https://www.chessprogramming.org/Perft_Results")
    for fen, golden in GOLDENS:
        counts = [perft(chess.Board(fen), depth) for depth in range(1, len(golden) + 1)]
        assert counts == golden, (fen, counts, golden)
        print(f"{fen} | {counts}")
    rng = random.Random(0x723B68)
    positions = 0
    legal = 0
    with subprocess.Popen([sys.argv[1], "--positions"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as process:
        for fen in [*(fen for fen, _ in GOLDENS), *SPECIALS]:
            legal += compare(process, chess.Board(fen))
            positions += 1
        for _ in range(16):
            board = chess.Board()
            for ply in range(128):
                if ply % 2 == 0:
                    legal += compare(process, board)
                    positions += 1
                moves = sorted(board.legal_moves, key=lambda move: move.uci())
                if not moves:
                    break
                board.push(rng.choice(moves))
        process.stdin.close()
        assert process.wait(timeout=10) == 0
    print(f"seed 723b68: {positions} positions and {legal} legal moves matched UCI, SAN and after-FEN")


if __name__ == "__main__":
    main()
