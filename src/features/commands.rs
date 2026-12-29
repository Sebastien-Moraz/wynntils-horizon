//! `/wynn`, run on the client: nothing is sent to the server.

use std::time::Duration;

use mod_api::{Command, CommandArgumentValue, CommandInvocation};

use crate::core::chat::ChatTab;
use crate::core::chest_tracker::{ChestStats, ChestTier};
use crate::core::combat::CombatTracker;
use crate::core::emeralds::{
    EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX, EmeraldAmount, RateKind, SessionRateTracker,
};
use crate::core::profiles::ProfileStore;
use crate::core::state::WynnState;
use crate::core::territories::TerritoryIndex;
use crate::core::text_strip;
use crate::features::lootrun_manager::{self, LootrunSubcommand};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WynnCommand {
    Status,
    ToggleHud,
    VanillaHud(bool),
    Demo(bool),
    Dump,
    LockHeld,
    SearchClear,
    Search(String),
    ApiRefresh,
    /// What Wynntils' files hold.
    Cdn,
    CdnRefresh,
    Spells(bool),
    WpList,
    WpAdd(String),
    WpRemove(String),
    WpPois(bool),
    Map,
    HudEdit,
    /// The tab as typed, so that an unknown one is answered here: see [`parse_chat_tab`].
    ChatTab(String),
    ProfileList,
    ProfileSave(String),
    ProfileLoad(String),
    Chests,
    Dps,
    Emeralds,
    Territory,
    TerritoryRefresh,
    TradeMarket,
    TradeSales,
    /// The subcommand, or what is wrong with it.
    Lootrun(Result<LootrunSubcommand, String>),
    Guide,
    Share,
    Quests,
    Discoveries,
    FavAdd(String),
    FavRemove(String),
    FavList,
    Stopwatch(StopwatchCommand),
    Bombs,
    Alerts,
    WpChat,
    /// The page and its name, or what is wrong with them.
    BankName(Result<(u16, String), String>),
    BankClear(Result<u16, String>),
    BankList,
    Professions,
    Menu,
    ConfigExport(String),
    ConfigImport(String),
    WsConnect(String),
    WsDisconnect,
    WsStatus,
    ClassStatus,
    War,
    /// The radius as typed: see [`crate::features::war_tracker::parse_range_arg`].
    Range(String),
    Book,
    Transcribe(String),
    /// The alias and its command, or what is wrong with them.
    AliasAdd(Result<(String, String), String>),
    AliasRemove(String),
    AliasList,
    Filter(FilterRule, bool),
    Streamer(bool),
    Uptime,
    /// The InfoBox's name and template, or what is wrong with them.
    InfoBoxAdd(Result<(String, String), String>),
    InfoBoxRemove(String),
    InfoBoxList,
    LoadoutSave(String),
    LoadoutList,
    LoadoutShow(String),
    LoadoutDelete(String),
    Emotes,
    Seaskipper,
}

/// The kinds of chat lines `/wynn filter` hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterRule {
    Welcome,
    LevelUp,
    PartyFinder,
    Tips,
}

