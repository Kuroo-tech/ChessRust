//! Stable fictional opponents and local, personal encounter history.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    BotAnchor, BotId, ChessGame, Color, GameId, GameMetadata, GameMode, GameRecordDto, GameResult,
    MoveProvenance, Participant, ParticipantKind, Rating, RealtimePreset, RecordSource,
    RecordedGame, Side, Variant, worker, worker::PlayStyle,
};

pub const ROSTER_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BotProfile {
    pub id: BotId,
    pub slug: &'static str,
    pub handle: &'static str,
    pub style: PlayStyle,
    pub description: &'static str,
    pub repertoire: &'static str,
    pub avatar: &'static str,
    pub avatar_sha256: &'static str,
    target: u16,
    anchors: &'static [BotAnchor],
}

impl BotProfile {
    pub fn practice_target(self) -> Rating {
        Rating::new(self.target).unwrap_or(Rating::INITIAL)
    }

    pub fn difficulty(self) -> &'static str {
        if self.target < 1200 {
            "Moderate"
        } else {
            "Challenging"
        }
    }

    pub fn supports(self, variant: Variant, time: Option<RealtimePreset>) -> bool {
        match (variant, time) {
            (Variant::Standard | Variant::Chess960, None | Some(_)) => true,
        }
    }

    pub fn qualified_anchor(self, variant: Variant, preset: RealtimePreset) -> Option<BotAnchor> {
        self.anchors
            .iter()
            .copied()
            .find(|anchor| anchor.id() == self.id && anchor.qualifies_for(variant, preset))
    }

    pub fn by_id(id: BotId) -> Option<&'static Self> {
        ROSTER.iter().find(|profile| profile.id == id)
    }

    pub fn by_slug(slug: &str) -> Option<&'static Self> {
        ROSTER.iter().find(|profile| profile.slug == slug)
    }

    const fn with_id(mut self, number: u8) -> Self {
        self.id.0[15] = number;
        self
    }
}

macro_rules! bot {
    ($id:expr, $slug:literal, $handle:literal, $style:ident, $target:expr, $description:literal, $repertoire:literal, $sha:literal) => {
        BotProfile {
            id: BotId(*b"ChessRust-bot-\0\0"),
            slug: $slug,
            handle: $handle,
            style: PlayStyle::$style,
            description: $description,
            repertoire: $repertoire,
            avatar: include_str!(concat!("../../../assets/bot-avatars/", $slug, ".svg")),
            avatar_sha256: $sha,
            target: $target,
            anchors: &[],
        }
        .with_id($id)
    };
}

