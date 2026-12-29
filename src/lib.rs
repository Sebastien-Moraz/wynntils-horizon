//! A Wynncraft client overlay and QoL suite for Horizon.
//! `core` reads the server's texts and models game state in pure Rust, `features` adapts them to
//! `mod_api`, and this file wires both to the game's hooks.
#![deny(unsafe_code)]

#[allow(dead_code)]
mod core;
mod features;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mod_api::{
    ClientChatReceivedEvent, ClientHost, ClientHttpResponseEvent, ClientTickPostEvent,
    CommandEvent, Flow, GuiLayerDrawEvent, GuiLayerPreEvent, Hooks, InputKeyEvent,
    ItemIconDrawEvent, ItemTooltipEvent, KeyMappingPreEvent, MinimapMarkersEvent,
    RegisterClientCommandsEvent, RegisterHudElementsEvent, RegistrationContext,
    RenderLevelStageEvent, ScreenCharTypedPreEvent, ScreenClosingEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderForegroundEvent,
    ScreenRenderPostEvent, ScreenRenderPreEvent, Text,
};

use crate::core::chat::{ChatFilter, ChatTab, FilterDecision};
use crate::core::chest_tracker::ChestStats;
use crate::core::combat::CombatTracker;
use crate::core::config::Config;
use crate::core::emeralds::{EmeraldAmount, RateKind, SessionRateTracker, parse_emerald_pouch};
use crate::core::item_cache::ItemCache;
use crate::core::lootrun::LootrunPath;
use crate::core::profiles::{ProfileOverrides, ProfileStore};
use crate::core::spell_cast::SpellQueue;
use crate::core::state::WynnState;
use crate::core::territories::TerritoryIndex;
use crate::core::waypoints::{Waypoint, WaypointKind, WaypointStore};
use crate::features::api_sync::ApiSync;
use crate::features::commands::{self, WynnCommand};
use crate::features::containers::ContainerSearch;
use crate::features::overlay_editor::{self, HudEditorScreen};
use crate::features::styled_text::from_mod_text;
use crate::features::world_map_screen::{MOD_ID, MapAction, WorldMapScreen};
use crate::features::{
    chat_filter, config_store, containers, dump, hud, spell_cast, sync, tooltips, world_render,
};

/// A standing player's eyes above their feet.
const EYE_HEIGHT: f64 = 1.62;
const PROFILES_FILE: &str = "profiles.toml";

/// Which of the mod's screens is on Horizon's mod screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ActiveModScreen {
    #[default]
    None,
    HudEditor,
    WorldMap,
}

struct Shared {
    state: WynnState,
    config: Config,
    api_sync: ApiSync,
    spell_queue: SpellQueue,
    search: ContainerSearch,
    items: ItemCache,
    waypoints: WaypointStore,
    active_waypoints: Vec<Waypoint>,
    lootrun_path: Option<LootrunPath>,
    chat_filter: ChatFilter,
    ticks: u64,
    last_overlay_chat: Option<String>,
    active_screen: ActiveModScreen,
    /// Opened on the next tick: the chat screen is still up while a command runs.
    pending_screen: ActiveModScreen,
    hud_editor: HudEditorScreen,
    world_map: WorldMapScreen,
    last_viewport: [f32; 2],
    /// Lines for the chat from hooks that can't write to it.
    notices: Vec<String>,
    active_chat_tab: ChatTab,
    profiles: ProfileStore,
    active_profile: Option<String>,
    chest_stats: ChestStats,
    combat: CombatTracker,
    emerald_rates: SessionRateTracker,
    /// The emeralds held when last counted, to tell what was gained since.
    emeralds_held: Option<u64>,
    session_start: Instant,
    territories: TerritoryIndex,
}

