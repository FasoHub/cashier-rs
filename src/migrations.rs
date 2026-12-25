//! Versioned, reversible SQL migrations for `subscriptions`, `subscription_items`,
//! and `cashier_webhook_events`.

/// Supported SQL dialects for Cashier migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlDialect {
    /// PostgreSQL (`BIGSERIAL`, `TIMESTAMPTZ`).
    Postgres,
    /// MySQL 8+ / MariaDB (`InnoDB`, `utf8mb4`).
    MySql,
    /// SQLite 3 (`INTEGER PRIMARY KEY AUTOINCREMENT`).
    Sqlite,
}

/// Returns the versioned UP SQL migration creating Cashier tables and indexes.
#[must_use]
pub const fn migration_up(dialect: SqlDialect) -> &'static str {
    match dialect {
        SqlDialect::Postgres => {
            include_str!("../migrations/postgres/0001_create_cashier_tables.up.sql")
        }
        SqlDialect::MySql => {
            include_str!("../migrations/mysql/0001_create_cashier_tables.up.sql")
        }
        SqlDialect::Sqlite => {
            include_str!("../migrations/sqlite/0001_create_cashier_tables.up.sql")
        }
    }
}

/// Returns the reversible DOWN SQL migration dropping Cashier tables.
#[must_use]
pub const fn migration_down(dialect: SqlDialect) -> &'static str {
    match dialect {
        SqlDialect::Postgres => {
            include_str!("../migrations/postgres/0001_create_cashier_tables.down.sql")
        }
        SqlDialect::MySql => {
            include_str!("../migrations/mysql/0001_create_cashier_tables.down.sql")
        }
        SqlDialect::Sqlite => {
            include_str!("../migrations/sqlite/0001_create_cashier_tables.down.sql")
        }
    }
}