pub static ROSTER: [BotProfile; 24] = [
    bot!(
        1,
        "cinder-kite",
        "Cinder Kite",
        Aggressive,
        1020,
        "Favors forcing pawn pushes and counterplay.",
        "Open center",
        "c32fb8eaf618e1f14ebecb3bbd3324f6c35ff4710435b551783f8d5041000951"
    ),
    bot!(
        2,
        "ember-pike",
        "Ember Pike",
        Aggressive,
        1140,
        "Looks for active files and checks.",
        "Open files",
        "2f6fb2d714323b0bdda895a4d38d1e8b68a88a5628054f8913bc96a7801704b9"
    ),
    bot!(
        3,
        "flint-moth",
        "Flint Moth",
        Aggressive,
        1240,
        "Builds pressure with forward pawn moves.",
        "Pawn breaks",
        "64d2d394dfd27f3acf03f69d12b33ca2faf96b8fe406e7b7e4339816ebb4661a"
    ),
    bot!(
        4,
        "copper-comet",
        "Copper Comet",
        Aggressive,
        1360,
        "Prefers initiative when several moves are viable.",
        "Initiative",
        "2f1990a8b897c442402693a9d4be4623bc638df7630c3585aa808224013ff42c"
    ),
    bot!(
        5,
        "slate-shell",
        "Slate Shell",
        Defensive,
        1020,
        "Looks for king shelter and safe replies.",
        "Compact setup",
        "763a40c7f694c46d20c6ecc799e927eb8b8df8ce9f90eb0bf295a23eaed0fba2"
    ),
    bot!(
        6,
        "moss-lantern",
        "Moss Lantern",
        Defensive,
        1140,
        "Prefers to secure its own half first.",
        "Sheltered king",
        "265340619281861db1c938e81c19cc87e82023cd4df4b5adbeb94ace6f8d4a92"
    ),
    bot!(
        7,
        "porcelain-reef",
        "Porcelain Reef",
        Defensive,
        1240,
        "Looks for quiet ways to cover weaknesses.",
        "Quiet development",
        "fdb83776789652313eefccf3547bf38ed7937cd79520a5caf7b74fcd173d4fe1"
    ),
    bot!(
        8,
        "basalt-heron",
        "Basalt Heron",
        Defensive,
        1360,
        "Works toward a position with fewer immediate threats.",
        "Solid center",
        "234dd8d94f6abff61a3ab61f943dbbb8479a56a3a8d06159baa3a554730fdb2a"
    ),
    bot!(
        9,
        "quartz-jackal",
        "Quartz Jackal",
        Tactical,
        1020,
        "Gravitates toward captures and promotions.",
        "Forcing lines",
        "031fd539917bb56e8a359e1c9857635895b475f54b690d1545eedd2974d53ce5"
    ),
    bot!(
        10,
        "silver-vesper",
        "Silver Vesper",
        Tactical,
        1140,
        "Seeks immediate threats in open positions.",
        "Open diagonals",
        "dcc60f77adc6a9752baa5a35452e2e47c0c7da9319bf45c5b7e51f5ba86d0a49"
    ),
    bot!(
        11,
        "ochre-latch",
        "Ochre Latch",
        Tactical,
        1240,
        "Favors forcing moves in close decisions.",
        "Tactical pressure",
        "6583bb32020e26a1ba675098cbc813758cacc25ad833ace4323b6ad9bc4d1c24"
    ),
    bot!(
        12,
        "teal-kestrel",
        "Teal Kestrel",
        Tactical,
        1360,
        "Looks for chances to disrupt the opponent's plan.",
        "Active pieces",
        "dc9e0c5cc2861de7f20833616151800154fcfe1d554680a1e072e62f30ef73d0"
    ),
    bot!(
        13,
        "juniper-loom",
        "Juniper Loom",
        Positional,
        1020,
        "Prefers central squares and quiet improvement.",
        "Central control",
        "c2e1e1e30628b4d5704cb435710a4862f60023de31bb69c4382d8403160c778f"
    ),
    bot!(
        14,
        "velvet-rook",
        "Velvet Rook",
        Positional,
        1140,
        "Looks for a better square before opening the position.",
        "Piece placement",
        "797c0c3f585a8e5b1798f75dc3b69695946072ba3ce217b70530a6293ebb5f21"
    ),
    bot!(
        15,
        "ivory-tern",
        "Ivory Tern",
        Positional,
        1240,
        "Favors patient maneuvers through the center.",
        "Central development",
        "e3c9607f845d43e9e6db82c8b3f7f12cff2a11352811c0d93edb845045e3a173"
    ),
    bot!(
        16,
        "saffron-cairn",
        "Saffron Cairn",
        Positional,
        1360,
        "Builds pressure by improving piece placement.",
        "Maneuvering",
        "c973e1660ecb6b2adefad3b36892c749bcd37c1e070921e0969d5b9c469f7450"
    ),
    bot!(
        17,
        "umber-dune",
        "Umber Dune",
        Endgame,
        1020,
        "Welcomes exchanges and active kings in sparse positions.",
        "Simplification",
        "301894ef41839e16ef02cfc813580480c39bbdccd9746e5aa2ec04062a4105a1"
    ),
    bot!(
        18,
        "glacier-fern",
        "Glacier Fern",
        Endgame,
        1140,
        "Looks for useful king moves as material thins.",
        "King activity",
        "ec28919680625c65c78fbc6ed3935f9b3c8772deb4201136888b8ce2f64307dd"
    ),
    bot!(
        19,
        "granite-quill",
        "Granite Quill",
        Endgame,
        1240,
        "Leans toward trades when the choices are close.",
        "Piece exchanges",
        "166680760ea158f0ff9dad38a921a245e872cc38a5401ec262a057f801e9bc2e"
    ),
    bot!(
        20,
        "indigo-ford",
        "Indigo Ford",
        Endgame,
        1360,
        "Prefers conversion through a reduced board.",
        "Reduced material",
        "3dbc62a904d3d1e5c859c4515d8e6080704a27d971008853b88deffdd59f06f6"
    ),
    bot!(
        21,
        "prism-nettle",
        "Prism Nettle",
        Unorthodox,
        1020,
        "Samples side-file moves when the evaluation permits.",
        "Flank play",
        "36b025d191d8944d90815359f30a5a02e8e02fd1f663c8814530665e87cb852f"
    ),
    bot!(
        22,
        "orbit-wren",
        "Orbit Wren",
        Unorthodox,
        1140,
        "Explores openings from the edges of the board.",
        "Wide development",
        "b5a04237e880e5e04f92098c2ca560c6344e03ba6d99b85dd8c18b51d39f5777"
    ),
    bot!(
        23,
        "opal-thimble",
        "Opal Thimble",
        Unorthodox,
        1240,
        "Looks for viable routes away from the center.",
        "Side files",
        "fa3c214b59840d2d30a20a0c6f69fd25e1678dab52e985f70de35ff7c5ee208f"
    ),
    bot!(
        24,
        "marble-finch",
        "Marble Finch",
        Unorthodox,
        1360,
        "Mixes conventional moves with flank experiments.",
        "Flexible setup",
        "a2806252879d9b1199b27d263f01037407e7199d9c26acf216381f4b329be2ce"
    ),
];

