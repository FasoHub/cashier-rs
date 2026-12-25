# FasoHub Cashier for Laravel Rust (`fasohub-cashier`)

> Facturation récurrente, abonnements, factures et webhooks signés pour **Laravel Rust** — port idiomatique, `#![forbid(unsafe_code)]`, de `laravel/cashier`.

[![Priorité](https://img.shields.io/badge/priorit%C3%A9-P0-blue)](https://github.com/FasoHub/ecosystem)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-green.svg)](LICENSE)

## Fonctionnalités

- **Cycle de vie complet des abonnements** : `subscribe`, `swap`, `cancel` (période de grâce ou immédiat), `resume`, `subscribed`, `require_subscribed` et états Laravel Cashier (`valid`, `active`, `on_trial`, `on_grace_period`, `ended`, `recurring`, `past_due`, `has_price`).
- **Montants strictement entiers** (`i64` en plus petite unité monétaire — jamais de flottants).
- **Webhooks sécurisés** : vérification HMAC-SHA256 compatible `Stripe-Signature` en temps constant (`hmac` + `sha2` + `subtle`), protection anti-replay (5 min par défaut), idempotence atomique et synchronisation locale.
- **Traits extensibles** : `BillingProvider` (`MockProvider` inclus), `BillingStore` (`MemoryStore` thread-safe inclus) et **migrations SQL réversibles embarquées** (PostgreSQL, MySQL, SQLite).

- Dépôt Go frère : [`FasoHub/cashier-go`](https://github.com/FasoHub/cashier-go)
- Roadmap globale : [`FasoHub/ecosystem`](https://github.com/FasoHub/ecosystem)
- Suivi de parité : [`docs/parity.md`](docs/parity.md)

## Installation

```bash
cargo add fasohub-cashier
```

## Exemple rapide

```rust
use fasohub_cashier::{
    Billable, CashierManager, ManagerConfig, MemoryStore, MockProvider, SubscribeOptions,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mgr = CashierManager::new(
        MemoryStore::new(),
        MockProvider::new(),
        ManagerConfig::default().with_webhook_secret(std::env::var("STRIPE_WEBHOOK_SECRET").unwrap_or_default()),
    );

    let user = Billable::new("User", "42");
    let sub = mgr.subscribe(
        &user,
        "price_pro",
        SubscribeOptions::default().with_trial_days(14),
    )?;
    println!("Subscribed: {} ({:?})", sub.provider_id, sub.status);
    Ok(())
}
```

## Développement local

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## Licence

Distribué sous licence [MIT](LICENSE).
