//! Fetches the item database from Wynncraft's public API, and keeps it on disk between sessions.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mod_api::{ClientHost, ClientHttpResponseEvent, HttpOutcome};

use crate::core::rolls::ItemDatabase;
use crate::features::config_store::data_dir;

pub const API_DB_URL: &str = "https://api.wynncraft.com/v3/item/database?fullResult";
/// Tells this module's answers from those of other requests of the mod.
pub const API_DB_TOKEN: u64 = 0x5759_4E4E_4442_0001;
/// The most the host allows.
const MAX_BODY_KIB: u32 = 8192;
const CACHE_TTL_SECS: u64 = 24 * 60 * 60;
const CACHE_FILE: &str = "items_cache.json";

/// The item database and the state of its download.
#[derive(Debug, Default)]
pub struct ApiSync {
    pub db: ItemDatabase,
    in_flight: bool,
    /// Whether the database needs no automatic download anymore this session.
    attempted_auto: bool,
}

impl ApiSync {
    /// Starts from the cached database, if any. An old one is still used until
    /// [`ensure_loaded`](Self::ensure_loaded) replaces it.
    pub fn load_cached() -> Self {
        Self::load_from(&cache_path())
    }

    fn load_from(cache: &Path) -> Self {
        let db = std::fs::read_to_string(cache)
            .ok()
            .and_then(|json| parse(&json).ok());
        let Some(db) = db else {
            return Self::default();
        };
        Self {
            db,
            in_flight: false,
            attempted_auto: is_fresh(cache),
        }
    }

    /// Downloads the database once a session, unless the cached one is recent. Safe to call every
    /// tick: a refused request isn't retried.
    pub fn ensure_loaded(&mut self, host: &mut dyn ClientHost) {
        if !self.attempted_auto && !self.in_flight {
            self.attempted_auto = true;
            // Nobody asked for this download, so its refusal isn't reported either.
            let _ = self.request_refresh(host);
        }
    }

    /// Downloads the database now. The answer goes to [`handle_response`](Self::handle_response).
    pub fn request_refresh(&mut self, host: &mut dyn ClientHost) -> Result<(), String> {
        host.http_get_with_limit(API_DB_URL, API_DB_TOKEN, MAX_BODY_KIB)
            .map_err(|refusal| format!("Item database request refused: {refusal:?}"))?;
        self.in_flight = true;
        Ok(())
    }

    /// Takes the answer to a download and returns what to tell the player, or `None` if the answer
    /// is to another request. The current database is kept if the download failed.
    pub fn handle_response(&mut self, event: &ClientHttpResponseEvent<'_>) -> Option<String> {
        if event.token != API_DB_TOKEN {
            return None;
        }
        Some(self.finish(event.outcome, &cache_path()))
    }

    fn finish(&mut self, outcome: &HttpOutcome, cache: &Path) -> String {
        self.in_flight = false;
        let body = match outcome {
            HttpOutcome::Response { status: 200, body } => body,
            HttpOutcome::Response { status, .. } => {
                return format!("Item database download failed: HTTP {status}");
            }
            HttpOutcome::Failed(failure) => {
                return format!("Item database download failed: {failure:?}");
            }
            _ => return "Item database download failed: unknown answer".to_owned(),
        };
        let parsed = std::str::from_utf8(body)
            .map_err(|err| err.to_string())
            .and_then(parse);
        match parsed {
            Ok(db) => self.db = db,
            Err(err) => return format!("Item database could not be read: {err}"),
        }
        let loaded = format!("Loaded {} Wynncraft items from API", self.db.len());
        match write_cache(cache, body) {
            Ok(()) => loaded,
            Err(err) => format!("{loaded} (not cached: {err})"),
        }
    }
}

fn cache_path() -> PathBuf {
    data_dir().join(CACHE_FILE)
}

/// Refuses an empty database, which would otherwise replace a good one for a day.
fn parse(json: &str) -> Result<ItemDatabase, String> {
    let db = ItemDatabase::from_api_v3_json(json)?;
    if db.is_empty() {
        return Err("no items in the item database".to_owned());
    }
    Ok(db)
}

