use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Calculates the ONOU request signature.
pub fn sign(timestamp: &str, nonce: &str, body: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(
        std::env::var("WEBETU_SIGNING_KEY")
            .expect("WEBETU_SIGNING_KEY")
            .as_bytes(),
    )
    .expect("HMAC accepts keys of any length");

    // timestamp|nonce|body
    mac.update(timestamp.as_bytes());
    mac.update(b"|");
    mac.update(nonce.as_bytes());
    mac.update(b"|");
    mac.update(body.as_bytes());

    hex::encode(mac.finalize().into_bytes())
}

/// Injects ONOU signing headers into a reqwest builder.
///
/// `body = None` means the request has no body.
#[doc(hidden)]
pub fn apply(builder: reqwest::RequestBuilder, body: Option<String>) -> reqwest::RequestBuilder {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("System clock is before Unix epoch")
        .as_secs()
        .to_string();

    let nonce = Uuid::new_v4().to_string();

    let body_for_signing = body.as_deref().unwrap_or("");

    let signature = sign(&timestamp, &nonce, body_for_signing);

    let builder = builder
        .header("x-timestamp", timestamp)
        .header("x-nonce", nonce)
        .header("x-signature", signature)
        .header("Content-Type", "application/json");

    match body {
        Some(body) => builder.body(body),
        None => builder,
    }
}

/// Serializes JSON and signs the exact serialized body.
#[doc(hidden)]
pub fn apply_json<T: serde::Serialize + ?Sized>(
    builder: reqwest::RequestBuilder,
    value: &T,
) -> Result<reqwest::RequestBuilder, serde_json::Error> {
    let body = serde_json::to_string(value)?;

    Ok(apply(builder, Some(body)))
}

#[macro_export]
macro_rules! onou_sign {
    // Request without a body.
    ($builder:expr) => {{ $crate::signing::apply($builder, None) }};

    ($builder:expr, body = $body:expr) => {{
        let body: String = ($body).into();

        $crate::signing::apply($builder, Some(body))
    }};

    // Request with a serializable JSON body.
    ($builder:expr, json = $value:expr) => {{ $crate::signing::apply_json($builder, &$value) }};
}