impl FilterRule {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "welcome" => Self::Welcome,
            "levelup" => Self::LevelUp,
            "partyfinder" => Self::PartyFinder,
            "tips" => Self::Tips,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome messages",
            Self::LevelUp => "Level-up messages",
            Self::PartyFinder => "Party Finder messages",
            Self::Tips => "Tips",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopwatchCommand {
    Start,
    Stop,
    Reset,
    Toggle,
}

const LITERAL_USAGES: &[&str] = &[
    "wynn status",
    "wynn hud toggle",
    "wynn hud vanilla on",
    "wynn hud vanilla off",
    "wynn demo on",
    "wynn demo off",
    "wynn dump",
    "wynn lock",
    "wynn search clear",
    "wynn search <query:text>",
    "wynn api refresh",
    "wynn cdn",
    "wynn cdn refresh",
    "wynn spells on",
    "wynn spells off",
    "wynn wp list",
    "wynn wp add <name:word>",
    "wynn wp remove <name:word>",
    "wynn wp pois on",
    "wynn wp pois off",
    "wynn map",
    "wynn hud edit",
    "wynn tab <tab:word>",
    "wynn profile list",
    "wynn profile save <name:word>",
    "wynn profile <name:word>",
    "wynn chests",
    "wynn dps",
    "wynn emeralds",
    "wynn territory",
    "wynn territory refresh",
    "wynn tm",
    "wynn tm sales",
    "wynn lootrun",
    "wynn lootrun status",
    "wynn lootrun start <name:text>",
    "wynn lootrun stop",
    "wynn lootrun save",
    "wynn lootrun save <name:text>",
    "wynn lootrun load <name:text>",
    "wynn lootrun list",
    "wynn lootrun clear",
    "wynn lootrun chest <tier_and_note:text>",
    "wynn lootrun delete <name:text>",
    "wynn guide",
    "wynn share",
    "wynn quests",
    "wynn discoveries",
    "wynn fav add <name:text>",
    "wynn fav remove <name:text>",
    "wynn fav list",
    "wynn stopwatch start",
    "wynn stopwatch stop",
    "wynn stopwatch reset",
    "wynn stopwatch toggle",
    "wynn bombs",
    "wynn alerts",
    "wynn wp chat",
    "wynn bank name <page_and_name:text>",
    "wynn bank clear <page:word>",
    "wynn bank list",
    "wynn prof",
    "wynn menu",
    "wynn config export <name:word>",
    "wynn config import <name:word>",
    "wynn ws connect <url:text>",
    "wynn ws disconnect",
    "wynn ws status",
    "wynn class",
    "wynn war",
    "wynn range <radius:word>",
    "wynn book",
    "wynn transcribe <text:text>",
    "wynn alias add <name_and_target:text>",
    "wynn alias remove <name:word>",
    "wynn alias list",
    "wynn filter welcome on",
    "wynn filter welcome off",
    "wynn filter levelup on",
    "wynn filter levelup off",
    "wynn filter partyfinder on",
    "wynn filter partyfinder off",
    "wynn filter tips on",
    "wynn filter tips off",
    "wynn streamer on",
    "wynn streamer off",
    "wynn uptime",
    "wynn infobox add <name_and_template:text>",
    "wynn infobox remove <name:word>",
    "wynn infobox list",
    "wynn loadout save <name:text>",
    "wynn loadout list",
    "wynn loadout show <name:text>",
    "wynn loadout delete <name:text>",
    "wynn emotes",
    "wynn seaskipper",
];

pub fn register(commands: &mut Vec<Command>) {
    commands.extend(LITERAL_USAGES.iter().map(|usage| Command::new(usage)));
}

impl WynnCommand {
    /// Parses a client command invocation into a [`WynnCommand`].
    pub fn from_invocation(invocation: &CommandInvocation) -> Option<Self> {
        let first_str = invocation
            .arguments
            .first()
            .and_then(|arg| match &arg.value {
                CommandArgumentValue::String(s) => Some(s.as_str()),
                _ => None,
            });
        Self::from_parts(&invocation.literals, first_str)
    }

