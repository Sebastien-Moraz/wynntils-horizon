# Backlog des tâches — Wynntils Horizon

Liste actionnable des tâches par phase. Chaque tâche est conçue pour être prise en charge de façon autonome dans une session T3.

---

## Phase 0 — Validation terrain Wynncraft

- [x] **P0-1 — Test de connexion Horizon 26.4.1 sur `play.wynncraft.com`**
  - Validé en live sur `play.wynncraft.net` (monde `EU7`) : détection, API v3 (6 813 items), HUD temps réel, tooltips avec `%` de rolls et tab list fonctionnels.
- [x] **P0-2 — Commande de capture debug `/wynn dump`**
  - Implémenté `/wynn dump` (client-only) dans `src/core/dump.rs` et `src/features/dump.rs` : écrit dans le dossier temporaire les textes bruts + littéraux Rust `\u{XXXX}` + codepoints hex de l'actionbar, des titres, du scoreboard sidebar, du tab list, des boss bars et de l'item tenu en main.
- [x] **P0-3 — Calibration des parseurs Phase 1 sur captures réelles**
  - Fixture live anonymisée ajoutée dans `tests/fixtures/wynncraft_dump_2026_12_29.txt` ; décodage des coordonnées PUA de l'actionbar et tests de régression sur actionbar, sidebar, items, rolls et préfixes PUA de chat.

---

## Phase 1 — Socle & MVP HUD ✅

- [x] **P1-1 — Mettre à jour `cargo-horizon-mod` (26.4.1) et initialiser le projet natif**
- [x] **P1-2 — Implémenter `src/core/` pur Rust** (`text_strip`, `wynn_detect`, `actionbar`, `sidebar`, `tab_list`, `state`) + 42 tests unitaires
- [x] **P1-3 — Implémenter `src/features/`** (`sync`, `hud`, `commands`) et câbler `src/lib.rs`
- [x] **P1-4 — Vérifier `cargo test`, `clippy -D warnings`, `fmt`, `cargo horizon-mod build` et rendu en jeu (mode démo)**
- [x] **P1-5 — Documenter l'architecture, la roadmap, les tâches, `AGENTS.md` et indexer avec `graphify`**

---

## Phase 2 — Items, Tooltips, Conteneurs & Macros de sorts ✅ (Socle implémenté)

- [x] **P2-1 — Persistance de configuration (`wynntils_horizon.toml`)**
  - Parseur/sérialiseur TOML pur Rust sans dépendance externe (`src/core/config.rs`) + stockage disque (`src/features/config_store.rs` dans `$XDG_CONFIG_HOME/wynntils_horizon/wynntils_horizon.toml`).
- [x] **P2-2 — Parseur de lore d'items Wynncraft (`src/core/items.rs`)**
  - Modélise `WynnItem`, `Rarity`, `ItemKind` (Weapon, Armour, Accessory, Ingredient, Powder, Tome, Charm, Crafted, EmeraldPouch, Unidentified), stats identifiées, poudres, rerolls, formats classique et moderne (glyphes).
- [x] **P2-3 — Client API Wynncraft v3 & cache local (`src/core/json.rs`, `src/core/rolls.rs`, `src/features/api_sync.rs`)**
  - Téléchargement asynchrone via `ClientHost::http_get_with_limit` (`[native] http = true`) + cache disque 24h (`items_cache.json`), validé sur la base live (6 813 items), calcul des % de roll et étoiles.
- [x] **P2-4 — Enrichissement des tooltips (`src/features/tooltips.rs` / `item_tooltip`)**
  - Injecte le `%` global sur le nom et `[min..max] (XX.X%)` + étoiles colorées par qualité sur chaque ligne de stat.
- [x] **P2-5 — Surlignage de rareté & badges dans les conteneurs (`src/features/containers.rs` / `item_icon_draw`)**
  - Halo/bordure par rareté + badges (non-identifié `?`, tier poudre/pouch, slot verrouillé).
- [x] **P2-6 — Verrouillage de slots (Item Lock)**
  - Commande `/wynn lock` persistée en config + blocage du drop via `key_mapping_pre` (`key.drop`).
