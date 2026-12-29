//! Reads the public files of Wynntils: its map, its places and what its cache server gathers.
//!
//! An entry that can't be read is skipped, so that one odd entry doesn't cost all the others. A
//! document without a single good one is refused, as it would otherwise replace good data.

use crate::core::json::{self, JsonValue};
use crate::core::map_tiles::{Filter, RgbaImage, WorldRect};
use crate::core::png_decode;
use crate::core::world_map::{MapLayer, MapPoi};

/// Where the images of the map must be, whatever `maps.json` says.
const MAPS_URL: &str = "https://cdn.wynntils.com/static/Reference/maps/";

/// An image of the map, seen from right above with north up and one pixel a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapPart {
    pub name: String,
    pub url: String,
    /// 32 lowercase hexadecimal digits, which make a safe file name.
    pub md5: String,
    pub area: WorldRect,
}

impl MapPart {
    /// The size of the image, in pixels.
    pub fn size(&self) -> (u32, u32) {
        let area = self.area;
        (
            area.max_x.abs_diff(area.min_x),
            area.max_z.abs_diff(area.min_z),
        )
    }
}

/// Reads `Reference/maps.json`, in its order: later parts are drawn over earlier ones.
pub fn parse_maps(text: &str) -> Result<Vec<MapPart>, String> {
    read_all(&json::parse(text)?, "map parts", read_map_part)
}

fn read_map_part(entry: &JsonValue) -> Option<MapPart> {
    let url = string(entry, "url")?;
    let md5 = string(entry, "md5")?.to_ascii_lowercase();
    let hex = md5.len() == 32 && md5.bytes().all(|byte| byte.is_ascii_hexdigit());
    if !url.starts_with(MAPS_URL) || !hex {
        return None;
    }
    // The last block is part of the image.
    let end = |key| integer(entry, key)?.checked_add(1);
    let area = WorldRect::new(
        integer(entry, "x1")?,
        integer(entry, "z1")?,
        end("x2")?,
        end("z2")?,
    );
    let part = MapPart {
        name: string(entry, "name").unwrap_or_default(),
        url,
        md5,
        area,
    };
    let (width, height) = part.size();
    let readable = !area.is_empty() && width.max(height) <= png_decode::MAX_SIDE;
    readable.then_some(part)
}

/// Halves an image `times` times, averaging its pixels.
pub fn halve(mut image: RgbaImage, times: u8) -> RgbaImage {
    for _ in 0..times {
        image = image.resize(
            image.width().div_ceil(2),
            image.height().div_ceil(2),
            Filter::Bilinear,
        );
    }
    image
}

/// Reads the provinces, cities and other places of `Reference/places.json`.
pub fn parse_places(text: &str) -> Result<Vec<MapPoi>, String> {
    let document = json::parse(text)?;
    let labels = document.get("labels").ok_or("no labels in the places")?;
    read_all(labels, "places", |label| {
        let layer = match integer(label, "layer")? {
            2 => MapLayer::Cities,
            1 | 3 => MapLayer::Places,
            _ => return None,
        };
        let mut poi = MapPoi::new(
            string(label, "name")?,
            layer,
            integer(label, "x")?,
            integer(label, "z")?,
        );
        poi.level = label.get("level").and_then(read_level);
        Some(poi)
    })
}

/// The lowest level of `25`, `"25"`, `"60-70"` or `"90+"`.
fn read_level(level: &JsonValue) -> Option<u32> {
    match level {
        JsonValue::String(text) => {
            let end = text.find(|c: char| !c.is_ascii_digit());
            text[..end.unwrap_or(text.len())].parse().ok()
        }
        _ => u32::try_from(level.as_i64()?).ok(),
    }
}

/// Reads `Reference/caves.json`.
pub fn parse_caves(text: &str) -> Result<Vec<MapPoi>, String> {
    read_all(&json::parse(text)?, "caves", |cave| {
        let name = string(cave, "name")?;
        let mut poi = poi_at(name, MapLayer::Caves, cave.get("location")?)?;
        poi.level = cave.get("requirements").and_then(read_level);
        Some(poi)
    })
}

