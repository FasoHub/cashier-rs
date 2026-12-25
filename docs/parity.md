# Parité fonctionnelle — Cashier (Rust)

Référence Laravel PHP : `laravel/cashier`

| Fonctionnalité | Statut | Notes d’implémentation |
|---|---|---|
| Gestion des clients (`Billable` + `BillingProvider::create_customer`) | Implémenté | `#![forbid(unsafe_code)]`, résolution automatique du customer ID |
| Abonnements (`subscribe`, `swap`, `cancel`, `resume`, grace period) | Implémenté | Parité états : `valid`, `active`, `on_trial`, `on_grace_period`, `ended`, `recurring`, `past_due` |
| Paiements ponctuels et Checkout Sessions | Implémenté | `CashierManager::checkout` & `CheckoutSession` |
| Vérification stricte des signatures de webhooks | Implémenté | HMAC-SHA256 temps constant (`hmac`/`sha2`/`subtle`), anti-replay, idempotence atomique |
| Factures, reçus et portail client | Implémenté | `invoices` (montants entiers `i64`) & `billing_portal` |
| Coupons, promotions et périodes d’essai | Implémenté | `with_coupon`, `with_trial_days`, `with_quantity` |
| Persistance (`BillingStore` trait) & migrations réversibles | Implémenté | `MemoryStore` + migrations `up`/`down` embarquées (Postgres, MySQL, SQLite) |
| Adaptateurs HTTP Stripe / Axum / SQLx (feature flags) | Planifié (`0.2.0`) | Client Stripe natif + `SqlxBillingStore` async |

> Ce tableau est mis à jour à chaque pull request ajoutant ou modifiant une fonctionnalité.
