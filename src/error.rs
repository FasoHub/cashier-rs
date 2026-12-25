//! Error types returned by `fasohub-cashier`.

use thiserror::Error;

/// Errors returned by Cashier billing, webhook, store, and provider operations.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CashierError {
    /// Caller supplied invalid input parameters.
    #[error("cashier: invalid input: {0}")]
    InvalidInput(String),

    /// No subscription matched the requested identifier.
    #[error("cashier: subscription not found")]
    SubscriptionNotFound,

    /// Operation requires an active/valid subscription.
    #[error("cashier: active subscription required")]
    SubscriptionRequired,

    /// Incoming webhook signature header failed HMAC-SHA256 verification.
    #[error("cashier: invalid webhook signature")]
    InvalidSignature,

    /// Incoming webhook timestamp falls outside the replay tolerance window.
    #[error("cashier: webhook timestamp outside tolerance window")]
    WebhookTimestampStale,

    /// Webhook event ID has already been recorded and processed.
    #[error("cashier: webhook event already processed")]
    DuplicateWebhookEvent,

    /// Subscription is not in a valid state for the requested transition.
    #[error("cashier: invalid subscription state for operation")]
    InvalidState,

    /// External billing provider returned an error.
    #[error("cashier: billing provider error: {0}")]
    Provider(String),

    /// Backing billing store encountered an error.
    #[error("cashier: store error: {0}")]
    Store(String),
}
