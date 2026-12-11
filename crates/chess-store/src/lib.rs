//! Task 1 persistence fixtures with one key and separate platform adapters.

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub mod web;

use chess_core::{BotId, ChessGame, Color, universe::PracticeOpponent};

/// Shared atomic profile update. The adapters perform read/apply/write in one transaction.
pub enum ProfileUpdate<'a> {
    Favorite {
        bot: BotId,
        selected: bool,
    },
    Completed {
        game: &'a ChessGame,
        opponent: PracticeOpponent,
        human: Color,
    },
}

impl ProfileUpdate<'_> {
    #[cfg(any(
        all(feature = "native", not(target_arch = "wasm32")),
        all(feature = "web", target_arch = "wasm32")
    ))]
    fn apply(
        self,
        state: &mut chess_core::universe::OpponentProfiles,
    ) -> Result<(), chess_core::universe::ProfileError> {
        match self {
            Self::Favorite { bot, selected } => state.set_favorite(bot, selected),
            Self::Completed {
                game,
                opponent,
                human,
            } => state.record_completed(game, opponent, human),
        }
    }
}
