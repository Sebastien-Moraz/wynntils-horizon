# Graph Report - wynntils-horizon  (2026-12-29)

## Corpus Check
- 38 files · ~34,039 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .toml 1)

## Summary
- 970 nodes · 2143 edges · 25 communities (23 shown, 2 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 108 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2e333fc0`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- actionbar.rs
- state.rs
- Roadmap — Wynntils Horizon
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
- containers.rs
- core/dump.rs
- ItemKind
- Rarity
- search.rs
- StatUnit
- AttackSpeed
- .read

## God Nodes (most connected - your core abstractions)
1. `WynnState` - 30 edges
2. `parse()` - 27 edges
3. `clean()` - 26 edges
4. `JsonValue` - 24 edges
5. `Waypoint` - 24 edges
6. `ItemKind` - 21 edges
7. `Config` - 20 edges
8. `ChatChannel` - 19 edges
9. `Rarity` - 19 edges
10. `WynnCommand` - 19 edges

## Surprising Connections (you probably didn't know these)
- `classify()` --calls--> `clean()`  [INFERRED]
  src/core/chat.rs → src/core/text_strip.rs
- `is_guild_tag()` --calls--> `clean()`  [INFERRED]
  src/core/chat.rs → src/core/text_strip.rs
- `write_entry()` --calls--> `clean()`  [INFERRED]
  src/core/dump.rs → src/core/text_strip.rs
- `parse_name()` --calls--> `clean()`  [INFERRED]
  src/core/items.rs → src/core/text_strip.rs
- `glyph_layout_needs_no_formatting_codes()` --calls--> `strip_codes()`  [INFERRED]
  src/core/items.rs → src/core/text_strip.rs

## Import Cycles
- None detected.

## Communities (25 total, 2 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.08
Nodes (43): ActionBar, classic_line(), cleaned_line_reads_by_position(), click_word(), Coordinates, coordinates(), display_char(), DISPLAY_CHARS (+35 more)

### Community 1 - "state.rs"
Cohesion: 0.05
Nodes (52): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), Sidebar, TERRITORY_LABELS (+44 more)

### Community 2 - "Roadmap — Wynntils Horizon"
Cohesion: 0.07
Nodes (30): Commandes build & test, Documentation & suivi, Graphify, Règles projet, Wynntils Horizon — Agent Guide, Wynntils Horizon, 1. Principes directeurs, 2. Architecture actuelle (Phase 1) (+22 more)

### Community 3 - "hud.rs"
Cohesion: 0.09
Nodes (26): Bar, HudView, BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, draw(), draw_bar() (+18 more)

### Community 4 - "core/spell_cast.rs"
Cohesion: 0.07
Nodes (30): Click, Left, Right, anti_spam_cap_rejects_at_six_clicks(), archer_sequences_are_inverted(), clear_drops_clicks_and_resets_cooldown(), DEFAULT_TICK_INTERVAL, MAX_QUEUED_CLICKS (+22 more)

### Community 6 - "world_render.rs"
Cohesion: 0.07
Nodes (49): an_empty_path_has_no_nearest_point(), assert_close(), chest(), ChestNode, chests_are_unique_per_block(), DEFAULT_PATH_COLOR, finds_chests_within_an_inclusive_radius(), finds_the_nearest_point() (+41 more)

### Community 7 - "rolls.rs"
Cohesion: 0.06
Nodes (48): a_fixed_stat_is_perfect(), a_less_negative_roll_is_better(), a_lower_spell_cost_is_better(), BY_NAME, canonical_stat_name(), ItemDatabase, ItemSpec, LISTED (+40 more)

### Community 8 - "WynnCommand"
Cohesion: 0.11
Nodes (20): commands_change_the_state(), literal_paths(), LITERAL_USAGES, literals(), register(), WynnCommand, ApiRefresh, Demo (+12 more)

### Community 10 - "config.rs"
Cohesion: 0.06
Nodes (55): a_malformed_header_does_not_leak_into_the_previous_section(), assign(), awkward_names_round_trip(), Config, custom(), default_round_trips(), defaults(), every_setting_round_trips() (+47 more)

### Community 11 - "chat.rs"
Cohesion: 0.06
Nodes (53): a_clock_set_back_forgets(), a_new_message_is_cleaned_and_classified(), a_zero_window_never_collapses(), assert_channel(), blank_lines_always_pass(), ChatChannel, Combat, General (+45 more)

### Community 12 - "trackers.rs"
Cohesion: 0.07
Nodes (46): a_bare_lootrun_header_is_active(), a_lootrun_and_a_raid_do_not_mix(), ActiveBuff, applying_refreshes_by_name(), buff(), buff_lines(), buffs_count_down_and_expire(), BuffTracker (+38 more)

### Community 13 - "JsonValue"
Cohesion: 0.09
Nodes (19): integers_are_whole_and_in_range(), JsonValue, Array, Bool, Null, Number, Object, String (+11 more)

### Community 14 - "Waypoint"
Cohesion: 0.11
Nodes (22): WaypointDraft, add_custom_replaces_the_same_name_in_place(), all_active_includes_pois_only_when_shown(), all_active_skips_disabled_waypoints(), builtin_pois(), builtin_pois_are_the_major_cities(), custom(), distances() (+14 more)

### Community 15 - "api_sync.rs"
Cohesion: 0.11
Nodes (20): a_download_is_loaded_and_cached(), a_failed_download_keeps_the_database_and_the_cache(), a_missing_or_broken_cache_is_downloaded_again(), answers_to_other_requests_are_ignored(), API_DB_TOKEN, API_DB_URL, ApiSync, CACHE_FILE (+12 more)

### Community 16 - "items.rs"
Cohesion: 0.11
Nodes (33): assert_glyph_wand(), banner(), crafted_item(), ELEMENTS, emerald_pouch(), glyph_layout_needs_no_formatting_codes(), glyph_layout_separates_base_health_set_bonuses_and_powders(), glyph_wand_lore() (+25 more)

### Community 17 - "containers.rs"
Cohesion: 0.13
Nodes (23): AT, BADGE_SCALE, BADGE_TEXT, badges(), check_drop_lock(), draw_badge(), draw_border(), draw_item() (+15 more)

### Community 18 - "core/dump.rs"
Cohesion: 0.22
Nodes (16): DumpSnapshot, empty_snapshot_renders_cleanly(), format_rust_literal(), formats_ascii_and_pua_codepoints_as_rust_literal(), HeldItemDump, non_ascii_codepoints(), render(), renders_full_snapshot_with_all_sections() (+8 more)

### Community 19 - "ItemKind"
Cohesion: 0.13
Nodes (19): emerald_pouch_kind(), ItemKind, Accessory, Armour, Charm, Crafted, EmeraldPouch, Ingredient (+11 more)

### Community 20 - "Rarity"
Cohesion: 0.13
Nodes (12): name_rarity(), Rarity, .ALL, Crafted, Fabled, Legendary, Mythic, rarity_names_round_trip() (+4 more)

### Community 21 - "search.rs"
Cohesion: 0.22
Nodes (11): all_terms_must_match_across_name_and_lore(), at_prefix_rarity_filter(), empty_and_whitespace_queries(), has_word(), matches_name_and_lore_case_insensitively(), multiple_rarity_filters_match_any(), NO_LORE, rarity_matches_whole_word_only() (+3 more)

### Community 22 - "StatUnit"
Cohesion: 0.18
Nodes (14): count_stars(), parse_leading_value(), parse_trailing_value(), split_number(), split_value(), StatUnit, Per3s, Per4s (+6 more)

### Community 23 - "AttackSpeed"
Cohesion: 0.22
Nodes (9): AttackSpeed, Fast, Normal, Slow, SuperFast, SuperSlow, VeryFast, VerySlow (+1 more)

### Community 24 - ".read"
Cohesion: 0.39
Nodes (5): decode_banners(), LoreFacts, parse_combat_level(), parse_fraction(), parse_powder_slots()

## Knowledge Gaps
- **86 isolated node(s):** `General`, `Guild`, `Party`, `Whisper`, `Loot` (+81 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 261 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `clean()` connect `actionbar.rs` to `state.rs`, `rolls.rs`, `chat.rs`, `trackers.rs`, `items.rs`, `core/dump.rs`, `search.rs`, `.read`?**
  _High betweenness centrality (0.095) - this node is a cross-community bridge._
- **Are the 15 inferred relationships involving `clean()` (e.g. with `parse()` and `.new()`) actually correct?**
  _`clean()` has 15 INFERRED edges - model-reasoned connections that need verification._
- **What connects `General`, `Guild`, `Party` to the rest of the system?**
  _86 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08069381598793364 - nodes in this community are weakly interconnected._
- **Why does `WynnState` connect `state.rs` to `hud.rs`, `core/spell_cast.rs`, `lib.rs`, `WynnCommand`, `core/dump.rs`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Should `state.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.050817160367722165 - nodes in this community are weakly interconnected._
- **Why does `Config` connect `config.rs` to `lib.rs`, `Waypoint`, `containers.rs`?**
  _High betweenness centrality (0.037) - this node is a cross-community bridge._