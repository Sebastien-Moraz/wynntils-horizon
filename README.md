# Wynntils Horizon

Un mod client natif (Rust) pour jouer à [Wynncraft](https://wynncraft.com) avec **Horizon** (Minecraft: Java Edition 26.4.1, protocole 779).
Inspiré de Wynntils, réécrit de zéro en Rust sur l'API publique `mod_api` (sans mixins), sans lien avec l'équipe de Wynntils.

*A native Rust client mod for playing Wynncraft on Horizon (Minecraft 26.4.1). Inspired by Wynntils, written from scratch on `mod_api` (no mixins), not affiliated with it.*

## État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

- **Panneau HUD** : vie, mana, sort en cours (`R-L-?`), monde (`WCxx`), quête suivie, trackers Lootrun/Raid et masquage optionnel des barres vanilla.
- **Items & API Wynncraft v3** : parseur de lore (formats classique & glyphes), sync & cache disque 24h de `/v3/item/database`, enrichissement tooltips (`%` de roll, bornes `[min..max]`, étoiles), surlignage rareté & badges, verrouillage de slots, recherche dans les conteneurs.
- **Macros de sorts** : Pavé numérique 1–4 / F6–F9 (compatibles AZERTY/QWERTY), séquences inversées Archer, exécution passive via `click_mapping`.
- **Navigation 3D & Minimap** : waypoints persistés, POIs des villes de Wynncraft, beacons + labels 3D (`WorldDrawContext`), marqueurs minimap (`minimap_markers`) et chemins Lootrun 3D.
- **Chat** : catégorisation des canaux et déduplication anti-spam avec timestamps.
- **Configuration persistée** : `wynntils_horizon.toml` sans dépendance externe (`0` crate tiers).
- **214 tests unitaires** couvrant tous les parseurs `src/core/` et adaptateurs `src/features/`.

| Commande / Command | Effet / Effect |
| --- | --- |
| `/wynn status` | Affiche l'état lu par le mod |
| `/wynn dump` | Exporte une capture brute + hex codepoints pour debug/calibration |
| `/wynn hud toggle` | Affiche ou cache le panneau HUD |
| `/wynn hud vanilla on\|off` | Affiche ou masque les barres vanilla sur Wynncraft |
| `/wynn demo on\|off` | Valeurs d'exemple hors de Wynncraft |
| `/wynn lock` | Verrouille / déverrouille le slot hotbar sélectionné |
| `/wynn search <query>` / `clear` | Filtre et surligne les items dans les conteneurs (`@mythic`, texte...) |
| `/wynn api refresh` | Recharge la base d'items API Wynncraft v3 |
| `/wynn spells on\|off` | Active / désactive les macros de sorts (Numpad 1–4 / F6–F9) |
| `/wynn wp add\|remove\|list` | Gère les waypoints 3D & minimap |
| `/wynn wp pois on\|off` | Affiche / masque les villes principales de Wynncraft |

## Documentation & Planification

- [AGENTS.md](AGENTS.md) — Règles projet, contraintes du build natif Horizon, commandes et workflow `graphify`.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Architecture actuelle/cible et correspondance Wynntils ↔ hooks Horizon (`mod_api`).
- [docs/ROADMAP.md](docs/ROADMAP.md) — Feuille de route complète (Phases 0 à 5).
- [docs/TASKS.md](docs/TASKS.md) — Backlog détaillé des tâches (`P0-*` à `P5-*`).

## Compiler et lancer / Build and run

`cargo-horizon-mod` s'installe depuis un dépôt Horizon à jour :

```sh
cargo install --locked --path /path/to/horizon/crates/cargo-horizon-mod
```

Puis, dans ce dossier :

```sh
cargo horizon-mod build   # télécharge le SDK (.horizon/sdk/) et produit target/horizon-mod/wynntils_horizon.hmod
cargo test                # lance les tests unitaires
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo horizon-mod run -- --resources /path/to/resources
```

> **Note sur un clone neuf** : lancez toujours `cargo horizon-mod build` avant `cargo test` afin de récupérer le SDK dans `.horizon/sdk/`.

Pour l'installer dans une instance Horizon : copiez `target/horizon-mod/wynntils_horizon.hmod` dans `horizon-native-mods/` (à côté de `options.txt`), ajoutez `mod.wynntils_horizon:true` à `horizon-mods.txt`, et lancez le jeu depuis le launcher.