/// A file dated in the future counts as old.
fn is_fresh(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(CACHE_TTL_SECS))
}

fn write_cache(path: &Path, body: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, body)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use mod_api::{HttpFailure, HttpTicket};

    use super::*;

    const ITEMS: &str = r#"{"Warp": {"type": "weapon"}, "Idol": {"type": "armour"}}"#;

    /// A cache path in a directory of this test's own, not created yet.
    fn test_cache(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_api_{name}_{}",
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

    fn waiting() -> ApiSync {
        ApiSync {
            in_flight: true,
            attempted_auto: true,
            ..ApiSync::default()
        }
    }

    #[test]
    fn a_download_is_loaded_and_cached() {
        let cache = test_cache("download");
        let mut sync = waiting();
        let message = sync.finish(&response(200, ITEMS.as_bytes()), &cache);
        assert_eq!(message, "Loaded 2 Wynncraft items from API");
        assert!(!sync.in_flight);
        assert!(sync.db.get("warp").is_some());
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), ITEMS);

        let cached = ApiSync::load_from(&cache);
        assert_eq!(cached.db, sync.db);
        assert!(cached.attempted_auto);
        remove(&cache);
    }

    #[test]
    fn a_failed_download_keeps_the_database_and_the_cache() {
        let cache = test_cache("failure");
        let mut sync = waiting();
        sync.finish(&response(200, ITEMS.as_bytes()), &cache);
        for (outcome, message) in [
            (
                response(503, b""),
                "Item database download failed: HTTP 503",
            ),
            (
                HttpOutcome::Failed(HttpFailure::Timeout),
                "Item database download failed: Timeout",
            ),
            (
                response(200, b"{}"),
                "Item database could not be read: no items in the item database",
            ),
        ] {
            sync.in_flight = true;
            assert_eq!(sync.finish(&outcome, &cache), message);
            assert!(!sync.in_flight);
        }
        for body in [&b"<html>"[..], b"\xFF"] {
            let message = sync.finish(&response(200, body), &cache);
            assert!(message.starts_with("Item database could not be read: "));
        }
        assert_eq!(sync.db.len(), 2);
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), ITEMS);
        remove(&cache);
    }

    #[test]
    fn answers_to_other_requests_are_ignored() {
        let mut sync = waiting();
        let answer = sync.handle_response(&ClientHttpResponseEvent {
            owner: "wynntils_horizon",
            ticket: HttpTicket(1),
            token: API_DB_TOKEN + 1,
            outcome: &response(200, ITEMS.as_bytes()),
        });
        assert_eq!(answer, None);
        assert!(sync.in_flight);
        assert!(sync.db.is_empty());
    }

    #[test]
    fn only_a_recent_cache_prevents_the_download() {
        let cache = test_cache("age");
        write_cache(&cache, ITEMS.as_bytes()).unwrap();
        let set_modified = |time| {
            let file = std::fs::File::options().write(true).open(&cache).unwrap();
            file.set_modified(time).unwrap();
        };
        let ttl = Duration::from_secs(CACHE_TTL_SECS);
        for (time, fresh) in [
            (SystemTime::now() - ttl / 2, true),
            (SystemTime::now() - ttl * 2, false),
            (SystemTime::now() + ttl, false),
        ] {
            set_modified(time);
            let sync = ApiSync::load_from(&cache);
            assert_eq!(sync.db.len(), 2);
            assert_eq!(sync.attempted_auto, fresh);
        }
        remove(&cache);
    }

    #[test]
    fn a_missing_or_broken_cache_is_downloaded_again() {
        let cache = test_cache("broken");
        assert!(!ApiSync::load_from(&cache).attempted_auto);
        write_cache(&cache, b"{\"Warp\": ").unwrap();
        let sync = ApiSync::load_from(&cache);
        assert!(sync.db.is_empty());
        assert!(!sync.attempted_auto);
        remove(&cache);
    }
}
