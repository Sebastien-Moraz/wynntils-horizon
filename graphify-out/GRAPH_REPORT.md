# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 61 files · ~105,633 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 2744 nodes · 6197 edges · 118 communities (111 shown, 7 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 285 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `f6e7a55b`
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
- ChatChannel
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
- item_encoding.rs
- AttackSpeed
- .read
- tab_list.rs
- containers.rs
- ContainerSearch
- draw_slot
- 1. Inventaire des Features (`features`)
- open_bar
- DiscoveryTracker
- 2. Les 11 Handlers (`handlers/`)
- Référence Wynntils (Java) — Partie 2 : Models & Services
- ContainerKind
- sidebar.rs
- tooltips.rs
- item_cache.rs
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
- ItemDatabase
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
- WorldMap
- RgbaImage
- state.rs
- MapLayer
- api_v3.rs
- map_tiles.rs
- TileKey
- Click
- StyledText
- click
- Meter
- Config
- Corner
- ItemPages
- chat_filter.rs
- SpellSlot
- Element
- Region
- .parse
- Element
- TradeListing
- TaxRate
- TradeHistory
- .is_empty
- TradeSide
- WaypointKind
- prefix_glyphs
- classify_styled
- EquipSlot
- TileGrid
- Anchor
- Key
- RecipientType
- CharacterClass
- clean
- TradeStatus
- WorldRect
- SpellQueue
- 3. PUA, fontes et glyphes
- 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)
- check
- ChatTab
- .from_title
- 1. Architecture globale et cycle de vie
- TradeFilterPresets
- MapInput
- StatUnit
- Section
- .new
- TileRange
- Direction

## God Nodes (most connected - your core abstractions)
1. `ContainerKind` - 53 edges
2. `WynnItem` - 51 edges
3. `StyledText` - 51 edges
4. `WorldMap` - 42 edges
5. `JsonValue` - 34 edges
6. `WynnState` - 33 edges
7. `MapCamera` - 33 edges
8. `OverlayEditor` - 31 edges
9. `SearchBox` - 30 edges
10. `parse()` - 29 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `process_styled()` --calls--> `classify_styled()`  [INFERRED]
  src/features/chat_filter.rs → src/core/chat.rs
- `process_styled()` --calls--> `extract_encoded_items()`  [INFERRED]
  src/features/chat_filter.rs → src/core/item_encoding.rs
- `process_styled()` --calls--> `from_mod_text()`  [INFERRED]
  src/features/chat_filter.rs → src/features/styled_text.rs
- `unknown_items_fall_back_to_their_gauges()` --calls--> `colored()`  [INFERRED]
  src/features/tooltips.rs → src/features/chat_filter.rs

## Import Cycles
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (118 total, 7 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.08
Nodes (51): ActionBar, Awakened, awakened_charge(), awakened(), banner(), classic_line(), cleaned_line_reads_by_position(), click_word() (+43 more)

### Community 1 - "WynnState"
Cohesion: 0.16
Nodes (16): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), ActionBarLine, Plain, Styled, badge_joins_world_and_quest(), demo_shows_offline_and_never_over_real_values(), on_wynn() (+8 more)

