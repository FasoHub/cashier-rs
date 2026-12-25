//! FasoHub Laravel Rust port of `laravel/cashier`.
//!
//! Provides subscription lifecycle management, integer-only money amounts (minor currency units),
//! Stripe-compatible HMAC-SHA256 webhook verification with replay protection and idempotency,
//! extensible `BillingProvider` and `BillingStore` traits, and reversible SQL migrations for
//! PostgreSQL, MySQL, and SQLite.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod error;
pub mod manager;
pub mod migrations;
pub mod model;
pub mod provider;
pub mod store;
pub mod webhook;

pub use error::CashierError;
pub use manager::{CashierManager, ManagerConfig, SubscribeOptions, WebhookOutcome};
pub use migrations::{migration_down, migration_up, SqlDialect};
pub use model::{
    Billable, BillingPortalSession, CheckoutSession, Invoice, Money, Subscription,
    SubscriptionItem, SubscriptionStatus, DEFAULT_SUBSCRIPTION_TYPE,
};
pub use provider::{
    BillingProvider, CheckoutRequest, CreateSubscriptionRequest, MockProvider,
    ProviderSubscription,
};
pub use store::{BillingStore, MemoryStore};
pub use webhook::{
    compute_webhook_signature, construct_webhook_event, verify_webhook_signature, WebhookEvent,
    DEFAULT_WEBHOOK_TOLERANCE,
};

/// Current crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Metadata describing this FasoHub package and its Laravel PHP reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageInfo {
    /// Crate name on crates.io.
    pub name: &'static str,
    /// Current semantic version.
    pub version: &'static str,
    /// Original Laravel PHP package being ported.
    pub php_reference: &'static str,
    /// Target Laravel runtime.
    pub target: &'static str,
}

/// Returns static metadata for `fasohub-cashier`.
#[must_use]
pub const fn info() -> PackageInfo {
    PackageInfo {
        name: "fasohub-cashier",
        version: VERSION,
        php_reference: "laravel/cashier",
        target: "laravel-rust",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_expected_package_metadata() {
        let meta = info();
        assert_eq!(meta.name, "fasohub-cashier");
        assert_eq!(meta.php_reference, "laravel/cashier");
        assert_eq!(meta.target, "laravel-rust");
        assert_eq!(meta.version, VERSION);
    }
}
