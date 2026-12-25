//! Persistence trait (`BillingStore`) and thread-safe in-memory implementation (`MemoryStore`).

use crate::error::CashierError;
use crate::model::{Billable, Subscription};
use std::collections::HashMap;
use std::sync::RwLock;
use std::time::SystemTime;

/// Persistence contract for subscriptions and webhook idempotency records.
pub trait BillingStore: Send + Sync {
    /// Persists a new subscription and returns it with its assigned ID.
    fn create_subscription(&self, sub: &Subscription) -> Result<Subscription, CashierError>;

    /// Updates an existing subscription record.
    fn update_subscription(&self, sub: &Subscription) -> Result<(), CashierError>;

    /// Retrieves a subscription by unique provider ID.
    fn find_subscription_by_provider_id(
        &self,
        provider_id: &str,
    ) -> Result<Subscription, CashierError>;

    /// Retrieves the latest subscription of `sub_type` owned by `billable`.
    fn find_subscription_by_billable(
        &self,
        billable: &Billable,
        sub_type: &str,
    ) -> Result<Subscription, CashierError>;

    /// Lists all subscriptions owned by `billable`, newest first.
    fn list_subscriptions_by_billable(
        &self,
        billable: &Billable,
    ) -> Result<Vec<Subscription>, CashierError>;

    /// Atomically records `provider_event_id` to prevent duplicate webhook processing.
    /// Returns [`CashierError::DuplicateWebhookEvent`] if already present.
    fn record_webhook_event(
        &self,
        provider_event_id: &str,
        event_type: &str,
        processed_at: SystemTime,
    ) -> Result<(), CashierError>;
}

#[derive(Debug, Default)]
struct MemoryState {
    next_id: i64,
    by_id: HashMap<i64, Subscription>,
    by_provider_id: HashMap<String, i64>,
    events: HashMap<String, SystemTime>,
}

/// Thread-safe in-memory [`BillingStore`] suitable for tests and local development.
#[derive(Debug)]
pub struct MemoryStore {
    state: RwLock<MemoryState>,
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryStore {
    /// Initializes an empty `MemoryStore`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: RwLock::new(MemoryState {
                next_id: 1,
                by_id: HashMap::new(),
                by_provider_id: HashMap::new(),
                events: HashMap::new(),
            }),
        }
    }
}

impl BillingStore for MemoryStore {
    fn create_subscription(&self, sub: &Subscription) -> Result<Subscription, CashierError> {
        let mut guard = self
            .state
            .write()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        if guard.by_provider_id.contains_key(&sub.provider_id) {
            return Err(CashierError::InvalidInput(
                "duplicate provider_id".to_string(),
            ));
        }

        let id = guard.next_id;
        guard.next_id += 1;

        let mut stored = sub.clone();
        stored.id = id;
        guard.by_provider_id.insert(stored.provider_id.clone(), id);
        guard.by_id.insert(id, stored.clone());
        Ok(stored)
    }

    fn update_subscription(&self, sub: &Subscription) -> Result<(), CashierError> {
        let mut guard = self
            .state
            .write()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        if !guard.by_id.contains_key(&sub.id) {
            return Err(CashierError::SubscriptionNotFound);
        }
        guard.by_provider_id.insert(sub.provider_id.clone(), sub.id);
        guard.by_id.insert(sub.id, sub.clone());
        Ok(())
    }

    fn find_subscription_by_provider_id(
        &self,
        provider_id: &str,
    ) -> Result<Subscription, CashierError> {
        let guard = self
            .state
            .read()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        let Some(&id) = guard.by_provider_id.get(provider_id) else {
            return Err(CashierError::SubscriptionNotFound);
        };
        guard
            .by_id
            .get(&id)
            .cloned()
            .ok_or(CashierError::SubscriptionNotFound)
    }

    fn find_subscription_by_billable(
        &self,
        billable: &Billable,
        sub_type: &str,
    ) -> Result<Subscription, CashierError> {
        let guard = self
            .state
            .read()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        guard
            .by_id
            .values()
            .filter(|s| {
                s.billable_type == billable.billable_type
                    && s.billable_id == billable.billable_id
                    && s.subscription_type == sub_type
            })
            .max_by_key(|s| s.id)
            .cloned()
            .ok_or(CashierError::SubscriptionNotFound)
    }

    fn list_subscriptions_by_billable(
        &self,
        billable: &Billable,
    ) -> Result<Vec<Subscription>, CashierError> {
        let guard = self
            .state
            .read()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        let mut out: Vec<Subscription> = guard
            .by_id
            .values()
            .filter(|s| {
                s.billable_type == billable.billable_type && s.billable_id == billable.billable_id
            })
            .cloned()
            .collect();
        out.sort_by_key(|s| std::cmp::Reverse(s.id));
        Ok(out)
    }

    fn record_webhook_event(
        &self,
        provider_event_id: &str,
        _event_type: &str,
        processed_at: SystemTime,
    ) -> Result<(), CashierError> {
        let mut guard = self
            .state
            .write()
            .map_err(|_| CashierError::Store("memory store lock poisoned".to_string()))?;

        if guard.events.contains_key(provider_event_id) {
            return Err(CashierError::DuplicateWebhookEvent);
        }
        guard
            .events
            .insert(provider_event_id.to_string(), processed_at);
        Ok(())
    }
}