impl Default for Shared {
    fn default() -> Self {
        let config = config_store::load();
        let mut state = WynnState::default();
        state.set_hud_enabled(config.hud_enabled);

        let mut waypoints = WaypointStore {
            custom: config.waypoints.clone(),
            show_pois: config.show_pois,
            ..WaypointStore::default()
        };
        let active_waypoints = waypoints.all_active();
        let spell_queue = SpellQueue::new(config.spell_tick_interval);
        let api_sync = ApiSync::load_cached();

        // Keep waypoints mutable-ready for future updates.
        let _ = &mut waypoints;

        Self {
            state,
            config,
            api_sync,
            spell_queue,
            search: ContainerSearch::default(),
            items: ItemCache::default(),
            waypoints,
            active_waypoints,
            lootrun_path: None,
            chat_filter: ChatFilter::default(),
            ticks: 0,
            last_overlay_chat: None,
            active_screen: ActiveModScreen::None,
            pending_screen: ActiveModScreen::None,
            hud_editor: HudEditorScreen::new(overlay_editor::load_layout()),
            world_map: WorldMapScreen::default(),
            last_viewport: [0.0, 0.0],
            notices: Vec::new(),
            active_chat_tab: ChatTab::All,
            profiles: load_profiles(),
            active_profile: None,
            chest_stats: ChestStats::default(),
            combat: CombatTracker::default(),
            emerald_rates: SessionRateTracker::new(
                SessionRateTracker::DEFAULT_WINDOW,
                Duration::ZERO,
            ),
            emeralds_held: None,
            session_start: Instant::now(),
            territories: TerritoryIndex::default(),
        }
    }
}

impl Shared {
    fn refresh_waypoints(&mut self) {
        self.waypoints.show_pois = self.config.show_pois;
        self.active_waypoints = self.waypoints.all_active();
    }

    fn save_config(&mut self) {
        self.config.hud_enabled = self.state.hud_enabled();
        self.config.waypoints = self.waypoints.custom.clone();
        let _ = config_store::save(&self.config);
    }

    /// The mod's screen the player is looking at, if it is one of ours.
    fn screen_of(&self, host: &dyn ClientHost) -> ActiveModScreen {
        if host.mod_screen() == Some(MOD_ID) {
            self.active_screen
        } else {
            ActiveModScreen::None
        }
    }

    fn open_pending_screen(&mut self, host: &mut dyn ClientHost) {
        let screen = std::mem::take(&mut self.pending_screen);
        if screen == ActiveModScreen::None {
            return;
        }
        if host.mod_screen_open(MOD_ID) {
            self.active_screen = screen;
        } else {
            self.notices.push("Couldn't open the screen".to_owned());
        }
    }

    fn map_action(&mut self, host: &dyn ClientHost, action: MapAction) {
        let MapAction::AddWaypoint { name, x, z } = action;
        let y = player_position(host).map_or(64, |[_, y, _]| y.floor() as i32);
        self.notices
            .push(format!("Waypoint '{name}' added at ({x}, {y}, {z})"));
        self.waypoints
            .add_custom(Waypoint::new(name, x, y, z, WaypointKind::Custom));
        self.refresh_waypoints();
        self.save_config();
    }

    fn save_profile(&mut self, name: String) -> String {
        let presets = self.profiles.get(&name);
        let overrides = ProfileOverrides {
            spell_macros_enabled: Some(self.config.spell_macros_enabled),
            hud_enabled: Some(self.state.hud_enabled()),
            hide_vanilla_hud: Some(self.config.hide_vanilla_hud),
            hud_x: Some(self.config.hud_x),
            hud_y: Some(self.config.hud_y),
            locked_slots: Some(self.config.locked_slots.clone()),
            search_presets: presets.and_then(|profile| profile.search_presets.clone()),
        };
        self.profiles.insert(name.clone(), overrides);
        self.active_profile = Some(name.clone());
        match save_profiles(&self.profiles) {
            Ok(()) => format!("Profile '{name}' saved"),
            Err(err) => format!("Profile '{name}' not saved to disk: {err}"),
        }
    }

    fn load_profile(&mut self, name: String) -> String {
        if self.profiles.get(&name).is_none() {
            return format!("No profile named '{name}'");
        }
        // `save_config` reads the HUD's switch from the state.
        self.config.hud_enabled = self.state.hud_enabled();
        self.config = self.profiles.resolve(&self.config, Some(&name));
        self.state.set_hud_enabled(self.config.hud_enabled);
        if !self.config.spell_macros_enabled {
            self.spell_queue.clear();
        }
        self.refresh_waypoints();
        self.save_config();
        let answer = format!("Profile '{name}' loaded");
        self.active_profile = Some(name);
        answer
    }

