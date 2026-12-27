//! The HTTP client. Only the queue uses it.

use super::{Pace, Request};
use std::fmt;
use std::io::Read;
use ureq::Agent;

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The site did not answer in time.
    Timeout,
    /// No connection, or it broke.
    Connection(String),
    /// The answer is larger than the site's limit.
    TooLarge,
    /// The site has refused for a long time and is not asked any more.
    GaveUp,
    /// The waiting time could not be saved, so nothing was sent.
    NotSaved(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("the site did not answer in time"),
            Self::Connection(why) => write!(f, "no connection to the site: {why}"),
            Self::TooLarge => f.write_str("the answer of the site is too large"),
            Self::GaveUp => f.write_str("the site has been busy for too long"),
            Self::NotSaved(why) => write!(f, "the state of the queue could not be saved: {why}"),
        }
    }
}

impl std::error::Error for Failure {}

/// What came back. If the text broke off, the status still counts.
pub struct Received {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub broken: Option<Failure>,
}

pub trait Transport: Send + Sync {
    /// Sends one request and follows no redirect.
    fn get(&self, request: &Request) -> Result<Received, Failure>;
}

/// Program, version and repository, nothing about the user.
pub fn user_agent() -> String {
    format!(
        "BookWeave/{} (+{})",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_REPOSITORY")
    )
}

pub struct Http {
    agent: Agent,
    size_limit: u64,
}

impl Http {
    /// A proxy that the user has set for their computer in the environment (`HTTPS_PROXY`) is used:
    /// without it there may be no connection. BookWeave never chooses one itself.
    pub fn new(pace: &Pace) -> Self {
        let config = Agent::config_builder()
            .user_agent(user_agent())
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(pace.time_limit))
            .build();
        Self {
            agent: config.into(),
            size_limit: pace.size_limit,
        }
    }
}

impl Transport for Http {
    fn get(&self, request: &Request) -> Result<Received, Failure> {
        let answer = self
            .agent
            .get(request.url().as_str())
            .call()
            .map_err(failure)?;
        let status = answer.status().as_u16();
        let headers = answer
            .headers()
            .iter()
            .map(|(name, value)| {
                let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                (name.as_str().to_string(), value)
            })
            .collect();
        let mut body = Vec::new();
        let read = answer
            .into_body()
            .into_reader()
            .take(self.size_limit + 1)
            .read_to_end(&mut body);
        let broken = match read {
            Err(error) => Some(failure(error.into())),
            Ok(_) if body.len() as u64 > self.size_limit => Some(Failure::TooLarge),
            Ok(_) => None,
        };
        Ok(Received {
            status,
            headers,
            body,
            broken,
        })
    }
}

fn failure(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::Timeout,
        other => Failure::Connection(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_is_set_up_carefully() {
        let pace = &crate::sites::ao3::SITE.pace;
        let http = Http::new(pace);
        let config = http.agent.config();
        assert!(config.https_only());
        assert_eq!(config.max_redirects(), 0);
        assert!(!config.http_status_as_error());
        assert_eq!(config.timeouts().global, Some(pace.time_limit));
    }

    #[test]
    fn the_name_says_who_asks() {
        assert_eq!(
            user_agent(),
            format!(
                "BookWeave/{} (+https://github.com/Simarglok/BookWeave)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
