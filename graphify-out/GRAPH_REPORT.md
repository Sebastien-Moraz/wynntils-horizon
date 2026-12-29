# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 79 files · ~162,333 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 4261 nodes · 10104 edges · 170 communities (164 shown, 6 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 475 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `38a9986a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- actionbar.rs
- WynnState
- AGENTS.md
- hud.rs
- CharacterClass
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
- territory_sync.rs
- items.rs
- draw_bar
- StyledText
- ItemKind
- Rarity
- SearchBox
- item_encoding.rs
- AttackSpeed
- WynntilsMod
- tab_list.rs
- containers.rs
- ContainerSearch
- ws_sync.rs
- 1. Inventaire des Features (`features`)
- combat_qol.rs
- world_map_screen.rs
- 1. Architecture globale et cycle de vie
- Référence Wynntils (Java) — Partie 2 : Models & Services
- ContainerKind
- sidebar.rs
- tooltips.rs
- item_cache.rs
- core/mod.rs
- emeralds.rs
- territories.rs
- ChestStats
- 1. Invariants de conception de Wynntils Java (Artemis)
- wynn_menu.rs
- Roadmap — Wynntils Horizon
- Backlog des tâches — Wynntils Horizon
- Wynntils Horizon — Agent Guide
- Architecture — Wynntils Horizon
- png_decode.rs
- commands.rs
- quest_compass.rs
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
- inventory_extras.rs
- search.rs
- .visible_tiles
- OverlayEditor
- chat_extras.rs
- WorldMap
- RgbaImage
- EmeraldAmount
- MapLayer
- api_v3.rs
- map_tiles.rs
- TileKey
- .render
- parse_styled
- click
- JsonValue
- profiles.rs
- Corner
- Waypoint
- chat_filter.rs
- .world_at
- Parser
- Region
- .parse
- Element
- TradeListing
- TaxRate
- TradeHistory
- Key
- TradeSide
- trade_market_ui.rs
- .read
- assert_all
- EquipSlot
- map_tile_loader.rs
- .paint
- tm_sales.rs
- RecipientType
- Profession
- BankKind
- TradeStatus
- .render_plan
- 1. Models — Items & Gear
- features/mod.rs
- quests.rs
- item_guess.rs
- check
- ChatTab
- .from_title
- Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets
- TradeFilterPresets
- MapInput
- item_guide.rs
- StatUnit
- draw_quick_filters
- lootrun_manager.rs
- MapTileLoader
- .draw
- world_render.rs
- Button
- TradeMarketState
- DiscoveryTracker
- RollGauge
- Deal
- api_sync.rs
- .draw_tiles
- seen
- live_trackers.rs
- Anchor
- Profession
- clean
- SpellSlot
- MenuAction
- GearType
- ItemFilterQuery
- .parse
- 6. Autres services
- TerritoryStyle
- .screen_of
- .new
- Shared
- ItemGuideScreen
- ItemGuessIndex
- ProfessionTracker
- page
- FakeHost
- 2. Les 11 Handlers (`handlers/`)
- config_store.rs
- BombTracker
- category_chips
- .draw
- LootrunSubcommand
- WaypointKind
- RarityFilter
- .draw_details
- .open
- CategoryFilter
- Section
- BombKind
- TerritoryAlertTracker
- 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)
- Element
- split_value
- 3. Conteneurs, inventaire, marché
- decode_prefix
- sync.rs
- slot_bar
- Section

## God Nodes (most connected - your core abstractions)
1. `Shared` - 73 edges
2. `ContainerKind` - 63 edges
3. `WynnItem` - 62 edges
4. `WynnCommand` - 56 edges
5. `StyledText` - 55 edges
6. `Waypoint` - 52 edges
7. `WynnState` - 49 edges
8. `WorldMapScreen` - 43 edges
9. `JsonValue` - 43 edges
10. `WorldMap` - 42 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `parse_bomb_bell()` --calls--> `clean()`  [INFERRED]
  src/features/chat_extras.rs → src/features/ws_sync.rs
- `parse_territory_event()` --calls--> `clean()`  [INFERRED]
  src/features/chat_extras.rs → src/features/ws_sync.rs
- `extract_chat_coords()` --calls--> `extract_coords()`  [INFERRED]
  src/features/chat_extras.rs → src/core/quests.rs
- `extract_chat_coords()` --calls--> `clean()`  [INFERRED]
  src/features/chat_extras.rs → src/features/ws_sync.rs

## Import Cycles
- 2-file cycle: `src/features/map_tile_loader.rs -> src/features/world_map_screen.rs -> src/features/map_tile_loader.rs`
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (170 total, 6 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.06
Nodes (67): ActionBar, Awakened, awakened_charge(), awakened(), banner(), classic_line(), cleaned_line_reads_by_position(), Click (+59 more)

### Community 1 - "WynnState"
Cohesion: 0.09
Nodes (25): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), ActionBarLine, Plain, Styled, badge_joins_world_and_quest(), Connection, Offline (+17 more)

