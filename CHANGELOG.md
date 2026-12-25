# Changelog

Toutes les modifications notables de `cashier-rs` sont documentées dans ce fichier.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et ce projet adhère au [Semantic Versioning](https://semver.org/lang/fr/).

## [0.1.0] - 2026-12-25

### Added
- Modèle complet `#![forbid(unsafe_code)]` : `Billable`, `Subscription`, `SubscriptionItem`, `Money` (entiers `i64`), `Invoice`, `CheckoutSession`, `BillingPortalSession`.
- Cycle de vie complet (`subscribe`, `swap`, `cancel`, `resume`, `subscribed`, `require_subscribed`) et parité d’états Laravel Cashier.
- Vérification HMAC-SHA256 `Stripe-Signature` en temps constant, protection anti-replay, idempotence atomique et synchronisation locale.
- Traits `BillingProvider` (`MockProvider`), `BillingStore` (`MemoryStore`) et migrations SQL réversibles embarquées (PostgreSQL, MySQL, SQLite).
- Suite complète de tests d’intégration et de concurrence multi-thread.