    /// Counts the emeralds carried, records what was gained since the last count and reports.
    fn emeralds(&mut self, host: &dyn ClientHost) -> Vec<String> {
        let now = self.session_start.elapsed();
        let held = host.local_inventory().map(|slots| {
            slots
                .iter()
                .flatten()
                .filter_map(|stack| {
                    let name = stack.display_name_plain(host)?;
                    let mut value = commands::emerald_value(&stack.item().id(host), &name);
                    // Lore is only read for pouches.
                    if name.contains("Pouch") {
                        let lore: Vec<String> = stack.lore(host).iter().map(Text::plain).collect();
                        if let Some((_, held)) = parse_emerald_pouch(&name, &lore) {
                            value = held.0;
                        }
                    }
                    Some(value.saturating_mul(u64::from(stack.count())))
                })
                .fold(0, u64::saturating_add)
        });
        if let Some(held) = held {
            let gained = held.saturating_sub(self.emeralds_held.unwrap_or(held));
            self.emerald_rates.record(RateKind::Emeralds, gained, now);
            self.emeralds_held = Some(held);
        }
        commands::format_emeralds(held.map(EmeraldAmount), &self.emerald_rates, now)
    }
}

/// Where the player stands, from the camera: screen hooks are given no player position. In third
/// person it is the camera's place, a few blocks off.
fn player_position(host: &dyn ClientHost) -> Option<[f64; 3]> {
    host.camera()
        .map(|camera| camera.position)
        .map(|[x, y, z]| [x, y - EYE_HEIGHT, z])
}

fn load_profiles() -> ProfileStore {
    std::fs::read_to_string(config_store::data_dir().join(PROFILES_FILE)).map_or_else(
        |_| ProfileStore::default(),
        |toml| ProfileStore::from_toml(&toml),
    )
}

fn save_profiles(profiles: &ProfileStore) -> std::io::Result<()> {
    let dir = config_store::data_dir();
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(PROFILES_FILE), profiles.to_toml())
}

#[derive(Default)]
struct WynntilsMod {
    shared: Mutex<Shared>,
}

impl WynntilsMod {
    /// The state is whole between statements, so a panic elsewhere doesn't make it unusable.
    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[mod_api::horizon_mod]
impl Hooks for WynntilsMod {
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let shared = &mut *self.shared();
        sync::sync(host, &mut shared.state, shared.ticks);
        if shared.state.on_wynncraft() {
            shared.api_sync.ensure_loaded(host);
            spell_cast::tick(host, &mut shared.spell_queue);
        } else if !shared.spell_queue.is_empty() {
            shared.spell_queue.clear();
        }
        shared.ticks = shared.ticks.wrapping_add(1);
        shared.open_pending_screen(host);
        for line in shared.notices.drain(..) {
            // Short lines, which are never refused.
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {line}")));
        }
    }

    fn client_chat_received(
        &self,
        _: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        let plain = event.message.plain();
        let mut shared = self.shared();
        if event.overlay {
            if shared.state.on_wynncraft() {
                let styled = from_mod_text(event.message);
                shared.state.update_action_bar_styled(Some(&styled));
            }
            shared.last_overlay_chat = Some(plain);
            return Flow::Continue;
        }
        if shared.state.on_wynncraft() {
            let tab = shared.active_chat_tab;
            let result = chat_filter::process_styled(event.message, &mut shared.chat_filter, tab);
            match result.decision {
                FilterDecision::Hide => return Flow::Cancel,
                FilterDecision::Collapse { count } => {
                    let prefix = chat_filter::timestamp_prefix(result.message.timestamp_secs);
                    *event.message = Text::literal(format!("{prefix}{plain} [x{count}]"));
                }
                FilterDecision::Allow => {
                    if !result.shared_items.is_empty() {
                        let summary = result.shared_items.join(" ");
                        event
                            .message
                            .children
                            .push(Text::literal(format!(" {summary}")));
                    }
                }
            }
        }
        Flow::Continue
    }

    fn client_http_response(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientHttpResponseEvent<'_>,
    ) {
        let notice = self.shared().api_sync.handle_response(event);
        if let Some(msg) = notice {
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {msg}")));
        }
    }

