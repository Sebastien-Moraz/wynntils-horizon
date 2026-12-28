# Backlog des tâches — Wynntils Horizon

Liste actionnable des tâches par phase. Chaque tâche est conçue pour être prise en charge de façon autonome dans une session T3.

---

## Phase 0 — Validation terrain Wynncraft

- [ ] **P0-1 — Test de connexion Horizon 26.4.1 sur `play.wynncraft.com`**
  - Lancer Horizon avec le `.hmod` Phase 1 installé et rejoindre `play.wynncraft.com`.
  - Vérifier protocole 779, chargement du resource pack serveur, rendu des glyphes PUA et des menus coffres.
- [x] **P0-2 — Commande de capture debug `/wynn dump`**
  - Implémenté `/wynn dump` (client-only) dans `src/core/dump.rs` et `src/features/dump.rs` : écrit dans le dossier temporaire les textes bruts + littéraux Rust `\u{XXXX}` + codepoints hex de l'actionbar, des titres, du scoreboard sidebar, du tab list, des boss bars et de l'item tenu en main.
  - Les fixtures de régression réelles seront ajoutées en **P0-3** dès réception des captures en jeu.
- [ ] **P0-3 — Calibration des parseurs Phase 1 sur captures réelles**
  - Ajuster `src/core/actionbar.rs`, `src/core/sidebar.rs` et `src/core/tab_list.rs` selon les formats réels observés sur Wynncraft (notamment `Territory`/`Area`, `Event`, `Class`/`Level` et états lobby vs en jeu).

---

## Phase 1 — Socle & MVP HUD ✅

- [x] **P1-1 — Mettre à jour `cargo-horizon-mod` (26.4.1) et initialiser le projet natif**
- [x] **P1-2 — Implémenter `src/core/` pur Rust** (`text_strip`, `wynn_detect`, `actionbar`, `sidebar`, `tab_list`, `state`) + 42 tests unitaires
- [x] **P1-3 — Implémenter `src/features/`** (`sync`, `hud`, `commands`) et câbler `src/lib.rs`
- [x] **P1-4 — Vérifier `cargo test`, `clippy -D warnings`, `fmt`, `cargo horizon-mod build` et rendu en jeu (mode démo)**
- [x] **P1-5 — Documenter l'architecture, la roadmap, les tâches, `AGENTS.md` et indexer avec `graphify`**

---

## Phase 2 — Items, Tooltips, Conteneurs & Macros de sorts

- [ ] **P2-1 — Persistance de configuration (`wynntils_horizon.toml`)**
  - Sauvegarder/charger les réglages HUD (activé, position, échelle), préférences d'overlays et slots verrouillés.
  - Décider si on reste sans dépendance externe (parseur TOML minimal) ou si on ajoute `serde`/`toml` via `horizon-launcher native-lock .`.
- [ ] **P2-2 — Parseur de lore d'items Wynncraft (`src/core/items/`)**
  - Modéliser `WynnItem` (Gear, Weapon, Accessory, Ingredient, Powder, Tome, Charm, Crafted, Unidentified).
  - Parser rareté, niveau requis, classe requise, stats identifiées, poudres, durabilité/uses, rerolls (`[3]`).
  - Couvrir par une batterie de tests unitaires sur de vraies captures d'items.
- [ ] **P2-3 — Client API Wynncraft v3 & cache local (`src/models/api_cache.rs`)**
  - Télécharger en tâche de fond `/v3/item/database` (et gérer le cache disque + TTL/ETag).
  - Calculer les pourcentages de roll par stat (`(val - min) / (max - min)`) et le score global d'un item identifié.
- [ ] **P2-4 — Enrichissement des tooltips (`item_tooltip`)**
  - Injecter le `%` global sur le nom de l'item, les `%` et bornes `[min - max]` sur chaque ligne d'identification, avec code couleur par qualité (Mythic/Perfect/Good/Poor).
