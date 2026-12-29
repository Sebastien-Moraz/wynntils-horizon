//! A Wynncraft client overlay and QoL suite for Horizon.
//! `core` reads the server's texts and models game state in pure Rust, `features` adapts them to
//! `mod_api`, and this file wires both to the game's hooks.
#![deny(unsafe_code)]

#[allow(dead_code)]
mod core;
mod features;

use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mod_api::text::{TextClick, TextStyle};
use mod_api::{
    ClientChatReceivedEvent, ClientHost, ClientHttpResponseEvent, ClientTickPostEvent,
    CommandEvent, EntityRef, EquipmentSlot, Flow, GuiLayerDrawEvent, GuiLayerPreEvent, Hooks,
    HttpOutcome, InputKeyEvent, InteractionAttempt, InteractionKey,
    InteractionKeyMappingTriggeredEvent, ItemIconDrawEvent, ItemTooltipEvent, KeyAction,
    KeyMappingPreEvent, MinimapMarkersEvent, RegisterClientCommandsEvent, RegisterHudElementsEvent,
    RegistrationContext, RenderLevelStageEvent, ScreenActionPreEvent, ScreenCharTypedPreEvent,
    ScreenClosingEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderForegroundEvent, ScreenRenderPostEvent, ScreenRenderPreEvent, SoundPlay, Text,
    WebsocketEventEvent,
};

use crate::core::chat::{ChatFilter, ChatTab, FilterDecision};
use crate::core::config::Config;
use crate::core::containers::ContainerKind;
use crate::core::emeralds::{
    EmeraldAmount, EmeraldBaseline, RateKind, SessionRateTracker, parse_emerald_pouch,
};
use crate::core::item_cache::ItemCache;
use crate::core::item_encoding;
use crate::core::item_weights::WeightDatabase;
use crate::core::profiles::{ProfileOverrides, ProfileStore};
use crate::core::spell_cast::SpellQueue;
use crate::core::state::{HudView, WynnState};
use crate::core::styled_text::StyledText;
use crate::core::tab_list::CharacterClass;
use crate::core::text_strip::clean;
use crate::core::waypoints::{Waypoint, WaypointKind, WaypointStore};
use crate::core::world_map::{Viewport, WorldMap};
use crate::features::api_sync::ApiSync;
use crate::features::chat_extras::{
    BombTracker, ChatCoordsTracker, TerritoryAlertTracker, detect_mention, parse_bomb_bell,
    parse_bomb_expired,
};
use crate::features::chat_power::{
    AliasStore, GameNotifications, MessageFilterRules, alias_path, classify_redirect,
    transcribe_input,
};
use crate::features::class_trackers::ClassTrackers;
use crate::features::combat_qol::{
    DEFAULT_POTION_THRESHOLD, FavoritesStore, Stopwatch, VignetteState, draw_vignettes,
    should_block_health_potion,
};
use crate::features::commands::{self, FilterRule, StopwatchCommand, WynnCommand};
use crate::features::containers::ContainerSearch;
use crate::features::content_book::{ContentBookAction, ContentBookScreen};
use crate::features::emote_and_seaskipper::{
    EmoteAction, EmoteWheelScreen, SeaskipperAction, SeaskipperScreen,
};
use crate::features::gamepad_nav::{self, NavIntent};
use crate::features::hud::HudExtras;
use crate::features::inventory_extras::{BankKind, BankPageStore, banner_place, draw_page_banner};
use crate::features::item_guess::{ItemGuessIndex, ProfessionTracker};
use crate::features::item_guide::{self, ItemGuideScreen};
use crate::features::live_trackers::LiveTrackers;
use crate::features::lootrun_manager::LootrunManager;
use crate::features::map_tile_loader::MapTileLoader;
use crate::features::overlay_editor::{self, HudEditorScreen};
use crate::features::quest_compass::{self, QuestCompass};
use crate::features::streamer_and_info::{
    BuildLoadout, InfoBoxStore, InfoBoxVars, LoadoutStore, StreamerMode, UptimeTracker,
    render_template,
};
use crate::features::styled_text::from_mod_text;
use crate::features::territory_sync::TerritorySync;
use crate::features::tm_sales::TradeSales;
use crate::features::trade_market_ui::{self, TradeMarketState};
use crate::features::war_tracker::{RangeRing, RangeVisualizer, WarTracker, parse_range_arg};
use crate::features::world_map_screen::{MAP_KEY, MOD_ID, MapAction, WorldMapScreen};
use crate::features::ws_sync::{PeerMember, WsSync};
use crate::features::wynn_menu::{
    MenuAction, WynnMenuScreen, export_config_file, import_config_file,
};
use crate::features::wynntils_api::WynntilsApi;
use crate::features::{
    chat_filter, config_store, containers, dump, hud, spell_cast, sync, tooltips, world_render,
};

/// A standing player's eyes above their feet.
const EYE_HEIGHT: f64 = 1.62;
const LEFT_BUTTON: i32 = 0;
/// GLFW's shift bit.
const SHIFT: u32 = 1;
const PROFILES_FILE: &str = "profiles.toml";
/// The time between two counts of the emeralds carried, for the HUD.
const EMERALD_TICKS: u64 = 20;
/// The most items of one chat line that are described.
const MAX_SHARED_ITEMS: usize = 4;
/// The time between two looks at which page of a bank is open.
const BANK_PAGE_TICKS: u64 = 4;
/// How long the HUD shows a profession after its last XP.
const PROFESSION_HUD_MS: u64 = 5 * 60 * 1_000;
/// The range ring of a radius that isn't a known effect's.
const RANGE_COLOR: u32 = 0xFF55_FFFF;
const LOADOUT_SLOTS: [(&str, EquipmentSlot); 6] = [
    ("Helmet", EquipmentSlot::Head),
    ("Chestplate", EquipmentSlot::Chest),
    ("Leggings", EquipmentSlot::Legs),
    ("Boots", EquipmentSlot::Feet),
    ("Main hand", EquipmentSlot::MainHand),
    ("Off hand", EquipmentSlot::OffHand),
];
const MENTION_SOUND: &str = "minecraft:entity.experience_orb.pickup";

/// Which of the mod's screens is on Horizon's mod screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ActiveModScreen {
    #[default]
    None,
    HudEditor,
    WorldMap,
    ItemGuide,
    WynnMenu,
    ContentBook,
    EmoteWheel,
    Seaskipper,
}

/// The HUD's lines of the trackers below, made every tick rather than every frame.
#[derive(Default)]
struct HudLines {
    war: Vec<String>,
    class: Vec<String>,
    notifications: Vec<String>,
    infoboxes: Vec<String>,
}

struct Shared {
    state: WynnState,
    config: Config,
    api_sync: ApiSync,
    wynntils_api: WynntilsApi,
    /// The item weightings the tooltips score with, to which Wynntils' are added.
    weight_db: WeightDatabase,
    /// The built-in places and Wynntils'. Only its places are used: the map screen has its own
    /// camera.
    cdn_map: WorldMap,
    spell_queue: SpellQueue,
    search: ContainerSearch,
    items: ItemCache,
    waypoints: WaypointStore,
    active_waypoints: Vec<Waypoint>,
    lootrun: LootrunManager,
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
    live_trackers: LiveTrackers,
    /// The class whose profile was last looked for, so that a profile the player picks stays.
    profile_class: Option<CharacterClass>,
    trade_market: TradeMarketState,
    emerald_rates: SessionRateTracker,
    emerald_baseline: EmeraldBaseline,
    /// The emeralds held when last counted.
    emeralds_held: Option<u64>,
    session_start: Instant,
    territory_sync: TerritorySync,
    map_tiles: MapTileLoader,
    /// Whether `map_tiles` may hold textures, to be freed once the map is closed.
    map_tiles_in_use: bool,
    item_guide: ItemGuideScreen,
    /// Whether the cached database is newer than what the guide shows.
    item_guide_stale: bool,
    quest_compass: QuestCompass,
    /// The HUD's compass line, made every tick.
    compass_line: Option<String>,
    /// The title and subtitle seen last, to read each only once.
    last_title: Option<[String; 2]>,
    tm_sales: TradeSales,
    vignettes: VignetteState,
    /// The clicks of the spell shown last tick, to tell when another one starts.
    spell_clicks: Option<usize>,
    favorites: FavoritesStore,
    /// The valuables in the open chest, as of the last tick: once it closes they can't be read.
    chest_valuables: Vec<String>,
    stopwatch: Stopwatch,
    bombs: BombTracker,
    territory_alerts: TerritoryAlertTracker,
    chat_coords: ChatCoordsTracker,
    bank_pages: BankPageStore,
    /// The personal storage opened last, which `/wynn bank` is about: no container is open while
    /// a command is typed.
    last_bank: BankKind,
    /// The page the open storage shows.
    bank_page: Option<u16>,
    item_guess: ItemGuessIndex,
    /// Whether the cached database is newer than `item_guess`, which is read when first needed.
    item_guess_stale: bool,
    professions: ProfessionTracker,
    last_profession_ms: Option<u64>,
    wynn_menu: WynnMenuScreen,
    /// Closes the mod's screen on the next tick: the hooks that ask for it can't.
    pending_close: bool,
    ws_sync: WsSync,
    class_trackers: ClassTrackers,
    /// The class `class_trackers` is about.
    tracked_class: Option<CharacterClass>,
    war_tracker: WarTracker,
    range_vis: RangeVisualizer,
    content_book: ContentBookScreen,
    notifications: GameNotifications,
    msg_filter: MessageFilterRules,
    aliases: AliasStore,
    /// Why the aliases' file couldn't be read: it is then not written over.
    aliases_error: Option<String>,
    streamer: StreamerMode,
    uptime: UptimeTracker,
    infoboxes: InfoBoxStore,
    loadouts: LoadoutStore,
    emote_wheel: EmoteWheelScreen,
    seaskipper: SeaskipperScreen,
    hud_lines: HudLines,
    /// Texts to show in the chat with a click to copy them, from hooks that can't write to it.
    copy_lines: Vec<String>,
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

