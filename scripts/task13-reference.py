"""Independent finite mate and sacrifice fixtures using the existing python-chess dev reference."""

import chess

SACRIFICE = "8/8/8/Q7/2n2K1k/8/2R3r1/8 w - - 0 1"
MATE = "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1"
CAPTURE = "4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1"


def forced(board, winner, plies):
    if board.is_checkmate():
        return board.turn != winner
    if not plies or board.is_game_over(claim_draw=True):
        return False
    combine = any if board.turn == winner else all
    return combine(forces_after(board, move, winner, plies) for move in list(board.legal_moves))


def forces_after(board, move, winner, plies):
    board.push(move)
    result = forced(board, winner, plies - 1)
    board.pop()
    return result


for is_960 in [False, True]:
    board = chess.Board(SACRIFICE, chess960=is_960)
    wins = [move for move in board.legal_moves if forces_after(board, move, chess.WHITE, 3)]
    assert len(wins) == 1 and board.san(wins[0]) == "Qg5+"
    assert not board.is_capture(wins[0])
    assert not forces_after(board, wins[0], chess.WHITE, 1)
    board.push(wins[0])
    capture = board.parse_san("Rxg5")
    assert board.is_capture(capture) and board.piece_at(capture.to_square).piece_type == chess.QUEEN
    assert forces_after(board, capture, chess.WHITE, 2)
    board = chess.Board(MATE, chess960=is_960)
    mates = [board.san(move) for move in board.legal_moves if forces_after(board, move, chess.WHITE, 1)]
    assert len(mates) == 4
    board.push_san("Qe6")
    assert board.is_stalemate()
    board = chess.Board(CAPTURE, chess960=is_960)
    capture = board.parse_san("Rxd5")
    assert board.is_capture(capture) and board.piece_at(capture.to_square).piece_type == chess.QUEEN
    assert board.piece_at(capture.from_square).piece_type == chess.ROOK
    print("Chess960" if is_960 else "Standard", "unique mate-in-two with exposed queen:", "Qg5+",
          "| negative: immediate queen gain Rxd5 | missed-mate equivalents:", " ".join(sorted(mates)))
