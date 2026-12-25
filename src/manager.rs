//! Cashier manager orchestrating subscriptions, provider calls, and verified webhooks.

use crate::error::CashierError;
use crate::model::{
    Billable, BillingPortalSession, CheckoutSession, Invoice, Subscription, SubscriptionStatus,
    DEFAULT_SUBSCRIPTION_TYPE,
};
use crate::provider::{BillingProvider, CheckoutRequest, CreateSubscriptionRequest};
use crate::store::BillingStore;
use crate::webhook::{construct_webhook_event, WebhookEvent, DEFAULT_WEBHOOK_TOLERANCE};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Configuration for [`CashierManager`].
#[derive(Debug, Clone)]
pub struct ManagerConfig {
    /// Webhook HMAC signing secret (always load from environment / secret manager).
    pub webhook_secret: String,
    /// Maximum replay window tolerance (`None` disables timestamp skew check).
    pub webhook_tolerance: Option<Duration>,
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            webhook_secret: String::new(),
            webhook_tolerance: Some(DEFAULT_WEBHOOK_TOLERANCE),
        }
    }
}

impl ManagerConfig {
    /// Sets the webhook signing secret.
    #[must_use]
    pub fn with_webhook_secret(mut self, secret: impl Into<String>) -> Self {
        self.webhook_secret = secret.into();
        self
    }

    /// Sets the webhook timestamp replay tolerance.
    #[must_use]
    pub const fn with_webhook_tolerance(mut self, tolerance: Option<Duration>) -> Self {
        self.webhook_tolerance = tolerance;
        self
    }
}

/// Options customizing new subscription creation.
#[derive(Debug, Clone)]
pub struct SubscribeOptions {
    /// Subscription name (defaults to `"default"`).
    pub subscription_type: String,
    /// Seat / unit quantity (defaults to 1).
    pub quantity: i64,
    /// Trial duration in days (0 = no trial).
    pub trial_days: u32,
    /// Optional coupon / promotion code.
    pub coupon_id: Option<String>,
}

impl Default for SubscribeOptions {
    fn default() -> Self {
        Self {
            subscription_type: DEFAULT_SUBSCRIPTION_TYPE.to_string(),
            quantity: 1,
            trial_days: 0,
            coupon_id: None,
        }
    }
}

impl SubscribeOptions {
    /// Sets the logical subscription type name.
    #[must_use]
    pub fn with_type(mut self, sub_type: impl Into<String>) -> Self {
        let s = sub_type.into();
        if !s.trim().is_empty() {
            self.subscription_type = s.trim().to_string();
        }
        self
    }

    /// Sets the seat / unit quantity (ignored if <= 0).
    #[must_use]
    pub const fn with_quantity(mut self, quantity: i64) -> Self {
        if quantity > 0 {
            self.quantity = quantity;
        }
        self
    }

    /// Sets trial length in days.
    #[must_use]
    pub const fn with_trial_days(mut self, days: u32) -> Self {
        self.trial_days = days;
        self
    }

    /// Applies a coupon / promotion ID.
    #[must_use]
    pub fn with_coupon(mut self, coupon_id: impl Into<String>) -> Self {
        self.coupon_id = Some(coupon_id.into());
        self
    }
}

/// Result of processing an incoming webhook event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookOutcome {
    /// Verified webhook event.
    pub event: WebhookEvent,
    /// `true` if the event ID was already processed previously (idempotent no-op).
    pub duplicate: bool,
}

/// Orchestrates subscriptions, provider operations, entitlement checks, and webhooks.
#[derive(Debug)]
pub struct CashierManager<S: BillingStore, P: BillingProvider> {
    store: S,
    provider: P,
    config: ManagerConfig,
}

impl<S: BillingStore, P: BillingProvider> CashierManager<S, P> {
    /// Creates a new `CashierManager`.
    #[must_use]
    pub const fn new(store: S, provider: P, config: ManagerConfig) -> Self {
        Self {
            store,
            provider,
            config,
        }
    }

    /// Returns a reference to the backing store.
    #[must_use]
    pub const fn store(&self) -> &S {
        &self.store
    }

    /// Creates a subscription at `SystemTime::now()`.
    pub fn subscribe(
        &self,
        billable: &Billable,
        price_id: &str,
        opts: SubscribeOptions,
    ) -> Result<Subscription, CashierError> {
        self.subscribe_at(billable, price_id, opts, SystemTime::now())
    }

