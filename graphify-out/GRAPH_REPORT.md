# Graph Report - wynntils-horizon  (2026-12-28)

## Corpus Check
- 19 files · ~9,581 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 2 file(s) not represented in the graph (top: (none) 1, .toml 1)

## Summary
- 257 nodes · 510 edges · 10 communities (8 shown, 2 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 20 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- actionbar.rs
- state.rs
- Roadmap — Wynntils Horizon
- hud.rs
- tab_list.rs
- lib.rs
- sidebar.rs
- clean
- commands.rs
- mod-wynntils_horizon

## God Nodes (most connected - your core abstractions)
1. `WynnState` - 24 edges
2. `parse()` - 17 edges
3. `parse()` - 14 edges
4. `draw()` - 13 edges
5. `parse()` - 12 edges
6. `Session` - 11 edges
7. `WynntilsMod` - 11 edges
8. `Gauge` - 10 edges
9. `SpellCast` - 10 edges
10. `on_wynn()` - 10 edges

## Surprising Connections (you probably didn't know these)
- `parse()` --calls--> `clean()`  [INFERRED]
  src/core/actionbar.rs → src/core/text_strip.rs
- `parse()` --calls--> `strip_codes()`  [INFERRED]
  src/core/actionbar.rs → src/core/text_strip.rs
- `parse()` --calls--> `find_world()`  [INFERRED]
  src/core/sidebar.rs → src/core/tab_list.rs
- `parse()` --calls--> `clean()`  [INFERRED]
  src/core/sidebar.rs → src/core/text_strip.rs
- `parse()` --calls--> `clean()`  [INFERRED]
  src/core/tab_list.rs → src/core/text_strip.rs

## Import Cycles
- None detected.

## Communities (10 total, 2 thin omitted)

### Community 0 - "actionbar.rs"
Cohesion: 0.09
Nodes (40): ActionBar, classic_line(), cleaned_line_reads_by_position(), Click, Left, Right, click_word(), Coordinates (+32 more)

### Community 1 - "state.rs"
Cohesion: 0.13
Nodes (20): Sidebar, TrackedQuest, a_faded_action_bar_ends_the_spell(), a_new_connection_keeps_only_the_switches(), badge_joins_world_and_quest(), Bar, Connection, Offline (+12 more)

### Community 2 - "Roadmap — Wynntils Horizon"
Cohesion: 0.07
Nodes (30): Commandes build & test, Documentation & suivi, Graphify, Règles projet, Wynntils Horizon — Agent Guide, Wynntils Horizon, 1. Principes directeurs, 2. Architecture actuelle (Phase 1) (+22 more)

### Community 3 - "hud.rs"
Cohesion: 0.10
Nodes (21): BACKGROUND, BADGE_TEXT, BAR_HEIGHT, BAR_WIDTH, draw(), draw_bar(), ELEMENT, element() (+13 more)

### Community 4 - "tab_list.rs"
Cohesion: 0.12
Nodes (19): Character, character(), CharacterClass, Archer, Assassin, Mage, Shaman, Warrior (+11 more)

### Community 6 - "sidebar.rs"
Cohesion: 0.15
Nodes (14): EVENT_LABELS, HEADERS, is_header(), labelled(), labelled_lines(), parse(), TERRITORY_LABELS, tracked() (+6 more)

### Community 7 - "clean"
Cohesion: 0.21
Nodes (11): a_dangling_code_is_dropped(), clean(), clean_drops_glyphs_and_collapses_spaces(), ordinary_unicode_survives(), removes_legacy_and_hex_codes(), strip_codes(), accepts_wynncraft_addresses(), DOMAINS (+3 more)

### Community 8 - "commands.rs"
Cohesion: 0.21
Nodes (9): commands_change_the_state(), literal_paths(), literals(), register(), USAGES, WynnCommand, Demo, Status (+1 more)

## Knowledge Gaps
- **11 isolated node(s):** `mod-wynntils_horizon`, `Left`, `Right`, `Offline`, `Archer` (+6 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 85 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `WynnState` connect `state.rs` to `commands.rs`, `lib.rs`, `sidebar.rs`?**
  _High betweenness centrality (0.168) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `parse()` (e.g. with `clean()` and `strip_codes()`) actually correct?**
  _`parse()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `mod-wynntils_horizon`, `Left`, `Right` to the rest of the system?**
  _11 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `actionbar.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.09158186864014801 - nodes in this community are weakly interconnected._
- **Why does `HudView` connect `state.rs` to `hud.rs`?**
  _High betweenness centrality (0.087) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `parse()` (e.g. with `find_world()` and `clean()`) actually correct?**
  _`parse()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `state.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12560975609756098 - nodes in this community are weakly interconnected._