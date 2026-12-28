# Architecture — Wynntils Horizon

## 1. Principes directeurs

1. **Zéro mixin, 100 % `mod_api`** : le mod n'utilise ni `[[native.mixin]]` ni `horizon-internals`. Le launcher Horizon peut ainsi vérifier automatiquement la compatibilité entre builds du jeu sans casser à chaque refactor interne.
2. **Séparation stricte métier / moteur** : toute la logique de parsing Wynncraft, les calculs de statistiques d'items, les modèles d'état et la gestion des données vivent dans `src/core/` (pur Rust, zéro import `mod_api`). Cela garantit des tests unitaires instantanés (< 10 ms) sur de vraies captures Wynncraft.
3. **Rester léger dans la boucle de rendu** :
   - Les lectures coûteuses côté `ClientSession` (serveur, sidebar, tab list) sont cadencées par ticks dans `src/features/sync.rs`.
   - Les hooks de rendu (`gui_layer_draw`, `item_icon_draw`, `render_level_stage`) lisent une vue prête à dessiner (`HudView`, etc.) sans relancer de parsing lourd.
4. **Résilience face aux mises à jour Wynncraft** : Wynncraft fait évoluer ses glyphes PUA (Private Use Area), ses formats d'actionbar et ses lores d'items. Chaque parseur est isolé dans son module avec des fixtures de tests dédiées pour corriger rapidement toute régression.

---

## 2. Architecture actuelle (Phase 1)

```text
wynntils-horizon/
├── horizon-mod.toml          # Manifest Horizon 0.2 (side = "client", game = "26.4.1")
├── Cargo.toml                # Dépend uniquement de .horizon/sdk/api/crates/horizon-mod-api
├── src/
│   ├── lib.rs                # Point d'entrée #[mod_api::horizon_mod] impl Hooks for WynntilsMod
│   ├── core/                 # Pur Rust, 0 dépendance mod_api
│   │   ├── mod.rs
│   │   ├── text_strip.rs     # Nettoyage codes §x et glyphes PUA Wynncraft
│   │   ├── wynn_detect.rs    # Détection serveur (*.wynncraft.{com,net,org})
│   │   ├── actionbar.rs      # Décodage PUA + parsing HP, Mana, coordonnées, séquences de sorts
│   │   ├── sidebar.rs        # Parsing scoreboard (quête suivie, territoire, événement)
│   │   ├── tab_list.rs       # Parsing tab list (monde WCxx, classe/niveau)
│   │   └── state.rs          # Modèle agrégé WynnState + HudView + mode démo
│   └── features/             # Adaptateurs minces vers mod_api
│       ├── mod.rs
│       ├── sync.rs           # Synchronisation cadencée ClientSession -> WynnState
│       ├── hud.rs            # Élément HUD wynntils_horizon:status (DrawContext)
│       └── commands.rs       # Commandes client /wynn (status, hud toggle, demo on|off)
└── docs/
    ├── ARCHITECTURE.md
    ├── ROADMAP.md
    └── TASKS.md
```

---

## 3. Architecture cible (Phases 2 à 5)

À mesure que le mod grandit, on conserve un découpage en 4 couches (inspiré de Wynntils Artemis, adapté aux idiomes Rust) :

```text
src/
├── core/               # Parseurs purs (actionbar, chat, lore d'items, conteneurs, sidebar, tab, PUA)
│                       # + structures de données & calculs (rolls %, ranges, couleurs de rareté)
├── models/             # État réactif du jeu :
│   ├── character.rs    # Classe, niveau, HP/Mana, sorts, buffs, cooldowns
│   ├── world.rs        # Monde (WCxx), lobby vs en jeu, territoire, quête suivie
│   ├── inventory.rs    # Inventaire/banque indexés, slots verrouillés, items parsés
│   ├── map.rs          # Gestionnaire de tuiles, waypoints, chemins de lootrun
│   └── api_cache.rs    # Cache asynchrone Wynncraft API v3 (items, territoires, etc.)
├── features/           # Fonctionnalités observables et écrans :
│   ├── hud/            # Overlays modulaires (HP/Mana, sorts, buffs, lootrun, raids, minimap)
│   ├── tooltips.rs     # Enrichissement tooltips d'items (% rolls, min/max, tiers)
│   ├── containers.rs   # Surlignage rareté, recherche banque/Trade Market, verrouillage slots
│   ├── spell_cast.rs   # Macros de sorts via click_mapping
│   ├── world_render.rs # Beacons, waypoints et chemins 3D (WorldDrawContext)
│   ├── map_screen.rs   # Écran carte interactive plein écran
│   └── commands.rs     # Commandes client /wynn ...
└── lib.rs              # Câblage Hooks -> models & features + gestion config persistante
```