        let (aliases, aliases_error) = match AliasStore::load_from(&alias_path()) {
            Ok(aliases) => (aliases, None),
            Err(error) => (AliasStore::default(), Some(error.to_string())),
        };

        Self {
            state,
            config,
            api_sync,
            wynntils_api: WynntilsApi::default(),
            weight_db: WeightDatabase::default(),
            cdn_map: WorldMap::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            spell_queue,
            search: ContainerSearch::default(),
            items: ItemCache::default(),
            waypoints,
            active_waypoints,
            lootrun: LootrunManager::default(),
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
            live_trackers: LiveTrackers::load(),
            profile_class: None,
            trade_market: TradeMarketState::load(),
            emerald_rates: SessionRateTracker::new(
                SessionRateTracker::DEFAULT_WINDOW,
                Duration::ZERO,
            ),
            emerald_baseline: EmeraldBaseline::default(),
            emeralds_held: None,
            session_start: Instant::now(),
            territory_sync: TerritorySync::load_cached(),
            map_tiles: MapTileLoader::default(),
            map_tiles_in_use: false,
            item_guide: ItemGuideScreen::default(),
            item_guide_stale: true,
            quest_compass: QuestCompass::load(),
            compass_line: None,
            last_title: None,
            tm_sales: TradeSales::load(),
            vignettes: VignetteState::default(),
            spell_clicks: None,
            favorites: FavoritesStore::load(),
            chest_valuables: Vec::new(),
            stopwatch: Stopwatch::default(),
            bombs: BombTracker::new(),
            territory_alerts: TerritoryAlertTracker::new(),
            chat_coords: ChatCoordsTracker::new(),
            bank_pages: BankPageStore::load(),
            last_bank: BankKind::Account,
            bank_page: None,
            item_guess: ItemGuessIndex::default(),
            item_guess_stale: true,
            professions: ProfessionTracker::default(),
            last_profession_ms: None,
            wynn_menu: WynnMenuScreen::default(),
            pending_close: false,
            ws_sync: WsSync::default(),
            class_trackers: ClassTrackers::new(),
            tracked_class: None,
            war_tracker: WarTracker::default(),
            range_vis: RangeVisualizer::default(),
            content_book: ContentBookScreen::default(),
            notifications: GameNotifications::default(),
            msg_filter: MessageFilterRules::default(),
            aliases,
            aliases_error,
            streamer: StreamerMode::default(),
            uptime: UptimeTracker::default(),
            infoboxes: InfoBoxStore::load_from(&InfoBoxStore::path()),
            loadouts: LoadoutStore::load_from(&LoadoutStore::path()),
            emote_wheel: EmoteWheelScreen,
            seaskipper: SeaskipperScreen,
            hud_lines: HudLines::default(),
            copy_lines: Vec::new(),
        }
    }
}

impl Shared {
    fn refresh_waypoints(&mut self) {
        self.waypoints.show_pois = self.config.show_pois;
        self.active_waypoints = self.waypoints.all_active();
    }

    /// Takes what Wynntils' files brought, if anything.
    fn apply_cdn(&mut self) {
        if self
            .wynntils_api
            .apply_to_state(&mut self.cdn_map, &mut self.weight_db)
        {
            self.world_map.set_cdn_pois(self.cdn_map.pois().to_vec());
        }
    }

    /// The answer to `/wynn cdn`.
    fn cdn_lines(&mut self) -> Vec<String> {
        commands::format_cdn(&commands::CdnStatus {
            places: self.cdn_map.pois().len(),
            weight_profiles: self.weight_db.len(),
            loot_pools: self.wynntils_api.loot_pools().len(),
            world_events: self.wynntils_api.world_events().len(),
            errors: self.wynntils_api.errors(),
        })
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
        // From the menu to another screen, the mod's own screen is already open.
        if host.mod_screen() == Some(MOD_ID) || host.mod_screen_open(MOD_ID) {
            self.active_screen = screen;
        } else {
            self.notices.push("Couldn't open the screen".to_owned());
        }
    }

    /// Loads the tiles of the map while it is open, and frees them once it is closed: the closing
    /// hook can't free textures.
    fn update_map_tiles(&mut self, host: &mut dyn ClientHost) {
        if self.screen_of(host) == ActiveModScreen::WorldMap {
            let (camera, area) = self.world_map.tile_view(self.last_viewport);
            self.map_tiles.visible_and_request(host, &camera, area);
            self.map_tiles_in_use = true;
        } else if std::mem::take(&mut self.map_tiles_in_use) {
            self.map_tiles.free_all(host);
        }
    }

    /// Follows the tracked quest with its waypoint, and makes the compass line.
    fn update_compass(&mut self, host: &dyn ClientHost) {
        let changed = self
            .quest_compass
            .sync_quest_waypoint(&self.state, &mut self.waypoints);
        if changed {
            self.refresh_waypoints();
        }
        self.compass_line = None;
        if !self.state.on_wynncraft() || !self.state.hud_enabled() {
            return;
        }
        if let Some(position) = player_position(host)
            && let Some([yaw, _]) = host.local_rotation()
            && let Some(target) = quest_compass::compass_target(&self.waypoints, position)
        {
            let reading = quest_compass::compute_compass(position, yaw, target);
            self.compass_line = Some(quest_compass::format_compass_line(&reading));
        }
    }

    /// Opens the Item Guide on the next tick, and returns what kept it from having items.
    fn open_item_guide(&mut self) -> Vec<String> {
        self.pending_screen = ActiveModScreen::ItemGuide;
        if self.item_guide_stale {
            match self.item_guide.load_cached() {
                Ok(_) => self.item_guide_stale = false,
                Err(error) if !self.item_guide.is_loaded() => return vec![error],
                // The items it has are still good.
                Err(_) => {}
            }
        }
        Vec::new()
    }

    /// Takes a new item database: at once if the guide is open, else when it next opens.
    fn refresh_item_guide(&mut self, host: &dyn ClientHost, outcome: &HttpOutcome) {
        let HttpOutcome::Response { status: 200, body } = outcome else {
            return;
        };
        self.item_guide_stale = true;
        self.item_guess_stale = true;
        if self.screen_of(host) == ActiveModScreen::ItemGuide
            && let Ok(json) = std::str::from_utf8(body)
            && self.item_guide.load_json(json).is_ok()
        {
            self.item_guide_stale = false;
        }
    }

    /// Writes the held item's share string to the player's own chat, and returns its summary.
    fn share_held_item(&mut self, host: &mut dyn ClientHost) -> Vec<String> {
        let Some(item) = tooltips::held_item(host, &mut self.items) else {
            return vec!["Hold a Wynncraft item to share it".to_owned()];
        };
        let db = Some(&self.api_sync.db);
        let Some(encoded) = item_guide::encode_wynn_item(&item, db) else {
            return vec!["Only identified gear can be shared".to_owned()];
        };
        let summary = item_encoding::decode(&encoded)
            .map(|item| item_guide::format_shared_item(&item, db))
            .unwrap_or_default();
        // Its characters have no glyphs to select, so a click copies it.
        let _ = host.chat_line(copy_line(&encoded));
        summary
    }

    fn map_action(&mut self, host: &dyn ClientHost, action: MapAction) {
        let MapAction::AddWaypoint { name, x, z } = action;
        let y = player_position(host).map_or(64, |[_, y, _]| y.floor() as i32);
        self.set_waypoint(name, [x, y, z]);
    }

    /// Sets a waypoint chosen on a screen, in place of the one with the same name.
    fn set_waypoint(&mut self, name: String, [x, y, z]: [i32; 3]) {
        self.notices
            .push(format!("Waypoint '{name}' added at ({x}, {y}, {z})"));
        self.waypoints
            .add_custom(Waypoint::new(name, x, y, z, WaypointKind::Custom));
        self.refresh_waypoints();
        self.save_config();
    }

    fn open_content_book(&mut self, player: Option<[f64; 3]>) {
        self.content_book.set_player(player);
        self.content_book
            .set_discoveries(self.quest_compass.discoveries());
        self.pending_screen = ActiveModScreen::ContentBook;
    }

