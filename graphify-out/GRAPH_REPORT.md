# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 61 files · ~101,681 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 2667 nodes · 5899 edges · 124 communities (115 shown, 9 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 266 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ec0c4902`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- actionbar.rs
- WynnState
- AGENTS.md
- hud.rs
- core/spell_cast.rs
- WynntilsMod
- world_render.rs
- rolls.rs
- WynnCommand
- mod-wynntils_horizon
- config.rs
- ChatChannel
- trackers.rs
- json.rs
- Waypoint
- api_sync.rs
- items.rs
- draw_bar
- core/styled_text.rs
- ItemKind
- Rarity
- SearchBox
- item_encoding.rs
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
- ContainerKind
- sidebar.rs
- tooltips.rs
- WynnItem
- sync.rs
- emeralds.rs
- territories.rs
- chest_tracker.rs
- 1. Invariants de conception de Wynntils Java (Artemis)
- 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)
- Roadmap — Wynntils Horizon
- Backlog des tâches — Wynntils Horizon
- Wynntils Horizon — Agent Guide
- Architecture — Wynntils Horizon
- IdentifiedStat
- Wynntils Horizon
- quests.rs
- overlay_layout.rs
- world_map.rs
- WynnItem
- item_weights.rs
- chat.rs
- .new
- Test
- steps
- trade_market.rs
- combat.rs
- editor
- profiles.rs
- search.rs
- .visible_tiles
- OverlayEditor
- core/containers.rs
- WaypointStore
- RgbaImage
- ClientHost
- MapLayer
- api_v3.rs
- map_tiles.rs
- TileKey
- WorldMap
- StyledText
- click
- MapCamera
- Config
- Corner
- page
- chat_filter.rs
- SpellSlot
- Element
- Region
- .parse
- BuffTracker
- Parser
- TaxRate
- TradeHistory
- .is_empty
- TradeSide
- WaypointKind
- draw
- classify_styled
- EquipSlot
- TileGrid
- Anchor
- Key
- RecipientType
- CharacterClass
- clean
- .read
- SpellQueue
- JsonValue
- 3. PUA, fontes et glyphes
- 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)
- check
- ChatTab
- .from_title
- 1. Architecture globale et cycle de vie
- TradeFilterPresets
- MapInput
- classify
- split_value
- Section
- .set_feature
- helpers_of_every_kind
- RollGauge
- .new
- TileRange
- Direction
- Open

## God Nodes (most connected - your core abstractions)
1. `ContainerKind` - 53 edges
2. `WynnItem` - 49 edges
3. `StyledText` - 43 edges
4. `WorldMap` - 42 edges
5. `JsonValue` - 34 edges
6. `MapCamera` - 33 edges
7. `OverlayEditor` - 31 edges
8. `SearchBox` - 30 edges
9. `WynnState` - 30 edges
10. `parse()` - 29 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `parse()` --calls--> `strip_codes()`  [INFERRED]
  src/core/actionbar.rs → src/core/text_strip.rs
- `parse_styled()` --calls--> `strip_codes()`  [INFERRED]
  src/core/actionbar.rs → src/core/text_strip.rs
- `glyph_spell()` --calls--> `click()`  [INFERRED]
  src/core/actionbar.rs → src/core/world_map.rs
- `store_and_its_pages()` --calls--> `page()`  [INFERRED]
  src/core/containers.rs → src/core/api_v3.rs

## Import Cycles
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (124 total, 9 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.05
Nodes (73): ActionBar, Awakened, awakened_charge(), awakened(), banner(), classic_line(), cleaned_line_reads_by_position(), Click (+65 more)

### Community 1 - "WynnState"
Cohesion: 0.14
Nodes (16): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), badge_joins_world_and_quest(), Bar, demo_shows_offline_and_never_over_real_values(), describe(), format_tracker(), HudView (+8 more)

