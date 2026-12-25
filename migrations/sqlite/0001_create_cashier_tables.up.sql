CREATE TABLE IF NOT EXISTS subscriptions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    billable_type   TEXT    NOT NULL,
    billable_id     TEXT    NOT NULL,
    type            TEXT    NOT NULL DEFAULT 'default',
    provider_id     TEXT    NOT NULL,
    status          TEXT    NOT NULL,
    price_id        TEXT    NULL,
    quantity        INTEGER NOT NULL DEFAULT 1,
    trial_ends_at   DATETIME NULL,
    ends_at         DATETIME NULL,
    created_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_sub_provider_unique
    ON subscriptions (provider_id);

CREATE INDEX IF NOT EXISTS idx_sub_billable
    ON subscriptions (billable_type, billable_id, type, status);

CREATE TABLE IF NOT EXISTS subscription_items (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    subscription_id INTEGER NOT NULL REFERENCES subscriptions (id) ON DELETE CASCADE,
    provider_id     TEXT    NOT NULL,
    price_id        TEXT    NOT NULL,
    quantity        INTEGER NOT NULL DEFAULT 1,
    created_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_sub_items_provider_unique
    ON subscription_items (provider_id);

CREATE INDEX IF NOT EXISTS idx_sub_items_sub_id
    ON subscription_items (subscription_id);

CREATE TABLE IF NOT EXISTS cashier_webhook_events (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    provider_event_id TEXT     NOT NULL,
    event_type        TEXT     NOT NULL,
    processed_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_webhook_event_unique
    ON cashier_webhook_events (provider_event_id);
