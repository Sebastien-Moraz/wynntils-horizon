//! Requests to Wynncraft's API v3 and what it answers: the item database a page at a time, and
//! the territory list.
//!
//! A page holds 20 items (about 20 KB), far under the 8 MiB the host accepts for one answer, but
//! the whole database takes some 340 of them and the API allows 50 requests a minute. The API has
//! no category filter on this route: it refuses `type` and the like, and `/v3/item/search` only
//! filters on `POST`, which the host can't send.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::core::json::{self, JsonValue};
use crate::core::rolls::ItemDatabase;

pub const ITEM_DATABASE_URL: &str = "https://api.wynncraft.com/v3/item/database";
pub const TERRITORY_LIST_URL: &str = "https://api.wynncraft.com/v3/guild/list/territory";

/// What [`ItemDatabase::from_api_v3_json`] reads of an item; the rest isn't kept.
const ITEM_FIELDS: [&str; 7] = [
    "displayName",
    "name",
    "internalName",
    "type",
    "tier",
    "rarity",
    "identifications",
];

/// The URL of one page of the item database. Pages are numbered from 1.
pub fn item_database_page_url(page: u32) -> String {
    format!("{ITEM_DATABASE_URL}?page={}", page.max(1))
}

/// One page of the item database.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiItemPage {
    pub current_page: u32,
    /// How many pages the database has.
    pub pages: u32,
    /// How many items the whole database has, if the answer says.
    pub count: Option<u64>,
    pub results: Vec<JsonValue>,
}

impl ApiItemPage {
    /// Reads `{"controller": {"current": 1, "pages": 341, ...}, "results": [...]}`. The page's
    /// number may also be called `current_page`.
    pub fn parse(body: &str) -> Result<Self, String> {
        let mut document = json::parse(body)?;
        let controller = document
            .get("controller")
            .ok_or("the page has no controller")?;
        let number = |key| {
            controller
                .get(key)
                .and_then(JsonValue::as_i64)
                .and_then(|number| u32::try_from(number).ok())
        };
        let current_page = number("current")
            .or_else(|| number("current_page"))
            .ok_or("the page has no number")?;
        let pages = number("pages").ok_or("the page has no page count")?;
        if current_page == 0 || current_page > pages {
            return Err(format!("page {current_page} of {pages} doesn't exist"));
        }
        let count = controller
            .get("count")
            .and_then(JsonValue::as_i64)
            .and_then(|count| u64::try_from(count).ok());
        let results = match take(&mut document, "results") {
            Some(JsonValue::Array(results)) => results,
            _ => return Err("the page has no results".to_owned()),
        };
        Ok(Self {
            current_page,
            pages,
            count,
            results,
        })
    }
}

/// Moves an object's member out of it, the last one if the key is repeated.
fn take(value: &mut JsonValue, key: &str) -> Option<JsonValue> {
    let JsonValue::Object(members) = value else {
        return None;
    };
    let index = members.iter().rposition(|(name, _)| name == key)?;
    Some(members.swap_remove(index).1)
}

/// Gathers the pages of one download, in any order.
///
/// Items can share a display name across pages, and [`ItemDatabase`] settles that over all of
/// them at once, so the database is only built from the complete set.
#[derive(Clone, Debug, Default)]
pub struct ItemPages {
    /// Page count and item count of the first page received.
    expected: Option<(u32, Option<u64>)>,
    /// The items of each page received, as comma-separated JSON.
    received: BTreeMap<u32, String>,
}

impl ItemPages {
    /// Adds a page; one received again replaces the earlier one. A page that disagrees with the
    /// others about the size of the database is refused: the database changed during the
    /// download, which has to start over.
    pub fn add(&mut self, page: &ApiItemPage) -> Result<(), String> {
        let size = (page.pages, page.count);
        if *self.expected.get_or_insert(size) != size {
            return Err("the item database changed during the download".to_owned());
        }
        let mut items = String::new();
        for item in &page.results {
            let Some(members) = item.as_object() else {
                continue;
            };
            if !items.is_empty() {
                items.push(',');
            }
            let kept = members
                .iter()
                .filter(|(key, _)| ITEM_FIELDS.contains(&key.as_str()));
            write_object(&mut items, kept);
        }
        self.received.insert(page.current_page, items);
        Ok(())
    }