    /// Parses literal path + optional first string argument; pure and unit-testable.
    pub fn from_parts(literals: &[String], arg: Option<&str>) -> Option<Self> {
        let path: Vec<&str> = literals.iter().map(String::as_str).collect();
        match path.as_slice() {
            ["wynn", "status"] => Some(Self::Status),
            ["wynn", "hud", "toggle"] => Some(Self::ToggleHud),
            ["wynn", "hud", "vanilla", "on"] => Some(Self::VanillaHud(true)),
            ["wynn", "hud", "vanilla", "off"] => Some(Self::VanillaHud(false)),
            ["wynn", "demo", "on"] => Some(Self::Demo(true)),
            ["wynn", "demo", "off"] => Some(Self::Demo(false)),
            ["wynn", "dump"] => Some(Self::Dump),
            ["wynn", "lock"] => Some(Self::LockHeld),
            ["wynn", "search", "clear"] => Some(Self::SearchClear),
            ["wynn", "search"] => arg.map(|q| Self::Search(q.to_owned())),
            ["wynn", "api", "refresh"] => Some(Self::ApiRefresh),
            ["wynn", "cdn"] => Some(Self::Cdn),
            ["wynn", "cdn", "refresh"] => Some(Self::CdnRefresh),
            ["wynn", "spells", "on"] => Some(Self::Spells(true)),
            ["wynn", "spells", "off"] => Some(Self::Spells(false)),
            ["wynn", "wp", "list"] => Some(Self::WpList),
            ["wynn", "wp", "add"] => arg.map(|name| Self::WpAdd(name.to_owned())),
            ["wynn", "wp", "remove"] => arg.map(|name| Self::WpRemove(name.to_owned())),
            ["wynn", "wp", "pois", "on"] => Some(Self::WpPois(true)),
            ["wynn", "wp", "pois", "off"] => Some(Self::WpPois(false)),
            ["wynn", "map"] => Some(Self::Map),
            ["wynn", "hud", "edit"] => Some(Self::HudEdit),
            ["wynn", "tab"] => arg.map(|tab| Self::ChatTab(tab.to_owned())),
            ["wynn", "profile", "list"] => Some(Self::ProfileList),
            ["wynn", "profile", "save"] => arg.map(|name| Self::ProfileSave(name.to_owned())),
            ["wynn", "profile"] => arg.map(|name| Self::ProfileLoad(name.to_owned())),
            ["wynn", "chests"] => Some(Self::Chests),
            ["wynn", "dps"] => Some(Self::Dps),
            ["wynn", "emeralds"] => Some(Self::Emeralds),
            ["wynn", "territory"] => Some(Self::Territory),
            ["wynn", "territory", "refresh"] => Some(Self::TerritoryRefresh),
            ["wynn", "tm"] => Some(Self::TradeMarket),
            ["wynn", "tm", "sales"] => Some(Self::TradeSales),
            ["wynn", "lootrun", rest @ ..] => {
                let typed = arg.unwrap_or_default().split_whitespace();
                let args: Vec<&str> = rest.iter().copied().chain(typed).collect();
                Some(Self::Lootrun(lootrun_manager::parse_subcommand(&args)))
            }
            ["wynn", "guide"] => Some(Self::Guide),
            ["wynn", "share"] => Some(Self::Share),
            ["wynn", "quests"] => Some(Self::Quests),
            ["wynn", "discoveries"] => Some(Self::Discoveries),
            ["wynn", "fav", "add"] => arg.map(|name| Self::FavAdd(name.to_owned())),
            ["wynn", "fav", "remove"] => arg.map(|name| Self::FavRemove(name.to_owned())),
            ["wynn", "fav", "list"] => Some(Self::FavList),
            ["wynn", "stopwatch", action] => Some(Self::Stopwatch(match *action {
                "start" => StopwatchCommand::Start,
                "stop" => StopwatchCommand::Stop,
                "reset" => StopwatchCommand::Reset,
                "toggle" => StopwatchCommand::Toggle,
                _ => return None,
            })),
            ["wynn", "bombs"] => Some(Self::Bombs),
            ["wynn", "alerts"] => Some(Self::Alerts),
            ["wynn", "wp", "chat"] => Some(Self::WpChat),
            ["wynn", "bank", "name"] => arg.map(|typed| Self::BankName(parse_page_name(typed))),
            ["wynn", "bank", "clear"] => arg.map(|page| Self::BankClear(parse_page(page))),
            ["wynn", "bank", "list"] => Some(Self::BankList),
            ["wynn", "prof"] => Some(Self::Professions),
            ["wynn", "menu"] => Some(Self::Menu),
            ["wynn", "config", "export"] => arg.map(|name| Self::ConfigExport(name.to_owned())),
            ["wynn", "config", "import"] => arg.map(|name| Self::ConfigImport(name.to_owned())),
            ["wynn", "ws", "connect"] => arg.map(|url| Self::WsConnect(url.to_owned())),
            ["wynn", "ws", "disconnect"] => Some(Self::WsDisconnect),
            ["wynn", "ws", "status"] => Some(Self::WsStatus),
            ["wynn", "class"] => Some(Self::ClassStatus),
            ["wynn", "war"] => Some(Self::War),
            ["wynn", "range"] => arg.map(|radius| Self::Range(radius.to_owned())),
            ["wynn", "book"] => Some(Self::Book),
            ["wynn", "transcribe"] => arg.map(|text| Self::Transcribe(text.to_owned())),
            ["wynn", "alias", "add"] => arg.map(|typed| {
                Self::AliasAdd(parse_named(typed, "/wynn alias add <name> <command>"))
            }),
            ["wynn", "alias", "remove"] => arg.map(|name| Self::AliasRemove(name.to_owned())),
            ["wynn", "alias", "list"] => Some(Self::AliasList),
            ["wynn", "filter", rule, switch] => {
                Some(Self::Filter(FilterRule::from_name(rule)?, on_off(switch)?))
            }
            ["wynn", "streamer", switch] => on_off(switch).map(Self::Streamer),
            ["wynn", "uptime"] => Some(Self::Uptime),
            ["wynn", "infobox", "add"] => arg.map(|typed| {
                Self::InfoBoxAdd(parse_named(typed, "/wynn infobox add <name> <template>"))
            }),
            ["wynn", "infobox", "remove"] => arg.map(|name| Self::InfoBoxRemove(name.to_owned())),
            ["wynn", "infobox", "list"] => Some(Self::InfoBoxList),
            ["wynn", "loadout", "save"] => arg.map(|name| Self::LoadoutSave(name.to_owned())),
            ["wynn", "loadout", "list"] => Some(Self::LoadoutList),
            ["wynn", "loadout", "show"] => arg.map(|name| Self::LoadoutShow(name.to_owned())),
            ["wynn", "loadout", "delete"] => arg.map(|name| Self::LoadoutDelete(name.to_owned())),
            ["wynn", "emotes"] => Some(Self::Emotes),
            ["wynn", "seaskipper"] => Some(Self::Seaskipper),
            _ => None,
        }
    }

