//! A Wynncraft client overlay and QoL suite for Horizon.
//! `core` reads the server's texts and models game state in pure Rust, `features` adapts them to
//! `mod_api`, and this file wires both to the game's hooks.
#![deny(unsafe_code)]

#[allow(dead_code)]
mod core;
mod features;

use std::sync::{Mutex, MutexGuard, PoisonError};

use mod_api::{
    ClientChatReceivedEvent, ClientHost, ClientHttpResponseEvent, ClientTickPostEvent,
    CommandEvent, Flow, GuiLayerDrawEvent, GuiLayerPreEvent, Hooks, InputKeyEvent,
    ItemIconDrawEvent, ItemTooltipEvent, KeyMappingPreEvent, MinimapMarkersEvent,
    RegisterClientCommandsEvent, RegisterHudElementsEvent, RegistrationContext,
    RenderLevelStageEvent, ScreenCharTypedPreEvent, ScreenClosingEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenRenderForegroundEvent, ScreenRenderPostEvent, ScreenRenderPreEvent, Text,
};

use crate::core::chat::{ChatFilter, ChatTab, FilterDecision};
use crate::core::config::Config;
use crate::core::item_cache::ItemCache;
use crate::core::lootrun::LootrunPath;
use crate::core::spell_cast::SpellQueue;
use crate::core::state::WynnState;
use crate::core::waypoints::{Waypoint, WaypointKind, WaypointStore};
use crate::features::api_sync::ApiSync;
use crate::features::commands::{self, WynnCommand};
use crate::features::containers::ContainerSearch;
use crate::features::styled_text::from_mod_text;
use crate::features::{
    chat_filter, config_store, containers, dump, hud, spell_cast, sync, tooltips, world_render,
};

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
            let result =
                chat_filter::process_styled(event.message, &mut shared.chat_filter, ChatTab::All);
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
        let view = self.shared().state.hud();
        if let Some(view) = view {
            hud::draw(event.draw, &view);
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

    fn screen_render_post(&self, _: &dyn ClientHost, _: &mut ScreenRenderPostEvent<'_>) {
        self.shared().search.end_frame();
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let mut shared = self.shared();
        if shared.state.on_wynncraft() {
            return shared
                .search
                .mouse_pressed(event.screen.mouse, event.button);
        }
        Flow::Continue
    }

    fn screen_mouse_button_released_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        self.shared().search.mouse_released(event.button)
    }

    fn screen_key_pressed_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        let mut shared = self.shared();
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
        self.shared().search.screen_closed();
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