- [x] **P2-7 — Recherche dans les conteneurs (`src/core/search.rs`, `src/features/containers.rs`)**
  - Barre de recherche interactive intégrée aux coffres/inventaires (`Ctrl+F`, clic, bouton `×`, requête conservée entre pages de banque) + commandes `/wynn search <query>` / `/wynn search clear`, avec surbrillance/assombrissement et badges dessinés au-dessus des icônes (`screen_render_foreground`).
- [x] **P2-8 — Macros de sorts (`src/core/spell_cast.rs`, `src/features/spell_cast.rs`)**
  - Raccourcis Pavé numérique 1-4 / F6-F9 (compatibles AZERTY & QWERTY), séquence inversée Archer, file cadencée par ticks via `ClientHost::click_mapping`, `/wynn spells on|off`.
- [x] **P2-9 — Masquage optionnel du HUD vanilla (`gui_layer_pre`)**
  - Commande `/wynn hud vanilla on|off` masquant vie, faim, armure et XP vanilla sur Wynncraft quand le HUD Wynntils est actif.

---

## Phase 3 — Monde 3D, Waypoints, Minimap & Carte interactive

- [x] **P3-1 — Modèle de Waypoints & POI (`src/core/waypoints.rs`)**
  - Waypoints personnalisés persistés, quête, mort, POIs intégrés des grandes villes de Wynncraft, commandes `/wynn wp add|remove|list|pois on|off`.
- [x] **P3-2 — Rendu 3D des waypoints & beacons (`src/features/world_render.rs` / `render_level_stage`)**
  - Rendu `WorldBeam` + `WorldText` avec distance formatée et `WorldDepth`.
- [x] **P3-3 — Intégration Minimap Horizon (`minimap_markers`)**
  - Exposition des waypoints et POIs actifs sur la minimap Horizon.
- [x] **P3-4 — Chargeur & cache de tuiles de carte + `DynamicTexture`**
  - Téléchargement asynchrone des tuiles de la carte Wynncraft, décodage RGBA en thread de fond, upload GPU via `create_dynamic_texture_with` (Linear + ClampToEdge) et gestion stricte du budget texture (`dynamic_texture_budget()`).
  - `src/core/png_decode.rs` + `src/features/map_tile_loader.rs` : tuiles du rendu officiel `map.wynncraft.com` (cache disque `map_tiles/`), dessinées en fond de `/wynn map` et libérées à la fermeture. Pas encore validé en jeu.
- [x] **P3-5 — Écran Carte interactive (`screen_opening`)**
  - Écran plein écran zoom/pan à la souris (et manette via `screen_action_pre`), affichage joueur, POI, territoires, recherche et création de waypoint au clic.
  - Fait : `/wynn map` et touche `M` (zoom/pan, joueur, POI, waypoint au clic droit), recherche par nom ou `x, z`, territoires chargés depuis l'API publique (`src/features/territory_sync.rs`, `/wynn territory [refresh]`).
  - Manette (`src/features/gamepad_nav.rs`, `screen_action_pre`) : carte (déplacement, zoom, waypoint sous le réticule), éditeur de HUD, guide des objets et menu. Pas encore validé en jeu.
- [x] **P3-6 — Chemins de Lootrun 3D (`src/core/lootrun.rs`, `src/features/world_render.rs`)**
  - Format texte import/export, modèle de parcours + coffres, rendu `WorldLine` + balises de coffres en 3D.
  - Enregistreur en direct (`src/features/lootrun_manager.rs`) : `/wynn lootrun status|start|stop|save|load|list|clear|chest|delete`, parcours dans `lootruns/*.txt`. Pas encore validé en jeu.
- [x] **P3-7 — Boussole de quête & découvertes (`src/features/quest_compass.rs`)**
  - Waypoint automatique de l'objectif suivi, ligne de boussole sur le HUD (quête, sinon waypoint personnel le plus proche), découvertes lues dans le chat et les titres (`discoveries.toml`), `/wynn quests`, `/wynn discoveries`. Pas encore validé en jeu.

