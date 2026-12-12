//! Read-only projection of authenticated ranked history for a known account.

use chess_core::{Color, GameResult, Variant};

use crate::{
    Key, Repository, StorageError,
    receipt::{Mode, ParticipantKind, RatingStatus},
    records::{Data, Kind},
    repository::{Backend, Result, valid_id},
};

#[derive(Debug, Eq, PartialEq)]
pub struct RankedGame {
    pub id: String,
    pub variant: Variant,
    pub time_control_id: String,
    pub color: Color,
    pub result: GameResult,
    pub opponent_bot_id: Option<String>,
}

pub struct RankedPage {
    pub games: Vec<RankedGame>,
    pub next: Option<String>,
}

impl<B: Backend> Repository<B> {
    /// Filters a bounded cache page. An empty page can still have a next cursor
    /// when the cached receipts belong to another account or are superseded.
    pub async fn ranked_history(&self, account: &str, after: Option<&str>) -> Result<RankedPage> {
        if !valid_id(account) {
            return Err(StorageError::Invalid);
        }
        let page = self.page(Kind::ServerReceipt, after, 20).await?;
        let mut games = Vec::with_capacity(page.records.len());
        for row in page.records {
            let Data::ServerReceipt(ref signed) = row.data else {
                return Err(StorageError::Invalid);
            };
            let settings = &signed.transcript.started.settings;
            let (color, opponent) = if settings.white.kind == ParticipantKind::Human
                && settings.white.id == account
            {
                (Color::White, &settings.black)
            } else if settings.black.kind == ParticipantKind::Human && settings.black.id == account
            {
                (Color::Black, &settings.white)
            } else {
                continue;
            };
            if matches!(signed.receipt.mode, Mode::Casual)
                || signed.receipt.rating_status == RatingStatus::Disputed
            {
                continue;
            }
            let Some(game_row) = self.get(&Key::new(Kind::Game, &row.id)).await? else {
                continue;
            };
            let Data::Game(ref game) = game_row.data else {
                return Err(StorageError::Invalid);
            };
            if row.validate(self.trust()).is_err()
                || game_row.validate(self.trust()).is_err()
                || signed.verify_game(game, self.trust()).is_err()
                || game.outcome.result == GameResult::Unfinished
            {
                continue;
            }
            games.push(RankedGame {
                id: row.id,
                variant: game.variant,
                time_control_id: settings.time_control_id.clone(),
                color,
                result: game.outcome.result,
                opponent_bot_id: (opponent.kind == ParticipantKind::Bot)
                    .then(|| opponent.id.clone()),
            });
        }
        Ok(RankedPage {
            games,
            next: page.next,
        })
    }
}