### Community 3 - "hud.rs"
Cohesion: 0.08
Nodes (47): Bar, HudView, BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, combined_panel_stacks_every_row(), content_size() (+39 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.17
Nodes (7): anti_spam_cap_rejects_at_six_clicks(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS, set_interval_updates_spacing_and_clamps(), tick_pacing_clamps_zero_interval_to_one(), tick_pacing_with_default_interval()

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.10
Nodes (23): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), LISTED, live_stat_names_are_the_canonical_ones(), overall_roll() (+15 more)

### Community 8 - "WynnCommand"
Cohesion: 0.11
Nodes (20): commands_change_the_state(), literal_paths(), LITERAL_USAGES, literals(), register(), WynnCommand, ApiRefresh, Demo (+12 more)

### Community 10 - "config.rs"
Cohesion: 0.12
Nodes (29): a_malformed_header_does_not_leak_into_the_previous_section(), awkward_names_round_trip(), custom(), default_round_trips(), defaults(), every_setting_round_trips(), extreme_positions_round_trip(), finite_or() (+21 more)

### Community 11 - "ChatChannel"
Cohesion: 0.14
Nodes (18): ChatChannel, Combat, General, Guild, Loot, Party, System, Whisper (+10 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (45): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+37 more)

### Community 13 - "JsonValue"
Cohesion: 0.09
Nodes (19): integers_are_whole_and_in_range(), JsonValue, Array, Bool, Null, Number, Object, String (+11 more)

### Community 14 - "Waypoint"
Cohesion: 0.16
Nodes (17): add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances(), distances_do_not_overflow() (+9 more)

### Community 15 - "api_sync.rs"
Cohesion: 0.10
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 16 - "items.rs"
Cohesion: 0.06
Nodes (47): assert_glyph_wand(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS, EMBLEM_FONTS, emerald_pouch() (+39 more)

### Community 17 - "draw_bar"
Cohesion: 0.17
Nodes (16): badges(), bar_shows_the_placeholder_or_the_text_inside_itself(), border_shows_errors_until_they_are_fixed(), draw_badge(), draw_bar(), draw_border(), draw_lock(), draw_marks() (+8 more)

### Community 18 - "core/styled_text.rs"
Cohesion: 0.06
Nodes (52): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, non_ascii_codepoints(), render() (+44 more)

### Community 19 - "ItemKind"
Cohesion: 0.11
Nodes (25): build(), emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch (+17 more)

### Community 20 - "Rarity"
Cohesion: 0.11
Nodes (14): name_rarity(), NameTint, Rarity, .ALL, Crafted, Fabled, Legendary, Mythic (+6 more)

### Community 21 - "SearchBox"
Cohesion: 0.17
Nodes (10): caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), filled(), focus_keeps_the_text(), is_typable(), refuses_untypable_characters_and_overlong_text() (+2 more)

### Community 22 - "item_encoding.rs"
Cohesion: 0.07
Nodes (46): AREA_A, AREA_B, decode(), decode_prefix(), Element, Air, .ALL, Earth (+38 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - ".read"
Cohesion: 0.11
Nodes (18): decode_banners(), is_requirement(), LoreFacts, LoreSection, LoreSectionKind, BaseStats, Footer, Header (+10 more)

### Community 25 - "tab_list.rs"
Cohesion: 0.18
Nodes (11): character(), class_and_level(), class_and_level_on_one_line(), find_world(), global_world(), is_world_id(), labelled_character(), NONE (+3 more)

### Community 26 - "containers.rs"
Cohesion: 0.05
Nodes (43): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_ERROR (+35 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.25
Nodes (6): cancel_if(), clear_rect(), container_kind(), ContainerSearch, contains(), TypedQuery

### Community 28 - "draw_slot"
Cohesion: 0.33
Nodes (6): Badge, badge(), Tier, Unidentified, queued_marks_are_drawn_once_with_the_dim_first(), SlotMarks

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.05
Nodes (39): 0. Architecture commune, 1. Inventaire des Features (`features`), 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`) (+31 more)

### Community 30 - "open_bar"
Cohesion: 0.25
Nodes (8): clicks_on_the_bar_are_taken_with_their_release(), closing_the_screen_keeps_the_query(), each_taken_button_keeps_its_own_release(), focused_bar_takes_every_key(), open_bar(), overall_filters_use_the_estimated_roll(), typed_filters_find_parsed_items(), unfocused_bar_takes_only_its_shortcut()

### Community 31 - "DiscoveryTracker"
Cohesion: 0.20
Nodes (10): counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind, Secret, Territory, World, DiscoveryTracker (+2 more)

### Community 32 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.18
Nodes (11): 2.10 `wrappedscreen/WrappedScreenHandler`, 2.1 `actionbar/ActionBarHandler`, 2.2 `bossbar/BossBarHandler`, 2.3 `chat/ChatHandler` + `command/CommandHandler`, 2.4 `container/ContainerQueryHandler`, 2.5 `item/ItemHandler`, 2.6 `labels/LabelHandler`, 2.7 `particle/ParticleHandler` (+3 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.06
Nodes (33): 0. Architecture, 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`) (+25 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (38): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+30 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.18
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.19
Nodes (21): ItemCache, append(), appends_ranges_and_the_overall_roll(), DATABASE, enrich(), enrich_as(), enrich_item(), enrich_lines() (+13 more)

### Community 37 - "item_cache.rs"
Cohesion: 0.15
Nodes (14): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprint_styled(), fingerprints_tell_every_text_apart(), Fnv1a, .PRIME, gives_what_the_parser_does() (+6 more)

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

### Community 48 - "ItemDatabase"
Cohesion: 0.17
Nodes (13): lower_is_better(), range_of(), ItemDatabase, ItemSpec, Listing<'a>, malformed_parts_are_skipped(), percent_and_raw_stats_of_an_item_are_told_apart(), range() (+5 more)

### Community 49 - "Wynntils Horizon"
Cohesion: 0.50
Nodes (4): Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 50 - "quests.rs"
Cohesion: 0.15
Nodes (15): after_at(), bracketed(), Coords, coords(), distance_without_height(), extract_coords(), extracts_every_coordinate_format(), leading_int() (+7 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.08
Nodes (33): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), DPS, EMERALDS, from_toml() (+25 more)

### Community 52 - "world_map.rs"
Cohesion: 0.09
Nodes (26): centers_on_a_known_player(), DEFAULT_CENTER, DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM, DEFAULT_ZOOM, DRAG_THRESHOLD, EASE_RATE, FRAME (+18 more)

### Community 53 - "WynnItem"
Cohesion: 0.13
Nodes (31): an_unrated_item_has_no_roll_delta(), compare_items(), compares_every_kind_of_delta(), costs_are_inverted_without_a_database(), DATABASE, DiffLine, format_diff_lines(), identical_items_have_nothing_to_show() (+23 more)

### Community 54 - "item_weights.rs"
Cohesion: 0.13
Nodes (23): a_negative_weight_inverts_the_roll(), assert_close(), bad_documents_are_refused_and_bad_entries_skipped(), builtin_presets(), DATABASE, database_name(), DEFAULT_NAME, every_layout_reads_the_same() (+15 more)

### Community 55 - "chat.rs"
Cohesion: 0.08
Nodes (29): a_new_message_is_cleaned_and_classified(), AQUA, assert_channel(), combat_lines(), COMBAT_STARTS, DEFAULT_DEDUP_WINDOW_SECS, font_path(), general_lines() (+21 more)

### Community 56 - ".new"
Cohesion: 0.12
Nodes (20): a_closed_map_ignores_input(), a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along() (+12 more)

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
Cohesion: 0.15
Nodes (27): assert_all(), assert_generic(), classify(), content_book(), cosmetics(), crafting_stations(), glyph_menus(), guild_bank() (+19 more)

### Community 67 - "WorldMap"
Cohesion: 0.09
Nodes (25): a_click_selects_the_closest_icon_then_the_territory(), a_secondary_click_places_then_removes_a_waypoint(), hidden_layers_are_neither_drawn_nor_clicked(), Icon, IconKey, Custom, Death, Poi (+17 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 69 - "state.rs"
Cohesion: 0.21
Nodes (7): describe(), format_tracker(), Session, Character, TabList, LootrunState, RaidState

### Community 70 - "MapLayer"
Cohesion: 0.11
Nodes (15): layers_toggle_independently(), map(), MapLayer, .ALL, Banks, BossAltars, Caves, Cities (+7 more)

### Community 71 - "api_v3.rs"
Cohesion: 0.10
Nodes (24): a_database_that_changed_is_refused(), ApiItemPage, FIRST, item_database_page_url(), ITEM_DATABASE_URL, ITEM_FIELDS, other_answers_are_not_territories(), page() (+16 more)

### Community 72 - "map_tiles.rs"
Cohesion: 0.24
Nodes (16): a_smaller_budget_applies_at_once(), a_tile_past_the_whole_budget_comes_straight_back(), BYTES_PER_PIXEL, cache(), cache_evicts_as_many_as_the_bytes_need(), cache_evicts_the_least_recently_used_past_its_count(), cache_never_passes_its_budget_or_loses_a_handle(), CachedTile (+8 more)

### Community 73 - "TileKey"
Cohesion: 0.22
Nodes (5): budget_counts_what_the_cache_already_holds(), TileBudget, .HORIZON, TileCache<T>, TileKey

### Community 74 - "Click"
Cohesion: 0.21
Nodes (9): Click, Left, Right, glyph_spell(), L, R, SpellCast, started() (+1 more)

### Community 75 - "StyledText"
Cohesion: 0.20
Nodes (16): a_divider_ends_the_set_bonus(), banner(), divider(), dividers_split_the_lore_into_sections(), glyph_layout_separates_base_health_set_bonuses_and_powders(), in_font(), major_id_icon_in_its_font(), parse_styled() (+8 more)

### Community 76 - "click"
Cohesion: 0.17
Nodes (16): a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), closing_ends_the_interaction_but_keeps_the_view_settings(), free_waypoint_name(), MapEvent, Deselected (+8 more)

### Community 77 - "Meter"
Cohesion: 0.38
Nodes (7): drained(), Meter, meter(), MeterKind, Breath, Either, Sprint

### Community 78 - "Config"
Cohesion: 0.22
Nodes (14): Config, config_path(), data_dir(), data_dir_from(), data_dir_prefers_xdg_then_home_then_temp(), DIR_NAME, FILE_NAME, load() (+6 more)

### Community 79 - "Corner"
Cohesion: 0.18
Nodes (13): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Drag (+5 more)

### Community 81 - "chat_filter.rs"
Cohesion: 0.18
Nodes (17): ChatMessage, format_timestamp(), timestamps_are_the_time_of_day(), colored(), discoveries_are_reported_but_not_from_players(), format_shared_item_summary(), item(), lines_are_stamped_classified_and_filtered() (+9 more)

### Community 82 - "SpellSlot"
Cohesion: 0.18
Nodes (9): CastRecord, casts_are_counted_over_a_minute(), cycles_are_whole_and_do_not_overlap(), SpellComboTracker, SpellSlot, First, Fourth, Second (+1 more)

### Community 83 - "Element"
Cohesion: 0.20
Nodes (8): Element, Air, Earth, Fire, Thunder, Water, powder_special_charges_then_counts_down(), PowderSpecialTracker

### Community 84 - "Region"
Cohesion: 0.14
Nodes (11): nothing_is_visible_through_a_broken_view(), rect_excludes_its_max_edges(), Region, .ALL, Corkus, Gavel, SilentExpanse, Wynn (+3 more)

### Community 85 - ".parse"
Cohesion: 0.14
Nodes (10): all_terms_must_match_across_name_and_lore(), at_prefix_rarity_filter(), empty_and_whitespace_queries(), has_word(), matches_name_and_lore_case_insensitively(), multiple_rarity_filters_match_any(), rarity_matches_whole_word_only(), rarity_prefix_filter_is_case_insensitive() (+2 more)

### Community 86 - "Element"
Cohesion: 0.33
Nodes (6): Element, Air, Earth, Fire, Thunder, Water

### Community 87 - "TradeListing"
Cohesion: 0.33
Nodes (5): Title, TradeListing, TradeSide, Buy, Sell

### Community 88 - "TaxRate"
Cohesion: 0.19
Nodes (8): AskingPrice, break_even_is_the_lowest_price_without_a_loss(), RATES, saturate(), saturate_signed(), TaxRate, Silverbull, Standard

### Community 89 - "TradeHistory"
Cohesion: 0.26
Nodes (5): history_tracks_trades_and_totals(), totals_outlive_the_oldest_trades(), TradeHistory, .CAPACITY, TradeRecord

### Community 90 - ".is_empty"
Cohesion: 0.24
Nodes (4): Filter, ItemFilterQuery, set_items_sort_between_rare_and_legendary(), Sort

### Community 91 - "TradeSide"
Cohesion: 0.21
Nodes (10): LoreFacts, Offer, ordinary_names_are_kept_whole(), parse_duration(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades() (+2 more)

### Community 92 - "WaypointKind"
Cohesion: 0.12
Nodes (12): assign(), parse_bool(), parse_code_point(), parse_float(), parse_int(), parse_string(), WaypointDraft, WaypointKind (+4 more)

### Community 93 - "prefix_glyphs"
Cohesion: 0.40
Nodes (4): prefix_glyphs(), MajorId, split_major_id(), is_font_glyph()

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
Cohesion: 0.14
Nodes (14): is_rank_badges(), prefix_recipient(), RecipientType, Combat, Global, Guild, Info, Local (+6 more)

### Community 100 - "CharacterClass"
Cohesion: 0.18
Nodes (9): archer_sequences_are_inverted(), sequence(), standard_class_sequences(), CharacterClass, Archer, Assassin, Mage, Shaman (+1 more)

### Community 101 - "clean"
Cohesion: 0.27
Nodes (10): a_dangling_code_is_dropped(), clean(), clean_drops_glyphs_and_collapses_spaces(), DUMP, lore(), ordinary_unicode_survives(), removes_legacy_and_hex_codes(), sidebar() (+2 more)

### Community 102 - "TradeStatus"
Cohesion: 0.22
Nodes (9): TradeStatus, Active, Expired, Fulfilled, Sold, finished_listings_have_a_status_badge(), ListingStatuses, remembered_listings_are_bounded() (+1 more)

### Community 104 - "SpellQueue"
Cohesion: 0.33
Nodes (6): SpellQueue, macro_keys(), on_key(), pressed_slot(), slot_of(), tick()

### Community 106 - "3. PUA, fontes et glyphes"
Cohesion: 0.20
Nodes (9): 0. Résumé des points structurants, 3.1 Espacements, 3.2 Fontes déclarées, 3.3 Barre d'action : segments, 3.4 Lore et infobulles (`models/wynnitem/parsing/WynnItemParser`), 3.5 Chat, 3.6 Titres de conteneurs (`models/containers/containers/`), 3. PUA, fontes et glyphes (+1 more)

### Community 107 - "4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)"
Cohesion: 0.20
Nodes (10): 4.1 Réseau, paquets, connexion, 4.2 HUD, 4.3 Écrans et conteneurs, 4.4 Infobulles et items, 4.5 Entrées et actions, 4.6 Chat, 4.7 Monde, entités, rendu 3D, 4.8 Démarrage et accesseurs (+2 more)

### Community 108 - "check"
Cohesion: 0.17
Nodes (13): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), ChatFilter, check(), FilterDecision, Allow, Collapse (+5 more)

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
Cohesion: 0.36
Nodes (5): diagonal_and_combined_pans_are_not_faster(), held_zoom_keeps_the_center(), MapInput, MapKeys, sticks_have_a_dead_zone()

### Community 115 - "StatUnit"
Cohesion: 0.17
Nodes (15): UNITS, count_stars(), parse_leading_value(), parse_trailing_value(), split_number(), split_value(), StatUnit, Per3s (+7 more)

### Community 116 - "Section"
Cohesion: 0.33
Nodes (6): Section, Features, Hud, Inventory, Other, Waypoint

### Community 122 - "Direction"
Cohesion: 0.40
Nodes (5): Direction, Down, Left, Right, Up

## Knowledge Gaps
- **272 isolated node(s):** `Offline`, `Unidentified`, `Bar`, `Left`, `Right` (+267 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 812 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `enrich()` connect `tooltips.rs` to `lib.rs`, `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)`, `ItemDatabase`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **What connects `Offline`, `Unidentified`, `Bar` to the rest of the system?**
  _272 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08116883116883117 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `tooltips.rs`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07540983606557378 - nodes in this community are weakly interconnected._
- **Why does `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Should `lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07704918032786885 - nodes in this community are weakly interconnected._