    fn book_action(&mut self, action: ContentBookAction) {
        match action {
            ContentBookAction::None => {}
            ContentBookAction::Close => self.pending_close = true,
            ContentBookAction::SetWaypoint { name, pos } => self.set_waypoint(name, pos),
        }
    }

    /// The emote's command is only shown, for the player to copy: the mod sends nothing.
    fn emote_action(&mut self, action: EmoteAction) {
        match action {
            EmoteAction::None => {}
            EmoteAction::Close => self.pending_close = true,
            EmoteAction::Selected { label, command } => {
                self.notices.push(format!("Emote: {label}"));
                self.copy_lines.push(command.to_owned());
                self.pending_close = true;
            }
        }
    }

    fn seaskipper_action(&mut self, host: &dyn ClientHost, action: SeaskipperAction) {
        match action {
            SeaskipperAction::None => {}
            SeaskipperAction::Close => self.pending_close = true,
            SeaskipperAction::SetWaypoint { name, pos: (x, z) } => {
                let y = player_position(host).map_or(64, |[_, y, _]| y.floor() as i32);
                self.set_waypoint(name.to_owned(), [x, y, z]);
                self.pending_close = true;
            }
        }
    }

    fn menu_action(&mut self, host: &dyn ClientHost, action: MenuAction) {
        match action {
            MenuAction::None => {}
            MenuAction::Close => self.pending_close = true,
            MenuAction::OpenWorldMap => {
                self.world_map.open_at(player_position(host));
                self.pending_screen = ActiveModScreen::WorldMap;
            }
            MenuAction::OpenHudEditor => self.pending_screen = ActiveModScreen::HudEditor,
            MenuAction::OpenItemGuide => {
                let problems = self.open_item_guide();
                self.notices.extend(problems);
            }
            MenuAction::ConfigChanged => self.apply_config(),
        }
    }

    /// Makes settings just changed in `config` take effect, and saves them.
    fn apply_config(&mut self) {
        // `save_config` reads the HUD's switch from the state.
        self.state.set_hud_enabled(self.config.hud_enabled);
        if !self.config.spell_macros_enabled {
            self.spell_queue.clear();
        }
        self.refresh_waypoints();
        self.save_config();
    }

    fn import_config(&mut self, name: &str) -> String {
        match import_config_file(name) {
            Ok(config) => {
                self.waypoints.custom = config.waypoints.clone();
                self.spell_queue.set_interval(config.spell_tick_interval);
                self.config = config;
                self.apply_config();
                format!("Settings '{name}' imported")
            }
            Err(error) => format!("Settings not imported: {error}"),
        }
    }

    /// A key pressed on one of the mod's screens; `None` if none is open.
    fn screen_key(
        &mut self,
        host: &dyn ClientHost,
        screen: ActiveModScreen,
        key: &str,
        modifiers: u32,
    ) -> Option<Flow> {
        Some(match screen {
            ActiveModScreen::HudEditor => self.hud_editor.key_pressed(key, modifiers),
            ActiveModScreen::WorldMap => self.world_map.key_pressed_with_data(
                key,
                modifiers,
                player_position(host),
                &self.active_waypoints,
                &self.territory_sync.index,
            ),
            ActiveModScreen::ItemGuide => self.item_guide.key_pressed(key, modifiers),
            ActiveModScreen::WynnMenu => {
                let (flow, action) = self.wynn_menu.key_pressed(key, modifiers, &mut self.config);
                self.menu_action(host, action);
                flow
            }
            ActiveModScreen::ContentBook => {
                let (flow, action) = self.content_book.key_pressed(key, modifiers);
                self.book_action(action);
                flow
            }
            ActiveModScreen::EmoteWheel => {
                let (flow, action) = self.emote_wheel.key_pressed(key, modifiers);
                self.emote_action(action);
                flow
            }
            ActiveModScreen::Seaskipper => {
                let (flow, action) = self.seaskipper.key_pressed(key);
                self.seaskipper_action(host, action);
                flow
            }
            ActiveModScreen::None => return None,
        })
    }

