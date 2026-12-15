//! Offline verification of history attestations using application-pinned public keys.
use std::collections::{BTreeMap, BTreeSet};

mod transcript;
pub use transcript::*;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chess_core::{
    Color, GameRecordDto, GameResult, Position, Rating, RecordSource, ScharnaglIndex, Variant,
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::repository::{Result, SAFE_INTEGER, StorageError, valid_id};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    AiRanked,
    PublicRanked,
    FriendRanked,
    FriendCorrespondenceRanked,
    Casual,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    WhiteWin,
    BlackWin,
    Draw,
    Aborted,
    Unresolved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingStatus {
    Rated,
    Unrated,
    Disputed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub account_id: String,
    pub before: Rating,
    pub after: Rating,
    pub delta: i16,
    pub rated_games_before: u64,
    pub rated_games_after: u64,
    pub rating_revision_before: u64,
    pub rating_revision_after: u64,
    pub k: u16,
    pub score: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub schema_version: u16,
    pub key_id: String,
    pub game_id: String,
    pub mode: Mode,
    #[serde(with = "variant")]
    pub variant: Variant,
    #[serde(deserialize_with = "required_option")]
    pub chess960_index: Option<u16>,
    pub start_fen: String,
    pub time_control_id: String,
    pub policy_version: String,
    pub transcript_sha256: String,
    pub result: Outcome,
    pub termination: String,
    pub rating_status: RatingStatus,
    pub rating_events: Vec<Event>,
    pub committed_at: String,
    pub signature: String,
}

fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    de: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::deserialize(de)
}

mod variant {
    use super::*;
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Wire {
        Standard,
        Chess960,
    }

    pub(super) fn serialize<S: serde::Serializer>(
        variant: &Variant,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match variant {
            Variant::Standard => Wire::Standard,
            Variant::Chess960 => Wire::Chess960,
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
        de: D,
    ) -> std::result::Result<Variant, D::Error> {
        Ok(match Wire::deserialize(de)? {
            Wire::Standard => Variant::Standard,
            Wire::Chess960 => Variant::Chess960,
        })
    }
}

#[derive(Clone, Default)]
pub struct ReceiptTrust {
    keys: BTreeMap<String, VerifyingKey>,
    anchors: BTreeSet<Anchor>,
}

impl ReceiptTrust {
    /// Trust roots come from the authenticated application configuration, never from an import.
    pub fn from_pins(pins: impl IntoIterator<Item = (String, [u8; 32])>) -> Result<Self> {
        let mut keys = BTreeMap::new();
        for (id, bytes) in pins {
            let key = VerifyingKey::from_bytes(&bytes).map_err(|_| StorageError::Untrusted)?;
            if !valid_id(&id) || key.is_weak() || keys.insert(id, key).is_some() {
                return Err(StorageError::Untrusted);
            }
        }
        Ok(Self {
            keys,
            anchors: BTreeSet::new(),
        })
    }

    /// Configure historical qualified anchors from the same trusted application input as the keys.
    pub fn with_anchors(mut self, anchors: impl IntoIterator<Item = Anchor>) -> Result<Self> {
        for anchor in anchors {
            if !valid_id(&anchor.bot_id)
                || !valid_id(&anchor.version)
                || !self.anchors.insert(anchor)
            {
                return Err(StorageError::Untrusted);
            }
        }
        Ok(self)
    }

