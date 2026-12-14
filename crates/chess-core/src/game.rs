//! Pure, revisioned game transitions. Adapters own time, IDs and persistence.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::adjudication::{MatePossibility, dead_position, mate_possibility};
use crate::{
    Chess960Start, ClockView, Color, LiveTimeControl, Move, Position, PositionError, RULES_VERSION,
    Variant,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct GameId(pub u128);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Revision(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlyIndex(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonotonicMs(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GameMode {
    Casual,
    Ranked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StartPosition {
    Standard,
    Chess960(Chess960Start),
    Custom(Position),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeControl {
    pub base_ms: u64,
    pub increment_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClockState {
    control: TimeControl,
    remaining: [u64; 2],
    mark: ClockMark,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ClockMark {
    Running(MonotonicMs),
    PausedAt(MonotonicMs),
    Stopped,
}

impl ClockState {
    /// Time at the last committed transition. A display can project from the anchor.
    pub fn remaining_ms(&self, side: Color) -> u64 {
        self.remaining[side as usize]
    }

    pub fn anchor(&self) -> Option<MonotonicMs> {
        match self.mark {
            ClockMark::Running(anchor) => Some(anchor),
            _ => None,
        }
    }

    pub fn time_control(&self) -> TimeControl {
        self.control
    }

    fn at(self, side: Color, now: MonotonicMs) -> Result<Self, GameError> {
        let mut clock = self;
        if let ClockMark::Running(anchor) = self.mark {
            let elapsed = now
                .0
                .checked_sub(anchor.0)
                .ok_or(GameError::NonMonotonicTime)?;
            clock.remaining[side as usize] = self.remaining_ms(side).saturating_sub(elapsed);
            clock.mark = ClockMark::Running(now);
        }
        Ok(clock)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum DrawClaim {
    ThreefoldRepetition,
    FiftyMove,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PauseReason {
    Requested,
    ClockContinuityLost,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GameResult {
    Win(#[serde(with = "crate::record::color_serde")] Color),
    Draw,
    Unfinished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TerminationReason {
    Checkmate,
    Stalemate,
    DeadPosition,
    Claimed(DrawClaim),
    FivefoldRepetition,
    SeventyFiveMove,
    Timeout {
        #[serde(with = "crate::record::color_serde")]
        flagged: Color,
    },
    Resignation {
        #[serde(with = "crate::record::color_serde")]
        side: Color,
    },
    AgreedDraw,
    Aborted,
    Imported,
    AdjudicationUncertain {
        #[serde(with = "crate::record::color_serde")]
        flagged: Color,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub result: GameResult,
    pub reason: TerminationReason,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameStatus {
    Ongoing,
    Paused(PauseReason),
    Finished(Outcome),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum MoveProvenance {
    Human,
    Bot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Play {
        mv: Move,
        provenance: MoveProvenance,
    },
    ClaimDraw {
        claim: DrawClaim,
        proposed: Option<Move>,
    },
    OfferDraw {
        side: Color,
    },
    AcceptDraw {
        side: Color,
    },
    Resign {
        side: Color,
    },
    Flag,
    Abort,
    Pause,
    RecoverClock,
    Resume,
    Undo,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StartGame {
    pub game_id: GameId,
    pub expected_revision: Revision,
    pub mode: GameMode,
    pub position: StartPosition,
    pub time_control: Option<TimeControl>,
    pub now: MonotonicMs,
}

impl StartGame {
    pub fn casual(
        game_id: GameId,
        position: StartPosition,
        clock: Option<LiveTimeControl>,
        now: MonotonicMs,
    ) -> Self {
        Self {
            game_id,
            expected_revision: Revision(0),
            mode: GameMode::Casual,
            position,
            time_control: clock.map(LiveTimeControl::time_control),
            now,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCommand {
    pub game_id: GameId,
    pub expected_revision: Revision,
    pub now: MonotonicMs,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameEvent {
    MovePlayed(PlyIndex),
    DrawOffered(Color),
    Paused(PauseReason),
    Resumed,
    MoveUndone(PlyIndex),
    Finished(Outcome),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameTransition {
    pub revision: Revision,
    pub event: GameEvent,
    /// A mating or automatically drawn move records both the move and the final status.
    pub status: GameStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameError {
    WrongGame,
    StaleRevision,
    CommandIdConflict,
    Terminal,
    InvalidState,
    CasualOnly,
    InvalidTimeControl,
    NonMonotonicTime,
    ClockNotExpired,
    ClaimUnavailable,
    InvalidDrawOffer,
    Overflow,
    Position(PositionError),
}

impl From<PositionError> for GameError {
    fn from(error: PositionError) -> Self {
        Self::Position(error)
    }
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongGame => "command belongs to a different game",
            Self::StaleRevision => "command expects a different revision",
            Self::CommandIdConflict => "command ID was already used with a different request",
            Self::Terminal => "game has finished",
            Self::InvalidState => "command is unavailable in the current state",
            Self::CasualOnly => "command is available only in casual games",
            Self::InvalidTimeControl => "time control is outside the configured bounds",
            Self::NonMonotonicTime => "command time precedes the current clock anchor",
            Self::ClockNotExpired => "the active clock has not expired",
            Self::ClaimUnavailable => "draw claim is unavailable",
            Self::InvalidDrawOffer => "draw offer is unavailable",
            Self::Overflow => "game counter or clock overflow",
            Self::Position(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for GameError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MoveRecord {
    pub game_id: GameId,
    pub ply: PlyIndex,
    pub mv: Move,
    pub uci: String,
    pub san: String,
    pub fen_before: String,
    pub fen_after: String,
    pub clock_after_ms: Option<[u64; 2]>,
    pub provenance: MoveProvenance,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CommittedMove {
    record: MoveRecord,
    before: Position,
    previous_clock: Option<ClockState>,
    history_hash: u64,
}

/// A read-only view of the finalized mainline.
pub struct GameRecord<'a> {
    game: &'a ChessGame,
    pub outcome: Outcome,
}

impl GameRecord<'_> {
    pub fn game_id(&self) -> GameId {
        self.game.id
    }

    pub fn revision(&self) -> Revision {
        self.game.revision()
    }

    pub fn outcome(&self) -> Outcome {
        match self.game.status {
            GameStatus::Finished(outcome) => outcome,
            _ => self.outcome,
        }
    }

    pub fn initial_position(&self) -> &Position {
        &self.game.initial
    }

    pub fn variant(&self) -> Variant {
        self.game.variant()
    }

    pub fn rules_version(&self) -> u16 {
        self.game.rules_version()
    }

    pub fn chess960_start(&self) -> Option<Chess960Start> {
        self.game.chess960_start()
    }

    pub fn history_hash(&self) -> u64 {
        self.game.history_hash()
    }

    pub fn mode(&self) -> GameMode {
        self.game.mode
    }

    pub fn time_control(&self) -> Option<TimeControl> {
        self.game.clock.map(|clock| clock.control)
    }

    pub fn moves(&self) -> impl ExactSizeIterator<Item = &MoveRecord> {
        self.game.moves()
    }
}

/// Durable local state with no transferable monotonic clock anchor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalSnapshot {
    pub game_id: String,
    pub game_revision: u64,
    pub variant: Variant,
    pub initial_fen: String,
    pub indexed_start: Option<crate::IndexedStartDto>,
    pub moves: Vec<crate::RecordedMove>,
    pub time_control: Option<TimeControl>,
    pub remaining_ms: Option<[u64; 2]>,
    pub draw_offer: Option<crate::Side>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<LocalPractice>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalPractice {
    pub opponent: crate::universe::PracticeOpponent,
    pub human: crate::Side,
}

impl LocalSnapshot {
    pub fn capture(game: &ChessGame, now: MonotonicMs) -> Result<Self, GameError> {
        if game.is_ranked() || matches!(game.status(), GameStatus::Finished(_)) {
            return Err(GameError::InvalidState);
        }
        Ok(Self {
            game_id: crate::record::game_id_text(game.id()),
            game_revision: game.revision().0,
            variant: game.variant(),
            initial_fen: game.initial_position().to_string(),
            indexed_start: game
                .chess960_start()
                .map(|selection| crate::IndexedStartDto {
                    index: selection.index().get(),
                    selection: selection.selection(),
                }),
            moves: game
                .moves()
                .map(|entry| crate::RecordedMove {
                    uci: entry.uci.clone(),
                    provenance: entry.provenance,
                    clock_after_ms: entry.clock_after_ms,
                })
                .collect(),
            time_control: game.clock().map(|clock| clock.time_control()),
            remaining_ms: game.clock_view(now)?.map(|view| view.remaining_ms),
            practice: None,
            draw_offer: game.draw_offer().map(|side| match side {
                Color::White => crate::Side::White,
                Color::Black => crate::Side::Black,
            }),
        })
    }

    pub fn restore_paused(&self) -> Result<ChessGame, GameError> {
        if self.moves.len() >= crate::MAX_GAME_NODES || self.game_revision < self.moves.len() as u64
        {
            return Err(GameError::InvalidState);
        }
        let id = crate::record::parse_game_id(&self.game_id).map_err(|_| GameError::WrongGame)?;
        if self
            .practice
            .as_ref()
            .is_some_and(|practice| !practice.opponent.valid(id))
        {
            return Err(GameError::InvalidState);
        }
        let initial = Position::from_variant_fen(self.variant, &self.initial_fen)?;
        if initial.to_string() != self.initial_fen {
            return Err(GameError::InvalidState);
        }
        let start = match self.indexed_start {
            None => StartPosition::Custom(initial),
            Some(start) => {
                let index = crate::ScharnaglIndex::new(start.index)?;
                if initial.scharnagl_index() != Some(index) {
                    return Err(GameError::InvalidState);
                }
                StartPosition::Chess960(Chess960Start::restored(index, start.selection))
            }
        };
        let mut now = MonotonicMs(0);
        let mut command = StartGame::casual(id, start, None, now);
        command.time_control = self.time_control;
        let mut game = ChessGame::start(command)?;
        for entry in &self.moves {
            let mover = game.position().side_to_move();
            if let Some(practice) = &self.practice {
                let human = match practice.human {
                    crate::Side::White => Color::White,
                    crate::Side::Black => Color::Black,
                };
                if (mover == human) != (entry.provenance == MoveProvenance::Human) {
                    return Err(GameError::InvalidState);
                }
            }
            match (game.clock, entry.clock_after_ms) {
                (None, None) => (),
                (Some(clock), Some(remaining)) => {
                    let committed = remaining[mover as usize]
                        .checked_sub(clock.control.increment_ms)
                        .filter(|time| *time > 0)
                        .ok_or(GameError::InvalidState)?;
                    let elapsed = clock
                        .remaining_ms(mover)
                        .checked_sub(committed)
                        .ok_or(GameError::InvalidState)?;
                    if remaining[!mover as usize] != clock.remaining_ms(!mover) {
                        return Err(GameError::InvalidState);
                    }
                    now.0 = now.0.checked_add(elapsed).ok_or(GameError::Overflow)?;
                }
                _ => return Err(GameError::InvalidState),
            }
            let mv = game.position().parse_uci(&entry.uci)?;
            if game.position().uci(mv)? != entry.uci {
                return Err(GameError::InvalidState);
            }
            game.apply(GameCommand {
                game_id: id,
                expected_revision: game.revision(),
                now,
                action: Action::Play {
                    mv,
                    provenance: entry.provenance,
                },
            })?;
        }
        if game.status != GameStatus::Ongoing {
            return Err(GameError::Terminal);
        }
        let mover = game.position().side_to_move();
        match (&mut game.clock, self.remaining_ms) {
            (None, None) => (),
            (Some(clock), Some(remaining))
                if remaining[mover as usize] <= clock.remaining_ms(mover)
                    && remaining[!mover as usize] == clock.remaining_ms(!mover) =>
            {
                clock.remaining = remaining;
            }
            _ => return Err(GameError::InvalidState),
        }
        game.draw_offer = self.draw_offer.map(|side| match side {
            crate::Side::White => Color::White,
            crate::Side::Black => Color::Black,
        });
        game.pause(game.clock, PauseReason::ClockContinuityLost);
        game.revision = Revision(self.game_revision);
        Ok(game)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChessGame {
    id: GameId,
    mode: GameMode,
    revision: Revision,
    initial: Position,
    chess960_start: Option<Chess960Start>,
    rules_version: u16,
    position: Position,
    status: GameStatus,
    clock: Option<ClockState>,
    draw_offer: Option<Color>,
    history: Vec<CommittedMove>,
}

impl ChessGame {
    /// Start creates the entity at revision zero. The adapter supplies a fresh stable ID.
    pub fn start(command: StartGame) -> Result<Self, GameError> {
        let StartGame {
            game_id: id,
            expected_revision,
            mode,
            position: start,
            time_control,
            now,
        } = command;
        if expected_revision != Revision(0) {
            return Err(GameError::StaleRevision);
        }
        let (position, chess960_start) = match start {
            StartPosition::Standard => (Position::default(), None),
            StartPosition::Chess960(selection) => {
                (Position::chess960(selection.index()), Some(selection))
            }
            StartPosition::Custom(position) if mode == GameMode::Casual => (position, None),
            StartPosition::Custom(_) => return Err(GameError::CasualOnly),
        };
        if time_control.is_some_and(|control| control.base_ms == 0) {
            return Err(GameError::InvalidTimeControl);
        }
        let status = board_outcome(&position, 1);
        let clock = time_control.map(|control| ClockState {
            control,
            remaining: [control.base_ms; 2],
            mark: if status == GameStatus::Ongoing {
                ClockMark::Running(now)
            } else {
                ClockMark::Stopped
            },
        });
        Ok(Self {
            id,
            mode,
            revision: Revision(0),
            initial: position.clone(),
            chess960_start,
            rules_version: RULES_VERSION,
            position,
            status,
            clock,
            draw_offer: None,
            history: Vec::new(),
        })
    }

    pub fn id(&self) -> GameId {
        self.id
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn initial_position(&self) -> &Position {
        &self.initial
    }

    pub fn variant(&self) -> Variant {
        self.initial.variant()
    }

    pub fn rules_version(&self) -> u16 {
        self.rules_version
    }

    pub fn chess960_start(&self) -> Option<Chess960Start> {
        self.chess960_start
    }

    /// A deterministic key for variant and position sequence, independent of clock samples.
    pub fn history_hash(&self) -> u64 {
        self.history.last().map_or_else(
            || self.initial.repetition_hash(),
            |entry| entry.history_hash,
        )
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    /// Positions immediately preceding the current one, newest first.
    pub fn previous_positions(&self) -> impl Iterator<Item = &Position> {
        self.history.iter().rev().map(|entry| &entry.before)
    }

    pub fn status(&self) -> GameStatus {
        self.status
    }

    pub fn draw_offer(&self) -> Option<Color> {
        self.draw_offer
    }

    pub fn is_ranked(&self) -> bool {
        self.mode == GameMode::Ranked
    }

    pub fn clock(&self) -> Option<ClockState> {
        self.clock
    }

    /// Project a trusted monotonic sample without consuming time or adjudicating.
    pub fn clock_view(&self, now: MonotonicMs) -> Result<Option<ClockView>, GameError> {
        let Some(clock) = self.clock else {
            return Ok(None);
        };
        let side = self.position.side_to_move();
        let (active_side, deadline) = match clock.anchor() {
            Some(anchor) => {
                let deadline = anchor
                    .0
                    .checked_add(clock.remaining_ms(side))
                    .ok_or(GameError::Overflow)?;
                (Some(side), Some(MonotonicMs(deadline)))
            }
            None => (None, None),
        };
        Ok(Some(ClockView {
            remaining_ms: clock.at(side, now)?.remaining,
            active_side,
            deadline,
        }))
    }

    pub fn moves(&self) -> impl ExactSizeIterator<Item = &MoveRecord> {
        self.history.iter().map(|entry| &entry.record)
    }

    pub fn finalized_record(&self) -> Option<GameRecord<'_>> {
        match self.status {
            GameStatus::Finished(outcome) => Some(GameRecord {
                game: self,
                outcome,
            }),
            _ => None,
        }
    }

    pub fn repetition_count(&self) -> usize {
        self.repetitions_in_history(&self.position, self.position.halfmove_clock()) + 1
    }

    pub fn apply(&mut self, command: GameCommand) -> Result<GameTransition, GameError> {
        if command.game_id != self.id {
            return Err(GameError::WrongGame);
        }
        if command.expected_revision != self.revision {
            return Err(GameError::StaleRevision);
        }
        if matches!(self.status, GameStatus::Finished(_)) {
            return Err(GameError::Terminal);
        }
        let revision = Revision(self.revision.0.checked_add(1).ok_or(GameError::Overflow)?);
        let event = match command.action {
            Action::RecoverClock => self.recover_clock()?,
            Action::Resume => self.resume(command.now)?,
            Action::Abort if matches!(self.status, GameStatus::Paused(_)) => self.finish(
                self.clock,
                GameResult::Unfinished,
                TerminationReason::Aborted,
            ),
            action if self.status == GameStatus::Ongoing => {
                self.apply_running(action, command.now)?
            }
            _ => return Err(GameError::InvalidState),
        };
        self.revision = revision;
        Ok(GameTransition {
            revision,
            event,
            status: self.status,
        })
    }

    fn apply_running(&mut self, action: Action, now: MonotonicMs) -> Result<GameEvent, GameError> {
        let side = self.position.side_to_move();
        let clock = self.clock.map(|clock| clock.at(side, now)).transpose()?;
        // Validate before committing anything, even when a rejected command arrives after expiry.
        let next = match action {
            Action::Play { mv, .. } => Some(self.position.after(mv)?),
            Action::ClaimDraw { claim, proposed } => {
                self.validate_claim(claim, proposed)?;
                None
            }
            Action::OfferDraw { side: by } if by != side || self.draw_offer.is_some() => {
                return Err(GameError::InvalidDrawOffer);
            }
            Action::AcceptDraw { side: by } if self.draw_offer != Some(!by) => {
                return Err(GameError::InvalidDrawOffer);
            }
            Action::Pause | Action::Undo if self.mode != GameMode::Casual => {
                return Err(GameError::CasualOnly);
            }
            Action::Undo if self.history.is_empty() => return Err(GameError::InvalidState),
            _ => None,
        };
        if clock.is_some_and(|clock| clock.remaining_ms(side) == 0) {
            let (result, reason) = match mate_possibility(&self.position, !side, |candidate| {
                self.repetitions_after(candidate) >= 5
            }) {
                MatePossibility::Impossible => (
                    GameResult::Draw,
                    TerminationReason::Timeout { flagged: side },
                ),
                MatePossibility::Possible => (
                    GameResult::Win(!side),
                    TerminationReason::Timeout { flagged: side },
                ),
                MatePossibility::Uncertain => (
                    GameResult::Unfinished,
                    TerminationReason::AdjudicationUncertain { flagged: side },
                ),
            };
            return Ok(self.finish(clock, result, reason));
        }
        match action {
            Action::Play { mv, provenance } => {
                let next = next.ok_or(GameError::InvalidState)?;
                self.commit_move(mv, provenance, next, clock)
            }
            Action::ClaimDraw { claim, .. } => {
                Ok(self.finish(clock, GameResult::Draw, TerminationReason::Claimed(claim)))
            }
            Action::OfferDraw { side } => {
                self.draw_offer = Some(side);
                self.clock = clock;
                Ok(GameEvent::DrawOffered(side))
            }
            Action::AcceptDraw { .. } => {
                Ok(self.finish(clock, GameResult::Draw, TerminationReason::AgreedDraw))
            }
            Action::Resign { side } => Ok(self.finish(
                clock,
                GameResult::Win(!side),
                TerminationReason::Resignation { side },
            )),
            Action::Abort => {
                Ok(self.finish(clock, GameResult::Unfinished, TerminationReason::Aborted))
            }
            Action::Pause => Ok(self.pause(clock, PauseReason::Requested)),
            Action::Undo => self.undo(now),
            Action::Flag => Err(GameError::ClockNotExpired),
            Action::RecoverClock | Action::Resume => Err(GameError::InvalidState),
        }
    }

    fn commit_move(
        &mut self,
        mv: Move,
        provenance: MoveProvenance,
        next: Position,
        clock: Option<ClockState>,
    ) -> Result<GameEvent, GameError> {
        let mut clock = clock;
        if let Some(time) = &mut clock {
            let remaining = &mut time.remaining[self.position.side_to_move() as usize];
            *remaining = remaining
                .checked_add(time.control.increment_ms)
                .ok_or(GameError::Overflow)?;
        }
        let ply = PlyIndex(u32::try_from(self.history.len() + 1).map_err(|_| GameError::Overflow)?);
        let status = board_outcome(&next, self.repetitions_after(&next));
        let record = MoveRecord {
            game_id: self.id,
            ply,
            mv,
            provenance,
            uci: self.position.uci(mv)?,
            san: self.position.san(mv)?,
            fen_before: self.position.to_string(),
            fen_after: next.to_string(),
            clock_after_ms: clock.map(|time| time.remaining),
        };

        let history_hash = self
            .history_hash()
            .rotate_left(17)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ next.repetition_hash();
        let before = std::mem::replace(&mut self.position, next);
        self.history.push(CommittedMove {
            record,
            before,
            previous_clock: self.clock,
            history_hash,
        });
        self.clock = if status == GameStatus::Ongoing {
            clock
        } else {
            stopped(clock)
        };
        self.status = status;
        // An offer survives the offerer's move. The recipient can play to decline.
        if self.draw_offer != Some(!self.position.side_to_move()) || status != GameStatus::Ongoing {
            self.draw_offer = None;
        }
        Ok(GameEvent::MovePlayed(ply))
    }

    /// Preview a claim without advancing the position or clock. Apply rechecks it.
    pub fn can_claim(&self, claim: DrawClaim, proposed: Option<Move>) -> bool {
        self.status() == GameStatus::Ongoing && self.validate_claim(claim, proposed).is_ok()
    }

    fn validate_claim(&self, claim: DrawClaim, proposed: Option<Move>) -> Result<(), GameError> {
        let candidate = proposed.map(|mv| self.position.after(mv)).transpose()?;
        let position = candidate.as_ref().unwrap_or(&self.position);
        if candidate.is_some() && !position.board.generate_moves(|_| true) && position.in_check() {
            return Err(GameError::ClaimUnavailable);
        }
        let eligible = match claim {
            DrawClaim::ThreefoldRepetition => {
                candidate
                    .as_ref()
                    .map_or_else(|| self.repetition_count(), |p| self.repetitions_after(p))
                    >= 3
            }
            DrawClaim::FiftyMove => position.halfmove_clock() >= 100,
        };
        if eligible {
            Ok(())
        } else {
            Err(GameError::ClaimUnavailable)
        }
    }

    fn repetitions_in_history(&self, position: &Position, halfmoves: u64) -> usize {
        let limit = usize::try_from(halfmoves).unwrap_or(usize::MAX);
        self.history
            .iter()
            .rev()
            .take(limit)
            .filter(|entry| position.same_for_repetition(&entry.before))
            .count()
    }

    fn repetitions_after(&self, position: &Position) -> usize {
        1 + usize::from(
            position.halfmove_clock() != 0 && position.same_for_repetition(&self.position),
        ) + self.repetitions_in_history(position, position.halfmove_clock().saturating_sub(1))
    }

    fn finish(
        &mut self,
        clock: Option<ClockState>,
        result: GameResult,
        reason: TerminationReason,
    ) -> GameEvent {
        let outcome = Outcome { result, reason };
        self.clock = stopped(clock);
        self.draw_offer = None;
        self.status = GameStatus::Finished(outcome);
        GameEvent::Finished(outcome)
    }

    fn pause(&mut self, clock: Option<ClockState>, reason: PauseReason) -> GameEvent {
        self.clock = clock.map(|mut clock| {
            clock.mark = match (reason, clock.mark) {
                (PauseReason::Requested, ClockMark::Running(now)) => ClockMark::PausedAt(now),
                _ => ClockMark::Stopped,
            };
            clock
        });
        self.status = GameStatus::Paused(reason);
        GameEvent::Paused(reason)
    }

    fn recover_clock(&mut self) -> Result<GameEvent, GameError> {
        if self.mode != GameMode::Casual {
            return Err(GameError::CasualOnly);
        }
        if self.clock.is_none() || self.status != GameStatus::Ongoing {
            return Err(GameError::InvalidState);
        }
        Ok(self.pause(self.clock, PauseReason::ClockContinuityLost))
    }

    fn resume(&mut self, now: MonotonicMs) -> Result<GameEvent, GameError> {
        if !matches!(self.status, GameStatus::Paused(_)) {
            return Err(GameError::InvalidState);
        }
        if let Some(clock) = &mut self.clock {
            if matches!(clock.mark, ClockMark::PausedAt(paused) if now.0 < paused.0) {
                return Err(GameError::NonMonotonicTime);
            }
            clock.mark = ClockMark::Running(now);
        }
        self.status = GameStatus::Ongoing;
        Ok(GameEvent::Resumed)
    }

    fn undo(&mut self, now: MonotonicMs) -> Result<GameEvent, GameError> {
        let entry = self.history.pop().ok_or(GameError::InvalidState)?;
        self.position = entry.before;
        self.clock = entry.previous_clock.map(|mut clock| {
            clock.mark = ClockMark::Running(now);
            clock
        });
        self.draw_offer = None;
        Ok(GameEvent::MoveUndone(entry.record.ply))
    }
}

fn stopped(clock: Option<ClockState>) -> Option<ClockState> {
    clock.map(|mut clock| {
        clock.mark = ClockMark::Stopped;
        clock
    })
}

fn board_outcome(position: &Position, repetitions: usize) -> GameStatus {
    let board = &position.board;
    board_terminal(
        board,
        position.halfmove_clock(),
        repetitions,
        board.generate_moves(|_| true),
    )
    .map_or(GameStatus::Ongoing, GameStatus::Finished)
}

pub(crate) fn board_terminal(
    board: &cozy_chess::Board,
    halfmoves: u64,
    repetitions: usize,
    has_legal_moves: bool,
) -> Option<Outcome> {
    use GameResult::{Draw, Win};
    use TerminationReason::*;

    let (result, reason) = if !has_legal_moves {
        if board.checkers().is_empty() {
            (Draw, Stalemate)
        } else {
            (Win(!board.side_to_move()), Checkmate)
        }
    } else if dead_position(board) {
        (Draw, DeadPosition)
    } else if halfmoves >= 150 {
        (Draw, SeventyFiveMove)
    } else if repetitions >= 5 {
        (Draw, FivefoldRepetition)
    } else {
        return None;
    };
    Some(Outcome { result, reason })
}
