# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 63 files · ~113,879 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 2964 nodes · 6827 edges · 134 communities (128 shown, 6 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 317 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `8b4797a6`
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
- overlay_editor.rs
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
- world_map_screen.rs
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
- IdentifiedStat
- commands.rs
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
- state.rs
- search.rs
- .visible_tiles
- OverlayEditor
- classify
- WorldMap
- RgbaImage
- EmeraldAmount
- MapLayer
- api_v3.rs
- map_tiles.rs
- TileKey
- .render
- StyledText
- click
- JsonValue
- Config
- Corner
- page
- chat_filter.rs
- WorldMapScreen
- Parser
- Region
- .parse
- Element
- TradeListing
- TaxRate
- TradeHistory
- Test
- TradeSide
- WaypointKind
- .read
- assert_all
- EquipSlot
- TileGrid
- .paint
- Key
- RecipientType
- Profession
- draw_slot
- TradeStatus
- .render_plan
- 1. Models — Items & Gear
- core/dump.rs
- 3. PUA, fontes et glyphes
- 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)
- check
- ChatTab
- .from_title
- 1. Architecture globale et cycle de vie
- TradeFilterPresets
- MapInput
- Element
- StatUnit
- Section
- CharacterClass
- decode_prefix
- 3. `services/itemfilter` — recherche d'items
- .new
- TileRange
- 7. Sources de données externes
- helpers_of_every_kind
- RollGauge
- StyledText
- SpellSlot
- Element
- stat_roll
- features/dump.rs
- Anchor
- from_mod_text
- clean
- Direction

## God Nodes (most connected - your core abstractions)
1. `WynnItem` - 54 edges
2. `ContainerKind` - 53 edges
3. `StyledText` - 51 edges
4. `WorldMap` - 42 edges
5. `MapCamera` - 38 edges
6. `OverlayEditor` - 35 edges
7. `JsonValue` - 34 edges
8. `WynnState` - 33 edges
9. `parse()` - 32 edges
10. `Waypoint` - 32 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `parse_emerald_pouch()` --calls--> `parse_tier()`  [INFERRED]
  src/core/emeralds.rs → src/core/items.rs
- `overlay_rows()` --calls--> `tracker()`  [INFERRED]
  src/features/hud.rs → src/core/emeralds.rs
- `split_major_id()` --calls--> `is_font_glyph()`  [INFERRED]
  src/core/items.rs → src/core/text_strip.rs
- `glyph_layout_needs_no_formatting_codes()` --calls--> `strip_codes()`  [INFERRED]
  src/core/items.rs → src/core/text_strip.rs

## Import Cycles
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (134 total, 6 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.08
Nodes (49): ActionBar, awakened_charge(), banner(), classic_line(), cleaned_line_reads_by_position(), click_word(), Coordinates, coordinates() (+41 more)

### Community 1 - "WynnState"
Cohesion: 0.16
Nodes (16): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), ActionBarLine, Plain, Styled, badge_joins_world_and_quest(), demo_shows_offline_and_never_over_real_values(), on_wynn() (+8 more)

### Community 2 - "AGENTS.md"
Cohesion: 0.29
Nodes (5): Wynntils Horizon, Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 3 - "hud.rs"
Cohesion: 0.07
Nodes (45): Bar, BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, combined_panel_stacks_every_row(), content_size(), draw() (+37 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.11
Nodes (16): Click, Left, Right, L, R, anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown() (+8 more)

### Community 5 - "lib.rs"
Cohesion: 0.06
Nodes (12): MapAction, AddWaypoint, ActiveModScreen, HudEditor, None, WorldMap, EYE_HEIGHT, player_position() (+4 more)

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.11
Nodes (18): a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), ItemDatabase, LISTED, Listing<'a>, live_stat_names_are_the_canonical_ones() (+10 more)

### Community 8 - "WynnCommand"
Cohesion: 0.09
Nodes (26): commands_change_the_state(), WynnCommand, ApiRefresh, ChatTab, Chests, Demo, Dps, Dump (+18 more)

### Community 10 - "config.rs"
Cohesion: 0.12
Nodes (29): a_malformed_header_does_not_leak_into_the_previous_section(), awkward_names_round_trip(), custom(), default_round_trips(), defaults(), every_setting_round_trips(), extreme_positions_round_trip(), finite_or() (+21 more)

