use std::num::NonZeroU32;

use chess_core::{
    AccountEligibility, AccountRating, Action, Admission, AnchorQualification, BotAnchor, BotId,
    BotPolicyVersions, BotRuntime, Chess960Start, ChessGame, Color, DrawClaim, GameCommand,
    GameEvent, GameId, GameResult, GameStatus, LiveTimeControl, MonotonicMs, MoveProvenance,
    OpponentLimits, RankedFormat, RankedHuman, RankedLocks, RankedSnapshot, RankedStart,
    RankedTerms, RankedTime, Rating, RatingEvidence, RealtimePreset, ScharnaglIndex, StartGame,
    StartPosition, TerminationReason, Variant,
};
use chess_store::receipt::{
    Anchor, Clock, ClockKind, ClockStatus, CommittedMove, Finished, Match, Mode, Outcome,
    ParticipantKind, RatingStatus, Started, Transcript, termination,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Api, Error,
    game_wire::{DeclineReason, DrawDeclined, DrawOffer, Payload, Ready, Snapshot, State},
    match_rating,
    protocol::Action as Command,
};

const PAGE: usize = 128;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation {
    pub settings: Match,
    pub preset: RealtimePreset,
    pub random_start: Option<RandomStart>,
    pub accounts: [Option<AccountRating>; 2],
    pub anchor: Option<AnchorPin>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorPin {
    id: BotId,
    rating: Rating,
    variant: Variant,
    preset: RealtimePreset,
    qualification: AnchorPolicy,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
enum AnchorPolicy {
    PracticeOnly,
    Qualified(NativePolicy),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Runtime {
    Native,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NativePolicy {
    anchor: NonZeroU32,
    strength: NonZeroU32,
    evaluator: NonZeroU32,
    model: Option<NonZeroU32>,
    book: Option<NonZeroU32>,
    runtime: Runtime,
    time: NonZeroU32,
}

impl AnchorPin {
    pub fn pin(anchor: BotAnchor, variant: Variant, preset: RealtimePreset) -> Api<Self> {
        let AnchorQualification::Qualified(v) = anchor.qualification() else {
            return Err(Error::Denied);
        };
        if !anchor.qualifies_for(variant, preset)
            || v.runtime != BotRuntime::Native
            || v.strength.get() != 1
            || v.time.get() != 1
            || v.evaluator.get() != 1
            || v.book.is_some()
            || v.model.is_some()
        {
            return Err(Error::Denied);
        }
        Ok(Self {
            id: anchor.id(),
            rating: anchor.rating(),
            variant,
            preset,
            qualification: AnchorPolicy::Qualified(NativePolicy {
                anchor: v.anchor,
                strength: v.strength,
                evaluator: v.evaluator,
                model: v.model,
                book: v.book,
                runtime: Runtime::Native,
                time: v.time,
            }),
        })
    }

    pub fn domain(self) -> BotAnchor {
        let qualification = match self.qualification {
            AnchorPolicy::PracticeOnly => AnchorQualification::PracticeOnly,
            AnchorPolicy::Qualified(policy) => AnchorQualification::Qualified(BotPolicyVersions {
                anchor: policy.anchor,
                strength: policy.strength,
                evaluator: policy.evaluator,
                model: policy.model,
                book: policy.book,
                runtime: match policy.runtime {
                    Runtime::Native => BotRuntime::Native,
                },
                time: policy.time,
            }),
        };
        BotAnchor::new(
            self.id,
            self.rating,
            self.variant,
            self.preset,
            qualification,
        )
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RandomStart {
    pub seed: u64,
    pub accepted_word: u32,
}

pub fn terms(
    id: Uuid,
    mode: Mode,
    preset: RealtimePreset,
    index: Option<u16>,
    random: Option<&RandomStart>,
) -> Api<RankedTerms> {
    let format = match mode {
        Mode::PublicRanked => RankedFormat::PublicHuman,
        Mode::FriendRanked => RankedFormat::Friend,
        Mode::AiRanked => RankedFormat::Ai,
        _ => return Err(Error::Invalid),
    };
    RankedTerms::new(
        GameId(id.as_u128()),
        format,
        RankedTime::Realtime(preset),
        start_position(index, random)?,
    )
    .map_err(|_| Error::Invalid)
}

fn start_position(index: Option<u16>, random: Option<&RandomStart>) -> Api<RankedStart> {
    Ok(match (index, random) {
        (None, None) => RankedStart::Standard,
        (Some(index), None) => RankedStart::Chess960(Chess960Start::indexed(
            ScharnaglIndex::new(index).map_err(|_| Error::Invalid)?,
        )),
        (Some(index), Some(random)) => {
            let start = Chess960Start::random(random.seed, || random.accepted_word)
                .map_err(|_| Error::Invalid)?;
            if start.index().get() != index {
                return Err(Error::Invalid);
            }
            RankedStart::Chess960(start)
        }
        _ => return Err(Error::Invalid),
    })
}

pub fn casual_game(
    id: Uuid,
    preset: RealtimePreset,
    index: Option<u16>,
    random: Option<&RandomStart>,
    now: u64,
) -> Api<ChessGame> {
    let position = match start_position(index, random)? {
        RankedStart::Standard => StartPosition::Standard,
        RankedStart::Chess960(start) => StartPosition::Chess960(start),
    };
    ChessGame::start(StartGame::casual(
        GameId(id.as_u128()),
        position,
        Some(LiveTimeControl::Preset(preset)),
        MonotonicMs(now),
    ))
    .map_err(|_| Error::Unavailable)
}

pub fn admit(
    terms: RankedTerms,
    accounts: [Option<AccountRating>; 2],
    anchor: Option<BotAnchor>,
    previous: u16,
    limits: OpponentLimits,
) -> Api<RankedSnapshot> {
    let eligible = AccountEligibility {
        authenticated: true,
        verified: true,
        agreed: true,
        blocked: false,
    };
    let admission = Admission {
        assisted: false,
        prior_against_opponent: previous,
    };
    let human = |account| RankedHuman::new(account, eligible).map_err(|_| Error::Denied);
    match (accounts, anchor) {
        ([Some(white), Some(black)], None) => {
            RankedSnapshot::humans(terms, human(white)?, human(black)?, admission, limits)
        }
        ([Some(account), None], Some(anchor)) => RankedSnapshot::ai(
            terms,
            human(account)?,
            Color::White,
            anchor,
            admission,
            limits,
        ),
        ([None, Some(account)], Some(anchor)) => RankedSnapshot::ai(
            terms,
            human(account)?,
            Color::Black,
            anchor,
            admission,
            limits,
        ),
        _ => return Err(Error::Invalid),
    }
    .map_err(|_| Error::Conflict)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub ready: [bool; 2],
    pub started_ms: Option<u64>,
    pub offer_id: Option<String>,
    pub terminal: Option<Finished>,
}

impl Projection {
    pub fn waiting() -> Self {
        Self {
            ready: [false; 2],
            started_ms: None,
            offer_id: None,
            terminal: None,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Applied {
    Move {
        uci: String,
    },
    Claim {
        proposed: Option<String>,
        claim: DrawClaim,
    },
    Offer,
    Accept,
    Resign,
    Flag,
    RecoverAbort,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub at: u64,
    pub side: chess_store::receipt::Side,
    pub action: Applied,
}

impl Input {
    fn side(&self) -> Color {
        match self.side {
            chess_store::receipt::Side::White => Color::White,
            chess_store::receipt::Side::Black => Color::Black,
        }
    }

    fn apply(&self, game: &mut ChessGame, bot: Option<Color>) -> Api<GameEvent> {
        let position = game.position();
        let side = self.side();
        let parse = |input: &str| {
            let mv = position.parse_uci(input).map_err(|_| Error::Invalid)?;
            if position.uci(mv).map_err(|_| Error::Invalid)? != input {
                return Err(Error::Invalid);
            }
            Ok(mv)
        };
        let action = match &self.action {
            Applied::Move { uci } if position.side_to_move() == side => Action::Play {
                mv: parse(uci)?,
                provenance: if bot == Some(side) {
                    MoveProvenance::Bot
                } else {
                    MoveProvenance::Human
                },
            },
            Applied::Move { .. } => return Err(Error::Invalid),
            Applied::Claim { proposed, claim } if position.side_to_move() == side => {
                Action::ClaimDraw {
                    claim: *claim,
                    proposed: proposed.as_deref().map(parse).transpose()?,
                }
            }
            Applied::Claim { .. } => return Err(Error::Invalid),
            Applied::Offer => Action::OfferDraw { side },
            Applied::Accept => Action::AcceptDraw { side },
            Applied::Resign => Action::Resign { side },
            Applied::Flag => Action::Flag,
            Applied::RecoverAbort => Action::Abort,
        };
        Self::reduce(game, action, self.at)
    }

    fn reduce(game: &mut ChessGame, action: Action, at: u64) -> Api<GameEvent> {
        let command = GameCommand {
            game_id: game.id(),
            expected_revision: game.revision(),
            now: MonotonicMs(at),
            action,
        };
        game.apply(command)
            .map(|transition| transition.event)
            .map_err(|_| Error::Invalid)
    }
}

pub struct Active {
    id: Uuid,
    pub reservation: Reservation,
    pub projection: Projection,
    locks: RankedLocks,
    pub game: ChessGame,
    pub bot: Option<Color>,
}

impl Active {
    pub fn load(
        id: Uuid,
        reservation: Reservation,
        projection: Projection,
        inputs: Vec<Input>,
    ) -> Api<Self> {
        let settings = &reservation.settings;
        let mut locks = RankedLocks::default();
        let now = projection.started_ms.unwrap_or(0);
        let mut game = if settings.mode == Mode::Casual {
            if reservation.anchor.is_some() || reservation.accounts != [None, None] {
                return Err(Error::Unavailable);
            }
            casual_game(
                id,
                reservation.preset,
                settings.chess960_index,
                reservation.random_start.as_ref(),
                now,
            )?
        } else {
            let terms = terms(
                id,
                settings.mode,
                reservation.preset,
                settings.chess960_index,
                reservation.random_start.as_ref(),
            )?;
            locks
                .reserve(admit(
                    terms,
                    reservation.accounts,
                    reservation.anchor.map(AnchorPin::domain),
                    0,
                    OpponentLimits::default(),
                )?)
                .map_err(|_| Error::Unavailable)?;
            locks
                .start_game(terms.game_id(), MonotonicMs(now))
                .map_err(|_| Error::Unavailable)?
        };
        if settings.start_fen != game.position().to_string() || settings.variant != game.variant() {
            return Err(Error::Unavailable);
        }
        let mut bot = None;
        for (side, participant) in [
            (Color::White, &settings.white),
            (Color::Black, &settings.black),
        ] {
            if settings.mode == Mode::Casual
                && matches!(
                    participant.kind,
                    ParticipantKind::Human | ParticipantKind::Guest
                )
            {
                continue;
            }
            let account = reservation.accounts[side as usize];
            let expected = match account {
                Some(account) if participant.kind == ParticipantKind::Human => account.id().0,
                None if participant.kind == ParticipantKind::Bot => {
                    bot = Some(side);
                    reservation.anchor.ok_or(Error::Unavailable)?.id.0
                }
                _ => return Err(Error::Unavailable),
            };
            if participant.id != Uuid::from_bytes(expected).to_string() {
                return Err(Error::Unavailable);
            }
        }
        for input in inputs {
            input
                .apply(&mut game, bot)
                .map_err(|_| Error::Unavailable)?;
        }
        Ok(Self {
            id,
            reservation,
            projection,
            locks,
            game,
            bot,
        })
    }

    pub fn member(&self, account: Uuid) -> Api<Color> {
        if self.reservation.settings.mode == Mode::Casual {
            let id = account.to_string();
            let settings = &self.reservation.settings;
            return if settings.white.id == id {
                Ok(Color::White)
            } else if settings.black.id == id {
                Ok(Color::Black)
            } else {
                Err(Error::Missing)
            };
        }
        self.reservation
            .accounts
            .iter()
            .position(|value| value.is_some_and(|value| value.id().0 == *account.as_bytes()))
            .map(|index| {
                if index == 0 {
                    Color::White
                } else {
                    Color::Black
                }
            })
            .ok_or(Error::Missing)
    }

    fn clock(&self) -> Clock {
        let pending = self.projection.started_ms.is_none();
        let status = if self.projection.terminal.is_some()
            || matches!(self.game.status(), GameStatus::Finished(_))
        {
            ClockStatus::Finished
        } else if pending {
            ClockStatus::Waiting
        } else {
            ClockStatus::Running
        };
        Clock {
            kind: ClockKind::Realtime,
            status,
            white_ms: self
                .game
                .clock()
                .map(|clock| clock.remaining_ms(Color::White)),
            black_ms: self
                .game
                .clock()
                .map(|clock| clock.remaining_ms(Color::Black)),
            active_side: (status == ClockStatus::Running)
                .then(|| self.game.position().side_to_move().into()),
            correspondence_due_at: None,
        }
    }

    pub fn due(&self) -> Option<u64> {
        self.projection.started_ms?;
        let clock = self.game.clock()?;
        clock
            .anchor()?
            .0
            .checked_add(clock.remaining_ms(self.game.position().side_to_move()))
    }

    pub fn recover(&mut self, revision: i64) -> Api<(Input, Vec<Payload>)> {
        // Abort at the last committed anchor. A new process cannot charge any
        // elapsed time from a previous process's monotonic clock.
        let anchor = self
            .game
            .clock()
            .and_then(|clock| clock.anchor())
            .ok_or(Error::Unavailable)?;
        let input = Input {
            at: anchor.0,
            side: self.game.position().side_to_move().into(),
            action: Applied::RecoverAbort,
        };
        let events = self.apply(&input, revision)?;
        Ok((input, events))
    }

    fn started(&self) -> Started {
        let base = self.reservation.preset.time_control().base_ms;
        Started {
            settings: self.reservation.settings.clone(),
            clock: Clock {
                kind: ClockKind::Realtime,
                status: ClockStatus::Running,
                white_ms: Some(base),
                black_ms: Some(base),
                active_side: Some(Color::White.into()),
                correspondence_due_at: None,
            },
        }
    }

    pub fn ready(&mut self, side: Color, now: u64) -> Api<Vec<Payload>> {
        if self.projection.terminal.is_some() || self.projection.ready[side as usize] {
            return Err(Error::Conflict);
        }
        self.projection.ready[side as usize] = true;
        let mut events = vec![Payload::Ready(Ready {
            side: side.into(),
            ready: true,
        })];
        if self.projection.ready == [true, true] {
            self.game = if self.reservation.settings.mode == Mode::Casual {
                casual_game(
                    self.id,
                    self.reservation.preset,
                    self.reservation.settings.chess960_index,
                    self.reservation.random_start.as_ref(),
                    now,
                )?
            } else {
                self.locks
                    .start_game(self.game.id(), MonotonicMs(now))
                    .map_err(|_| Error::Unavailable)?
            };
            self.projection.started_ms = Some(now);
            events.push(Payload::Started(self.started()));
        }
        Ok(events)
    }

    pub fn abort_waiting(&mut self) -> Api<Vec<Payload>> {
        if self.projection.started_ms.is_some() || self.projection.terminal.is_some() {
            return Err(Error::Conflict);
        }
        let finished = Finished {
            result: Outcome::Aborted,
            termination: "aborted".into(),
            rating_status: RatingStatus::Unrated,
            receipt_available: false,
            clock: Clock {
                status: ClockStatus::Finished,
                ..self.clock()
            },
        };
        self.projection.terminal = Some(finished.clone());
        Ok(vec![Payload::Finished(finished)])
    }

    pub fn input(&self, side: Color, now: u64, command: &Command) -> Api<Input> {
        if self.projection.started_ms.is_none() || self.projection.terminal.is_some() {
            return Err(Error::Conflict);
        }
        let turn = self.game.position().side_to_move() == side;
        let action = match command {
            Command::Move(uci) if turn => Applied::Move { uci: uci.clone() },
            Command::ClaimDraw(proposed) if turn => {
                let position = self.game.position();
                let candidate = proposed
                    .as_ref()
                    .map(|uci| {
                        let mv = position.parse_uci(uci).map_err(|_| Error::Invalid)?;
                        position.after(mv).map_err(|_| Error::Invalid)
                    })
                    .transpose()?;
                let claim = if candidate.as_ref().unwrap_or(position).halfmove_clock() >= 100 {
                    DrawClaim::FiftyMove
                } else {
                    DrawClaim::ThreefoldRepetition
                };
                Applied::Claim {
                    proposed: proposed.clone(),
                    claim,
                }
            }
            Command::OfferDraw if turn => Applied::Offer,
            Command::AcceptDraw(offer) if self.projection.offer_id.as_ref() == Some(offer) => {
                Applied::Accept
            }
            Command::Resign => Applied::Resign,
            _ => return Err(Error::Invalid),
        };
        Ok(Input {
            at: now,
            side: side.into(),
            action,
        })
    }

    pub fn apply(&mut self, input: &Input, revision: i64) -> Api<Vec<Payload>> {
        let event = input.apply(&mut self.game, self.bot)?;
        let mut events = Vec::with_capacity(3);
        if let GameEvent::MovePlayed(_) = event {
            let record = self.game.moves().last().ok_or(Error::Unavailable)?;
            events.push(Payload::Move(CommittedMove {
                ply: record.ply.0,
                uci: record.uci.clone(),
                san: record.san.clone(),
                clock: self.clock(),
            }));
        }
        if let GameEvent::DrawOffered(side) = event {
            let offer_id = format!("{}-{revision}", self.id);
            self.projection.offer_id = Some(offer_id.clone());
            events.push(Payload::DrawOffer(DrawOffer {
                offer_id,
                side: side.into(),
            }));
        }
        let finished = if let GameStatus::Finished(outcome) = self.game.status() {
            Some(outcome)
        } else {
            None
        };
        if self.game.draw_offer().is_none()
            && let Some(offer_id) = self.projection.offer_id.take()
            && !matches!(input.action, Applied::Accept)
        {
            events.push(Payload::DrawDeclined(DrawDeclined {
                offer_id,
                reason: if finished.is_some() {
                    DeclineReason::GameFinished
                } else {
                    DeclineReason::MovePlayed
                },
            }));
        }
        if let Some(outcome) = finished {
            let result = match outcome.result {
                GameResult::Win(Color::White) => Outcome::WhiteWin,
                GameResult::Win(Color::Black) => Outcome::BlackWin,
                GameResult::Draw => Outcome::Draw,
                GameResult::Unfinished if outcome.reason == TerminationReason::Aborted => {
                    Outcome::Aborted
                }
                GameResult::Unfinished => Outcome::Unresolved,
            };
            let terminal = Finished {
                result,
                termination: termination(outcome.reason).into(),
                rating_status: if !self.game.is_ranked()
                    || matches!(result, Outcome::Unresolved | Outcome::Aborted)
                {
                    RatingStatus::Unrated
                } else {
                    RatingStatus::Rated
                },
                receipt_available: self.game.is_ranked(),
                clock: self.clock(),
            };
            self.projection.terminal = Some(terminal.clone());
            events.push(Payload::Finished(terminal));
        }
        Ok(events)
    }

    pub fn snapshot(&self, from: u32, moves: Vec<CommittedMove>, now: u64) -> Api<Payload> {
        let ply = u32::try_from(self.game.moves().len()).map_err(|_| Error::Unavailable)?;
        if from > ply {
            return Err(Error::Missing);
        }
        if moves.len() != ((ply - from) as usize).min(PAGE) {
            return Err(Error::Unavailable);
        }
        self.validate_moves(from, &moves)?;
        let state = if self.projection.terminal.is_some() {
            State::Finished
        } else if self.projection.started_ms.is_some() {
            State::Playing
        } else if self.projection.ready.contains(&true) {
            State::Ready
        } else {
            State::Waiting
        };
        let mut clock = self.clock();
        if matches!(state, State::Playing)
            && let Some(view) = self
                .game
                .clock_view(MonotonicMs(now))
                .map_err(|_| Error::Unavailable)?
        {
            clock.white_ms = Some(view.remaining_ms[0]);
            clock.black_ms = Some(view.remaining_ms[1]);
        }
        let after = from + u32::try_from(moves.len()).map_err(|_| Error::Unavailable)?;
        Ok(Payload::Snapshot(Box::new(Snapshot {
            settings: self.reservation.settings.clone(),
            state,
            clock,
            position_fen: self.game.position().to_string(),
            ply,
            white_ready: self.projection.ready[0],
            black_ready: self.projection.ready[1],
            draw_offer_id: self.projection.offer_id.clone(),
            moves,
            page_from_ply: from,
            next_from_ply: (after < ply).then_some(after),
            terminal: self.projection.terminal.clone(),
        })))
    }

    pub const PAGE: i64 = PAGE as i64;

    pub fn early_resigning_account(&self, input: &Input) -> Option<Uuid> {
        let start = self.projection.started_ms?;
        if !matches!(input.action, Applied::Resign)
            || self.game.moves().len() > 2
            || input.at.checked_sub(start)? > 10_000
        {
            return None;
        }
        let account = self.reservation.accounts[input.side() as usize]?;
        Some(Uuid::from_bytes(account.id().0))
    }

    fn validate_moves(&self, from: u32, moves: &[CommittedMove]) -> Api<()> {
        let records = self.game.moves().skip(from as usize);
        if moves.len() > records.len() {
            return Err(Error::Unavailable);
        }
        for (event, record) in moves.iter().zip(records) {
            if event.ply != record.ply.0
                || event.uci != record.uci
                || event.san != record.san
                || Some([event.clock.white_ms, event.clock.black_ms])
                    != record.clock_after_ms.map(|time| time.map(Some))
            {
                return Err(Error::Unavailable);
            }
        }
        Ok(())
    }

    pub async fn finalize(
        &self,
        tx: &mut sqlx::PgConnection,
        signer: &match_rating::ReceiptSigner,
        moves: Vec<CommittedMove>,
    ) -> Api<()> {
        let terminal = self
            .projection
            .terminal
            .as_ref()
            .ok_or(Error::Unavailable)?;
        if !terminal.receipt_available {
            return Ok(());
        }
        if moves.len() != self.game.moves().len() {
            return Err(Error::Unavailable);
        }
        self.validate_moves(0, &moves)?;
        let transcript = Transcript {
            schema_version: 1,
            game_id: self.id.to_string(),
            realtime_control: Some(self.reservation.preset.time_control()),
            started: self.started(),
            moves,
            finished: terminal.clone(),
            anchor: self
                .reservation
                .anchor
                .map(AnchorPin::domain)
                .and_then(|anchor| match anchor.qualification() {
                    AnchorQualification::Qualified(versions) => Some(Anchor {
                        bot_id: Uuid::from_bytes(anchor.id().0).to_string(),
                        version: versions.anchor.to_string(),
                        rating: anchor.rating(),
                    }),
                    AnchorQualification::PracticeOnly => None,
                }),
        };
        let rating_events = if terminal.rating_status == RatingStatus::Rated {
            let record = self.game.finalized_record().ok_or(Error::Unavailable)?;
            let changes = self
                .locks
                .propose(self.game.id(), RatingEvidence::Authoritative(&record))
                .map_err(|_| Error::Unavailable)?
                .changes;
            match_rating::apply_changes(tx, self.id, changes).await?
        } else {
            Vec::new()
        };
        let settings = &self.reservation.settings;
        let receipt = signer.sign(chess_store::receipt::Receipt {
            schema_version: 1,
            key_id: String::new(),
            game_id: self.id.to_string(),
            mode: settings.mode,
            variant: settings.variant,
            chess960_index: settings.chess960_index,
            start_fen: settings.start_fen.clone(),
            time_control_id: settings.time_control_id.clone(),
            policy_version: settings.policy_version.clone(),
            transcript_sha256: transcript.sha256().map_err(|_| Error::Unavailable)?,
            result: terminal.result,
            termination: terminal.termination.clone(),
            rating_status: terminal.rating_status,
            rating_events,
            committed_at: match_rating::timestamp()?,
            signature: String::new(),
        })?;
        sqlx::query("INSERT INTO chess.final_receipts (game_id, receipt) VALUES ($1, $2)")
            .bind(self.id)
            .bind(receipt)
            .execute(tx)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chess_core::{AccountId, Position, Variant};
    use chess_store::receipt::Participant;

    use super::*;

    #[test]
    fn deadline_tie_flags_without_move_or_increment() {
        let accounts = [Uuid::from_bytes([1; 16]), Uuid::from_bytes([2; 16])];
        let member = |index: usize| Participant {
            id: accounts[index].to_string(),
            kind: ParticipantKind::Human,
            handle: format!("fixture{index}"),
        };
        let reservation = Reservation {
            settings: Match {
                variant: Variant::Standard,
                start_fen: Position::default().to_string(),
                chess960_index: None,
                mode: Mode::PublicRanked,
                time_control_id: "blitz_3_2".into(),
                policy_version: "rating-v1".into(),
                white: member(0),
                black: member(1),
            },
            preset: RealtimePreset::Blitz3_2,
            random_start: None,
            accounts: accounts.map(|id| Some(AccountRating::initial(AccountId(*id.as_bytes())))),
            anchor: None,
        };
        let mut game = Active::load(
            Uuid::from_bytes([3; 16]),
            reservation,
            Projection::waiting(),
            vec![],
        )
        .unwrap();
        game.ready(Color::White, 99).unwrap();
        game.ready(Color::Black, 100).unwrap();
        assert_eq!(game.due(), Some(180_100));
        let input = game
            .input(Color::White, 180_100, &Command::Move("e2e4".into()))
            .unwrap();
        let events = game.apply(&input, 3).unwrap();
        let [Payload::Finished(finished)] = events.as_slice() else {
            panic!("deadline tie did not produce exactly one terminal event");
        };
        assert_eq!(finished.result, Outcome::BlackWin);
        assert_eq!(finished.clock.white_ms, Some(0));
        assert_eq!(finished.clock.black_ms, Some(180_000));
        assert_eq!(game.game.moves().len(), 0);
    }
}
