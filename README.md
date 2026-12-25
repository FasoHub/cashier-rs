# FasoHub Cashier for Laravel Rust (`fasohub-cashier`)

> Facturation, abonnements récurrents et gestion de paiements pour Laravel Rust — port idiomatique de `laravel/cashier`.

[![Priorité](https://img.shields.io/badge/priorit%C3%A9-P0-blue)](https://github.com/FasoHub/ecosystem)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-green.svg)](LICENSE)

## À propos

`fasohub-cashier` fait partie de l’écosystème [FasoHub](https://github.com/FasoHub/ecosystem). Il porte les fonctionnalités de `laravel/cashier` vers **Laravel Rust**.

- Dépôt Go frère : [`FasoHub/cashier-go`](https://github.com/FasoHub/cashier-go)
- Roadmap globale : [`FasoHub/ecosystem`](https://github.com/FasoHub/ecosystem)
- Suivi de parité : [`docs/parity.md`](docs/parity.md)

## Installation

```bash
cargo add fasohub-cashier
```

## Compatibilité

| `fasohub-cashier` | Laravel Rust | Référence Laravel PHP |
|---|---|---|
| `0.1.x` (en préparation) | `0.4.x` | `11.x`, `12.x` (`laravel/cashier`) |

## Développement local

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## Contribuer & Sécurité

Consulte [CONTRIBUTING.md](CONTRIBUTING.md) et [SECURITY.md](SECURITY.md).

## Licence

Distribué sous licence [MIT](LICENSE).