### Community 3 - "hud.rs"
Cohesion: 0.09
Nodes (20): BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, ELEMENT, element(), full_panel_holds_everything_it_draws(), GAP (+12 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.19
Nodes (7): anti_spam_cap_rejects_at_six_clicks(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS, set_interval_updates_spacing_and_clamps(), tick_pacing_clamps_zero_interval_to_one(), tick_pacing_with_default_interval()

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.11
Nodes (19): a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), ItemDatabase, LISTED, Listing<'a>, live_stat_names_are_the_canonical_ones() (+11 more)

### Community 8 - "WynnCommand"
Cohesion: 0.11
Nodes (20): commands_change_the_state(), literal_paths(), LITERAL_USAGES, literals(), register(), WynnCommand, ApiRefresh, Demo (+12 more)

### Community 10 - "config.rs"
Cohesion: 0.12
Nodes (30): a_malformed_header_does_not_leak_into_the_previous_section(), awkward_names_round_trip(), custom(), default_round_trips(), defaults(), every_setting_round_trips(), extreme_positions_round_trip(), finite_or() (+22 more)

### Community 11 - "ChatChannel"
Cohesion: 0.13
Nodes (20): ChatChannel, Combat, General, Guild, Loot, Party, System, Whisper (+12 more)

### Community 12 - "trackers.rs"
Cohesion: 0.11
Nodes (33): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), clean_lines(), durations(), finished_lootrun_is_inactive(), full_lootrun(), full_raid(), is_lootrun_end() (+25 more)

### Community 13 - "json.rs"
Cohesion: 0.14
Nodes (10): integers_are_whole_and_in_range(), MAX_DEPTH, members_keep_their_order_and_the_last_duplicate_wins(), nested_containers(), number(), numbers(), parse(), string() (+2 more)

### Community 14 - "Waypoint"
Cohesion: 0.16
Nodes (15): add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances(), distances_do_not_overflow() (+7 more)

