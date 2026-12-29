# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 46 files · ~56,039 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 1334 nodes · 2795 edges · 51 communities (48 shown, 3 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 126 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `de6679ae`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- actionbar.rs
- WynnState
- AGENTS.md
- hud.rs
- core/spell_cast.rs
- lib.rs
- world_render.rs
- rolls.rs
- WynnCommand
- mod-wynntils_horizon
- config.rs
- chat.rs
- trackers.rs
- JsonValue
- Waypoint
- api_sync.rs
- items.rs
- draw_bar
- core/styled_text.rs
- ItemKind
- Rarity
- SearchBox
- StatUnit
- AttackSpeed
- .read
- tab_list.rs
- containers.rs
- ContainerSearch
- draw_slot
- 1. Inventaire des Features (`features`)
- open_bar
- draw_slot
- 2. Les 11 Handlers (`handlers/`)
- Référence Wynntils (Java) — Partie 2 : Models & Services
- core/containers.rs
- sidebar.rs
- tooltips.rs
- WynnItem
- sync.rs
- state.rs
- .from_api_v3_json
- RollQuality
- 1. Invariants de conception de Wynntils Java (Artemis)
- 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)
- Roadmap — Wynntils Horizon
- Backlog des tâches — Wynntils Horizon
- Wynntils Horizon — Agent Guide
- Architecture — Wynntils Horizon
- ItemSpec
- Wynntils Horizon
- draw_bar

## God Nodes (most connected - your core abstractions)
1. `WynnState` - 30 edges
2. `SearchBox` - 30 edges
3. `WynntilsMod` - 27 edges
4. `parse()` - 26 edges
5. `JsonValue` - 24 edges
6. `Waypoint` - 24 edges
7. `clean()` - 24 edges
8. `StyledText` - 23 edges
9. `ItemKind` - 22 edges
10. `ContainerKind` - 21 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `panel_shrinks_and_never_passes_the_middle()` --calls--> `badge()`  [INFERRED]
  src/features/hud.rs → src/features/containers.rs
- `classify()` --calls--> `clean()`  [INFERRED]
  src/core/chat.rs → src/core/text_strip.rs
- `parse_name()` --calls--> `clean()`  [INFERRED]
  src/core/items.rs → src/core/text_strip.rs
- `parse()` --calls--> `find_world()`  [INFERRED]
  src/core/sidebar.rs → src/core/tab_list.rs

## Import Cycles
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (51 total, 3 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.07
Nodes (52): ActionBar, classic_line(), cleaned_line_reads_by_position(), Click, Left, Right, click_word(), Coordinates (+44 more)

### Community 1 - "WynnState"
Cohesion: 0.19
Nodes (10): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), badge_joins_world_and_quest(), demo_shows_offline_and_never_over_real_values(), on_wynn(), other_servers_are_not_read(), status_lists_what_is_known(), toggling_hides_and_shows() (+2 more)

### Community 3 - "hud.rs"
Cohesion: 0.09
Nodes (24): BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, draw(), draw_bar(), ELEMENT, element() (+16 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.08
Nodes (27): anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS, sequence(), set_interval_updates_spacing_and_clamps(), SpellQueue (+19 more)

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.14
Nodes (17): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), LISTED, live_stat_names_are_the_canonical_ones(), overall_roll() (+9 more)

### Community 8 - "WynnCommand"
Cohesion: 0.11
Nodes (20): commands_change_the_state(), literal_paths(), LITERAL_USAGES, literals(), register(), WynnCommand, ApiRefresh, Demo (+12 more)

### Community 10 - "config.rs"
Cohesion: 0.06
Nodes (55): a_malformed_header_does_not_leak_into_the_previous_section(), assign(), awkward_names_round_trip(), Config, custom(), default_round_trips(), defaults(), every_setting_round_trips() (+47 more)

### Community 11 - "chat.rs"
Cohesion: 0.06
Nodes (54): a_clock_set_back_forgets(), a_new_message_is_cleaned_and_classified(), a_zero_window_never_collapses(), assert_channel(), blank_lines_always_pass(), ChatChannel, Combat, General (+46 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (45): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+37 more)

### Community 13 - "JsonValue"
Cohesion: 0.09
Nodes (19): integers_are_whole_and_in_range(), JsonValue, Array, Bool, Null, Number, Object, String (+11 more)

### Community 14 - "Waypoint"
Cohesion: 0.11
Nodes (23): WaypointDraft, add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances() (+15 more)