---

## Phase 4 — Trackers endgame, Chat & Trade Market

- [x] **P4-1 — Chat avancé & anti-spam (`src/core/chat.rs`, `src/features/chat_filter.rs`, `client_chat_received`)**
  - Catégorisation (Général, Guilde, Party, Whispers, Loot, Combat, Système), déduplication anti-spam avec compteur `[xN]` et timestamps.
- [x] **P4-2 — Tracker de Buffs & Cooldowns (`src/core/trackers.rs`)**
  - Modèle `BuffTracker` + parseur de buffs actifs avec décompte.
- [x] **P4-3 — Tracker Lootrun & Raid (`src/core/trackers.rs`, `src/features/sync.rs`, `src/features/hud.rs`)**
  - Parsing scoreboard sidebar Lootrun/Raid et affichage synthétique sur le panneau HUD.
- [x] **P4-4 — Helpers Trade Market**
  - Filtres rapides, mise en évidence des offres dans l'infobulle et historique local des prix (`tm_prices.toml`, `/wynn tm`). Pas encore validé en jeu.
  - Registre des ventes et achats lu dans le chat (`src/features/tm_sales.rs`, `tm_sales.toml`, `/wynn tm sales`). Formats de messages non vérifiés sur une capture réelle.
- [x] **P4-5 — Guide des objets & partage (`src/features/item_guide.rs`)**
  - `/wynn guide` (navigateur plein écran de la base d'objets), `/wynn share` (chaîne d'échange de l'objet tenu, affichée localement et copiable, jamais envoyée) et résumé local des objets partagés dans le chat. Pas encore validé en jeu.

---

## Phase 5 — Finitions, Éditeur d'overlays & Distribution

- [x] **P5-1 — Éditeur visuel d'overlays HUD**
  - Déplacement drag-and-drop, redimensionnement, ancrage et activation par widget.
  - `/wynn hud edit` (`src/features/overlay_editor.rs`), disposition enregistrée dans `overlay_layout.toml`. Pas encore validé en jeu.
- [x] **P5-2 — Profils de configuration par personnage/classe**
  - `/wynn profile list|save|<nom>` (`profiles.toml`), et chargement automatique du profil portant le nom de la classe à chaque changement de classe. Pas de sélection par nom de personnage. Pas encore validé en jeu.
- [x] **P5-3 — CI GitHub Actions** (`cargo test`, `clippy`, `fmt`, vérification build `.hmod`) : `.github/workflows/ci.yml`
- [x] **P5-4 — Intégrations externes optionnelles** (WebSocket guilde/communauté via `websocket_open`)
  - `src/features/ws_sync.rs` : serveur compagnon choisi par le joueur, jamais ouvert ni rouvert tout seul (`/wynn ws connect <url>|disconnect|status`). Une fois connecté, envoie nom, monde, position, vie et mana toutes les 2 s, et affiche les membres du même monde sur la minimap et la carte. Pas encore validé en jeu.
- [x] **P5-5 — Finitions Vague 6** (pas encore validées en jeu, formats de messages non vérifiés sur une capture réelle)
  - Combat (`src/features/combat_qol.rs`) : vignettes de vie basse et de sort, blocage des potions de soin à partir de 95 % de vie, favoris protégés du jet (`/wynn fav add|remove|list`), rappel des objets de valeur laissés dans un coffre, chronomètre (`/wynn stopwatch start|stop|reset|toggle`).
  - Chat (`src/features/chat_extras.rs`) : bombes (`/wynn bombs`), alertes de guerre (`/wynn alerts`), waypoint des dernières coordonnées du chat (`/wynn wp chat`), son à la mention du joueur.
  - Inventaire (`src/features/inventory_extras.rs`) : barres de remplissage des bourses, de durabilité et de charges, pages de banque nommées (`/wynn bank name|clear|list`, pour le dernier stockage ouvert).
  - Objets et métiers (`src/features/item_guess.rs`) : contenu possible des boîtes non identifiées, XP de métier de la session (`/wynn prof`).
  - Menu (`src/features/wynn_menu.rs`) : `/wynn menu`, `/wynn config export|import <nom>`.
- [x] **P5-6 — Finitions Vague 7** (pas encore validées en jeu, formats de messages non vérifiés sur une capture réelle)
  - Classes (`src/features/class_trackers.rs`) : masque, boucliers, distorsion, charge de poudre spéciale, cooldowns et jetons de donjon sur le HUD (`/wynn class`), lus dans le chat, l'actionbar, les boss bars, les sous-titres et le pied du tab list. Totems et bêtes modélisés mais pas alimentés : les étiquettes d'entités ne sont pas encore lues.
  - Guerre (`src/features/war_tracker.rs`) : tour, DPS d'équipe, temps restant, aura et volée (`/wynn war`), anneau de portée 3D (`/wynn range <rayon|off>`).
  - Content Book (`src/features/content_book.rs`) : `/wynn book`, donjons, raids, autels et découvertes, avec waypoint.
  - Chat (`src/features/chat_power.rs`) : messages répétitifs déplacés en notifications sur le HUD, filtres (`/wynn filter welcome|levelup|partyfinder|tips on|off`, non persistés), transcription wynnic et gavellien à copier (`/wynn transcribe`), carnet d'alias (`/wynn alias add|remove|list`, `aliases.toml`) qui n'exécute rien.
  - Utilitaires (`src/features/streamer_and_info.rs`) : mode streamer (`/wynn streamer on|off`, non persisté) masquant monde, coordonnées et guildes dans les textes du mod, temps sur le monde (`/wynn uptime`), InfoBoxes (`/wynn infobox add|remove|list`, `infoboxes.toml`), équipements enregistrés (`/wynn loadout save|list|show|delete`, `loadouts.toml`).
  - Écrans (`src/features/emote_and_seaskipper.rs`) : roue d'emotes (`/wynn emotes`, commande affichée à copier, jamais envoyée) et ports du Seaskipper (`/wynn seaskipper`, waypoint au clic).
- [x] **Vague 8 — Refonte UI Wynncraft, APIs/CDN publics Wynntils & correctifs live P0/P1** :
  - Design system Wynncraft/Wynntils (`src/features/ui_theme.rs`) : palette bois sombre / parchemin / bronze / or, cadres biseautés, pilules actives/inactives, barres de progression, wrapping texte et clamping écran.
  - Refonte HUD & layout (`src/features/hud.rs`, `src/core/overlay_layout.rs`, `src/features/world_render.rs`) : zéro collision avec le HUD natif Wynncraft (haut-droite et bas-centre), wrapping complet des quêtes, label unifié `Sprint`, labels 3D de waypoints projetés en pilules bordées or clampées dans l'écran.
  - Refonte World Map & écrans mod (`world_map_screen.rs`, `wynn_menu.rs`, `item_guide.rs`, `content_book.rs`, `emote_and_seaskipper.rs`, `overlay_editor.rs`) : fond opaque thématisé, viewport strictement clippé (`push_clip`), barre d'en-tête propre sans collision, pilules `T`/`P`, territoires translucides colorés par guilde, POIs CDN zoom-gated, survol Item Guide câblé.
  - APIs/CDN publics Wynntils (`src/core/wynntils_cdn.rs`, `src/features/wynntils_api.rs`, `src/features/map_tile_loader.rs`, `src/features/tooltips.rs`) : tuiles plates top-down (`maps.json`), 295 profils de poids Athena (`itemWeights`) dans les tooltips, ~1 670 POIs CDN dédupliqués, loot pools, world events, cache disque et commande `/wynn cdn [refresh]`.
  - Correctifs live P0/P1 (`src/core/emeralds.rs`, `src/core/waypoints.rs`, `src/features/chat_extras.rs`) : baseline émeraudes à l'abri des inventaires vides transitoires + reste `e` conservé, expiration anticipée des bombes sur message chat, déduplication de proximité (8 blocs) des waypoints.
