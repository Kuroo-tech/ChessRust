//! Pool Elo and a pure ranked reservation/proposal policy.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::{
    Chess960Start, ChessGame, Color, GameError, GameId, GameMode, GameRecord, GameResult,
    MonotonicMs, Position, RealtimePreset, Revision, StartGame, StartPosition, StartSelection,
    TerminationReason, Variant,
};

pub const RATING_POLICY_VERSION: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RatingPool {
    Bullet,
    Blitz,
    Rapid,
    Daily,
    Chess960,
}

impl RatingPool {
    pub fn classify(variant: Variant, time: RankedTime) -> Self {
        if variant == Variant::Chess960 {
            return Self::Chess960;
        }
        match time {
            RankedTime::Correspondence24h => Self::Daily,
            RankedTime::Realtime(preset) => Self::speed(preset.time_control()),
        }
    }

    fn speed(time: crate::TimeControl) -> Self {
        match u128::from(time.base_ms) + 40 * u128::from(time.increment_ms) {
            0..180_000 => Self::Bullet,
            180_000..600_000 => Self::Blitz,
            _ => Self::Rapid,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Blitz => "blitz",
            Self::Rapid => "rapid",
            Self::Daily => "daily",
            Self::Chess960 => "chess960",
        }
    }

    pub fn policy(self) -> String {
        format!("rating-v{RATING_POLICY_VERSION}-{}", self.key())
    }
}

