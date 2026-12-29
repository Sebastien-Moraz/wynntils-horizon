//! Fetches what Wynntils publishes for everyone, from its CDN and its cache server, and keeps it
//! on disk between sessions: places of the map, item weights, world events and loot pools.
//!
//! Nothing here is needed to play. While a file is missing or can't be fetched, the last good copy
//! is used, however old, and without one the mod keeps to what it is built with.
//!
//! To be wired: [`WynntilsApi::tick`] on client ticks, [`WynntilsApi::on_http_response`] in
//! `client_http_response`, and [`WynntilsApi::apply_to_state`] after either.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io};

use mod_api::{ClientHost, ClientHttpResponseEvent, HttpFailure, HttpOutcome};

use crate::core::item_weights::WeightDatabase;
use crate::core::world_map::{MapPoi, WorldMap, builtin_map_pois, merge_pois};
use crate::core::wynntils_cdn::{self, LootPool, MapPart, WorldEvent};
use crate::features::config_store::data_dir;

/// Several times the largest of these files, and far below the 8 MiB the host allows.
const MAX_BODY_KIB: u32 = 2048;
const CACHE_DIR: &str = "wynntils_cdn";
/// The host drops the answers when the world closes. Requests end within 10 seconds.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// Until a failed download is tried again. Doubles with each failure in a row.
const FIRST_RETRY: Duration = Duration::from_secs(60);
const LAST_RETRY: Duration = Duration::from_secs(60 * 60);

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A file to fetch.
#[derive(Debug)]
pub struct Endpoint {
    url: &'static str,
    /// Tells its answers from those of the mod's other requests.
    token: u64,
    /// How old a copy may be before it is downloaded again.
    ttl: Duration,
    /// The copy's name on disk.
    file: &'static str,
}

const MAPS: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Reference/maps.json",
    token: 0x5759_4E4E_4344_0001,
    ttl: DAY,
    file: "maps.json",
};
const PLACES: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Reference/places.json",
    token: 0x5759_4E4E_4344_0002,
    ttl: DAY,
    file: "places.json",
};
const COMBAT: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Reference/combat_mapfeatures.json",
    token: 0x5759_4E4E_4344_0003,
    ttl: DAY,
    file: "combat_mapfeatures.json",
};
const CAVES: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Reference/caves.json",
    token: 0x5759_4E4E_4344_0004,
    ttl: DAY,
    file: "caves.json",
};
const CROWDSOURCED: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Data-Storage/services_crowdsourced.json",
    token: 0x5759_4E4E_4344_0005,
    ttl: DAY,
    file: "services_crowdsourced.json",
};
const SERVICES: Endpoint = Endpoint {
    url: "https://cdn.wynntils.com/static/Reference/services.json",
    token: 0x5759_4E4E_4344_0006,
    ttl: DAY,
    file: "services.json",
};
const WEIGHTS: Endpoint = Endpoint {
    url: "https://athena.wynntils.com/cache/get/itemWeights",
    token: 0x5759_4E4E_4344_0007,
    ttl: DAY,
    file: "item_weights.json",
};
const WORLD_EVENTS: Endpoint = Endpoint {
    url: "https://athena.wynntils.com/cache/get/worldEvents",
    token: 0x5759_4E4E_4344_0008,
    // Their schedule changes all day long.
    ttl: Duration::from_secs(15 * 60),
    file: "world_events.json",
};
const LOOT_POOLS: Endpoint = Endpoint {
    url: "https://athena.wynntils.com/cache/get/lootPools",
    token: 0x5759_4E4E_4344_0009,
    ttl: HOUR,
    file: "loot_pools.json",
};

/// One moment, on the clock that dates files and on the one that never jumps.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    wall: SystemTime,
    instant: Instant,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            wall: SystemTime::now(),
            instant: Instant::now(),
        }
    }
}

