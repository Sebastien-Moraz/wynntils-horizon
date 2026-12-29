//! Fetches who holds each territory from Wynncraft's public API, and keeps the answer on disk
//! between sessions.

// Nothing calls this until `lib.rs` wires it in; remove this then.
#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use mod_api::{ClientHost, ClientHttpResponseEvent, HttpOutcome};

use crate::core::api_v3::{self, TERRITORY_LIST_URL};
use crate::core::territories::{Territory, TerritoryIndex};
use crate::features::config_store::data_dir;

/// Tells this module's answers from those of other requests of the mod.
pub const TERRITORY_TOKEN: u64 = 0x5759_4E4E_5452_0001;
/// The most the host allows.
const MAX_BODY_KIB: u32 = 8192;
/// How old the territories may be before they are downloaded again.
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);
/// The time between two automatic requests, so that a failing download isn't repeated every tick.
const RETRY_DELAY: Duration = Duration::from_secs(60);
const CACHE_FILE: &str = "territories_cache.json";

/// The territories and the state of their download.
#[derive(Debug, Default)]
pub struct TerritorySync {
    pub index: TerritoryIndex,
    /// When the territories of `index` were downloaded.
    fetched_at: Option<SystemTime>,
    last_request: Option<Instant>,
    in_flight: bool,
}

impl TerritorySync {
    /// Starts from the cached territories, if any. Old ones are still used until
    /// [`ensure_loaded`](Self::ensure_loaded) replaces them.
    pub fn load_cached() -> Self {
        Self::load_from(&cache_path())
    }

    fn load_from(cache: &Path) -> Self {
        let index = std::fs::read_to_string(cache)
            .ok()
            .and_then(|json| parse(&json).ok());
        let Some(index) = index else {
            return Self::default();
        };
        Self {
            index,
            fetched_at: std::fs::metadata(cache)
                .and_then(|metadata| metadata.modified())
                .ok(),
            ..Self::default()
        }
    }

    /// Downloads the territories if there are none or they are over 10 minutes old. Safe to call
    /// every tick: there is one request at a time, and at most one a minute.
    pub fn ensure_loaded(&mut self, host: &mut dyn ClientHost) {
        if self.is_due(SystemTime::now(), Instant::now()) {
            // Nobody asked for this download, so its refusal isn't reported either.
            let _ = self.request_refresh(host);
        }
    }

    /// Territories dated in the future count as old.
    fn is_due(&self, now: SystemTime, instant: Instant) -> bool {
        let fresh = !self.index.territories().is_empty()
            && self
                .fetched_at
                .and_then(|fetched| now.duration_since(fetched).ok())
                .is_some_and(|age| age < CACHE_TTL);
        let waiting = self
            .last_request
            .is_some_and(|last| instant.saturating_duration_since(last) < RETRY_DELAY);
        !self.in_flight && !fresh && !waiting
    }

    /// Downloads the territories now, unless a download is already under way. The answer goes to
    /// [`handle_response`](Self::handle_response).
    pub fn request_refresh(&mut self, host: &mut dyn ClientHost) -> Result<(), String> {
        if self.in_flight {
            return Ok(());
        }
        self.last_request = Some(Instant::now());
        host.http_get_with_limit(TERRITORY_LIST_URL, TERRITORY_TOKEN, MAX_BODY_KIB)
            .map_err(|refusal| format!("Territory request refused: {refusal:?}"))?;
        self.in_flight = true;
        Ok(())
    }

    /// Takes the answer to a download and returns what to tell the player, or `None` if the answer
    /// is to another request. The current territories are kept if the download failed.
    pub fn handle_response(&mut self, event: &ClientHttpResponseEvent<'_>) -> Option<String> {
        if event.token != TERRITORY_TOKEN {
            return None;
        }
        Some(self.finish(event.outcome, &cache_path()))
    }

    fn finish(&mut self, outcome: &HttpOutcome, cache: &Path) -> String {
        self.in_flight = false;
        let body = match outcome {
            HttpOutcome::Response { status: 200, body } => body,
            HttpOutcome::Response { status, .. } => {
                return format!("Territory download failed: HTTP {status}");
            }
            HttpOutcome::Failed(failure) => {
                return format!("Territory download failed: {failure:?}");
            }
            _ => return "Territory download failed: unknown answer".to_owned(),
        };
        let parsed = std::str::from_utf8(body)
            .map_err(|err| err.to_string())
            .and_then(parse);
        match parsed {
            Ok(index) => self.index = index,
            Err(err) => return format!("Territories could not be read: {err}"),
        }
        self.fetched_at = Some(SystemTime::now());
        let loaded = format!("Loaded {} territories", self.index.territories().len());
        match write_cache(cache, body) {
            Ok(()) => loaded,
            Err(err) => format!("{loaded} (not cached: {err})"),
        }
    }
}

fn cache_path() -> PathBuf {
    data_dir().join(CACHE_FILE)
}

/// Refuses an empty list, which would otherwise replace a good one.
fn parse(json: &str) -> Result<TerritoryIndex, String> {
    let territories: Vec<Territory> = api_v3::parse_territories(json)?
        .into_iter()
        .map(convert)
        .collect();
    if territories.is_empty() {
        return Err("the territory list is empty".to_owned());
    }
    Ok(TerritoryIndex::new(territories))
}

