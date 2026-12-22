//! Per-game bridge from Chess.com JSON payloads into `chess_core::import_pgn`.

use chess_core::{GameId, ImportedGame, PgnErrorKind, Variant, import_pgn};

use super::MAX_GAME_PGN_BYTES;
use super::dto::{ChessComGame, GameRules};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedChessComGame {
    pub source_index: usize,
    pub source_uuid: Option<String>,
    pub imported: ImportedGame,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SkipReason {
    UnsupportedVariant(String),
    MissingPgn,
    PgnTooLarge,
    MultiGamePayload,
    VariantMismatch,
    Parse(PgnErrorKind),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkippedChessComGame {
    pub source_index: usize,
    pub source_uuid: Option<String>,
    pub reason: SkipReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchImportReport {
    pub imported: Vec<ImportedChessComGame>,
    pub skipped: Vec<SkippedChessComGame>,
}

/// Validate and import a single Chess.com game into a read-only `ImportedGame`.
///
/// The PGN text is parsed directly so Chess960 Shredder-FEN headers inside `pgn`
/// remain authoritative even when top-level JSON `initial_setup` uses `KQkq`.
pub fn import_chesscom_game(game: &ChessComGame, id: GameId) -> Result<ImportedGame, SkipReason> {
    let expected_variant = match &game.rules {
        GameRules::Chess => Variant::Standard,
        GameRules::Chess960 => Variant::Chess960,
        GameRules::Unsupported(name) => {
            return Err(SkipReason::UnsupportedVariant(name.clone()));
        }
    };
    let Some(pgn) = game.pgn.as_deref().filter(|s| !s.trim().is_empty()) else {
        return Err(SkipReason::MissingPgn);
    };
    if pgn.len() > MAX_GAME_PGN_BYTES {
        return Err(SkipReason::PgnTooLarge);
    }
    // Assign distinct IDs if a payload smuggles multiple games so the count check catches it.
    let parsed = import_pgn(pgn.as_bytes(), |index| {
        GameId(id.0.wrapping_add(index.saturating_sub(1) as u128))
    })
    .map_err(|err| SkipReason::Parse(err.kind))?;
    let mut games = parsed.into_games();
    if games.len() != 1 {
        return Err(SkipReason::MultiGamePayload);
    }
    let single = games.pop().ok_or(SkipReason::MultiGamePayload)?;
    if single.record().dto().variant != expected_variant {
        return Err(SkipReason::VariantMismatch);
    }
    Ok(single)
}

/// Import each game independently so missing, unsupported, or corrupt entries do not abort the batch.
pub fn import_chesscom_games(
    games: &[ChessComGame],
    mut allocate_id: impl FnMut(usize, &ChessComGame) -> GameId,
) -> BatchImportReport {
    let mut imported = Vec::new();
    let mut skipped = Vec::new();
    for (source_index, game) in games.iter().enumerate() {
        let id = allocate_id(source_index, game);
        match import_chesscom_game(game, id) {
            Ok(game_record) => imported.push(ImportedChessComGame {
                source_index,
                source_uuid: game.uuid.clone(),
                imported: game_record,
            }),
            Err(reason) => skipped.push(SkippedChessComGame {
                source_index,
                source_uuid: game.uuid.clone(),
                reason,
            }),
        }
    }
    BatchImportReport { imported, skipped }
}