/// What a file holds, and the state of its download.
#[derive(Debug)]
pub struct CachedFetch<T> {
    endpoint: &'static Endpoint,
    parse: fn(&str) -> Result<T, String>,
    /// The copy on disk.
    file: PathBuf,
    /// Whether the copy was looked for.
    loaded: bool,
    value: Option<T>,
    /// When `value` was downloaded.
    fetched_at: Option<SystemTime>,
    asked_at: Option<Instant>,
    retry_at: Option<Instant>,
    failures: u32,
    error: Option<String>,
}

impl CachedFetch<Vec<MapPart>> {
    /// The images that make the map, for the map's own loader.
    pub fn maps() -> Self {
        Self::maps_in(&data_dir().join(CACHE_DIR))
    }

    pub(crate) fn maps_in(dir: &Path) -> Self {
        Self::new(&MAPS, wynntils_cdn::parse_maps, dir)
    }
}

impl<T> CachedFetch<T> {
    fn new(endpoint: &'static Endpoint, parse: fn(&str) -> Result<T, String>, dir: &Path) -> Self {
        Self {
            endpoint,
            parse,
            file: dir.join(endpoint.file),
            loaded: false,
            value: None,
            fetched_at: None,
            asked_at: None,
            retry_at: None,
            failures: 0,
            error: None,
        }
    }

    pub fn value(&self) -> Option<&T> {
        self.value.as_ref()
    }
}

/// What can be done with a [`CachedFetch`] whatever its file holds.
pub trait Fetch {
    /// Reads the copy on disk, the first time. Returns whether there is now something new.
    fn load_cached(&mut self) -> bool;
    /// Whether an answer is still awaited.
    fn is_waiting(&self, now: Moment) -> bool;
    /// Asks for the file if there is no recent copy. Returns whether the host was asked, even
    /// if it refused.
    fn request_if_due(&mut self, host: &mut dyn ClientHost, now: Moment) -> bool;
    /// Takes the answer to a request: `None` if it is to another one, or else whether there is now
    /// something new. A failure keeps what there was.
    fn finish(&mut self, token: u64, outcome: &HttpOutcome, now: Moment) -> Option<bool>;
    /// Has the file downloaded again at the next occasion.
    fn expire(&mut self);
    /// Why the last download failed.
    fn error(&self) -> Option<String>;
}

impl<T: PartialEq> Fetch for CachedFetch<T> {
    fn load_cached(&mut self) -> bool {
        if std::mem::replace(&mut self.loaded, true) {
            return false;
        }
        self.value = fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| (self.parse)(&text).ok());
        if self.value.is_some() {
            self.fetched_at = fs::metadata(&self.file)
                .and_then(|metadata| metadata.modified())
                .ok();
        }
        self.value.is_some()
    }

    fn is_waiting(&self, now: Moment) -> bool {
        self.asked_at
            .is_some_and(|asked| now.instant.saturating_duration_since(asked) < ANSWER_TIMEOUT)
    }

    fn request_if_due(&mut self, host: &mut dyn ClientHost, now: Moment) -> bool {
        // A copy dated in the future counts as old.
        let fresh = self
            .fetched_at
            .and_then(|fetched| now.wall.duration_since(fetched).ok())
            .is_some_and(|age| age < self.endpoint.ttl);
        let cooling = self.retry_at.is_some_and(|retry| now.instant < retry);
        if fresh || cooling || self.is_waiting(now) {
            return false;
        }
        match host.http_get_with_limit(self.endpoint.url, self.endpoint.token, MAX_BODY_KIB) {
            Ok(_) => {
                self.asked_at = Some(now.instant);
            }
            Err(refusal) => self.fail(format!("refused: {refusal:?}"), now),
        }
        true
    }

    fn finish(&mut self, token: u64, outcome: &HttpOutcome, now: Moment) -> Option<bool> {
        if token != self.endpoint.token {
            return None;
        }
        self.asked_at = None;
        let read = match outcome {
            HttpOutcome::Response { status: 200, body } => std::str::from_utf8(body)
                .map_err(|err| err.to_string())
                .and_then(self.parse)
                .map(|value| (value, body)),
            HttpOutcome::Response { status, .. } => Err(format!("HTTP {status}")),
            HttpOutcome::Failed(failure) => Err(format!("{failure:?}")),
            _ => Err("unknown answer".to_owned()),
        };
        let (value, body) = match read {
            Ok(read) => read,
            Err(error) => {
                self.fail(error, now);
                if matches!(outcome, HttpOutcome::Failed(HttpFailure::TooLarge)) {
                    // It won't shrink any time soon.
                    self.retry_at = Some(now.instant + DAY);
                }
                return Some(false);
            }
        };
        self.failures = 0;
        self.retry_at = None;
        self.error = write_whole(&self.file, body)
            .err()
            .map(|err| format!("not cached: {err}"));
        // The copy on disk is no newer than this.
        self.loaded = true;
        self.fetched_at = Some(now.wall);
        let changed = self.value.as_ref() != Some(&value);
        self.value = Some(value);
        Some(changed)
    }

    fn expire(&mut self) {
        self.fetched_at = None;
        self.retry_at = None;
        self.failures = 0;
    }

    fn error(&self) -> Option<String> {
        let error = self.error.as_ref()?;
        Some(format!("{}: {error}", self.endpoint.file))
    }
}