### Community 2 - "AGENTS.md"
Cohesion: 0.29
Nodes (5): Wynntils Horizon, Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 3 - "hud.rs"
Cohesion: 0.06
Nodes (66): Bar, HudView, activity_rows(), ALERT_TEXT, BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH (+58 more)

### Community 4 - "CharacterClass"
Cohesion: 0.08
Nodes (22): anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS, sequence(), set_interval_updates_spacing_and_clamps(), SpellQueue (+14 more)

### Community 5 - "lib.rs"
Cohesion: 0.07
Nodes (10): add_price_lines(), BANK_PAGE_TICKS, EMERALD_TICKS, EYE_HEIGHT, LEFT_BUTTON, MAX_SHARED_ITEMS, MENTION_SOUND, PROFESSION_HUD_MS (+2 more)

### Community 6 - "world_render.rs"
Cohesion: 0.14
Nodes (28): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), finds_chests_within_an_inclusive_radius(), finds_the_nearest_point(), length_needs_two_points() (+20 more)

### Community 7 - "rolls.rs"
Cohesion: 0.07
Nodes (33): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), ItemDatabase, LISTED, Listing<'a> (+25 more)

### Community 8 - "WynnCommand"
Cohesion: 0.05
Nodes (52): commands_change_the_state(), wave_six_paths(), WynnCommand, Alerts, ApiRefresh, BankClear, BankList, BankName (+44 more)

### Community 10 - "config.rs"
Cohesion: 0.10
Nodes (33): a_malformed_header_does_not_leak_into_the_previous_section(), assign(), awkward_names_round_trip(), custom(), default_round_trips(), defaults(), every_setting_round_trips(), extreme_positions_round_trip() (+25 more)

### Community 11 - "overlay_editor.rs"
Cohesion: 0.08
Nodes (43): DPS, HANDLE_REACH, NUDGE_STEP, QUEST, a_click_and_other_buttons_change_nothing(), a_corner_of_the_selection_resizes(), arrows_nudge_and_r_resets(), BACKDROP (+35 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (46): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+38 more)

### Community 13 - "json.rs"
Cohesion: 0.14
Nodes (10): integers_are_whole_and_in_range(), MAX_DEPTH, members_keep_their_order_and_the_last_duplicate_wins(), nested_containers(), number(), numbers(), parse(), string() (+2 more)

### Community 14 - "Waypoint"
Cohesion: 0.14
Nodes (14): add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances(), distances_do_not_overflow() (+6 more)

### Community 15 - "territory_sync.rs"
Cohesion: 0.11
Nodes (21): a_download_is_cached_and_loaded_back(), a_failed_download_keeps_the_territories_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), CACHE_FILE, cache_path(), CACHE_TTL, convert() (+13 more)

