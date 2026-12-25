//! Extensible `BillingProvider` trait and deterministic `MockProvider`.

use crate::error::CashierError;
use crate::model::{
    Billable, BillingPortalSession, CheckoutSession, Invoice, SubscriptionStatus,
};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Parameters sent to a billing provider when creating a subscription.
#[derive(Debug, Clone)]
pub struct CreateSubscriptionRequest {
    /// Provider customer identifier.
    pub customer_id: String,
    /// Provider price/plan identifier.
    pub price_id: String,
    /// Quantity / seats.
    pub quantity: i64,
    /// Optional trial period length in days.
    pub trial_days: u32,
    /// Optional coupon / promotion code.
    pub coupon_id: Option<String>,
}

/// Normalized subscription snapshot returned by a billing provider.
#[derive(Debug, Clone)]
pub struct ProviderSubscription {
    /// External provider subscription ID.
    pub provider_id: String,
    /// Current provider status.
    pub status: SubscriptionStatus,
    /// Price/plan ID.
    pub price_id: String,
    /// Quantity / seats.
    pub quantity: i64,
    /// Optional trial end timestamp.
    pub trial_ends_at: Option<SystemTime>,
    /// Optional cancellation end timestamp.
    pub ends_at: Option<SystemTime>,
}

/// Parameters for creating a hosted checkout session.
#[derive(Debug, Clone)]
pub struct CheckoutRequest {
    /// Optional existing provider customer ID.
    pub customer_id: Option<String>,
    /// Price/plan ID to purchase.
    pub price_id: String,
    /// Quantity (defaults to 1).
    pub quantity: i64,
    /// Session mode (`"subscription"` or `"payment"`).
    pub mode: String,
    /// Redirect URL on success.
    pub success_url: String,
    /// Redirect URL on cancellation.
    pub cancel_url: String,
}

/// External payment service provider abstraction (Stripe, Paddle, Mobile Money PSP, etc.).
pub trait BillingProvider: Send + Sync {
    /// Creates a customer record at the provider and returns its ID.
    fn create_customer(&self, billable: &Billable) -> Result<String, CashierError>;

    /// Creates a subscription at the provider.
    fn create_subscription(
        &self,
        req: &CreateSubscriptionRequest,
        now: SystemTime,
    ) -> Result<ProviderSubscription, CashierError>;

    /// Swaps an existing subscription to a new price and optional quantity.
    fn swap_subscription(
        &self,
        provider_sub_id: &str,
        new_price_id: &str,
        quantity: i64,
    ) -> Result<ProviderSubscription, CashierError>;

    /// Cancels a subscription immediately or at period end.
    fn cancel_subscription(
        &self,
        provider_sub_id: &str,
        immediately: bool,
        now: SystemTime,
    ) -> Result<ProviderSubscription, CashierError>;

    /// Resumes a canceled subscription still in its grace period.
    fn resume_subscription(
        &self,
        provider_sub_id: &str,
    ) -> Result<ProviderSubscription, CashierError>;

    /// Lists invoices for a provider customer ID.
    fn list_invoices(&self, customer_id: &str) -> Result<Vec<Invoice>, CashierError>;

    /// Creates a hosted checkout session.
    fn create_checkout_session(
        &self,
        req: &CheckoutRequest,
    ) -> Result<CheckoutSession, CashierError>;

    /// Creates a customer self-service billing portal session.
    fn create_billing_portal_session(
        &self,
        customer_id: &str,
        return_url: &str,
    ) -> Result<BillingPortalSession, CashierError>;
}

#[derive(Debug, Default)]
struct MockState {
    seq: u64,
    subs: HashMap<String, ProviderSubscription>,
    invoices: HashMap<String, Vec<Invoice>>,
}

/// Deterministic, thread-safe in-memory [`BillingProvider`] for tests and local development.
#[derive(Debug, Default)]
pub struct MockProvider {
    state: Mutex<MockState>,
}

