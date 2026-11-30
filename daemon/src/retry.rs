//! Deciding *when to try again* after a failed check.
//!
//! * No internet connection: retry every 5 minutes, indefinitely.
//! * The API answered but refused (HTTP error, login refused, reservation
//!   refused...): retry every 15 minutes, at most 3 times, then wait for the
//!   next regular check.
//! * Anything else (not logged in, invalid schedule...): retrying soon would not
//!   help, so wait for the next regular check.

use std::fmt;

use chrono::Duration;
use webetu_wrapper::prelude::WebetuError;

pub const NETWORK_RETRY_MINUTES: i64 = 5;
pub const API_RETRY_MINUTES: i64 = 15;
pub const MAX_API_RETRIES: u32 = 3;

/// Why a check failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server could not be reached (no connection, DNS, timeout...).
    Network,
    /// The server answered, but refused or returned something unusable.
    Api,
    /// A local problem that retrying will not fix.
    Other,
}

/// Raised by a check when the server refused some of the reservations.
#[derive(Debug)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

pub fn classify(error: &anyhow::Error) -> Failure {
    for cause in error.chain() {
        if cause.downcast_ref::<Refused>().is_some() {
            return Failure::Api;
        }
        if let Some(error) = cause.downcast_ref::<WebetuError>() {
            return classify_webetu(error);
        }
    }
    Failure::Other
}

fn classify_webetu(error: &WebetuError) -> Failure {
    match error {
        WebetuError::RequestError(error) => {
            if error.is_status() || error.is_decode() || error.is_redirect() {
                // The server answered.
                Failure::Api
            } else if error.is_builder() {
                // We built a bad request: a bug, not something to retry.
                Failure::Other
            } else {
                // Could not connect, timed out, connection dropped while sending
                // or reading...
                Failure::Network
            }
        }
        WebetuError::NotLoggedIn | WebetuError::TokenExpired | WebetuError::NoResidence => {
            Failure::Other
        }
        // Login refused, error body, rejected reservation, unexpected response...
        _ => Failure::Api,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Try again after this long.
    Retry { after: Duration, reason: String },
    /// Stop retrying; wait for the next regular check.
    GiveUp { reason: String },
}

/// Counts consecutive API refusals.
#[derive(Debug, Default)]
pub struct Retry {
    api_failures: u32,
}

impl Retry {
    /// A check succeeded, or a new trigger (resume from suspend) starts afresh.
    pub fn reset(&mut self) {
        self.api_failures = 0;
    }

    pub fn failed(&mut self, failure: Failure) -> Decision {
        match failure {
            Failure::Network => Decision::Retry {
                after: Duration::minutes(NETWORK_RETRY_MINUTES),
                reason: format!(
                    "no connection, retrying in {NETWORK_RETRY_MINUTES} minutes (until it is back)"
                ),
            },
            Failure::Api => {
                self.api_failures += 1;
                if self.api_failures <= MAX_API_RETRIES {
                    Decision::Retry {
                        after: Duration::minutes(API_RETRY_MINUTES),
                        reason: format!(
                            "the server refused, retry {}/{MAX_API_RETRIES} in {API_RETRY_MINUTES} minutes",
                            self.api_failures
                        ),
                    }
                } else {
                    self.api_failures = 0;
                    Decision::GiveUp {
                        reason: format!(
                            "the server refused {MAX_API_RETRIES} retries in a row, giving up until the next regular check"
                        ),
                    }
                }
            }
            Failure::Other => {
                self.api_failures = 0;
                Decision::GiveUp {
                    reason: "not retrying: this needs your attention".to_owned(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_retry(decision: &Decision, minutes: i64) -> bool {
        matches!(decision, Decision::Retry { after, .. } if *after == Duration::minutes(minutes))
    }

    #[test]
    fn network_failures_are_retried_forever_every_5_minutes() {
        let mut retry = Retry::default();
        for _ in 0..100 {
            assert!(is_retry(&retry.failed(Failure::Network), 5));
        }
    }

    #[test]
    fn api_failures_are_retried_3_times_every_15_minutes() {
        let mut retry = Retry::default();
        for _ in 0..3 {
            assert!(is_retry(&retry.failed(Failure::Api), 15));
        }
        assert!(matches!(retry.failed(Failure::Api), Decision::GiveUp { .. }));
        // the counter starts again after giving up
        assert!(is_retry(&retry.failed(Failure::Api), 15));
    }

    #[test]
    fn network_failures_do_not_use_up_api_retries() {
        let mut retry = Retry::default();
        assert!(is_retry(&retry.failed(Failure::Api), 15));
        assert!(is_retry(&retry.failed(Failure::Network), 5));
        assert!(is_retry(&retry.failed(Failure::Api), 15));
        assert!(is_retry(&retry.failed(Failure::Api), 15));
        assert!(matches!(retry.failed(Failure::Api), Decision::GiveUp { .. }));
    }

    #[test]
    fn local_problems_are_not_retried() {
        let mut retry = Retry::default();
        assert!(matches!(retry.failed(Failure::Other), Decision::GiveUp { .. }));
    }

    #[test]
    fn classifies_errors_through_anyhow_context() {
        use anyhow::Context;

        let refused: anyhow::Error = Refused("2 of 3 refused".into()).into();
        assert_eq!(classify(&refused), Failure::Api);

        let not_logged_in: anyhow::Result<()> = Err(WebetuError::NotLoggedIn.into());
        let wrapped = not_logged_in.context("checking").unwrap_err();
        assert_eq!(classify(&wrapped), Failure::Other);

        let unexpected: anyhow::Error = WebetuError::InvalidResponse("junk".into()).into();
        assert_eq!(classify(&unexpected), Failure::Api);

        assert_eq!(classify(&anyhow::anyhow!("something else")), Failure::Other);
    }
}