### Community 15 - "api_sync.rs"
Cohesion: 0.11
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 16 - "items.rs"
Cohesion: 0.10
Nodes (35): assert_glyph_wand(), banner(), crafted_item(), ELEMENTS, emerald_pouch(), emerald_pouch_kind(), glyph_layout_needs_no_formatting_codes(), glyph_layout_separates_base_health_set_bonuses_and_powders() (+27 more)

### Community 17 - "draw_bar"
Cohesion: 0.24
Nodes (12): badges(), draw_badge(), draw_border(), draw_lock(), draw_marks(), draw_rarity(), draw_search(), drawn() (+4 more)

### Community 18 - "core/styled_text.rs"
Cohesion: 0.06
Nodes (53): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, non_ascii_codepoints(), render() (+45 more)

### Community 19 - "ItemKind"
Cohesion: 0.14
Nodes (16): ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch, Ingredient, Powder (+8 more)

### Community 20 - "Rarity"
Cohesion: 0.13
Nodes (12): name_rarity(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic, rarity_names_round_trip() (+4 more)

### Community 21 - "SearchBox"
Cohesion: 0.10
Nodes (22): all_terms_must_match_across_name_and_lore(), at_prefix_rarity_filter(), caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), empty_and_whitespace_queries(), filled() (+14 more)