    pub fn verify(&self, receipt: &Receipt) -> Result<()> {
        receipt.validate()?;
        let key = self
            .keys
            .get(&receipt.key_id)
            .ok_or(StorageError::Untrusted)?;
        let signature = URL_SAFE_NO_PAD
            .decode(&receipt.signature)
            .map_err(|_| StorageError::Untrusted)?;
        let signature = Signature::from_slice(&signature).map_err(|_| StorageError::Untrusted)?;
        key.verify_strict(&receipt.signing_bytes()?, &signature)
            .map_err(|_| StorageError::Untrusted)
    }
}

pub(crate) fn utc(value: &str) -> bool {
    utc_instant(value).is_some()
}

fn utc_instant(value: &str) -> Option<OffsetDateTime> {
    (value.len() <= 64 && value.ends_with('Z'))
        .then(|| OffsetDateTime::parse(value, &Rfc3339).ok())
        .flatten()
}

pub(crate) fn is_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Receipt {
    pub fn signing_bytes(&self) -> Result<Vec<u8>> {
        let encoded = serde_json::to_vec(self).map_err(|_| StorageError::Invalid)?;
        let mut value: serde_json::Value =
            serde_json::from_slice(&encoded).map_err(|_| StorageError::Invalid)?;
        value
            .as_object_mut()
            .ok_or(StorageError::Invalid)?
            .remove("signature");
        let mut bytes = b"ChessRust/server-receipt/v1\0".to_vec();
        bytes.extend(jcs_value(&value)?);
        Ok(bytes)
    }

    pub fn history_hash(&self) -> Result<String> {
        Ok(format!("{:x}", Sha256::digest(jcs(self)?)))
    }

    fn validate(&self) -> Result<()> {
        if self.policy_version.starts_with("rating-v2") {
            use chess_core::{RankedTime, RatingPool, RealtimePreset};
            let time = match self.mode {
                Mode::PublicRanked | Mode::FriendRanked => RankedTime::Realtime(
                    RealtimePreset::ALL
                        .into_iter()
                        .find(|p| p.control_id() == self.time_control_id)
                        .ok_or(StorageError::Invalid)?,
                ),
                Mode::FriendCorrespondenceRanked if self.time_control_id == "daily_24h" => {
                    RankedTime::Correspondence24h
                }
                _ => return Err(StorageError::Invalid),
            };
            if RatingPool::classify(self.variant, time).policy() != self.policy_version {
                return Err(StorageError::Invalid);
            }
        }
        if self.schema_version != 1
            || !valid_id(&self.game_id)
            || !valid_id(&self.key_id)
            || !valid_id(&self.time_control_id)
            || self.time_control_id.len() > 64
            || !valid_id(&self.policy_version)
            || !valid_id(&self.termination)
            || !is_hash(&self.transcript_sha256)
            || !utc(&self.committed_at)
            || self.signature.len() != 86
            || self.start_fen.len() > 256
        {
            return Err(StorageError::Invalid);
        }
        let position = Position::from_variant_fen(self.variant, &self.start_fen)
            .map_err(|_| StorageError::Invalid)?;
        if position.to_string() != self.start_fen {
            return Err(StorageError::Invalid);
        }
        if let Some(index) = self.chess960_index {
            let index = ScharnaglIndex::new(index).map_err(|_| StorageError::Invalid)?;
            if self.variant != Variant::Chess960 || Position::chess960(index) != position {
                return Err(StorageError::Invalid);
            }
        }
        if self.rating_status != RatingStatus::Rated {
            return if self.rating_events.is_empty() {
                Ok(())
            } else {
                Err(StorageError::Invalid)
            };
        }
        let rating_count = match self.mode {
            Mode::Casual => return Err(StorageError::Invalid),
            Mode::AiRanked => 1,
            _ => 2,
        };
        if self.rating_events.len() != rating_count
            || matches!(self.result, Outcome::Aborted | Outcome::Unresolved)
        {
            return Err(StorageError::Invalid);
        }
        for event in &self.rating_events {
            let count =
                u32::try_from(event.rated_games_before).map_err(|_| StorageError::Invalid)?;
            let k = chess_core::historical_k(event.before, count);
            if !valid_id(&event.account_id)
                || ![0., 0.5, 1.].contains(&event.score)
                || (self.result == Outcome::Draw) != (event.score == 0.5)
                || event.k != k
                || usize::from(event.delta.unsigned_abs()) > usize::from(k)
                || i32::from(event.after.get()) - i32::from(event.before.get())
                    != i32::from(event.delta)
                || event.rated_games_before.checked_add(1) != Some(event.rated_games_after)
                || event.rating_revision_before.checked_add(1) != Some(event.rating_revision_after)
                || event.rating_revision_after > SAFE_INTEGER
                || event.rated_games_after > event.rating_revision_after
            {
                return Err(StorageError::Invalid);
            }
        }
        if let [first, second] = self.rating_events.as_slice() {
            if first.account_id == second.account_id || first.score + second.score != 1. {
                return Err(StorageError::Invalid);
            }
            for (event, opponent) in [(first, second), (second, first)] {
                let score = match event.score {
                    0.0 => chess_core::RatedScore::Loss,
                    0.5 => chess_core::RatedScore::Draw,
                    1.0 => chess_core::RatedScore::Win,
                    _ => return Err(StorageError::Invalid),
                };
                let count =
                    u32::try_from(event.rated_games_before).map_err(|_| StorageError::Invalid)?;
                if chess_core::historical_rating_after(event.before, opponent.before, count, score)
                    != event.after.get()
                {
                    return Err(StorageError::Invalid);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn verify_game(&self, game: &GameRecordDto) -> Result<()> {
        let RecordSource::OfficialMatch {
            match_id,
            receipt: Some(reference),
            ..
        } = &game.source
        else {
            return Err(StorageError::Untrusted);
        };
        let result = match game.outcome.result {
            GameResult::Draw => Outcome::Draw,
            GameResult::Win(Color::White) => Outcome::WhiteWin,
            GameResult::Win(Color::Black) => Outcome::BlackWin,
            GameResult::Unfinished
                if game.outcome.reason == chess_core::TerminationReason::Aborted =>
            {
                Outcome::Aborted
            }
            GameResult::Unfinished => Outcome::Unresolved,
        };
        if game.id != self.game_id
            || match_id != &self.game_id
            || reference.id != self.game_id
            || reference.sha256 != self.history_hash()?
            || self.result != result
            || self.variant != game.variant
            || self.start_fen != game.initial_fen
            || self.chess960_index != game.indexed_start.map(|start| start.index)
        {
            return Err(StorageError::Untrusted);
        }
        Ok(())
    }
}

pub(crate) fn jcs(value: &impl Serialize) -> Result<Vec<u8>> {
    let encoded = serde_json::to_vec(value).map_err(|_| StorageError::Invalid)?;
    let parsed: serde_json::Value =
        serde_json::from_slice(&encoded).map_err(|_| StorageError::Invalid)?;
    jcs_value(&parsed)
}

fn jcs_value(value: &serde_json::Value) -> Result<Vec<u8>> {
    use serde_json::Value;
    fn encode(value: &Value, out: &mut Vec<u8>) -> Result<()> {
        match value {
            Value::Array(items) => {
                out.push(b'[');
                for (index, item) in items.iter().enumerate() {
                    if index != 0 {
                        out.push(b',');
                    }
                    encode(item, out)?;
                }
                out.push(b']');
            }
            Value::Object(items) => {
                let mut pairs: Vec<_> = items.iter().collect();
                let mut gap = 1usize;
                while gap < pairs.len() / 3 {
                    gap = gap * 3 + 1;
                }
                while gap >= 1 {
                    for i in gap..pairs.len() {
                        let mut j = i;
                        while j >= gap
                            && pairs[j - gap]
                                .0
                                .encode_utf16()
                                .cmp(pairs[j].0.encode_utf16())
                                .is_gt()
                        {
                            pairs.swap(j - gap, j);
                            j -= gap;
                        }
                    }
                    gap /= 3;
                }
                out.push(b'{');
                for (index, (key, item)) in pairs.into_iter().enumerate() {
                    if index != 0 {
                        out.push(b',');
                    }
                    serde_json::to_writer(&mut *out, key).map_err(|_| StorageError::Invalid)?;
                    out.push(b':');
                    encode(item, out)?;
                }
                out.push(b'}');
            }
            Value::Number(number) => {
                if number.as_u64().is_some_and(|n| n > SAFE_INTEGER)
                    || number
                        .as_i64()
                        .is_some_and(|n| n.unsigned_abs() > SAFE_INTEGER)
                {
                    return Err(StorageError::Invalid);
                }
                let n = number.as_f64().ok_or(StorageError::Invalid)?;
                out.extend_from_slice(ryu_js::Buffer::new().format_finite(n).as_bytes());
            }
            primitive => {
                serde_json::to_writer(out, primitive).map_err(|_| StorageError::Invalid)?
            }
        }
        Ok(())
    }
    let mut bytes = Vec::new();
    encode(value, &mut bytes)?;
    Ok(bytes)
}
