# Wynntils Horizon

Un mod client natif (Rust) pour jouer à [Wynncraft](https://wynncraft.com) avec **Horizon** (Minecraft: Java Edition 26.4.1, protocole 779).
Inspiré de Wynntils, réécrit de zéro en Rust sur l'API publique `mod_api` (sans mixins), sans lien avec l'équipe de Wynntils.

*A native Rust client mod for playing Wynncraft on Horizon (Minecraft 26.4.1). Inspired by Wynntils, written from scratch on `mod_api` (no mixins), not affiliated with it.*

## État actuel (Phase 1 terminée)

- **Panneau HUD** en haut à gauche : vie, mana, sort en cours (`R-L-?`), monde (`WCxx`) et quête suivie.
- **Détection automatique** : actif uniquement sur `wynncraft.com`, `.net` et `.org` (ou en mode démo). Le mod n'envoie rien au serveur.
- **Décodage PUA** : lit les glyphes Private Use Area de Wynncraft pour la vie, la mana et les clics de sorts.
- **42 tests unitaires** sur les parseurs `src/core/`, le rendu HUD et les commandes.

| Commande / Command | Effet / Effect |
| --- | --- |
| `/wynn status` | Affiche l'état lu par le mod / shows what the mod has read |
| `/wynn hud toggle` | Affiche ou cache le panneau / shows or hides the panel |
| `/wynn demo on`, `/wynn demo off` | Valeurs d'exemple hors de Wynncraft / sample values away from Wynncraft |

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