/// An unclaimed territory has an empty guild name and prefix.
fn convert(territory: api_v3::Territory) -> Territory {
    let (guild_name, guild_prefix, color_rgb) = match territory.guild {
        Some(guild) => {
            let color = guild_color(&guild.name);
            (guild.name, guild.prefix, color)
        }
        None => (String::new(), String::new(), UNCLAIMED_COLOR),
    };
    Territory {
        name: territory.name,
        guild_name,
        guild_prefix,
        color_rgb,
        start_x: territory.start.0,
        start_z: territory.start.1,
        end_x: territory.end.0,
        end_z: territory.end.1,
        acquired_iso: territory.acquired.unwrap_or_default(),
    }
}

const UNCLAIMED_COLOR: u32 = 0x0080_8080;

/// The API gives no guild colour, so one is made from the name (FNV-1a), the same every session
/// and light enough to be seen on the map.
fn guild_color(name: &str) -> u32 {
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    (hash & 0x00ff_ffff) | 0x0040_4040
}

fn write_cache(path: &Path, body: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, body)
}

#[cfg(test)]
mod tests {
    use mod_api::{HttpFailure, HttpTicket};

    use super::*;

    const LIST: &str = r#"{
        "Detlas": {
            "guild": {"uuid": "a-b", "name": "Guild", "prefix": "GLD"},
            "acquired": "2026-12-29T00:00:00.000000Z",
            "location": {"start": [10, -20], "end": [-30, 40]}
        },
        "Ragni": {
            "guild": {"uuid": null, "name": null, "prefix": null},
            "location": {"start": [100, 100], "end": [200, 200]}
        }
    }"#;

    /// A cache path in a directory of this test's own, not created yet.
    fn test_cache(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_territories_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(CACHE_FILE)
    }

    fn remove(cache: &Path) {
        std::fs::remove_dir_all(cache.parent().unwrap()).unwrap();
    }

    fn response(status: u16, body: &[u8]) -> HttpOutcome {
        HttpOutcome::Response {
            status,
            body: body.to_vec(),
        }
    }

    #[test]
    fn reads_the_territories_of_the_api() {
        let index = parse(LIST).unwrap();
        let detlas = index.find_at(0, 0).unwrap();
        assert_eq!(detlas.name, "Detlas");
        assert_eq!(
            (detlas.guild_name.as_str(), detlas.guild_prefix.as_str()),
            ("Guild", "GLD")
        );
        assert_eq!(detlas.color_rgb, guild_color("Guild"));
        assert_eq!(detlas.acquired_iso, "2026-12-29T00:00:00.000000Z");

        let ragni = index.find_at(150, 150).unwrap();
        assert_eq!(ragni.guild_name, "");
        assert_eq!(ragni.color_rgb, UNCLAIMED_COLOR);
        assert_eq!(ragni.acquired_iso, "");
    }

    #[test]
    fn a_download_is_cached_and_loaded_back() {
        let cache = test_cache("round_trip");
        let mut sync = TerritorySync {
            in_flight: true,
            ..TerritorySync::default()
        };
        let message = sync.finish(&response(200, LIST.as_bytes()), &cache);
        assert_eq!(message, "Loaded 2 territories");
        assert!(!sync.in_flight);

        let cached = TerritorySync::load_from(&cache);
        assert_eq!(cached.index.territories(), sync.index.territories());
        assert!(!cached.is_due(SystemTime::now(), Instant::now()));
        assert!(cached.is_due(SystemTime::now() + CACHE_TTL * 2, Instant::now()));
        remove(&cache);
    }

    #[test]
    fn a_failed_download_keeps_the_territories_and_the_cache() {
        let cache = test_cache("failure");
        let mut sync = TerritorySync::default();
        sync.finish(&response(200, LIST.as_bytes()), &cache);
        for outcome in [
            response(429, b""),
            HttpOutcome::Failed(HttpFailure::Timeout),
            response(200, b"{}"),
            response(200, br#"{"error": "nope"}"#),
            response(200, b"<html>"),
            response(200, b"\xFF"),
        ] {
            sync.in_flight = true;
            let message = sync.finish(&outcome, &cache);
            assert!(!message.starts_with("Loaded"), "{message}");
            assert!(!sync.in_flight);
        }
        assert_eq!(sync.index.territories().len(), 2);
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), LIST);
        remove(&cache);
    }

    #[test]
    fn a_missing_or_broken_cache_is_downloaded_again() {
        let cache = test_cache("broken");
        let due = |sync: TerritorySync| sync.is_due(SystemTime::now(), Instant::now());
        assert!(due(TerritorySync::load_from(&cache)));
        write_cache(&cache, b"{\"Detlas\": ").unwrap();
        assert!(due(TerritorySync::load_from(&cache)));
        remove(&cache);
    }

    #[test]
    fn requests_are_not_repeated_too_soon() {
        let (now, instant) = (SystemTime::now(), Instant::now());
        let mut sync = TerritorySync {
            last_request: Some(instant),
            in_flight: true,
            ..TerritorySync::default()
        };
        assert!(!sync.is_due(now, instant + RETRY_DELAY));
        sync.in_flight = false;
        assert!(!sync.is_due(now, instant + RETRY_DELAY / 2));
        assert!(sync.is_due(now, instant + RETRY_DELAY));
    }

    #[test]
    fn answers_to_other_requests_are_ignored() {
        let mut sync = TerritorySync {
            in_flight: true,
            ..TerritorySync::default()
        };
        let answer = sync.handle_response(&ClientHttpResponseEvent {
            owner: "wynntils_horizon",
            ticket: HttpTicket(1),
            token: TERRITORY_TOKEN + 1,
            outcome: &response(200, LIST.as_bytes()),
        });
        assert_eq!(answer, None);
        assert!(sync.in_flight);
        assert!(sync.index.territories().is_empty());
    }
}