impl MockProvider {
    /// Creates a new empty `MockProvider`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

fn next_mock_id(state: &mut MockState, prefix: &str) -> String {
    state.seq += 1;
    format!("{prefix}_mock_{}", state.seq)
}

impl BillingProvider for MockProvider {
    fn create_customer(&self, _billable: &Billable) -> Result<String, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        Ok(next_mock_id(&mut guard, "cus"))
    }

    fn create_subscription(
        &self,
        req: &CreateSubscriptionRequest,
        now: SystemTime,
    ) -> Result<ProviderSubscription, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;

        let qty = if req.quantity > 0 { req.quantity } else { 1 };
        let (status, trial_ends_at) = if req.trial_days > 0 {
            let secs = u64::from(req.trial_days) * 86_400;
            (
                SubscriptionStatus::Trialing,
                Some(now + Duration::from_secs(secs)),
            )
        } else {
            (SubscriptionStatus::Active, None)
        };

        let sub_id = next_mock_id(&mut guard, "sub");
        let sub = ProviderSubscription {
            provider_id: sub_id.clone(),
            status,
            price_id: req.price_id.clone(),
            quantity: qty,
            trial_ends_at,
            ends_at: None,
        };
        guard.subs.insert(sub_id, sub.clone());

        let inv_id = next_mock_id(&mut guard, "in");
        guard
            .invoices
            .entry(req.customer_id.clone())
            .or_default()
            .push(Invoice {
                provider_id: inv_id,
                customer_id: req.customer_id.clone(),
                currency: "usd".to_string(),
                subtotal: 1900 * qty,
                tax: 0,
                total: 1900 * qty,
                amount_paid: 1900 * qty,
                status: "paid".to_string(),
                hosted_invoice_url: Some("https://billing.fasohub.dev/invoices/mock".to_string()),
                pdf_url: None,
                created_at: now,
            });

        Ok(sub)
    }

    fn swap_subscription(
        &self,
        provider_sub_id: &str,
        new_price_id: &str,
        quantity: i64,
    ) -> Result<ProviderSubscription, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        let Some(sub) = guard.subs.get_mut(provider_sub_id) else {
            return Err(CashierError::SubscriptionNotFound);
        };
        sub.price_id = new_price_id.to_string();
        if quantity > 0 {
            sub.quantity = quantity;
        }
        Ok(sub.clone())
    }

    fn cancel_subscription(
        &self,
        provider_sub_id: &str,
        immediately: bool,
        now: SystemTime,
    ) -> Result<ProviderSubscription, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        let Some(sub) = guard.subs.get_mut(provider_sub_id) else {
            return Err(CashierError::SubscriptionNotFound);
        };
        if immediately {
            sub.status = SubscriptionStatus::Canceled;
            sub.ends_at = Some(now);
        } else {
            sub.ends_at = Some(now + Duration::from_secs(30 * 86_400));
        }
        Ok(sub.clone())
    }

    fn resume_subscription(
        &self,
        provider_sub_id: &str,
    ) -> Result<ProviderSubscription, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        let Some(sub) = guard.subs.get_mut(provider_sub_id) else {
            return Err(CashierError::SubscriptionNotFound);
        };
        sub.status = SubscriptionStatus::Active;
        sub.ends_at = None;
        Ok(sub.clone())
    }

    fn list_invoices(&self, customer_id: &str) -> Result<Vec<Invoice>, CashierError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        Ok(guard
            .invoices
            .get(customer_id)
            .cloned()
            .unwrap_or_default())
    }

    fn create_checkout_session(
        &self,
        _req: &CheckoutRequest,
    ) -> Result<CheckoutSession, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        let id = next_mock_id(&mut guard, "cs");
        Ok(CheckoutSession {
            url: format!("https://checkout.fasohub.dev/{id}"),
            id,
        })
    }

    fn create_billing_portal_session(
        &self,
        _customer_id: &str,
        return_url: &str,
    ) -> Result<BillingPortalSession, CashierError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| CashierError::Provider("mock provider lock poisoned".to_string()))?;
        let id = next_mock_id(&mut guard, "bps");
        Ok(BillingPortalSession {
            url: format!("https://portal.fasohub.dev/{id}?return_url={return_url}"),
            id,
        })
    }
}
