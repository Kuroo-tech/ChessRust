//! Connects the finite roster to the existing branch-first selection and game reducer.

use std::collections::BTreeSet;

use chess_core::{
    BotId, Chess960Start, ChessGame, Color, GameId, LiveTimeControl, MonotonicMs, RealtimePreset,
    StartGame, StartPosition, Variant,
    universe::{BotProfile, PracticeOpponent, ROSTER},
};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{RngCore, SeedableRng},
};

use crate::matchmaking::{
    AiCandidate, AiChoice, AiMatch, AiMatchError, AiPlay, AiRequest, AiRoute, AiSelection,
    ColorChoice, select_ai_with_favorites,
};

pub fn select_roster(
    request: AiRequest,
    time: Option<RealtimePreset>,
    favorites: &BTreeSet<BotId>,
    seed: [u8; 32],
) -> Result<AiSelection, AiMatchError> {
    let time = match request.play {
        AiPlay::Ranked { preset, .. } => Some(preset),
        AiPlay::Practice { .. } => time,
    };
    let mut eligible = Vec::with_capacity(ROSTER.len());
    for profile in ROSTER
        .iter()
        .filter(|profile| profile.supports(request.variant, time))
    {
        eligible.push((
            profile,
            time.and_then(|preset| profile.qualified_anchor(request.variant, preset)),
        ));
    }
    let roster: Vec<_> = eligible
        .iter()
        .map(|(profile, anchor)| AiCandidate {
            id: profile.id,
            variant: request.variant,
            practice_target: profile.practice_target(),
            anchors: anchor.as_slice(),
        })
        .collect();
    select_ai_with_favorites(request, &roster, favorites, seed)
}

#[derive(Debug, Eq, PartialEq)]
pub enum PracticeError {
    Selection(AiMatchError),
    Unavailable,
    InvalidId,
    Clock,
    Game(chess_core::GameError),
}

impl From<AiMatchError> for PracticeError {
    fn from(error: AiMatchError) -> Self {
        Self::Selection(error)
    }
}

pub struct PendingPractice {
    id: GameId,
    selected: AiMatch,
    opponent: PracticeOpponent,
    position: StartPosition,
    time: Option<RealtimePreset>,
    ready_at: MonotonicMs,
}

pub struct PracticeGame {
    game: ChessGame,
    opponent: PracticeOpponent,
    route: AiRoute,
    human: Color,
    time: Option<RealtimePreset>,
}

impl PendingPractice {
    pub fn new(
        request: AiRequest,
        time: Option<RealtimePreset>,
        id: GameId,
        seed: [u8; 32],
        now: MonotonicMs,
        favorites: &BTreeSet<BotId>,
    ) -> Result<Self, PracticeError> {
        if id.0 == 0 {
            return Err(PracticeError::InvalidId);
        }
        if !matches!(request.play, AiPlay::Practice { .. }) {
            return Err(PracticeError::Unavailable);
        }
        let AiSelection::Selected(selected) = select_roster(request, time, favorites, seed)? else {
            return Err(PracticeError::Unavailable);
        };
        let profile = BotProfile::by_id(selected.bot).ok_or(PracticeError::Unavailable)?;
        let mut rng = ChaCha8Rng::from_seed(seed);
        let start_seed = rng.next_u64();
        let position = match request.variant {
            Variant::Standard => StartPosition::Standard,
            Variant::Chess960 => {
                let mut start_rng = ChaCha8Rng::seed_from_u64(start_seed);
                StartPosition::Chess960(
                    Chess960Start::random(start_seed, || start_rng.next_u32())
                        .map_err(|_| PracticeError::Unavailable)?,
                )
            }
        };
        let seed = rng.next_u64() & chess_core::worker::SAFE_INTEGER;
        let ready_at = now
            .0
            .checked_add(u64::from(selected.presentation_ms))
            .map(MonotonicMs)
            .ok_or(PracticeError::Clock)?;
        Ok(Self {
            id,
            selected,
            opponent: PracticeOpponent::pin(profile, id, seed),
            position,
            time,
            ready_at,
        })
    }

    pub fn match_details(&self) -> AiMatch {
        self.selected
    }

    pub fn setup(&self) -> (Variant, Option<RealtimePreset>) {
        let variant = match &self.position {
            StartPosition::Standard => Variant::Standard,
            StartPosition::Chess960(_) => Variant::Chess960,
            StartPosition::Custom(position) => position.variant(),
        };
        (variant, self.time)
    }

    pub fn ready(&self, now: MonotonicMs) -> bool {
        now.0 >= self.ready_at.0
    }

    pub fn start(self, now: MonotonicMs) -> Result<PracticeGame, PracticeError> {
        if !self.ready(now) {
            return Err(PracticeError::Clock);
        }
        let start = StartGame::casual(
            self.id,
            self.position,
            self.time.map(LiveTimeControl::Preset),
            now,
        );
        let game = ChessGame::start(start).map_err(PracticeError::Game)?;
        Ok(PracticeGame {
            game,
            opponent: self.opponent,
            route: self.selected.route,
            human: self.selected.human_color,
            time: self.time,
        })
    }
}

impl PracticeGame {
    pub fn into_local(self) -> (ChessGame, PracticeOpponent, Color, AiRoute) {
        (self.game, self.opponent, self.human, self.route)
    }

    pub fn game(&self) -> &ChessGame {
        &self.game
    }
    pub fn game_mut(&mut self) -> &mut ChessGame {
        &mut self.game
    }
    pub fn opponent(&self) -> &PracticeOpponent {
        &self.opponent
    }
    pub fn route(&self) -> AiRoute {
        self.route
    }

    pub fn human(&self) -> Color {
        self.human
    }

    pub fn rematch(
        &self,
        id: GameId,
        seed: [u8; 32],
        now: MonotonicMs,
    ) -> Result<PendingPractice, PracticeError> {
        if id == self.game.id() {
            return Err(PracticeError::InvalidId);
        }
        if self.game.finalized_record().is_none() {
            return Err(PracticeError::Unavailable);
        }
        PendingPractice::new(
            AiRequest {
                variant: self.game.variant(),
                play: AiPlay::Practice {
                    last_confirmed: None,
                },
                choice: AiChoice::Challenge(self.opponent.id()),
                color: ColorChoice::Rematch {
                    previous_human_color: self.human,
                },
                previous_bot: None,
            },
            self.time,
            id,
            seed,
            now,
            &BTreeSet::new(),
        )
    }
}
