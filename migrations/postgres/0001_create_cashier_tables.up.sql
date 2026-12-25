CREATE TABLE IF NOT EXISTS subscriptions (
    id              BIGSERIAL PRIMARY KEY,
    billable_type   VARCHAR(255) NOT NULL,
    billable_id     VARCHAR(64)  NOT NULL,
    type            VARCHAR(100) NOT NULL DEFAULT 'default',
    provider_id     VARCHAR(255) NOT NULL,
    status          VARCHAR(50)  NOT NULL,
    price_id        VARCHAR(255) NULL,
    quantity        BIGINT       NOT NULL DEFAULT 1,
    trial_ends_at   TIMESTAMPTZ  NULL,
    ends_at         TIMESTAMPTZ  NULL,
    created_at      TIMESTAMPTZ  NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      TIMESTAMPTZ  NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_sub_provider_unique
    ON subscriptions (provider_id);

CREATE INDEX IF NOT EXISTS idx_sub_billable
    ON subscriptions (billable_type, billable_id, type, status);

CREATE TABLE IF NOT EXISTS subscription_items (
    id              BIGSERIAL PRIMARY KEY,
    subscription_id BIGINT       NOT NULL REFERENCES subscriptions (id) ON DELETE CASCADE,
    provider_id     VARCHAR(255) NOT NULL,
    price_id        VARCHAR(255) NOT NULL,
    quantity        BIGINT       NOT NULL DEFAULT 1,
    created_at      TIMESTAMPTZ  NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      TIMESTAMPTZ  NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_sub_items_provider_unique
    ON subscription_items (provider_id);

CREATE INDEX IF NOT EXISTS idx_sub_items_sub_id
    ON subscription_items (subscription_id);

CREATE TABLE IF NOT EXISTS cashier_webhook_events (
    id                BIGSERIAL PRIMARY KEY,
    provider_event_id VARCHAR(255) NOT NULL,
    event_type        VARCHAR(128) NOT NULL,
    processed_at      TIMESTAMPTZ  NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_webhook_event_unique
    ON cashier_webhook_events (provider_event_id);
