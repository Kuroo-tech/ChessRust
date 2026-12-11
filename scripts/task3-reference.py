"""Compare both Rust rule variants with independent python-chess 1.11.2."""

import random
import subprocess
import sys

import chess

STANDARD = [
    (chess.STARTING_FEN, [20, 400, 8902, 197281]),
    ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
     [48, 2039, 97862]),
]
CHESS960 = [
    ("1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9",
     [29, 502, 14569, 287739]),
    ("rbbqn1kr/pp2p1pp/6n1/2pp1p2/2P4P/P7/BP1PPPP1/R1BQNNKR w HAha - 0 9",
     [27, 916, 25798, 890435]),
    ("rqbbknr1/1ppp2pp/p5n1/4pp2/P7/1PP5/1Q1PPPPP/R1BBKNRN w GAga - 0 9",
     [24, 600, 15347, 408207]),
    ("rkb2bnr/pp2pppp/2p1n3/3p4/q2P4/5NP1/PPP1PP1P/RKBNQBR1 w Aha - 0 9",
     [29, 861, 24504, 763454]),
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


def board_fen(board):
    return board.fen(shredder=board.chess960, en_passant="fen")


def exchange(process, request):
    process.stdin.write(request + "\n")
    process.stdin.flush()
    while True:
        line = process.stdout.readline()
        assert line, (request, process.poll())
        if line == "\n":
            return
        yield line.rstrip("\n")


def compare(process, board, depth=0, golden=None):
    assert board.is_valid(), (board.status(), board_fen(board))
    name = "chess960" if board.chess960 else "standard"
    fen = board_fen(board)
    lines = exchange(process, f"{name}\t{depth}\t{fen}")
    nodes, canonical = next(lines).split("\t")
    assert canonical == fen, (name, fen, canonical)
    if depth:
        expected = perft(board, depth)
        assert int(nodes) == expected, (name, fen, depth, nodes, expected)
        if golden is not None:
            assert expected == golden, (name, fen, depth, expected, golden)
    actual = {}
    for line in lines:
        uci, san, after = line.split("\t")
        assert uci not in actual, (fen, uci)
        actual[uci] = san, after
    expected = {}
    for move in board.legal_moves:
        san = board.san(move)
        uci = board.uci(move)
        board.push(move)
        expected[uci] = san, board_fen(board)
        board.pop()
    assert actual == expected, (name, fen,
                                {uci: data for uci, data in actual.items() if expected.get(uci) != data},
                                {uci: data for uci, data in expected.items() if actual.get(uci) != data})
    return len(expected)


def castling_cases():
    for king in chess.SquareSet(chess.BB_RANK_1):
        for rook in chess.SquareSet(chess.BB_RANK_1 & ~chess.BB_SQUARES[king]):
            bare = chess.Board.empty(chess960=True)
            bare.set_piece_at(king, chess.Piece(chess.KING, chess.WHITE))
            bare.set_piece_at(rook, chess.Piece(chess.ROOK, chess.WHITE))
            enemy_king = chess.E8 if rook != chess.E1 else chess.D8
            bare.set_piece_at(enemy_king, chess.Piece(chess.KING, chess.BLACK))
            bare.castling_rights = chess.BB_SQUARES[rook]
            yield bare
            yield bare.mirror()
            for kind, squares in [
                (chess.ROOK, [*chess.SquareSet(chess.BB_RANK_1), *chess.SquareSet(chess.BB_RANK_8)]),
                (chess.BISHOP, [chess.B2, chess.D2, chess.F2, chess.H2]),
            ]:
                for square in squares:
                    if bare.piece_at(square):
                        continue
                    board = bare.copy(stack=False)
                    board.set_piece_at(square, chess.Piece(kind, chess.BLACK))
                    if board.is_valid():
                        yield board
                        yield board.mirror()


def main():
    assert chess.__version__ == "1.11.2"
    print("python-chess 1.11.2 (GPL-3.0-or-later, development only)")
    print("Standard published vectors https://www.chessprogramming.org/Perft_Results")
    print("Chess960 published vectors https://docs.rs/crate/cozy-chess/0.3.4/source/src/board/movegen/tests.rs")
    rng = random.Random(0x162F8B)
    totals = {"Standard": [0, 0], "Chess960": [0, 0]}

    with subprocess.Popen([sys.argv[1], "--positions"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as process:
        def count(board, depth=0, golden=None):
            key = "Chess960" if board.chess960 else "Standard"
            totals[key][0] += 1
            totals[key][1] += compare(process, board, depth, golden)

        for variant, goldens in [(False, STANDARD), (True, CHESS960)]:
            for fen, nodes in goldens:
                for depth, expected in enumerate(nodes, 1):
                    count(chess.Board(fen, chess960=variant), depth, expected)
                print(f"{fen} | Perft depths 1–{len(nodes)}: {nodes}", flush=True)

        for idx in range(960):
            board = chess.Board.from_chess960_pos(idx)
            assert list(exchange(process, f"start\t{idx}")) == [f"{board_fen(board)}\t{idx}"]
            count(board, depth=1)
        print("All 960 start FENs, index roundtrips and legal move sets match.", flush=True)

        castling = 0
        for board in castling_cases():
            count(board)
            castling += 1
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 70000",
            "1r2k3/P7/8/8/8/8/8/4K3 w - - 149 1",
            "1r2k2r/8/8/8/8/8/8/1R2K2R w HBhb - 0 1",
        ]:
            board = chess.Board(fen, chess960=True)
            count(board, depth=2)
            count(board.mirror(), depth=2)
        print(f"{castling} castling geometry/attack positions plus mirrored EP/promotion/rights cases.", flush=True)

        for variant in [False, True]:
            for _ in range(20):
                board = chess.Board.from_chess960_pos(rng.randrange(960)) if variant else chess.Board()
                for ply in range(100):
                    if ply % 4 == 0:
                        count(board, depth=2 if ply % 40 == 0 else 0)
                    moves = sorted(board.legal_moves, key=board.uci)
                    if not moves:
                        break
                    board.push(rng.choice(moves))
        process.stdin.close()
        assert process.wait(timeout=10) == 0

    for variant, (positions, moves) in totals.items():
        print(f"{variant}: {positions} positions and {moves} UCI/SAN/successor-FEN comparisons")
    print("Random legal paths seeded with 162f8b.")


if __name__ == "__main__":
    main()
