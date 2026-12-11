//! Seeded AI opponent and color selection. This policy has no rating writes.

use crate::Evaluator;
use chess_core::{BotAnchor, BotId, Color, Rating, RealtimePreset, Variant};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{RngCore, SeedableRng},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiPlay {
    Practice {
        last_confirmed: Option<Rating>,
    },
    Ranked {
        confirmed: Rating,
        preset: RealtimePreset,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorChoice {
    White,
    Black,
    Random,
    Rematch { previous_human_color: Color },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiChoice {
    Matchmake,
    Challenge(BotId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AiRequest {
    pub variant: Variant,
    pub play: AiPlay,
    pub choice: AiChoice,
    pub color: ColorChoice,
    pub previous_bot: Option<BotId>,
}

#[derive(Clone, Copy, Debug)]
pub struct AiCandidate<'a> {
    pub id: BotId,
    pub variant: Variant,
    /// A matchmaking target only, which need not be a qualified official anchor.
    pub practice_target: Rating,
    pub anchors: &'a [BotAnchor],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiBand {
    Within100,
    Over100Through200,
}

impl AiBand {
    pub fn for_gap(gap: u16) -> Option<Self> {
        match gap {
            0..=100 => Some(Self::Within100),
            101..=200 => Some(Self::Over100Through200),
            _ => None,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Within100 => Self::Over100Through200,
            Self::Over100Through200 => Self::Within100,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiRoute {
    RequestedBand,
    OtherBand,
    WidenedPractice,
    Challenge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AiMatch {
    pub bot: BotId,
    pub play: AiPlay,
    pub target: Rating,
    pub gap: u16,
    pub anchor: Option<BotAnchor>,
    pub requested_band: Option<AiBand>,
    pub route: AiRoute,
    pub human_color: Color,
    pub presentation_ms: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiSelection {
    Selected(AiMatch),
    OfferPractice,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiMatchError {
    DuplicateBot,
    DuplicateAnchor,
    RandomExhausted,
}

#[derive(Clone, Copy)]
struct Eligible {
    id: BotId,
    gap: u16,
    anchor: Option<BotAnchor>,
}

pub fn select_ai(
    request: AiRequest,
    roster: &[AiCandidate<'_>],
    seed: [u8; 32],
) -> Result<AiSelection, AiMatchError> {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let target = match request.play {
        AiPlay::Practice { last_confirmed } => last_confirmed.unwrap_or(Rating::INITIAL),
        AiPlay::Ranked { confirmed, .. } => confirmed,
    };
    let requested_band = match request.choice {
        AiChoice::Matchmake => Some(if uniform(&mut rng, 100)? < 90 {
            AiBand::Within100
        } else {
            AiBand::Over100Through200
        }),
        AiChoice::Challenge(_) => None,
    };
    let eligible = eligible_bots(request, roster, target)?;
    let fallback = match request.play {
        AiPlay::Ranked { .. } => AiSelection::OfferPractice,
        _ => AiSelection::Unavailable,
    };
    let result = if let Some(band) = requested_band {
        find_in_bands(request, &eligible, band, &mut rng)?
    } else if let AiChoice::Challenge(id) = request.choice {
        eligible
            .into_iter()
            .find(|candidate| candidate.id == id)
            .map(|bot| (bot, AiRoute::Challenge))
    } else {
        None
    };
    let Some((bot, route)) = result else {
        return Ok(fallback);
    };
    let human_color = match request.color {
        ColorChoice::White => Color::White,
        ColorChoice::Black => Color::Black,
        ColorChoice::Random => {
            if uniform(&mut rng, 2)? == 0 {
                Color::White
            } else {
                Color::Black
            }
        }
        ColorChoice::Rematch {
            previous_human_color,
        } => !previous_human_color,
    };
    Ok(AiSelection::Selected(AiMatch {
        bot: bot.id,
        play: request.play,
        target,
        gap: bot.gap,
        anchor: bot.anchor,
        requested_band,
        route,
        human_color,
        presentation_ms: 250 + uniform(&mut rng, 551)? as u16,
    }))
}

fn eligible_bots(
    request: AiRequest,
    roster: &[AiCandidate<'_>],
    target: Rating,
) -> Result<Vec<Eligible>, AiMatchError> {
    let mut eligible = Vec::new();
    for candidate in roster
        .iter()
        .filter(|candidate| candidate.variant == request.variant)
    {
        let (effective, anchor) = match request.play {
            AiPlay::Practice { .. } => (candidate.practice_target, None),
            AiPlay::Ranked { preset, .. } => {
                let mut anchors = candidate.anchors.iter().filter(|anchor| {
                    anchor.id() == candidate.id
                        && anchor.qualifies_for(request.variant, preset)
                        && Evaluator::for_anchor(**anchor).is_some()
                });
                let Some(&anchor) = anchors.next() else {
                    continue;
                };
                if anchors.next().is_some() {
                    return Err(AiMatchError::DuplicateAnchor);
                }
                (anchor.rating(), Some(anchor))
            }
        };
        eligible.push(Eligible {
            id: candidate.id,
            gap: target.gap(effective),
            anchor,
        });
    }
    eligible.sort_unstable_by_key(|entry| entry.id);
    if eligible.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(AiMatchError::DuplicateBot);
    }
    Ok(eligible)
}

fn find_in_bands(
    request: AiRequest,
    eligible: &[Eligible],
    band: AiBand,
    rng: &mut ChaCha8Rng,
) -> Result<Option<(Eligible, AiRoute)>, AiMatchError> {
    for (band, route) in [
        (band, AiRoute::RequestedBand),
        (band.other(), AiRoute::OtherBand),
    ] {
        let entries: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|bot| AiBand::for_gap(bot.gap) == Some(band))
            .collect();
        if !entries.is_empty() {
            return pick(entries, request.previous_bot, rng).map(|bot| Some((bot, route)));
        }
    }
    if matches!(request.play, AiPlay::Practice { .. })
        && let Some(nearest) = eligible.iter().map(|bot| bot.gap).min()
    {
        let entries = eligible
            .iter()
            .copied()
            .filter(|bot| bot.gap == nearest)
            .collect();
        return pick(entries, request.previous_bot, rng)
            .map(|bot| Some((bot, AiRoute::WidenedPractice)));
    }
    Ok(None)
}

fn pick(
    mut entries: Vec<Eligible>,
    previous_bot: Option<BotId>,
    rng: &mut ChaCha8Rng,
) -> Result<Eligible, AiMatchError> {
    if entries.len() > 1 {
        entries.retain(|bot| Some(bot.id) != previous_bot);
    }
    let bound = u32::try_from(entries.len()).map_err(|_| AiMatchError::RandomExhausted)?;
    Ok(entries[uniform(rng, bound)? as usize])
}

fn uniform(rng: &mut ChaCha8Rng, bound: u32) -> Result<u32, AiMatchError> {
    let floor = bound
        .wrapping_neg()
        .checked_rem(bound)
        .ok_or(AiMatchError::RandomExhausted)?;
    for _ in 0..64 {
        let word = rng.next_u32();
        if word >= floor {
            return Ok(word % bound);
        }
    }
    Err(AiMatchError::RandomExhausted)
}