    /// The URL to request next: the first page not received yet, or `None` when there is none.
    /// It stays the same until that page is added, so a failed request can simply be repeated.
    pub fn next_url(&self) -> Option<String> {
        let Some((pages, _)) = self.expected else {
            return Some(item_database_page_url(1));
        };
        (1..=pages)
            .find(|page| !self.received.contains_key(page))
            .map(item_database_page_url)
    }

    pub fn is_complete(&self) -> bool {
        self.next_url().is_none()
    }

    /// Every item as one array, which [`ItemDatabase::from_api_v3_json`] reads, so it can be
    /// cached as is. Refused while pages are missing.
    pub fn merged_json(&self) -> Result<String, String> {
        if !self.is_complete() {
            return Err("pages of the item database are missing".to_owned());
        }
        let pages: Vec<&str> = self
            .received
            .values()
            .map(String::as_str)
            .filter(|items| !items.is_empty())
            .collect();
        Ok(format!("[{}]", pages.join(",")))
    }

    /// The database of every page's items.
    pub fn to_database(&self) -> Result<ItemDatabase, String> {
        ItemDatabase::from_api_v3_json(&self.merged_json()?)
    }
}

fn write_json(out: &mut String, value: &JsonValue) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        // JSON has no infinity, which a number too large for an `f64` is read as.
        JsonValue::Number(number) if !number.is_finite() => out.push_str("null"),
        JsonValue::Number(number) => {
            // Writing to a `String` can't fail.
            let _ = write!(out, "{number}");
        }
        JsonValue::String(text) => write_string(out, text),
        JsonValue::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json(out, value);
            }
            out.push(']');
        }
        JsonValue::Object(members) => write_object(out, members.iter()),
    }
}