    /// A gamepad action on one of the mod's screens. What a screen has no use for is left to the
    /// game, which closes the screen on [`NavIntent::Cancel`].
    fn navigate(
        &mut self,
        host: &dyn ClientHost,
        screen: ActiveModScreen,
        intent: NavIntent,
    ) -> Flow {
        use ActiveModScreen as Screen;

        let viewport = self.last_viewport;
        let key = match (screen, intent) {
            (Screen::None, _) => return Flow::Continue,
            (_, NavIntent::Cancel) => "key.keyboard.escape",

            (Screen::WorldMap, NavIntent::Move(x, y)) => return self.world_map.pad_move(x, y),
            (Screen::WorldMap, NavIntent::Zoom(notches)) => {
                let middle = viewport.map(|length| length / 2.0);
                let notches = f64::from(notches);
                return self.world_map.mouse_scrolled(middle, notches, viewport);
            }
            (Screen::WorldMap, NavIntent::Confirm) => {
                let (flow, action) = self.world_map.pad_confirm(viewport);
                if let Some(action) = action {
                    self.map_action(host, action);
                }
                return flow;
            }
            (Screen::WorldMap, NavIntent::NextTab) => "key.keyboard.t",
            (Screen::WorldMap, NavIntent::PrevTab) => "key.keyboard.p",

            (Screen::HudEditor, NavIntent::Confirm) => "key.keyboard.h",
            (Screen::HudEditor, NavIntent::NextTab) => {
                return self.hud_editor.cycle_selection(true);
            }
            (Screen::HudEditor, NavIntent::PrevTab) => {
                return self.hud_editor.cycle_selection(false);
            }

            (Screen::ItemGuide, NavIntent::Move(x, _)) if x < 0.0 => "key.keyboard.page.up",
            (Screen::ItemGuide, NavIntent::Move(x, _)) if x > 0.0 => "key.keyboard.page.down",
            (Screen::ItemGuide, NavIntent::Zoom(notches)) => {
                let notches = f64::from(notches);
                return self.item_guide.scroll_details(notches, viewport);
            }
            (Screen::ItemGuide, NavIntent::NextTab) => return self.item_guide.cycle_category(true),
            (Screen::ItemGuide, NavIntent::PrevTab) => {
                return self.item_guide.cycle_category(false);
            }

            (Screen::WynnMenu, NavIntent::Confirm) => "key.keyboard.enter",
            (Screen::WynnMenu, NavIntent::NextTab) => "key.keyboard.down",
            (Screen::WynnMenu, NavIntent::PrevTab) => "key.keyboard.up",

            (Screen::ContentBook, NavIntent::Move(x, _)) if x < 0.0 => "key.keyboard.page.up",
            (Screen::ContentBook, NavIntent::Move(x, _)) if x > 0.0 => "key.keyboard.page.down",
            (Screen::ContentBook, NavIntent::Zoom(notches)) => {
                let middle = viewport.map(|length| length / 2.0);
                let notches = f64::from(notches);
                return self.content_book.mouse_scrolled(middle, notches, viewport);
            }
            (Screen::ContentBook, NavIntent::Confirm) => "key.keyboard.enter",
            (Screen::ContentBook, NavIntent::NextTab) => "key.keyboard.tab",
            (Screen::ContentBook, NavIntent::PrevTab) => {
                return self
                    .screen_key(host, screen, "key.keyboard.tab", SHIFT)
                    .unwrap_or(Flow::Continue);
            }

            // Both are picked from with the pointer.
            (Screen::EmoteWheel | Screen::Seaskipper, _) => return Flow::Continue,

            (_, NavIntent::Move(x, y)) => gamepad_nav::arrow_key(x, y),
            // A click where the pointer is, or its wheel.
            (_, NavIntent::Confirm | NavIntent::Zoom(_)) => return Flow::Continue,
        };
        self.screen_key(host, screen, key, 0)
            .unwrap_or(Flow::Continue)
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

    /// The monotonic clock of the live trackers.
    fn now_ms(&self) -> u64 {
        self.session_start.elapsed().as_millis() as u64
    }

    fn now_secs(&self) -> u64 {
        self.now_ms() / 1_000
    }

    /// Flashes the screen's edges when a spell starts: its first click shows, or there are fewer
    /// than in the one shown before.
    fn watch_spell(&mut self) {
        let clicks = self
            .state
            .spell()
            .map(|spell| spell.0.iter().flatten().count());
        if let Some(count) = clicks
            && self.spell_clicks.is_none_or(|before| count < before)
        {
            let now_ms = self.now_ms();
            self.vignettes.trigger_spell_flash(now_ms);
        }
        self.spell_clicks = clicks;
    }

    /// Reads what the open container has: a chest's valuables, or the page of a storage.
    fn watch_container(&mut self, host: &dyn ClientHost) {
        let kind = self.search.kind();
        if matches!(kind, ContainerKind::LootChest | ContainerKind::RewardChest) {
            // A chest already gone keeps what it had until its screen closes.
            if let Some(names) = containers::valuables_left(host, &mut self.items, &self.favorites)
            {
                self.chest_valuables = names;
            }
        }
        if let Some(bank) = BankKind::of(kind) {
            self.last_bank = bank;
            if self.ticks.is_multiple_of(BANK_PAGE_TICKS) {
                self.bank_page = containers::storage_page(host).or(self.bank_page);
            }
        }
    }

    /// Sends the player's status to the companion server, if they connected to one.
    fn share_status(&mut self, host: &mut dyn ClientHost) {
        let now_ms = self.now_ms();
        if !self.ws_sync.broadcast_due(now_ms) {
            return;
        }
        let (Some(name), Some(pos)) = (player_name(host), player_position(host)) else {
            return;
        };
        let (hp, max_hp) = self.state.health().unwrap_or_default();
        let (mana, max_mana) = self.state.mana().unwrap_or_default();
        let own = PeerMember {
            name,
            world: self.state.world().unwrap_or_default().to_owned(),
            pos,
            hp,
            max_hp,
            mana,
            max_mana,
            last_seen_secs: now_ms / 1_000,
        };
        self.ws_sync.broadcast(host, &own, now_ms);
    }

    /// Reads bombs, wars, profession XP, positions and mentions of the player from a chat line.
    fn track_social_chat(&mut self, host: &dyn ClientHost, plain: &str, from_player: bool) {
        let now_ms = self.now_ms();
        let now_secs = now_ms / 1_000;
        if !from_player {
            if let Some(kind) = parse_bomb_expired(plain)
                && let Some(world) = self.state.world()
            {
                self.bombs.expire(&kind, world, now_secs);
            }
            if let Some(bomb) = parse_bomb_bell(plain, now_secs) {
                self.bombs.prune(now_secs);
                self.bombs.record(bomb);
            }
            self.territory_alerts.observe(plain, now_secs);
            self.war_tracker.observe_chat(plain, now_ms);
            if let Some(alert) = self.class_trackers.observe_chat(plain, now_ms) {
                self.notices.push(alert);
            }
            if self.professions.on_chat(plain) {
                self.last_profession_ms = Some(now_ms);
            }
        }
        let height = player_position(host).map_or(64.0, |[_, y, _]| y);
        self.chat_coords.observe(plain, height);
        if let Some(name) = player_name(host)
            && detect_mention(plain, &name, &[]).is_some()
        {
            host.play_local_sound(&SoundPlay::ui(MENTION_SOUND), 0);
        }
    }

    /// Adds a waypoint at the last position posted in chat.
    fn add_chat_waypoint(&mut self) -> Vec<String> {
        let Some((position, line)) = self.chat_coords.last_chat_coords.clone() else {
            return vec!["No coordinates seen in chat yet".to_owned()];
        };
        let [x, y, z] = position.map(|axis| axis.floor() as i32);
        let name = format!("Chat {x}, {z}");
        let answer = format!("Waypoint '{name}' added at ({x}, {y}, {z}), from: {line}");
        self.waypoints
            .add_custom(Waypoint::new(name, x, y, z, WaypointKind::Custom));
        self.refresh_waypoints();
        self.save_config();
        vec![answer]
    }

    fn run_stopwatch(&mut self, command: StopwatchCommand) -> String {
        let now_ms = self.now_ms();
        match command {
            StopwatchCommand::Start => self.stopwatch.start(now_ms),
            StopwatchCommand::Stop => self.stopwatch.stop(now_ms),
            StopwatchCommand::Reset => self.stopwatch.reset(),
            StopwatchCommand::Toggle => self.stopwatch.toggle(now_ms),
        }
        let state = if self.stopwatch.is_running() {
            "running"
        } else {
            "stopped"
        };
        format!(
            "Stopwatch {state}: {}",
            self.stopwatch.format_elapsed(now_ms)
        )
    }

    /// `answer`, or why the favorites couldn't be saved.
    fn save_favorites(&self, answer: String) -> String {
        match self.favorites.save() {
            Ok(()) => answer,
            Err(error) => format!("{answer}, but not saved: {error}"),
        }
    }

    fn save_bank_pages(&self, answer: String) -> String {
        match self.bank_pages.save() {
            Ok(()) => answer,
            Err(error) => format!("{answer}, but not saved: {error}"),
        }
    }

    /// Replaces the waypoint of the last death.
    fn record_death(&mut self, wp: Waypoint) {
        self.notices.push(format!(
            "You died: waypoint '{}' set at ({})",
            wp.name,
            self.own_coords([wp.x, wp.y, wp.z])
        ));
        self.waypoints.add_custom(wp);
        self.refresh_waypoints();
        self.save_config();
    }

    /// A position of the player as the mod writes it: hidden in Streamer Mode.
    fn own_coords(&self, [x, y, z]: [i32; 3]) -> String {
        self.streamer.redact_coords(&format!("{x}, {y}, {z}"))
    }

    /// The lines of `/wynn status`, less what Streamer Mode hides.
    fn status_lines(&self) -> Vec<String> {
        let mut lines = self.state.status();
        for line in &mut lines {
            if let Some(world) = line.strip_prefix("World: ") {
                *line = format!("World: {}", self.streamer.redact_world(world));
            } else if let Some(coords) = line.strip_prefix("Position: ") {
                *line = format!("Position: {}", self.streamer.redact_coords(coords));
            }
        }
        lines
    }

    /// The war tracker's `lines`, with its tower's guild hidden in Streamer Mode.
    fn redact_war(&self, mut lines: Vec<String>) -> Vec<String> {
        if let Some(war) = self.war_tracker.war() {
            let guild = format!("[{}]", war.current.guild);
            let shown = self.streamer.redact_guild(&guild);
            if shown != guild {
                for line in &mut lines {
                    *line = line.replace(&guild, shown);
                }
            }
        }
        lines
    }

    /// The HUD's view, less what Streamer Mode hides.
    fn hud_view(&self) -> Option<Arc<HudView>> {
        let view = self.state.hud()?;
        Some(match self.streamer.redact_view(&view, self.state.world()) {
            Cow::Borrowed(_) => view,
            Cow::Owned(hidden) => Arc::new(hidden),
        })
    }

    /// Feeds the war and class trackers with what [`sync::sync`] saw this tick.
    fn feed_trackers(&mut self, seen: &sync::Seen) {
        let now_ms = self.now_ms();
        let class = self.state.character_class();
        if class.is_some() && class != self.tracked_class {
            // Not when the first class is read: what was seen before is about it.
            if self.tracked_class.is_some() {
                self.class_trackers.clear();
            }
            self.tracked_class = class;
        }
        if let Some(world) = self.state.world()
            && self.uptime.world() != Some(world)
        {
            if self.uptime.world().is_some() {
                self.class_trackers.clear();
                self.war_tracker.reset();
            }
            self.uptime.on_world_change(world, now_ms);
        }

        if seen.title != self.last_title {
            // Only once each: a warning's countdown starts when it is read.
            for line in seen.title.iter().flatten() {
                self.war_tracker.observe_chat(line, now_ms);
            }
            if let Some(subtitle) = &seen.subtitle {
                self.class_trackers.observe_subtitle(subtitle);
            }
        }
        if let Some(line) = &seen.action_bar {
            self.class_trackers.observe_actionbar(line, now_ms);
        }
        if let Some(bars) = &seen.boss_bars {
            // Gone along with its bar.
            self.class_trackers.clear_distortion();
            for name in bars {
                self.war_tracker.observe_bossbar(name, now_ms);
                self.class_trackers.observe_bossbar(name);
            }
        }
        if let Some(footer) = &seen.footer {
            self.class_trackers.observe_status_footer(footer, now_ms);
        }
        self.class_trackers.prune(now_ms);
        self.notifications.prune(now_ms);
    }

    /// Forgets what is about the server left.
    fn reset_trackers(&mut self) {
        self.class_trackers.clear();
        self.tracked_class = None;
        self.war_tracker.reset();
        self.uptime = UptimeTracker::default();
        self.notifications = GameNotifications::default();
        self.hud_lines = HudLines::default();
    }

    fn update_hud_lines(&mut self, host: &dyn ClientHost) {
        if !self.state.hud_enabled() {
            self.hud_lines = HudLines::default();
            return;
        }
        let now_ms = self.now_ms();
        self.hud_lines = HudLines {
            war: self.redact_war(self.war_tracker.hud_lines(now_ms)),
            class: self.class_trackers.hud_lines(now_ms),
            notifications: self
                .notifications
                .active(now_ms)
                .map(|notification| notification.text.clone())
                .collect(),
            infoboxes: self.infobox_lines(host),
        };
    }

    fn infobox_lines(&self, host: &dyn ClientHost) -> Vec<String> {
        if self.infoboxes.boxes().is_empty() {
            return Vec::new();
        }
        let now_ms = self.now_ms();
        let position = player_position(host).map(|at| at.map(|axis| axis.floor() as i32));
        let territory = position.and_then(|[x, _, z]| self.territory_sync.index.find_at(x, z));
        let (hp, max_hp) = self.state.health().unzip();
        let (mana, max_mana) = self.state.mana().unzip();
        let vars = InfoBoxVars {
            hp,
            max_hp,
            mana,
            max_mana,
            world: self
                .state
                .world()
                .map(|world| self.streamer.redact_world(world).to_owned()),
            territory: territory.map(|territory| territory.name.clone()),
            emeralds: self.emeralds_held.map(|held| EmeraldAmount(held).compact()),
            dps: Some(format!("{:.0}", self.live_trackers.combat.dps(now_ms))),
            coords: position.map(|at| self.own_coords(at)),
            uptime: self.uptime.time_on_world(now_ms),
        };
        let boxes = self.infoboxes.boxes().iter();
        boxes
            .map(|infobox| render_template(&infobox.template, &vars))
            .collect()
    }

    /// Whether a chat line is dropped, or moved to the HUD when there is one to show it.
    fn divert_chat(&mut self, plain: &str) -> bool {
        if self.msg_filter.should_hide(plain) {
            return true;
        }
        let redirected = self.state.hud().is_some() && classify_redirect(plain).is_some();
        if redirected {
            let now_ms = self.now_ms();
            self.notifications.push(clean(plain), now_ms);
        }
        redirected
    }

    fn set_filter(&mut self, rule: FilterRule, hide: bool) -> String {
        let filter = &mut self.msg_filter;
        *match rule {
            FilterRule::Welcome => &mut filter.hide_welcome,
            FilterRule::LevelUp => &mut filter.hide_level_up,
            FilterRule::PartyFinder => &mut filter.hide_party_finder,
            FilterRule::Tips => &mut filter.hide_system_tips,
        } = hide;
        let state = if hide { "hidden" } else { "shown" };
        format!("{} {state} in the chat", rule.label())
    }

    fn set_range(&mut self, typed: &str) -> String {
        let radius = match parse_range_arg(typed) {
            Ok(Some(radius)) => radius,
            Ok(None) => {
                self.range_vis.rings.clear();
                return "Range ring off".to_owned();
            }
            Err(error) => return error,
        };
        let known = [RangeRing::totem(), RangeRing::aura()];
        let ring = known
            .into_iter()
            .find(|ring| ring.radius == radius)
            .unwrap_or_else(|| RangeRing::new(radius, RANGE_COLOR, "Custom"));
        let answer = format!("{} range ring: {radius} blocks", ring.label);
        self.range_vis.rings = vec![ring];
        answer
    }

    fn add_alias(&mut self, name: &str, target: &str) -> String {
        if !self.aliases.set(name, target) {
            return "An alias is a word without '/', then its command".to_owned();
        }
        let command = self.aliases.resolve(name).unwrap_or_default();
        self.save_aliases(format!("Alias '{name}' is /{command}"))
    }

    /// `answer`, or why the aliases couldn't be saved.
    fn save_aliases(&self, answer: String) -> String {
        let saved = match &self.aliases_error {
            Some(error) => Err(error.clone()),
            None => self
                .aliases
                .save_to(&alias_path())
                .map_err(|error| error.to_string()),
        };
        or_not_saved(answer, saved)
    }

    fn save_infoboxes(&self, answer: String) -> String {
        or_not_saved(answer, self.infoboxes.save_to(&InfoBoxStore::path()))
    }

    fn save_loadouts(&self, answer: String) -> String {
        or_not_saved(answer, self.loadouts.save_to(&LoadoutStore::path()))
    }

    /// Saves the armor worn and the items held as the loadout `name`.
    fn save_loadout(&mut self, host: &dyn ClientHost, name: String) -> String {
        let slots: Vec<(String, String)> = LOADOUT_SLOTS
            .into_iter()
            .filter_map(|(label, slot)| {
                let item = host.local_equipment(slot)?.display_name_plain(host)?;
                Some((label.to_owned(), clean(&item)))
            })
            .collect();
        if slots.is_empty() {
            return "Nothing is equipped".to_owned();
        }
        let class = self.state.character_class();
        let answer = format!("Loadout '{name}' saved with {} items", slots.len());
        self.loadouts.insert(BuildLoadout {
            name,
            class: class
                .map_or("Unknown class", CharacterClass::name)
                .to_owned(),
            slots,
        });
        self.save_loadouts(answer)
    }

    fn track_chat(&mut self, plain: &str) {
        let now_ms = self.now_ms();
        let effect = self.live_trackers.on_chat_line(plain, now_ms);
        if let Some(wp) = effect.death_waypoint {
            self.record_death(wp);
        }
        if let Some(name) = effect.mythic {
            self.notices.push(format!("Mythic recorded: {name}"));
        }
        if let Some(error) = effect.save_error {
            self.notices.push(format!("Mythic not saved: {error}"));
        }
    }

    fn track_container(&mut self, title: Option<&Text>, kind: ContainerKind) {
        // Only a chest's title is read, so other screens don't convert theirs every frame.
        let title = title
            .filter(|_| matches!(kind, ContainerKind::LootChest | ContainerKind::RewardChest))
            .map_or_else(StyledText::default, from_mod_text);
        let now_ms = self.now_ms();
        let notice = self
            .live_trackers
            .on_styled_container_open(&title, kind, now_ms);
        self.notices.extend(notice);
    }

    /// Loads the profile named after the class, when the class changes.
    fn select_class_profile(&mut self) {
        let class = self.state.character_class();
        if class.is_none() || class == self.profile_class {
            return;
        }
        self.profile_class = class;
        let matching = LiveTrackers::matching_profile_for_class(
            &self.profiles,
            class,
            self.active_profile.as_deref(),
        );
        if let Some(name) = matching {
            let answer = self.load_profile(name);
            self.notices.push(answer);
        }
    }

    /// Counts the emeralds carried and records what was gained since the last count.
    fn count_emeralds(&mut self, host: &dyn ClientHost) -> Option<u64> {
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
            let gained = self.emerald_baseline.observe(held);
            self.emerald_rates.record(RateKind::Emeralds, gained, now);
            self.emeralds_held = Some(held);
        }
        held
    }