    fn register_hud_elements(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterHudElementsEvent<'_>,
    ) {
        event.elements.push(hud::element());
    }

    fn gui_layer_pre(&self, _: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        let shared = self.shared();
        if hud::should_hide_vanilla(
            event.layer,
            shared.config.hide_vanilla_hud,
            shared.state.on_wynncraft(),
            shared.state.hud_enabled(),
        ) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        // The debug overlay's text is in the same corner.
        if event.layer != hud::ELEMENT || host.debug_overlay_visible() {
            return;
        }
        let mut shared = self.shared();
        shared.last_viewport = event.draw.size();
        // The editor draws its own preview.
        if shared.screen_of(host) == ActiveModScreen::HudEditor {
            return;
        }
        if let Some(view) = shared.state.hud() {
            hud::draw_with_layout(event.draw, &view, shared.hud_editor.layout());
        }
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let shared = &mut *self.shared();
        if shared.state.on_wynncraft() && shared.config.tooltip_rolls {
            tooltips::enrich(host, event, &shared.api_sync.db, &mut shared.items);
        }
    }

    fn item_icon_draw(&self, host: &dyn ClientHost, event: &mut ItemIconDrawEvent<'_>) -> Flow {
        let shared = &mut *self.shared();
        if shared.state.on_wynncraft() {
            containers::draw_slot(
                host,
                event,
                &shared.config,
                &mut shared.search,
                &mut shared.items,
            );
        }
        Flow::Continue
    }

    fn screen_render_pre(&self, _: &dyn ClientHost, event: &mut ScreenRenderPreEvent<'_>) -> Flow {
        self.shared().search.begin_frame(event.screen);
        Flow::Continue
    }

    fn screen_render_foreground(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenRenderForegroundEvent<'_>,
    ) {
        let mut shared = self.shared();
        shared.search.draw_marks(event.draw);
        // Here and not in Post, so that tooltips and the carried stack stay above the bar.
        if shared.state.on_wynncraft() {
            shared.search.draw_bar(event.draw, event.screen);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let shared = &mut *self.shared();
        shared.search.end_frame();
        match shared.screen_of(host) {
            ActiveModScreen::None => {}
            ActiveModScreen::HudEditor => {
                shared.last_viewport = event.draw.size();
                let view = shared.state.hud();
                shared
                    .hud_editor
                    .draw(event.draw, event.screen, view.as_deref());
            }
            ActiveModScreen::WorldMap => {
                shared.last_viewport = event.draw.size();
                shared.world_map.draw(
                    event.draw,
                    event.screen,
                    player_position(host),
                    host.local_rotation().map(|[yaw, _]| yaw),
                    &shared.active_waypoints,
                    &shared.territories,
                );
            }
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        let (mouse, viewport) = (event.screen.mouse, shared.last_viewport);
        match shared.screen_of(host) {
            ActiveModScreen::HudEditor => {
                return shared
                    .hud_editor
                    .mouse_pressed(mouse, event.button, viewport);
            }
            ActiveModScreen::WorldMap => {
                let (flow, action) = shared
                    .world_map
                    .mouse_pressed(mouse, event.button, viewport);
                if let Some(action) = action {
                    shared.map_action(host, action);
                }
                return flow;
            }
            ActiveModScreen::None => {}
        }
        if shared.state.on_wynncraft() {
            return shared.search.mouse_pressed(mouse, event.button);
        }
        Flow::Continue
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        let (mouse, viewport) = (event.screen.mouse, shared.last_viewport);
        match shared.screen_of(host) {
            ActiveModScreen::HudEditor => {
                shared
                    .hud_editor
                    .mouse_dragged(mouse, event.button, viewport)
            }
            ActiveModScreen::WorldMap => {
                shared
                    .world_map
                    .mouse_dragged(mouse, event.button, viewport)
            }
            ActiveModScreen::None => Flow::Continue,
        }
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        match shared.screen_of(host) {
            ActiveModScreen::HudEditor => shared.hud_editor.mouse_released(event.button),
            ActiveModScreen::WorldMap => shared.world_map.mouse_released(event.button),
            ActiveModScreen::None => shared.search.mouse_released(event.button),
        }
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        if shared.screen_of(host) != ActiveModScreen::WorldMap {
            return Flow::Continue;
        }
        let viewport = shared.last_viewport;
        shared
            .world_map
            .mouse_scrolled(event.screen.mouse, event.scroll[1], viewport)
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        match shared.screen_of(host) {
            ActiveModScreen::HudEditor => {
                return shared.hud_editor.key_pressed(event.key, event.modifiers);
            }
            ActiveModScreen::WorldMap => {
                let player = player_position(host);
                return shared.world_map.key_pressed(event.key, player);
            }
            ActiveModScreen::None => {}
        }
        if shared.state.on_wynncraft() {
            let search = &mut shared.search;
            return search.key_pressed(event.screen, event.key, event.modifiers);
        }
        Flow::Continue
    }

    fn screen_char_typed_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        let mut shared = self.shared();
        if shared.state.on_wynncraft() {
            return shared.search.char_typed(event.screen, event.c);
        }
        Flow::Continue
    }

    fn screen_closing(&self, _: &dyn ClientHost, _: &mut ScreenClosingEvent<'_>) {
        let mut shared = self.shared();
        shared.search.screen_closed();
        // Not gated on `mod_screen`, which may no longer name the screen being replaced.
        if shared.active_screen == ActiveModScreen::HudEditor && shared.hud_editor.take_dirty() {
            let _ = overlay_editor::save_layout(shared.hud_editor.layout());
        }
        shared.active_screen = ActiveModScreen::None;
    }

    fn key_mapping_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut KeyMappingPreEvent<'_>,
    ) -> Flow {
        let shared = self.shared();
        if shared.state.on_wynncraft() {
            return containers::check_drop_lock(host, event, &shared.config);
        }
        Flow::Continue
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        let mut shared = self.shared();
        if shared.state.on_wynncraft() {
            let class = shared.state.character_class();
            let enabled = shared.config.spell_macros_enabled;
            spell_cast::on_key(host, event, &mut shared.spell_queue, class, enabled);
        }
    }

