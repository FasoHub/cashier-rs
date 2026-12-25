//! Domain models matching `laravel/cashier` semantics with integer-only monetary amounts.

use crate::error::CashierError;
use std::time::SystemTime;

/// Default subscription type name matching Laravel Cashier's `"default"`.
pub const DEFAULT_SUBSCRIPTION_TYPE: &str = "default";

/// Subscription status mirroring Stripe / Laravel Cashier states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscriptionStatus {
    /// Active recurring subscription.
    Active,
    /// Subscription currently in trial period.
    Trialing,
    /// Latest invoice payment failed or is past due.
    PastDue,
    /// Subscription has been canceled.
    Canceled,
    /// Initial payment confirmation is still pending.
    Incomplete,
    /// Initial payment window expired without confirmation.
    IncompleteExpired,
    /// Invoices remain unpaid after retry exhaustion.
    Unpaid,
    /// Subscription collection is paused.
    Paused,
    /// Provider-specific custom status string.
    Other(String),
}

impl SubscriptionStatus {
    /// Parses a provider status string into a [`SubscriptionStatus`].
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw {
            "active" => Self::Active,
            "trialing" => Self::Trialing,
            "past_due" => Self::PastDue,
            "canceled" => Self::Canceled,
            "incomplete" => Self::Incomplete,
            "incomplete_expired" => Self::IncompleteExpired,
            "unpaid" => Self::Unpaid,
            "paused" => Self::Paused,
            other => Self::Other(other.to_string()),
        }
    }

    /// Returns the canonical wire string representation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Active => "active",
            Self::Trialing => "trialing",
            Self::PastDue => "past_due",
            Self::Canceled => "canceled",
            Self::Incomplete => "incomplete",
            Self::IncompleteExpired => "incomplete_expired",
            Self::Unpaid => "unpaid",
            Self::Paused => "paused",
            Self::Other(s) => s.as_str(),
        }
    }
}

/// Identifies a billable entity (user, team, organization).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Billable {
    /// Model type (e.g. `"User"` or `"App\\Models\\User"`).
    pub billable_type: String,
    /// Model primary key (supports integer, UUID, or ULID).
    pub billable_id: String,
    /// Customer email address.
    pub email: Option<String>,
    /// Customer display name.
    pub name: Option<String>,
    /// External billing provider customer ID (e.g. `"cus_..."`).
    pub provider_customer_id: Option<String>,
}

impl Billable {
    /// Creates a minimal `Billable` identity.
    #[must_use]
    pub fn new(billable_type: impl Into<String>, billable_id: impl Into<String>) -> Self {
        Self {
            billable_type: billable_type.into(),
            billable_id: billable_id.into(),
            email: None,
            name: None,
            provider_customer_id: None,
        }
    }

    /// Sets the external provider customer ID.
    #[must_use]
    pub fn with_customer_id(mut self, customer_id: impl Into<String>) -> Self {
        self.provider_customer_id = Some(customer_id.into());
        self
    }

    /// Validates that type and ID conform to database schema constraints.
    pub fn validate(&self) -> Result<(), CashierError> {
        if self.billable_type.trim().is_empty() || self.billable_type.len() > 255 {
            return Err(CashierError::InvalidInput(
                "billable_type must be 1..=255 characters".to_string(),
            ));
        }
        if self.billable_id.trim().is_empty() || self.billable_id.len() > 64 {
            return Err(CashierError::InvalidInput(
                "billable_id must be 1..=64 characters".to_string(),
            ));
        }
        Ok(())
    }
}

/// Line item attached to a multi-plan subscription.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionItem {
    /// Local primary key.
    pub id: i64,
    /// Parent subscription ID.
    pub subscription_id: i64,
    /// External provider item ID.
    pub provider_id: String,
    /// Provider price/plan ID.
    pub price_id: String,
    /// Quantity / seats.
    pub quantity: i64,
    /// Creation timestamp.
    pub created_at: SystemTime,
    /// Update timestamp.
    pub updated_at: SystemTime,
}

