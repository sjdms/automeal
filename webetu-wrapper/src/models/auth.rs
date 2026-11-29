use std::collections::HashMap;

use chrono::{DateTime, FixedOffset};
use serde::Deserialize;

/// Response of `POST {progres}/authentication/v1/`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoginResponse {
    pub token: String,
    pub expiration_date: DateTime<FixedOffset>,
    pub user_id: u64,
    pub uuid: String,
    pub id_individu: u64,
    pub etablissement_id: u64,
    /// Sent as a string by the server (e.g. `"42769766"`).
    pub dias: String,
    /// Empty string when unknown.
    #[serde(default)]
    pub wilaya: String,

    #[serde(flatten)]
    pub unknown_fields: HashMap<String, serde_json::Value>,
}

/// Response of `GET {progres}/configuration`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConfigurationResponse {
    #[serde(default)]
    pub url_api_progres: String,
    #[serde(default)]
    pub url_api_trans: String,
    #[serde(default)]
    pub url_api_onou: String,
    #[serde(default)]
    pub url_api_resto: String,
}
