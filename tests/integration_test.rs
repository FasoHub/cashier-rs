use fasohub_cashier::{
    compute_webhook_signature, info, migration_down, migration_up, verify_webhook_signature,
    Billable, BillingStore, CashierError, CashierManager, CheckoutRequest, ManagerConfig,
    MemoryStore, MockProvider, SqlDialect, SubscribeOptions, SubscriptionStatus,
    DEFAULT_SUBSCRIPTION_TYPE, DEFAULT_WEBHOOK_TOLERANCE,
};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn exposes_public_package_info() {
    let meta = info();
    assert_eq!(meta.name, "fasohub-cashier");
    assert_eq!(meta.target, "laravel-rust");
    assert_eq!(meta.php_reference, "laravel/cashier");
}

#[test]
fn full_subscription_lifecycle_swap_cancel_and_resume() {
    let mut now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let mgr = CashierManager::new(
        MemoryStore::new(),
        MockProvider::new(),
        ManagerConfig::default(),
    );

    let user = Billable::new("User", "42").with_customer_id("cus_42");
    let sub = mgr
        .subscribe_at(
            &user,
            "price_starter",
            SubscribeOptions::default()
                .with_trial_days(14)
                .with_quantity(3)
                .with_coupon("LAUNCH20"),
            now,
        )
        .expect("subscribe should succeed");

    assert!(sub.on_trial(now));
    assert!(sub.valid(now));
    assert!(!sub.recurring(now));
    assert!(sub.has_price("price_starter"));
    assert!(mgr
        .subscribed(&user, DEFAULT_SUBSCRIPTION_TYPE, Some("price_starter"), now)
        .expect("subscribed check"));

    // Move past trial -> swap plan
    now += Duration::from_secs(15 * 86_400);
    let swapped = mgr
        .swap(&user, DEFAULT_SUBSCRIPTION_TYPE, "price_pro", 5, now)
        .expect("swap should succeed");
    assert_eq!(swapped.price_id, "price_pro");
    assert_eq!(swapped.quantity, 5);

    // Cancel at period end -> grace period
    let canceled = mgr
        .cancel(&user, DEFAULT_SUBSCRIPTION_TYPE, false, now)
        .expect("soft cancel");
    assert!(canceled.canceled());
    assert!(canceled.on_grace_period(now));
    assert!(!canceled.ended(now));
    assert!(canceled.valid(now));

    // Resume during grace period
    let resumed = mgr
        .resume(&user, DEFAULT_SUBSCRIPTION_TYPE, now)
        .expect("resume during grace period");
    assert!(!resumed.canceled());
    assert!(resumed.recurring(now));

    // Resuming an active subscription fails with InvalidState
    assert_eq!(
        mgr.resume(&user, DEFAULT_SUBSCRIPTION_TYPE, now),
        Err(CashierError::InvalidState)
    );

    // Immediate cancellation ends subscription
    let ended = mgr
        .cancel(&user, DEFAULT_SUBSCRIPTION_TYPE, true, now)
        .expect("immediate cancel");
    assert!(ended.ended(now));
    assert!(!ended.valid(now));
    assert_eq!(
        mgr.require_subscribed(&user, DEFAULT_SUBSCRIPTION_TYPE, None, now),
        Err(CashierError::SubscriptionRequired)
    );
}

