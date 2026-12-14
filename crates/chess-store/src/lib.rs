//! Local persistence core, backup codecs, and native/WASM repository adapters.

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub mod web;

use chess_core::{BotId, ChessGame, Color, universe::PracticeOpponent};

/// Shared atomic profile update. The adapters perform read/apply/write in one transaction.
pub enum ProfileUpdate<'a> {
    Rival {
        bot: BotId,
        selected: bool,
    },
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
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    fn apply(
        self,
        state: &mut chess_core::universe::OpponentProfiles,
    ) -> Result<(), chess_core::universe::ProfileError> {
        match self {
            Self::Rival { bot, selected } => state.set_rival(bot, selected),
            Self::Favorite { bot, selected } => state.set_favorite(bot, selected),
            Self::Completed {
                game,
                opponent,
                human,
            } => state.record_completed(game, opponent, human),
        }
    }
}

pub mod backup;
pub mod ipc;
pub mod opening;
mod personal;
pub mod receipt;
pub mod records;
mod repository;

pub use personal::{RankedGame, RankedPage};
pub use repository::{
    Capability, Key, Memory, Page, Recovery, Repository, SaveState, Snapshot, StorageError,
};

#[doc(hidden)]
pub use repository::Backend;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PracticeUpdate {
    Rival {
        bot: BotId,
        selected: bool,
    },
    Favorite {
        bot: BotId,
        selected: bool,
    },
    Completed {
        record: Box<chess_core::universe::PracticeRecord>,
    },
}

impl TryFrom<ProfileUpdate<'_>> for PracticeUpdate {
    type Error = chess_core::universe::ProfileError;

    fn try_from(update: ProfileUpdate<'_>) -> Result<Self, Self::Error> {
        use chess_core::universe::OpponentProfiles;
        Ok(match update {
            ProfileUpdate::Rival { bot, selected } => Self::Rival { bot, selected },
            ProfileUpdate::Favorite { bot, selected } => Self::Favorite { bot, selected },
            ProfileUpdate::Completed {
                game,
                opponent,
                human,
            } => Self::Completed {
                record: Box::new(OpponentProfiles::practice_record(game, opponent, human)?),
            },
        })
    }
}