impl<T> CachedFetch<T> {
    fn fail(&mut self, error: String, now: Moment) {
        let wait = FIRST_RETRY
            .saturating_mul(1 << self.failures.min(16))
            .min(LAST_RETRY);
        self.retry_at = Some(now.instant + wait);
        self.failures = self.failures.saturating_add(1);
        self.error = Some(error);
    }
}

/// Writes a file whole or not at all.
fn write_whole(file: &Path, body: &[u8]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = file.with_extension("part");
    fs::write(&partial, body)?;
    fs::rename(&partial, file)
}

/// Everything of Wynntils but the map's images, which `map_tile_loader` fetches while the map is
/// open.
#[derive(Debug)]
pub struct WynntilsApi {
    places: CachedFetch<Vec<MapPoi>>,
    combat: CachedFetch<Vec<MapPoi>>,
    caves: CachedFetch<Vec<MapPoi>>,
    crowdsourced: CachedFetch<Vec<MapPoi>>,
    services: CachedFetch<Vec<MapPoi>>,
    weights: CachedFetch<WeightDatabase>,
    world_events: CachedFetch<Vec<WorldEvent>>,
    loot_pools: CachedFetch<Vec<LootPool>>,
    /// Whether something came since [`apply_to_state`](Self::apply_to_state).
    changed: bool,
}

impl Default for WynntilsApi {
    fn default() -> Self {
        Self::with_dir(&data_dir().join(CACHE_DIR))
    }
}

#[allow(dead_code)] // Only tests call it until it is wired in `sync.rs` and `lib.rs`.
impl WynntilsApi {
    fn with_dir(dir: &Path) -> Self {
        Self {
            places: CachedFetch::new(&PLACES, wynntils_cdn::parse_places, dir),
            combat: CachedFetch::new(&COMBAT, wynntils_cdn::parse_combat_features, dir),
            caves: CachedFetch::new(&CAVES, wynntils_cdn::parse_caves, dir),
            crowdsourced: CachedFetch::new(&CROWDSOURCED, wynntils_cdn::parse_services, dir),
            services: CachedFetch::new(&SERVICES, wynntils_cdn::parse_services, dir),
            weights: CachedFetch::new(&WEIGHTS, parse_weights, dir),
            world_events: CachedFetch::new(&WORLD_EVENTS, wynntils_cdn::parse_world_events, dir),
            loot_pools: CachedFetch::new(&LOOT_POOLS, wynntils_cdn::parse_loot_pools, dir),
            changed: false,
        }
    }

    fn all(&mut self) -> [&mut dyn Fetch; 8] {
        [
            &mut self.places,
            &mut self.combat,
            &mut self.caves,
            &mut self.crowdsourced,
            &mut self.services,
            &mut self.weights,
            &mut self.world_events,
            &mut self.loot_pools,
        ]
    }