    /// Runs the pure state commands and returns the lines to answer with.
    pub fn run_state(self, state: &mut WynnState) -> Vec<String> {
        match self {
            Self::Status => state.status(),
            Self::ToggleHud => vec![if state.toggle_hud() {
                "HUD on".to_owned()
            } else {
                "HUD off".to_owned()
            }],
            Self::Demo(on) => {
                state.set_demo_mode(on);
                vec![
                    match (on, state.hud_enabled(), state.on_wynncraft()) {
                        (false, _, _) => "Demo off",
                        (true, false, _) => "Demo on, but the HUD is off: /wynn hud toggle",
                        (true, true, true) => "Demo on: it shows once you leave Wynncraft",
                        (true, true, false) => "Demo on",
                    }
                    .to_owned(),
                ]
            }
            Self::ChatTab(name) if parse_chat_tab(&name).is_none() => vec![format!(
                "Unknown chat tab '{name}': use all, guild, party, whispers, loot or system"
            )],
            _ => Vec::new(),
        }
    }
}

fn parse_page(page: &str) -> Result<u16, String> {
    match page.trim().parse() {
        Ok(page) if page > 0 => Ok(page),
        _ => Err(format!("'{}' is not a page number", page.trim())),
    }
}

/// Reads `<page> <name>`, whose name may have spaces.
fn parse_page_name(typed: &str) -> Result<(u16, String), String> {
    let (page, name) = typed.trim().split_once(' ').unwrap_or((typed, ""));
    let page = parse_page(page)?;
    match name.trim() {
        "" => Err("Give the page a name: /wynn bank name <page> <name>".to_owned()),
        name => Ok((page, name.to_owned())),
    }
}

/// Reads a name of one word, then the rest of the line.
fn parse_named(typed: &str, usage: &str) -> Result<(String, String), String> {
    typed
        .trim()
        .split_once(char::is_whitespace)
        .map(|(name, rest)| (name.to_owned(), rest.trim_start().to_owned()))
        .ok_or_else(|| format!("Usage: {usage}"))
}

fn on_off(switch: &str) -> Option<bool> {
    match switch {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// `lines`, or `none` if there are none.
pub fn or_none(lines: Vec<String>, none: &str) -> Vec<String> {
    if lines.is_empty() {
        vec![none.to_owned()]
    } else {
        lines
    }
}

/// The chat tab `/wynn tab` names, in any letter case.
pub fn parse_chat_tab(name: &str) -> Option<ChatTab> {
    Some(match name.to_ascii_lowercase().as_str() {
        "all" => ChatTab::All,
        "guild" => ChatTab::Guild,
        "party" => ChatTab::Party,
        "whispers" => ChatTab::Whispers,
        "loot" => ChatTab::LootCombat,
        "system" => ChatTab::System,
        _ => return None,
    })
}

/// The emeralds one item of a currency stack is worth; 0 for any other item.
pub fn emerald_value(id: &str, name: &str) -> u64 {
    let item = id.rsplit(':').next().unwrap_or(id);
    match (item, text_strip::clean(name).as_str()) {
        ("emerald", "Emerald") => 1,
        ("emerald_block", "Emerald Block") => EMERALDS_PER_EB,
        ("experience_bottle", "Liquid Emerald") => EMERALDS_PER_LE,
        ("experience_bottle", "Stack of Liquid Emeralds") => EMERALDS_PER_STX,
        _ => 0,
    }
}

/// What `/wynn cdn` reports.
#[derive(Debug, Default)]
pub struct CdnStatus {
    /// The places of the map, built-in ones included.
    pub places: usize,
    /// The item weightings downloaded.
    pub weight_profiles: usize,
    pub loot_pools: usize,
    pub world_events: usize,
    /// Why the last download of each file failed, for those that did.
    pub errors: Vec<String>,
}

/// The answer to `/wynn cdn`.
pub fn format_cdn(status: &CdnStatus) -> Vec<String> {
    let mut lines = vec![
        format!("Map places: {}", status.places),
        format!("Item weight profiles: {}", status.weight_profiles),
        format!(
            "Loot pools: {}, world events: {}",
            status.loot_pools, status.world_events
        ),
    ];
    lines.extend(status.errors.iter().map(|error| format!("Failed: {error}")));
    lines
}

/// The answer to `/wynn chests`.
pub fn format_chests(stats: &ChestStats) -> Vec<String> {
    let [t1, t2, t3, t4, reward] = ChestTier::ALL.map(|tier| stats.count(tier));
    let mut lines = vec![
        format!("Chests opened: {}", stats.total_chests()),
        format!("Tier I: {t1}, II: {t2}, III: {t3}, IV: {t4}, rewards: {reward}"),
        format!("Dry streak: {}", stats.dry_streak()),
    ];
    if let Some(find) = stats.mythics().last() {
        lines.push(format!(
            "Mythics: {}, last: {} (after {} chests)",
            stats.mythics().len(),
            find.name,
            find.dry_streak
        ));
    }
    if let (Some(best), Some(worst)) = (stats.best_dry_streak(), stats.worst_dry_streak()) {
        lines.push(format!("Best streak: {best}, worst: {worst}"));
    }
    lines
}

/// The answer to `/wynn dps`. `now_ms` is on the clock the tracker records with.
pub fn format_dps(tracker: &CombatTracker, now_ms: u64) -> Vec<String> {
    if tracker.total_damage() == 0 && tracker.total_healing() == 0 && tracker.kills() == 0 {
        return vec!["No combat recorded yet".to_owned()];
    }
    vec![
        format!(
            "DPS: {:.0} (peak {:.0}), HPS: {:.0}",
            tracker.dps(now_ms),
            tracker.peak_dps(),
            tracker.hps(now_ms)
        ),
        format!(
            "Damage: {}, healing: {}, kills: {}",
            tracker.total_damage(),
            tracker.total_healing(),
            tracker.kills()
        ),
    ]
}

/// The answer to `/wynn emeralds`: what is `held`, if known, and what the session gained.
pub fn format_emeralds(
    held: Option<EmeraldAmount>,
    session: &SessionRateTracker,
    now: Duration,
) -> Vec<String> {
    // Whole emeralds, rounded down.
    let per_hour = EmeraldAmount(session.per_hour(RateKind::Emeralds, now) as u64);
    let mut lines = Vec::new();
    if let Some(held) = held {
        lines.push(format!("Emeralds held: {}", held.full()));
    }
    lines.push(format!(
        "Gained this session: {} ({}/h)",
        EmeraldAmount(session.total(RateKind::Emeralds)).full(),
        per_hour.compact()
    ));
    lines
}

/// The answer to `/wynn territory`.
pub fn format_territory(index: &TerritoryIndex, player_pos: Option<[f64; 3]>) -> Vec<String> {
    if index.territories().is_empty() {
        return vec!["Territory data not loaded".to_owned()];
    }
    let Some([x, _, z]) = player_pos.filter(|pos| pos.iter().all(|v| v.is_finite())) else {
        return vec!["Position unknown".to_owned()];
    };
    let Some(territory) = index.find_at(x.floor() as i32, z.floor() as i32) else {
        return vec!["Not in a territory".to_owned()];
    };
    let owner = if territory.guild_name.is_empty() {
        "Unclaimed".to_owned()
    } else {
        format!(
            "Held by {} [{}]",
            territory.guild_name, territory.guild_prefix
        )
    };
    vec![format!("Territory: {}", territory.name), owner]
}

/// The answer to `/wynn profile list`, the `active` profile marked.
pub fn format_profiles(store: &ProfileStore, active: Option<&str>) -> Vec<String> {
    // The store doesn't list its names, but it writes one `name = "…"` line per profile.
    let lines: Vec<String> = store
        .to_toml()
        .lines()
        .filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
        .map(|quoted| {
            let name = unescape(quoted);
            let mark = if active == Some(name.as_str()) {
                " (active)"
            } else {
                ""
            };
            format!("- {name}{mark}")
        })
        .collect();
    if lines.is_empty() {
        return vec!["No profiles: /wynn profile save <name>".to_owned()];
    }
    std::iter::once("Profiles:".to_owned())
        .chain(lines)
        .collect()
}

/// Undoes the escapes of [`ProfileStore::to_toml`]: `\"` and `\\`. Control characters stay
/// escaped, as chat couldn't show them.
fn unescape(quoted: &str) -> String {
    let mut chars = quoted.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        let escaped = (c == '\\')
            .then(|| chars.next_if(|&next| matches!(next, '"' | '\\')))
            .flatten();
        out.push(escaped.unwrap_or(c));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::profiles::ProfileOverrides;
    use crate::core::territories::Territory;

    fn literals(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn literal_paths() {
        let parse = |line, arg| WynnCommand::from_parts(&literals(line), arg);
        assert_eq!(parse("wynn status", None), Some(WynnCommand::Status));
        assert_eq!(parse("wynn hud toggle", None), Some(WynnCommand::ToggleHud));
        assert_eq!(
            parse("wynn hud vanilla on", None),
            Some(WynnCommand::VanillaHud(true))
        );
        assert_eq!(parse("wynn demo off", None), Some(WynnCommand::Demo(false)));
        assert_eq!(parse("wynn dump", None), Some(WynnCommand::Dump));
        assert_eq!(parse("wynn lock", None), Some(WynnCommand::LockHeld));
        assert_eq!(
            parse("wynn search", Some("@mythic warp")),
            Some(WynnCommand::Search("@mythic warp".into()))
        );
        assert_eq!(
            parse("wynn search clear", None),
            Some(WynnCommand::SearchClear)
        );
        assert_eq!(
            parse("wynn wp add", Some("Detlas")),
            Some(WynnCommand::WpAdd("Detlas".into()))
        );
        assert_eq!(
            parse("wynn wp pois on", None),
            Some(WynnCommand::WpPois(true))
        );
        assert_eq!(parse("wynn", None), None);
        assert_eq!(parse("wynn demo", None), None);
        assert_eq!(parse("time set day", None), None);
    }

    #[test]
    fn commands_change_the_state() {
        let mut state = WynnState::default();
        WynnCommand::Demo(true).run_state(&mut state);
        assert!(state.hud().is_some());
        assert_eq!(WynnCommand::ToggleHud.run_state(&mut state), ["HUD off"]);
        assert!(state.hud().is_none());
    }

    #[test]
    fn tracker_and_profile_paths() {
        let parse = |line, arg| WynnCommand::from_parts(&literals(line), arg);
        for (line, command) in [
            ("wynn map", WynnCommand::Map),
            ("wynn hud edit", WynnCommand::HudEdit),
            ("wynn profile list", WynnCommand::ProfileList),
            ("wynn chests", WynnCommand::Chests),
            ("wynn dps", WynnCommand::Dps),
            ("wynn emeralds", WynnCommand::Emeralds),
            ("wynn territory", WynnCommand::Territory),
            ("wynn territory refresh", WynnCommand::TerritoryRefresh),
            ("wynn tm", WynnCommand::TradeMarket),
            ("wynn tm sales", WynnCommand::TradeSales),
            ("wynn guide", WynnCommand::Guide),
            ("wynn share", WynnCommand::Share),
            ("wynn quests", WynnCommand::Quests),
            ("wynn discoveries", WynnCommand::Discoveries),
        ] {
            assert_eq!(parse(line, None), Some(command), "{line}");
        }
        assert_eq!(
            parse("wynn tab", Some("foo")),
            Some(WynnCommand::ChatTab("foo".into()))
        );
        assert_eq!(
            parse("wynn profile save", Some("war")),
            Some(WynnCommand::ProfileSave("war".into()))
        );
        assert_eq!(
            parse("wynn profile", Some("war")),
            Some(WynnCommand::ProfileLoad("war".into()))
        );
        for line in ["wynn tab", "wynn profile", "wynn profile save"] {
            assert_eq!(parse(line, None), None, "{line}");
        }
    }

    #[test]
    fn cdn_paths_and_report() {
        let parse = |line| WynnCommand::from_parts(&literals(line), None);
        assert_eq!(parse("wynn cdn"), Some(WynnCommand::Cdn));
        assert_eq!(parse("wynn cdn refresh"), Some(WynnCommand::CdnRefresh));
        for usage in ["wynn cdn", "wynn cdn refresh"] {
            assert!(LITERAL_USAGES.contains(&usage), "{usage}");
        }
        let status = CdnStatus {
            places: 12,
            weight_profiles: 295,
            loot_pools: 2,
            world_events: 3,
            errors: vec!["maps.json: HTTP 503".to_owned()],
        };
        assert_eq!(
            format_cdn(&status),
            [
                "Map places: 12",
                "Item weight profiles: 295",
                "Loot pools: 2, world events: 3",
                "Failed: maps.json: HTTP 503",
            ]
        );
    }

    #[test]
    fn wave_six_paths() {
        let parse = |line, arg| WynnCommand::from_parts(&literals(line), arg);
        for (line, command) in [
            ("wynn fav list", WynnCommand::FavList),
            (
                "wynn stopwatch toggle",
                WynnCommand::Stopwatch(StopwatchCommand::Toggle),
            ),
            ("wynn bombs", WynnCommand::Bombs),
            ("wynn alerts", WynnCommand::Alerts),
            ("wynn wp chat", WynnCommand::WpChat),
            ("wynn bank list", WynnCommand::BankList),
            ("wynn prof", WynnCommand::Professions),
            ("wynn menu", WynnCommand::Menu),
            ("wynn ws disconnect", WynnCommand::WsDisconnect),
            ("wynn ws status", WynnCommand::WsStatus),
        ] {
            assert_eq!(parse(line, None), Some(command), "{line}");
        }
        assert_eq!(
            parse("wynn fav add", Some("Corkian War Pick")),
            Some(WynnCommand::FavAdd("Corkian War Pick".into()))
        );
        assert_eq!(
            parse("wynn ws connect", Some("wss://a.example/x")),
            Some(WynnCommand::WsConnect("wss://a.example/x".into()))
        );
        assert_eq!(parse("wynn stopwatch lap", None), None);
        assert_eq!(parse("wynn config export", None), None);
    }

    #[test]
    fn wave_seven_paths() {
        let parse = |line, arg| WynnCommand::from_parts(&literals(line), arg);
        for (line, command) in [
            ("wynn class", WynnCommand::ClassStatus),
            ("wynn war", WynnCommand::War),
            ("wynn book", WynnCommand::Book),
            ("wynn alias list", WynnCommand::AliasList),
            (
                "wynn filter levelup on",
                WynnCommand::Filter(FilterRule::LevelUp, true),
            ),
            (
                "wynn filter tips off",
                WynnCommand::Filter(FilterRule::Tips, false),
            ),
            ("wynn streamer on", WynnCommand::Streamer(true)),
            ("wynn uptime", WynnCommand::Uptime),
            ("wynn emotes", WynnCommand::Emotes),
            ("wynn seaskipper", WynnCommand::Seaskipper),
        ] {
            assert_eq!(parse(line, None), Some(command), "{line}");
        }
        assert_eq!(
            parse("wynn alias add", Some("gm  /guild members")),
            Some(WynnCommand::AliasAdd(Ok((
                "gm".into(),
                "/guild members".into()
            ))))
        );
        assert_eq!(
            parse("wynn infobox add", Some("hp HP {hp}/{max_hp}")),
            Some(WynnCommand::InfoBoxAdd(Ok((
                "hp".into(),
                "HP {hp}/{max_hp}".into()
            ))))
        );
        assert!(matches!(
            parse("wynn infobox add", Some("hp")),
            Some(WynnCommand::InfoBoxAdd(Err(_)))
        ));
        assert_eq!(parse("wynn filter foo on", None), None);
        assert_eq!(parse("wynn streamer maybe", None), None);
        assert_eq!(parse("wynn range", None), None);
    }

    #[test]
    fn bank_pages_are_a_number_then_a_name() {
        assert_eq!(
            parse_page_name("3 War gear"),
            Ok((3, "War gear".to_owned()))
        );
        for typed in ["3", "3 ", "War gear", "0 x", "-1 x", "70000 x", ""] {
            assert!(parse_page_name(typed).is_err(), "{typed}");
        }
        assert_eq!(parse_page(" 12 "), Ok(12));
        assert!(parse_page("0").is_err());
    }

    #[test]
    fn lootrun_paths() {
        use LootrunSubcommand as Sub;

        for (line, arg, expected) in [
            ("wynn lootrun", None, Sub::Status),
            ("wynn lootrun status", None, Sub::Status),
            (
                "wynn lootrun start",
                Some("my run"),
                Sub::Start("my_run".into()),
            ),
            ("wynn lootrun stop", None, Sub::Stop),
            ("wynn lootrun save", None, Sub::Save(None)),
            ("wynn lootrun save", Some("a"), Sub::Save(Some("a".into()))),
            ("wynn lootrun load", Some("a"), Sub::Load("a".into())),
            ("wynn lootrun list", None, Sub::List),
            ("wynn lootrun clear", None, Sub::Clear),
            (
                "wynn lootrun chest",
                Some("3 behind the tree"),
                Sub::Chest {
                    tier: 3,
                    note: Some("behind the tree".into()),
                },
            ),
            ("wynn lootrun delete", Some("a"), Sub::Delete("a".into())),
        ] {
            let command = WynnCommand::from_parts(&literals(line), arg);
            assert_eq!(command, Some(WynnCommand::Lootrun(Ok(expected))), "{line}");
        }
        let refused = WynnCommand::from_parts(&literals("wynn lootrun chest"), Some("9"));
        assert!(matches!(refused, Some(WynnCommand::Lootrun(Err(_)))));
    }

    #[test]
    fn every_usage_parses() {
        for usage in LITERAL_USAGES {
            let path: Vec<String> = usage
                .split(' ')
                .take_while(|word| !word.starts_with('<'))
                .map(str::to_owned)
                .collect();
            let arg = usage.contains('<').then_some("x");
            assert!(WynnCommand::from_parts(&path, arg).is_some(), "{usage}");
        }
    }

    #[test]
    fn chat_tabs() {
        for (name, tab) in [
            ("all", ChatTab::All),
            ("Guild", ChatTab::Guild),
            ("PARTY", ChatTab::Party),
            ("whispers", ChatTab::Whispers),
            ("loot", ChatTab::LootCombat),
            ("system", ChatTab::System),
        ] {
            assert_eq!(parse_chat_tab(name), Some(tab), "{name}");
        }
        assert_eq!(parse_chat_tab("foo"), None);

        let mut state = WynnState::default();
        let answer = WynnCommand::ChatTab("foo".into()).run_state(&mut state);
        assert_eq!(
            answer,
            ["Unknown chat tab 'foo': use all, guild, party, whispers, loot or system"]
        );
        assert!(
            WynnCommand::ChatTab("guild".into())
                .run_state(&mut state)
                .is_empty()
        );
    }

    #[test]
    fn chest_lines() {
        let mut stats = ChestStats::default();
        assert_eq!(
            format_chests(&stats),
            [
                "Chests opened: 0",
                "Tier I: 0, II: 0, III: 0, IV: 0, rewards: 0",
                "Dry streak: 0",
            ]
        );
        stats.record_chest(ChestTier::Tier3);
        stats.record_chest(ChestTier::Tier4);
        stats.record_mythic("Warp", 1);
        stats.record_chest(ChestTier::RewardChest);
        assert_eq!(
            format_chests(&stats),
            [
                "Chests opened: 3",
                "Tier I: 0, II: 0, III: 1, IV: 1, rewards: 1",
                "Dry streak: 1",
                "Mythics: 1, last: Warp (after 2 chests)",
                "Best streak: 2, worst: 2",
            ]
        );
    }

    #[test]
    fn dps_lines() {
        let mut combat = CombatTracker::default();
        assert_eq!(format_dps(&combat, 0), ["No combat recorded yet"]);
        combat.record_damage(1_000, 10_000);
        combat.record_healing(200, 10_000);
        combat.record_kill(10_000);
        assert_eq!(
            format_dps(&combat, 10_000),
            [
                "DPS: 1000 (peak 1000), HPS: 200",
                "Damage: 1000, healing: 200, kills: 1",
            ]
        );
    }

    #[test]
    fn emerald_values() {
        assert_eq!(emerald_value("minecraft:emerald", "§aEmerald"), 1);
        assert_eq!(
            emerald_value("minecraft:emerald_block", "Emerald Block"),
            64
        );
        assert_eq!(
            emerald_value("minecraft:experience_bottle", "Liquid Emerald"),
            4096
        );
        assert_eq!(emerald_value("minecraft:emerald", "Quest Token"), 0);
        assert_eq!(emerald_value("minecraft:stone", "Emerald"), 0);
    }

    #[test]
    fn emerald_lines() {
        let start = Duration::ZERO;
        let mut session = SessionRateTracker::new(SessionRateTracker::DEFAULT_WINDOW, start);
        assert_eq!(
            format_emeralds(None, &session, start),
            ["Gained this session: 0e (0e/h)"]
        );
        session.record(RateKind::Emeralds, 128, start);
        assert_eq!(
            format_emeralds(Some(EmeraldAmount(4097)), &session, Duration::from_secs(60)),
            [
                "Emeralds held: 1le 1e",
                "Gained this session: 2eb (1le 56eb/h)",
            ]
        );
    }

    #[test]
    fn territory_lines() {
        let here = Some([5.5, 64.0, -0.5]);
        assert_eq!(
            format_territory(&TerritoryIndex::default(), here),
            ["Territory data not loaded"]
        );
        let mut territory = Territory {
            name: "Ragni".into(),
            guild_name: "Avicia".into(),
            guild_prefix: "AVO".into(),
            color_rgb: 0,
            start_x: 0,
            start_z: -10,
            end_x: 10,
            end_z: 10,
            acquired_iso: String::new(),
        };
        let index = TerritoryIndex::new(vec![territory.clone()]);
        assert_eq!(
            format_territory(&index, here),
            ["Territory: Ragni", "Held by Avicia [AVO]"]
        );
        assert_eq!(
            format_territory(&index, Some([11.0, 0.0, 0.0])),
            ["Not in a territory"]
        );
        assert_eq!(format_territory(&index, None), ["Position unknown"]);
        assert_eq!(
            format_territory(&index, Some([f64::NAN, 0.0, 0.0])),
            ["Position unknown"]
        );
        territory.guild_name.clear();
        assert_eq!(
            format_territory(&TerritoryIndex::new(vec![territory]), here),
            ["Territory: Ragni", "Unclaimed"]
        );
    }

    #[test]
    fn profile_lines() {
        let mut store = ProfileStore::default();
        assert_eq!(
            format_profiles(&store, None),
            ["No profiles: /wynn profile save <name>"]
        );
        let presets = ProfileOverrides {
            search_presets: Some(vec!["name = \"x\"".into()]),
            ..ProfileOverrides::default()
        };
        store.insert("war", presets);
        store.insert("a \"b\" \\c", ProfileOverrides::default());
        assert_eq!(
            format_profiles(&store, Some("war")),
            ["Profiles:", "- a \"b\" \\c", "- war (active)"]
        );
    }
}