    /// Creates a subscription at a deterministic timestamp `now`.
    pub fn subscribe_at(
        &self,
        billable: &Billable,
        price_id: &str,
        opts: SubscribeOptions,
        now: SystemTime,
    ) -> Result<Subscription, CashierError> {
        billable.validate()?;
        let price = price_id.trim();
        if price.is_empty() {
            return Err(CashierError::InvalidInput(
                "price_id must not be empty".to_string(),
            ));
        }

        let customer_id = match &billable.provider_customer_id {
            Some(id) if !id.is_empty() => id.clone(),
            _ => self.provider.create_customer(billable)?,
        };

        let req = CreateSubscriptionRequest {
            customer_id,
            price_id: price.to_string(),
            quantity: opts.quantity,
            trial_days: opts.trial_days,
            coupon_id: opts.coupon_id,
        };
        let prov = self.provider.create_subscription(&req, now)?;

        let record = Subscription {
            id: 0,
            billable_type: billable.billable_type.clone(),
            billable_id: billable.billable_id.clone(),
            subscription_type: opts.subscription_type,
            provider_id: prov.provider_id,
            status: prov.status,
            price_id: prov.price_id,
            quantity: prov.quantity,
            trial_ends_at: prov.trial_ends_at,
            ends_at: prov.ends_at,
            items: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        self.store.create_subscription(&record)
    }

    /// Swaps an existing subscription to a new price/plan and quantity.
    pub fn swap(
        &self,
        billable: &Billable,
        sub_type: &str,
        new_price_id: &str,
        quantity: i64,
        now: SystemTime,
    ) -> Result<Subscription, CashierError> {
        let mut sub = self.subscription(billable, sub_type)?;
        let price = new_price_id.trim();
        if price.is_empty() {
            return Err(CashierError::InvalidInput(
                "new_price_id must not be empty".to_string(),
            ));
        }
        let prov = self
            .provider
            .swap_subscription(&sub.provider_id, price, quantity)?;
        sub.status = prov.status;
        sub.price_id = prov.price_id;
        sub.quantity = prov.quantity;
        sub.updated_at = now;
        self.store.update_subscription(&sub)?;
        Ok(sub)
    }

    /// Cancels a subscription immediately or at period end (entering grace period).
    pub fn cancel(
        &self,
        billable: &Billable,
        sub_type: &str,
        immediately: bool,
        now: SystemTime,
    ) -> Result<Subscription, CashierError> {
        let mut sub = self.subscription(billable, sub_type)?;
        let prov = self
            .provider
            .cancel_subscription(&sub.provider_id, immediately, now)?;
        sub.status = prov.status;
        sub.ends_at = prov.ends_at;
        sub.updated_at = now;
        self.store.update_subscription(&sub)?;
        Ok(sub)
    }

    /// Resumes a canceled subscription still within its grace period.
    pub fn resume(
        &self,
        billable: &Billable,
        sub_type: &str,
        now: SystemTime,
    ) -> Result<Subscription, CashierError> {
        let mut sub = self.subscription(billable, sub_type)?;
        if !sub.on_grace_period(now) {
            return Err(CashierError::InvalidState);
        }
        let prov = self.provider.resume_subscription(&sub.provider_id)?;
        sub.status = prov.status;
        sub.ends_at = prov.ends_at;
        sub.updated_at = now;
        self.store.update_subscription(&sub)?;
        Ok(sub)
    }

    /// Retrieves the latest subscription of `sub_type` for `billable`.
    pub fn subscription(
        &self,
        billable: &Billable,
        sub_type: &str,
    ) -> Result<Subscription, CashierError> {
        billable.validate()?;
        let kind = if sub_type.is_empty() {
            DEFAULT_SUBSCRIPTION_TYPE
        } else {
            sub_type
        };
        self.store.find_subscription_by_billable(billable, kind)
    }

    /// Returns `true` if `billable` holds a valid subscription (optionally matching `price_id`).
    pub fn subscribed(
        &self,
        billable: &Billable,
        sub_type: &str,
        price_id: Option<&str>,
        now: SystemTime,
    ) -> Result<bool, CashierError> {
        let sub = match self.subscription(billable, sub_type) {
            Ok(s) => s,
            Err(CashierError::SubscriptionNotFound) => return Ok(false),
            Err(err) => return Err(err),
        };
        if !sub.valid(now) {
            return Ok(false);
        }
        if let Some(expected_price) = price_id {
            if !sub.has_price(expected_price) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Guard helper returning `Ok(())` if subscribed or [`CashierError::SubscriptionRequired`].
    pub fn require_subscribed(
        &self,
        billable: &Billable,
        sub_type: &str,
        price_id: Option<&str>,
        now: SystemTime,
    ) -> Result<(), CashierError> {
        if self.subscribed(billable, sub_type, price_id, now)? {
            Ok(())
        } else {
            Err(CashierError::SubscriptionRequired)
        }
    }

    /// Lists provider invoices for `customer_id`.
    pub fn invoices(&self, customer_id: &str) -> Result<Vec<Invoice>, CashierError> {
        if customer_id.trim().is_empty() {
            return Err(CashierError::InvalidInput(
                "customer_id must not be empty".to_string(),
            ));
        }
        self.provider.list_invoices(customer_id)
    }

    /// Creates a hosted checkout session.
    pub fn checkout(&self, req: &CheckoutRequest) -> Result<CheckoutSession, CashierError> {
        if req.price_id.trim().is_empty()
            || req.success_url.trim().is_empty()
            || req.cancel_url.trim().is_empty()
        {
            return Err(CashierError::InvalidInput(
                "checkout requires price_id, success_url, and cancel_url".to_string(),
            ));
        }
        self.provider.create_checkout_session(req)
    }

    /// Creates a self-service customer billing portal session.
    pub fn billing_portal(
        &self,
        customer_id: &str,
        return_url: &str,
    ) -> Result<BillingPortalSession, CashierError> {
        if customer_id.trim().is_empty() || return_url.trim().is_empty() {
            return Err(CashierError::InvalidInput(
                "customer_id and return_url are required".to_string(),
            ));
        }
        self.provider
            .create_billing_portal_session(customer_id, return_url)
    }

    /// Verifies webhook signature, enforces atomic idempotency, and synchronizes local
    /// subscription state for `customer.subscription.updated` and `customer.subscription.deleted`.
    pub fn process_webhook(
        &self,
        payload: &[u8],
        sig_header: &str,
        now: SystemTime,
    ) -> Result<WebhookOutcome, CashierError> {
        let event = construct_webhook_event(
            payload,
            sig_header,
            &self.config.webhook_secret,
            self.config.webhook_tolerance,
            now,
        )?;

        match self
            .store
            .record_webhook_event(&event.id, &event.event_type, now)
        {
            Ok(()) => {}
            Err(CashierError::DuplicateWebhookEvent) => {
                return Ok(WebhookOutcome {
                    event,
                    duplicate: true,
                });
            }
            Err(err) => return Err(err),
        }

        self.sync_subscription_from_webhook(&event, now)?;
        Ok(WebhookOutcome {
            event,
            duplicate: false,
        })
    }

    fn sync_subscription_from_webhook(
        &self,
        event: &WebhookEvent,
        now: SystemTime,
    ) -> Result<(), CashierError> {
        if !matches!(
            event.event_type.as_str(),
            "customer.subscription.updated" | "customer.subscription.deleted"
        ) {
            return Ok(());
        }

        let Some(obj) = event.data.get("object") else {
            return Ok(());
        };
        let Some(provider_id) = obj.get("id").and_then(serde_json::Value::as_str) else {
            return Ok(());
        };

        let mut sub = match self.store.find_subscription_by_provider_id(provider_id) {
            Ok(s) => s,
            Err(CashierError::SubscriptionNotFound) => return Ok(()),
            Err(err) => return Err(err),
        };

        if let Some(status) = obj.get("status").and_then(serde_json::Value::as_str) {
            sub.status = SubscriptionStatus::parse(status);
        }
        if event.event_type == "customer.subscription.deleted" {
            sub.status = SubscriptionStatus::Canceled;
            sub.ends_at = Some(now);
        }
        if let Some(price_id) = obj.get("price_id").and_then(serde_json::Value::as_str) {
            if !price_id.is_empty() {
                sub.price_id = price_id.to_string();
            }
        }
        if let Some(qty) = obj.get("quantity").and_then(serde_json::Value::as_i64) {
            if qty > 0 {
                sub.quantity = qty;
            }
        }
        if let Some(trial_end) = obj.get("trial_end").and_then(serde_json::Value::as_u64) {
            sub.trial_ends_at = Some(UNIX_EPOCH + Duration::from_secs(trial_end));
        }
        if let Some(cancel_at) = obj.get("cancel_at").and_then(serde_json::Value::as_u64) {
            sub.ends_at = Some(UNIX_EPOCH + Duration::from_secs(cancel_at));
        }

        sub.updated_at = now;
        self.store.update_subscription(&sub)
    }
}
