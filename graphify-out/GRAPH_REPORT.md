# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 66 files · ~123,961 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 3205 nodes · 7491 edges · 141 communities (136 shown, 5 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 333 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `ab37fbea`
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
- territory_sync.rs
- items.rs
- draw_bar
- core/styled_text.rs
- ItemKind
- Rarity
- SearchBox
- item_encoding.rs
- AttackSpeed
- Shared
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
- ChestStats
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
- Click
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
- profiles.rs
- Corner
- Waypoint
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
- trade_market_ui.rs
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
- ItemDatabase
- LiveTrackers
- check
- ChatTab
- .from_title
- Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets
- TradeFilterPresets
- MapInput
- Element
- StatUnit
- draw_quick_filters
- CharacterClass
- decode_prefix
- .from_api_v3_json
- .new
- Button
- TradeMarketState
- helpers_of_every_kind
- RollGauge
- Deal
- SpellSlot
- Element
- seen
- live_trackers.rs
- Anchor
- from_mod_text
- clean
- Direction
- 3 ter. Autres écrans
- ChestTier
- is_echo
- .parse
- 6. Autres services
- TerritoryStyle
- ActiveModScreen

## God Nodes (most connected - your core abstractions)
1. `ContainerKind` - 61 edges
2. `StyledText` - 55 edges
3. `WynnItem` - 54 edges
4. `Waypoint` - 46 edges
5. `WorldMap` - 42 edges
6. `WorldMapScreen` - 40 edges
7. `Shared` - 38 edges
8. `MapCamera` - 38 edges
9. `OverlayEditor` - 35 edges
10. `WynnState` - 34 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `panel_shrinks_and_never_passes_the_middle()` --calls--> `badge()`  [INFERRED]
  src/features/hud.rs → src/features/containers.rs
- `full_view()` --calls--> `bar()`  [INFERRED]
  src/features/hud.rs → src/core/territories.rs
- `layout_sections_stay_in_their_boxes_without_overlap()` --calls--> `default_layout()`  [INFERRED]
  src/features/hud.rs → src/core/overlay_layout.rs
- `empty_and_disabled_overlays_draw_nothing()` --calls--> `default_layout()`  [INFERRED]
  src/features/hud.rs → src/core/overlay_layout.rs

## Import Cycles
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (141 total, 5 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.07
Nodes (58): Awakened, awakened_charge(), awakened(), banner(), classic_line(), cleaned_line_reads_by_position(), click_word(), Coordinates (+50 more)

### Community 1 - "WynnState"
Cohesion: 0.11
Nodes (21): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), ActionBarLine, Plain, Styled, badge_joins_world_and_quest(), demo_shows_offline_and_never_over_real_values(), describe() (+13 more)

### Community 2 - "AGENTS.md"
Cohesion: 0.29
Nodes (5): Wynntils Horizon, Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 3 - "hud.rs"
Cohesion: 0.06
Nodes (64): Bar, HudView, BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, buff_rows(), chest_line() (+56 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.14
Nodes (10): anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS, sequence(), set_interval_updates_spacing_and_clamps(), standard_class_sequences() (+2 more)

### Community 5 - "lib.rs"
Cohesion: 0.05
Nodes (8): MapAction, AddWaypoint, add_price_lines(), EMERALD_TICKS, EYE_HEIGHT, LEFT_BUTTON, PROFILES_FILE, save_profiles()

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.09
Nodes (25): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), LISTED, Listing, live_stat_names_are_the_canonical_ones() (+17 more)

### Community 8 - "WynnCommand"
Cohesion: 0.09
Nodes (28): commands_change_the_state(), WynnCommand, ApiRefresh, ChatTab, Chests, Demo, Dps, Dump (+20 more)

### Community 10 - "config.rs"
Cohesion: 0.06
Nodes (56): a_malformed_header_does_not_leak_into_the_previous_section(), assign(), awkward_names_round_trip(), Config, custom(), default_round_trips(), defaults(), every_setting_round_trips() (+48 more)

