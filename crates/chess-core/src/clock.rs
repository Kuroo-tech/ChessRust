//! Clock configuration and adapter-facing clock/command values.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::{
    ChessGame, Color, GameCommand, GameError, GameId, GameTransition, MonotonicMs, TimeControl,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RealtimePreset {
    Bullet1_0,
    Blitz3_0,
    Blitz3_2,
    Blitz5_0,
    Blitz5_3,
    Rapid10_0,
    Rapid10_5,
    Rapid15_10,
    Rapid30_0,
}

impl RealtimePreset {
    pub fn control_id(self) -> &'static str {
        match self {
            RealtimePreset::Bullet1_0 => "bullet_1_0",
            RealtimePreset::Blitz3_0 => "blitz_3_0",
            RealtimePreset::Blitz3_2 => "blitz_3_2",
            RealtimePreset::Blitz5_0 => "blitz_5_0",
            RealtimePreset::Blitz5_3 => "blitz_5_3",
            RealtimePreset::Rapid10_0 => "rapid_10_0",
            RealtimePreset::Rapid10_5 => "rapid_10_5",
            RealtimePreset::Rapid15_10 => "rapid_15_10",
            RealtimePreset::Rapid30_0 => "rapid_30_0",
        }
    }

    pub const ALL: [Self; 9] = [
        Self::Bullet1_0,
        Self::Blitz3_0,
        Self::Blitz3_2,
        Self::Blitz5_0,
        Self::Blitz5_3,
        Self::Rapid10_0,
        Self::Rapid10_5,
        Self::Rapid15_10,
        Self::Rapid30_0,
    ];

    pub const fn time_control(self) -> TimeControl {
        let (minutes, increment_seconds) = match self {
            Self::Bullet1_0 => (1, 0),
            Self::Blitz3_0 => (3, 0),
            Self::Blitz3_2 => (3, 2),
            Self::Blitz5_0 => (5, 0),
            Self::Blitz5_3 => (5, 3),
            Self::Rapid10_0 => (10, 0),
            Self::Rapid10_5 => (10, 5),
            Self::Rapid15_10 => (15, 10),
            Self::Rapid30_0 => (30, 0),
        };
        TimeControl {
            base_ms: minutes * 60_000,
            increment_ms: increment_seconds * 1_000,
        }
    }
}

/// Validated input at the casual configuration boundary. The raw time-control
/// type also represents trusted historical fixtures and persisted timing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "TimeControl", into = "TimeControl")]
pub struct CustomTimeControl(TimeControl);

impl CustomTimeControl {
    pub const MIN_BASE_MS: u64 = 1_000;
    pub const MAX_BASE_MS: u64 = 180 * 60_000;
    pub const MAX_INCREMENT_MS: u64 = 180_000;

    pub fn new(base_ms: u64, increment_ms: u64) -> Result<Self, GameError> {
        Self::try_from(TimeControl {
            base_ms,
            increment_ms,
        })
    }

    pub fn time_control(self) -> TimeControl {
        self.0
    }
}

impl TryFrom<TimeControl> for CustomTimeControl {
    type Error = GameError;

    fn try_from(value: TimeControl) -> Result<Self, Self::Error> {
        if !(Self::MIN_BASE_MS..=Self::MAX_BASE_MS).contains(&value.base_ms)
            || value.increment_ms > Self::MAX_INCREMENT_MS
        {
            return Err(GameError::InvalidTimeControl);
        }
        Ok(Self(value))
    }
}

impl From<CustomTimeControl> for TimeControl {
    fn from(value: CustomTimeControl) -> Self {
        value.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LiveTimeControl {
    Preset(RealtimePreset),
    Custom(CustomTimeControl),
}

impl LiveTimeControl {
    pub fn time_control(self) -> TimeControl {
        match self {
            Self::Preset(preset) => preset.time_control(),
            Self::Custom(custom) => custom.time_control(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClockView {
    /// Indexed by White, then Black.
    pub remaining_ms: [u64; 2],
    pub active_side: Option<Color>,
    pub deadline: Option<MonotonicMs>,
}

/// Trusted server UTC milliseconds. A realtime clock never uses this timebase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServerUtcMs(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorrespondenceDeadline {
    opened: ServerUtcMs,
    due: ServerUtcMs,
}

impl CorrespondenceDeadline {
    pub const TURN_MS: u64 = 24 * 60 * 60 * 1_000;

    pub fn start(opened: ServerUtcMs) -> Result<Self, GameError> {
        let due = opened
            .0
            .checked_add(Self::TURN_MS)
            .ok_or(GameError::Overflow)?;
        Ok(Self {
            opened,
            due: ServerUtcMs(due),
        })
    }

    pub fn due(self) -> ServerUtcMs {
        self.due
    }

    pub fn expired_at(self, received: ServerUtcMs) -> Result<bool, GameError> {
        if received.0 < self.opened.0 {
            return Err(GameError::NonMonotonicTime);
        }
        Ok(received.0 >= self.due.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandAck {
    Committed(GameTransition),
    Duplicate(GameTransition),
}

#[derive(Clone, Copy, Debug)]
struct AcceptedCommand {
    id: CommandId,
    command: GameCommand,
    transition: GameTransition,
}

/// Bounded in-process replay window for one game. Older retries use the
/// reducer's stale-revision response. A later authority can persist these ACKs.
#[derive(Clone, Debug)]
pub struct CommandJournal {
    game_id: GameId,
    accepted: VecDeque<AcceptedCommand>,
}

impl CommandJournal {
    pub const RETAINED_ACKS: usize = 64;

    pub fn new(game_id: GameId) -> Self {
        Self {
            game_id,
            accepted: VecDeque::new(),
        }
    }

    pub fn apply(
        &mut self,
        game: &mut ChessGame,
        id: CommandId,
        command: GameCommand,
    ) -> Result<CommandAck, GameError> {
        if command.game_id != self.game_id || game.id() != self.game_id {
            return Err(GameError::WrongGame);
        }
        if let Some(prior) = self.accepted.iter().find(|entry| entry.id == id) {
            if prior.command.expected_revision != command.expected_revision
                || prior.command.action != command.action
            {
                return Err(GameError::CommandIdConflict);
            }
            return Ok(CommandAck::Duplicate(prior.transition));
        }
        let transition = game.apply(command)?;
        if self.accepted.len() == Self::RETAINED_ACKS {
            self.accepted.pop_front();
        }
        self.accepted.push_back(AcceptedCommand {
            id,
            command,
            transition,
        });
        Ok(CommandAck::Committed(transition))
    }
}