    fn render_level_stage(&self, _: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        let shared = self.shared();
        if shared.state.on_wynncraft() {
            world_render::draw_level(
                event,
                &shared.active_waypoints,
                shared.lootrun_path.as_ref(),
                shared.config.show_waypoints_3d,
            );
        }
    }

    fn minimap_markers(&self, _: &dyn ClientHost, event: &mut MinimapMarkersEvent<'_>) {
        let shared = self.shared();
        if shared.state.on_wynncraft() {
            world_render::fill_minimap_markers(
                event,
                &shared.active_waypoints,
                shared.config.show_waypoints_minimap,
            );
        }
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        commands::register(event.commands);
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let invocation = host
            .client_session()
            .client_command_invocation(event.command);
        let Some(invocation) = invocation else {
            return Flow::Continue;
        };
        let Some(command) = WynnCommand::from_invocation(&invocation) else {
            return Flow::Continue;
        };

        let answer = match command {
            WynnCommand::Dump => {
                let shared = self.shared();
                dump::run(host, &shared.state, shared.last_overlay_chat.as_deref())
            }
            WynnCommand::VanillaHud(on) => {
                let mut shared = self.shared();
                shared.config.hide_vanilla_hud = !on;
                shared.save_config();
                vec![if on {
                    "Vanilla HUD bars shown".to_owned()
                } else {
                    "Vanilla HUD bars hidden on Wynncraft".to_owned()
                }]
            }
            WynnCommand::LockHeld => {
                let Some(slot) = host.local_selected_slot() else {
                    let _ = host.chat_line(Text::literal("[Wynntils] No active hotbar slot"));
                    return Flow::Cancel;
                };
                let mut shared = self.shared();
                let locked = shared.config.toggle_locked_slot(slot);
                shared.save_config();
                vec![if locked {
                    format!("Locked hotbar slot {slot}")
                } else {
                    format!("Unlocked hotbar slot {slot}")
                }]
            }
            WynnCommand::SearchClear => {
                self.shared().search.input.clear();
                vec!["Container search cleared".to_owned()]
            }
            WynnCommand::Search(query) => {
                self.shared().search.input.set_text(&query);
                vec![format!("Container search active: {query}")]
            }
            WynnCommand::ApiRefresh => {
                let mut shared = self.shared();
                match shared.api_sync.request_refresh(host) {
                    Ok(()) => vec!["Fetching Wynncraft API v3 item database...".to_owned()],
                    Err(err) => vec![format!("API refresh failed: {err}")],
                }
            }
            WynnCommand::Spells(on) => {
                let mut shared = self.shared();
                shared.config.spell_macros_enabled = on;
                if !on {
                    shared.spell_queue.clear();
                }
                shared.save_config();
                vec![if on {
                    "Spell macros enabled (Numpad 1-4 / F6-F9)".to_owned()
                } else {
                    "Spell macros disabled".to_owned()
                }]
            }
            WynnCommand::WpList => {
                let shared = self.shared();
                if shared.active_waypoints.is_empty() {
                    vec!["No active waypoints (/wynn wp add <name>, /wynn wp pois on)".to_owned()]
                } else {
                    shared
                        .active_waypoints
                        .iter()
                        .map(|wp| format!("{} ({}, {}, {})", wp.name, wp.x, wp.y, wp.z))
                        .collect()
                }
            }
            WynnCommand::WpAdd(name) => {
                let [x, y, z] = invocation.position;
                let wp = Waypoint::new(
                    name.clone(),
                    x.floor() as i32,
                    y.floor() as i32,
                    z.floor() as i32,
                    WaypointKind::Custom,
                );
                let msg = format!("Waypoint '{name}' added at ({}, {}, {})", wp.x, wp.y, wp.z);
                let mut shared = self.shared();
                shared.waypoints.add_custom(wp);
                shared.refresh_waypoints();
                shared.save_config();
                vec![msg]
            }
            WynnCommand::WpRemove(name) => {
                let mut shared = self.shared();
                let removed = shared.waypoints.remove_custom(&name);
                if removed {
                    shared.refresh_waypoints();
                    shared.save_config();
                    vec![format!("Waypoint '{name}' removed")]
                } else {
                    vec![format!("No custom waypoint named '{name}'")]
                }
            }
            WynnCommand::WpPois(on) => {
                let mut shared = self.shared();
                shared.config.show_pois = on;
                shared.refresh_waypoints();
                shared.save_config();
                vec![if on {
                    "Built-in Wynncraft city POIs enabled".to_owned()
                } else {
                    "Built-in Wynncraft city POIs hidden".to_owned()
                }]
            }
            WynnCommand::Map => {
                let mut shared = self.shared();
                shared.world_map.open_at(Some(invocation.position));
                shared.pending_screen = ActiveModScreen::WorldMap;
                Vec::new()
            }
            WynnCommand::HudEdit => {
                self.shared().pending_screen = ActiveModScreen::HudEditor;
                Vec::new()
            }
            WynnCommand::ChatTab(raw) => {
                let mut shared = self.shared();
                if let Some(tab) = commands::parse_chat_tab(&raw) {
                    shared.active_chat_tab = tab;
                    vec![format!("Chat tab: {}", raw.to_ascii_lowercase())]
                } else {
                    WynnCommand::ChatTab(raw).run_state(&mut shared.state)
                }
            }
            WynnCommand::ProfileList => {
                let shared = self.shared();
                commands::format_profiles(&shared.profiles, shared.active_profile.as_deref())
            }
            WynnCommand::ProfileSave(name) => vec![self.shared().save_profile(name)],
            WynnCommand::ProfileLoad(name) => vec![self.shared().load_profile(name)],
            WynnCommand::Chests => commands::format_chests(&self.shared().chest_stats),
            WynnCommand::Dps => {
                let shared = self.shared();
                let now_ms = shared.session_start.elapsed().as_millis() as u64;
                commands::format_dps(&shared.combat, now_ms)
            }
            WynnCommand::Emeralds => self.shared().emeralds(host),
            WynnCommand::Territory => {
                commands::format_territory(&self.shared().territories, Some(invocation.position))
            }
            other => {
                let mut shared = self.shared();
                let should_save = matches!(other, WynnCommand::ToggleHud);
                let out = other.run_state(&mut shared.state);
                if should_save {
                    shared.save_config();
                }
                out
            }
        };

        for line in answer {
            // Refused only for text over the size or nesting limits, which these never reach.
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {line}")));
        }
        Flow::Cancel
    }
}