Si `core/` grossit beaucoup, il pourra être extrait en crate local sous `src/core/Cargo.toml` (supporté par les builds natifs Horizon).

---

## 4. Correspondance Wynntils ↔ API Horizon (`mod_api`)

Tous les hooks ci-dessous existent déjà dans l'API client d'Horizon 26.4.1 :

| Domaine Wynntils | Hooks / Services Horizon (`mod_api`) |
| :--- | :--- |
| **Serveur, monde, état global** | `ClientSession`: `client_server()`, `client_server_brand()`, `client_tab_list()`, `client_sidebar()`, `client_titles()`, `client_boss_bars()`, `client_waypoints()`, `client_level()` |
| **Chat & Actionbar** | `client_chat_received` (v2, `overlay: bool`, modifiable & annulable), `register_client_commands`, `command`, `ClientTextClientHost` (`text_string`, `text_width`, `text_split`) |
| **HUD custom** | `register_hud_elements`, `gui_layer_pre` (annulation barres vanilla), `gui_layer_draw`, `gui_layer_post`, `DrawContext` (`fill`, `text`, `text_scaled`, `sprite`, `sprite_quad`, `item_stack`, `input_glyph`, `push_clip`) |
| **Tooltips d'items** | `item_tooltip` (lecture `ItemStack` + lore/composants, modification des lignes), `render_tooltip_pre` |
| **Conteneurs (Banque, Trade Market, Content Book)** | `screen_opening` (remplacement ou ouverture d'écran custom au-dessus d'un menu), `screen_render_background`, `screen_render_foreground`, `screen_render_post`, `screen_widgets`, `screen_widget_click`, `slot_highlight_draw`, `item_icon_draw`, `item_count_text`, `client_menu_contents_synced`, `container_click` |
| **Carte & Minimap** | `create_dynamic_texture`, `create_dynamic_texture_with`, `update_dynamic_texture_region`, `free_dynamic_texture` (budget 4096 textures / 512 MiB GPU), `minimap_markers` |
| **Rendu 3D en monde** | `render_level_stage` + `WorldDrawContext` (lignes, quads, beacons, texte 3D avec `WorldDepth`), `entity_outline`, `render_name_tag` |
| **Macros de sorts & entrées** | `input_key`, `key_mapping_pre`, `mouse_button_pre`, `mouse_scrolling`, `ClientHost::click_mapping`, `ClientHost::set_mapping_down` |
| **Réseau & APIs externes** | `client_packet`, `client_packet_body`, `client_packet_send` (annulable), `http_get` / `http_get_with_limit` (`[native] http = true`), `websocket_open` / `websocket_event`, ou thread de fond natif avec crate HTTP verrouillée (`Cargo.lock`) |
| **Navigation clavier & manette** | `screen_action_pre`, `DrawContext::widget_button`, `ClientHost::input_glyph` |

---

## 5. Contraintes techniques à garder en tête

- **HTTP intégré vs crate dédiée** : `ClientHost::http_get` ne supporte pas les redirections, les headers personnalisés ni `POST` (timeout 10 s, max 8 MiB). Il suffit pour des endpoints GET directs, mais pour l'API Wynncraft v3 / tuiles avec redirects / cache disque, un worker thread natif avec une crate HTTP (`ureq` ou `reqwest` + `rustls`, verrouillée via `horizon-launcher native-lock .`) sera préférable.
- **Stockage local (config & cache)** : privilégier un répertoire dédié au mod pour la config utilisateur (TOML/JSON) et le cache API/tuiles, sans jamais polluer le dépôt ou les fichiers système hors dossier de profil du jeu.
- **Tests sur captures réelles** : lors de la Phase 0 (test live sur `play.wynncraft.com`), ajouter un mode debug (`/wynn dump` ou log ciblé) permettant de capturer les textes bruts exacts (actionbar, sidebar, tab list, lore d'items) pour enrichir les tests unitaires de `src/core/`.
