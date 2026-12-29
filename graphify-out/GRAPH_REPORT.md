# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 88 files · ~195,720 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 5097 nodes · 12269 edges · 200 communities (192 shown, 8 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 582 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `1c8b7af1`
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
- StyledText
- ItemKind
- Rarity
- SearchBox
- item_encoding.rs
- AttackSpeed
- ClientHost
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
- wynntils_api.rs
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
- wynntils_cdn.rs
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
- OverlaySpec
- chat_extras.rs
- WorldMap
- RgbaImage
- emeralds.rs
- MapLayer
- api_v3.rs
- map_tiles.rs
- TileKey
- .draw_places
- parse_styled
- click
- JsonValue
- profiles.rs
- Corner
- Waypoint
- chat_filter.rs
- .mouse_pressed
- Parser
- Region
- .parse
- Element
- streamer_and_info.rs
- TaxRate
- TradeHistory
- Key
- .read
- trade_market_ui.rs
- LoreSectionKind
- classify
- EquipSlot
- map_tile_loader.rs
- .paint
- tm_sales.rs
- RecipientType
- ui_theme.rs
- BankKind
- TradeStatus
- .render_plan
- 1. Models — Items & Gear
- features/mod.rs
- DrawContext
- item_guess.rs
- check
- .read
- .from_title
- Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets
- TradeFilterPresets
- HudView
- item_guide.rs
- StatUnit
- ClassTrackers
- lootrun_manager.rs
- MapTileLoader
- .draw
- world_render.rs
- Button
- TradeMarketState
- quest_compass.rs
- RollGauge
- content_book.rs
- draw_with_layout_extras
- .draw_tiles
- class_trackers.rs
- live_trackers.rs
- emote_and_seaskipper.rs
- Profession
- clean
- SpellSlot
- MenuAction
- GearType
- draw_rings
- Test
- 6. Autres services
- classify_styled
- WarTracker
- .new
- Shared
- .mouse_scrolled
- ItemGuessIndex
- ProfessionTracker
- page
- ContentBookScreen
- 2. Les 11 Handlers (`handlers/`)
- config_store.rs
- BombKind
- ItemGuideScreen
- .draw
- .default
- live_trackers.rs
- RarityFilter
- Anchor
- chat_power.rs
- CategoryFilter
- Section
- draw_labels
- TerritoryAlertTracker
- 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)
- ShieldState
- .default
- 3. Conteneurs, inventaire, marché
- .draw_details
- draw_slot
- slot_bar
- .observe_chat
- .draw
- assert_all
- .from_api_v3_json
- AliasStore
- Session
- FakeHost
- ShamanMask
- Entry
- ActiveModScreen
- ChestTier
- port_position
- Element
- decode_prefix
- tab_rects
- TradeListing
- is_font_glyph
- transcribe_input
- .push
- FilterRule
- Tab
- EmoteAction
- SeaskipperAction
- RedirectKind
- check_drop_lock
- helpers_of_every_kind
- rarity_chips
- Beast
- is_echo
- .observe_bossbar
- recorder

## God Nodes (most connected - your core abstractions)
1. `Shared` - 114 edges
2. `WynnCommand` - 79 edges
3. `ContainerKind` - 63 edges
4. `WynnItem` - 62 edges
5. `StyledText` - 59 edges
6. `Waypoint` - 58 edges
7. `JsonValue` - 51 edges
8. `WynnState` - 49 edges
9. `WorldMapScreen` - 48 edges
10. `TileKey` - 48 edges

## Surprising Connections (you probably didn't know these)
- `2. Écarts concrets dans `/home/dev/wynntils-horizon`` --references--> `enrich()`  [EXTRACTED]
  docs/wynntils-ref/04-gemini-second-opinion.md → src/features/tooltips.rs
- `parse_emerald_pouch()` --calls--> `parse_tier()`  [INFERRED]
  src/core/emeralds.rs → src/core/items.rs
- `parse_emerald_pouch()` --calls--> `clean()`  [INFERRED]
  src/core/emeralds.rs → src/features/ws_sync.rs
- `slot_bar()` --calls--> `parse_emerald_pouch()`  [INFERRED]
  src/features/containers.rs → src/core/emeralds.rs
- `stat_key()` --calls--> `canonical_stat_name()`  [INFERRED]
  src/core/item_weights.rs → src/core/rolls.rs

## Import Cycles
- 2-file cycle: `src/features/map_tile_loader.rs -> src/features/world_map_screen.rs -> src/features/map_tile_loader.rs`
- 2-file cycle: `src/core/dump.rs -> src/core/styled_text.rs -> src/core/dump.rs`

## Communities (200 total, 8 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.07
Nodes (59): ActionBar, Awakened, awakened_charge(), awakened(), banner(), classic_line(), cleaned_line_reads_by_position(), click_word() (+51 more)

### Community 1 - "WynnState"
Cohesion: 0.11
Nodes (24): a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), ActionBarLine, Plain, Styled, badge_joins_world_and_quest(), Connection, Offline (+16 more)

### Community 2 - "AGENTS.md"
Cohesion: 0.29
Nodes (5): Wynntils Horizon, Compiler et lancer / Build and run, Documentation & Planification, Wynntils Horizon, État actuel (Phases 0-2, 1, 2, 3 partielle & 4 partielle)

### Community 3 - "hud.rs"
Cohesion: 0.07
Nodes (43): a_long_objective_is_shown_whole(), a_meter_of_either_kind_is_the_sprint(), ALERT_TEXT, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, combined_panel_stacks_every_row(), default_extras_add_nothing() (+35 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.09
Nodes (21): Click, Left, Right, L, R, anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown() (+13 more)

### Community 5 - "lib.rs"
Cohesion: 0.04
Nodes (13): BANK_PAGE_TICKS, EMERALD_TICKS, EYE_HEIGHT, HudLines, LEFT_BUTTON, LOADOUT_SLOTS, MAX_SHARED_ITEMS, MENTION_SOUND (+5 more)

### Community 6 - "world_render.rs"
Cohesion: 0.15
Nodes (28): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), finds_chests_within_an_inclusive_radius(), finds_the_nearest_point(), length_needs_two_points() (+20 more)

### Community 7 - "rolls.rs"
Cohesion: 0.10
Nodes (23): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), LISTED, live_stat_names_are_the_canonical_ones(), overall_roll() (+15 more)

### Community 8 - "WynnCommand"
Cohesion: 0.04
Nodes (75): commands_change_the_state(), wave_seven_paths(), wave_six_paths(), WynnCommand, Alerts, AliasAdd, AliasList, AliasRemove (+67 more)