    fn emeralds(&mut self, host: &dyn ClientHost) -> Vec<String> {
        let held = self.count_emeralds(host);
        let now = self.session_start.elapsed();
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

/// Where the player's feet are for what is drawn in the world: from the camera, which moves every
/// frame, unless it is away from the player as in third person.
fn feet_position(host: &dyn ClientHost) -> Option<[f64; 3]> {
    let eased = player_position(host);
    let player = host
        .local_player()
        .and_then(|player| EntityRef::from(player).position(host));
    let (Some(near), Some(at)) = (eased, player) else {
        return player.or(eased);
    };
    let away = (near[0] - at[0]).hypot(near[2] - at[2]);
    // The height is the player's: the camera's changes when sneaking.
    Some(if away < 1.5 {
        [near[0], at[1], near[2]]
    } else {
        at
    })
}

/// A chat line of the player's own that copies `text` when clicked.
fn copy_line(text: &str) -> Text {
    let mut style = TextStyle::default();
    style.click = Some(TextClick::CopyToClipboard(text.to_owned()));
    Text::literal(format!("[Wynntils] Click to copy: {text}")).with_style(style)
}

fn or_not_saved<E: std::fmt::Display>(answer: String, saved: Result<(), E>) -> String {
    match saved {
        Ok(()) => answer,
        Err(error) => format!("{answer}, but not saved: {error}"),
    }
}

fn player_name(host: &dyn ClientHost) -> Option<String> {
    host.local_player()?.name(host)
}

/// Records the hovered listing's price and adds what is known of the item's prices.
fn add_price_lines(
    host: &dyn ClientHost,
    event: &mut ItemTooltipEvent<'_>,
    market: &mut TradeMarketState,
) {
    let Some(name) = event.stack.display_name_plain(host) else {
        return;
    };
    let lore: Vec<String> = event.stack.lore(host).iter().map(Text::plain).collect();
    let listing = market.observe_item(&name, &lore);
    if market.take_dirty() {
        // Losing the history only costs statistics, and a tooltip has no one to tell.
        let _ = market.save();
    }
    let lines = match listing {
        Some(listing) => market.tooltip_price_lines(
            &listing.item_name,
            // The player's own trades aren't offers to compare.
            listing.side.is_none().then_some(listing.total_price),
            u32::try_from(listing.quantity).unwrap_or(u32::MAX),
        ),
        None => market.tooltip_price_lines(&clean(&name), None, event.stack.count()),
    };
    event.lines.extend(
        lines
            .into_iter()
            .map(|(line, color)| (Text::literal(line), color)),
    );
}

fn chat_tab_label(tab: ChatTab) -> &'static str {
    match tab {
        ChatTab::All => "all",
        ChatTab::Guild => "guild",
        ChatTab::Party => "party",
        ChatTab::Whispers => "whispers",
        ChatTab::LootCombat => "loot",
        ChatTab::System => "system",
    }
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
        // Unlocked first: closing the screen may call `screen_closing` at once.
        let close = std::mem::take(&mut self.shared().pending_close);
        if close {
            host.mod_screen_close(MOD_ID);
        }
        let shared = &mut *self.shared();
        let seen = sync::sync(host, &mut shared.state, shared.ticks);
        if shared.state.on_wynncraft() {
            shared.feed_trackers(&seen);
            shared.update_hud_lines(host);
        } else {
            shared.reset_trackers();
        }
        let title = seen.title;
        if title != shared.last_title {
            if let Some([title, subtitle]) = &title {
                shared.quest_compass.on_title(title, subtitle);
            }
            shared.last_title = title;
        }
        shared.update_compass(host);
        if shared.state.on_wynncraft() {
            shared.api_sync.ensure_loaded(host);
            shared.territory_sync.ensure_loaded(host);
            shared.wynntils_api.tick(host);
            shared.apply_cdn();
            let now_ms = shared.now_ms();
            let death = shared.live_trackers.on_tick_vitals(
                shared.state.health(),
                player_position(host),
                now_ms,
            );
            if let Some(wp) = death {
                shared.record_death(wp);
            }
            shared.select_class_profile();
            shared.watch_spell();
            shared.watch_container(host);
            shared.share_status(host);
            if shared.ticks.is_multiple_of(EMERALD_TICKS) {
                shared.count_emeralds(host);
            }
            if shared.lootrun.is_recording()
                && let Some(position) = player_position(host)
            {
                shared.lootrun.sample_position(position);
            }
            spell_cast::tick(host, &mut shared.spell_queue);
        } else if !shared.spell_queue.is_empty() {
            shared.spell_queue.clear();
        }
        shared.ticks = shared.ticks.wrapping_add(1);
        shared.open_pending_screen(host);
        shared.update_map_tiles(host);
        for line in shared.notices.drain(..) {
            // Short lines, which are never refused.
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {line}")));
        }
        for text in shared.copy_lines.drain(..) {
            let _ = host.chat_line(copy_line(&text));
        }
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        let plain = event.message.plain();
        let shared = &mut *self.shared();
        if event.overlay {
            if shared.state.on_wynncraft() {
                let styled = from_mod_text(event.message);
                shared.state.update_action_bar_styled(Some(&styled));
                let now_ms = shared.now_ms();
                shared.class_trackers.observe_actionbar(&plain, now_ms);
            }
            shared.last_overlay_chat = Some(plain);
            return Flow::Continue;
        }
        if shared.state.on_wynncraft() {
            // Before the filter, which hides lines of other tabs.
            shared.track_chat(&plain);
            shared.track_social_chat(host, &plain, event.player_message.is_some());
            let tab = shared.active_chat_tab;
            let result = chat_filter::process_styled(event.message, &mut shared.chat_filter, tab);
            if !result.said && event.player_message.is_none() {
                shared.quest_compass.on_chat(&plain);
                let now_secs = result.message.timestamp_secs;
                shared.tm_sales.on_chat(&plain, now_secs);
            }
            // Last, so that everything above has read the line.
            if event.player_message.is_none() && shared.divert_chat(&plain) {
                return Flow::Cancel;
            }
            match result.decision {
                FilterDecision::Hide => return Flow::Cancel,
                FilterDecision::Collapse { count } => {
                    let prefix = chat_filter::timestamp_prefix(result.message.timestamp_secs);
                    *event.message = Text::literal(format!("{prefix}{plain} [x{count}]"));
                }
                FilterDecision::Allow => {
                    // Written on the next tick, so below the line.
                    let db = Some(&shared.api_sync.db);
                    for item in result.shared_items.iter().take(MAX_SHARED_ITEMS) {
                        let summary = item_guide::format_shared_item(item, db);
                        shared.notices.extend(summary);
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
        let notices = {
            let mut shared = self.shared();
            if shared.map_tiles.on_http_response(event) {
                return;
            }
            if shared.wynntils_api.on_http_response(event) {
                shared.apply_cdn();
                return;
            }
            let items = shared.api_sync.handle_response(event);
            if items.is_some() {
                shared.refresh_item_guide(host, event.outcome);
            }
            [items, shared.territory_sync.handle_response(event)]
        };
        for msg in notices.into_iter().flatten() {
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {msg}")));
        }
    }

    fn websocket_event(&self, _: &mut dyn ClientHost, event: &mut WebsocketEventEvent<'_>) {
        let mut shared = self.shared();
        let now_secs = shared.now_secs();
        let notice = shared.ws_sync.handle_event(event, now_secs);
        shared.notices.extend(notice);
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
        let shared = &mut *self.shared();
        shared.last_viewport = event.draw.size();
        // The editor draws its own preview.
        if shared.screen_of(host) == ActiveModScreen::HudEditor {
            return;
        }
        // Under the panels, and off along with them.
        if shared.state.on_wynncraft() && shared.state.hud_enabled() {
            let [width, height] = shared.last_viewport.map(|length| length.ceil() as i32);
            let now_ms = shared.now_ms();
            let vignettes = &mut shared.vignettes;
            draw_vignettes(event.draw, width, height, &shared.state, now_ms, vignettes);
        }
        world_render::draw_waypoint_labels(
            host,
            event.draw,
            &shared.active_waypoints,
            shared.state.on_wynncraft() && shared.config.show_waypoints_3d,
        );
        let Some(view) = shared.hud_view() else {
            return;
        };
        let layout = shared.hud_editor.layout();
        // The demo, outside of Wynncraft, has no live data.
        if !shared.state.on_wynncraft() {
            hud::draw_with_layout_extras(event.draw, &view, layout, &HudExtras::default());
            return;
        }
        let territory = player_position(host).and_then(|[x, _, z]| {
            let (x, z) = (x.floor() as i32, z.floor() as i32);
            shared.territory_sync.index.find_at(x, z)
        });
        let guild = territory.map(|territory| {
            if territory.guild_name.is_empty() {
                "Unclaimed".to_owned()
            } else {
                let guild = format!("{} [{}]", territory.guild_name, territory.guild_prefix);
                shared.streamer.redact_guild(&guild).to_owned()
            }
        });
        let held = shared
            .emeralds_held
            .map(|held| EmeraldAmount(held).compact());
        let per_hour = held.as_ref().map(|_| {
            let now = shared.session_start.elapsed();
            let rate = shared.emerald_rates.per_hour(RateKind::Emeralds, now);
            EmeraldAmount(rate as u64).compact()
        });
        let now_ms = shared.now_ms();
        let trackers = &shared.live_trackers;
        let per_second = |value: f64| Some(value as u64).filter(|&value| value > 0);
        let total_chests = Some(trackers.chests.total_chests()).filter(|&total| total > 0);
        let now_secs = now_ms / 1_000;
        let stopwatch = shared
            .stopwatch
            .is_running()
            .then(|| shared.stopwatch.format_elapsed(now_ms));
        let war_alert = shared.territory_alerts.hud_summary(now_secs);
        let bombs = shared.bombs.hud_summary(now_secs);
        let bombs = bombs.as_deref().map(|line| {
            let world = shared.state.world();
            shared.streamer.redact_world_in(line, world)
        });
        let profession = shared
            .last_profession_ms
            .filter(|&last| now_ms.saturating_sub(last) < PROFESSION_HUD_MS)
            .and_then(|_| shared.professions.hud_summary(now_secs));
        let extras = HudExtras {
            territory: territory.map(|territory| territory.name.as_str()),
            territory_guild: guild.as_deref(),
            emeralds_compact: held.as_deref(),
            emeralds_per_hour: per_hour.as_deref(),
            dps: per_second(trackers.combat.dps(now_ms)),
            hps: per_second(trackers.combat.hps(now_ms)),
            chest_dry_streak: total_chests.map(|_| trackers.chests.dry_streak()),
            total_chests,
            active_chat_tab: Some(chat_tab_label(shared.active_chat_tab)),
            compass: shared.compass_line.as_deref(),
            stopwatch: stopwatch.as_deref(),
            war_alert: war_alert.as_deref(),
            bombs: bombs.as_deref(),
            profession: profession.as_deref(),
            war_lines: &shared.hud_lines.war,
            class_lines: &shared.hud_lines.class,
            infoboxes: &shared.hud_lines.infoboxes,
        };
        hud::draw_with_layout_extras(event.draw, &view, layout, &extras);
        hud::draw_notifications(event.draw, &shared.hud_lines.notifications);
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let shared = &mut *self.shared();
        if !shared.state.on_wynncraft() {
            return;
        }
        if shared.config.tooltip_rolls {
            tooltips::enrich(
                host,
                event,
                &shared.api_sync.db,
                &shared.weight_db,
                &mut shared.items,
            );
        }
        if tooltips::is_unidentified(host, event.stack) {
            // Read only once, even if it can't be: it is large.
            if std::mem::take(&mut shared.item_guess_stale)
                && let Ok(index) = ItemGuessIndex::load_cached()
            {
                shared.item_guess = index;
            }
            tooltips::add_guess_lines(host, event, &shared.item_guess);
        }
        if shared.search.kind() == ContainerKind::TradeMarket {
            add_price_lines(host, event, &mut shared.trade_market);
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
        let shared = &mut *self.shared();
        shared.search.begin_frame(event.screen);
        if shared.state.on_wynncraft() {
            shared.track_container(event.screen.title, shared.search.kind());
        }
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
            if shared.search.kind() == ContainerKind::TradeMarket {
                trade_market_ui::draw_quick_filters(event.draw, event.screen);
            }
            if let Some(bank) = BankKind::of(shared.search.kind())
                && let Some(page) = shared.bank_page
                && let Some(name) = shared.bank_pages.get_name(bank, page)
            {
                let [x, y, width] = banner_place(event.screen.rect, event.draw.size());
                draw_page_banner(event.draw, x, y, width, page, Some(name));
            }
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let shared = &mut *self.shared();
        shared.search.end_frame();
        match shared.screen_of(host) {
            ActiveModScreen::None => {}
            ActiveModScreen::HudEditor => {
                shared.last_viewport = event.draw.size();
                let view = shared.hud_view();
                shared
                    .hud_editor
                    .draw(event.draw, event.screen, view.as_deref());
            }
            ActiveModScreen::WorldMap => {
                shared.last_viewport = event.draw.size();
                let now_secs = shared.now_secs();
                let peers = shared.ws_sync.peers_in(shared.state.world(), now_secs);
                let mut waypoints = Cow::Borrowed(&shared.active_waypoints);
                if !peers.is_empty() {
                    let markers = world_render::peer_waypoints(&peers);
                    waypoints.to_mut().extend(markers);
                }
                shared.world_map.draw(
                    event.draw,
                    event.screen,
                    player_position(host).map(|at| (at, host.local_rotation().map(|[yaw, _]| yaw))),
                    &waypoints,
                    &shared.territory_sync.index,
                    &mut shared.map_tiles,
                );
            }
            ActiveModScreen::ItemGuide => {
                shared.last_viewport = event.draw.size();
                shared.item_guide.draw_at(event.draw, event.screen.mouse);
            }
            ActiveModScreen::WynnMenu => {
                shared.last_viewport = event.draw.size();
                shared
                    .wynn_menu
                    .draw(event.draw, event.screen.mouse, &shared.config);
            }
            ActiveModScreen::ContentBook => {
                shared.last_viewport = event.draw.size();
                shared.content_book.draw(event.draw, event.screen.mouse);
            }
            ActiveModScreen::EmoteWheel => {
                shared.last_viewport = event.draw.size();
                shared.emote_wheel.draw(event.draw, event.screen.mouse);
            }
            ActiveModScreen::Seaskipper => {
                shared.last_viewport = event.draw.size();
                let player = player_position(host);
                shared
                    .seaskipper
                    .draw(event.draw, event.screen.mouse, player);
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
            ActiveModScreen::ItemGuide => {
                return shared
                    .item_guide
                    .mouse_pressed(mouse, event.button, viewport);
            }
            ActiveModScreen::WynnMenu => {
                let config = &mut shared.config;
                let (flow, action) =
                    shared
                        .wynn_menu
                        .mouse_pressed(mouse, event.button, viewport, config);
                shared.menu_action(host, action);
                return flow;
            }
            ActiveModScreen::ContentBook => {
                let (flow, action) =
                    shared
                        .content_book
                        .mouse_pressed(mouse, event.button, viewport);
                shared.book_action(action);
                return flow;
            }
            ActiveModScreen::EmoteWheel => {
                let (flow, action) =
                    shared
                        .emote_wheel
                        .mouse_pressed(mouse, event.button, viewport);
                shared.emote_action(action);
                return flow;
            }
            ActiveModScreen::Seaskipper => {
                let (flow, action) = shared
                    .seaskipper
                    .mouse_pressed(mouse, event.button, viewport);
                shared.seaskipper_action(host, action);
                return flow;
            }
            ActiveModScreen::None => {}
        }
        if shared.state.on_wynncraft() {
            if shared.search.kind() == ContainerKind::TradeMarket
                && let Some(query) = trade_market_ui::click_quick_filter(mouse, event.screen)
            {
                if event.button == LEFT_BUTTON {
                    shared.search.input.set_text(query);
                }
                // Any button: outside the panel, a click drops the carried stack.
                shared.search.take_press(event.button);
                return Flow::Cancel;
            }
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
            ActiveModScreen::ItemGuide
            | ActiveModScreen::WynnMenu
            | ActiveModScreen::ContentBook
            | ActiveModScreen::EmoteWheel
            | ActiveModScreen::Seaskipper
            | ActiveModScreen::None => Flow::Continue,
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
            ActiveModScreen::ItemGuide
            | ActiveModScreen::WynnMenu
            | ActiveModScreen::ContentBook
            | ActiveModScreen::EmoteWheel
            | ActiveModScreen::Seaskipper => Flow::Continue,
            ActiveModScreen::None => shared.search.mouse_released(event.button),
        }
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        let (mouse, viewport) = (event.screen.mouse, shared.last_viewport);
        let notches = event.scroll[1];
        match shared.screen_of(host) {
            ActiveModScreen::WorldMap => shared.world_map.mouse_scrolled(mouse, notches, viewport),
            ActiveModScreen::ItemGuide => {
                shared.item_guide.mouse_scrolled(mouse, notches, viewport)
            }
            ActiveModScreen::ContentBook => {
                shared.content_book.mouse_scrolled(mouse, notches, viewport)
            }
            ActiveModScreen::HudEditor
            | ActiveModScreen::WynnMenu
            | ActiveModScreen::EmoteWheel
            | ActiveModScreen::Seaskipper
            | ActiveModScreen::None => Flow::Continue,
        }
    }

    fn screen_action_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenActionPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        let screen = shared.screen_of(host);
        gamepad_nav::from_event(event).map_or(Flow::Continue, |intent| {
            shared.navigate(host, screen, intent)
        })
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        let shared = &mut *self.shared();
        let screen = shared.screen_of(host);
        if let Some(flow) = shared.screen_key(host, screen, event.key, event.modifiers) {
            return flow;
        }
        if shared.state.on_wynncraft() {
            let search = &mut shared.search;
            return search.key_pressed(event.screen, event.key, event.modifiers);
        }
        Flow::Continue
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        let mut shared = self.shared();
        match shared.screen_of(host) {
            ActiveModScreen::WorldMap => return shared.world_map.char_typed(event.c),
            ActiveModScreen::ItemGuide => return shared.item_guide.char_typed(event.c),
            ActiveModScreen::ContentBook => return shared.content_book.char_typed(event.c),
            // Not for the search bar of a container.
            ActiveModScreen::EmoteWheel | ActiveModScreen::Seaskipper => return Flow::Continue,
            ActiveModScreen::HudEditor | ActiveModScreen::WynnMenu | ActiveModScreen::None => {}
        }
        if shared.state.on_wynncraft() {
            return shared.search.char_typed(event.screen, event.c);
        }
        Flow::Continue
    }

    fn screen_closing(&self, _: &dyn ClientHost, _: &mut ScreenClosingEvent<'_>) {
        let mut shared = self.shared();
        shared.search.screen_closed();
        shared.track_container(None, ContainerKind::NonContainer);
        shared.bank_page = None;
        let left = std::mem::take(&mut shared.chest_valuables);
        if !left.is_empty() {
            shared
                .notices
                .push(format!("Left in the chest: {}", left.join(", ")));
        }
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
        let shared = &mut *self.shared();
        if shared.state.on_wynncraft() {
            let (config, favorites) = (&shared.config, &shared.favorites);
            return containers::check_drop_lock(host, event, config, favorites, &mut shared.items);
        }
        Flow::Continue
    }

    /// Keeps healing potions from being drunk near full health, by mouse and gamepad alike.
    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        if event.key != InteractionKey::Use {
            return Flow::Continue;
        }
        let mut shared = self.shared();
        if !shared.state.on_wynncraft() {
            return Flow::Continue;
        }
        let name = host
            .local_held_stack(event.hand)
            .and_then(|stack| stack.display_name_plain(host));
        let blocked = name.is_some_and(|name| {
            should_block_health_potion(&name, &shared.state, DEFAULT_POTION_THRESHOLD)
        });
        if !blocked {
            return Flow::Continue;
        }
        // A held button asks again and again.
        if event.attempt == InteractionAttempt::Press {
            let notice = "Healing potion not used: your health is almost full";
            shared.notices.push(notice.to_owned());
        }
        event.swing_hand = false;
        Flow::Cancel
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        let mut shared = self.shared();
        if shared.state.on_wynncraft() {
            let class = shared.state.character_class();
            let enabled = shared.config.spell_macros_enabled;
            spell_cast::on_key(host, event, &mut shared.spell_queue, class, enabled);
            if event.action == KeyAction::Press
                && event.modifiers == 0
                && event.layout_key.unwrap_or(event.key) == MAP_KEY
                && host.playing()
                && host.current_screen().is_none()
                && host.mod_screen().is_none()
            {
                shared.world_map.open_at(player_position(host));
                shared.pending_screen = ActiveModScreen::WorldMap;
            }
        }
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        let shared = self.shared();
        if shared.state.on_wynncraft() {
            world_render::draw_level(
                event,
                &shared.active_waypoints,
                shared.lootrun.active(),
                shared.config.show_waypoints_3d,
            );
            if !shared.range_vis.rings.is_empty()
                && let Some(at) = feet_position(host)
            {
                world_render::draw_ranges(event, at, &shared.range_vis);
            }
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
            let peers = shared
                .ws_sync
                .peers_in(shared.state.world(), shared.now_secs());
            world_render::fill_minimap_peers(event, &peers);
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
            WynnCommand::Cdn => self.shared().cdn_lines(),
            WynnCommand::CdnRefresh => {
                self.shared().wynntils_api.sync();
                vec!["Wynntils data will be downloaded again while on Wynncraft".to_owned()]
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
                let mut shared = self.shared();
                let at = shared.own_coords([wp.x, wp.y, wp.z]);
                let msg = format!("Waypoint '{name}' added at ({at})");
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
            WynnCommand::Chests => commands::format_chests(&self.shared().live_trackers.chests),
            WynnCommand::Dps => {
                let shared = self.shared();
                commands::format_dps(&shared.live_trackers.combat, shared.now_ms())
            }
            WynnCommand::Emeralds => self.shared().emeralds(host),
            WynnCommand::Territory => {
                let shared = self.shared();
                let index = &shared.territory_sync.index;
                let mut lines = commands::format_territory(index, Some(invocation.position));
                for line in &mut lines {
                    if let Some(guild) = line.strip_prefix("Held by ") {
                        *line = format!("Held by {}", shared.streamer.redact_guild(guild));
                    }
                }
                lines
            }
            WynnCommand::TerritoryRefresh => {
                match self.shared().territory_sync.request_refresh(host) {
                    Ok(()) => vec!["Fetching Wynncraft territories...".to_owned()],
                    Err(err) => vec![format!("Territory refresh failed: {err}")],
                }
            }
            WynnCommand::TradeMarket => self.shared().trade_market.format_summary_lines(),
            WynnCommand::TradeSales => self.shared().tm_sales.format_summary(),
            WynnCommand::Lootrun(Ok(command)) => {
                let position = Some(invocation.position);
                self.shared().lootrun.run(command, position)
            }
            WynnCommand::Lootrun(Err(error)) => vec![error],
            WynnCommand::Guide => self.shared().open_item_guide(),
            WynnCommand::Share => self.shared().share_held_item(host),
            WynnCommand::Quests => {
                let shared = self.shared();
                shared.quest_compass.format_quests(&shared.state)
            }
            WynnCommand::Discoveries => self.shared().quest_compass.format_discoveries(),
            WynnCommand::FavAdd(name) => {
                let mut shared = self.shared();
                vec![if shared.favorites.add(&name) {
                    shared.save_favorites(format!("'{name}' is now a favorite"))
                } else {
                    format!("'{name}' is already a favorite")
                }]
            }
            WynnCommand::FavRemove(name) => {
                let mut shared = self.shared();
                vec![if shared.favorites.remove(&name) {
                    shared.save_favorites(format!("'{name}' is no longer a favorite"))
                } else {
                    format!("'{name}' is not a favorite")
                }]
            }
            WynnCommand::FavList => self.shared().favorites.format_favorites(),
            WynnCommand::Stopwatch(command) => vec![self.shared().run_stopwatch(command)],
            WynnCommand::Bombs => {
                let shared = self.shared();
                let lines = shared.bombs.format_bombs(shared.now_secs());
                commands::or_none(lines, "No active bombs announced")
            }
            WynnCommand::Alerts => {
                let shared = self.shared();
                let lines = shared.territory_alerts.format_alerts(shared.now_secs());
                commands::or_none(lines, "No territory under attack")
            }
            WynnCommand::WpChat => self.shared().add_chat_waypoint(),
            WynnCommand::BankName(Ok((page, name))) => {
                let mut shared = self.shared();
                let bank = shared.last_bank;
                shared.bank_pages.set_name(bank, page, &name);
                let answer = format!("{} page {page} named '{name}'", bank.label());
                vec![shared.save_bank_pages(answer)]
            }
            WynnCommand::BankClear(Ok(page)) => {
                let mut shared = self.shared();
                let bank = shared.last_bank;
                vec![match shared.bank_pages.remove_name(bank, page) {
                    Some(name) => {
                        let answer = format!("{} page {page} is no longer '{name}'", bank.label());
                        shared.save_bank_pages(answer)
                    }
                    None => format!("{} page {page} has no name", bank.label()),
                }]
            }
            WynnCommand::BankName(Err(error)) | WynnCommand::BankClear(Err(error)) => vec![error],
            WynnCommand::BankList => {
                let lines = self.shared().bank_pages.format_list();
                commands::or_none(lines, "No named pages: /wynn bank name <page> <name>")
            }
            WynnCommand::Professions => {
                let shared = self.shared();
                shared.professions.format_summary(shared.now_secs())
            }
            WynnCommand::Menu => {
                self.shared().pending_screen = ActiveModScreen::WynnMenu;
                Vec::new()
            }
            WynnCommand::ConfigExport(name) => {
                let mut shared = self.shared();
                // Brings `config` up to date with the switches and waypoints kept elsewhere.
                shared.save_config();
                vec![match export_config_file(&shared.config, &name) {
                    Ok(path) => format!("Settings exported to {}", path.display()),
                    Err(error) => format!("Settings not exported: {error}"),
                }]
            }
            WynnCommand::ConfigImport(name) => vec![self.shared().import_config(&name)],
            WynnCommand::WsConnect(url) => vec![match self.shared().ws_sync.connect(host, &url) {
                Ok(()) => "Connecting to the companion server: it will be sent your name, world, \
                           position, health and mana"
                    .to_owned(),
                Err(error) => error,
            }],
            WynnCommand::WsDisconnect => vec![if self.shared().ws_sync.disconnect(host) {
                "Companion sync disconnected".to_owned()
            } else {
                "Companion sync is already off".to_owned()
            }],
            WynnCommand::WsStatus => {
                let shared = self.shared();
                shared.ws_sync.format_status(shared.now_secs())
            }
            WynnCommand::Status => self.shared().status_lines(),
            WynnCommand::ClassStatus => {
                let shared = self.shared();
                shared.class_trackers.format_status(shared.now_ms())
            }
            WynnCommand::War => {
                let shared = self.shared();
                let lines = shared.war_tracker.format_war_status(shared.now_ms());
                shared.redact_war(lines)
            }
            WynnCommand::Range(typed) => vec![self.shared().set_range(&typed)],
            WynnCommand::Book => {
                self.shared().open_content_book(Some(invocation.position));
                Vec::new()
            }
            WynnCommand::Transcribe(text) => {
                let _ = host.chat_line(copy_line(&transcribe_input(&text)));
                Vec::new()
            }
            WynnCommand::AliasAdd(Ok((name, target))) => {
                vec![self.shared().add_alias(&name, &target)]
            }
            WynnCommand::AliasRemove(name) => {
                let mut shared = self.shared();
                vec![if shared.aliases.remove(&name) {
                    shared.save_aliases(format!("Alias '{name}' removed"))
                } else {
                    format!("No alias named '{name}'")
                }]
            }
            WynnCommand::AliasList => {
                let lines = self.shared().aliases.format_list();
                commands::or_none(lines, "No aliases: /wynn alias add <name> <command>")
            }
            WynnCommand::Filter(rule, hide) => vec![self.shared().set_filter(rule, hide)],
            WynnCommand::Streamer(on) => {
                self.shared().streamer.enabled = on;
                vec![if on {
                    "Streamer Mode on until the game closes: the mod hides your world, \
                     coordinates and guilds"
                        .to_owned()
                } else {
                    "Streamer Mode off".to_owned()
                }]
            }
            WynnCommand::Uptime => {
                let shared = self.shared();
                shared
                    .uptime
                    .format_uptime(shared.now_ms(), &shared.streamer)
            }
            WynnCommand::InfoBoxAdd(Ok((name, template))) => {
                let mut shared = self.shared();
                shared.infoboxes.set(&name, &template);
                vec![shared.save_infoboxes(format!("InfoBox '{name}' added"))]
            }
            WynnCommand::AliasAdd(Err(error)) | WynnCommand::InfoBoxAdd(Err(error)) => vec![error],
            WynnCommand::InfoBoxRemove(name) => {
                let mut shared = self.shared();
                vec![if shared.infoboxes.remove(&name) {
                    shared.save_infoboxes(format!("InfoBox '{name}' removed"))
                } else {
                    format!("No InfoBox named '{name}'")
                }]
            }
            WynnCommand::InfoBoxList => {
                let shared = self.shared();
                let boxes = shared.infoboxes.boxes().iter();
                let lines = boxes
                    .map(|b| format!("{}: {}", b.name, b.template))
                    .collect();
                commands::or_none(lines, "No InfoBoxes: /wynn infobox add <name> <template>")
            }
            WynnCommand::LoadoutSave(name) => vec![self.shared().save_loadout(host, name)],
            WynnCommand::LoadoutList => self.shared().loadouts.format_list(),
            WynnCommand::LoadoutShow(name) => self.shared().loadouts.format_detail(&name),
            WynnCommand::LoadoutDelete(name) => {
                let mut shared = self.shared();
                vec![if shared.loadouts.remove(&name) {
                    shared.save_loadouts(format!("Loadout '{name}' deleted"))
                } else {
                    format!("No loadout named '{name}'")
                }]
            }
            WynnCommand::Emotes => {
                self.shared().pending_screen = ActiveModScreen::EmoteWheel;
                Vec::new()
            }
            WynnCommand::Seaskipper => {
                self.shared().pending_screen = ActiveModScreen::Seaskipper;
                Vec::new()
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