const PROFILE_VERSION: u16 = 1;
const PROFILE_BYTES: usize = 16 * 1024 * 1024;
pub const PROFILE_KEY: &str = "opponent-profiles-v1";

/// Practice has no official anchor. Ranked games already pin qualified versions in RankedSnapshot.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeOpponent {
    id: BotId,
    roster_version: u16,
    game_id: String,
    handle: String,
    avatar_sha256: String,
    target: Rating,
    style: PlayStyle,
    policy_version: u16,
    engine_version: String,
    evaluator_version: String,
    anchor_version: Option<u32>,
    seed: u64,
}

impl PracticeOpponent {
    pub fn pin(profile: &BotProfile, game: GameId, seed: u64) -> Self {
        Self {
            id: profile.id,
            roster_version: ROSTER_VERSION,
            game_id: crate::record::game_id_text(game),
            handle: profile.handle.into(),
            avatar_sha256: profile.avatar_sha256.into(),
            target: profile.practice_target(),
            style: profile.style,
            policy_version: worker::BOT_POLICY_VERSION,
            engine_version: worker::ENGINE_VERSION.into(),
            evaluator_version: worker::EVAL_VERSION.into(),
            anchor_version: None,
            seed,
        }
    }

    pub fn id(&self) -> BotId {
        self.id
    }

    pub fn handle(&self) -> &str {
        &self.handle
    }

    pub fn policy(&self) -> (u16, Rating, PlayStyle, u64) {
        (self.policy_version, self.target, self.style, self.seed)
    }

    pub(crate) fn valid_corpus_snapshot(&self, game: GameId) -> bool {
        // Historical pins retain their own versions and do not consult today's policy.
        self.game_id == crate::record::game_id_text(game)
            && self.roster_version > 0
            && self.policy_version > 0
            && self.anchor_version.is_none()
            && !self.handle.is_empty()
            && self.handle.len() <= 80
            && !self.handle.chars().any(char::is_control)
            && self.avatar_sha256.len() == 64
            && self.avatar_sha256.bytes().all(|c| c.is_ascii_hexdigit())
            && !self.engine_version.is_empty()
            && self.engine_version.len() <= 80
            && !self.evaluator_version.is_empty()
            && self.evaluator_version.len() <= 80
    }

