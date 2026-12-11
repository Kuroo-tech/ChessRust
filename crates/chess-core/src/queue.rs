//! Pure public human queue selection. Ticket state comes from the queue adapter.

use crate::{AccountEligibility, AccountId, AccountRating, LiveTimeControl, Variant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HumanIdentity {
    Account(AccountId),
    Guest([u8; 16]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueuePeer {
    Account {
        rating: AccountRating,
        eligibility: AccountEligibility,
    },
    /// A live, validated ephemeral guest session supplied by the adapter.
    Guest([u8; 16]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueSettings {
    pub variant: Variant,
    pub time: LiveTimeControl,
    pub ranked: bool,
    /// The adapter assigns the same group to compatible region/connection profiles.
    pub connection_group: u16,
    /// Either peer can opt into a larger window, effective only after 30 seconds.
    pub wider_after_30s: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TicketId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TicketRef {
    pub id: TicketId,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HumanTicket {
    reference: TicketRef,
    peer: QueuePeer,
    settings: QueueSettings,
    joined_ms: u64,
    expires_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueError {
    Ineligible,
    InvalidWindow,
    StaleTicket,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HumanPair {
    pub requester: TicketRef,
    pub opponent: TicketRef,
    pub opponent_identity: HumanIdentity,
}

impl HumanTicket {
    pub fn new(
        reference: TicketRef,
        peer: QueuePeer,
        settings: QueueSettings,
        joined_ms: u64,
        expires_ms: u64,
    ) -> Result<Self, QueueError> {
        if joined_ms >= expires_ms
            || settings
                .wider_after_30s
                .is_some_and(|gap| !(401..=3900).contains(&gap))
        {
            return Err(QueueError::InvalidWindow);
        }
        if settings.ranked && matches!(settings.time, LiveTimeControl::Custom(_)) {
            return Err(QueueError::Ineligible);
        }
        let eligible = match peer {
            QueuePeer::Guest(_) => !settings.ranked,
            QueuePeer::Account {
                eligibility: state, ..
            } => {
                state.authenticated
                    && !state.blocked
                    && (!settings.ranked || (state.verified && state.agreed))
            }
        };
        if !eligible {
            return Err(QueueError::Ineligible);
        }
        Ok(Self {
            reference,
            peer,
            settings,
            joined_ms,
            expires_ms,
        })
    }

    pub fn reference(self) -> TicketRef {
        self.reference
    }

    pub fn identity(self) -> HumanIdentity {
        match self.peer {
            QueuePeer::Account { rating, .. } => HumanIdentity::Account(rating.id()),
            QueuePeer::Guest(id) => HumanIdentity::Guest(id),
        }
    }

    fn rating(self) -> Option<AccountRating> {
        match self.peer {
            QueuePeer::Account { rating, .. } => Some(rating),
            QueuePeer::Guest(_) => None,
        }
    }

    fn is_waiting(self, now: u64) -> bool {
        self.joined_ms <= now && now < self.expires_ms
    }

    pub fn window(self, now: u64) -> Result<u16, QueueError> {
        if !self.is_waiting(now) {
            return Err(QueueError::StaleTicket);
        }
        Ok(match now - self.joined_ms {
            0..10_000 => 100,
            10_000..30_000 => 200,
            _ => self.settings.wider_after_30s.unwrap_or(400),
        })
    }
}

/// The adapter supplies only currently queued tickets and rechecks both
/// generations when committing a reservation. No opponent means keep waiting.
pub fn find_human(
    waiting: &[HumanTicket],
    requester: TicketRef,
    now: u64,
) -> Result<Option<HumanPair>, QueueError> {
    let source = waiting
        .iter()
        .find(|entry| entry.reference == requester)
        .ok_or(QueueError::StaleTicket)?;
    let window = source.window(now)?;
    let best = waiting
        .iter()
        .filter_map(|peer| {
            if peer.reference.id == requester.id
                || peer.identity() == source.identity()
                || peer.settings.variant != source.settings.variant
                || peer.settings.time.time_control() != source.settings.time.time_control()
                || peer.settings.ranked != source.settings.ranked
                || peer.settings.connection_group != source.settings.connection_group
            {
                return None;
            }
            let limit = window.min(peer.window(now).ok()?);
            let gap = source
                .rating()
                .zip(peer.rating())
                .map(|(a, b)| a.rating().gap(b.rating()));
            if gap.is_some_and(|gap| gap > limit) {
                return None;
            }
            Some((
                (
                    gap.unwrap_or(u16::MAX),
                    peer.joined_ms,
                    peer.reference.id,
                    peer.reference.generation,
                ),
                peer,
            ))
        })
        .min_by_key(|(key, _)| *key);
    Ok(best.map(|(_, opponent)| HumanPair {
        requester,
        opponent: opponent.reference,
        opponent_identity: opponent.identity(),
    }))
}
