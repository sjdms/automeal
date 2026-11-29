use thiserror::Error;

pub type Result<T> = std::result::Result<T, WebetuError>;

#[derive(Debug, Error)]
pub enum WebetuError {
    #[error("Login failed: {0}")]
    LoginFailed(reqwest::StatusCode),

    #[error("Not logged in: call `login()` first")]
    NotLoggedIn,

    #[error("The access token has expired: call `login()` again")]
    TokenExpired,

    #[error("No university residence is assigned to this account")]
    NoResidence,

    #[error("Unexpected value in server response: {0}")]
    InvalidResponse(String),

    #[error("Server returned {status}: {body}")]
    Api {
        status: reqwest::StatusCode,
        body: String,
    },

    #[error("Reservation rejected: {0}")]
    Rejected(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Failed to serialize request body: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("HTTP request failed: {0}")]
    RequestError(#[from] reqwest::Error),
}