    pub(crate) fn valid(&self, game: GameId) -> bool {
        // The shipped v1 revision remains resolvable even when a future roster is introduced.
        self.roster_version == ROSTER_VERSION
            && BotProfile::by_id(self.id)
                .is_some_and(|profile| *self == Self::pin(profile, game, self.seed))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeadToHead {
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
}

impl HeadToHead {
    pub fn games(self) -> usize {
        self.wins + self.draws + self.losses
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum ProfileError {
    Invalid,
    Capacity,
    Conflict,
    Unfinished,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "Invalid local opponent data",
            Self::Capacity => "Local opponent history is full",
            Self::Conflict => "Game ID already identifies a different record",
            Self::Unfinished => "Only completed practice games count",
        })
    }
}

impl std::error::Error for ProfileError {}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Encounter {
    opponent: PracticeOpponent,
    human: Side,
    record_json: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeRecord {
    pub opponent: PracticeOpponent,
    pub human: Side,
    pub game: crate::GameRecordDto,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeHistory {
    pub favorites: Vec<BotId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rivals: Vec<BotId>,
    pub encounters: Vec<PracticeRecord>,
}

#[derive(Clone, Debug)]
pub struct PracticeGameSummary {
    pub id: GameId,
    pub bot: BotId,
    pub human: Color,
    pub variant: Variant,
    pub time: Option<crate::TimeControl>,
    pub result: GameResult,
    pub first_move: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpponentProfiles {
    version: u16,
    favorites: BTreeSet<BotId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    marked_rivals: BTreeSet<BotId>,
    encounters: Vec<Encounter>,
    #[serde(skip)]
    indexes: BTreeMap<BotId, Rival>,
    #[serde(skip)]
    game_ids: BTreeMap<GameId, usize>,
    #[serde(skip)]
    games: Vec<PracticeGameSummary>,
}

impl Default for OpponentProfiles {
    fn default() -> Self {
        Self {
            version: PROFILE_VERSION,
            favorites: BTreeSet::new(),
            marked_rivals: BTreeSet::new(),
            encounters: Vec::new(),
            indexes: BTreeMap::new(),
            game_ids: BTreeMap::new(),
            games: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct Rival {
    standard: HeadToHead,
    chess960: HeadToHead,
    last: usize,
    games: Vec<usize>,
}

impl OpponentProfiles {
    pub fn decode(text: &str) -> Result<Self, ProfileError> {
        if text.len() > PROFILE_BYTES {
            return Err(ProfileError::Capacity);
        }
        let mut profiles: Self =
            serde_json::from_slice(text.as_bytes()).map_err(|_| ProfileError::Invalid)?;
        if profiles.version != PROFILE_VERSION
            || profiles
                .favorites
                .iter()
                .chain(&profiles.marked_rivals)
                .any(|&id| BotProfile::by_id(id).is_none())
        {
            return Err(ProfileError::Invalid);
        }
        for (index, game) in profiles.encounters.iter().enumerate() {
            let record = RecordedGame::from_json(game.record_json.as_bytes())
                .map_err(|_| ProfileError::Invalid)?;
            if !game.valid(&record) || profiles.game_ids.insert(record.id(), index).is_some() {
                return Err(ProfileError::Invalid);
            }
            Self::index(&mut profiles.indexes, game, &record, index);
            profiles.games.push(game.summary(&record));
        }
        Ok(profiles)
    }

    pub fn encode(&self) -> Result<String, ProfileError> {
        let text = serde_json::to_string(self).map_err(|_| ProfileError::Invalid)?;
        if text.len() > PROFILE_BYTES {
            return Err(ProfileError::Capacity);
        }
        Ok(text)
    }

    pub fn set_favorite(&mut self, id: BotId, favorite: bool) -> Result<(), ProfileError> {
        BotProfile::by_id(id).ok_or(ProfileError::Invalid)?;
        if favorite {
            self.favorites.insert(id);
        } else {
            self.favorites.remove(&id);
        }
        Ok(())
    }

    pub fn favorites(&self) -> &BTreeSet<BotId> {
        &self.favorites
    }

    pub fn set_rival(&mut self, id: BotId, selected: bool) -> Result<(), ProfileError> {
        BotProfile::by_id(id).ok_or(ProfileError::Invalid)?;
        if selected {
            self.marked_rivals.insert(id);
        } else {
            self.marked_rivals.remove(&id);
        }
        Ok(())
    }

    pub fn marked_rivals(&self) -> &BTreeSet<BotId> {
        &self.marked_rivals
    }

    pub fn games(
        &self,
        bot: Option<BotId>,
    ) -> impl DoubleEndedIterator<Item = &PracticeGameSummary> {
        let indexes = bot.map(|id| {
            self.indexes
                .get(&id)
                .map_or(&[][..], |rival| rival.games.as_slice())
        });
        let len = indexes.map_or(self.games.len(), <[_]>::len);
        (0..len).map(move |index| &self.games[indexes.map_or(index, |rows| rows[index])])
    }

    pub fn game(&self, id: GameId) -> Option<(PracticeGameSummary, RecordedGame)> {
        let index = *self.game_ids.get(&id)?;
        let record = RecordedGame::from_json(self.encounters[index].record_json.as_bytes()).ok()?;
        Some((self.games[index].clone(), record))
    }

    pub fn head_to_head(&self, id: BotId, variant: Variant) -> HeadToHead {
        self.indexes
            .get(&id)
            .map_or(HeadToHead::default(), |rival| match variant {
                Variant::Standard => rival.standard,
                Variant::Chess960 => rival.chess960,
            })
    }

    pub fn rivals(&self) -> Vec<BotId> {
        let mut rivals: Vec<_> = self.indexes.iter().collect();
        let key = |&(id, rival): &(&BotId, &Rival)| {
            (
                std::cmp::Reverse(rival.standard.games() + rival.chess960.games()),
                std::cmp::Reverse(rival.last),
                *id,
            )
        };
        for i in 1..rivals.len() {
            let mut j = i;
            while j > 0 && key(&rivals[j - 1]) > key(&rivals[j]) {
                rivals.swap(j - 1, j);
                j -= 1;
            }
        }
        rivals.into_iter().map(|(&id, _)| id).collect()
    }

    pub fn record_completed(
        &mut self,
        game: &ChessGame,
        opponent: PracticeOpponent,
        human: Color,
    ) -> Result<(), ProfileError> {
        self.append_record(Self::practice_record(game, opponent, human)?)
    }

    pub fn practice_record(
        game: &ChessGame,
        opponent: PracticeOpponent,
        human: Color,
    ) -> Result<PracticeRecord, ProfileError> {
        let record = game.finalized_record().ok_or(ProfileError::Unfinished)?;
        if record.outcome().result == GameResult::Unfinished {
            return Err(ProfileError::Unfinished);
        }
        let participants = [Color::White, Color::Black].map(|side| {
            if side == human {
                Participant {
                    kind: ParticipantKind::Local,
                    label: None,
                }
            } else {
                Participant {
                    kind: ParticipantKind::Bot,
                    label: Some(opponent.handle.clone()),
                }
            }
        });
        let record = RecordedGame::from_finalized(
            &record,
            RecordSource::Local,
            GameMetadata {
                participants: Some(participants),
                ..Default::default()
            },
        )
        .map_err(|_| ProfileError::Invalid)?;
        Ok(PracticeRecord {
            opponent,
            human: Side::from(human),
            game: record.dto().clone(),
        })
    }

    pub fn append_record(&mut self, practice: PracticeRecord) -> Result<(), ProfileError> {
        let record = RecordedGame::from_dto(practice.game).map_err(|_| ProfileError::Invalid)?;
        let encounter = Encounter {
            opponent: practice.opponent,
            human: practice.human,
            record_json: String::from_utf8(record.to_json().map_err(|_| ProfileError::Invalid)?)
                .map_err(|_| ProfileError::Invalid)?,
        };
        if !encounter.valid(&record) {
            return Err(ProfileError::Invalid);
        }
        if let Some(&prior) = self.game_ids.get(&record.id()) {
            return if self.encounters[prior] == encounter {
                Ok(())
            } else {
                Err(ProfileError::Conflict)
            };
        }
        let index = self.encounters.len();
        Self::index(&mut self.indexes, &encounter, &record, index);
        self.game_ids.insert(record.id(), index);
        self.games.push(encounter.summary(&record));
        self.encounters.push(encounter);
        Ok(())
    }

    pub fn practice_history(&self) -> Result<PracticeHistory, ProfileError> {
        let encounters = self
            .encounters
            .iter()
            .map(|encounter| {
                let game: GameRecordDto = serde_json::from_slice(encounter.record_json.as_bytes())
                    .map_err(|_| ProfileError::Invalid)?;
                Ok(PracticeRecord {
                    opponent: encounter.opponent.clone(),
                    human: encounter.human,
                    game,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(PracticeHistory {
            favorites: self.favorites.iter().copied().collect(),
            rivals: self.marked_rivals.iter().copied().collect(),
            encounters,
        })
    }

    pub fn from_practice_history(history: PracticeHistory) -> Result<Self, ProfileError> {
        let mut profiles = Self::default();
        for bot in history.favorites {
            profiles.set_favorite(bot, true)?;
        }
        for bot in history.rivals {
            if profiles.marked_rivals.contains(&bot) {
                return Err(ProfileError::Invalid);
            }
            profiles.set_rival(bot, true)?;
        }
        for encounter in history.encounters {
            profiles.append_record(encounter)?;
        }
        Ok(profiles)
    }

    fn index(
        indexes: &mut BTreeMap<BotId, Rival>,
        encounter: &Encounter,
        record: &RecordedGame,
        index: usize,
    ) {
        let rival = indexes.entry(encounter.opponent.id()).or_default();
        rival.last = index;
        rival.games.push(index);
        let totals = match record.dto().variant {
            Variant::Standard => &mut rival.standard,
            Variant::Chess960 => &mut rival.chess960,
        };
        match record.dto().outcome.result {
            GameResult::Win(color) if color == encounter.human() => totals.wins += 1,
            GameResult::Win(_) => totals.losses += 1,
            GameResult::Draw => totals.draws += 1,
            GameResult::Unfinished => {}
        }
    }
}

impl Encounter {
    fn summary(&self, record: &RecordedGame) -> PracticeGameSummary {
        let data = record.dto();
        PracticeGameSummary {
            id: record.id(),
            bot: self.opponent.id(),
            human: self.human(),
            variant: data.variant,
            time: data.time_control,
            result: data.outcome.result,
            first_move: data.moves.first().map(|step| step.uci.clone()),
        }
    }

    fn human(&self) -> Color {
        Color::from(self.human)
    }

    fn valid(&self, record: &RecordedGame) -> bool {
        let data = record.dto();
        let human = self.human();
        let initial_side = record.initial_position().side_to_move();
        self.opponent.valid(record.id())
            && data.source == RecordSource::Local
            && data.mode == GameMode::Casual
            && data.outcome.result != GameResult::Unfinished
            && data.moves.iter().enumerate().all(|(ply, mv)| {
                let side = if ply % 2 == 0 {
                    initial_side
                } else {
                    !initial_side
                };
                mv.provenance
                    == if side == human {
                        MoveProvenance::Human
                    } else {
                        MoveProvenance::Bot
                    }
            })
            && data.metadata.participants.as_ref().is_some_and(|players| {
                players[human as usize].kind == ParticipantKind::Local
                    && players[!human as usize].kind == ParticipantKind::Bot
                    && players[!human as usize].label.as_deref() == Some(self.opponent.handle())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn published_identities_and_artwork_are_unique() {
        let mut names = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut paths = BTreeSet::new();
        let mut images = BTreeSet::new();
        let mut families = BTreeMap::new();
        for (slot, bot) in ROSTER.iter().enumerate() {
            assert!(names.insert(bot.handle));
            assert!(ids.insert(bot.id));
            assert!(paths.insert(bot.slug));
            assert!(images.insert(bot.avatar_sha256));
            assert_eq!(bot.id.0[15] as usize, slot + 1);
            let hash = format!("{:x}", Sha256::digest(bot.avatar.as_bytes()));
            assert_eq!(hash, bot.avatar_sha256);
            assert!(bot.avatar.starts_with("<svg") && bot.avatar.ends_with("</svg>\n"));
            for forbidden in ["<script", "href=", "url(", "<image", "foreignObject"] {
                assert!(!bot.avatar.contains(forbidden));
            }
            assert_eq!(BotProfile::by_slug(bot.slug), Some(bot));
            assert_eq!(BotProfile::by_id(bot.id), Some(bot));
            *families.entry(bot.style.label()).or_insert(0) += 1;
            println!(
                "{:02} {} {} {}",
                slot + 1,
                bot.slug,
                bot.style.label(),
                hash
            );
        }
        assert_eq!(ids.len(), 24);
        assert_eq!(families.len(), 6);
        assert!(families.values().all(|&count| count == 4));
    }
}