### Community 11 - "overlay_editor.rs"
Cohesion: 0.09
Nodes (41): DPS, HANDLE_REACH, NUDGE_STEP, QUEST, a_click_and_other_buttons_change_nothing(), a_corner_of_the_selection_resizes(), arrows_nudge_and_r_resets(), BACKDROP (+33 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (45): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+37 more)

### Community 13 - "json.rs"
Cohesion: 0.17
Nodes (9): integers_are_whole_and_in_range(), MAX_DEPTH, nested_containers(), number(), numbers(), parse(), string(), strings_keep_utf8_and_resolve_escapes() (+1 more)

### Community 14 - "Waypoint"
Cohesion: 0.11
Nodes (20): add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances(), distances_do_not_overflow() (+12 more)

### Community 15 - "territory_sync.rs"
Cohesion: 0.06
Nodes (42): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+34 more)

### Community 16 - "items.rs"
Cohesion: 0.07
Nodes (45): a_divider_ends_the_set_bonus(), assert_glyph_wand(), banner(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS (+37 more)

### Community 17 - "draw_bar"
Cohesion: 0.22
Nodes (14): badges(), bar_shows_the_placeholder_or_the_text_inside_itself(), draw_badge(), draw_bar(), draw_border(), draw_lock(), draw_marks(), draw_rarity() (+6 more)

### Community 18 - "core/styled_text.rs"
Cohesion: 0.13
Nodes (20): codes_start_from_the_base_and_keep_its_font(), colored(), colors_are_names_or_hex(), colors_end_decorations_and_reset_ends_all(), debug_runs_show_each_style(), DIVIDER, font_matches(), fonts_are_found_by_identifier_or_end() (+12 more)

### Community 19 - "ItemKind"
Cohesion: 0.11
Nodes (24): build(), emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch (+16 more)

### Community 20 - "Rarity"
Cohesion: 0.12
Nodes (13): name_rarity(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic, rarity_names_round_trip() (+5 more)

### Community 21 - "SearchBox"
Cohesion: 0.16
Nodes (10): caret_stays_in_bounds(), check(), edits_multibyte_text_at_the_caret(), edits_replace_a_selection(), filled(), focus_keeps_the_text(), is_typable(), refuses_untypable_characters_and_overlong_text() (+2 more)

### Community 22 - "item_encoding.rs"
Cohesion: 0.11
Nodes (35): AREA_A, AREA_B, decode(), encode(), EncodedItem, encoding_cuts_what_exceeds_the_limits(), every_byte_pair_and_single_byte_round_trips(), every_truncation_is_rejected() (+27 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - "Shared"
Cohesion: 0.17
Nodes (3): player_position(), Shared, WynntilsMod

### Community 25 - "tab_list.rs"
Cohesion: 0.12
Nodes (19): Character, character(), CharacterClass, Archer, Assassin, Mage, Shaman, Warrior (+11 more)

### Community 26 - "containers.rs"
Cohesion: 0.05
Nodes (39): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_ERROR (+31 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.18
Nodes (7): cancel_if(), clear_rect(), container_kind(), ContainerSearch, contains(), kind_of(), screens_are_told_apart_by_menu_and_title()

### Community 28 - "draw_slot"
Cohesion: 0.50
Nodes (5): Badge, badge(), Tier, Unidentified, queued_marks_are_drawn_once_with_the_dim_first()

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.12
Nodes (17): 1. Inventaire des Features (`features`), `features.chat`, `features.combat`, `features.commands`, `features.debug`, `features.embellishments`, `features.inventory`, `features.map` (+9 more)

### Community 30 - "open_bar"
Cohesion: 0.25
Nodes (8): clicks_on_the_bar_are_taken_with_their_release(), closing_the_screen_keeps_the_query(), each_taken_button_keeps_its_own_release(), focused_bar_takes_every_key(), open_bar(), overall_filters_use_the_estimated_roll(), typed_filters_find_parsed_items(), unfocused_bar_takes_only_its_shortcut()

### Community 31 - "world_map_screen.rs"
Cohesion: 0.05
Nodes (34): ALT, BAR, BAR_HEIGHT, BUTTON_WIDTH, CANVAS, CONTROL, control_f_focuses_the_search(), DIMMED (+26 more)

### Community 32 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.05
Nodes (38): 0. Résumé des points structurants, 1.1 `core/WynntilsMod`, 1.2 `core/components/`, 1.3 `core/consumers/`, 1.4 `core/persisted/`, 1.5 `core/text/`, 1.6 `core/net/`, 1.7 Bus d'événements, connexion, threads (+30 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.10
Nodes (19): 0. Architecture, 2. Models — Personnage, combat, monde, 3.1 Grammaire, 3.2 Logique, 3.3 Types de filtres (ordre d'essai par type de valeur), 3.4 Stat providers (nom = classe sans `StatProvider`, en lowerCamel), 3. `services/itemfilter` — recherche d'items, 4. `services/itemweight` (+11 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (37): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+29 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.18
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.16
Nodes (33): append(), append_colored(), appends_ranges_and_the_overall_roll(), colored(), compared(), compares_weapons_with_colored_changes(), DATABASE, enrich_as() (+25 more)

### Community 37 - "item_cache.rs"
Cohesion: 0.16
Nodes (15): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprint_styled(), fingerprints_tell_every_text_apart(), Fnv1a, .PRIME, gives_what_the_parser_does() (+7 more)

### Community 38 - "sync.rs"
Cohesion: 0.16
Nodes (13): Connection, Offline, Other, Wynncraft, accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host() (+5 more)

### Community 39 - "emeralds.rs"
Cohesion: 0.12
Nodes (23): a_clock_stepping_back_is_harmless(), EMERALDS, Gain, old_gains_leave_the_window(), parse(), ParseEmeraldError, pauses_freeze_the_clock(), pouch() (+15 more)

### Community 40 - "territories.rs"
Cohesion: 0.07
Nodes (29): ActiveWar, bar(), CELL, counts_down_and_replaces_queued_wars(), detects_entering_and_leaving(), estimates_the_time_to_kill_until_the_war_ends(), finds_territories_across_cells_and_negative_coordinates(), last_word() (+21 more)

### Community 41 - "ChestStats"
Cohesion: 0.09
Nodes (16): a_second_mythic_from_one_chest_is_not_a_streak(), ChestStats, counts_saturate(), FindDraft, malformed_input_is_skipped(), MythicFind, mythics_end_streaks_and_keep_their_history(), open() (+8 more)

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

### Community 49 - "commands.rs"
Cohesion: 0.09
Nodes (21): EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX, chest_lines(), dps_lines(), emerald_lines(), emerald_value(), emerald_values() (+13 more)

### Community 50 - "quests.rs"
Cohesion: 0.09
Nodes (25): after_at(), bracketed(), Coords, coords(), counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind (+17 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.10
Nodes (30): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), EMERALDS, from_toml(), is_overlay_header() (+22 more)

### Community 52 - "world_map.rs"
Cohesion: 0.08
Nodes (29): a_secondary_click_places_then_removes_a_waypoint(), centers_on_a_known_player(), DEFAULT_CENTER, DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM, DEFAULT_ZOOM, DRAG_THRESHOLD, EASE_RATE (+21 more)

### Community 53 - "WynnItem"
Cohesion: 0.13
Nodes (31): an_unrated_item_has_no_roll_delta(), compare_items(), compares_every_kind_of_delta(), costs_are_inverted_without_a_database(), DATABASE, DiffLine, format_diff_lines(), identical_items_have_nothing_to_show() (+23 more)

### Community 54 - "item_weights.rs"
Cohesion: 0.13
Nodes (22): a_negative_weight_inverts_the_roll(), assert_close(), bad_documents_are_refused_and_bad_entries_skipped(), builtin_presets(), DATABASE, DEFAULT_NAME, every_layout_reads_the_same(), LORE (+14 more)

### Community 55 - "chat.rs"
Cohesion: 0.06
Nodes (56): a_new_message_is_cleaned_and_classified(), a_prefix_after_words_is_not_one(), AQUA, assert_channel(), captured_text_that_is_not_chat_is_info(), channel_prefixes_need_their_colour(), classify(), classify_styled() (+48 more)

### Community 56 - ".new"
Cohesion: 0.12
Nodes (20): a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along(), dragging_moves_the_map_with_the_mouse() (+12 more)

### Community 57 - "Test"
Cohesion: 0.16
Nodes (9): can_reroll(), fits_pattern(), kind_words(), normalize(), normalized(), patterns_do_not_overlap(), rarity_rank(), set_items_sort_between_rare_and_legendary() (+1 more)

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

### Community 62 - "Click"
Cohesion: 0.18
Nodes (9): ActionBar, Click, Left, Right, L, R, SpellCast, started() (+1 more)

### Community 63 - "search.rs"
Cohesion: 0.18
Nodes (23): check_item(), filters_numbers_with_every_operator(), filters_stats_by_any_of_their_names(), filters_text_keys(), filters_the_other_keys(), filters_the_overall_roll(), filters_with_the_stat_key(), helmet() (+15 more)

### Community 64 - ".visible_tiles"
Cohesion: 0.13
Nodes (17): a_tile_the_viewport_only_touches_is_not_visible(), Camera, camera_is_centered_and_round_trips(), full_hd_view_fits_the_horizon_budget(), grid(), grid_refuses_sizes_and_levels_it_cannot_halve_or_hold(), level_keeps_a_texel_for_every_pixel(), margin_follows_the_visible_tiles() (+9 more)

### Community 65 - "OverlayEditor"
Cohesion: 0.14
Nodes (9): clamp(), clean_length(), clean_scale(), clean_viewport(), finite_or(), OverlayEditor, OverlaySpec, resets_everything_but_custom_overlays() (+1 more)

### Community 66 - "classify"
Cohesion: 0.38
Nodes (6): classify(), content_book(), glyph_menus(), loot_chests_of_every_tier(), screens_without_a_title(), trade_market_pages()

### Community 67 - "WorldMap"
Cohesion: 0.12
Nodes (15): a_click_selects_the_closest_icon_then_the_territory(), hidden_layers_are_neither_drawn_nor_clicked(), Poi, map(), MapPoi, MapTerritory, new_places_are_searched_too(), search_filters_every_kind_of_place() (+7 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 69 - "EmeraldAmount"
Cohesion: 0.14
Nodes (11): compact_and_full(), EmeraldAmount, EmeraldParts, parse_emerald_pouch(), pouch_amount(), POUCH_CAPACITIES, pouch_capacity(), pouch_fill_percentage() (+3 more)

### Community 70 - "MapLayer"
Cohesion: 0.13
Nodes (13): layers_toggle_independently(), MapLayer, .ALL, Banks, BossAltars, Caves, Cities, CustomWaypoints (+5 more)

### Community 71 - "api_v3.rs"
Cohesion: 0.10
Nodes (25): a_database_that_changed_is_refused(), ApiItemPage, FIRST, item_database_page_url(), ITEM_DATABASE_URL, ITEM_FIELDS, ItemPages, merging_settles_names_over_all_pages() (+17 more)

### Community 72 - "map_tiles.rs"
Cohesion: 0.26
Nodes (16): a_smaller_budget_applies_at_once(), a_tile_past_the_whole_budget_comes_straight_back(), BYTES_PER_PIXEL, cache(), cache_evicts_as_many_as_the_bytes_need(), cache_evicts_the_least_recently_used_past_its_count(), cache_never_passes_its_budget_or_loses_a_handle(), CachedTile (+8 more)

### Community 73 - "TileKey"
Cohesion: 0.22
Nodes (5): budget_counts_what_the_cache_already_holds(), TileBudget, .HORIZON, TileCache<T>, TileKey

### Community 74 - ".render"
Cohesion: 0.29
Nodes (10): draw_bar(), draw_grid(), draw_labels(), draw_panel(), draw_player(), draw_territory(), fill_on_screen(), label_rect() (+2 more)

### Community 75 - "StyledText"
Cohesion: 0.14
Nodes (15): divider(), dividers_split_the_lore_into_sections(), in_font(), major_id_icon_in_its_font(), parse_styled(), sections_of_the_other_pages(), styled(), styled_and_plain_lore_agree() (+7 more)

### Community 76 - "click"
Cohesion: 0.17
Nodes (16): a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), closing_ends_the_interaction_but_keeps_the_view_settings(), free_waypoint_name(), MapEvent, Deselected (+8 more)

### Community 77 - "JsonValue"
Cohesion: 0.18
Nodes (8): JsonValue, Array, Bool, Null, Number, Object, String, members_keep_their_order_and_the_last_duplicate_wins()

### Community 78 - "profiles.rs"
Cohesion: 0.14
Nodes (16): array_elements(), full(), keeps_the_base_without_an_override(), non_finite_positions_are_ignored(), parse_string(), ProfileOverrides, ProfileStore, quote() (+8 more)

### Community 79 - "Corner"
Cohesion: 0.18
Nodes (12): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Drag (+4 more)

### Community 80 - "Waypoint"
Cohesion: 0.19
Nodes (6): TerritoryIndex, Waypoint, is_own(), match_quality(), Snapshot, WorldMapScreen

### Community 81 - "chat_filter.rs"
Cohesion: 0.14
Nodes (21): ChatMessage, FilterDecision, Allow, Collapse, Hide, format_timestamp(), timestamps_are_the_time_of_day(), colored() (+13 more)

### Community 82 - "WorldMapScreen"
Cohesion: 0.16
Nodes (21): a_focused_search_takes_the_keys(), a_left_drag_pans_until_released(), assert_near(), bars_and_other_buttons_do_nothing(), buttons_and_search_box_are_clickable(), coordinates_are_jumped_to(), drawn(), draws_the_layers_and_what_is_hovered() (+13 more)

### Community 84 - "Region"
Cohesion: 0.15
Nodes (10): rect_excludes_its_max_edges(), Region, .ALL, Corkus, Gavel, SilentExpanse, Wynn, regions_are_on_the_map() (+2 more)

### Community 85 - ".parse"
Cohesion: 0.15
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
Nodes (15): Filter, ItemFilterQuery, parse_number(), parse_numbers(), parse_text(), Sort, Test, Any (+7 more)

### Community 91 - "TradeSide"
Cohesion: 0.21
Nodes (10): LoreFacts, Offer, ordinary_names_are_kept_whole(), parse_duration(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades() (+2 more)

### Community 92 - "trade_market_ui.rs"
Cohesion: 0.08
Nodes (19): CHIP_BACKGROUND, CHIP_GAP, CHIP_HEIGHT, CHIP_HOVERED, CHIP_TEXT, CHIP_WIDTH, CHIPS, DEAL_PERCENT (+11 more)

### Community 93 - ".read"
Cohesion: 0.09
Nodes (27): count_stars(), decode_banners(), is_requirement(), LoreFacts, LoreSection, LoreSectionKind, BaseStats, Footer (+19 more)

### Community 94 - "assert_all"
Cohesion: 0.18
Nodes (22): assert_all(), assert_generic(), cosmetics(), crafting_stations(), guild_bank(), GUILD_LOGS, guild_menus(), INVENTORY_SCREEN (+14 more)

### Community 95 - "EquipSlot"
Cohesion: 0.18
Nodes (9): EquipSlot, Boots, Bracelet, Chestplate, Helmet, Leggings, Necklace, Ring (+1 more)

### Community 96 - "TileGrid"
Cohesion: 0.21
Nodes (5): close(), texels_and_world_positions_round_trip(), TileGrid, .MAX_LEVEL, .MAX_TILE_SIZE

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
Cohesion: 0.33
Nodes (4): border_shows_errors_until_they_are_fixed(), draw_slot(), is_locked(), only_real_slots_are_locked()

### Community 102 - "TradeStatus"
Cohesion: 0.20
Nodes (10): TradeStatus, Active, Expired, Fulfilled, Sold, finished_listings_have_a_status_badge(), ListingStatuses, remembered_listings_are_bounded() (+2 more)

### Community 103 - ".render_plan"
Cohesion: 0.14
Nodes (11): Icon, IconKey, Custom, Death, Quest, MapTarget, Custom, Death (+3 more)

### Community 104 - "1. Models — Items & Gear"
Cohesion: 0.22
Nodes (9): 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`), 1.8 Trade Market (`models.trademarket`) (+1 more)

### Community 105 - "core/dump.rs"
Cohesion: 0.17
Nodes (24): DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, InventorySlotDump, non_ascii_codepoints() (+16 more)

### Community 106 - "ItemDatabase"
Cohesion: 0.21
Nodes (10): ItemCache, ItemDatabase, append_comparison(), compare_with_equipped(), enrich(), enrich_item(), equipment_slot(), is_shift_down() (+2 more)

### Community 107 - "LiveTrackers"
Cohesion: 0.29
Nodes (8): a_death_leaves_one_waypoint_where_the_player_last_lived(), an_open_chest_counts_once_and_is_persisted(), an_unreadable_file_is_not_overwritten(), kills_damage_and_healing_are_tracked(), LiveTrackers, mythics_of_ones_own_are_recorded_once(), remove(), trackers()

### Community 108 - "check"
Cohesion: 0.14
Nodes (17): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), ChatChannel, Combat, General, Guild, Loot (+9 more)

### Community 109 - "ChatTab"
Cohesion: 0.22
Nodes (10): ChatTab, All, Guild, LootCombat, Party, System, Whispers, chat_tabs() (+2 more)

### Community 110 - ".from_title"
Cohesion: 0.22
Nodes (5): is_cosmetic_type(), is_loot_chest(), is_owner(), is_player_trade(), is_store_front()

### Community 111 - "Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets"
Cohesion: 0.13
Nodes (14): 0. Architecture commune, 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.1 `ContainerSearchFeature`, 3.2 Banque (`PersonalStorageUtilitiesFeature`, `screens.container.widgets`), 3.3 Autres comportements d'inventaire (+6 more)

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

### Community 116 - "draw_quick_filters"
Cohesion: 0.25
Nodes (9): chip_rect(), chips_are_hit_where_they_are_drawn(), chips_are_only_on_the_trade_market(), click_quick_filter(), contains(), draw_quick_filters(), is_trade_market(), Recorder (+1 more)

### Community 117 - "CharacterClass"
Cohesion: 0.33
Nodes (6): SpellQueue, macro_keys(), on_key(), pressed_slot(), slot_of(), tick()

### Community 119 - ".from_api_v3_json"
Cohesion: 0.26
Nodes (6): Listing<'a>, malformed_parts_are_skipped(), percent_and_raw_stats_of_an_item_are_told_apart(), reads_items_by_name(), reads_listed_items(), shared_display_names_are_settled()

### Community 121 - "Button"
Cohesion: 0.18
Nodes (10): a_right_click_asks_for_a_waypoint_there(), Button, .ALL, Center, Pois, Territories, ZoomIn, ZoomOut (+2 more)

### Community 122 - "TradeMarketState"
Cohesion: 0.23
Nodes (5): broken_entries_are_dropped(), history_is_saved_and_loaded_back(), quote(), TradeMarketState, unquote()

### Community 124 - "RollGauge"
Cohesion: 0.40
Nodes (3): gauges(), RollGauge, .STAGES

### Community 125 - "Deal"
Cohesion: 0.20
Nodes (7): Deal, Fair, Good, Overpriced, PriceStats, PriceSummary, unit_price()

### Community 126 - "SpellSlot"
Cohesion: 0.20
Nodes (9): CastRecord, casts_are_counted_over_a_minute(), cycles_are_whole_and_do_not_overlap(), SpellComboTracker, SpellSlot, First, Fourth, Second (+1 more)

### Community 127 - "Element"
Cohesion: 0.18
Nodes (8): Element, Air, Earth, Fire, Thunder, Water, powder_special_charges_then_counts_down(), PowderSpecialTracker

### Community 128 - "seen"
Cohesion: 0.22
Nodes (7): a_listing_shown_again_is_not_counted_again(), classifies_deals_against_the_average(), only_others_active_offers_are_observed(), seen(), summary_lists_the_most_seen_first(), the_least_seen_item_makes_room(), tooltip_lines()

### Community 129 - "live_trackers.rs"
Cohesion: 0.12
Nodes (17): ChatTrackerEffect, CHEST_FILE, chest_tier(), damage_dealt(), gain(), health_gained(), is_combat_xp(), leading_amount() (+9 more)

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

### Community 134 - "3 ter. Autres écrans"
Cohesion: 0.25
Nodes (8): 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`), 3.12 Divers, 3.6 Onglets de chat (`screens.chattabs`, `services.chat.ChatTabService`), 3.7 Guides (`screens.guides`), 3.8 Menu Wynntils (`screens.wynntilsmenu.WynntilsMenuScreen`, touche I), 3.9 Réglages (`screens.settings`), 3 ter. Autres écrans

### Community 135 - "ChestTier"
Cohesion: 0.25
Nodes (7): ChestTier, .ALL, RewardChest, Tier1, Tier2, Tier3, Tier4

### Community 136 - "is_echo"
Cohesion: 0.47
Nodes (5): is_echo(), Source, First, Second, Unpaired

### Community 137 - ".parse"
Cohesion: 0.40
Nodes (5): Search, Search<'a>, Coords, Name, Off

### Community 138 - "6. Autres services"
Cohesion: 0.40
Nodes (5): 6. Autres services, `athena`, `hades` (présence temps réel), Le reste, `lootrunpaths`

### Community 139 - "TerritoryStyle"
Cohesion: 0.50
Nodes (4): TerritoryStyle, Dimmed, Matched, Normal

### Community 140 - "ActiveModScreen"
Cohesion: 0.50
Nodes (4): ActiveModScreen, HudEditor, None, WorldMap

## Knowledge Gaps
- **302 isolated node(s):** `Offline`, `Status`, `ToggleHud`, `Dump`, `LockHeld` (+297 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 929 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `clean()` connect `clean` to `actionbar.rs`, `lib.rs`, `trackers.rs`, `items.rs`, `tab_list.rs`, `sidebar.rs`, `tooltips.rs`, `emeralds.rs`, `territories.rs`, `quests.rs`, `chat.rs`, `trade_market.rs`, `search.rs`, `chat_filter.rs`, `trade_market_ui.rs`, `core/dump.rs`, `live_trackers.rs`?**
  _High betweenness centrality (0.105) - this node is a cross-community bridge._
- **What connects `Offline`, `Status`, `ToggleHud` to the rest of the system?**
  _302 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07168458781362007 - nodes in this community are weakly interconnected._
- **Why does `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` connect `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)` to `1. Invariants de conception de Wynntils Java (Artemis)`?**
  _High betweenness centrality (0.096) - this node is a cross-community bridge._
- **Should `WynnState` be split into smaller, more focused modules?**
  _Cohesion score 0.11400966183574879 - nodes in this community are weakly interconnected._
- **Why does `enrich()` connect `ItemDatabase` to `lib.rs`, `tooltips.rs`, `04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)`?**
  _High betweenness centrality (0.096) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06455696202531645 - nodes in this community are weakly interconnected._