#[test]
fn webhook_hmac_verification_replay_protection_sync_and_idempotency() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let secret = "whsec_rust_test_secret";
    let mgr = CashierManager::new(
        MemoryStore::new(),
        MockProvider::new(),
        ManagerConfig::default().with_webhook_secret(secret),
    );

    let user = Billable::new("User", "99");
    let sub = mgr
        .subscribe_at(&user, "price_basic", SubscribeOptions::default(), now)
        .expect("subscribe");

    let payload = format!(
        r#"{{"id":"evt_rs_1","type":"customer.subscription.updated","data":{{"object":{{"id":"{}","status":"past_due","price_id":"price_ent","quantity":10}}}}}}"#,
        sub.provider_id
    );
    let sig = compute_webhook_signature(payload.as_bytes(), secret, now);

    // 1. Tampered body fails
    assert_eq!(
        verify_webhook_signature(
            b"tampered",
            &sig,
            secret,
            Some(DEFAULT_WEBHOOK_TOLERANCE),
            now
        ),
        Err(CashierError::InvalidSignature)
    );

    // 2. Stale timestamp rejected
    let old_sig =
        compute_webhook_signature(payload.as_bytes(), secret, now - Duration::from_secs(600));
    assert_eq!(
        verify_webhook_signature(
            payload.as_bytes(),
            &old_sig,
            secret,
            Some(DEFAULT_WEBHOOK_TOLERANCE),
            now
        ),
        Err(CashierError::WebhookTimestampStale)
    );

    // 3. Valid delivery syncs subscription locally
    let first = mgr
        .process_webhook(payload.as_bytes(), &sig, now)
        .expect("first webhook");
    assert!(!first.duplicate);

    let synced = mgr
        .subscription(&user, DEFAULT_SUBSCRIPTION_TYPE)
        .expect("lookup synced sub");
    assert_eq!(synced.status, SubscriptionStatus::PastDue);
    assert_eq!(synced.price_id, "price_ent");
    assert_eq!(synced.quantity, 10);

    // 4. Duplicate delivery is idempotent
    let second = mgr
        .process_webhook(payload.as_bytes(), &sig, now)
        .expect("duplicate webhook");
    assert!(second.duplicate);

    // 5. Deletion webhook ends subscription
    let del_payload = format!(
        r#"{{"id":"evt_rs_del","type":"customer.subscription.deleted","data":{{"object":{{"id":"{}","status":"canceled"}}}}}}"#,
        sub.provider_id
    );
    let del_sig = compute_webhook_signature(del_payload.as_bytes(), secret, now);
    let outcome = mgr
        .process_webhook(del_payload.as_bytes(), &del_sig, now)
        .expect("delete webhook");
    assert!(!outcome.duplicate);

    let after_del = mgr
        .subscription(&user, DEFAULT_SUBSCRIPTION_TYPE)
        .expect("lookup deleted sub");
    assert!(after_del.ended(now));
}

#[test]
fn invoices_checkout_portal_migrations_and_concurrency() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let mgr = Arc::new(CashierManager::new(
        MemoryStore::new(),
        MockProvider::new(),
        ManagerConfig::default(),
    ));

    let user = Billable::new("User", "7").with_customer_id("cus_fixed_7");
    mgr.subscribe_at(
        &user,
        "price_pro",
        SubscribeOptions::default().with_quantity(2),
        now,
    )
    .expect("subscribe");

    let invoices = mgr.invoices("cus_fixed_7").expect("invoices");
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].total, 3800);

    let checkout = mgr
        .checkout(&CheckoutRequest {
            customer_id: Some("cus_fixed_7".to_string()),
            price_id: "price_pro".to_string(),
            quantity: 1,
            mode: "subscription".to_string(),
            success_url: "https://app.fasohub.dev/success".to_string(),
            cancel_url: "https://app.fasohub.dev/cancel".to_string(),
        })
        .expect("checkout");
    assert!(!checkout.url.is_empty());

    let portal = mgr
        .billing_portal("cus_fixed_7", "https://app.fasohub.dev/billing")
        .expect("portal");
    assert!(!portal.url.is_empty());

    for dialect in [SqlDialect::Postgres, SqlDialect::MySql, SqlDialect::Sqlite] {
        let up = migration_up(dialect);
        let down = migration_down(dialect);
        assert!(up.contains("subscriptions"));
        assert!(up.contains("subscription_items"));
        assert!(up.contains("cashier_webhook_events"));
        assert!(down.contains("DROP TABLE IF EXISTS subscriptions"));
    }

    let mut handles = Vec::new();
    for idx in 0..8 {
        let m = Arc::clone(&mgr);
        handles.push(thread::spawn(move || {
            let b = Billable::new("User", format!("worker-{idx}"));
            m.subscribe_at(&b, "price_team", SubscribeOptions::default(), now)
                .expect("concurrent subscribe");
            let list = m
                .store()
                .list_subscriptions_by_billable(&b)
                .expect("list subs");
            assert_eq!(list.len(), 1);
        }));
    }
    for h in handles {
        h.join().expect("thread join");
    }
}