### Community 15 - "api_sync.rs"
Cohesion: 0.11
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 16 - "items.rs"
Cohesion: 0.07
Nodes (42): assert_glyph_wand(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS, EMBLEM_FONTS, emerald_pouch() (+34 more)

### Community 17 - "draw_bar"
Cohesion: 0.21
Nodes (14): badges(), bar_shows_the_placeholder_or_the_text_inside_itself(), draw_badge(), draw_bar(), draw_border(), draw_lock(), draw_marks(), draw_rarity() (+6 more)

### Community 18 - "core/styled_text.rs"
Cohesion: 0.06
Nodes (52): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, non_ascii_codepoints(), render() (+44 more)

### Community 19 - "ItemKind"
Cohesion: 0.11
Nodes (23): build(), emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch (+15 more)

### Community 20 - "Rarity"
Cohesion: 0.12
Nodes (14): name_rarity(), parse_tier_line(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic (+6 more)

### Community 21 - "SearchBox"
Cohesion: 0.17
Nodes (10): caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), filled(), focus_keeps_the_text(), is_typable(), refuses_untypable_characters_and_overlong_text() (+2 more)

### Community 22 - "item_encoding.rs"
Cohesion: 0.06
Nodes (55): AREA_A, AREA_B, decode(), decode_prefix(), Element, Air, .ALL, Earth (+47 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - ".read"
Cohesion: 0.10
Nodes (21): decode_banners(), is_requirement(), LoreFacts, LoreSection, LoreSectionKind, BaseStats, Footer, Header (+13 more)

### Community 25 - "tab_list.rs"
Cohesion: 0.19
Nodes (13): Character, character(), class_and_level(), class_and_level_on_one_line(), find_world(), global_world(), is_world_id(), labelled_character() (+5 more)

### Community 26 - "containers.rs"
Cohesion: 0.06
Nodes (33): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_FOCUSED (+25 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.21
Nodes (7): bar_is_above_the_panel_and_inside_the_window(), bar_rect(), cancel_if(), clear_rect(), container_kind(), ContainerSearch, contains()

### Community 28 - "draw_slot"
Cohesion: 0.33
Nodes (7): Badge, badge(), Tier, Unidentified, queued_marks_are_drawn_once_with_the_dim_first(), SlotMarks, panel_shrinks_and_never_passes_the_middle()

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
Cohesion: 0.18
Nodes (11): 2.10 `wrappedscreen/WrappedScreenHandler`, 2.1 `actionbar/ActionBarHandler`, 2.2 `bossbar/BossBarHandler`, 2.3 `chat/ChatHandler` + `command/CommandHandler`, 2.4 `container/ContainerQueryHandler`, 2.5 `item/ItemHandler`, 2.6 `labels/LabelHandler`, 2.7 `particle/ParticleHandler` (+3 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.06
Nodes (33): 0. Architecture, 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`) (+25 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (37): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+29 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.18
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.13
Nodes (27): a_fixed_stat_is_perfect(), overall_roll(), overall_roll_averages_only_what_rolls(), quality_and_stars_change_at_their_thresholds(), RollQuality, Average, BelowAverage, Good (+19 more)

### Community 37 - "WynnItem"
Cohesion: 0.19
Nodes (8): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprints_tell_every_text_apart(), gives_what_the_parser_does(), ItemCache, LORE, parses_once_even_without_a_result()

### Community 38 - "sync.rs"
Cohesion: 0.16
Nodes (13): Connection, Offline, Other, Wynncraft, accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host() (+5 more)

### Community 39 - "emeralds.rs"
Cohesion: 0.05
Nodes (45): a_clock_stepping_back_is_harmless(), compact_and_full(), EmeraldAmount, EmeraldParts, EMERALDS, EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX (+37 more)

### Community 40 - "territories.rs"
Cohesion: 0.08
Nodes (30): ActiveWar, bar(), CELL, counts_down_and_replaces_queued_wars(), detects_entering_and_leaving(), estimates_the_time_to_kill_until_the_war_ends(), finds_territories_across_cells_and_negative_coordinates(), last_word() (+22 more)

### Community 41 - "chest_tracker.rs"
Cohesion: 0.08
Nodes (23): a_second_mythic_from_one_chest_is_not_a_streak(), ChestStats, ChestTier, .ALL, RewardChest, Tier1, Tier2, Tier3 (+15 more)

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

### Community 48 - "IdentifiedStat"
Cohesion: 0.50
Nodes (7): lower_is_better(), range_of(), database_name(), IdentifiedStat, ItemSpec, StatRange, range_of()

### Community 49 - "Wynntils Horizon"
Cohesion: 0.50
Nodes (4): Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 50 - "quests.rs"
Cohesion: 0.09
Nodes (25): after_at(), bracketed(), Coords, coords(), counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind (+17 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.08
Nodes (33): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), DPS, EMERALDS, from_toml() (+25 more)

### Community 52 - "world_map.rs"
Cohesion: 0.08
Nodes (34): a_click_selects_the_closest_icon_then_the_territory(), a_secondary_click_places_then_removes_a_waypoint(), DEFAULT_CENTER, DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM, DEFAULT_ZOOM, DRAG_THRESHOLD, EASE_RATE (+26 more)

### Community 53 - "WynnItem"
Cohesion: 0.14
Nodes (32): an_unrated_item_has_no_roll_delta(), compare_items(), compares_every_kind_of_delta(), costs_are_inverted_without_a_database(), DATABASE, DiffLine, format_diff_lines(), identical_items_have_nothing_to_show() (+24 more)

### Community 54 - "item_weights.rs"
Cohesion: 0.13
Nodes (22): a_negative_weight_inverts_the_roll(), assert_close(), bad_documents_are_refused_and_bad_entries_skipped(), builtin_presets(), DATABASE, DEFAULT_NAME, every_layout_reads_the_same(), LORE (+14 more)

### Community 55 - "chat.rs"
Cohesion: 0.08
Nodes (31): AQUA, assert_channel(), combat_lines(), COMBAT_STARTS, DEFAULT_DEDUP_WINDOW_SECS, font_path(), general_lines(), GRAY (+23 more)

### Community 56 - ".new"
Cohesion: 0.16
Nodes (18): a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along(), dragging_moves_the_map_with_the_mouse() (+10 more)

### Community 57 - "Test"
Cohesion: 0.11
Nodes (19): can_reroll(), fits_pattern(), kind_words(), normalize(), normalized(), parse_number(), parse_numbers(), parse_text() (+11 more)

### Community 58 - "steps"
Cohesion: 0.06
Nodes (30): name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group, env (+22 more)

### Community 59 - "trade_market.rs"
Cohesion: 0.11
Nodes (24): a_missing_unit_price_comes_from_the_total(), EMERALD_BLOCK, exact_formats_parse_back(), format_emeralds(), format_price(), format_price_short(), formats_prices(), LIQUID_EMERALD (+16 more)

### Community 60 - "combat.rs"
Cohesion: 0.12
Nodes (13): a_hit_after_the_timeout_starts_a_new_fight(), a_longer_window_keeps_older_hits(), an_earlier_time_counts_as_the_latest(), CombatTracker, DEFAULT_COMBAT_TIMEOUT_MS, DEFAULT_WINDOW_MS, dps_averages_over_the_streak_then_the_window(), healing_counts_without_starting_combat() (+5 more)

### Community 61 - "editor"
Cohesion: 0.19
Nodes (21): a_change_of_viewport_ends_the_drag(), a_click_or_a_drag_back_changes_nothing(), a_tiny_overlay_can_still_be_moved(), assert_rect(), cancelling_a_drag_restores_the_overlay(), changing_the_anchor_keeps_the_place(), drag(), dragging_moves_and_reanchors() (+13 more)

### Community 62 - "profiles.rs"
Cohesion: 0.15
Nodes (16): array_elements(), full(), keeps_the_base_without_an_override(), non_finite_positions_are_ignored(), parse_string(), ProfileOverrides, ProfileStore, quote() (+8 more)

### Community 63 - "search.rs"
Cohesion: 0.18
Nodes (23): check_item(), filters_numbers_with_every_operator(), filters_stats_by_any_of_their_names(), filters_text_keys(), filters_the_other_keys(), filters_the_overall_roll(), filters_with_the_stat_key(), helmet() (+15 more)

### Community 64 - ".visible_tiles"
Cohesion: 0.16
Nodes (16): a_tile_the_viewport_only_touches_is_not_visible(), Camera, camera_is_centered_and_round_trips(), close(), full_hd_view_fits_the_horizon_budget(), grid(), grid_refuses_sizes_and_levels_it_cannot_halve_or_hold(), level_keeps_a_texel_for_every_pixel() (+8 more)

### Community 65 - "OverlayEditor"
Cohesion: 0.18
Nodes (8): clamp(), clean_length(), clean_scale(), clean_viewport(), finite_or(), OverlayEditor, OverlaySpec, resets_everything_but_custom_overlays()

### Community 66 - "core/containers.rs"
Cohesion: 0.18
Nodes (22): assert_all(), assert_generic(), cosmetics(), crafting_stations(), guild_bank(), GUILD_LOGS, guild_menus(), INVENTORY_SCREEN (+14 more)

### Community 67 - "WaypointStore"
Cohesion: 0.14
Nodes (12): WaypointStore, Icon, IconKey, Custom, Death, Quest, MapTarget, Custom (+4 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 70 - "MapLayer"
Cohesion: 0.12
Nodes (13): layers_toggle_independently(), MapLayer, .ALL, Banks, BossAltars, Caves, Cities, CustomWaypoints (+5 more)

### Community 71 - "api_v3.rs"
Cohesion: 0.13
Nodes (15): FIRST, ITEM_DATABASE_URL, ITEM_FIELDS, other_answers_are_not_territories(), parse_territories(), reads_territories(), SECOND, Territory (+7 more)

### Community 72 - "map_tiles.rs"
Cohesion: 0.24
Nodes (16): a_smaller_budget_applies_at_once(), a_tile_past_the_whole_budget_comes_straight_back(), BYTES_PER_PIXEL, cache(), cache_evicts_as_many_as_the_bytes_need(), cache_evicts_the_least_recently_used_past_its_count(), cache_never_passes_its_budget_or_loses_a_handle(), CachedTile (+8 more)

### Community 73 - "TileKey"
Cohesion: 0.22
Nodes (5): budget_counts_what_the_cache_already_holds(), TileBudget, .HORIZON, TileCache<T>, TileKey

### Community 74 - "WorldMap"
Cohesion: 0.16
Nodes (9): a_closed_map_ignores_input(), centers_on_a_known_player(), map(), MapPlayer, MapPoi, PLAYER, starts_with_the_builtin_cities(), the_plan_has_the_player() (+1 more)

### Community 75 - "StyledText"
Cohesion: 0.19
Nodes (17): a_divider_ends_the_set_bonus(), banner(), divider(), dividers_split_the_lore_into_sections(), glyph_layout_separates_base_health_set_bonuses_and_powders(), in_font(), major_id_icon_in_its_font(), parse_styled() (+9 more)

### Community 76 - "click"
Cohesion: 0.17
Nodes (16): a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), closing_ends_the_interaction_but_keeps_the_view_settings(), free_waypoint_name(), MapEvent, Deselected (+8 more)

### Community 77 - "MapCamera"
Cohesion: 0.16
Nodes (5): is_positive(), MapCamera, VIEW, Viewport, ZoomAnchor

### Community 78 - "Config"
Cohesion: 0.22
Nodes (14): Config, config_path(), data_dir(), data_dir_from(), data_dir_prefers_xdg_then_home_then_temp(), DIR_NAME, FILE_NAME, load() (+6 more)

### Community 79 - "Corner"
Cohesion: 0.18
Nodes (13): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Drag (+5 more)

### Community 80 - "page"
Cohesion: 0.22
Nodes (10): a_database_that_changed_is_refused(), ApiItemPage, item_database_page_url(), ItemPages, merging_settles_names_over_all_pages(), page(), page_urls_start_at_one(), pages_are_requested_until_none_is_missing() (+2 more)

### Community 81 - "chat_filter.rs"
Cohesion: 0.18
Nodes (13): a_new_message_is_cleaned_and_classified(), ChatMessage, FilterDecision, Allow, Collapse, Hide, format_timestamp(), live_glyph_prefixes_are_stripped() (+5 more)

### Community 82 - "SpellSlot"
Cohesion: 0.20
Nodes (9): CastRecord, casts_are_counted_over_a_minute(), cycles_are_whole_and_do_not_overlap(), SpellComboTracker, SpellSlot, First, Fourth, Second (+1 more)

### Community 83 - "Element"
Cohesion: 0.18
Nodes (8): Element, Air, Earth, Fire, Thunder, Water, powder_special_charges_then_counts_down(), PowderSpecialTracker

### Community 84 - "Region"
Cohesion: 0.14
Nodes (11): nothing_is_visible_through_a_broken_view(), rect_excludes_its_max_edges(), Region, .ALL, Corkus, Gavel, SilentExpanse, Wynn (+3 more)

### Community 85 - ".parse"
Cohesion: 0.14
Nodes (10): all_terms_must_match_across_name_and_lore(), at_prefix_rarity_filter(), empty_and_whitespace_queries(), has_word(), matches_name_and_lore_case_insensitively(), multiple_rarity_filters_match_any(), rarity_matches_whole_word_only(), rarity_prefix_filter_is_case_insensitive() (+2 more)

### Community 86 - "BuffTracker"
Cohesion: 0.27
Nodes (8): ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker, sync_keeps_same_named_effects_apart(), sync_replaces_the_list_but_keeps_the_countdown()

### Community 88 - "TaxRate"
Cohesion: 0.22
Nodes (7): AskingPrice, break_even_is_the_lowest_price_without_a_loss(), RATES, saturate(), TaxRate, Silverbull, Standard

### Community 89 - "TradeHistory"
Cohesion: 0.23
Nodes (6): history_tracks_trades_and_totals(), saturate_signed(), totals_outlive_the_oldest_trades(), TradeHistory, .CAPACITY, TradeRecord

### Community 90 - ".is_empty"
Cohesion: 0.24
Nodes (4): Filter, ItemFilterQuery, set_items_sort_between_rare_and_legendary(), Sort

### Community 91 - "TradeSide"
Cohesion: 0.18
Nodes (11): Offer, ordinary_names_are_kept_whole(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades(), Title, TradeListing (+3 more)

### Community 92 - "WaypointKind"
Cohesion: 0.17
Nodes (8): parse_code_point(), parse_string(), WaypointDraft, WaypointKind, Custom, Death, Poi, Quest

### Community 93 - "draw"
Cohesion: 0.29
Nodes (3): draw(), draw_bar(), Recorder

### Community 94 - "classify_styled"
Cohesion: 0.24
Nodes (13): a_prefix_after_words_is_not_one(), captured_text_that_is_not_chat_is_info(), channel_prefixes_need_their_colour(), classify_styled(), dialogue_fonts_are_npc_dialogue(), first_line(), legacy_codes_are_read_from_plain_text(), lines_without_a_prefix_are_read_by_their_words() (+5 more)

### Community 95 - "EquipSlot"
Cohesion: 0.18
Nodes (9): EquipSlot, Boots, Bracelet, Chestplate, Helmet, Leggings, Necklace, Ring (+1 more)

### Community 96 - "TileGrid"
Cohesion: 0.23
Nodes (4): texels_and_world_positions_round_trip(), TileGrid, .MAX_LEVEL, .MAX_TILE_SIZE

### Community 97 - "Anchor"
Cohesion: 0.15
Nodes (11): Anchor, .ALL, BottomCenter, BottomLeft, BottomRight, Center, MiddleLeft, MiddleRight (+3 more)

### Community 98 - "Key"
Cohesion: 0.15
Nodes (13): Key, Kind, Level, Name, Overall, Powders, PowderSlots, Rarity (+5 more)

### Community 99 - "RecipientType"
Cohesion: 0.17
Nodes (12): RecipientType, Combat, Global, Guild, Info, Local, Loot, NpcDialogue (+4 more)

### Community 100 - "CharacterClass"
Cohesion: 0.18
Nodes (9): archer_sequences_are_inverted(), sequence(), standard_class_sequences(), CharacterClass, Archer, Assassin, Mage, Shaman (+1 more)

### Community 101 - "clean"
Cohesion: 0.27
Nodes (10): a_dangling_code_is_dropped(), clean(), clean_drops_glyphs_and_collapses_spaces(), DUMP, lore(), ordinary_unicode_survives(), removes_legacy_and_hex_codes(), sidebar() (+2 more)

### Community 102 - ".read"
Cohesion: 0.24
Nodes (9): LoreFacts, parse_duration(), set_once(), TradeStatus, Active, Expired, Fulfilled, Sold (+1 more)

### Community 104 - "SpellQueue"
Cohesion: 0.33
Nodes (6): SpellQueue, macro_keys(), on_key(), pressed_slot(), slot_of(), tick()

### Community 105 - "JsonValue"
Cohesion: 0.20
Nodes (8): JsonValue, Array, Bool, Null, Number, Object, String, Listing

### Community 106 - "3. PUA, fontes et glyphes"
Cohesion: 0.20
Nodes (9): 0. Résumé des points structurants, 3.1 Espacements, 3.2 Fontes déclarées, 3.3 Barre d'action : segments, 3.4 Lore et infobulles (`models/wynnitem/parsing/WynnItemParser`), 3.5 Chat, 3.6 Titres de conteneurs (`models/containers/containers/`), 3. PUA, fontes et glyphes (+1 more)

### Community 107 - "4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)"
Cohesion: 0.20
Nodes (10): 4.1 Réseau, paquets, connexion, 4.2 HUD, 4.3 Écrans et conteneurs, 4.4 Infobulles et items, 4.5 Entrées et actions, 4.6 Chat, 4.7 Monde, entités, rendu 3D, 4.8 Démarrage et accesseurs (+2 more)

### Community 108 - "check"
Cohesion: 0.31
Nodes (7): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), check(), memory_is_bounded_and_clearable(), muted_channels_are_hidden(), repeats_collapse_and_count()

### Community 109 - "ChatTab"
Cohesion: 0.22
Nodes (8): ChatTab, All, Guild, LootCombat, Party, System, Whispers, tabs_show_their_types()

### Community 110 - ".from_title"
Cohesion: 0.22
Nodes (5): is_cosmetic_type(), is_loot_chest(), is_owner(), is_player_trade(), is_store_front()

### Community 111 - "1. Architecture globale et cycle de vie"
Cohesion: 0.25
Nodes (8): 1.1 `core/WynntilsMod`, 1.2 `core/components/`, 1.3 `core/consumers/`, 1.4 `core/persisted/`, 1.5 `core/text/`, 1.6 `core/net/`, 1.7 Bus d'événements, connexion, threads, 1. Architecture globale et cycle de vie

### Community 112 - "TradeFilterPresets"
Cohesion: 0.50
Nodes (3): saves_presets_by_name(), TradeFilterPreset, TradeFilterPresets

### Community 113 - "MapInput"
Cohesion: 0.43
Nodes (4): diagonal_and_combined_pans_are_not_faster(), MapInput, MapKeys, sticks_have_a_dead_zone()

### Community 114 - "classify"
Cohesion: 0.38
Nodes (6): classify(), content_book(), glyph_menus(), loot_chests_of_every_tier(), screens_without_a_title(), trade_market_pages()

### Community 115 - "split_value"
Cohesion: 0.48
Nodes (6): count_stars(), parse_leading_value(), parse_trailing_value(), split_number(), split_value(), StatValue

### Community 116 - "Section"
Cohesion: 0.33
Nodes (6): Section, Features, Hud, Inventory, Other, Waypoint

### Community 117 - ".set_feature"
Cohesion: 0.50
Nodes (3): assign(), parse_bool(), parse_float()

### Community 119 - "RollGauge"
Cohesion: 0.40
Nodes (3): gauges(), RollGauge, .STAGES

### Community 122 - "Direction"
Cohesion: 0.40
Nodes (5): Direction, Down, Left, Right, Up

### Community 123 - "Open"
Cohesion: 0.40
Nodes (5): Open, Boons, Curses, Nothing, Objective

## Knowledge Gaps
- **271 isolated node(s):** `Left`, `Right`, `Sprint`, `Breath`, `Either` (+266 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 803 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `enrich()` connect `tooltips.rs` to `rolls.rs`, `WynnItem`, `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)`?**
  _High betweenness centrality (0.105) - this node is a cross-community bridge._
- **What connects `Left`, `Right`, `Sprint` to the rest of the system?**
  _271 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05401234567901234 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `tooltips.rs`?**
  _High betweenness centrality (0.105) - this node is a cross-community bridge._
- **Should `WynnState` be split into smaller, more focused modules?**
  _Cohesion score 0.1379800853485064 - nodes in this community are weakly interconnected._
- **Why does `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.105) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09090909090909091 - nodes in this community are weakly interconnected._