### Community 10 - "config.rs"
Cohesion: 0.09
Nodes (36): a_malformed_header_does_not_leak_into_the_previous_section(), assign(), awkward_names_round_trip(), custom(), default_round_trips(), defaults(), every_setting_round_trips(), extreme_positions_round_trip() (+28 more)

### Community 11 - "overlay_editor.rs"
Cohesion: 0.07
Nodes (49): Direction, Down, Left, Right, Up, DPS, HANDLE_REACH, NUDGE_STEP (+41 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (45): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+37 more)

### Community 13 - "json.rs"
Cohesion: 0.16
Nodes (10): integers_are_whole_and_in_range(), MAX_DEPTH, members_keep_their_order_and_the_last_duplicate_wins(), nested_containers(), number(), numbers(), parse(), string() (+2 more)

### Community 14 - "Waypoint"
Cohesion: 0.09
Nodes (26): add_custom_replaces_the_same_name_in_place(), adding_again_at_the_same_place_does_not_stack(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), at(), builtin_pois(), builtin_pois_are_the_major_cities(), custom() (+18 more)

### Community 15 - "territory_sync.rs"
Cohesion: 0.06
Nodes (42): TERRITORY_LIST_URL, a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync (+34 more)

### Community 16 - "items.rs"
Cohesion: 0.07
Nodes (42): assert_glyph_wand(), crafted_item(), DARK_GRAY_RGB, DIVIDER_FONT, durability(), ELEMENTS, EMBLEM_FONTS, emerald_pouch() (+34 more)

### Community 17 - "draw_bar"
Cohesion: 0.24
Nodes (12): badges(), draw_badge(), draw_border(), draw_lock(), draw_marks(), draw_rarity(), draw_search(), drawn() (+4 more)