/// Persisted customer subscription record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subscription {
    /// Local primary key.
    pub id: i64,
    /// Owner model type.
    pub billable_type: String,
    /// Owner model ID.
    pub billable_id: String,
    /// Logical subscription name (e.g. `"default"`).
    pub subscription_type: String,
    /// Unique external provider subscription ID.
    pub provider_id: String,
    /// Current lifecycle status.
    pub status: SubscriptionStatus,
    /// Active price/plan identifier.
    pub price_id: String,
    /// Seat/unit quantity.
    pub quantity: i64,
    /// Optional trial end timestamp.
    pub trial_ends_at: Option<SystemTime>,
    /// Optional cancellation end timestamp (grace period boundary).
    pub ends_at: Option<SystemTime>,
    /// Optional multi-plan subscription items.
    pub items: Vec<SubscriptionItem>,
    /// Creation timestamp.
    pub created_at: SystemTime,
    /// Last update timestamp.
    pub updated_at: SystemTime,
}

impl Subscription {
    /// Returns `true` if the subscription is currently within its trial period.
    #[must_use]
    pub fn on_trial(&self, now: SystemTime) -> bool {
        self.trial_ends_at.is_some_and(|t| t > now)
    }

    /// Returns `true` if the subscription has a scheduled or completed cancellation date.
    #[must_use]
    pub const fn canceled(&self) -> bool {
        self.ends_at.is_some()
    }

    /// Returns `true` if the subscription was canceled but has not yet reached `ends_at`.
    #[must_use]
    pub fn on_grace_period(&self, now: SystemTime) -> bool {
        self.ends_at.is_some_and(|e| e > now)
    }

    /// Returns `true` if the subscription was canceled and its grace period has elapsed.
    #[must_use]
    pub fn ended(&self, now: SystemTime) -> bool {
        self.canceled() && !self.on_grace_period(now)
    }

    /// Returns `true` if initial payment confirmation is pending.
    #[must_use]
    pub fn incomplete(&self) -> bool {
        self.status == SubscriptionStatus::Incomplete
    }

    /// Returns `true` if the subscription is past due.
    #[must_use]
    pub fn past_due(&self) -> bool {
        self.status == SubscriptionStatus::PastDue
    }

    /// Returns `true` if the subscription is active (not ended, incomplete, unpaid, or canceled).
    #[must_use]
    pub fn active(&self, now: SystemTime) -> bool {
        if self.ended(now) {
            return false;
        }
        match self.status {
            SubscriptionStatus::Incomplete
            | SubscriptionStatus::IncompleteExpired
            | SubscriptionStatus::Unpaid
            | SubscriptionStatus::Canceled => self.on_grace_period(now),
            _ => true,
        }
    }

    /// Returns `true` if active, not on trial, and not canceled.
    #[must_use]
    pub fn recurring(&self, now: SystemTime) -> bool {
        !self.on_trial(now) && !self.canceled() && self.active(now)
    }

    /// Returns `true` if the customer currently holds entitlement.
    #[must_use]
    pub fn valid(&self, now: SystemTime) -> bool {
        self.active(now) || self.on_trial(now) || self.on_grace_period(now)
    }

    /// Returns `true` if this subscription or any of its items matches `price_id`.
    #[must_use]
    pub fn has_price(&self, price_id: &str) -> bool {
        if price_id.is_empty() {
            return false;
        }
        self.price_id == price_id || self.items.iter().any(|i| i.price_id == price_id)
    }
}

/// Monetary amount strictly represented in integer minor currency units (e.g. cents or XOF).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Money {
    /// Integer amount in minor currency units (never floating point).
    pub amount: i64,
    /// ISO 4217 lowercase currency code (e.g. `"usd"`, `"eur"`, `"xof"`).
    pub currency: String,
}

/// Billing invoice returned by a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invoice {
    /// External invoice ID.
    pub provider_id: String,
    /// External customer ID.
    pub customer_id: String,
    /// ISO 4217 lowercase currency code.
    pub currency: String,
    /// Subtotal in minor currency units.
    pub subtotal: i64,
    /// Tax in minor currency units.
    pub tax: i64,
    /// Total in minor currency units.
    pub total: i64,
    /// Paid amount in minor currency units.
    pub amount_paid: i64,
    /// Invoice status (`"paid"`, `"open"`, `"void"`, etc.).
    pub status: String,
    /// Hosted invoice URL if available.
    pub hosted_invoice_url: Option<String>,
    /// Downloadable PDF URL if available.
    pub pdf_url: Option<String>,
    /// Invoice creation timestamp.
    pub created_at: SystemTime,
}

/// Hosted checkout session returned by a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutSession {
    /// Session identifier.
    pub id: String,
    /// Redirect URL for hosted checkout.
    pub url: String,
}

/// Customer self-service billing portal session returned by a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillingPortalSession {
    /// Portal session identifier.
    pub id: String,
    /// Redirect URL for customer billing portal.
    pub url: String,
}