#[test]
fn category_edges() {
    use RatingPool::*;
    for (base_ms, expected) in [
        (139999, Bullet),
        (140000, Blitz),
        (559999, Blitz),
        (560000, Rapid),
    ] {
        assert_eq!(
            RatingPool::speed(crate::TimeControl {
                base_ms,
                increment_ms: 1000
            }),
            expected
        );
    }
    assert_eq!(
        RatingPool::classify(Variant::Standard, RankedTime::Correspondence24h),
        Daily
    );
    for preset in RealtimePreset::ALL {
        let time = RankedTime::Realtime(preset);
        assert_eq!(RatingPool::classify(Variant::Chess960, time), Chess960);
        assert!(
            preset
                .control_id()
                .starts_with(RatingPool::classify(Variant::Standard, time).key())
        );
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BotId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Rating(u16);

impl Rating {
    pub const MIN: u16 = 100;
    pub const MAX: u16 = 4000;
    pub const INITIAL: Self = Self(1200);

    pub fn new(value: u16) -> Result<Self, RatingError> {
        Self::try_from(value)
    }
    pub fn get(self) -> u16 {
        self.0
    }
    pub fn gap(self, other: Self) -> u16 {
        self.0.abs_diff(other.0)
    }
}

impl TryFrom<u16> for Rating {
    type Error = RatingError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if !(Self::MIN..=Self::MAX).contains(&value) {
            return Err(RatingError::RatingRange);
        }
        Ok(Self(value))
    }
}

impl From<Rating> for u16 {
    fn from(rating: Rating) -> u16 {
        rating.0
    }
}

/// The single account rating snapshot. There are no format fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "AccountRatingDto", into = "AccountRatingDto")]
pub struct AccountRating {
    id: AccountId,
    rating: Rating,
    rated_games: u32,
    revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountRatingDto {
    pub id: AccountId,
    pub rating: Rating,
    pub rated_games: u32,
    pub revision: u64,
}

impl AccountRating {
    pub fn initial(id: AccountId) -> Self {
        Self {
            id,
            rating: Rating::INITIAL,
            rated_games: 0,
            revision: 0,
        }
    }

    pub fn id(self) -> AccountId {
        self.id
    }
    pub fn rating(self) -> Rating {
        self.rating
    }
    pub fn rated_games(self) -> u32 {
        self.rated_games
    }
    pub fn revision(self) -> u64 {
        self.revision
    }
    pub fn provisional(self) -> bool {
        self.rated_games < 30
    }

    pub fn k(self) -> u16 {
        rating_k(self.rating, self.rated_games)
    }
}

impl TryFrom<AccountRatingDto> for AccountRating {
    type Error = RatingError;

    fn try_from(dto: AccountRatingDto) -> Result<Self, RatingError> {
        if dto.revision < u64::from(dto.rated_games) {
            return Err(RatingError::InvalidSnapshot);
        }
        Ok(Self {
            id: dto.id,
            rating: dto.rating,
            rated_games: dto.rated_games,
            revision: dto.revision,
        })
    }
}

impl From<AccountRating> for AccountRatingDto {
    fn from(value: AccountRating) -> Self {
        Self {
            id: value.id,
            rating: value.rating,
            rated_games: value.rated_games,
            revision: value.revision,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RatedScore {
    Loss,
    Draw,
    Win,
}

impl RatedScore {
    fn points(self) -> f64 {
        match self {
            Self::Loss => 0.0,
            Self::Draw => 0.5,
            Self::Win => 1.0,
        }
    }

    fn complement(self) -> Self {
        match self {
            Self::Loss => Self::Win,
            Self::Draw => Self::Draw,
            Self::Win => Self::Loss,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RatingChange {
    pub before: AccountRating,
    pub after: AccountRating,
    pub delta: i16,
    pub score: RatedScore,
}

pub fn expected_score(player: Rating, opponent: Rating) -> f64 {
    let difference = f64::from(opponent.0) - f64::from(player.0);
    1.0 / (1.0 + 10.0_f64.powf(difference / 400.0))
}

fn rating_k(rating: Rating, rated_games: u32) -> u16 {
    if rated_games < 30 {
        32
    } else if rating.get() < 2100 {
        24
    } else {
        16
    }
}

fn rating_after(before: Rating, k: u16, score: RatedScore, expected: f64) -> u16 {
    let raw = (f64::from(k) * (score.points() - expected)).round() as i16;
    (before.0 as i16 + raw).clamp(Rating::MIN as i16, Rating::MAX as i16) as u16
}

/// Check a signed historical event against the same rating policy that proposes online changes.
pub fn historical_k(before: Rating, rated_games: u32) -> u16 {
    rating_k(before, rated_games)
}

pub fn historical_rating_after(
    before: Rating,
    opponent: Rating,
    rated_games: u32,
    score: RatedScore,
) -> u16 {
    rating_after(
        before,
        rating_k(before, rated_games),
        score,
        expected_score(before, opponent),
    )
}

fn change(
    before: AccountRating,
    score: RatedScore,
    expected: f64,
) -> Result<RatingChange, RatingError> {
    let updated = rating_after(before.rating, before.k(), score, expected);
    let after = AccountRating {
        rating: Rating(updated),
        rated_games: before
            .rated_games
            .checked_add(1)
            .ok_or(RatingError::Overflow)?,
        revision: before
            .revision
            .checked_add(1)
            .ok_or(RatingError::Overflow)?,
        ..before
    };
    Ok(RatingChange {
        before,
        after,
        delta: updated as i16 - before.rating.0 as i16,
        score,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RankedFormat {
    Ai,
    PublicHuman,
    Friend,
    Correspondence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RankedTime {
    Realtime(RealtimePreset),
    Correspondence24h,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RankedStart {
    Standard,
    Chess960(Chess960Start),
}

impl RankedStart {
    pub fn variant(self) -> Variant {
        match self {
            Self::Standard => Variant::Standard,
            Self::Chess960(_) => Variant::Chess960,
        }
    }

    pub fn position(self) -> StartPosition {
        match self {
            Self::Standard => StartPosition::Standard,
            Self::Chess960(start) => StartPosition::Chess960(start),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RankedTerms {
    game_id: GameId,
    policy_version: u16,
    format: RankedFormat,
    time: RankedTime,
    start: RankedStart,
}

impl RankedTerms {
    pub fn new(
        game_id: GameId,
        format: RankedFormat,
        time: RankedTime,
        start: RankedStart,
    ) -> Result<Self, RatingError> {
        if (format == RankedFormat::Correspondence) != (time == RankedTime::Correspondence24h) {
            return Err(RatingError::IneligibleFormat);
        }
        if matches!(format, RankedFormat::Ai | RankedFormat::PublicHuman)
            && matches!(start, RankedStart::Chess960(selection) if selection.selection() == StartSelection::Explicit)
        {
            return Err(RatingError::IneligibleFormat);
        }
        Ok(Self {
            game_id,
            policy_version: RATING_POLICY_VERSION,
            format,
            time,
            start,
        })
    }

    pub fn game_id(self) -> GameId {
        self.game_id
    }
    pub fn format(self) -> RankedFormat {
        self.format
    }
    pub fn time(self) -> RankedTime {
        self.time
    }
    pub fn start(self) -> RankedStart {
        self.start
    }
    pub fn policy_version(self) -> u16 {
        self.policy_version
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountEligibility {
    pub authenticated: bool,
    pub verified: bool,
    pub agreed: bool,
    pub blocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RankedHuman(AccountRating);

impl RankedHuman {
    pub fn new(snapshot: AccountRating, eligible: AccountEligibility) -> Result<Self, RatingError> {
        if !(eligible.authenticated && eligible.verified && eligible.agreed) || eligible.blocked {
            return Err(RatingError::IneligibleAccount);
        }
        Ok(Self(snapshot))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BotRuntime {
    Compat,
    Simd,
    Threads,
    Native,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BotPolicyVersions {
    pub anchor: NonZeroU32,
    pub strength: NonZeroU32,
    pub evaluator: NonZeroU32,
    pub model: Option<NonZeroU32>,
    pub book: Option<NonZeroU32>,
    pub runtime: BotRuntime,
    pub time: NonZeroU32,
}

/// Only the authoritative admission adapter supplies the qualification decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnchorQualification {
    PracticeOnly,
    Qualified(BotPolicyVersions),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BotAnchor {
    id: BotId,
    rating: Rating,
    variant: Variant,
    preset: RealtimePreset,
    qualification: AnchorQualification,
}

impl BotAnchor {
    pub fn new(
        id: BotId,
        rating: Rating,
        variant: Variant,
        preset: RealtimePreset,
        qualification: AnchorQualification,
    ) -> Self {
        Self {
            id,
            rating,
            variant,
            preset,
            qualification,
        }
    }

    pub fn id(self) -> BotId {
        self.id
    }
    pub fn rating(self) -> Rating {
        self.rating
    }
    pub fn qualification(self) -> AnchorQualification {
        self.qualification
    }

    pub fn qualifies_for(self, variant: Variant, preset: RealtimePreset) -> bool {
        self.variant == variant
            && self.preset == preset
            && matches!(self.qualification, AnchorQualification::Qualified(_))
    }
}

/// Counts are supplied from authoritative rolling 24-hour history across formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Admission {
    pub assisted: bool,
    pub prior_against_opponent: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpponentLimits {
    pub human_pair: u16,
    pub bot_anchor: u16,
}

impl Default for OpponentLimits {
    fn default() -> Self {
        Self {
            human_pair: 5,
            bot_anchor: 10,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RankedPlayers {
    Humans {
        white: AccountRating,
        black: AccountRating,
    },
    Ai {
        human: AccountRating,
        color: Color,
        anchor: BotAnchor,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RankedSnapshot {
    terms: RankedTerms,
    players: RankedPlayers,
}

impl RankedSnapshot {
    pub fn humans(
        terms: RankedTerms,
        white: RankedHuman,
        black: RankedHuman,
        admission: Admission,
        limits: OpponentLimits,
    ) -> Result<Self, RatingError> {
        if terms.format == RankedFormat::Ai {
            return Err(RatingError::IneligibleFormat);
        }
        if white.0.id == black.0.id {
            return Err(RatingError::SelfMatch);
        }
        validate_admission(admission, limits.human_pair)?;
        Ok(Self {
            terms,
            players: RankedPlayers::Humans {
                white: white.0,
                black: black.0,
            },
        })
    }

    pub fn ai(
        terms: RankedTerms,
        human: RankedHuman,
        color: Color,
        anchor: BotAnchor,
        admission: Admission,
        limits: OpponentLimits,
    ) -> Result<Self, RatingError> {
        let RankedTime::Realtime(preset) = terms.time else {
            return Err(RatingError::IneligibleFormat);
        };
        if terms.format != RankedFormat::Ai {
            return Err(RatingError::IneligibleFormat);
        }
        if !anchor.qualifies_for(terms.start.variant(), preset) {
            return Err(RatingError::UnqualifiedAnchor);
        }
        validate_admission(admission, limits.bot_anchor)?;
        Ok(Self {
            terms,
            players: RankedPlayers::Ai {
                human: human.0,
                color,
                anchor,
            },
        })
    }

    pub fn terms(self) -> RankedTerms {
        self.terms
    }

    pub fn bot_anchor(self) -> Option<BotAnchor> {
        match self.players {
            RankedPlayers::Ai { anchor, .. } => Some(anchor),
            _ => None,
        }
    }

    pub fn accounts(self) -> [Option<AccountRating>; 2] {
        match self.players {
            RankedPlayers::Humans { white, black } => [Some(white), Some(black)],
            RankedPlayers::Ai { human, .. } => [Some(human), None],
        }
    }

    fn matches_record(self, record: &GameRecord<'_>) -> bool {
        let time = match self.terms.time {
            RankedTime::Realtime(preset) => Some(preset.time_control()),
            RankedTime::Correspondence24h => None,
        };
        let start = match self.terms.start {
            RankedStart::Standard => record.initial_position() == &Position::default(),
            RankedStart::Chess960(start) => {
                record.chess960_start() == Some(start)
                    && record.initial_position() == &Position::chess960(start.index())
            }
        };
        let provenance = record.moves().all(|mv| {
            use crate::MoveProvenance::{Bot, Human};
            let expected = match self.players {
                RankedPlayers::Ai { color, .. }
                    if (mv.ply.0 % 2 == 1) != (color == Color::White) =>
                {
                    Bot
                }
                _ => Human,
            };
            mv.provenance == expected
        });
        record.game_id() == self.terms.game_id
            && record.mode() == GameMode::Ranked
            && record.time_control() == time
            && record.variant() == self.terms.start.variant()
            && start
            && provenance
    }

    fn proposal(self, record: &GameRecord<'_>) -> Result<RatingProposal, RatingError> {
        if self.terms.policy_version != RATING_POLICY_VERSION {
            return Err(RatingError::UnsupportedPolicy);
        }
        if !self.matches_record(record) {
            return Err(RatingError::RecordMismatch);
        }
        let outcome = record.outcome();
        if matches!(
            outcome.reason,
            TerminationReason::Aborted
                | TerminationReason::Imported
                | TerminationReason::AdjudicationUncertain { .. }
        ) {
            return Err(RatingError::UnratedOutcome);
        }
        let score = match outcome.result {
            GameResult::Win(Color::White) => RatedScore::Win,
            GameResult::Win(Color::Black) => RatedScore::Loss,
            GameResult::Draw => RatedScore::Draw,
            GameResult::Unfinished => return Err(RatingError::UnratedOutcome),
        };
        let changes = match self.players {
            RankedPlayers::Humans { white, black } => {
                let expected = expected_score(white.rating, black.rating);
                [
                    Some(change(white, score, expected)?),
                    Some(change(black, score.complement(), 1.0 - expected)?),
                ]
            }
            RankedPlayers::Ai {
                human,
                color,
                anchor,
            } => {
                let human_score = if color == Color::White {
                    score
                } else {
                    score.complement()
                };
                [
                    Some(change(
                        human,
                        human_score,
                        expected_score(human.rating, anchor.rating),
                    )?),
                    None,
                ]
            }
        };
        Ok(RatingProposal {
            game_id: self.terms.game_id,
            changes,
        })
    }
}

fn validate_admission(admission: Admission, limit: u16) -> Result<(), RatingError> {
    if admission.assisted {
        return Err(RatingError::IneligibleFormat);
    }
    if admission.prior_against_opponent >= limit {
        return Err(RatingError::OpponentLimit);
    }
    Ok(())
}

/// Pure counterpart of the authoritative global reservation contract.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RankedLocks {
    reserved: BTreeMap<GameId, RankedSnapshot>,
    accounts: BTreeMap<AccountId, GameId>,
}

impl RankedLocks {
    pub fn reserve(&mut self, snapshot: RankedSnapshot) -> Result<(), RatingError> {
        // Legacy AI pins remain readable, but can never enter live settlement.
        if snapshot.terms.format == RankedFormat::Ai {
            return Err(RatingError::IneligibleFormat);
        }
        let id = snapshot.terms.game_id;
        if let Some(current) = self.reserved.get(&id) {
            return if *current == snapshot {
                Ok(())
            } else {
                Err(RatingError::ReservationConflict)
            };
        }
        let accounts = snapshot.accounts();
        if accounts
            .into_iter()
            .flatten()
            .any(|account| self.accounts.contains_key(&account.id))
        {
            return Err(RatingError::AccountLocked);
        }
        for account in accounts.into_iter().flatten() {
            self.accounts.insert(account.id, id);
        }
        self.reserved.insert(id, snapshot);
        Ok(())
    }

    pub fn active(&self, account: AccountId) -> Option<GameId> {
        self.accounts.get(&account).copied()
    }

    /// Construct the shared reducer using only the admitted settings.
    pub fn start_game(&self, id: GameId, now: MonotonicMs) -> Result<ChessGame, RatingError> {
        let terms = self
            .reserved
            .get(&id)
            .ok_or(RatingError::NoReservation)?
            .terms;
        ChessGame::start(StartGame {
            game_id: id,
            expected_revision: Revision(0),
            mode: GameMode::Ranked,
            position: terms.start.position(),
            time_control: match terms.time {
                RankedTime::Realtime(preset) => Some(preset.time_control()),
                RankedTime::Correspondence24h => None,
            },
            now,
        })
        .map_err(RatingError::Game)
    }

    pub fn release(&mut self, id: GameId) -> Result<(), RatingError> {
        let snapshot = self
            .reserved
            .remove(&id)
            .ok_or(RatingError::NoReservation)?;
        for account in snapshot.accounts().into_iter().flatten() {
            self.accounts.remove(&account.id);
        }
        Ok(())
    }

    /// Return a deterministic proposal without changing accounts or releasing the lock.
    /// Use only authenticated server adjudication in the authoritative adapter.
    pub fn propose(
        &self,
        id: GameId,
        result: RatingEvidence<'_>,
    ) -> Result<RatingProposal, RatingError> {
        let RatingEvidence::Authoritative(record) = result else {
            return Err(RatingError::UnratedOutcome);
        };
        self.reserved
            .get(&id)
            .ok_or(RatingError::NoReservation)?
            .proposal(record)
    }
}

pub enum RatingEvidence<'a> {
    Authoritative(&'a GameRecord<'a>),
    ClientReported,
    Offline,
    Imported,
    Disputed,
    ContinuityLost,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RatingProposal {
    pub game_id: GameId,
    pub changes: [Option<RatingChange>; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RatingError {
    RatingRange,
    InvalidSnapshot,
    UnsupportedPolicy,
    IneligibleAccount,
    IneligibleFormat,
    UnqualifiedAnchor,
    OpponentLimit,
    SelfMatch,
    AccountLocked,
    ReservationConflict,
    NoReservation,
    RecordMismatch,
    UnratedOutcome,
    Overflow,
    Game(GameError),
}

impl fmt::Display for RatingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::RatingRange => "rating outside 100..=4000",
            Self::InvalidSnapshot => "rating revision precedes the rated-game count",
            Self::UnsupportedPolicy => "ranked match uses an unsupported Elo policy",
            Self::IneligibleAccount => "account cannot enter ranked play",
            Self::IneligibleFormat => "game settings are ineligible for ranked play",
            Self::UnqualifiedAnchor => "bot anchor is unqualified for this game",
            Self::OpponentLimit => "rolling opponent limit reached",
            Self::SelfMatch => "accounts must be distinct",
            Self::AccountLocked => "account already has an active ranked match",
            Self::ReservationConflict => "game already has a different ranked reservation",
            Self::NoReservation => "ranked reservation was not found",
            Self::RecordMismatch => "finalized game disagrees with the ranked reservation",
            Self::UnratedOutcome => "game outcome is ineligible for rating",
            Self::Overflow => "rating counter or revision overflow",
            Self::Game(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for RatingError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_point_deltas_round_away_from_zero() {
        let initial = AccountRating::initial(AccountId([1; 16]));
        assert_eq!(
            change(initial, RatedScore::Loss, 1.0 / 64.0).unwrap().delta,
            -1
        );
        assert_eq!(
            change(initial, RatedScore::Win, 63.0 / 64.0).unwrap().delta,
            1
        );
    }
}
