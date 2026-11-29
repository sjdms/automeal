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

    #[error("HTTP request failed: {0}")]
    RequestError(#[from] reqwest::Error),
}