    /// Reads the copies on disk, then downloads those that are missing or old, one at a time. Safe
    /// to call every tick.
    pub fn tick(&mut self, host: &mut dyn ClientHost) {
        self.update(host, Moment::now());
    }

    fn update(&mut self, host: &mut dyn ClientHost, now: Moment) {
        let mut changed = false;
        for fetch in self.all() {
            changed |= fetch.load_cached();
        }
        self.changed |= changed;
        if self.all().iter().any(|fetch| fetch.is_waiting(now)) {
            return;
        }
        for fetch in self.all() {
            if fetch.request_if_due(host, now) {
                return;
            }
        }
    }

    /// Downloads everything again, for a player who asks for it.
    pub fn sync(&mut self) {
        for fetch in self.all() {
            fetch.expire();
        }
    }

    /// Takes the answer to a download; `false` if it is to another request of the mod.
    pub fn on_http_response(&mut self, event: &ClientHttpResponseEvent<'_>) -> bool {
        self.finish(event.token, event.outcome, Moment::now())
    }

    fn finish(&mut self, token: u64, outcome: &HttpOutcome, now: Moment) -> bool {
        let answered = self
            .all()
            .into_iter()
            .find_map(|fetch| fetch.finish(token, outcome, now));
        self.changed |= answered == Some(true);
        answered.is_some()
    }

    /// Gives the map its places and adds the weights to `weights`, whose other profiles stay.
    /// Returns whether there was anything new since the last call; nothing is done otherwise.
    pub fn apply_to_state(&mut self, map: &mut WorldMap, weights: &mut WeightDatabase) -> bool {
        if !std::mem::take(&mut self.changed) {
            return false;
        }
        map.set_pois(self.pois());
        if let Some(downloaded) = self.weights.value() {
            weights.merge(downloaded.clone());
        }
        true
    }

    /// The built-in places and all those downloaded, each once. This compares them all, so keep
    /// the result.
    pub fn pois(&self) -> Vec<MapPoi> {
        let mut pois = builtin_map_pois();
        // Of two that are the same, the first is kept. Players keep `crowdsourced` up to date.
        for fetch in [
            &self.places,
            &self.combat,
            &self.caves,
            &self.crowdsourced,
            &self.services,
        ] {
            merge_pois(&mut pois, fetch.value().into_iter().flatten().cloned());
        }
        merge_pois(
            &mut pois,
            self.world_events().iter().flat_map(WorldEvent::pois),
        );
        pois
    }

    pub fn world_events(&self) -> &[WorldEvent] {
        self.world_events.value().map_or(&[], Vec::as_slice)
    }

    pub fn loot_pools(&self) -> &[LootPool] {
        self.loot_pools.value().map_or(&[], Vec::as_slice)
    }

    /// Why the last download of each file failed, for those that did.
    pub fn errors(&mut self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|fetch| fetch.error())
            .collect()
    }
}

fn parse_weights(text: &str) -> Result<WeightDatabase, String> {
    let mut weights = WeightDatabase::default();
    weights.merge_athena_json(text)?;
    Ok(weights)
}

#[cfg(test)]
mod tests {
    use mod_api::prelude::HttpClientHost;
    use mod_api::{Host, HttpRefusal, HttpTicket};

    use super::*;
    use crate::core::world_map::{MapLayer, Viewport};
    use crate::core::wynntils_cdn::samples;

    #[derive(Default)]
    struct FakeHost {
        requests: Vec<(String, u64)>,
        refusal: Option<HttpRefusal>,
    }

    impl Host for FakeHost {}
    mod_api::impl_host_areas!(FakeHost);
    impl ClientHost for FakeHost {}
    mod_api::impl_client_host_areas!(FakeHost, except(http));

    impl HttpClientHost for FakeHost {
        fn http_get_with_limit(
            &mut self,
            url: &str,
            token: u64,
            max_body_kib: u32,
        ) -> Result<HttpTicket, HttpRefusal> {
            assert!(max_body_kib <= 8192);
            self.requests.push((url.to_owned(), token));
            self.refusal.map_or(Ok(HttpTicket(token)), Err)
        }
    }