- [ ] **P2-5 — Surlignage de rareté & badges dans les conteneurs**
  - Utiliser `screen_render_background` / `item_icon_draw` pour dessiner le halo/fond coloré par rareté sur chaque slot (inventaire, banque, coffres, Trade Market) + petits badges (tier de poudre, non-identifié).
- [ ] **P2-6 — Verrouillage de slots (Item Lock)**
  - Raccourci pour verrouiller/déverrouiller un slot d'inventaire ; empêcher le drop et les clics destructifs sur un slot verrouillé (`container_click`, `key_mapping_pre`).
- [ ] **P2-7 — Recherche dans les conteneurs (Banque / Coffres)**
  - Ajouter un champ/filtre de recherche dans les écrans conteneurs (`screen_widgets`, `screen_char_typed_pre`) mettant en évidence les slots correspondants (nom, rareté, stat).
- [ ] **P2-8 — Macros de sorts (`src/features/spell_cast.rs`)**
  - Raccourcis pour les 4 sorts, gestion de la séquence inversée Archer (`L-R-L` vs `R-L-R`), exécution via `ClientHost::click_mapping` avec file cadencée par ticks.
- [ ] **P2-9 — Masquage optionnel du HUD vanilla (`gui_layer_pre`)**
  - Option pour masquer les barres vanilla (vie, faim, XP) sur Wynncraft quand le HUD Wynntils est actif.

---

## Phase 3 — Monde 3D, Waypoints, Minimap & Carte interactive

- [ ] **P3-1 — Modèle de Waypoints & POI (`src/models/waypoints.rs`)**
  - Waypoints personnalisés (persistés en config), waypoint de quête suivie, waypoint de mort, commandes `/wynn wp add|remove|list`.
- [ ] **P3-2 — Rendu 3D des waypoints & beacons (`render_level_stage`)**
  - Utiliser `WorldDrawContext` (beacons, texte 3D avec distance, lignes) avec gestion `WorldDepth`.
- [ ] **P3-3 — Intégration Minimap Horizon (`minimap_markers`)**
  - Exposer les waypoints et POI proches au hook `minimap_markers`.
- [ ] **P3-4 — Chargeur & cache de tuiles de carte + `DynamicTexture`**
  - Téléchargement asynchrone des tuiles de la carte Wynncraft, décodage RGBA en thread de fond, upload GPU via `create_dynamic_texture_with` (Linear + ClampToEdge) et gestion stricte du budget texture (`dynamic_texture_budget()`).
- [ ] **P3-5 — Écran Carte interactive (`screen_opening`)**
  - Écran plein écran zoom/pan à la souris (et manette via `screen_action_pre`), affichage joueur, POI, territoires, recherche et création de waypoint au clic.
- [ ] **P3-6 — Chemins de Lootrun 3D**
  - Format de fichier de chemin, tracé 3D en monde (`WorldDrawContext`), mise en évidence des coffres.

---

## Phase 4 — Trackers endgame, Chat & Trade Market

- [ ] **P4-1 — Chat avancé & onglets (`client_chat_received`)**
  - Catégorisation (Général, Guilde, Party, Whispers, Système/Loot), filtres anti-spam, timestamps.
- [ ] **P4-2 — Tracker de Buffs & Cooldowns**
  - Détection des buffs actifs et timers sur le HUD.
- [ ] **P4-3 — Tracker Lootrun & Raid**
  - Suivi des défis, boons/curses, temps restant, salles de raid et objectifs.
- [ ] **P4-4 — Helpers Trade Market**
  - Filtres rapides, mise en évidence des offres et suivi des ventes.

---

## Phase 5 — Finitions, Éditeur d'overlays & Distribution

- [ ] **P5-1 — Éditeur visuel d'overlays HUD**
  - Déplacement drag-and-drop, redimensionnement, ancrage et activation par widget.
- [ ] **P5-2 — Profils de configuration par personnage/classe**
- [ ] **P5-3 — CI GitHub Actions** (`cargo test`, `clippy`, `fmt`, vérification build `.hmod`)
- [ ] **P5-4 — Intégrations externes optionnelles** (WebSocket guilde/communauté via `websocket_open`)