### Community 22 - "StatUnit"
Cohesion: 0.18
Nodes (14): count_stars(), parse_leading_value(), parse_trailing_value(), split_number(), split_value(), StatUnit, Per3s, Per4s (+6 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - ".read"
Cohesion: 0.39
Nodes (5): decode_banners(), LoreFacts, parse_combat_level(), parse_fraction(), parse_powder_slots()

### Community 25 - "tab_list.rs"
Cohesion: 0.19
Nodes (13): Character, character(), class_and_level(), class_and_level_on_one_line(), find_world(), global_world(), is_world_id(), labelled_character() (+5 more)

### Community 26 - "containers.rs"
Cohesion: 0.06
Nodes (31): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_FOCUSED (+23 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.27
Nodes (5): bar_is_above_the_panel_and_inside_the_window(), bar_rect(), cancel_if(), container_kind(), ContainerSearch

### Community 28 - "draw_slot"
Cohesion: 0.40
Nodes (6): Badge, badge(), Tier, Unidentified, queued_marks_are_drawn_once_with_the_dim_first(), SlotMarks

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.05
Nodes (39): 0. Architecture commune, 1. Inventaire des Features (`features`), 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`) (+31 more)

### Community 30 - "open_bar"
Cohesion: 0.33
Nodes (6): clicks_on_the_bar_are_taken_with_their_release(), closing_the_screen_keeps_the_query(), each_taken_button_keeps_its_own_release(), focused_bar_takes_every_key(), open_bar(), unfocused_bar_takes_only_its_shortcut()

### Community 31 - "draw_slot"
Cohesion: 0.29
Nodes (4): check_drop_lock(), draw_slot(), is_locked(), only_real_slots_are_locked()

### Community 32 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.05
Nodes (38): 0. Résumé des points structurants, 1.1 `core/WynntilsMod`, 1.2 `core/components/`, 1.3 `core/consumers/`, 1.4 `core/persisted/`, 1.5 `core/text/`, 1.6 `core/net/`, 1.7 Bus d'événements, connexion, threads (+30 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.06
Nodes (33): 0. Architecture, 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`) (+25 more)

### Community 34 - "core/containers.rs"
Cohesion: 0.09
Nodes (26): classify(), ContainerKind, AccountBank, BlockBank, Bookshelf, CharacterBank, ContentBook, GenericContainer (+18 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.17
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.26
Nodes (15): append(), appends_ranges_and_the_overall_roll(), DATABASE, enrich(), enrich_lines(), enriched(), find_line(), finds_lines_moved_by_others() (+7 more)

### Community 37 - "WynnItem"
Cohesion: 0.17
Nodes (10): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprints_tell_every_text_apart(), gives_what_the_parser_does(), ItemCache, LORE, parses_once_even_without_a_result() (+2 more)

### Community 38 - "sync.rs"
Cohesion: 0.18
Nodes (13): Connection, Offline, Other, Wynncraft, accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host() (+5 more)

### Community 39 - "state.rs"
Cohesion: 0.26
Nodes (7): Bar, describe(), format_tracker(), HudView, Session, LootrunState, RaidState

### Community 40 - ".from_api_v3_json"
Cohesion: 0.23
Nodes (7): ItemDatabase, Listing<'a>, malformed_parts_are_skipped(), percent_and_raw_stats_of_an_item_are_told_apart(), reads_items_by_name(), reads_listed_items(), shared_display_names_are_settled()

### Community 41 - "RollQuality"
Cohesion: 0.25
Nodes (6): RollQuality, Average, BelowAverage, Good, Perfect, Poor

### Community 42 - "1. Invariants de conception de Wynntils Java (Artemis)"
Cohesion: 0.22
Nodes (9): 1.1 `StyledText` : ne jamais détruire le style avant de parser, 1.2 `ItemHandler` : parser une seule fois, annoter l'instance, 1.3 `ActionBarHandler` : découpage par font et par segments, 1.4 `ChatHandler` & `RecipientType` : classification par signature de rendu, 1.5 `ContainerModel` : typage explicite des écrans, 1.6 `ItemFilterService` : langage de requête typé sur le modèle, 1.7 `Overlay`, `InfoBoxOverlay`, `BarOverlay` & tooltips, 1.8 Sources externes : Athena / Static Data / Hades vs Wynncraft API v3 (+1 more)

### Community 43 - "04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)"
Cohesion: 0.25
Nodes (7): 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon), 2. Écarts concrets dans `/home/dev/wynntils-horizon`, 3.1 Ce qu'il faut adopter directement de Wynntils Java (version idiomatique Rust), 3.2 Ce qu'il faut simplifier (ou différer), 3.3 Ordre de réalisation recommandé, 3. Architecture cible recommandée sur Horizon `mod_api`, 4. Points clés à trancher avant d'écrire la suite

### Community 44 - "Roadmap — Wynntils Horizon"
Cohesion: 0.29
Nodes (7): Phase 0 — Validation terrain sur Wynncraft (Prérequis critique), Phase 1 — Socle, architecture & premier HUD ✅ (Terminé), Phase 2 — Items, Tooltips, Conteneurs & Macros de sorts (Plus forte valeur ajoutée), Phase 3 — Navigation, Monde 3D, Minimap & Carte interactive, Phase 4 — Trackers avancés, Chat & Trade Market, Phase 5 — Éditeur d'overlays, Profils & Écosystème, Roadmap — Wynntils Horizon

### Community 45 - "Backlog des tâches — Wynntils Horizon"
Cohesion: 0.29
Nodes (7): Backlog des tâches — Wynntils Horizon, Phase 0 — Validation terrain Wynncraft, Phase 1 — Socle & MVP HUD ✅, Phase 2 — Items, Tooltips, Conteneurs & Macros de sorts ✅ (Socle implémenté), Phase 3 — Monde 3D, Waypoints, Minimap & Carte interactive, Phase 4 — Trackers endgame, Chat & Trade Market, Phase 5 — Finitions, Éditeur d'overlays & Distribution

### Community 46 - "Wynntils Horizon — Agent Guide"
Cohesion: 0.33
Nodes (6): Commandes build & test, Documentation & suivi, Graphify, Règles projet, Référence Wynntils Java (Artemis), Wynntils Horizon — Agent Guide

### Community 47 - "Architecture — Wynntils Horizon"
Cohesion: 0.33
Nodes (6): 1. Principes directeurs, 2. Architecture actuelle (Phase 1), 3. Architecture cible (Phases 2 à 5), 4. Correspondance Wynntils ↔ API Horizon (`mod_api`), 5. Contraintes techniques à garder en tête, Architecture — Wynntils Horizon

### Community 48 - "ItemSpec"
Cohesion: 0.60
Nodes (4): ItemSpec, range(), StatRange, range_of()

### Community 49 - "Wynntils Horizon"
Cohesion: 0.50
Nodes (4): Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 50 - "draw_bar"
Cohesion: 0.29
Nodes (6): bar_shows_the_placeholder_or_the_text_inside_itself(), clear_rect(), contains(), draw_bar(), visible_range(), visible_text_follows_the_caret()

## Knowledge Gaps
- **98 isolated node(s):** `Unidentified`, `Features`, `Hud`, `Inventory`, `Other` (+93 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 433 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.185) - this node is a cross-community bridge._
- **What connects `Unidentified`, `Features`, `Hud` to the rest of the system?**
  _98 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06874669487043893 - nodes in this community are weakly interconnected._
- **Why does `enrich()` connect `tooltips.rs` to `WynnItem`, `.from_api_v3_json`, `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)`?**
  _High betweenness centrality (0.185) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08739495798319327 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `tooltips.rs`?**
  _High betweenness centrality (0.183) - this node is a cross-community bridge._
- **Should `core/spell_cast.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08013937282229965 - nodes in this community are weakly interconnected._