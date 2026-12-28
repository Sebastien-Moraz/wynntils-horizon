//! Waypoints and points of interest: the player's own, the tracked quest's, the last death's,
//! and Wynncraft's major cities.

/// Where a waypoint comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaypointKind {
    /// Added by the player.
    #[default]
    Custom,
    /// The tracked quest's objective.
    Quest,
    /// Where the player last died.
    Death,
    /// A built-in place, such as a city.
    Poi,
}

impl WaypointKind {
    /// The kind's name in the configuration file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Quest => "quest",
            Self::Death => "death",
            Self::Poi => "poi",
        }
    }

    /// The kind with the given [`id`](Self::id), ignoring case.
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Custom, Self::Quest, Self::Death, Self::Poi]
            .into_iter()
            .find(|kind| kind.id().eq_ignore_ascii_case(id))
    }

    /// The color (0xAARRGGBB) of a waypoint that sets none.
    pub fn default_color(self) -> u32 {
        match self {
            Self::Custom => 0xFF55_FFFF,
            Self::Quest => 0xFFFF_AA00,
            Self::Death => 0xFFFF_5555,
            Self::Poi => 0xFFFF_FFFF,
        }
    }
}

/// A named place in the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waypoint {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 0xAARRGGBB.
    pub color: u32,
    pub kind: WaypointKind,
    pub enabled: bool,
}

impl Waypoint {
    /// An enabled waypoint in its kind's default color.
    pub fn new(name: impl Into<String>, x: i32, y: i32, z: i32, kind: WaypointKind) -> Self {
        Self {
            name: name.into(),
            x,
            y,
            z,
            color: kind.default_color(),
            kind,
            enabled: true,
        }
    }

    /// The distance in blocks from a position.
    pub fn distance_to(&self, x: f64, y: f64, z: f64) -> f64 {
        self.horizontal_distance_to(x, z)
            .hypot(f64::from(self.y) - y)
    }

    /// The distance in blocks from a position, ignoring height.
    pub fn horizontal_distance_to(&self, x: f64, z: f64) -> f64 {
        (f64::from(self.x) - x).hypot(f64::from(self.z) - z)
    }

    /// A distance as shown to the player: `42m`, or `1.2km` from a kilometer up.
    pub fn format_distance(meters: f64) -> String {
        // Rounded first, so that 999.7 is `1.0km` and not `1000m`.
        let rounded = meters.round();
        if rounded < 1000.0 {
            // `max` also turns a negative zero into zero.
            format!("{}m", rounded.max(0.0) as u32)
        } else {
            format!("{:.1}km", meters / 1000.0)
        }
    }
}

/// Every waypoint the player can currently see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaypointStore {
    pub custom: Vec<Waypoint>,
    pub quest: Option<Waypoint>,
    pub death: Option<Waypoint>,
    /// Whether [`all_active`](Self::all_active) includes [`builtin_pois`].
    pub show_pois: bool,
}

impl WaypointStore {
    /// Adds a custom waypoint, in place of the one with the same name (ignoring case) if any.
    pub fn add_custom(&mut self, wp: Waypoint) {
        match self
            .custom
            .iter_mut()
            .find(|old| same_name(&old.name, &wp.name))
        {
            Some(old) => *old = wp,
            None => self.custom.push(wp),
        }
    }

    /// Removes the custom waypoint with the given name (ignoring case). `false` if there is none.
    pub fn remove_custom(&mut self, name: &str) -> bool {
        let before = self.custom.len();
        self.custom.retain(|wp| !same_name(&wp.name, name));
        self.custom.len() != before
    }

    /// Marks where the player died, in place of the previous death.
    pub fn set_death(&mut self, x: i32, y: i32, z: i32) {
        self.death = Some(Waypoint::new("Death", x, y, z, WaypointKind::Death));
    }

    /// Marks the tracked quest's objective, in place of the previous one.
    pub fn set_quest(&mut self, name: String, x: i32, y: i32, z: i32) {
        self.quest = Some(Waypoint::new(name, x, y, z, WaypointKind::Quest));
    }

    /// Forgets the tracked quest's objective.
    pub fn clear_quest(&mut self) {
        self.quest = None;
    }

