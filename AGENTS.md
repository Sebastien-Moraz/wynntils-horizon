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

## Référence Wynntils Java (Artemis)

Le dépôt officiel **Wynntils/Wynntils** est cloné en lecture seule dans `/home/dev/wynntils-java-ref` et entièrement documenté dans `docs/wynntils-ref/` :
- [docs/wynntils-ref/01-core-handlers-mc.md](docs/wynntils-ref/01-core-handlers-mc.md) : architecture `core/`, 11 `handlers/`, décodage PUA/fonts/spacers (`U+D0000±n`), `mc/mixin/`.
- [docs/wynntils-ref/02-models-services.md](docs/wynntils-ref/02-models-services.md) : `models/`, `services/` (`itemfilter`, `itemweight`, `mapdata`), formules de rolls (`30–130%` / `70–130%`), APIs externes.
- [docs/wynntils-ref/03-features-overlays-screens.md](docs/wynntils-ref/03-features-overlays-screens.md) : `features/`, `overlays/` (grille 3×3), `screens/` (recherche conteneur, Trade Market, carte).
- [docs/wynntils-ref/04-gemini-second-opinion.md](docs/wynntils-ref/04-gemini-second-opinion.md) : analyse d'écart Java ↔ Rust et ordre de refonte recommandé.

**Invariants Wynntils à respecter lors du développement :**
- **Préserver le style (`StyledText`)** : ne pas réduire `mod_api::Text` en `.plain()` avant le parsing — Wynncraft 2.1+ réutilise les mêmes codepoints PUA entre polices (`font`) et sépare le lore (`tooltip/divider`) ou les menus/canaux par couleur, police et spacers (`U+D0000±n`).
- **Ne pas re-parser les items chaque frame** : passer par un cache (`ItemCache`) plutôt que re-parser le lore dans `item_icon_draw` / `item_tooltip`.
- **Conteneurs typés (`ContainerKind`)** : identifier Banque, CharacterBank, BlockBank, Bookshelf, MiscBucket, TradeMarket, LootChest, etc. via le titre stylé + slots, et brancher la recherche typée (`clé:valeur`, `sort:`) sur `&WynnItem`.
- **Données externes** : l'utilisateur autorise explicitement le CDN public de Wynntils (`cdn.wynntils.com/static/...`) et les caches publics d'Athena (`athena.wynntils.com/cache/get/...`), avec repli hors ligne sans erreur (copie disque, sinon données intégrées) et réponses limitées à 8 MiB par `http_get_with_limit`. Les autres services privés Wynntils (Hades, API Athena authentifiée) restent exclus sans accord ; les données officielles viennent de l'API publique Wynncraft v3.

## Documentation & suivi

- [README.md](README.md) : présentation rapide et commandes.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) : architecture actuelle et cible, correspondance Wynntils ↔ hooks Horizon.
- [docs/ROADMAP.md](docs/ROADMAP.md) : feuille de route complète (Phases 0 à 5), risques et critères de fin.
- [docs/TASKS.md](docs/TASKS.md) : backlog détaillé par tâche (`P0-*` à `P5-*`) avec cases à cocher.