    /// An API with a directory of its test's own, deleted with it.
    struct Fixture {
        api: WynntilsApi,
        host: FakeHost,
        dir: PathBuf,
        now: Moment,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let name = format!("wynntils_horizon_cdn_{name}_{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&dir);
            Self {
                api: WynntilsApi::with_dir(&dir),
                host: FakeHost::default(),
                dir,
                now: Moment::now(),
            }
        }

        fn pass(&mut self, time: Duration) {
            self.now.wall += time;
            self.now.instant += time;
        }

        /// Ticks until nothing more is asked for, and returns how much was.
        fn run(&mut self, answer: impl Fn(&str) -> HttpOutcome) -> usize {
            let first = self.host.requests.len();
            loop {
                let before = self.host.requests.len();
                self.api.update(&mut self.host, self.now);
                let Some((url, token)) = self.host.requests.get(before) else {
                    return before - first;
                };
                assert!(self.api.finish(*token, &answer(url), self.now));
            }
        }
    }

    fn response(status: u16, body: &str) -> HttpOutcome {
        HttpOutcome::Response {
            status,
            body: body.into(),
        }
    }

    fn served(url: &str) -> HttpOutcome {
        let body = match url.rsplit('/').next().unwrap() {
            "places.json" => samples::PLACES,
            "combat_mapfeatures.json" => samples::COMBAT,
            "caves.json" => samples::CAVES,
            "services_crowdsourced.json" => samples::CROWDSOURCED,
            "services.json" => samples::SERVICES,
            "itemWeights" => samples::WEIGHTS,
            "worldEvents" => samples::WORLD_EVENTS,
            "lootPools" => samples::LOOT_POOLS,
            _ => panic!("{url}"),
        };
        response(200, body)
    }

    fn map() -> WorldMap {
        WorldMap::new(Viewport {
            width: 640.0,
            height: 360.0,
        })
    }

    #[test]
    fn everything_is_downloaded_once_and_applied() {
        let mut fixture = Fixture::new("download");
        assert_eq!(fixture.run(served), 8);
        assert_eq!(fixture.run(served), 0);
        assert!(fixture.api.errors().is_empty());

        let (mut map, mut weights) = (map(), WeightDatabase::default());
        let builtin = map.pois().len();
        assert!(fixture.api.apply_to_state(&mut map, &mut weights));
        assert!(!fixture.api.apply_to_state(&mut map, &mut weights));
        assert_eq!(weights.len(), 4);
        let count = |layer| map.pois().iter().filter(|poi| poi.layer == layer).count();
        // Ragni, the cave and one of the stations are in two files each.
        assert_eq!(count(MapLayer::Cities), builtin + 1);
        assert_eq!(count(MapLayer::Caves), 1);
        assert_eq!(count(MapLayer::Professions), 3);
        assert_eq!(count(MapLayer::WorldEvents), 3);
        assert_eq!(fixture.api.world_events().len(), 2);
        assert_eq!(fixture.api.loot_pools().len(), 2);
    }

    #[test]
    fn requests_go_one_at_a_time() {
        let mut fixture = Fixture::new("one");
        for _ in 0..3 {
            fixture.api.update(&mut fixture.host, fixture.now);
        }
        assert_eq!(fixture.host.requests.len(), 1);
        // The world closed, and its answer with it.
        fixture.pass(ANSWER_TIMEOUT);
        fixture.api.update(&mut fixture.host, fixture.now);
        assert_eq!(fixture.host.requests.len(), 2);
    }