/// Reads `Reference/services.json` or `Data-Storage/services_crowdsourced.json`. As in Wynntils,
/// kinds of services it doesn't know are left out: the game no longer has them.
pub fn parse_services(text: &str) -> Result<Vec<MapPoi>, String> {
    let document = json::parse(text)?;
    let mut pois = Vec::new();
    for service in document.as_array().ok_or("the services are not an array")? {
        let kind = service.get("type").and_then(JsonValue::as_str);
        let locations = service.get("locations").and_then(JsonValue::as_array);
        if let (Some(kind), Some(locations)) = (kind, locations)
            && let Some(layer) = service_layer(kind)
        {
            pois.extend(locations.iter().filter_map(|at| poi_at(kind, layer, at)));
        }
    }
    non_empty(pois, "services")
}

/// The layer of a kind of service, among those of Wynntils' `ServiceKind`.
fn service_layer(kind: &str) -> Option<MapLayer> {
    Some(match kind {
        "Alchemism Station"
        | "Armouring Station"
        | "Cooking Station"
        | "Jeweling Station"
        | "Scribing Station"
        | "Tailoring Station"
        | "Weaponsmithing Station"
        | "Woodworking Station" => MapLayer::Professions,
        "Armour Merchant"
        | "Booth Shop"
        | "Dungeon Merchant"
        | "Dungeon Scroll Merchant"
        | "Emerald Merchant"
        | "Exchange Merchant"
        | "Liquid Merchant"
        | "Mount Merchant"
        | "Potion Merchant"
        | "Scroll Merchant"
        | "Tool Merchant"
        | "Trade Market"
        | "Weapon Merchant" => MapLayer::Merchants,
        "Fast Travel" | "Housing Balloon" | "Seaskipper" => MapLayer::FastTravel,
        "Blacksmith" | "Item Identifier" | "Item Upgrader" | "Mount Enclosure" | "Party Finder" => {
            MapLayer::Services
        }
        _ => return None,
    })
}

/// Reads the dungeons, raids, caves and so on of `Reference/combat_mapfeatures.json`.
pub fn parse_combat_features(text: &str) -> Result<Vec<MapPoi>, String> {
    read_all(&json::parse(text)?, "map features", |feature| {
        let category = feature.get("categoryId")?.as_str()?;
        let kind = category.strip_prefix("wynntils:content:")?;
        let layer = match kind.split(':').next()? {
            "boss-altar" => MapLayer::BossAltars,
            "cave" => MapLayer::Caves,
            "dungeon" => MapLayer::Dungeons,
            "grind-spot" => MapLayer::GrindSpots,
            "lootrun-camp" => MapLayer::Lootruns,
            "raid" => MapLayer::Raids,
            "shrine" => MapLayer::Shrines,
            "time-trial" => MapLayer::TimeTrials,
            _ => return None,
        };
        let attributes = feature.get("attributes")?;
        let mut poi = poi_at(
            string(attributes, "label")?,
            layer,
            feature.get("location")?,
        )?;
        poi.level = attributes.get("level").and_then(read_level);
        Some(poi)
    })
}

/// A world event of the open world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEvent {
    pub name: String,
    pub lore: String,
    pub level: Option<u32>,
    /// Such as `MEDIUM`.
    pub difficulty: String,
    /// Such as `SHORT`.
    pub length: String,
    /// The places it may happen at: x, y and z.
    pub locations: Vec<[i32; 3]>,
    /// When it next starts, in ISO 8601, if that is known.
    pub schedule: Option<String>,
}

impl WorldEvent {
    pub fn pois(&self) -> impl Iterator<Item = MapPoi> {
        self.locations.iter().map(|&[x, y, z]| MapPoi {
            y: Some(y),
            level: self.level,
            ..MapPoi::new(self.name.clone(), MapLayer::WorldEvents, x, z)
        })
    }
}

