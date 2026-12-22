//! Strict input and allowlist validation for Chess.com Published-Data API URLs.

use super::{CHESSCOM_API_PREFIX, MAX_USERNAME_LEN, ProviderError};

pub(crate) const CHESSCOM_MEMBER_PREFIX: &str = "https://www.chess.com/member/";
pub(crate) const CHESSCOM_GAME_PREFIX: &str = "https://www.chess.com/game/";
pub(crate) const CHESSCOM_OPENINGS_PREFIX: &str = "https://www.chess.com/openings/";
pub(crate) const CHESSCOM_COUNTRY_PREFIX: &str = "https://api.chess.com/pub/country/";

const MAX_EXTERNAL_URL_LEN: usize = 256;
const MIN_ARCHIVE_YEAR: u16 = 2007;
const MAX_ARCHIVE_YEAR: u16 = 2100;

/// Validated, lowercase ASCII Chess.com username.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Username(String);

impl Username {
    /// Validate and normalize a username before building any API URL.
    pub fn parse(raw: &str) -> Result<Self, ProviderError> {
        if raw.is_empty()
            || raw.len() > MAX_USERNAME_LEN
            || !raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(ProviderError::InvalidUsername);
        }
        Ok(Self(raw.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn profile_api_url(&self) -> String {
        format!("{CHESSCOM_API_PREFIX}{}", self.0)
    }

    pub(crate) fn stats_api_url(&self) -> String {
        format!("{CHESSCOM_API_PREFIX}{}/stats", self.0)
    }

    pub(crate) fn archives_api_url(&self) -> String {
        format!("{CHESSCOM_API_PREFIX}{}/games/archives", self.0)
    }
}

/// Canonical monthly archive URL constrained to the Chess.com allowlist.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArchiveUrl {
    canonical: String,
    username: Username,
    year: u16,
    month: u8,
}

impl ArchiveUrl {
    /// Parse and validate a monthly archive URL against the exact Chess.com API prefix.
    pub fn parse(raw: &str) -> Result<Self, ProviderError> {
        if raw.contains(['?', '#', '\\', '%']) || raw.contains("..") {
            return Err(ProviderError::DisallowedUrl);
        }
        let rest = raw
            .strip_prefix(CHESSCOM_API_PREFIX)
            .ok_or(ProviderError::DisallowedUrl)?;
        let mut parts = rest.split('/');
        let (Some(user_part), Some("games"), Some(year_part), Some(month_part), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(ProviderError::DisallowedUrl);
        };
        let username = Username::parse(user_part).map_err(|_| ProviderError::DisallowedUrl)?;
        if year_part.len() != 4 || !year_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ProviderError::DisallowedUrl);
        }
        let year = year_part
            .parse::<u16>()
            .map_err(|_| ProviderError::DisallowedUrl)?;
        if !(MIN_ARCHIVE_YEAR..=MAX_ARCHIVE_YEAR).contains(&year) {
            return Err(ProviderError::DisallowedUrl);
        }
        if month_part.len() != 2 || !month_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ProviderError::DisallowedUrl);
        }
        let month = month_part
            .parse::<u8>()
            .map_err(|_| ProviderError::DisallowedUrl)?;
        if !(1..=12).contains(&month) {
            return Err(ProviderError::DisallowedUrl);
        }
        let canonical = format!(
            "{CHESSCOM_API_PREFIX}{}/games/{year:04}/{month:02}",
            username.as_str()
        );
        Ok(Self {
            canonical,
            username,
            year,
            month,
        })
    }

    /// Parse a monthly archive URL and ensure it belongs to the requested player.
    pub fn parse_for(expected: &Username, raw: &str) -> Result<Self, ProviderError> {
        let parsed = Self::parse(raw)?;
        if parsed.username != *expected {
            return Err(ProviderError::DisallowedUrl);
        }
        Ok(parsed)
    }

    pub fn as_str(&self) -> &str {
        &self.canonical
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn year(&self) -> u16 {
        self.year
    }

    pub fn month(&self) -> u8 {
        self.month
    }
}

pub(crate) fn validate_chesscom_web_url(raw: &str, prefix: &str) -> Option<String> {
    if raw.len() > MAX_EXTERNAL_URL_LEN
        || raw.len() <= prefix.len()
        || !raw.starts_with(prefix)
        || raw.contains(['?', '#', '\\', '%'])
        || raw.contains("..")
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    Some(raw.to_owned())
}

pub(crate) fn extract_country_code(raw: &str) -> Option<String> {
    let code = raw.strip_prefix(CHESSCOM_COUNTRY_PREFIX)?;
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) {
        Some(code.to_owned())
    } else {
        None
    }
}