fn write_object<'a>(out: &mut String, members: impl Iterator<Item = &'a (String, JsonValue)>) {
    out.push('{');
    for (index, (key, value)) in members.enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_string(out, key);
        out.push(':');
        write_json(out, value);
    }
    out.push('}');
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerritoryGuild {
    pub uuid: Option<String>,
    pub name: String,
    pub prefix: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerritoryResource {
    /// Such as `EMERALD` or `ORE`.
    pub kind: String,
    pub generation: i64,
    pub base_generation: i64,
    pub stored: i64,
    pub limit: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Territory {
    pub name: String,
    /// `None` if nobody holds it.
    pub guild: Option<TerritoryGuild>,
    /// When it was taken, in ISO 8601.
    pub acquired: Option<String>,
    /// One corner, as block `(x, z)`. Either corner can have the smaller coordinates.
    pub start: (i32, i32),
    /// The opposite corner.
    pub end: (i32, i32),
    /// Whether it is its guild's headquarters.
    pub hq: bool,
    pub resources: Vec<TerritoryResource>,
    /// Names of the connected territories.
    pub links: Vec<String>,
    /// Such as `MEDIUM`.
    pub treasury: Option<String>,
    /// Such as `VERY_HIGH`.
    pub defences: Option<String>,
}

impl Territory {
    fn from_json(name: &str, value: &JsonValue) -> Option<Self> {
        let location = value.get("location")?;
        let corner = |key| match location.get(key)?.as_array()? {
            [x, z] => Some((
                i32::try_from(x.as_i64()?).ok()?,
                i32::try_from(z.as_i64()?).ok()?,
            )),
            _ => None,
        };
        let text = |value: &JsonValue, key| Some(value.get(key)?.as_str()?.to_owned());
        let guild = value.get("guild").and_then(|guild| {
            Some(TerritoryGuild {
                uuid: text(guild, "uuid"),
                name: text(guild, "name")?,
                prefix: text(guild, "prefix")?,
            })
        });
        let array = |key| {
            value
                .get(key)
                .and_then(JsonValue::as_array)
                .unwrap_or_default()
                .iter()
        };
        let resources = array("resources")
            .filter_map(|resource| {
                let number = |key| resource.get(key)?.as_i64();
                Some(TerritoryResource {
                    kind: text(resource, "type")?,
                    generation: number("generation")?,
                    base_generation: number("baseGeneration")?,
                    stored: number("stored")?,
                    limit: number("limit")?,
                })
            })
            .collect();
        Some(Self {
            name: name.to_owned(),
            guild,
            acquired: text(value, "acquired"),
            start: corner("start")?,
            end: corner("end")?,
            hq: value.get("hq") == Some(&JsonValue::Bool(true)),
            resources,
            links: array("links")
                .filter_map(|link| Some(link.as_str()?.to_owned()))
                .collect(),
            treasury: text(value, "treasury"),
            defences: text(value, "defences"),
        })
    }
}

/// Reads an answer of [`TERRITORY_LIST_URL`], an object of territories by name, in its order.
/// Territories without a location are skipped, but an answer with none at all, such as an API
/// error, is refused.
pub fn parse_territories(body: &str) -> Result<Vec<Territory>, String> {
    let document = json::parse(body)?;
    let members = document
        .as_object()
        .ok_or("the territory list is not an object")?;
    let territories: Vec<Territory> = members
        .iter()
        .filter_map(|(name, value)| Territory::from_json(name, value))
        .collect();
    if territories.is_empty() && !members.is_empty() {
        return Err("no territories in the territory list".to_owned());
    }
    Ok(territories)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rolls::StatRange;

    /// Cut down from the API's answer of December 2026, with a shared display name split over
    /// two pages.
    const FIRST: &str = r#"{
        "controller": {"count": 3, "current_count": 2, "pages": 2, "prev": null, "current": 1, "next": 2},
        "results": [
            {"displayName": "Warp", "internalName": "Masterwork Warp", "type": "weapon", "tier": "mythic",
             "lore": "not kept",
             "identifications": {"airDamage": {"min": 7, "raw": 23, "max": 30}}},
            {"displayName": "Dodegar's \"Plate\"\n", "internalName": "Plate", "type": "armour",
             "identifications": {"rawAttackSpeed": -6}}
        ]
    }"#;

    const SECOND: &str = r#"{
        "controller": {"count": 3, "current_count": 1, "pages": 2, "prev": 1, "current": 2, "next": null},
        "results": [
            {"displayName": "Warp", "internalName": "Warp", "type": "weapon", "tier": "mythic",
             "identifications": {"airDamage": {"min": 5, "raw": 15, "max": 20}}}
        ]
    }"#;

    fn page(body: &str) -> ApiItemPage {
        ApiItemPage::parse(body).unwrap()
    }

    #[test]
    fn page_urls_start_at_one() {
        let first = "https://api.wynncraft.com/v3/item/database?page=1";
        assert_eq!(item_database_page_url(0), first);
        assert_eq!(item_database_page_url(1), first);
        assert!(item_database_page_url(341).ends_with("?page=341"));
    }

    #[test]
    fn reads_page_metadata() {
        let first = page(FIRST);
        assert_eq!((first.current_page, first.pages), (1, 2));
        assert_eq!(first.count, Some(3));
        assert_eq!(first.results.len(), 2);

        let other = page(r#"{"controller": {"current_page": 3, "pages": 3}, "results": []}"#);
        assert_eq!((other.current_page, other.count), (3, None));
    }

    #[test]
    fn other_answers_are_not_pages() {
        for body in [
            "",
            "[]",
            r#"{"error": "PaginationError", "detail": "Page out of range.", "code": 400}"#,
            r#"{"controller": {"pages": 2}, "results": []}"#,
            r#"{"controller": {"current": 1}, "results": []}"#,
            r#"{"controller": {"current": 0, "pages": 2}, "results": []}"#,
            r#"{"controller": {"current": 3, "pages": 2}, "results": []}"#,
            r#"{"controller": {"current": 1, "pages": 2}}"#,
            r#"{"controller": {"current": 1, "pages": 2}, "results": {}}"#,
        ] {
            assert!(ApiItemPage::parse(body).is_err(), "{body}");
        }
    }

    #[test]
    fn pages_are_requested_until_none_is_missing() {
        let mut pages = ItemPages::default();
        assert_eq!(pages.next_url(), Some(item_database_page_url(1)));

        pages.add(&page(SECOND)).unwrap();
        assert_eq!(pages.next_url(), Some(item_database_page_url(1)));
        assert!(!pages.is_complete());
        assert!(pages.to_database().is_err());

        pages.add(&page(FIRST)).unwrap();
        pages.add(&page(FIRST)).unwrap();
        assert!(pages.is_complete());
        assert_eq!(pages.to_database().unwrap().len(), 3);
    }

    #[test]
    fn merging_settles_names_over_all_pages() {
        let mut pages = ItemPages::default();
        pages.add(&page(FIRST)).unwrap();
        pages.add(&page(SECOND)).unwrap();
        let database = pages.to_database().unwrap();
        let air = |name| database.get(name).unwrap().range_for("Air Damage");
        assert_eq!(air("Warp"), Some(StatRange { min: 5, max: 20 }));
        assert_eq!(air("Masterwork Warp"), Some(StatRange { min: 7, max: 30 }));

        let plate = database.get("Dodegar's \"Plate\"\n").unwrap();
        assert_eq!(
            plate.range_for("Attack Speed"),
            Some(StatRange { min: -6, max: -6 })
        );
        let merged = pages.merged_json().unwrap();
        assert!(!merged.contains("not kept"));
        assert_eq!(ItemDatabase::from_api_v3_json(&merged), Ok(database));
    }

    #[test]
    fn a_database_that_changed_is_refused() {
        let mut pages = ItemPages::default();
        pages.add(&page(FIRST)).unwrap();
        for controller in [
            r#""current": 2, "pages": 3, "count": 3"#,
            r#""current": 2, "pages": 2, "count": 4"#,
        ] {
            let body = format!(r#"{{"controller": {{{controller}}}, "results": []}}"#);
            assert!(pages.add(&page(&body)).is_err(), "{body}");
        }
        assert_eq!(pages.next_url(), Some(item_database_page_url(2)));
    }

    #[test]
    fn written_json_reads_back() {
        let value = json::parse(r#"{"a\\\"\u0001é": [null, true, false, -1.5, 3, {}, []]}"#);
        let value = value.unwrap();
        let mut written = String::new();
        write_json(&mut written, &value);
        assert_eq!(json::parse(&written), Ok(value));
    }

    #[test]
    fn reads_territories() {
        let territories = parse_territories(
            r#"{
                "Apprentice Huts": {
                    "guild": {"uuid": "083919a0", "name": "ForsakenLaws", "prefix": "FKL", "hq": "Apprentice Huts"},
                    "acquired": "2026-12-27T17:46:45.001000Z",
                    "location": {"start": [-600, -610], "end": [-670, -780]},
                    "hq": true,
                    "resources": [
                        {"type": "EMERALD", "generation": 10800, "baseGeneration": 9000, "stored": 74980, "limit": 75000},
                        {"type": "ORE"}
                    ],
                    "links": ["Monte's Village", "Troms Lake"],
                    "treasury": "MEDIUM",
                    "defences": "VERY_HIGH"
                },
                "Unclaimed": {
                    "guild": {"uuid": null, "name": null, "prefix": null},
                    "location": {"start": [1, 2], "end": [3, 4]}
                },
                "Nowhere": {"guild": null}
            }"#,
        )
        .unwrap();
        assert_eq!(territories.len(), 2);

        let huts = &territories[0];
        assert_eq!(huts.name, "Apprentice Huts");
        assert_eq!(huts.guild.as_ref().unwrap().prefix, "FKL");
        assert_eq!((huts.start, huts.end), ((-600, -610), (-670, -780)));
        assert!(huts.hq);
        assert_eq!(huts.resources.len(), 1);
        assert_eq!(huts.resources[0].kind, "EMERALD");
        assert_eq!(huts.resources[0].base_generation, 9000);
        assert_eq!(huts.links, ["Monte's Village", "Troms Lake"]);
        assert_eq!(huts.defences.as_deref(), Some("VERY_HIGH"));

        let unclaimed = &territories[1];
        assert_eq!(unclaimed.guild, None);
        assert!(!unclaimed.hq);
        assert!(unclaimed.resources.is_empty());
    }

    #[test]
    fn other_answers_are_not_territories() {
        for body in ["", "[]", r#"{"error": "Too many requests"}"#] {
            assert!(parse_territories(body).is_err(), "{body}");
        }
        assert_eq!(parse_territories("{}"), Ok(Vec::new()));
    }
}