    #[test]
    fn copies_on_disk_serve_until_they_are_old() {
        let mut fixture = Fixture::new("disk");
        fixture.run(served);
        // The files are dated a little later than the fixture's clock.
        fixture.pass(Duration::from_secs(5));
        fixture.api = WynntilsApi::with_dir(&fixture.dir);
        assert_eq!(fixture.run(served), 0);
        assert_eq!(fixture.api.loot_pools().len(), 2);
        assert!(fixture.api.changed);

        fixture.pass(WORLD_EVENTS.ttl);
        assert_eq!(fixture.run(served), 1);
        fixture.pass(DAY);
        assert_eq!(fixture.run(served), 8);
        fixture.api.sync();
        assert_eq!(fixture.run(served), 8);
    }

    #[test]
    fn the_same_file_again_is_nothing_new() {
        let mut fixture = Fixture::new("same");
        fixture.run(served);
        fixture.api.changed = false;
        fixture.api.sync();
        fixture.run(served);
        assert!(!fixture.api.changed);
    }

    #[test]
    fn failures_keep_the_old_data_and_are_retried_less_and_less() {
        let mut fixture = Fixture::new("failures");
        fixture.run(served);
        let pois = fixture.api.pois();
        fixture.pass(DAY);
        for (failure, wait) in [
            (response(503, ""), FIRST_RETRY),
            (HttpOutcome::Failed(HttpFailure::Timeout), FIRST_RETRY * 2),
            (response(200, "<html>"), FIRST_RETRY * 4),
            (response(200, "[]"), FIRST_RETRY * 8),
        ] {
            assert_eq!(fixture.run(|_| failure.clone()), 8);
            assert_eq!(fixture.api.errors().len(), 8);
            fixture.pass(wait - Duration::from_millis(1));
            assert_eq!(fixture.run(served), 0);
            fixture.pass(Duration::from_millis(1));
        }
        assert_eq!(fixture.api.pois(), pois);
        // Nor is the copy on disk harmed.
        let mut reopened = WynntilsApi::with_dir(&fixture.dir);
        for fetch in reopened.all() {
            assert!(fetch.load_cached());
        }
        assert_eq!(fixture.run(served), 8);
        assert!(fixture.api.errors().is_empty());
    }

    #[test]
    fn a_file_too_large_is_left_alone_for_a_day() {
        let mut fixture = Fixture::new("large");
        let too_large = |_: &str| HttpOutcome::Failed(HttpFailure::TooLarge);
        assert_eq!(fixture.run(too_large), 8);
        fixture.pass(DAY - Duration::from_secs(1));
        assert_eq!(fixture.run(too_large), 0);
    }

    #[test]
    fn without_a_connection_the_built_in_data_stays() {
        let mut fixture = Fixture::new("offline");
        fixture.host.refusal = Some(HttpRefusal::NotPermitted);
        for _ in 0..10 {
            fixture.api.update(&mut fixture.host, fixture.now);
        }
        // Each is refused once, then waits.
        assert_eq!(fixture.host.requests.len(), 8);
        let (mut map, mut weights) = (map(), WeightDatabase::default());
        assert!(!fixture.api.apply_to_state(&mut map, &mut weights));
        assert_eq!(fixture.api.pois(), map.pois());
        assert!(!weights.profiles_for("Warp").is_empty());
        assert!(!fixture.dir.exists());
    }

    #[test]
    fn answers_to_other_requests_are_ignored() {
        let mut fixture = Fixture::new("others");
        for token in [0, MAPS.token, crate::features::api_sync::API_DB_TOKEN] {
            let answer = response(200, samples::PLACES);
            assert!(!fixture.api.finish(token, &answer, fixture.now));
        }
        assert!(!fixture.api.changed);
    }

    #[test]
    fn every_file_has_its_own_token_and_name() {
        let all = [
            &MAPS,
            &PLACES,
            &COMBAT,
            &CAVES,
            &CROWDSOURCED,
            &SERVICES,
            &WEIGHTS,
            &WORLD_EVENTS,
            &LOOT_POOLS,
        ];
        for (index, endpoint) in all.iter().enumerate() {
            for other in &all[..index] {
                assert_ne!(endpoint.token, other.token);
                assert_ne!(endpoint.file, other.file);
            }
        }
    }
}
