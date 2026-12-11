"""Independent python-chess legality oracle and development-only Stockfish opponent."""

import argparse
from pathlib import Path
import random
import subprocess

import chess
import chess.engine


SEED = 0xC47E8BCF51927D31
POSITIONS = 64
GAME_PLIES = 16
MATCH_NODES = 1200


def fen(board):
    return board.shredder_fen(en_passant="fen") if board.chess960 else board.fen(en_passant="fen")


def uci(board, move):
    return board.uci(move, chess960=board.chess960)


def scalar(binary, board, nodes=1500, depth=4):
    root = board.root()
    replay = root.copy(stack=False)
    path = []
    for move in board.move_stack:
        path.append(uci(replay, move))
        replay.push(move)
    raw = subprocess.check_output(
        [binary, "probe", "960" if board.chess960 else "standard", fen(root), str(nodes), str(depth), *path],
        text=True,
    ).splitlines()
    legal = {uci(board, move) for move in board.legal_moves}
    assert set(raw[0].split("\t")[1].split()) == legal, (fen(board), raw[0], legal)
    header = raw[1].split("\t")
    assert int(header[3]) <= nodes, raw
    assert (header[1] == "-") == board.is_game_over(), (fen(board), raw)
    entries = []
    for row in raw[2:]:
        _, bound, evaluation, pv = row.split("\t")
        assert bound == "Exact", raw
        cursor = board.copy(stack=True)
        for text in pv.split():
            move = cursor.parse_uci(text)
            assert move in cursor.legal_moves, (fen(cursor), row)
            cursor.push(move)
        entries.append((evaluation, pv.split()[0]))
    assert len({move for _, move in entries}) == len(entries) <= min(len(legal), 3), raw
    if entries:
        assert header[1] == entries[0][1], raw
    return header, entries


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("scalar", type=Path)
    parser.add_argument("stockfish", type=Path)
    args = parser.parse_args()
    binary = str(args.scalar.resolve())
    rng = random.Random(SEED)
    print(f"python-chess {chess.__version__}; seed=0x{SEED:x}; differential positions={POSITIONS}")
    with chess.engine.SimpleEngine.popen_uci(str(args.stockfish.resolve())) as opponent:
        opponent.configure({"Threads": 1, "Hash": 8})
        print(f"Reference {opponent.id}; one thread; 8 MiB hash; diagnostic cap={GAME_PLIES} plies; {MATCH_NODES} nodes/move")
        for text, solution in [
            ("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1", "mate"),
            ("8/8/8/8/8/6k1/5q2/7K b - - 0 1", "mate"),
            ("4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1", "d4d5"),
            ("7k/8/6K1/8/8/8/8/7R b - - 0 1", "h8g8"),
        ]:
            board = chess.Board(text)
            header, _ = scalar(binary, board, 12_000, 4)
            reference = opponent.play(board, chess.engine.Limit(nodes=10_000)).move
            selected = board.parse_uci(header[1])
            if solution == "mate":
                for move in (selected, reference):
                    test = board.copy()
                    test.push(move)
                    assert test.is_checkmate(), (text, move)
            else:
                assert uci(board, selected) == uci(board, reference) == solution, (text, header, reference)
            print(f"tactic {text} | scalar={selected} | reference={reference} | {solution}")

        for text, reason in [
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 150 1", "Checkmate"),
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 150 1", "Stalemate"),
            ("4k3/8/8/8/8/8/6B1/4K3 w - - 0 1", "DeadPosition"),
            ("4k3/8/8/8/8/8/6R1/4K3 w - - 150 1", "SeventyFiveMove"),
        ]:
            board = chess.Board(text)
            header, entries = scalar(binary, board)
            assert not entries and reason in header[5], header
            print(f"terminal {fen(board)} | python={board.outcome().termination.name} | scalar={reason}")

        positions = [
            chess.Board("4k3/8/8/8/8/8/8/5KR1 w G - 0 1", chess960=True),
            chess.Board("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"),
            chess.Board("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1"),
            chess.Board("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"),
        ]
        for start in [chess.Board(), chess.Board.from_chess960_pos(333)]:
            board = start.copy()
            for _ in range((POSITIONS - 4) // 2):
                if board.is_game_over():
                    board = start.copy()
                move = rng.choice(sorted(board.legal_moves, key=lambda move: uci(board, move)))
                board.push(move)
                positions.append(board.copy())
        for index, board in enumerate(positions):
            head, entries = scalar(binary, board, 1000, 3)
            print(f"differential {index:02d} {board.chess960} {fen(board)} | legal={board.legal_moves.count()} | best={head[1]} | lines={len(entries)} | nodes={head[3]}")
        assert len(positions) == POSITIONS

        for opening in (chess.Board(), chess.Board.from_chess960_pos(333)):
            for _ in range(4):
                opening.push(rng.choice(sorted(opening.legal_moves, key=lambda move: uci(opening, move))))
            for scalar_color in (chess.WHITE, chess.BLACK):
                board = opening.copy()
                token = object()
                played = []
                for _ in range(GAME_PLIES):
                    if board.is_game_over():
                        break
                    if board.turn == scalar_color:
                        head, _ = scalar(binary, board, MATCH_NODES)
                        move = board.parse_uci(head[1])
                    else:
                        move = opponent.play(board, chess.engine.Limit(nodes=MATCH_NODES), game=token).move
                    assert move in board.legal_moves
                    played.append(uci(board, move))
                    board.push(move)
                print(f"reference-game variant={'960' if opening.chess960 else 'standard'} opening={fen(opening)} scalar={'white' if scalar_color else 'black'} result={board.result()} plies={len(played)} {' '.join(played)}")


if __name__ == "__main__":
    main()