    /// The enabled waypoints: custom ones, then the quest, the death and the built-in places.
    ///
    /// This clones every waypoint, so per-frame code should cache the result.
    pub fn all_active(&self) -> Vec<Waypoint> {
        let mut active: Vec<Waypoint> = self
            .custom
            .iter()
            .chain(&self.quest)
            .chain(&self.death)
            .filter(|wp| wp.enabled)
            .cloned()
            .collect();
        if self.show_pois {
            active.extend(builtin_pois());
        }
        active
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Wynncraft's major cities.
pub fn builtin_pois() -> Vec<Waypoint> {
    [
        ("Ragni", -830, 67, -1580),
        ("Detlas", 470, 67, -1580),
        ("Nemract", 95, 39, -2200),
        ("Almuj", 930, 74, -1930),
        ("Troms", -815, 95, -960),
        ("Cinfras", -440, 49, -4920),
        ("Rodoroc", 1065, 16, -5130),
        ("Corkus City", -1620, 73, -2870),
        ("Lutho", 1005, 100, -765),
    ]
    .into_iter()
    .map(|(name, x, y, z)| Waypoint::new(name, x, y, z, WaypointKind::Poi))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(name: &str, x: i32) -> Waypoint {
        Waypoint::new(name, x, 64, 0, WaypointKind::Custom)
    }

    fn names(waypoints: &[Waypoint]) -> Vec<&str> {
        waypoints.iter().map(|wp| wp.name.as_str()).collect()
    }

    #[test]
    fn kind_ids_round_trip() {
        for kind in [
            WaypointKind::Custom,
            WaypointKind::Quest,
            WaypointKind::Death,
            WaypointKind::Poi,
        ] {
            assert_eq!(WaypointKind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(WaypointKind::from_id("POI"), Some(WaypointKind::Poi));
        assert_eq!(WaypointKind::from_id("city"), None);
        assert_eq!(WaypointKind::from_id(""), None);
    }

    #[test]
    fn new_waypoints_are_enabled_in_an_opaque_color() {
        let wp = Waypoint::new("Bank", 1, 2, 3, WaypointKind::Death);
        assert!(wp.enabled);
        assert_eq!(wp.color, WaypointKind::Death.default_color());
        assert_eq!(wp.color >> 24, 0xFF);
    }

    #[test]
    fn distances() {
        let wp = Waypoint::new("A", 3, 14, -4, WaypointKind::Custom);
        assert_eq!(wp.horizontal_distance_to(0.0, 0.0), 5.0);
        assert_eq!(wp.distance_to(0.0, 14.0, 0.0), 5.0);
        assert_eq!(wp.distance_to(0.0, 2.0, 0.0), 13.0);
        assert_eq!(wp.distance_to(3.0, 14.0, -4.0), 0.0);
    }

    #[test]
    fn distances_do_not_overflow() {
        let wp = Waypoint::new("Far", i32::MIN, 0, i32::MAX, WaypointKind::Custom);
        let distance = wp.distance_to(f64::from(i32::MAX), 0.0, f64::from(i32::MIN));
        assert!(distance.is_finite() && distance > 6.0e9);
    }

    #[test]
    fn formats_distances() {
        for (meters, text) in [
            (0.0, "0m"),
            (-0.2, "0m"),
            (0.5, "1m"),
            (42.4, "42m"),
            (999.4, "999m"),
            (999.7, "1.0km"),
            (1000.0, "1.0km"),
            (1234.0, "1.2km"),
            (12_345.0, "12.3km"),
        ] {
            assert_eq!(Waypoint::format_distance(meters), text, "{meters}");
        }
    }

    #[test]
    fn add_custom_replaces_the_same_name_in_place() {
        let mut store = WaypointStore::default();
        store.add_custom(custom("Bank", 1));
        store.add_custom(custom("Élan", 2));
        store.add_custom(custom("BANK", 3));
        store.add_custom(custom("élan", 4));
        assert_eq!(names(&store.custom), ["BANK", "élan"]);
        assert_eq!(store.custom[0].x, 3);
        assert_eq!(store.custom[1].x, 4);
    }

    #[test]
    fn remove_custom_ignores_case_and_reports_misses() {
        let mut store = WaypointStore::default();
        store.add_custom(custom("Bank", 1));
        store.add_custom(custom("Mine", 2));
        assert!(!store.remove_custom("Ban"));
        assert!(store.remove_custom("bANK"));
        assert!(!store.remove_custom("bank"));
        assert_eq!(names(&store.custom), ["Mine"]);
    }

    #[test]
    fn quest_and_death_are_replaced() {
        let mut store = WaypointStore::default();
        store.set_quest("Old".to_owned(), 0, 0, 0);
        store.set_quest("King's Recruit".to_owned(), 1, 2, 3);
        store.set_death(0, 0, 0);
        store.set_death(4, 5, 6);

        assert_eq!(
            store.quest,
            Some(Waypoint::new(
                "King's Recruit",
                1,
                2,
                3,
                WaypointKind::Quest
            ))
        );
        assert_eq!(
            store.death,
            Some(Waypoint::new("Death", 4, 5, 6, WaypointKind::Death))
        );

        store.clear_quest();
        assert_eq!(store.quest, None);
        assert!(store.death.is_some());
    }

    #[test]
    fn removing_a_custom_waypoint_leaves_the_death_alone() {
        let mut store = WaypointStore::default();
        store.set_death(1, 2, 3);
        assert!(!store.remove_custom("Death"));
        assert!(store.death.is_some());
    }

    #[test]
    fn all_active_skips_disabled_waypoints() {
        let mut store = WaypointStore::default();
        assert!(store.all_active().is_empty());

        store.add_custom(custom("Bank", 1));
        store.add_custom(Waypoint {
            enabled: false,
            ..custom("Hidden", 2)
        });
        store.set_quest("Quest".to_owned(), 0, 0, 0);
        store.set_death(0, 0, 0);
        assert_eq!(names(&store.all_active()), ["Bank", "Quest", "Death"]);

        store.quest.as_mut().unwrap().enabled = false;
        store.death.as_mut().unwrap().enabled = false;
        assert_eq!(names(&store.all_active()), ["Bank"]);
    }

    #[test]
    fn all_active_includes_pois_only_when_shown() {
        let mut store = WaypointStore::default();
        store.add_custom(custom("Bank", 1));
        store.show_pois = true;
        let active = store.all_active();
        assert_eq!(active.len(), 1 + builtin_pois().len());
        assert_eq!(active[0].name, "Bank");
        assert_eq!(active[1..], builtin_pois());
    }

    #[test]
    fn builtin_pois_are_the_major_cities() {
        let pois = builtin_pois();
        assert_eq!(
            names(&pois),
            [
                "Ragni",
                "Detlas",
                "Nemract",
                "Almuj",
                "Troms",
                "Cinfras",
                "Rodoroc",
                "Corkus City",
                "Lutho",
            ]
        );
        assert!(
            pois.iter()
                .all(|wp| wp.enabled && wp.kind == WaypointKind::Poi)
        );
        assert_eq!((pois[1].x, pois[1].y, pois[1].z), (470, 67, -1580));
    }
}