/// Reads the cache server's `worldEvents`.
pub fn parse_world_events(text: &str) -> Result<Vec<WorldEvent>, String> {
    read_all(&json::parse(text)?, "world events", |event| {
        let locations = event.get("location")?.as_array()?;
        Some(WorldEvent {
            name: string(event, "name")?,
            lore: string(event, "lore").unwrap_or_default(),
            level: event.get("level").and_then(read_level),
            difficulty: string(event, "difficulty").unwrap_or_default(),
            length: string(event, "length").unwrap_or_default(),
            locations: locations
                .iter()
                .filter_map(|location| {
                    let place = location.get("event")?;
                    let axis = |key| integer(place, key);
                    Some([axis("x")?, axis("y")?, axis("z")?])
                })
                .collect(),
            schedule: string(event, "schedule"),
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootPoolKind {
    LootrunCamp,
    Raid,
}

/// What a lootrun camp or a raid may give this week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootPool {
    pub name: String,
    pub kind: LootPoolKind,
    pub rewards: Vec<LootReward>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootReward {
    pub name: String,
    /// Such as `ITEM`, `ASPECT` or `TOME`.
    pub kind: String,
    /// Such as `MYTHIC`; not every reward has one.
    pub tier: Option<String>,
    pub amount: u32,
    /// Whether it is given every time.
    pub always: bool,
    pub shiny: bool,
}

/// Reads the cache server's `lootPools`.
pub fn parse_loot_pools(text: &str) -> Result<Vec<LootPool>, String> {
    read_all(&json::parse(text)?, "loot pools", |pool| {
        let kind = match pool.get("type")?.as_str()? {
            "CAMP" => LootPoolKind::LootrunCamp,
            "RAID" => LootPoolKind::Raid,
            _ => return None,
        };
        let rewards = pool.get("rewards")?.as_array()?;
        Some(LootPool {
            name: string(pool, "name")?,
            kind,
            rewards: rewards.iter().filter_map(read_reward).collect(),
        })
    })
}

fn read_reward(reward: &JsonValue) -> Option<LootReward> {
    let is = |key| reward.get(key) == Some(&JsonValue::Bool(true));
    let amount = reward.get("amount").and_then(JsonValue::as_i64);
    Some(LootReward {
        name: string(reward, "name")?,
        kind: string(reward, "type")?,
        tier: string(reward, "tier"),
        amount: amount.and_then(|n| u32::try_from(n).ok()).unwrap_or(1),
        always: is("always"),
        shiny: is("shiny"),
    })
}

/// Reads what it can of an array.
fn read_all<T>(
    entries: &JsonValue,
    what: &str,
    read: impl FnMut(&JsonValue) -> Option<T>,
) -> Result<Vec<T>, String> {
    let entries = entries
        .as_array()
        .ok_or_else(|| format!("the {what} are not an array"))?;
    non_empty(entries.iter().filter_map(read).collect(), what)
}

fn non_empty<T>(read: Vec<T>, what: &str) -> Result<Vec<T>, String> {
    if read.is_empty() {
        return Err(format!("no {what} found"));
    }
    Ok(read)
}

fn poi_at(name: impl Into<String>, layer: MapLayer, location: &JsonValue) -> Option<MapPoi> {
    let (x, z) = (integer(location, "x")?, integer(location, "z")?);
    Some(MapPoi {
        y: integer(location, "y"),
        ..MapPoi::new(name, layer, x, z)
    })
}

fn string(object: &JsonValue, key: &str) -> Option<String> {
    object.get(key)?.as_str().map(str::to_owned)
}

fn integer(object: &JsonValue, key: &str) -> Option<i32> {
    i32::try_from(object.get(key)?.as_i64()?).ok()
}

/// Excerpts of the files as they were served on 2026-12-29.
#[cfg(test)]
pub(crate) mod samples {
    pub const MAPS: &str = r#"[
      {"name": "Main 1-1", "url": "https://cdn.wynntils.com/static/Reference/maps/map-main-1-1.png",
       "path": "Reference/maps/map-main-1-1.png", "mainArea": true,
       "x1": -2560, "z1": -6144, "x2": -1025, "z2": -5121,
       "md5": "7a95ae2adc362a2de2ab87c9e0b42fe3"},
      {"name": "Main 1-2", "url": "https://cdn.wynntils.com/static/Reference/maps/map-main-1-2.png",
       "path": "Reference/maps/map-main-1-2.png", "mainArea": true,
       "x1": -1024, "z1": -6144, "x2": 1023, "z2": -5121,
       "md5": "eeb9d40d384a9b9c484c68812e64dae7"}]"#;

    pub const PLACES: &str = r#"{"labels": [
      {"layer": 3, "level": "25", "name": "Abandoned Mines", "x": 762, "z": -1251},
      {"layer": 1, "name": "The Province of Wynn", "x": 103, "z": -1726},
      {"layer": 2, "level": "1", "name": "Ragni", "x": -841, "z": -1581},
      {"layer": 2, "level": "90+", "name": "Legendary Island", "x": 1000, "z": -2000},
      {"layer": 3, "level": "60-70", "name": "Somewhere", "x": 1, "z": 2}]}"#;

    pub const CAVES: &str = r#"[
      {"type": "cave", "name": "Abandoned Steelworks", "specialInfo": "",
       "description": "§7The forgotten factory at §f[-1832, 33, -794]§7 may not be so empty.",
       "length": "long", "lengthInfo": "2m", "difficulty": "hard", "requirements": 110,
       "rewards": ["3181000 XP", "Various Items"],
       "location": {"x": -1832, "y": 33, "z": -794}}]"#;

    pub const SERVICES: &str = r#"[
      {"type": "Alchemism Station", "locations": [
        {"x": -2011, "y": 76, "z": -4450}, {"x": -1850, "y": 62, "z": -4515}]},
      {"type": "Powder Master", "locations": [{"x": 1, "y": 2, "z": 3}]}]"#;

    pub const CROWDSOURCED: &str = r#"[
      {"type": "Alchemism Station", "locations": [
        {"x": -2065, "y": 27, "z": -1018}, {"x": -2011, "y": 77, "z": -4450}]},
      {"type": "Fast Travel", "locations": [{"x": -800, "y": 70, "z": -1600}]}]"#;

    pub const COMBAT: &str = r#"[
      {"featureId": "corrupted-decrepit-sewers",
       "categoryId": "wynntils:content:dungeon:corrupted",
       "attributes": {"label": "Corrupted Decrepit Sewers", "level": 70},
       "location": {"x": 3554, "y": 62, "z": 2373}},
      {"featureId": "nest-of-the-grootslangs", "categoryId": "wynntils:content:raid",
       "attributes": {"label": "Nest of the Grootslangs", "level": 54},
       "location": {"x": -1977, "y": 63, "z": -5635}},
      {"featureId": "abandoned-steelworks", "categoryId": "wynntils:content:cave",
       "attributes": {"label": "Abandoned Steelworks", "level": 110},
       "location": {"x": -1832, "y": 33, "z": -794}},
      {"featureId": "uth-shrine", "categoryId": "wynntils:content:shrine",
       "attributes": {"label": "Uth Shrine"}, "location": {"x": -216, "y": 137, "z": -4460}}]"#;

    pub const WEIGHTS: &str = r#"{"wynnpool": {
        "Crusade Sabatons": {"Main": {"rawHealth": 0.825, "walkSpeed": 0.125, "healthRegen": 0.05}},
        "Warp": {"Main": {"walkSpeed": 1}}},
      "nori": {"Warp": {"Main": {"walkSpeed": 0.6, "healthRegenRaw": 0.4},
                        "Spell": {"raw2ndSpellCost": -1}}}}"#;

    pub const WORLD_EVENTS: &str = r#"[
      {"name": "Skittering Spiders", "internalName": "7bb39bb7", "lore": "A swarm of spiders.",
       "difficulty": "EASY", "level": 6, "length": "SHORT",
       "rewardPerLevel": [["Various Items and Ingredients", "+Exclusive Item"]],
       "requirements": [{"type": "COMBAT_LEVEL", "value": 3}],
       "location": [{"event": {"x": -189, "y": 76, "z": -1709},
                     "spawn": {"x": -189, "y": 76, "z": -1709},
                     "reward": {"x": -189, "y": 76, "z": -1709}, "radius": 20, "spawnRadius": 12}],
       "schedule": "2026-12-29T14:10:00+00:00"},
      {"name": "Arachnid Ambush", "level": 8, "schedule": null, "location": [
        {"event": {"x": -306, "y": 70, "z": -1519}}, {"event": {"x": -364, "y": 70, "z": -1668}}]}]"#;

    pub const LOOT_POOLS: &str = r#"[
      {"name": "Canyon of the Lost Excursion (South)", "internalName": "SCotlCamp1",
       "type": "CAMP", "rewards": [
        {"name": "Nullification", "type": "ITEM", "amount": 1, "always": false, "tier": "MYTHIC",
         "shiny": true},
        {"name": "Liquified Emerald", "type": "CURRENCY", "amount": 45, "always": false}]},
      {"name": "The Canyon Colossus", "internalName": "TCC", "type": "RAID", "rewards": [
        {"name": "Aspect of Rekindling", "type": "ASPECT", "amount": 1, "always": true,
         "tier": "FABLED"}]}]"#;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_parts_include_their_last_block() {
        let parts = parse_maps(samples::MAPS).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, "Main 1-1");
        assert_eq!(parts[0].area, WorldRect::new(-2560, -6144, -1024, -5120));
        assert_eq!(parts[0].size(), (1536, 1024));
        // The next one starts where it ends.
        assert_eq!(parts[1].area.min_x, parts[0].area.max_x);
    }

    #[test]
    fn unsafe_or_unreadable_map_parts_are_skipped() {
        for (from, to) in [
            ("https://cdn.wynntils.com/", "https://example.com/"),
            (
                "7a95ae2adc362a2de2ab87c9e0b42fe3",
                "../../../../../../../etc/passwd_",
            ),
            ("\"x2\": -1025", "\"x2\": -2561"),
            ("\"x2\": -1025", "\"x2\": 2147483647"),
            ("\"x2\": -1025", "\"x2\": 1025"),
            ("\"z1\": -6144", "\"z1\": 0.5"),
        ] {
            let parts = parse_maps(&samples::MAPS.replacen(from, to, 1)).unwrap();
            assert_eq!(parts.len(), 1, "{to}");
            assert_eq!(parts[0].name, "Main 1-2");
        }
    }

    #[test]
    fn halving_averages_and_rounds_up() {
        let pixels = [[0, 0, 0, 255], [100, 0, 0, 255], [50, 0, 0, 255]].concat();
        let image = RgbaImage::new(3, 1, pixels).unwrap();
        assert_eq!(halve(image.clone(), 0), image);
        assert_eq!((halve(image.clone(), 1).width(), image.height()), (2, 1));
        assert_eq!(halve(image, 9).width(), 1);
        let even = RgbaImage::new(2, 1, [[0, 0, 0, 255], [100, 0, 0, 255]].concat()).unwrap();
        assert_eq!(halve(even, 1).pixels(), [50, 0, 0, 255]);
    }

    #[test]
    fn places_have_a_layer_and_a_level() {
        let places = parse_places(samples::PLACES).unwrap();
        let read: Vec<_> = places.iter().map(|poi| (poi.layer, poi.level)).collect();
        assert_eq!(
            read,
            [
                (MapLayer::Places, Some(25)),
                (MapLayer::Places, None),
                (MapLayer::Cities, Some(1)),
                (MapLayer::Cities, Some(90)),
                (MapLayer::Places, Some(60)),
            ]
        );
        assert_eq!((places[0].x, places[0].y, places[0].z), (762, None, -1251));
    }

    #[test]
    fn caves_services_and_combat_features_are_placed() {
        let caves = parse_caves(samples::CAVES).unwrap();
        let cave = MapPoi {
            y: Some(33),
            level: Some(110),
            ..MapPoi::new("Abandoned Steelworks", MapLayer::Caves, -1832, -794)
        };
        assert_eq!(caves, std::slice::from_ref(&cave));

        // The game has no more Powder Masters.
        let services = parse_services(samples::SERVICES).unwrap();
        assert_eq!(services.len(), 2);
        assert_eq!(services[1].name, "Alchemism Station");
        assert_eq!(services[1].layer, MapLayer::Professions);
        assert_eq!(services[1].y, Some(62));
        let crowdsourced = parse_services(samples::CROWDSOURCED).unwrap();
        assert_eq!(crowdsourced[2].layer, MapLayer::FastTravel);

        let combat = parse_combat_features(samples::COMBAT).unwrap();
        let layers: Vec<_> = combat.iter().map(|poi| poi.layer).collect();
        assert_eq!(
            layers,
            [
                MapLayer::Dungeons,
                MapLayer::Raids,
                MapLayer::Caves,
                MapLayer::Shrines
            ]
        );
        assert_eq!(combat[2], cave);
        assert_eq!(combat[3].level, None);
    }

    #[test]
    fn world_events_have_every_place() {
        let events = parse_world_events(samples::WORLD_EVENTS).unwrap();
        assert_eq!(events[0].difficulty, "EASY");
        assert_eq!(events[0].locations, [[-189, 76, -1709]]);
        let schedule = events[0].schedule.as_deref();
        assert_eq!(schedule, Some("2026-12-29T14:10:00+00:00"));
        assert_eq!(events[1].schedule, None);
        let pois: Vec<_> = events[1].pois().collect();
        assert_eq!(pois.len(), 2);
        assert_eq!(
            (pois[1].x, pois[1].z, pois[1].level),
            (-364, -1668, Some(8))
        );
    }

    #[test]
    fn loot_pools_have_their_rewards() {
        let pools = parse_loot_pools(samples::LOOT_POOLS).unwrap();
        assert_eq!(pools[0].kind, LootPoolKind::LootrunCamp);
        assert_eq!(pools[1].kind, LootPoolKind::Raid);
        let [mythic, emeralds] = &pools[0].rewards[..] else {
            panic!("{:?}", pools[0]);
        };
        assert!(mythic.shiny && !mythic.always);
        assert_eq!(mythic.tier.as_deref(), Some("MYTHIC"));
        assert_eq!((emeralds.amount, emeralds.tier.as_ref()), (45, None));
        assert!(pools[1].rewards[0].always);
    }

    #[test]
    fn bad_entries_are_skipped_and_useless_documents_refused() {
        let caves = samples::CAVES.replacen('[', r#"[3, null, {}, {"name": "No place"},"#, 1);
        assert_eq!(parse_caves(&caves).unwrap().len(), 1);

        fn refuses<T>(parse: fn(&str) -> Result<T, String>) {
            for text in [
                "",
                "<html>",
                "null",
                "3",
                "{}",
                "[]",
                "[{}]",
                r#"{"labels": {}}"#,
            ] {
                assert!(parse(text).is_err(), "{text}");
            }
        }
        refuses(parse_maps);
        refuses(parse_places);
        refuses(parse_caves);
        refuses(parse_services);
        refuses(parse_combat_features);
        refuses(parse_world_events);
        refuses(parse_loot_pools);
    }
}