### Community 16 - "items.rs"
Cohesion: 0.07
Nodes (42): assert_glyph_wand(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS, EMBLEM_FONTS, emerald_pouch() (+34 more)

### Community 17 - "draw_bar"
Cohesion: 0.17
Nodes (16): badges(), bar_shows_the_placeholder_or_the_text_inside_itself(), border_shows_errors_until_they_are_fixed(), draw_badge(), draw_bar(), draw_border(), draw_lock(), draw_marks() (+8 more)

### Community 18 - "StyledText"
Cohesion: 0.06
Nodes (55): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, InventorySlotDump, non_ascii_codepoints() (+47 more)

### Community 19 - "ItemKind"
Cohesion: 0.11
Nodes (24): build(), emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch (+16 more)

### Community 20 - "Rarity"
Cohesion: 0.13
Nodes (12): name_rarity(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic, rarity_names_round_trip() (+4 more)

### Community 21 - "SearchBox"
Cohesion: 0.17
Nodes (10): caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), filled(), focus_keeps_the_text(), is_typable(), refuses_untypable_characters_and_overlong_text() (+2 more)

### Community 22 - "item_encoding.rs"
Cohesion: 0.11
Nodes (35): AREA_A, AREA_B, decode(), encode(), EncodedItem, encoding_cuts_what_exceeds_the_limits(), every_byte_pair_and_single_byte_round_trips(), every_truncation_is_rejected() (+27 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 25 - "tab_list.rs"
Cohesion: 0.15
Nodes (14): describe(), Character, character(), class_and_level(), class_and_level_on_one_line(), find_world(), global_world(), is_world_id() (+6 more)

### Community 26 - "containers.rs"
Cohesion: 0.04
Nodes (55): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_ERROR (+47 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.17
Nodes (8): cancel_if(), clear_rect(), container_kind(), ContainerSearch, contains(), kind_of(), screens_are_told_apart_by_menu_and_title(), TypedQuery

### Community 28 - "ws_sync.rs"
Cohesion: 0.06
Nodes (47): a_closed_connection_is_reported_and_not_reopened(), a_connection_unknown_to_the_host_is_given_up(), a_new_message_replaces_the_peer(), bad_messages_are_refused(), bad_urls_are_refused(), BROADCAST_INTERVAL_MS, broadcasts_are_two_seconds_apart(), connected() (+39 more)

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.12
Nodes (17): 1. Inventaire des Features (`features`), `features.chat`, `features.combat`, `features.commands`, `features.debug`, `features.embellishments`, `features.inventory`, `features.map` (+9 more)

### Community 30 - "combat_qol.rs"
Cohesion: 0.05
Nodes (36): BANDS, chest_has_valuables(), chest_valuables_are_mythics_fableds_and_favorites(), DEFAULT_LOW_HP_THRESHOLD, DEFAULT_POTION_THRESHOLD, draw_edges(), draw_vignettes(), drawn() (+28 more)

### Community 31 - "world_map_screen.rs"
Cohesion: 0.06
Nodes (54): a_focused_search_takes_the_keys(), a_gamepad_pans_and_marks_the_middle(), a_left_drag_pans_until_released(), ALT, assert_near(), BAR, BAR_HEIGHT, bars_and_other_buttons_do_nothing() (+46 more)

### Community 32 - "1. Architecture globale et cycle de vie"
Cohesion: 0.11
Nodes (17): 0. Résumé des points structurants, 1.1 `core/WynntilsMod`, 1.2 `core/components/`, 1.3 `core/consumers/`, 1.4 `core/persisted/`, 1.5 `core/text/`, 1.6 `core/net/`, 1.7 Bus d'événements, connexion, threads (+9 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.10
Nodes (19): 0. Architecture, 2. Models — Personnage, combat, monde, 3.1 Grammaire, 3.2 Logique, 3.3 Types de filtres (ordre d'essai par type de valeur), 3.4 Stat providers (nom = classe sans `StatProvider`, en lowerCamel), 3. `services/itemfilter` — recherche d'items, 4. `services/itemweight` (+11 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (38): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+30 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.18
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.10
Nodes (46): ItemCache, a_box_name_keeps_its_rarity_color(), add_guess_lines(), append(), append_colored(), append_comparison(), appends_ranges_and_the_overall_roll(), colored() (+38 more)

### Community 37 - "item_cache.rs"
Cohesion: 0.15
Nodes (14): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprint_styled(), fingerprints_tell_every_text_apart(), Fnv1a, .PRIME, gives_what_the_parser_does() (+6 more)

### Community 38 - "core/mod.rs"
Cohesion: 0.43
Nodes (5): accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host(), refuses_other_addresses()

### Community 39 - "emeralds.rs"
Cohesion: 0.16
Nodes (17): a_clock_stepping_back_is_harmless(), EMERALDS, Gain, old_gains_leave_the_window(), pauses_freeze_the_clock(), RateKind, CombatXp, Emeralds (+9 more)

### Community 40 - "territories.rs"
Cohesion: 0.08
Nodes (29): ActiveWar, bar(), CELL, counts_down_and_replaces_queued_wars(), detects_entering_and_leaving(), estimates_the_time_to_kill_until_the_war_ends(), finds_territories_across_cells_and_negative_coordinates(), last_word() (+21 more)

### Community 41 - "ChestStats"
Cohesion: 0.09
Nodes (19): a_second_mythic_from_one_chest_is_not_a_streak(), ChestStats, ChestTier, .ALL, RewardChest, Tier1, Tier2, Tier3 (+11 more)

### Community 42 - "1. Invariants de conception de Wynntils Java (Artemis)"
Cohesion: 0.12
Nodes (16): 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon), 1.1 `StyledText` : ne jamais détruire le style avant de parser, 1.2 `ItemHandler` : parser une seule fois, annoter l'instance, 1.3 `ActionBarHandler` : découpage par font et par segments, 1.4 `ChatHandler` & `RecipientType` : classification par signature de rendu, 1.5 `ContainerModel` : typage explicite des écrans, 1.6 `ItemFilterService` : langage de requête typé sur le modèle, 1.7 `Overlay`, `InfoBoxOverlay`, `BarOverlay` & tooltips (+8 more)

### Community 43 - "wynn_menu.rs"
Cohesion: 0.06
Nodes (43): ACCENT, BACKDROP, BAR, BUTTON_HEIGHT, DESCRIBED_ROW_HEIGHT, DIMMED, export_config_file(), export_config_file_in() (+35 more)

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

### Community 48 - "png_decode.rs"
Cohesion: 0.06
Nodes (78): adler32(), alpha_unless(), an_unknown_filter_is_refused(), Bits, Bits<'a>, BitWriter, broken_compression_is_refused(), broken_palettes_are_refused() (+70 more)

### Community 49 - "commands.rs"
Cohesion: 0.09
Nodes (28): bank_pages_are_a_number_then_a_name(), chest_lines(), dps_lines(), emerald_lines(), emerald_value(), emerald_values(), format_chests(), format_dps() (+20 more)

### Community 50 - "quest_compass.rs"
Cohesion: 0.10
Nodes (29): a_quest_waypoint_set_elsewhere_is_kept(), an_unreadable_file_is_not_overwritten(), arrows_are_relative_to_the_yaw(), at(), canonical(), cardinals_follow_minecraft_axes(), chat_formatters(), compass_line_ignores_height() (+21 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.09
Nodes (33): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), Drag, EMERALDS, from_toml() (+25 more)

### Community 52 - "world_map.rs"
Cohesion: 0.10
Nodes (23): a_secondary_click_places_then_removes_a_waypoint(), DEFAULT_CENTER, DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM, DEFAULT_ZOOM, DRAG_THRESHOLD, EASE_RATE, FRAME (+15 more)

### Community 53 - "WynnItem"
Cohesion: 0.14
Nodes (32): an_unrated_item_has_no_roll_delta(), compare_items(), compares_every_kind_of_delta(), costs_are_inverted_without_a_database(), DATABASE, DiffLine, format_diff_lines(), identical_items_have_nothing_to_show() (+24 more)

### Community 54 - "item_weights.rs"
Cohesion: 0.13
Nodes (23): a_negative_weight_inverts_the_roll(), assert_close(), bad_documents_are_refused_and_bad_entries_skipped(), builtin_presets(), DATABASE, database_name(), DEFAULT_NAME, every_layout_reads_the_same() (+15 more)

### Community 55 - "chat.rs"
Cohesion: 0.06
Nodes (56): a_new_message_is_cleaned_and_classified(), a_prefix_after_words_is_not_one(), AQUA, assert_channel(), captured_text_that_is_not_chat_is_info(), channel_prefixes_need_their_colour(), classify(), classify_styled() (+48 more)

### Community 56 - ".new"
Cohesion: 0.10
Nodes (23): a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along(), dragging_moves_the_map_with_the_mouse() (+15 more)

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
Cohesion: 0.08
Nodes (21): a_hit_after_the_timeout_starts_a_new_fight(), a_longer_window_keeps_older_hits(), an_earlier_time_counts_as_the_latest(), CombatTracker, DEFAULT_COMBAT_TIMEOUT_MS, DEFAULT_WINDOW_MS, dps_averages_over_the_streak_then_the_window(), Element (+13 more)

### Community 61 - "editor"
Cohesion: 0.15
Nodes (23): a_change_of_viewport_ends_the_drag(), a_click_or_a_drag_back_changes_nothing(), a_tiny_overlay_can_still_be_moved(), assert_rect(), cancelling_a_drag_restores_the_overlay(), changing_the_anchor_keeps_the_place(), clean_viewport(), drag() (+15 more)

### Community 62 - "inventory_extras.rs"
Cohesion: 0.08
Nodes (33): a_bar_shows_anything_above_empty(), BANK_PAGES_FILE, BANNER_BACKGROUND, BANNER_HEIGHT, banner_label(), BANNER_MARGIN, banner_place(), BANNER_TEXT (+25 more)

### Community 63 - "search.rs"
Cohesion: 0.18
Nodes (23): check_item(), filters_numbers_with_every_operator(), filters_stats_by_any_of_their_names(), filters_text_keys(), filters_the_other_keys(), filters_the_overall_roll(), filters_with_the_stat_key(), helmet() (+15 more)

### Community 64 - ".visible_tiles"
Cohesion: 0.09
Nodes (24): a_tile_the_viewport_only_touches_is_not_visible(), Camera, camera_is_centered_and_round_trips(), close(), full_hd_view_fits_the_horizon_budget(), grid(), grid_refuses_sizes_and_levels_it_cannot_halve_or_hold(), level_keeps_a_texel_for_every_pixel() (+16 more)

### Community 65 - "OverlayEditor"
Cohesion: 0.16
Nodes (9): clamp(), clean_length(), clean_scale(), Direction, Down, Left, Right, Up (+1 more)

### Community 66 - "chat_extras.rs"
Cohesion: 0.09
Nodes (32): at(), bare_coords(), bomb(), ChatCoordsTracker, contains_word(), detect_mention(), detects_mentions(), extract_chat_coords() (+24 more)

### Community 67 - "WorldMap"
Cohesion: 0.13
Nodes (15): a_click_selects_the_closest_icon_then_the_territory(), map(), MapPoi, Territory, MapTerritory, new_places_are_searched_too(), PlannedTerritory, search_filters_every_kind_of_place() (+7 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 69 - "EmeraldAmount"
Cohesion: 0.10
Nodes (20): compact_and_full(), EmeraldAmount, EmeraldParts, EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX, parse(), parse_emerald_pouch() (+12 more)

### Community 70 - "MapLayer"
Cohesion: 0.13
Nodes (13): layers_toggle_independently(), MapLayer, .ALL, Banks, BossAltars, Caves, Cities, CustomWaypoints (+5 more)

### Community 71 - "api_v3.rs"
Cohesion: 0.13
Nodes (15): FIRST, ITEM_DATABASE_URL, ITEM_FIELDS, other_answers_are_not_territories(), parse_territories(), reads_territories(), SECOND, Territory (+7 more)

### Community 72 - "map_tiles.rs"
Cohesion: 0.20
Nodes (18): a_smaller_budget_applies_at_once(), a_tile_past_the_whole_budget_comes_straight_back(), BYTES_PER_PIXEL, cache(), cache_evicts_as_many_as_the_bytes_need(), cache_evicts_the_least_recently_used_past_its_count(), cache_never_passes_its_budget_or_loses_a_handle(), CachedTile (+10 more)

### Community 73 - "TileKey"
Cohesion: 0.19
Nodes (6): budget_counts_what_the_cache_already_holds(), TileBudget, .HORIZON, TileCache<T>, TileKey, MAP_BUDGET

### Community 74 - ".render"
Cohesion: 0.25
Nodes (11): draw_bar(), draw_grid(), draw_labels(), draw_panel(), draw_player(), draw_territory(), fill_on_screen(), label_rect() (+3 more)

### Community 75 - "parse_styled"
Cohesion: 0.18
Nodes (17): a_divider_ends_the_set_bonus(), banner(), divider(), dividers_split_the_lore_into_sections(), glyph_layout_separates_base_health_set_bonuses_and_powders(), in_font(), major_id_icon_in_its_font(), parse_styled() (+9 more)

### Community 76 - "click"
Cohesion: 0.16
Nodes (17): WaypointStore, a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), closing_ends_the_interaction_but_keeps_the_view_settings(), free_waypoint_name(), MapEvent (+9 more)

### Community 77 - "JsonValue"
Cohesion: 0.20
Nodes (8): JsonValue, Array, Bool, Null, Number, Object, String, Listing

### Community 78 - "profiles.rs"
Cohesion: 0.14
Nodes (17): array_elements(), full(), keeps_the_base_without_an_override(), non_finite_positions_are_ignored(), parse_string(), ProfileOverrides, ProfileStore, quote() (+9 more)

### Community 79 - "Corner"
Cohesion: 0.20
Nodes (11): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Part (+3 more)

### Community 80 - "Waypoint"
Cohesion: 0.20
Nodes (6): TerritoryIndex, Waypoint, is_own(), match_quality(), Snapshot, WorldMapScreen

### Community 81 - "chat_filter.rs"
Cohesion: 0.16
Nodes (19): ChatMessage, FilterDecision, Allow, Collapse, Hide, format_timestamp(), timestamps_are_the_time_of_day(), colored() (+11 more)

### Community 82 - ".world_at"
Cohesion: 0.33
Nodes (3): screen_and_world_positions_round_trip(), scrolling_zooms_around_the_mouse(), tiles_are_placed_as_the_rest_of_the_map()

### Community 84 - "Region"
Cohesion: 0.15
Nodes (10): rect_excludes_its_max_edges(), Region, .ALL, Corkus, Gavel, SilentExpanse, Wynn, regions_are_on_the_map() (+2 more)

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

### Community 90 - "Key"
Cohesion: 0.15
Nodes (13): Key, Kind, Level, Name, Overall, Powders, PowderSlots, Rarity (+5 more)

### Community 91 - "TradeSide"
Cohesion: 0.21
Nodes (10): LoreFacts, Offer, ordinary_names_are_kept_whole(), parse_duration(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades() (+2 more)

### Community 92 - "trade_market_ui.rs"
Cohesion: 0.08
Nodes (19): CHIP_BACKGROUND, CHIP_GAP, CHIP_HEIGHT, CHIP_HOVERED, CHIP_TEXT, CHIP_WIDTH, CHIPS, DEAL_PERCENT (+11 more)

### Community 93 - ".read"
Cohesion: 0.10
Nodes (21): decode_banners(), is_requirement(), LoreFacts, LoreSection, LoreSectionKind, BaseStats, Footer, Header (+13 more)

### Community 94 - "assert_all"
Cohesion: 0.15
Nodes (28): assert_all(), assert_generic(), classify(), content_book(), cosmetics(), crafting_stations(), glyph_menus(), guild_bank() (+20 more)

### Community 95 - "EquipSlot"
Cohesion: 0.18
Nodes (9): EquipSlot, Boots, Bracelet, Chestplate, Helmet, Leggings, Necklace, Ring (+1 more)

### Community 96 - "map_tile_loader.rs"
Cohesion: 0.05
Nodes (48): BUSY_PAUSE, CACHE_DIR, decode(), DOWNLOAD_TIMEOUT, extent(), FIRST_COOLDOWN, GROUND_Y, Job (+40 more)

### Community 97 - ".paint"
Cohesion: 0.21
Nodes (3): handle(), outline(), Recorder

### Community 98 - "tm_sales.rs"
Cohesion: 0.09
Nodes (26): announced_trades_are_saved_but_never_over_an_unreadable_file(), escape(), FILE_NAME, incomplete_entries_are_dropped(), MARKET_TAG, other_chat_is_not_a_trade(), parse_price(), parse_trade_chat() (+18 more)

### Community 99 - "RecipientType"
Cohesion: 0.14
Nodes (13): RecipientType, Combat, Global, Guild, Info, Local, Loot, NpcDialogue (+5 more)

### Community 100 - "Profession"
Cohesion: 0.15
Nodes (13): Profession, Alchemism, Armouring, Cooking, Farming, Fishing, Jeweling, Mining (+5 more)

### Community 101 - "BankKind"
Cohesion: 0.11
Nodes (13): bank_page_names_are_set_listed_and_removed(), bank_page_names_round_trip_through_the_file(), BankKind, Account, .ALL, Block, Bookshelf, Character (+5 more)

### Community 102 - "TradeStatus"
Cohesion: 0.14
Nodes (15): TradeStatus, Active, Expired, Fulfilled, Sold, Badge, badge(), Tier (+7 more)

### Community 103 - ".render_plan"
Cohesion: 0.15
Nodes (11): Icon, IconKey, Custom, Death, Poi, Quest, MapTarget, Custom (+3 more)

### Community 104 - "1. Models — Items & Gear"
Cohesion: 0.22
Nodes (9): 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`), 1.8 Trade Market (`models.trademarket`) (+1 more)

### Community 105 - "features/mod.rs"
Cohesion: 0.15
Nodes (18): arrow_key(), buttons_confirm_and_cancel(), directions_are_steps_with_y_down(), from_action(), from_direction(), from_event(), from_input(), keyboard_actions_are_left_to_the_key_hook() (+10 more)

### Community 106 - "quests.rs"
Cohesion: 0.15
Nodes (15): after_at(), bracketed(), Coords, coords(), distance_without_height(), extract_coords(), extracts_every_coordinate_format(), leading_int() (+7 more)

### Community 107 - "item_guess.rs"
Cohesion: 0.16
Nodes (18): after_icon(), CACHE_FILE, ITEMS, level_range(), lore_rarity(), mythic_bow(), name_rarity(), other_items_are_not_boxes() (+10 more)

### Community 108 - "check"
Cohesion: 0.14
Nodes (17): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), ChatChannel, Combat, General, Guild, Loot (+9 more)

### Community 109 - "ChatTab"
Cohesion: 0.18
Nodes (10): ChatTab, All, Guild, LootCombat, Party, System, Whispers, chat_tabs() (+2 more)

### Community 110 - ".from_title"
Cohesion: 0.22
Nodes (5): is_cosmetic_type(), is_loot_chest(), is_owner(), is_player_trade(), is_store_front()

### Community 111 - "Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets"
Cohesion: 0.12
Nodes (16): 0. Architecture commune, 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`), 3.12 Divers (+8 more)

### Community 112 - "TradeFilterPresets"
Cohesion: 0.50
Nodes (3): saves_presets_by_name(), TradeFilterPreset, TradeFilterPresets

### Community 113 - "MapInput"
Cohesion: 0.31
Nodes (5): a_closed_map_ignores_input(), diagonal_and_combined_pans_are_not_faster(), MapInput, MapKeys, sticks_have_a_dead_zone()

### Community 114 - "item_guide.rs"
Cohesion: 0.06
Nodes (35): a_long_or_hostile_item_is_cut_and_cleaned(), a_shared_item_is_summarized(), ALT, an_encoded_item_decodes_to_the_same(), BAR, BAR_HEIGHT, CACHE_FILE, CANVAS (+27 more)

### Community 115 - "StatUnit"
Cohesion: 0.13
Nodes (20): lower_is_better(), range_of(), Identification, UNITS, IdentifiedStat, StatUnit, Per3s, Per4s (+12 more)

### Community 116 - "draw_quick_filters"
Cohesion: 0.25
Nodes (9): chip_rect(), chips_are_hit_where_they_are_drawn(), chips_are_only_on_the_trade_market(), click_quick_filter(), contains(), draw_quick_filters(), is_trade_market(), Recorder (+1 more)

### Community 117 - "lootrun_manager.rs"
Cohesion: 0.11
Nodes (22): DEFAULT_PATH_COLOR, a_tiny_sample_distance_still_skips_duplicates(), CHEST_DEDUP_DIST, DEFAULT_SAMPLE_DIST, DIR_NAME, distance(), EXTENSION, file_in() (+14 more)

### Community 118 - "MapTileLoader"
Cohesion: 0.14
Nodes (8): ancestor(), coarser_tiles_stand_in_for_missing_ones(), Cooldown, create(), free(), MapTileLoader, TileGpuHandle, VisibleTile

### Community 119 - ".draw"
Cohesion: 0.18
Nodes (9): clicks_activate_what_is_under_the_mouse(), contains(), draw_clipped(), draws_titles_buttons_and_pills_on_screen(), Layout, middle(), outline(), paint() (+1 more)

### Community 120 - "world_render.rs"
Cohesion: 0.11
Nodes (24): a_lootrun_is_drawn_without_the_waypoints(), a_path_of_one_point_has_no_line(), block_foot(), CHEST_BEAM_HEIGHT, CHEST_COLOR, CHEST_LABEL_HEIGHT, draw_level(), draw_lootrun() (+16 more)

### Community 121 - "Button"
Cohesion: 0.15
Nodes (12): a_right_click_asks_for_a_waypoint_there(), Button, .ALL, Center, Pois, Territories, ZoomIn, ZoomOut (+4 more)

### Community 122 - "TradeMarketState"
Cohesion: 0.19
Nodes (6): broken_entries_are_dropped(), history_is_saved_and_loaded_back(), only_others_active_offers_are_observed(), quote(), TradeMarketState, unquote()

### Community 123 - "DiscoveryTracker"
Cohesion: 0.20
Nodes (10): counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind, Secret, Territory, World, DiscoveryTracker (+2 more)

### Community 124 - "RollGauge"
Cohesion: 0.40
Nodes (3): gauges(), RollGauge, .STAGES

### Community 125 - "Deal"
Cohesion: 0.22
Nodes (6): Deal, Fair, Good, Overpriced, PriceStats, PriceSummary

### Community 126 - "api_sync.rs"
Cohesion: 0.12
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 128 - "seen"
Cohesion: 0.24
Nodes (8): a_listing_shown_again_is_not_counted_again(), classifies_deals_against_the_average(), seen(), summary_lists_the_most_seen_first(), the_least_seen_item_makes_room(), tooltip_lines(), unit_price(), clean()

### Community 129 - "live_trackers.rs"
Cohesion: 0.10
Nodes (30): a_death_leaves_one_waypoint_where_the_player_last_lived(), an_open_chest_counts_once_and_is_persisted(), an_unreadable_file_is_not_overwritten(), ChatTrackerEffect, CHEST_FILE, chest_tier(), damage_dealt(), gain() (+22 more)

### Community 130 - "Anchor"
Cohesion: 0.15
Nodes (11): Anchor, .ALL, BottomCenter, BottomLeft, BottomRight, Center, MiddleLeft, MiddleRight (+3 more)

### Community 131 - "Profession"
Cohesion: 0.12
Nodes (14): Profession, Alchemism, .ALL, Armouring, Cooking, Farming, Fishing, Jeweling (+6 more)

### Community 132 - "clean"
Cohesion: 0.31
Nodes (10): a_dangling_code_is_dropped(), clean(), clean_drops_glyphs_and_collapses_spaces(), DUMP, lore(), ordinary_unicode_survives(), removes_legacy_and_hex_codes(), sidebar() (+2 more)

### Community 133 - "SpellSlot"
Cohesion: 0.20
Nodes (9): CastRecord, casts_are_counted_over_a_minute(), cycles_are_whole_and_do_not_overlap(), SpellComboTracker, SpellSlot, First, Fourth, Second (+1 more)

### Community 134 - "MenuAction"
Cohesion: 0.19
Nodes (12): BUTTONS, escape_closes_and_other_keys_are_left_to_the_game(), key(), keyboard_navigates_wraps_and_activates(), MenuAction, Close, ConfigChanged, None (+4 more)

### Community 135 - "GearType"
Cohesion: 0.13
Nodes (14): GearType, .ALL, Boots, Bow, Bracelet, Chestplate, Dagger, Helmet (+6 more)

### Community 136 - "ItemFilterQuery"
Cohesion: 0.24
Nodes (4): Filter, ItemFilterQuery, set_items_sort_between_rare_and_legendary(), Sort

### Community 137 - ".parse"
Cohesion: 0.40
Nodes (5): Search, Search<'a>, Coords, Name, Off

### Community 138 - "6. Autres services"
Cohesion: 0.40
Nodes (5): 6. Autres services, `athena`, `hades` (présence temps réel), Le reste, `lootrunpaths`

### Community 139 - "TerritoryStyle"
Cohesion: 0.50
Nodes (4): TerritoryStyle, Dimmed, Matched, Normal

### Community 140 - ".screen_of"
Cohesion: 0.15
Nodes (6): ActiveModScreen, HudEditor, ItemGuide, None, WorldMap, WynnMenu

### Community 141 - ".new"
Cohesion: 0.25
Nodes (16): encode_rgba(), a_refused_request_pauses_all(), answers_to_other_requests_are_ignored(), blank_tiles_take_no_texture(), downloads_are_few_and_given_up_in_time(), failures_are_retried_less_and_less(), Fixture, missing_tiles_are_asked_for_once() (+8 more)

### Community 142 - "Shared"
Cohesion: 0.16
Nodes (3): player_name(), player_position(), Shared

### Community 143 - "ItemGuideScreen"
Cohesion: 0.21
Nodes (7): contains(), ItemGuideScreen, list_rect(), many(), rows(), rows_are_selected_by_click_and_keys(), the_wheel_scrolls_the_list_within_bounds()

### Community 144 - "ItemGuessIndex"
Cohesion: 0.27
Nodes (6): formats_tooltip_lines(), GuessEntry, guesses_by_type_rarity_and_level(), ItemGuessIndex, long_guesses_are_capped(), lore()

### Community 145 - "ProfessionTracker"
Cohesion: 0.22
Nodes (4): huge_amounts_saturate(), ProfessionTracker, Progress, tracks_the_session_and_its_rate()

### Community 146 - "page"
Cohesion: 0.22
Nodes (10): a_database_that_changed_is_refused(), ApiItemPage, item_database_page_url(), ItemPages, merging_settles_names_over_all_pages(), page(), page_urls_start_at_one(), pages_are_requested_until_none_is_missing() (+2 more)

### Community 148 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.18
Nodes (11): 2.10 `wrappedscreen/WrappedScreenHandler`, 2.1 `actionbar/ActionBarHandler`, 2.2 `bossbar/BossBarHandler`, 2.3 `chat/ChatHandler` + `command/CommandHandler`, 2.4 `container/ContainerQueryHandler`, 2.5 `item/ItemHandler`, 2.6 `labels/LabelHandler`, 2.7 `particle/ParticleHandler` (+3 more)

### Community 149 - "config_store.rs"
Cohesion: 0.22
Nodes (14): Config, config_path(), data_dir(), data_dir_from(), data_dir_prefers_xdg_then_home_then_temp(), DIR_NAME, FILE_NAME, load() (+6 more)

### Community 150 - "BombTracker"
Cohesion: 0.29
Nodes (4): ActiveBomb, BombTracker, duration_text(), tracks_and_expires_bombs()

### Community 151 - "category_chips"
Cohesion: 0.29
Nodes (10): categories_cycle_both_ways(), category_chips(), chip_row(), chips_filter_by_rarity_and_category(), click(), guide(), names(), rarity_chips() (+2 more)

### Community 152 - ".draw"
Cohesion: 0.42
Nodes (3): draw_chip(), draw_clipped(), Recorder

### Community 153 - "LootrunSubcommand"
Cohesion: 0.18
Nodes (12): LootrunSubcommand, Chest, Clear, Delete, List, Load, Save, Start (+4 more)

### Community 154 - "WaypointKind"
Cohesion: 0.18
Nodes (8): parse_code_point(), parse_string(), WaypointDraft, WaypointKind, Custom, Death, Poi, Quest

### Community 155 - "RarityFilter"
Cohesion: 0.22
Nodes (8): RarityFilter, All, Fabled, Legendary, Mythic, Rare, Set, Unique

### Community 156 - ".draw_details"
Cohesion: 0.22
Nodes (8): detail_rect(), detail_rows(), details_show_every_range_and_scroll(), GuideEntry, max_detail_scroll(), printable(), read_entries(), type_text()

### Community 157 - ".open"
Cohesion: 0.38
Nodes (4): centers_on_a_known_player(), MapPlayer, PLAYER, the_plan_has_the_player()

### Community 158 - "CategoryFilter"
Cohesion: 0.33
Nodes (5): CategoryFilter, Accessory, All, Armour, Weapon

### Community 159 - "Section"
Cohesion: 0.33
Nodes (6): Section, Features, Hud, Inventory, Other, Waypoint

### Community 160 - "BombKind"
Cohesion: 0.20
Nodes (9): BombKind, CombatXp, Dungeon, Loot, LootChest, Other, ProfessionSpeed, ProfessionXp (+1 more)

### Community 161 - "TerritoryAlertTracker"
Cohesion: 0.33
Nodes (3): counts_down_and_clears_attacks(), TerritoryAlertTracker, TerritoryAttack

### Community 162 - "4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)"
Cohesion: 0.20
Nodes (10): 4.1 Réseau, paquets, connexion, 4.2 HUD, 4.3 Écrans et conteneurs, 4.4 Infobulles et items, 4.5 Entrées et actions, 4.6 Chat, 4.7 Monde, entités, rendu 3D, 4.8 Démarrage et accesseurs (+2 more)

### Community 163 - "Element"
Cohesion: 0.25
Nodes (8): Element, Air, .ALL, Earth, Fire, Thunder, Water, Powder

### Community 164 - "split_value"
Cohesion: 0.48
Nodes (6): count_stars(), parse_leading_value(), parse_trailing_value(), split_number(), split_value(), StatValue

### Community 165 - "3. Conteneurs, inventaire, marché"
Cohesion: 0.33
Nodes (6): 3.1 `ContainerSearchFeature`, 3.2 Banque (`PersonalStorageUtilitiesFeature`, `screens.container.widgets`), 3.3 Autres comportements d'inventaire, 3.4 Trade Market, 3.5 Langage de filtre (`services.itemfilter.ItemFilterService`), 3. Conteneurs, inventaire, marché

### Community 167 - "sync.rs"
Cohesion: 0.40
Nodes (4): CONNECTION_TICKS, SIDEBAR_TICKS, sync(), TAB_LIST_TICKS

### Community 168 - "slot_bar"
Cohesion: 0.60
Nodes (4): pouches_and_worn_items_have_a_bar(), slot_bar(), SlotBar, SlotBars

### Community 169 - "Section"
Cohesion: 0.50
Nodes (4): Section, Chests, Mythic, Other

## Knowledge Gaps
- **406 isolated node(s):** `Offline`, `CombatXp`, `Loot`, `Dungeon`, `ProfessionXp` (+401 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1229 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `enrich()` connect `tooltips.rs` to `lib.rs`, `rolls.rs`, `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._
- **What connects `Offline`, `CombatXp`, `Loot` to the rest of the system?**
  _406 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06054054054054054 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `1. Invariants de conception de Wynntils Java (Artemis)` to `tooltips.rs`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._
- **Should `WynnState` be split into smaller, more focused modules?**
  _Cohesion score 0.08896103896103896 - nodes in this community are weakly interconnected._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0635350797952424 - nodes in this community are weakly interconnected._
- **Should `CharacterClass` be split into smaller, more focused modules?**
  _Cohesion score 0.08232118758434548 - nodes in this community are weakly interconnected._