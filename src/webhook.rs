//! Stripe-compatible HMAC-SHA256 webhook signature verification and replay protection.

use crate::error::CashierError;
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Default replay-protection window for incoming webhooks (5 minutes).
pub const DEFAULT_WEBHOOK_TOLERANCE: Duration = Duration::from_secs(300);

/// Verified and parsed billing webhook event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookEvent {
    /// Unique provider event ID used for idempotency.
    pub id: String,
    /// Event type (e.g. `"customer.subscription.updated"`).
    pub event_type: String,
    /// Unix creation timestamp reported by the provider.
    pub created: i64,
    /// Parsed JSON `data` field.
    pub data: serde_json::Value,
    /// Raw verified webhook payload bytes.
    pub raw_body: Vec<u8>,
    /// Verified signature timestamp.
    pub timestamp: SystemTime,
}

#[derive(Debug, Deserialize)]
struct RawWebhookEnvelope {
    id: String,
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    created: i64,
    #[serde(default)]
    data: serde_json::Value,
}

/// Computes a Stripe-compatible `"t=<unix>,v1=<hmac_sha256_hex>"` signature header.
#[must_use]
pub fn compute_webhook_signature(payload: &[u8], secret: &str, timestamp: SystemTime) -> String {
    let ts = timestamp
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    let ts_str = ts.to_string();
    let sig = compute_hmac_hex(&ts_str, payload, secret);
    format!("t={ts_str},v1={sig}")
}

fn compute_hmac_hex(timestamp: &str, payload: &[u8], secret: &str) -> String {
    // HMAC accepts keys of any length; new_from_slice cannot fail for HMAC-SHA256.
    let mut mac = match HmacSha256::new_from_slice(secret.as_bytes()) {
        Ok(m) => m,
        Err(_) => return String::new(),
    };
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(payload);
    let result = mac.finalize().into_bytes();

    let mut hex = String::with_capacity(64);
    for byte in result {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Verifies a Stripe-compatible `Stripe-Signature` header using constant-time HMAC-SHA256
/// comparison and enforces replay tolerance around `now`.
pub fn verify_webhook_signature(
    payload: &[u8],
    sig_header: &str,
    secret: &str,
    tolerance: Option<Duration>,
    now: SystemTime,
) -> Result<SystemTime, CashierError> {
    if secret.is_empty() || sig_header.is_empty() {
        return Err(CashierError::InvalidSignature);
    }

    let mut ts_str: Option<&str> = None;
    let mut signatures: Vec<&str> = Vec::new();

    for part in sig_header.split(',') {
        let Some((key, val)) = part.trim().split_once('=') else {
            continue;
        };
        match key {
            "t" => ts_str = Some(val),
            "v1" if !val.is_empty() => signatures.push(val),
            _ => {}
        }
    }

    let Some(ts_raw) = ts_str else {
        return Err(CashierError::InvalidSignature);
    };
    if signatures.is_empty() {
        return Err(CashierError::InvalidSignature);
    }

    let ts_unix = ts_raw
        .parse::<u64>()
        .map_err(|_| CashierError::InvalidSignature)?;
    if ts_unix == 0 {
        return Err(CashierError::InvalidSignature);
    }

    let event_time = UNIX_EPOCH + Duration::from_secs(ts_unix);
    if let Some(max_skew) = tolerance {
        let diff = match now.duration_since(event_time) {
            Ok(d) => d,
            Err(e) => e.duration(),
        };
        if diff > max_skew {
            return Err(CashierError::WebhookTimestampStale);
        }
    }

    let expected = compute_hmac_hex(ts_raw, payload, secret);
    let expected_bytes = expected.as_bytes();

    let matched = signatures.iter().any(|candidate| {
        candidate.len() == expected_bytes.len()
            && bool::from(candidate.as_bytes().ct_eq(expected_bytes))
    });

    if matched {
        Ok(event_time)
    } else {
        Err(CashierError::InvalidSignature)
    }
}

/// Verifies the HMAC-SHA256 signature and parses the webhook JSON payload into a [`WebhookEvent`].
pub fn construct_webhook_event(
    payload: &[u8],
    sig_header: &str,
    secret: &str,
    tolerance: Option<Duration>,
    now: SystemTime,
) -> Result<WebhookEvent, CashierError> {
    let event_time = verify_webhook_signature(payload, sig_header, secret, tolerance, now)?;
    let env: RawWebhookEnvelope = serde_json::from_slice(payload)
        .map_err(|e| CashierError::InvalidInput(format!("invalid webhook JSON: {e}")))?;

    if env.id.trim().is_empty() || env.event_type.trim().is_empty() {
        return Err(CashierError::InvalidInput(
            "webhook event missing id or type".to_string(),
        ));
    }

    Ok(WebhookEvent {
        id: env.id,
        event_type: env.event_type,
        created: env.created,
        data: env.data,
        raw_body: payload.to_vec(),
        timestamp: event_time,
    })
}
