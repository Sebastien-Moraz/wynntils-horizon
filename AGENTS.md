# Wynntils Horizon — Agent Guide

Mod client natif en Rust pour jouer à [Wynncraft](https://wynncraft.com) sur **Horizon** (Minecraft: Java Edition 26.4.1, protocole 779). Inspiré de Wynntils, réécrit proprement en Rust sur l'API publique `mod_api`.

## Règles projet

- **100 % `mod_api` uniquement** : pas de `[[native.mixin]]`, pas de `horizon-internals`, pas de `build.rs` (`E_NATIVE_BUILD_SCRIPT`).
- **Sécurité & compilation native Horizon** :
  - Garder `#![deny(unsafe_code)]` à la racine (jamais `#![forbid(unsafe_code)]`, refusé par le wrapper du launcher).
  - Toute future dépendance crates.io doit être verrouillée dans `Cargo.lock` via `horizon-launcher native-lock .`. Ne jamais mélanger des types du SDK Horizon avec une copie registry du même crate (ex. `serde`).
  - `side = "client"` et `capabilities = ["registries"]` dans `horizon-mod.toml` (seule valeur acceptée par le manifest 0.2).
- **Architecture en couches** :
  - `src/core/` reste **pur Rust sans dépendance `mod_api`** (parseurs, modèles de données, calculs, état), testé unitairement avec de vraies captures Wynncraft.
  - `src/features/` contient des adaptateurs minces branchés sur `mod_api`.
  - `src/lib.rs` câble uniquement `#[mod_api::horizon_mod] impl Hooks for WynntilsMod`.
- **Mod passif par défaut** : ne jamais envoyer de paquets non sollicités ou d'actions automatisées contraires aux règles de Wynncraft. Les macros de sorts (Phase 2) passent exclusivement par `click_mapping` / `set_mapping_down` (mêmes paquets que le client vanilla).
- **Performance** : les hooks de rendu (`gui_layer_draw`, `render_level_stage`, `item_icon_draw`) tournent chaque frame — limiter les allocations et lire les états lents par intervalle de ticks dans `sync.rs`.

## Commandes build & test

Sur un clone neuf (notamment sur `SRV`), lancer **`cargo horizon-mod build` avant `cargo test`** pour télécharger le SDK dans `.horizon/sdk/` :

```sh
cargo horizon-mod build                           # produit target/horizon-mod/wynntils_horizon.hmod
cargo test                                        # tests unitaires core + features
cargo clippy --all-targets -- -D warnings         # lint strict
cargo fmt --check                                 # formatage
cargo horizon-mod run -- --resources /path/to/26.4.1  # test en jeu
```

Si `cargo horizon-mod` signale une erreur d'asset SDK (`calls.json`), réinstaller la version à jour depuis le dépôt Horizon :
```sh
cargo install --locked --path /home/seb/Master/horizon/crates/cargo-horizon-mod
```

## Graphify

Ce dépôt est indexé avec `graphify` (`graphify-out/graph.json`).
- Avant d'explorer à l'aveugle : `graphify query "<question>"`.
- Après des modifications de code : `graphify update .`.

## Documentation & suivi

- [README.md](README.md) : présentation rapide et commandes.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) : architecture actuelle et cible, correspondance Wynntils ↔ hooks Horizon.
- [docs/ROADMAP.md](docs/ROADMAP.md) : feuille de route complète (Phases 0 à 5), risques et critères de fin.
- [docs/TASKS.md](docs/TASKS.md) : backlog détaillé par tâche (`P0-*` à `P5-*`) avec cases à cocher.