### Community 11 - "overlay_editor.rs"
Cohesion: 0.09
Nodes (41): DPS, HANDLE_REACH, NUDGE_STEP, QUEST, a_click_and_other_buttons_change_nothing(), a_corner_of_the_selection_resizes(), arrows_nudge_and_r_resets(), BACKDROP (+33 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (45): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+37 more)

### Community 13 - "json.rs"
Cohesion: 0.14
Nodes (10): integers_are_whole_and_in_range(), MAX_DEPTH, members_keep_their_order_and_the_last_duplicate_wins(), nested_containers(), number(), numbers(), parse(), string() (+2 more)

### Community 14 - "Waypoint"
Cohesion: 0.11
Nodes (22): add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances(), distances_do_not_overflow() (+14 more)

### Community 15 - "api_sync.rs"
Cohesion: 0.12
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 16 - "items.rs"
Cohesion: 0.07
Nodes (42): assert_glyph_wand(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS, EMBLEM_FONTS, emerald_pouch() (+34 more)

### Community 17 - "draw_bar"
Cohesion: 0.22
Nodes (14): badges(), bar_shows_the_placeholder_or_the_text_inside_itself(), draw_badge(), draw_bar(), draw_border(), draw_lock(), draw_marks(), draw_rarity() (+6 more)

### Community 18 - "core/styled_text.rs"
Cohesion: 0.16
Nodes (19): codes_start_from_the_base_and_keep_its_font(), colored(), colors_are_names_or_hex(), colors_end_decorations_and_reset_ends_all(), debug_runs_show_each_style(), DIVIDER, font_matches(), fonts_are_found_by_identifier_or_end() (+11 more)

### Community 19 - "ItemKind"
Cohesion: 0.11
Nodes (24): build(), emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch (+16 more)

### Community 20 - "Rarity"
Cohesion: 0.12
Nodes (13): name_rarity(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic, rarity_names_round_trip() (+5 more)

### Community 21 - "SearchBox"
Cohesion: 0.17
Nodes (10): caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), filled(), focus_keeps_the_text(), is_typable(), refuses_untypable_characters_and_overlong_text() (+2 more)

### Community 22 - "item_encoding.rs"
Cohesion: 0.11
Nodes (35): AREA_A, AREA_B, decode(), encode(), EncodedItem, encoding_cuts_what_exceeds_the_limits(), every_byte_pair_and_single_byte_round_trips(), every_truncation_is_rejected() (+27 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - ".read"
Cohesion: 0.17
Nodes (11): LoreSection, LoreSectionKind, BaseStats, Footer, Header, Identifications, MajorIds, Powders (+3 more)

### Community 25 - "tab_list.rs"
Cohesion: 0.19
Nodes (12): character(), class_and_level(), class_and_level_on_one_line(), find_world(), global_world(), is_world_id(), labelled_character(), NONE (+4 more)

### Community 26 - "containers.rs"
Cohesion: 0.05
Nodes (39): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_ERROR (+31 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.27
Nodes (5): cancel_if(), clear_rect(), container_kind(), ContainerSearch, contains()

### Community 28 - "draw_slot"
Cohesion: 0.50
Nodes (5): Badge, badge(), Tier, Unidentified, queued_marks_are_drawn_once_with_the_dim_first()

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.05
Nodes (39): 0. Architecture commune, 1. Inventaire des Features (`features`), 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`) (+31 more)

### Community 30 - "open_bar"
Cohesion: 0.25
Nodes (8): clicks_on_the_bar_are_taken_with_their_release(), closing_the_screen_keeps_the_query(), each_taken_button_keeps_its_own_release(), focused_bar_takes_every_key(), open_bar(), overall_filters_use_the_estimated_roll(), typed_filters_find_parsed_items(), unfocused_bar_takes_only_its_shortcut()

### Community 31 - "world_map_screen.rs"
Cohesion: 0.08
Nodes (23): BAR, BAR_HEIGHT, CANVAS, GRID, GRID_TEXT, ICON_REACH, LABEL_HEIGHT, LABEL_PADDING (+15 more)

### Community 32 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.18
Nodes (11): 2.10 `wrappedscreen/WrappedScreenHandler`, 2.1 `actionbar/ActionBarHandler`, 2.2 `bossbar/BossBarHandler`, 2.3 `chat/ChatHandler` + `command/CommandHandler`, 2.4 `container/ContainerQueryHandler`, 2.5 `item/ItemHandler`, 2.6 `labels/LabelHandler`, 2.7 `particle/ParticleHandler` (+3 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.13
Nodes (14): 0. Architecture, 2. Models — Personnage, combat, monde, 4. `services/itemweight`, 5.1 `services/map`, 5.2 `services/mapdata` (nouveau modèle déclaratif), 5. Carte, 6. Autres services, 8. Pistes pour le portage Rust (wynntils-horizon) (+6 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (37): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+29 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.18
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.12
Nodes (41): ItemCache, append(), append_colored(), append_comparison(), appends_ranges_and_the_overall_roll(), colored(), compare_with_equipped(), compared() (+33 more)

### Community 37 - "item_cache.rs"
Cohesion: 0.16
Nodes (14): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprint_styled(), fingerprints_tell_every_text_apart(), Fnv1a, .PRIME, gives_what_the_parser_does() (+6 more)

### Community 38 - "sync.rs"
Cohesion: 0.16
Nodes (13): Connection, Offline, Other, Wynncraft, accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host() (+5 more)

### Community 39 - "emeralds.rs"
Cohesion: 0.16
Nodes (17): a_clock_stepping_back_is_harmless(), EMERALDS, Gain, old_gains_leave_the_window(), pauses_freeze_the_clock(), RateKind, CombatXp, Emeralds (+9 more)

### Community 40 - "territories.rs"
Cohesion: 0.08
Nodes (30): ActiveWar, bar(), CELL, counts_down_and_replaces_queued_wars(), detects_entering_and_leaving(), estimates_the_time_to_kill_until_the_war_ends(), finds_territories_across_cells_and_negative_coordinates(), last_word() (+22 more)

### Community 41 - "chest_tracker.rs"
Cohesion: 0.05
Nodes (39): a_second_mythic_from_one_chest_is_not_a_streak(), ChestStats, ChestTier, .ALL, RewardChest, Tier1, Tier2, Tier3 (+31 more)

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
Cohesion: 0.46
Nodes (7): lower_is_better(), range_of(), IdentifiedStat, ItemSpec, range(), StatRange, range_of()

### Community 49 - "commands.rs"
Cohesion: 0.11
Nodes (21): EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX, chest_lines(), dps_lines(), emerald_lines(), emerald_value(), emerald_values() (+13 more)

### Community 50 - "quests.rs"
Cohesion: 0.10
Nodes (24): after_at(), bracketed(), Coords, coords(), counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind (+16 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.10
Nodes (30): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), EMERALDS, from_toml(), is_overlay_header() (+22 more)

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
Cohesion: 0.06
Nodes (56): a_new_message_is_cleaned_and_classified(), a_prefix_after_words_is_not_one(), AQUA, assert_channel(), captured_text_that_is_not_chat_is_info(), channel_prefixes_need_their_colour(), classify(), classify_styled() (+48 more)

### Community 56 - ".new"
Cohesion: 0.13
Nodes (19): a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along(), dragging_moves_the_map_with_the_mouse() (+11 more)

### Community 57 - "Test"
Cohesion: 0.17
Nodes (10): WynnItem, can_reroll(), Filter, kind_words(), normalize(), normalized(), rarity_rank(), set_items_sort_between_rare_and_legendary() (+2 more)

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
Cohesion: 0.20
Nodes (21): a_change_of_viewport_ends_the_drag(), a_click_or_a_drag_back_changes_nothing(), a_tiny_overlay_can_still_be_moved(), assert_rect(), cancelling_a_drag_restores_the_overlay(), changing_the_anchor_keeps_the_place(), drag(), dragging_moves_and_reanchors() (+13 more)

### Community 62 - "state.rs"
Cohesion: 0.11
Nodes (21): Awakened, awakened(), drained(), framed(), Meter, meter(), MeterKind, Breath (+13 more)

### Community 63 - "search.rs"
Cohesion: 0.18
Nodes (23): check_item(), filters_numbers_with_every_operator(), filters_stats_by_any_of_their_names(), filters_text_keys(), filters_the_other_keys(), filters_the_overall_roll(), filters_with_the_stat_key(), helmet() (+15 more)

### Community 64 - ".visible_tiles"
Cohesion: 0.16
Nodes (16): a_tile_the_viewport_only_touches_is_not_visible(), Camera, camera_is_centered_and_round_trips(), close(), full_hd_view_fits_the_horizon_budget(), grid(), grid_refuses_sizes_and_levels_it_cannot_halve_or_hold(), level_keeps_a_texel_for_every_pixel() (+8 more)

### Community 65 - "OverlayEditor"
Cohesion: 0.14
Nodes (9): clamp(), clean_length(), clean_scale(), clean_viewport(), finite_or(), OverlayEditor, OverlaySpec, resets_everything_but_custom_overlays() (+1 more)

### Community 66 - "classify"
Cohesion: 0.38
Nodes (6): classify(), content_book(), glyph_menus(), loot_chests_of_every_tier(), screens_without_a_title(), trade_market_pages()

### Community 67 - "WorldMap"
Cohesion: 0.12
Nodes (15): a_secondary_click_places_then_removes_a_waypoint(), closing_ends_the_interaction_but_keeps_the_view_settings(), hidden_layers_are_neither_drawn_nor_clicked(), map(), MapPoi, MapTerritory, names(), new_places_are_searched_too() (+7 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 69 - "EmeraldAmount"
Cohesion: 0.12
Nodes (17): compact_and_full(), EmeraldAmount, EmeraldParts, parse(), parse_emerald_pouch(), ParseEmeraldError, pouch(), pouch_amount() (+9 more)

### Community 70 - "MapLayer"
Cohesion: 0.13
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

### Community 74 - ".render"
Cohesion: 0.22
Nodes (7): draw_bar(), draw_grid(), draw_labels(), draw_player(), draw_territory(), fill_on_screen(), Recorder

### Community 75 - "StyledText"
Cohesion: 0.21
Nodes (16): a_divider_ends_the_set_bonus(), banner(), divider(), dividers_split_the_lore_into_sections(), glyph_layout_separates_base_health_set_bonuses_and_powders(), in_font(), major_id_icon_in_its_font(), parse_styled() (+8 more)

### Community 76 - "click"
Cohesion: 0.18
Nodes (15): a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), free_waypoint_name(), MapEvent, Deselected, Selected (+7 more)

### Community 77 - "JsonValue"
Cohesion: 0.20
Nodes (8): JsonValue, Array, Bool, Null, Number, Object, String, Listing

### Community 78 - "Config"
Cohesion: 0.16
Nodes (14): Config, config_path(), data_dir(), data_dir_from(), data_dir_prefers_xdg_then_home_then_temp(), DIR_NAME, FILE_NAME, load() (+6 more)

### Community 79 - "Corner"
Cohesion: 0.18
Nodes (12): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Drag (+4 more)

### Community 80 - "page"
Cohesion: 0.22
Nodes (10): a_database_that_changed_is_refused(), ApiItemPage, item_database_page_url(), ItemPages, merging_settles_names_over_all_pages(), page(), page_urls_start_at_one(), pages_are_requested_until_none_is_missing() (+2 more)

### Community 81 - "chat_filter.rs"
Cohesion: 0.14
Nodes (21): ChatMessage, FilterDecision, Allow, Collapse, Hide, format_timestamp(), timestamps_are_the_time_of_day(), colored() (+13 more)

### Community 82 - "WorldMapScreen"
Cohesion: 0.15
Nodes (16): a_left_drag_pans_until_released(), a_right_click_asks_for_a_waypoint_there(), assert_near(), bars_and_other_buttons_do_nothing(), drawn(), draws_the_layers_and_what_is_hovered(), keys_zoom_center_and_toggle_layers(), middle() (+8 more)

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

### Community 90 - "Test"
Cohesion: 0.14
Nodes (15): fits_pattern(), ItemFilterQuery, parse_number(), parse_numbers(), parse_text(), patterns_do_not_overlap(), Test, Any (+7 more)

### Community 91 - "TradeSide"
Cohesion: 0.21
Nodes (10): LoreFacts, Offer, ordinary_names_are_kept_whole(), parse_duration(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades() (+2 more)

### Community 92 - "WaypointKind"
Cohesion: 0.24
Nodes (7): assign(), parse_bool(), parse_code_point(), parse_float(), parse_int(), parse_string(), WaypointDraft

### Community 93 - ".read"
Cohesion: 0.14
Nodes (16): count_stars(), decode_banners(), is_requirement(), LoreFacts, MajorId, parse_combat_level(), parse_durability(), parse_fraction() (+8 more)

### Community 94 - "assert_all"
Cohesion: 0.18
Nodes (22): assert_all(), assert_generic(), cosmetics(), crafting_stations(), guild_bank(), GUILD_LOGS, guild_menus(), INVENTORY_SCREEN (+14 more)

### Community 95 - "EquipSlot"
Cohesion: 0.18
Nodes (9): EquipSlot, Boots, Bracelet, Chestplate, Helmet, Leggings, Necklace, Ring (+1 more)

### Community 96 - "TileGrid"
Cohesion: 0.23
Nodes (4): texels_and_world_positions_round_trip(), TileGrid, .MAX_LEVEL, .MAX_TILE_SIZE

### Community 97 - ".paint"
Cohesion: 0.21
Nodes (3): handle(), outline(), Recorder

### Community 98 - "Key"
Cohesion: 0.15
Nodes (13): Key, Kind, Level, Name, Overall, Powders, PowderSlots, Rarity (+5 more)

### Community 99 - "RecipientType"
Cohesion: 0.14
Nodes (13): RecipientType, Combat, Global, Guild, Info, Local, Loot, NpcDialogue (+5 more)

### Community 100 - "Profession"
Cohesion: 0.15
Nodes (13): Profession, Alchemism, Armouring, Cooking, Farming, Fishing, Jeweling, Mining (+5 more)

### Community 101 - "draw_slot"
Cohesion: 0.25
Nodes (6): bar_is_above_the_panel_and_inside_the_window(), bar_rect(), border_shows_errors_until_they_are_fixed(), draw_slot(), is_locked(), only_real_slots_are_locked()

### Community 102 - "TradeStatus"
Cohesion: 0.20
Nodes (10): TradeStatus, Active, Expired, Fulfilled, Sold, finished_listings_have_a_status_badge(), ListingStatuses, remembered_listings_are_bounded() (+2 more)

### Community 103 - ".render_plan"
Cohesion: 0.11
Nodes (15): a_click_selects_the_closest_icon_then_the_territory(), Icon, IconKey, Custom, Death, Poi, Quest, MapTarget (+7 more)

### Community 104 - "1. Models — Items & Gear"
Cohesion: 0.22
Nodes (9): 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`), 1.8 Trade Market (`models.trademarket`) (+1 more)

### Community 105 - "core/dump.rs"
Cohesion: 0.29
Nodes (17): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, non_ascii_codepoints(), render() (+9 more)

### Community 106 - "3. PUA, fontes et glyphes"
Cohesion: 0.20
Nodes (9): 0. Résumé des points structurants, 3.1 Espacements, 3.2 Fontes déclarées, 3.3 Barre d'action : segments, 3.4 Lore et infobulles (`models/wynnitem/parsing/WynnItemParser`), 3.5 Chat, 3.6 Titres de conteneurs (`models/containers/containers/`), 3. PUA, fontes et glyphes (+1 more)

### Community 107 - "4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)"
Cohesion: 0.20
Nodes (10): 4.1 Réseau, paquets, connexion, 4.2 HUD, 4.3 Écrans et conteneurs, 4.4 Infobulles et items, 4.5 Entrées et actions, 4.6 Chat, 4.7 Monde, entités, rendu 3D, 4.8 Démarrage et accesseurs (+2 more)

### Community 108 - "check"
Cohesion: 0.14
Nodes (17): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), ChatChannel, Combat, General, Guild, Loot (+9 more)

### Community 109 - "ChatTab"
Cohesion: 0.24
Nodes (9): ChatTab, All, Guild, LootCombat, Party, System, Whispers, chat_tabs() (+1 more)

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
Cohesion: 0.26
Nodes (6): a_closed_map_ignores_input(), diagonal_and_combined_pans_are_not_faster(), MapInput, MapKeys, scrolling_zooms_at_the_cursor(), sticks_have_a_dead_zone()

### Community 114 - "Element"
Cohesion: 0.25
Nodes (8): Element, Air, .ALL, Earth, Fire, Thunder, Water, Powder

### Community 115 - "StatUnit"
Cohesion: 0.20
Nodes (10): Identification, UNITS, StatUnit, Per3s, Per4s, Per5s, Percent, Raw (+2 more)

### Community 116 - "Section"
Cohesion: 0.33
Nodes (6): Section, Features, Hud, Inventory, Other, Waypoint

### Community 117 - "CharacterClass"
Cohesion: 0.17
Nodes (11): CharacterClass, Archer, Assassin, Mage, Shaman, Warrior, macro_keys(), on_key() (+3 more)

### Community 119 - "3. `services/itemfilter` — recherche d'items"
Cohesion: 0.40
Nodes (5): 3.1 Grammaire, 3.2 Logique, 3.3 Types de filtres (ordre d'essai par type de valeur), 3.4 Stat providers (nom = classe sans `StatProvider`, en lowerCamel), 3. `services/itemfilter` — recherche d'items

### Community 122 - "7. Sources de données externes"
Cohesion: 0.40
Nodes (5): 7.1 Wynncraft (API v3 officielle), 7.2 Athena (`https://athena.wynntils.com`), 7.3 Données statiques (`https://cdn.wynntils.com/static/`), 7.4 Autres, 7. Sources de données externes

### Community 124 - "RollGauge"
Cohesion: 0.40
Nodes (3): gauges(), RollGauge, .STAGES

### Community 125 - "StyledText"
Cohesion: 0.20
Nodes (3): plain_text_keeps_its_codes(), StyledPart, StyledText

### Community 126 - "SpellSlot"
Cohesion: 0.20
Nodes (9): CastRecord, casts_are_counted_over_a_minute(), cycles_are_whole_and_do_not_overlap(), SpellComboTracker, SpellSlot, First, Fourth, Second (+1 more)

### Community 127 - "Element"
Cohesion: 0.18
Nodes (8): Element, Air, Earth, Fire, Thunder, Water, powder_special_charges_then_counts_down(), PowderSpecialTracker

### Community 128 - "stat_roll"
Cohesion: 0.16
Nodes (13): a_fixed_stat_is_perfect(), overall_roll(), overall_roll_averages_only_what_rolls(), quality_and_stars_change_at_their_thresholds(), RollQuality, Average, BelowAverage, Good (+5 more)

### Community 129 - "features/dump.rs"
Cohesion: 0.29
Nodes (7): InventorySlotDump, capture(), dump_text(), held_item_dump(), inventory_slot_dump(), run(), write_to_temp()

### Community 130 - "Anchor"
Cohesion: 0.15
Nodes (11): Anchor, .ALL, BottomCenter, BottomLeft, BottomRight, Center, MiddleLeft, MiddleRight (+3 more)

### Community 131 - "from_mod_text"
Cohesion: 0.36
Nodes (9): children_inherit_what_they_dont_set(), codes_end_with_their_component(), deep_nesting_is_read(), from_mod_text(), inherit(), parts(), reads_the_characters_plain_does(), styled() (+1 more)

### Community 132 - "clean"
Cohesion: 0.27
Nodes (10): a_dangling_code_is_dropped(), clean(), clean_drops_glyphs_and_collapses_spaces(), DUMP, lore(), ordinary_unicode_survives(), removes_legacy_and_hex_codes(), sidebar() (+2 more)

### Community 133 - "Direction"
Cohesion: 0.40
Nodes (5): Direction, Down, Left, Right, Up

## Knowledge Gaps
- **284 isolated node(s):** `Woodcutting`, `Mining`, `Fishing`, `Farming`, `Alchemism` (+279 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 865 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `enrich()` connect `tooltips.rs` to `lib.rs`, `rolls.rs`, `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)`?**
  _High betweenness centrality (0.099) - this node is a cross-community bridge._
- **What connects `Woodcutting`, `Mining`, `Fishing` to the rest of the system?**
  _284 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08051948051948052 - nodes in this community are weakly interconnected._
- **Why does `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.099) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07344632768361582 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `tooltips.rs`?**
  _High betweenness centrality (0.099) - this node is a cross-community bridge._
- **Should `core/spell_cast.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11396011396011396 - nodes in this community are weakly interconnected._