### Community 18 - "StyledText"
Cohesion: 0.05
Nodes (63): font_path(), is_dialogue_font(), prefix_glyphs(), DumpSnapshot, DumpText, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal() (+55 more)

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
Cohesion: 0.10
Nodes (33): AREA_A, AREA_B, decode(), encode(), encoding_cuts_what_exceeds_the_limits(), every_byte_pair_and_single_byte_round_trips(), every_truncation_is_rejected(), extracts_items_from_a_chat_line() (+25 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - "ClientHost"
Cohesion: 0.17
Nodes (4): add_price_lines(), chat_tab_label(), feet_position(), WynntilsMod

### Community 25 - "tab_list.rs"
Cohesion: 0.11
Nodes (19): Character, character(), CharacterClass, Archer, Assassin, Mage, Shaman, Warrior (+11 more)

### Community 26 - "containers.rs"
Cohesion: 0.04
Nodes (51): ALT, AT, BADGE_SCALE, BADGE_TEXT, BAR, BAR_BACKGROUND, BAR_BORDER, BAR_BORDER_ERROR (+43 more)

### Community 27 - "ContainerSearch"
Cohesion: 0.21
Nodes (6): cancel_if(), container_kind(), ContainerSearch, kind_of(), screens_are_told_apart_by_menu_and_title(), TypedQuery

### Community 28 - "ws_sync.rs"
Cohesion: 0.06
Nodes (47): a_closed_connection_is_reported_and_not_reopened(), a_connection_unknown_to_the_host_is_given_up(), a_new_message_replaces_the_peer(), bad_messages_are_refused(), bad_urls_are_refused(), BROADCAST_INTERVAL_MS, broadcasts_are_two_seconds_apart(), connected() (+39 more)

### Community 29 - "1. Inventaire des Features (`features`)"
Cohesion: 0.12
Nodes (17): 1. Inventaire des Features (`features`), `features.chat`, `features.combat`, `features.commands`, `features.debug`, `features.embellishments`, `features.inventory`, `features.map` (+9 more)

### Community 30 - "combat_qol.rs"
Cohesion: 0.05
Nodes (37): BANDS, chest_has_valuables(), chest_valuables_are_mythics_fableds_and_favorites(), DEFAULT_LOW_HP_THRESHOLD, DEFAULT_POTION_THRESHOLD, draw_edges(), draw_vignettes(), drawn() (+29 more)

### Community 31 - "world_map_screen.rs"
Cohesion: 0.05
Nodes (67): waypoints_are_above_pois(), a_focused_search_takes_the_keys(), a_gamepad_pans_and_marks_the_middle(), a_left_drag_pans_until_released(), ALT, assert_near(), BAR_HEIGHT, bars_and_other_buttons_do_nothing() (+59 more)

### Community 32 - "1. Architecture globale et cycle de vie"
Cohesion: 0.11
Nodes (17): 0. Résumé des points structurants, 1.1 `core/WynntilsMod`, 1.2 `core/components/`, 1.3 `core/consumers/`, 1.4 `core/persisted/`, 1.5 `core/text/`, 1.6 `core/net/`, 1.7 Bus d'événements, connexion, threads (+9 more)

### Community 33 - "Référence Wynntils (Java) — Partie 2 : Models & Services"
Cohesion: 0.10
Nodes (19): 0. Architecture, 2. Models — Personnage, combat, monde, 3.1 Grammaire, 3.2 Logique, 3.3 Types de filtres (ordre d'essai par type de valeur), 3.4 Stat providers (nom = classe sans `StatProvider`, en lowerCamel), 3. `services/itemfilter` — recherche d'items, 4. `services/itemweight` (+11 more)

### Community 34 - "ContainerKind"
Cohesion: 0.05
Nodes (37): ContainerKind, AbilityTree, AccountBank, Aspects, Blacksmith, BlockBank, Bookshelf, CharacterBank (+29 more)

### Community 35 - "sidebar.rs"
Cohesion: 0.17
Nodes (13): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, spacers_and_objective_headers_end_the_tracked_section() (+5 more)

### Community 36 - "tooltips.rs"
Cohesion: 0.10
Nodes (50): ItemCache, ItemDatabase, a_box_name_keeps_its_rarity_color(), add_guess_lines(), append(), append_colored(), append_comparison(), appends_ranges_and_the_overall_roll() (+42 more)

### Community 37 - "item_cache.rs"
Cohesion: 0.15
Nodes (14): CAPACITY, drops_the_oldest_when_full(), fingerprint(), fingerprint_styled(), fingerprints_tell_every_text_apart(), Fnv1a, .PRIME, gives_what_the_parser_does() (+6 more)

### Community 38 - "core/mod.rs"
Cohesion: 0.43
Nodes (5): accepts_wynncraft_addresses(), DOMAINS, is_wynncraft(), normalize_host(), refuses_other_addresses()

### Community 39 - "wynntils_api.rs"
Cohesion: 0.05
Nodes (38): LootPool, WorldEvent, a_file_too_large_is_left_alone_for_a_day(), ANSWER_TIMEOUT, answers_to_other_requests_are_ignored(), CACHE_DIR, CachedFetch, CachedFetch<T> (+30 more)

### Community 40 - "territories.rs"
Cohesion: 0.08
Nodes (29): ActiveWar, bar(), CELL, counts_down_and_replaces_queued_wars(), detects_entering_and_leaving(), estimates_the_time_to_kill_until_the_war_ends(), finds_territories_across_cells_and_negative_coordinates(), last_word() (+21 more)

### Community 41 - "ChestStats"
Cohesion: 0.09
Nodes (16): a_second_mythic_from_one_chest_is_not_a_streak(), ChestStats, counts_saturate(), FindDraft, malformed_input_is_skipped(), MythicFind, mythics_end_streaks_and_keep_their_history(), open() (+8 more)

### Community 42 - "1. Invariants de conception de Wynntils Java (Artemis)"
Cohesion: 0.12
Nodes (16): 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon), 1.1 `StyledText` : ne jamais détruire le style avant de parser, 1.2 `ItemHandler` : parser une seule fois, annoter l'instance, 1.3 `ActionBarHandler` : découpage par font et par segments, 1.4 `ChatHandler` & `RecipientType` : classification par signature de rendu, 1.5 `ContainerModel` : typage explicite des écrans, 1.6 `ItemFilterService` : langage de requête typé sur le modèle, 1.7 `Overlay`, `InfoBoxOverlay`, `BarOverlay` & tooltips (+8 more)

### Community 43 - "wynn_menu.rs"
Cohesion: 0.08
Nodes (33): BUTTON_HEIGHT, DESCRIBED_ROW_HEIGHT, export_config_file(), export_config_file_in(), EXPORT_DIR, export_path(), exported_settings_are_imported_back(), EXTENSION (+25 more)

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
Cohesion: 0.06
Nodes (43): ChatTab, All, Guild, LootCombat, Party, System, Whispers, EMERALDS_PER_EB (+35 more)

### Community 50 - "wynntils_cdn.rs"
Cohesion: 0.07
Nodes (44): builtin_map_pois(), map(), MapPoi, merge_pois(), other_sources_add_only_what_is_new(), bad_entries_are_skipped_and_useless_documents_refused(), CAVES, caves_services_and_combat_features_are_placed() (+36 more)

### Community 51 - "overlay_layout.rs"
Cohesion: 0.09
Nodes (33): anchors_align_to_their_side_of_the_screen(), bad_numbers_never_escape(), BUFFS, default_layout(), default_layout_has_every_overlay_once_without_overlap(), default_layout_is_clear_of_the_native_hud(), EMERALDS, from_toml() (+25 more)

### Community 52 - "world_map.rs"
Cohesion: 0.07
Nodes (32): centers_on_a_known_player(), DEFAULT_CENTER, DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM, DEFAULT_ZOOM, diagonal_and_combined_pans_are_not_faster(), DRAG_THRESHOLD, EASE_RATE (+24 more)

### Community 53 - "WynnItem"
Cohesion: 0.13
Nodes (35): an_unrated_item_has_no_roll_delta(), compare_items(), compares_every_kind_of_delta(), costs_are_inverted_without_a_database(), DATABASE, DiffLine, format_diff_lines(), identical_items_have_nothing_to_show() (+27 more)

### Community 54 - "item_weights.rs"
Cohesion: 0.11
Nodes (25): a_negative_weight_inverts_the_roll(), assert_close(), bad_documents_are_refused_and_bad_entries_skipped(), builtin_presets(), DATABASE, database_name(), DEFAULT_NAME, downloaded_weights_join_the_others() (+17 more)

### Community 55 - "chat.rs"
Cohesion: 0.07
Nodes (45): a_new_message_is_cleaned_and_classified(), AQUA, assert_channel(), ChatChannel, Combat, General, Guild, Loot (+37 more)

### Community 56 - ".new"
Cohesion: 0.11
Nodes (22): a_closed_map_ignores_input(), a_long_frame_is_cut_short(), a_secondary_drag_does_nothing(), assert_near(), center(), centering_glides_and_may_leave_the_world(), dragging_cancels_a_glide(), dragging_during_a_zoom_carries_the_anchor_along() (+14 more)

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
Cohesion: 0.08
Nodes (21): a_hit_after_the_timeout_starts_a_new_fight(), a_longer_window_keeps_older_hits(), an_earlier_time_counts_as_the_latest(), CombatTracker, DEFAULT_COMBAT_TIMEOUT_MS, DEFAULT_WINDOW_MS, dps_averages_over_the_streak_then_the_window(), Element (+13 more)

### Community 61 - "editor"
Cohesion: 0.21
Nodes (22): a_change_of_viewport_ends_the_drag(), a_click_or_a_drag_back_changes_nothing(), a_tiny_overlay_can_still_be_moved(), assert_rect(), cancelling_a_drag_restores_the_overlay(), changing_the_anchor_keeps_the_place(), drag(), dragging_moves_and_reanchors() (+14 more)

### Community 62 - "inventory_extras.rs"
Cohesion: 0.08
Nodes (34): a_bar_shows_anything_above_empty(), bank_page_names_are_set_listed_and_removed(), BANK_PAGES_FILE, BANNER_BACKGROUND, BANNER_HEIGHT, banner_label(), BANNER_MARGIN, banner_place() (+26 more)

### Community 63 - "search.rs"
Cohesion: 0.19
Nodes (22): check_item(), filters_numbers_with_every_operator(), filters_stats_by_any_of_their_names(), filters_text_keys(), filters_the_other_keys(), filters_the_overall_roll(), filters_with_the_stat_key(), helmet() (+14 more)

### Community 64 - ".visible_tiles"
Cohesion: 0.11
Nodes (14): Camera, camera_is_centered_and_round_trips(), close(), ScreenRect, texels_and_world_positions_round_trip(), TileGrid, .MAX_LEVEL, .MAX_TILE_SIZE (+6 more)

### Community 65 - "OverlaySpec"
Cohesion: 0.16
Nodes (8): clamp(), clean_length(), clean_scale(), clean_viewport(), Drag, finite_or(), OverlayEditor, OverlaySpec

### Community 66 - "chat_extras.rs"
Cohesion: 0.14
Nodes (23): at(), bare_coords(), contains_word(), detect_mention(), detects_mentions(), extract_chat_coords(), extracts_chat_coordinates(), in_world() (+15 more)

### Community 67 - "WorldMap"
Cohesion: 0.13
Nodes (17): a_click_selects_the_closest_icon_then_the_territory(), a_secondary_click_places_then_removes_a_waypoint(), hidden_layers_are_neither_drawn_nor_clicked(), Territory, MapTerritory, names(), new_places_are_searched_too(), search_filters_every_kind_of_place() (+9 more)

### Community 68 - "RgbaImage"
Cohesion: 0.14
Nodes (14): Filter, Bilinear, Nearest, halving_averages_each_block_of_four(), image(), nearest_keeps_source_colors(), odd_and_single_pixel_images_resize(), overview_puts_each_child_in_its_corner() (+6 more)

### Community 69 - "emeralds.rs"
Cohesion: 0.05
Nodes (52): a_clock_stepping_back_is_harmless(), an_emptied_inventory_is_not_a_gain(), compact_and_full(), compact_keeps_the_emerald_remainder(), EmeraldAmount, EmeraldBaseline, EmeraldParts, EMERALDS (+44 more)

### Community 70 - "MapLayer"
Cohesion: 0.07
Nodes (26): layers_toggle_independently(), MapLayer, .ALL, Banks, BossAltars, Caves, Cities, CustomWaypoints (+18 more)

### Community 71 - "api_v3.rs"
Cohesion: 0.15
Nodes (14): FIRST, ITEM_DATABASE_URL, ITEM_FIELDS, other_answers_are_not_territories(), parse_territories(), reads_territories(), SECOND, Territory (+6 more)

### Community 72 - "map_tiles.rs"
Cohesion: 0.09
Nodes (34): a_smaller_budget_applies_at_once(), a_tile_past_the_whole_budget_comes_straight_back(), a_tile_the_viewport_only_touches_is_not_visible(), BYTES_PER_PIXEL, cache(), cache_evicts_as_many_as_the_bytes_need(), cache_evicts_the_least_recently_used_past_its_count(), cache_never_passes_its_budget_or_loses_a_handle() (+26 more)

### Community 73 - "TileKey"
Cohesion: 0.20
Nodes (6): budget_counts_what_the_cache_already_holds(), TileBudget, .HORIZON, TileCache<T>, TileKey, MAP_BUDGET

### Community 74 - ".draw_places"
Cohesion: 0.13
Nodes (20): clipped(), draw_grid(), draw_labels(), draw_panel(), draw_player(), draw_territory(), fill_in(), MapView (+12 more)

### Community 75 - "parse_styled"
Cohesion: 0.21
Nodes (16): a_divider_ends_the_set_bonus(), banner(), divider(), dividers_split_the_lore_into_sections(), glyph_layout_separates_base_health_set_bonuses_and_powders(), in_font(), major_id_icon_in_its_font(), parse_styled() (+8 more)

### Community 76 - "click"
Cohesion: 0.17
Nodes (16): WaypointStore, a_drag_pans_without_clicking(), a_second_button_does_not_interfere(), a_secondary_click_only_removes_custom_waypoints(), click(), closing_ends_the_interaction_but_keeps_the_view_settings(), free_waypoint_name(), MapEvent (+8 more)

### Community 77 - "JsonValue"
Cohesion: 0.15
Nodes (9): JsonValue, Array, Bool, Null, Number, Object, String, Listing (+1 more)

### Community 78 - "profiles.rs"
Cohesion: 0.15
Nodes (16): array_elements(), full(), keeps_the_base_without_an_override(), non_finite_positions_are_ignored(), parse_string(), ProfileOverrides, ProfileStore, quote() (+8 more)

### Community 79 - "Corner"
Cohesion: 0.18
Nodes (12): Corner, .ALL, corner_at(), BottomLeft, BottomRight, TopLeft, TopRight, Part (+4 more)

### Community 80 - "Waypoint"
Cohesion: 0.13
Nodes (12): TerritoryIndex, Waypoint, is_own(), match_quality(), Search, Search<'a>, Coords, Name (+4 more)

### Community 81 - "chat_filter.rs"
Cohesion: 0.21
Nodes (17): ChatMessage, format_timestamp(), timestamps_are_the_time_of_day(), EncodedItem, extract_encoded_items(), colored(), item(), lines_are_stamped_classified_and_filtered() (+9 more)

### Community 82 - ".mouse_pressed"
Cohesion: 0.26
Nodes (7): a_right_click_asks_for_a_waypoint_there(), buttons_and_search_box_are_clickable(), contains(), Layout, MapAction, AddWaypoint, the_toolbar_has_room_for_everything()

### Community 84 - "Region"
Cohesion: 0.25
Nodes (7): Region, .ALL, Corkus, Gavel, SilentExpanse, Wynn, regions_are_on_the_map()

### Community 85 - ".parse"
Cohesion: 0.17
Nodes (9): all_terms_must_match_across_name_and_lore(), at_prefix_rarity_filter(), empty_and_whitespace_queries(), matches_name_and_lore_case_insensitively(), multiple_rarity_filters_match_any(), rarity_matches_whole_word_only(), rarity_prefix_filter_is_case_insensitive(), SearchQuery (+1 more)

### Community 86 - "Element"
Cohesion: 0.33
Nodes (6): Element, Air, Earth, Fire, Thunder, Water

### Community 87 - "streamer_and_info.rs"
Cohesion: 0.06
Nodes (28): BuildLoadout, format_duration(), hand_written_infoboxes_are_read_and_bad_ones_skipped(), HIDDEN_COORDS, HIDDEN_GUILD, HIDDEN_WORLD, InfoBox, INFOBOXES_FILE (+20 more)

### Community 88 - "TaxRate"
Cohesion: 0.19
Nodes (8): AskingPrice, break_even_is_the_lowest_price_without_a_loss(), RATES, saturate(), saturate_signed(), TaxRate, Silverbull, Standard

### Community 89 - "TradeHistory"
Cohesion: 0.26
Nodes (5): history_tracks_trades_and_totals(), totals_outlive_the_oldest_trades(), TradeHistory, .CAPACITY, TradeRecord

### Community 90 - "Key"
Cohesion: 0.10
Nodes (17): Filter, has_word(), ItemFilterQuery, Key, Kind, Level, Name, Overall (+9 more)

### Community 91 - ".read"
Cohesion: 0.21
Nodes (10): LoreFacts, Offer, ordinary_names_are_kept_whole(), parse_duration(), parse_integer(), parse_offer(), parse_quantity(), reads_the_players_own_trades() (+2 more)

### Community 92 - "trade_market_ui.rs"
Cohesion: 0.08
Nodes (28): CHIP_BACKGROUND, CHIP_GAP, CHIP_HEIGHT, CHIP_HOVERED, chip_rect(), CHIP_TEXT, CHIP_WIDTH, CHIPS (+20 more)

### Community 93 - "LoreSectionKind"
Cohesion: 0.17
Nodes (11): LoreSection, LoreSectionKind, BaseStats, Footer, Header, Identifications, MajorIds, Powders (+3 more)

### Community 94 - "classify"
Cohesion: 0.38
Nodes (6): classify(), content_book(), glyph_menus(), loot_chests_of_every_tier(), screens_without_a_title(), trade_market_pages()

### Community 95 - "EquipSlot"
Cohesion: 0.18
Nodes (9): EquipSlot, Boots, Bracelet, Chestplate, Helmet, Leggings, Necklace, Ring (+1 more)

### Community 96 - "map_tile_loader.rs"
Cohesion: 0.05
Nodes (54): BUSY_PAUSE, CACHE_DIR, decode(), DOWNLOAD_TIMEOUT, extent(), FIRST_COOLDOWN, GROUND_Y, Job (+46 more)

### Community 98 - "tm_sales.rs"
Cohesion: 0.09
Nodes (26): announced_trades_are_saved_but_never_over_an_unreadable_file(), escape(), FILE_NAME, incomplete_entries_are_dropped(), MARKET_TAG, other_chat_is_not_a_trade(), parse_price(), parse_trade_chat() (+18 more)

### Community 99 - "RecipientType"
Cohesion: 0.12
Nodes (15): is_rank_badges(), prefix_recipient(), RecipientType, Combat, Global, Guild, Info, Local (+7 more)

### Community 100 - "ui_theme.rs"
Cohesion: 0.06
Nodes (38): long_lines_wrap_at_spaces(), BAR_HEALTH, BAR_MANA, bars_fill_by_their_fraction(), BG_CARD, BG_CARD_HOVER, BG_DARK, BG_HEADER (+30 more)

### Community 101 - "BankKind"
Cohesion: 0.11
Nodes (12): bank_page_names_round_trip_through_the_file(), BankKind, Account, .ALL, Block, Bookshelf, Character, Misc (+4 more)

### Community 102 - "TradeStatus"
Cohesion: 0.14
Nodes (15): TradeStatus, Active, Expired, Fulfilled, Sold, Badge, badge(), Tier (+7 more)

### Community 103 - ".render_plan"
Cohesion: 0.13
Nodes (13): Icon, IconKey, Custom, Death, Poi, Quest, MapTarget, Custom (+5 more)

### Community 104 - "1. Models — Items & Gear"
Cohesion: 0.22
Nodes (9): 1.1 Pipeline d'annotation, 1.2 Hiérarchie, 1.3 GearInfo (statique) et GearInstance (exemplaire), 1.4 Stats, rolls, étoiles (`models.stats`), 1.5 Encodage d'items (partage chat), 1.6 Autres models « items », 1.7 Conteneurs (`models.containers`), 1.8 Trade Market (`models.trademarket`) (+1 more)

### Community 105 - "features/mod.rs"
Cohesion: 0.16
Nodes (18): arrow_key(), buttons_confirm_and_cancel(), directions_are_steps_with_y_down(), from_action(), from_direction(), from_event(), from_input(), keyboard_actions_are_left_to_the_key_hook() (+10 more)

### Community 106 - "DrawContext"
Cohesion: 0.21
Nodes (20): draw_button(), draw_card(), draw_card_faded(), draw_centered(), draw_divider(), draw_frame(), draw_header_bar(), draw_ornate_panel() (+12 more)

### Community 107 - "item_guess.rs"
Cohesion: 0.16
Nodes (18): after_icon(), CACHE_FILE, ITEMS, level_range(), lore_rarity(), mythic_bow(), name_rarity(), other_items_are_not_boxes() (+10 more)

### Community 108 - "check"
Cohesion: 0.17
Nodes (13): a_clock_set_back_forgets(), a_zero_window_never_collapses(), blank_lines_always_pass(), ChatFilter, check(), FilterDecision, Allow, Collapse (+5 more)

### Community 109 - ".read"
Cohesion: 0.14
Nodes (16): count_stars(), decode_banners(), is_requirement(), LoreFacts, MajorId, parse_combat_level(), parse_durability(), parse_fraction() (+8 more)

### Community 110 - ".from_title"
Cohesion: 0.22
Nodes (5): is_cosmetic_type(), is_loot_chest(), is_owner(), is_player_trade(), is_store_front()

### Community 111 - "Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets"
Cohesion: 0.12
Nodes (16): 0. Architecture commune, 2.1 Modèle (`core.consumers.overlays`), 2.2 Inventaire (`overlays`), 2.3 Éditeur HUD (`screens.overlays`), 2. Overlays, 3.10 Chemins de lootrun, 3.11 Build Loadouts (`screens.buildloadouts`), 3.12 Divers (+8 more)

### Community 112 - "TradeFilterPresets"
Cohesion: 0.50
Nodes (3): saves_presets_by_name(), TradeFilterPreset, TradeFilterPresets

### Community 113 - "HudView"
Cohesion: 0.25
Nodes (18): Bar, HudView, activity_rows(), buff_rows(), chest_line(), combat_line(), emerald_line(), HudExtras (+10 more)

### Community 114 - "item_guide.rs"
Cohesion: 0.07
Nodes (36): element_name(), a_long_or_hostile_item_is_cut_and_cleaned(), a_shared_item_is_summarized(), ALT, an_encoded_item_decodes_to_the_same(), BAR_HEIGHT, CACHE_FILE, capitalized() (+28 more)

### Community 115 - "StatUnit"
Cohesion: 0.18
Nodes (11): Identification, UNITS, StatUnit, Per3s, Per4s, Per5s, Percent, Raw (+3 more)

### Community 116 - "ClassTrackers"
Cohesion: 0.17
Nodes (7): AbilityCooldown, ClassTrackers, parse_cooldown(), secs_left(), TokenProgress, Totem, TotemTimer

### Community 117 - "lootrun_manager.rs"
Cohesion: 0.08
Nodes (34): DEFAULT_PATH_COLOR, a_tiny_sample_distance_still_skips_duplicates(), CHEST_DEDUP_DIST, DEFAULT_SAMPLE_DIST, DIR_NAME, distance(), EXTENSION, file_in() (+26 more)

### Community 118 - "MapTileLoader"
Cohesion: 0.12
Nodes (13): ancestor(), coarser_tiles_stand_in_for_missing_ones(), Cooldown, create(), file_key(), free(), MapTileLoader, part_index() (+5 more)

### Community 119 - ".draw"
Cohesion: 0.19
Nodes (8): clicks_activate_what_is_under_the_mouse(), contains(), draw_clipped(), draw_toggle(), draws_titles_buttons_and_pills_on_screen(), Layout, middle(), Recorder

### Community 120 - "world_render.rs"
Cohesion: 0.11
Nodes (25): a_lootrun_is_drawn_without_the_waypoints(), a_path_of_one_point_has_no_line(), block_foot(), CHEST_BEAM_HEIGHT, CHEST_COLOR, CHEST_LABEL_HEIGHT, draw_level(), draw_lootrun() (+17 more)

### Community 121 - "Button"
Cohesion: 0.20
Nodes (8): Button, .ALL, Center, Pois, Territories, BUTTON_WIDTH, ZoomIn, ZoomOut

### Community 122 - "TradeMarketState"
Cohesion: 0.09
Nodes (20): a_listing_shown_again_is_not_counted_again(), broken_entries_are_dropped(), classifies_deals_against_the_average(), Deal, Fair, Good, Overpriced, history_is_saved_and_loaded_back() (+12 more)

### Community 123 - "quest_compass.rs"
Cohesion: 0.05
Nodes (56): after_at(), bracketed(), Coords, coords(), counts_each_discovery_once(), Discovery, DISCOVERY_HEADINGS, DiscoveryKind (+48 more)

### Community 124 - "RollGauge"
Cohesion: 0.40
Nodes (3): gauges(), RollGauge, .STAGES

### Community 125 - "content_book.rs"
Cohesion: 0.07
Nodes (29): ALT, BAR_HEIGHT, BOSS_ALTARS, BUTTON_HEIGHT, CHIP_HEIGHT, CONTROL, DIMMED, DUNGEONS (+21 more)

### Community 126 - "draw_with_layout_extras"
Cohesion: 0.24
Nodes (9): content_size(), draw(), draw_notifications(), draw_panel(), draw_with_layout(), draw_with_layout_extras(), finite_or_one(), Recorder (+1 more)

### Community 128 - "class_trackers.rs"
Cohesion: 0.23
Nodes (11): a_completed_token_count_alerts_once(), a_fifth_totem_replaces_the_first(), another_players_totem_is_ignored(), BEAST_STALE_MS, beasts_are_counted_until_their_labels_stop(), MASK_ARROW, MAX_TOTEMS, POWDER_STALE_MS (+3 more)

### Community 129 - "live_trackers.rs"
Cohesion: 0.29
Nodes (8): a_death_leaves_one_waypoint_where_the_player_last_lived(), an_open_chest_counts_once_and_is_persisted(), an_unreadable_file_is_not_overwritten(), kills_damage_and_healing_are_tracked(), LiveTrackers, mythics_of_ones_own_are_recorded_once(), remove(), trackers()

### Community 130 - "emote_and_seaskipper.rs"
Cohesion: 0.07
Nodes (29): BAR_HEIGHT, CELL, DIMMED, EMOTES, HOVERED, INNER_RADIUS, LEFT_BUTTON, LEGEND (+21 more)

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
Cohesion: 0.17
Nodes (14): Config, BUTTONS, escape_closes_and_other_keys_are_left_to_the_game(), key(), keyboard_navigates_wraps_and_activates(), MenuAction, Close, ConfigChanged (+6 more)

### Community 135 - "GearType"
Cohesion: 0.13
Nodes (14): GearType, .ALL, Boots, Bow, Bracelet, Chestplate, Dagger, Helmet (+6 more)

### Community 136 - "draw_rings"
Cohesion: 0.15
Nodes (8): circle_segments(), circle_segments_close_a_flat_circle(), draw_rings(), every_ring_is_drawn_at_the_feet(), RangeRing, RangeVisualizer, Recorder, draw_ranges()

### Community 137 - "Test"
Cohesion: 0.24
Nodes (11): parse_number(), parse_numbers(), parse_text(), Test, Any, Contains, Flag, Is (+3 more)

### Community 138 - "6. Autres services"
Cohesion: 0.40
Nodes (5): 6. Autres services, `athena`, `hades` (présence temps réel), Le reste, `lootrunpaths`

### Community 139 - "classify_styled"
Cohesion: 0.24
Nodes (13): a_prefix_after_words_is_not_one(), captured_text_that_is_not_chat_is_info(), channel_prefixes_need_their_colour(), classify_styled(), dialogue_fonts_are_npc_dialogue(), first_line(), legacy_codes_are_read_from_plain_text(), lines_without_a_prefix_are_read_by_their_words() (+5 more)

### Community 140 - "WarTracker"
Cohesion: 0.08
Nodes (24): a_styled_tower_bar_is_parsed(), a_war_ends_without_its_bar_and_the_next_starts_over(), AURA_TITLE, bar(), BAR, BAR_TIMEOUT_MS, dps_and_eta_count_effective_health(), duration() (+16 more)

### Community 141 - ".new"
Cohesion: 0.19
Nodes (23): encode_rgba(), a_refused_request_pauses_all(), answers_to_other_requests_are_ignored(), blank_tiles_take_no_texture(), downloads_are_few_and_given_up_in_time(), failures_are_retried_less_and_less(), Fixture, missing_tiles_are_asked_for_once() (+15 more)

### Community 142 - "Shared"
Cohesion: 0.08
Nodes (6): alias_path(), copy_line(), or_not_saved(), player_name(), player_position(), Shared

### Community 143 - ".mouse_scrolled"
Cohesion: 0.21
Nodes (8): detail_rect(), detail_rows(), details_show_every_range_and_scroll(), GuideEntry, max_detail_scroll(), range_from(), read_entries(), the_wheel_scrolls_the_list_within_bounds()

### Community 144 - "ItemGuessIndex"
Cohesion: 0.27
Nodes (6): formats_tooltip_lines(), GuessEntry, guesses_by_type_rarity_and_level(), ItemGuessIndex, long_guesses_are_capped(), lore()

### Community 145 - "ProfessionTracker"
Cohesion: 0.22
Nodes (4): huge_amounts_saturate(), ProfessionTracker, Progress, tracks_the_session_and_its_rate()

### Community 146 - "page"
Cohesion: 0.22
Nodes (10): a_database_that_changed_is_refused(), ApiItemPage, item_database_page_url(), ItemPages, merging_settles_names_over_all_pages(), page(), page_urls_start_at_one(), pages_are_requested_until_none_is_missing() (+2 more)

### Community 147 - "ContentBookScreen"
Cohesion: 0.21
Nodes (6): ContentBookAction, Close, None, SetWaypoint, ContentBookScreen, rows()

### Community 148 - "2. Les 11 Handlers (`handlers/`)"
Cohesion: 0.18
Nodes (11): 2.10 `wrappedscreen/WrappedScreenHandler`, 2.1 `actionbar/ActionBarHandler`, 2.2 `bossbar/BossBarHandler`, 2.3 `chat/ChatHandler` + `command/CommandHandler`, 2.4 `container/ContainerQueryHandler`, 2.5 `item/ItemHandler`, 2.6 `labels/LabelHandler`, 2.7 `particle/ParticleHandler` (+3 more)

### Community 149 - "config_store.rs"
Cohesion: 0.23
Nodes (13): config_path(), data_dir(), data_dir_from(), data_dir_prefers_xdg_then_home_then_temp(), DIR_NAME, FILE_NAME, load(), load_from() (+5 more)

### Community 150 - "BombKind"
Cohesion: 0.11
Nodes (18): ActiveBomb, an_announced_expiry_ends_the_bomb_early(), bomb(), BombKind, CombatXp, Dungeon, Loot, LootChest (+10 more)

### Community 151 - "ItemGuideScreen"
Cohesion: 0.17
Nodes (12): categories_cycle_both_ways(), guide(), ItemGuideScreen, list_rect(), many(), names(), rows(), rows_and_chips_show_the_pointer_and_stay_on_screen() (+4 more)

### Community 152 - ".draw"
Cohesion: 0.29
Nodes (6): contains(), draw_clipped(), draw_footer(), draw_panel(), draw_row(), Recorder

### Community 153 - ".default"
Cohesion: 0.25
Nodes (4): ChatCoordsTracker, counts_down_and_clears_attacks(), remembers_the_last_position(), load_profiles()

### Community 154 - "live_trackers.rs"
Cohesion: 0.12
Nodes (17): ChatTrackerEffect, CHEST_FILE, chest_tier(), damage_dealt(), gain(), health_gained(), is_combat_xp(), leading_amount() (+9 more)

### Community 155 - "RarityFilter"
Cohesion: 0.22
Nodes (8): RarityFilter, All, Fabled, Legendary, Mythic, Rare, Set, Unique

### Community 156 - "Anchor"
Cohesion: 0.15
Nodes (11): Anchor, .ALL, BottomCenter, BottomLeft, BottomRight, Center, MiddleLeft, MiddleRight (+3 more)

### Community 157 - "chat_power.rs"
Cohesion: 0.13
Nodes (16): ALIAS_FILE, classify_redirect(), GAVELLIAN_LETTERS, is_blacksmith(), is_objective_finished(), is_unused_points(), MAX_NOTIFICATIONS, MAX_WYNNIC_NUMBER (+8 more)

### Community 158 - "CategoryFilter"
Cohesion: 0.33
Nodes (5): CategoryFilter, Accessory, All, Armour, Weapon

### Community 159 - "Section"
Cohesion: 0.33
Nodes (6): Section, Features, Hud, Inventory, Other, Waypoint

### Community 160 - "draw_labels"
Cohesion: 0.22
Nodes (7): bounds(), draw_labels(), draw_waypoint_labels(), Gui, labels(), labels_are_kept_on_the_screen(), labels_are_pills_over_their_waypoint()

### Community 161 - "TerritoryAlertTracker"
Cohesion: 0.24
Nodes (6): TerritoryAlertTracker, TerritoryAttack, TerritoryEvent, Attacked, Captured, WarQueued

### Community 162 - "4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)"
Cohesion: 0.20
Nodes (10): 4.1 Réseau, paquets, connexion, 4.2 HUD, 4.3 Écrans et conteneurs, 4.4 Infobulles et items, 4.5 Entrées et actions, 4.6 Chat, 4.7 Monde, entités, rendu 3D, 4.8 Démarrage et accesseurs (+2 more)

### Community 163 - "ShieldState"
Cohesion: 0.28
Nodes (5): ShieldState, ArrowShield, GuardianAngels, MantleShield, status_formatting()

### Community 164 - ".default"
Cohesion: 0.22
Nodes (18): an_entry_without_a_position_sets_no_waypoint(), catalog(), click(), click_tab(), discoveries(), discoveries_are_merged_once(), draws_details_within_the_screen(), enter_and_the_button_set_the_waypoint() (+10 more)

### Community 165 - "3. Conteneurs, inventaire, marché"
Cohesion: 0.33
Nodes (6): 3.1 `ContainerSearchFeature`, 3.2 Banque (`PersonalStorageUtilitiesFeature`, `screens.container.widgets`), 3.3 Autres comportements d'inventaire, 3.4 Trade Market, 3.5 Langage de filtre (`services.itemfilter.ItemFilterService`), 3. Conteneurs, inventaire, marché

### Community 166 - ".draw_details"
Cohesion: 0.28
Nodes (7): contains(), draw_clipped(), draw_footer(), draw_panel(), draw_row(), format_distance(), Recorder

### Community 167 - "draw_slot"
Cohesion: 0.27
Nodes (6): bar_shows_the_placeholder_or_the_text_inside_itself(), border_shows_errors_until_they_are_fixed(), clear_rect(), contains(), draw_bar(), draw_slot()

### Community 168 - "slot_bar"
Cohesion: 0.60
Nodes (4): pouches_and_worn_items_have_a_bar(), slot_bar(), SlotBar, SlotBars

### Community 169 - ".observe_chat"
Cohesion: 0.27
Nodes (5): cooldowns_expire_and_refresh(), mask_from_lines(), powder_special_charge(), PowderSpecialState, shields()

### Community 170 - ".draw"
Cohesion: 0.35
Nodes (6): draw_centered(), draw_disc(), draw_tooltip(), draw_wheel(), overlaps(), Recorder

### Community 171 - "assert_all"
Cohesion: 0.18
Nodes (22): assert_all(), assert_generic(), cosmetics(), crafting_stations(), guild_bank(), GUILD_LOGS, guild_menus(), INVENTORY_SCREEN (+14 more)

### Community 172 - ".from_api_v3_json"
Cohesion: 0.18
Nodes (11): ItemSpec, Listing<'a>, malformed_parts_are_skipped(), percent_and_raw_stats_of_an_item_are_told_apart(), range(), reads_items_by_name(), reads_listed_items(), shared_display_names_are_settled() (+3 more)

### Community 173 - "AliasStore"
Cohesion: 0.16
Nodes (6): a_hand_written_file_is_read(), aliases_round_trip_through_toml(), AliasStore, toml_quote(), toml_string(), toml_token()

### Community 174 - "Session"
Cohesion: 0.20
Nodes (4): SpellCast, started(), text_spell(), Session

### Community 176 - "ShamanMask"
Cohesion: 0.15
Nodes (8): mask_from_subtitle(), ShamanMask, .ALL, Awakened, Coward, Fanatic, Heretic, Lunatic

### Community 177 - "Entry"
Cohesion: 0.18
Nodes (6): Category, BossAltar, Discovery, Dungeon, Raid, Entry

### Community 178 - "ActiveModScreen"
Cohesion: 0.22
Nodes (9): ActiveModScreen, ContentBook, EmoteWheel, HudEditor, ItemGuide, None, Seaskipper, WorldMap (+1 more)

### Community 179 - "ChestTier"
Cohesion: 0.25
Nodes (7): ChestTier, .ALL, RewardChest, Tier1, Tier2, Tier3, Tier4

### Community 180 - "port_position"
Cohesion: 0.29
Nodes (10): clicks_hit_the_port_under_the_mouse(), Port, port(), port_at(), port_position(), PORTS, ports_are_projected_north_up_and_to_scale_on_screen(), project() (+2 more)

### Community 181 - "Element"
Cohesion: 0.25
Nodes (8): Element, Air, .ALL, Earth, Fire, Thunder, Water, Powder

### Community 183 - "tab_rects"
Cohesion: 0.23
Nodes (11): button_rect(), chip_width(), detail_rect(), list_rect(), search_rect(), Sort, Distance, Level (+3 more)

### Community 184 - "TradeListing"
Cohesion: 0.33
Nodes (5): Title, TradeListing, TradeSide, Buy, Sell

### Community 185 - "is_font_glyph"
Cohesion: 0.25
Nodes (7): is_font_glyph(), each_filter_hides_only_its_messages(), is_level_up(), is_party_finder(), is_system_tip(), is_welcome(), MessageFilterRules

### Community 186 - "transcribe_input"
Cohesion: 0.29
Nodes (8): bracketed(), brackets_are_transcribed_and_the_rest_is_kept(), letter(), push_wynnic(), push_wynnic_number(), transcribe_input(), unclosed_brackets_are_left_alone(), wynnic_numbers_are_transcribed()

### Community 187 - ".push"
Cohesion: 0.39
Nodes (4): GameNotifications, Notification, notifications_expire(), only_the_newest_notifications_are_kept()

### Community 188 - "FilterRule"
Cohesion: 0.25
Nodes (5): FilterRule, LevelUp, PartyFinder, Tips, Welcome

### Community 189 - "Tab"
Cohesion: 0.25
Nodes (7): Tab, All, BossAltars, Discoveries, Dungeons, Raids, WorldEvents

### Community 190 - "EmoteAction"
Cohesion: 0.32
Nodes (6): EmoteAction, Close, None, Selected, EmoteWheelScreen, select()

### Community 191 - "SeaskipperAction"
Cohesion: 0.32
Nodes (5): SeaskipperAction, Close, None, SetWaypoint, SeaskipperScreen

### Community 192 - "RedirectKind"
Cohesion: 0.29
Nodes (7): RedirectKind, Blacksmith, GuildObjective, LoginAnnouncement, LowMana, PotionUsed, SkillPoints

### Community 193 - "check_drop_lock"
Cohesion: 0.36
Nodes (4): check_drop_lock(), container_stacks(), storage_page(), valuables_left()

### Community 195 - "rarity_chips"
Cohesion: 0.53
Nodes (5): category_chips(), chip_row(), chips_filter_by_rarity_and_category(), click(), rarity_chips()

### Community 196 - "Beast"
Cohesion: 0.40
Nodes (5): Beast, Crow, Hound, Snake, BeastSeen

### Community 197 - "is_echo"
Cohesion: 0.47
Nodes (5): is_echo(), Source, First, Second, Unpaired

### Community 199 - "recorder"
Cohesion: 0.67
Nodes (3): a_far_player_stays_on_the_map(), recorder(), the_wheel_highlights_the_hovered_wedge_and_stays_on_screen()

## Knowledge Gaps
- **473 isolated node(s):** `Woodcutting`, `Mining`, `Fishing`, `Farming`, `Alchemism` (+468 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1459 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Shared` connect `Shared` to `WynnState`, `core/spell_cast.rs`, `lib.rs`, `overlay_editor.rs`, `territory_sync.rs`, `ClientHost`, `tab_list.rs`, `ContainerSearch`, `ws_sync.rs`, `combat_qol.rs`, `tooltips.rs`, `wynntils_api.rs`, `commands.rs`, `item_weights.rs`, `WorldMap`, `emeralds.rs`, `click`, `profiles.rs`, `Waypoint`, `streamer_and_info.rs`, `tm_sales.rs`, `BankKind`, `check`, `ClassTrackers`, `lootrun_manager.rs`, `MapTileLoader`, `TradeMarketState`, `quest_compass.rs`, `live_trackers.rs`, `MenuAction`, `draw_rings`, `WarTracker`, `ItemGuessIndex`, `ProfessionTracker`, `ContentBookScreen`, `BombKind`, `ItemGuideScreen`, `.default`, `TerritoryAlertTracker`, `AliasStore`, `ActiveModScreen`, `is_font_glyph`, `.push`, `FilterRule`, `EmoteAction`, `SeaskipperAction`, `check_drop_lock`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **What connects `Woodcutting`, `Mining`, `Fishing` to the rest of the system?**
  _473 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07192460317460317 - nodes in this community are weakly interconnected._
- **Why does `enrich()` connect `tooltips.rs` to `ClientHost`, `1. Invariants de conception de Wynntils Java (Artemis)`, `item_weights.rs`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Should `WynnState` be split into smaller, more focused modules?**
  _Cohesion score 0.10815602836879433 - nodes in this community are weakly interconnected._
- **Why does `2. Écarts concrets dans `/home/dev/wynntils-horizon`` connect `1. Invariants de conception de Wynntils Java (Artemis)` to `tooltips.rs`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Should `hud.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06972789115646258 - nodes in this community are weakly interconnected._