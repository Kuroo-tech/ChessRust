"""Compare linked trees and canonical export against development-only python-chess."""

import io
import subprocess
import sys

import chess
import chess.pgn


def parse(pgn):
    stream = io.StringIO(pgn)
    games = []
    while game := chess.pgn.read_game(stream):
        assert not game.errors, game.errors
        games.append(game)
    return games


def tree(game):
    def line(node):
        board = node.board()
        return [
            (board.uci(child.move), board.san(child.move), sorted(child.nags),
             child.starting_comment.strip(), child.comment.strip(), line(child))
            for child in node.variations
        ]
    return game.board().fen(shredder=game.board().chess960), game.headers["Result"], line(game)


def main():
    assert chess.__version__ == "1.11.2"
    _, binary = sys.argv
    original = parse(subprocess.check_output([binary, "--original"], text=True))
    canonical = parse(subprocess.check_output([binary, "--export"], text=True))
    assert len(original) == len(canonical) == 2
    assert [tree(game) for game in original] == [tree(game) for game in canonical]
    assert {game.board().chess960 for game in canonical} == {False, True}
    print("python-chess 1.11.2 matched both original/annotated PGNs, variants, initial positions, legal paths, SAN, comments, NAGs and ordered nested variations.")


if __name__ == "__main__":
    main()
