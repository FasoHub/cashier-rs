CREATE TABLE IF NOT EXISTS subscriptions (
    id              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    billable_type   VARCHAR(255)    NOT NULL,
    billable_id     VARCHAR(64)     NOT NULL,
    type            VARCHAR(100)    NOT NULL DEFAULT 'default',
    provider_id     VARCHAR(255)    NOT NULL,
    status          VARCHAR(50)     NOT NULL,
    price_id        VARCHAR(255)    NULL,
    quantity        BIGINT          NOT NULL DEFAULT 1,
    trial_ends_at   TIMESTAMP       NULL,
    ends_at         TIMESTAMP       NULL,
    created_at      TIMESTAMP       NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      TIMESTAMP       NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY idx_sub_provider_unique (provider_id),
    KEY idx_sub_billable (billable_type, billable_id, type, status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS subscription_items (
    id              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subscription_id BIGINT UNSIGNED NOT NULL,
    provider_id     VARCHAR(255)    NOT NULL,
    price_id        VARCHAR(255)    NOT NULL,
    quantity        BIGINT          NOT NULL DEFAULT 1,
    created_at      TIMESTAMP       NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      TIMESTAMP       NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY idx_sub_items_provider_unique (provider_id),
    KEY idx_sub_items_sub_id (subscription_id),
    CONSTRAINT fk_sub_items_subscription
        FOREIGN KEY (subscription_id) REFERENCES subscriptions (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS cashier_webhook_events (
    id                BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    provider_event_id VARCHAR(255)    NOT NULL,
    event_type        VARCHAR(128)    NOT NULL,
    processed_at      TIMESTAMP       NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY idx_webhook_event_unique (provider_event_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
