//! Bounded auth messages. Secrets deliberately implement neither Debug nor persistence.

use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
pub mod browser;
pub mod world_explorer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Handle,
    Password,
    Code,
    Credentials,
    Conflict,
    Limited,
    Denied,
    Offline,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Login,
    Signup,
    Recover,
    Guest,
    Resume,
    Logout,
    RevokeAll,
}

impl Action {
    pub fn path(self) -> &'static str {
        match self {
            Self::Login => "/v1/login",
            Self::Signup => "/v1/signup",
            Self::Recover => "/v1/recover",
            Self::Guest => "/v1/guest",
            Self::Resume => "/v1/session",
            Self::Logout => "/v1/logout",
            Self::RevokeAll => "/v1/sessions/revoke",
        }
    }

    pub fn ends_session(self) -> bool {
        matches!(self, Self::Logout | Self::RevokeAll)
    }

    pub fn body(self, handle: &str, password: &str, code: &str) -> Result<String, Error> {
        if !matches!(self, Self::Login | Self::Signup | Self::Recover) {
            return Ok("{}".into());
        }
        if !valid_handle(handle) {
            return Err(Error::Handle);
        }
        if password.len() > 256 || password.chars().count() < 12 {
            return Err(Error::Password);
        }
        if self == Self::Recover {
            if !secret(code) {
                return Err(Error::Code);
            }
            Ok(
                serde_json::json!({"handle":handle,"new_password":password,"recovery_code":code})
                    .to_string(),
            )
        } else {
            Ok(serde_json::json!({"handle":handle,"password":password}).to_string())
        }
    }

    pub fn status(self, status: u16) -> Result<(), Error> {
        let expected = match self {
            Self::Signup | Self::Guest => 201,
            Self::Logout | Self::RevokeAll => 204,
            _ => 200,
        };
        match status {
            code if code == expected => Ok(()),
            401 => Err(Error::Credentials),
            403 => Err(Error::Denied),
            409 => Err(Error::Conflict),
            429 => Err(Error::Limited),
            500..=599 => Err(Error::Offline),
            _ => Err(Error::Invalid),
        }
    }
}

fn valid_handle(name: &str) -> bool {
    (3..=24).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn secret(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Issued {
    csrf_token: String,
    expires_in: u32,
    recovery_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Current {
    handle: Option<String>,
    csrf_token: String,
    expires_in: u32,
}

pub struct Session {
    pub handle: Option<String>,
    pub expires_in: u32,
    csrf: String,
    pub recovery_code: Option<String>,
}

impl Session {
    pub fn csrf(&self) -> &str {
        &self.csrf
    }

    pub fn decode(action: Action, handle: &str, json: &str) -> Result<Self, Error> {
        if json.len() > 1024 || action.ends_session() {
            return Err(Error::Invalid);
        }
        let session = if action == Action::Resume {
            let current: Current = serde_json::from_str(json).map_err(|_| Error::Invalid)?;
            Self {
                handle: current.handle,
                expires_in: current.expires_in,
                csrf: current.csrf_token,
                recovery_code: None,
            }
        } else {
            let issued: Issued = serde_json::from_str(json).map_err(|_| Error::Invalid)?;
            if matches!(action, Action::Signup | Action::Recover) != issued.recovery_code.is_some()
                || issued
                    .recovery_code
                    .as_deref()
                    .is_some_and(|code| !secret(code))
            {
                return Err(Error::Invalid);
            }
            Self {
                handle: (action != Action::Guest).then(|| handle.to_ascii_lowercase()),
                expires_in: issued.expires_in,
                csrf: issued.csrf_token,
                recovery_code: issued.recovery_code,
            }
        };
        let limit = if session.handle.is_some() { 3600 } else { 900 };
        if !secret(&session.csrf)
            || session
                .handle
                .as_deref()
                .is_some_and(|name| !valid_handle(name))
            || !(1..=limit).contains(&session.expires_in)
        {
            return Err(Error::Invalid);
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_inputs_and_unexpected_responses() {
        let pass = "a".repeat(12);
        assert_eq!(Action::Signup.body("xx", &pass, ""), Err(Error::Handle));
        assert_eq!(
            Action::Login.body("abc", &"ế".repeat(86), ""),
            Err(Error::Password)
        );
        assert_eq!(Action::Recover.body("abc", &pass, "bad"), Err(Error::Code));
        assert_eq!(Action::Guest.body("abc", &pass, "bad").as_deref(), Ok("{}"));
        assert_eq!(Action::Logout.status(200), Err(Error::Invalid));
        assert_eq!(Action::Resume.status(401), Err(Error::Credentials));
        assert_eq!(Action::Recover.status(429), Err(Error::Limited));
        let mut data = serde_json::json!({"expires_in":900,"csrf_token":"x".repeat(43)});
        assert!(Session::decode(Action::Guest, "", &data.to_string()).is_ok());
        assert!(Session::decode(Action::Signup, "alice", &data.to_string()).is_err());
        data["expires_in"] = 901.into();
        assert!(Session::decode(Action::Guest, "", &data.to_string()).is_err());
        data["handle"] = "alice".into();
        assert!(Session::decode(Action::Resume, "", &data.to_string()).is_ok());
        data["token"] = "secret".into();
        assert!(Session::decode(Action::Resume, "", &data.to_string()).is_err());
        assert!(Session::decode(Action::Resume, "", &" ".repeat(1025)).is_err());
    }
}
