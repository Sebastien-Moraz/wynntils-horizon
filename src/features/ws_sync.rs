//! An optional companion server that party and guild members share their position and health
//! through, over a WebSocket.
//!
//! Off by default: nothing is opened or sent until the player calls for [`WsSync::connect`] with a
//! server of their choice, and a lost connection is never reopened on its own. The host refuses
//! the connection unless `horizon-mod.toml` has `websocket = true` under `[native]`, and only
//! reaches public addresses.
//!
//! Each message is one JSON object, the same both ways:
//! `{"type":"member","name":"Salted","world":"WC12","pos":[-830.5,70.0,-1580.0],"hp":4200,`
//! `"max_hp":5000,"mana":80,"max_mana":100}`. Other types are ignored. The server is not trusted:
//! what it sends is checked, bounded, and only ever displayed.
//!
//! Every `now` must come from one monotonic clock, such as the live trackers'.

use std::collections::BTreeMap;

use mod_api::{
    ClientHost, WebSocketError, WebSocketEvent, WebSocketMessage, WebSocketRefusal,
    WebSocketTicket, WebsocketEventEvent,
};

use crate::core::json::{self, JsonValue};

/// Given back with this module's events.
pub const WS_TOKEN: u64 = 0x5759_4E4E_5753_0001;
/// The least time between two status messages.
const BROADCAST_INTERVAL_MS: u64 = 2_000;
/// Peers not heard of for longer than this are dropped.
const PEER_TTL_SECS: u64 = 30;
/// Far more than a guild has online; keeps a bad server from filling the memory.
const MAX_PEERS: usize = 256;
/// A member's message is under 300 bytes.
const MAX_MESSAGE_BYTES: usize = 4096;
/// The longest name Minecraft allows.
const MAX_NAME: usize = 16;
const MAX_WORLD: usize = 16;
/// Minecraft's world border.
const MAX_COORDINATE: f64 = 30_000_000.0;
const MAX_REASON: usize = 80;
const MEMBER_TYPE: &str = "member";

/// What a party or guild member shares.
#[derive(Clone, Debug, PartialEq)]
pub struct PeerMember {
    pub name: String,
    /// The Wynncraft world, such as `WC12`; empty if unknown.
    pub world: String,
    pub pos: [f64; 3],
    pub hp: u32,
    pub max_hp: u32,
    pub mana: u32,
    pub max_mana: u32,
    /// When the message arrived, on this client's clock. Not sent, as clocks differ.
    pub last_seen_secs: u64,
}

impl PeerMember {
    /// The message to send, or `None` if a field is out of the bounds receivers check.
    pub fn encode(&self) -> Option<String> {
        if !self.is_valid() {
            return None;
        }
        // Valid names and worlds have nothing to escape.
        let [x, y, z] = self.pos;
        Some(format!(
            "{{\"type\":\"{MEMBER_TYPE}\",\"name\":\"{}\",\"world\":\"{}\",\
             \"pos\":[{x:.1},{y:.1},{z:.1}],\"hp\":{},\"max_hp\":{},\"mana\":{},\"max_mana\":{}}}",
            self.name, self.world, self.hp, self.max_hp, self.mana, self.max_mana,
        ))
    }

    /// Reads a message that arrived at `now_secs`. `Ok(None)` if it is of another type.
    pub fn decode(text: &str, now_secs: u64) -> Result<Option<Self>, String> {
        if text.len() > MAX_MESSAGE_BYTES {
            return Err("message too long".to_owned());
        }
        let value = json::parse(text)?;
        if string(&value, "type")? != MEMBER_TYPE {
            return Ok(None);
        }
        let member = Self {
            name: string(&value, "name")?.to_owned(),
            world: string(&value, "world")?.to_owned(),
            pos: position(&value).ok_or("bad 'pos'")?,
            hp: count(&value, "hp")?,
            max_hp: count(&value, "max_hp")?,
            mana: count(&value, "mana")?,
            max_mana: count(&value, "max_mana")?,
            last_seen_secs: now_secs,
        };
        if !member.is_valid() {
            return Err("member out of bounds".to_owned());
        }
        Ok(Some(member))
    }

    fn is_valid(&self) -> bool {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        (1..=MAX_NAME).contains(&self.name.len())
            && self.name.chars().all(is_name)
            && self.world.len() <= MAX_WORLD
            && self.world.chars().all(|c| is_name(c) || c == '-')
            // Also refuses NaN.
            && self.pos.iter().all(|axis| axis.abs() <= MAX_COORDINATE)
    }

    fn is_stale(&self, now_secs: u64) -> bool {
        now_secs.saturating_sub(self.last_seen_secs) > PEER_TTL_SECS
    }
}

fn string<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    let text = value.get(key).and_then(JsonValue::as_str);
    text.ok_or_else(|| format!("bad '{key}'"))
}

fn count(value: &JsonValue, key: &str) -> Result<u32, String> {
    let number = value.get(key).and_then(JsonValue::as_i64);
    number
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| format!("bad '{key}'"))
}

fn position(value: &JsonValue) -> Option<[f64; 3]> {
    let [x, y, z] = value.get("pos")?.as_array()? else {
        return None;
    };
    Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
}

/// Checks that `url` is one the host can open: `ws://` or `wss://`, a host, and no user name or
/// password. Returns it trimmed.
pub fn validate_url(url: &str) -> Result<&str, String> {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("ws") || scheme.eq_ignore_ascii_case("wss") =>
        {
            rest
        }
        _ => return Err("The address must start with ws:// or wss://".to_owned()),
    };
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("The address can't contain spaces".to_owned());
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err("The address can't contain a user name or password".to_owned());
    }
    // An IPv6 address has colons of its own, inside brackets.
    let (host, port) = match authority.rfind(':') {
        Some(colon) if !authority[colon..].contains(']') => {
            (&authority[..colon], Some(&authority[colon + 1..]))
        }
        _ => (authority, None),
    };
    if host.is_empty() {
        return Err("The address has no host".to_owned());
    }
    let bad_port = |port: &str| {
        !port.bytes().all(|b| b.is_ascii_digit()) || !port.parse::<u16>().is_ok_and(|p| p > 0)
    };
    if port.is_some_and(bad_port) {
        return Err("The address has a bad port".to_owned());
    }
    Ok(url)
}

/// The address without its query, which may hold a key that shouldn't show on screen.
fn public_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

/// Text of the server's made safe to show: one short line, without formatting codes.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && *c != '§')
        .take(MAX_REASON)
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Link {
    #[default]
    Off,
    Connecting(WebSocketTicket),
    Open(WebSocketTicket),
}

/// The connection to the companion server and the members it told of.
#[derive(Debug, Default)]
pub struct WsSync {
    link: Link,
    /// The last address asked for.
    url: String,
    /// Why the last connection ended, if the player didn't end it.
    last_error: Option<String>,
    /// By lowercase name.
    peers: BTreeMap<String, PeerMember>,
    /// The player's own name in lowercase, known once a status was sent.
    own_name: Option<String>,
    /// Kept across connections, so that reconnecting doesn't get around the limit.
    last_broadcast_ms: Option<u64>,
}

impl WsSync {
    /// Opens a connection to `url`, in place of the current one. Only call it when the player asks
    /// to. Whether it worked is told later through [`handle_event`](Self::handle_event).
    pub fn connect(&mut self, host: &mut dyn ClientHost, url: &str) -> Result<(), String> {
        let url = validate_url(url)?;
        self.disconnect(host);
        self.url = url.to_owned();
        match host.websocket_open(url, WS_TOKEN) {
            Ok(ticket) => {
                self.link = Link::Connecting(ticket);
                Ok(())
            }
            Err(refusal) => {
                let error = refusal_text(refusal);
                self.last_error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Closes the connection and forgets the peers. Returns whether there was one.
    pub fn disconnect(&mut self, host: &mut dyn ClientHost) -> bool {
        let ticket = self.ticket();
        if let Some(ticket) = ticket {
            // Fails only if the connection has already ended.
            let _ = host.websocket_close(ticket);
        }
        self.reset(None);
        ticket.is_some()
    }

    pub fn is_open(&self) -> bool {
        matches!(self.link, Link::Open(_))
    }

    /// Takes a `websocket_event` and returns what to tell the player, if anything. Events of
    /// connections given up since are ignored.
    pub fn handle_event(
        &mut self,
        event: &WebsocketEventEvent<'_>,
        now_secs: u64,
    ) -> Option<String> {
        if event.token != WS_TOKEN || self.ticket() != Some(event.ticket) {
            return None;
        }
        match event.event {
            WebSocketEvent::Open => Some(self.on_open(event.ticket)),
            WebSocketEvent::Text { text } => {
                self.on_message(text, now_secs);
                None
            }
            WebSocketEvent::Closed { code, reason } => Some(self.on_close(*code, reason)),
            WebSocketEvent::Failed => Some(self.on_error()),
            // Binary messages aren't part of the protocol.
            _ => None,
        }
    }

    fn on_open(&mut self, ticket: WebSocketTicket) -> String {
        self.link = Link::Open(ticket);
        format!("Companion sync connected to {}", public_url(&self.url))
    }

    /// Ignores messages that can't be read.
    fn on_message(&mut self, text: &str, now_secs: u64) {
        self.evict_stale(now_secs);
        let Ok(Some(member)) = PeerMember::decode(text, now_secs) else {
            return;
        };
        let key = member.name.to_ascii_lowercase();
        // A server may send everyone's status back to everyone.
        if self.own_name.as_ref() == Some(&key) {
            return;
        }
        if self.peers.len() < MAX_PEERS || self.peers.contains_key(&key) {
            self.peers.insert(key, member);
        }
    }

    fn on_close(&mut self, code: u16, reason: &str) -> String {
        let reason = clean(reason);
        let error = if reason.is_empty() {
            format!("connection closed (code {code})")
        } else {
            format!("connection closed (code {code}): {reason}")
        };
        self.fail(error)
    }

    fn on_error(&mut self) -> String {
        self.fail("could not connect (only public servers can be reached)".to_owned())
    }

    /// Ends the session and returns what to tell the player.
    fn fail(&mut self, error: String) -> String {
        let message = format!("Companion sync: {error}");
        self.reset(Some(error));
        message
    }

    fn reset(&mut self, error: Option<String>) {
        self.link = Link::Off;
        self.last_error = error;
        self.peers.clear();
    }

    fn ticket(&self) -> Option<WebSocketTicket> {
        match self.link {
            Link::Off => None,
            Link::Connecting(ticket) | Link::Open(ticket) => Some(ticket),
        }
    }

    /// Whether [`broadcast`](Self::broadcast) would send now. Lets the caller skip gathering the
    /// player's status on most ticks.
    pub fn broadcast_due(&self, now_ms: u64) -> bool {
        self.is_open()
            && self
                .last_broadcast_ms
                .is_none_or(|last| now_ms.saturating_sub(last) >= BROADCAST_INTERVAL_MS)
    }

    /// Sends the player's status if connected, at most once every 2 seconds, and returns whether
    /// it was sent. Safe to call every tick.
    pub fn broadcast(&mut self, host: &mut dyn ClientHost, own: &PeerMember, now_ms: u64) -> bool {
        self.evict_stale(now_ms / 1000);
        let Link::Open(ticket) = self.link else {
            return false;
        };
        if !self.broadcast_due(now_ms) {
            return false;
        }
        let Some(text) = own.encode() else {
            return false;
        };
        let key = own.name.to_ascii_lowercase();
        self.peers.remove(&key);
        self.own_name = Some(key);
        // A failed attempt counts too, so that it isn't repeated every tick.
        self.last_broadcast_ms = Some(now_ms);
        match host.websocket_send(ticket, &WebSocketMessage::Text(text)) {
            Ok(()) => true,
            Err(WebSocketError::NotFound) => {
                // No event will tell of a connection the host doesn't know.
                self.reset(Some("connection lost".to_owned()));
                false
            }
            // `Busy` passes, and `Closed` is followed by its event.
            Err(_) => false,
        }
    }

    fn evict_stale(&mut self, now_secs: u64) {
        self.peers.retain(|_, peer| !peer.is_stale(now_secs));
    }

    /// The members heard of in the last 30 seconds, by name.
    pub fn peers(&self, now_secs: u64) -> Vec<&PeerMember> {
        self.peers
            .values()
            .filter(|peer| !peer.is_stale(now_secs))
            .collect()
    }

    /// The [`peers`](Self::peers) of the player's own `world`. Those whose world isn't known are
    /// left out: their position would mislead.
    pub fn peers_in(&self, world: Option<&str>, now_secs: u64) -> Vec<&PeerMember> {
        let mut peers = self.peers(now_secs);
        peers.retain(|peer| world.is_some_and(|world| world.eq_ignore_ascii_case(&peer.world)));
        peers
    }

    /// The lines of `/wynn ws status`.
    pub fn format_status(&self, now_secs: u64) -> Vec<String> {
        let url = public_url(&self.url);
        let mut lines = vec![match self.link {
            Link::Off => "Companion sync: off (/wynn ws connect <url>)".to_owned(),
            Link::Connecting(_) => format!("Companion sync: connecting to {url}"),
            Link::Open(_) => format!("Companion sync: connected to {url}"),
        }];
        if let Some(error) = &self.last_error {
            lines.push(format!("Last error: {error}"));
        }
        if self.is_open() {
            let peers = self.peers(now_secs);
            lines.push(format!("Members: {}", peers.len()));
            lines.extend(peers.into_iter().map(|peer| {
                let [x, y, z] = peer.pos;
                let world = if peer.world.is_empty() {
                    "?"
                } else {
                    &peer.world
                };
                format!(
                    "  {} [{world}] {x:.0}, {y:.0}, {z:.0} - HP {}/{} - Mana {}/{} - {}s ago",
                    peer.name,
                    peer.hp,
                    peer.max_hp,
                    peer.mana,
                    peer.max_mana,
                    now_secs.saturating_sub(peer.last_seen_secs),
                )
            }));
        }
        lines
    }
}

fn refusal_text(refusal: WebSocketRefusal) -> String {
    match refusal {
        WebSocketRefusal::NotPermitted => {
            "WebSockets aren't enabled in this build of the mod".to_owned()
        }
        WebSocketRefusal::InvalidUrl => "The game refused the address".to_owned(),
        WebSocketRefusal::TooMany => "Too many connections are open".to_owned(),
        other => format!("The game refused the connection: {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use mod_api::Host;
    use mod_api::prelude::WebsocketClientHost;

    use super::*;

    const URL: &str = "wss://sync.example.org/guild?key=secret";

    /// Hands out tickets from 1, and keeps what was asked of it.
    #[derive(Default)]
    struct FakeHost {
        opened: Vec<(String, u64)>,
        sent: Vec<(u64, String)>,
        closed: Vec<u64>,
        refusal: Option<WebSocketRefusal>,
        send_error: Option<WebSocketError>,
    }

    impl Host for FakeHost {}
    mod_api::impl_host_areas!(FakeHost);
    impl ClientHost for FakeHost {}
    mod_api::impl_client_host_areas!(FakeHost, except(websocket));

    impl WebsocketClientHost for FakeHost {
        fn websocket_open(
            &mut self,
            url: &str,
            token: u64,
        ) -> Result<WebSocketTicket, WebSocketRefusal> {
            if let Some(refusal) = self.refusal {
                return Err(refusal);
            }
            self.opened.push((url.to_owned(), token));
            Ok(WebSocketTicket(self.opened.len() as u64))
        }

        fn websocket_send(
            &mut self,
            socket: WebSocketTicket,
            message: &WebSocketMessage,
        ) -> Result<(), WebSocketError> {
            let WebSocketMessage::Text(text) = message else {
                panic!("{message:?}");
            };
            self.sent.push((socket.0, text.clone()));
            self.send_error.map_or(Ok(()), Err)
        }

        fn websocket_close(&mut self, socket: WebSocketTicket) -> Result<(), WebSocketError> {
            self.closed.push(socket.0);
            Ok(())
        }
    }

    fn member(name: &str) -> PeerMember {
        PeerMember {
            name: name.to_owned(),
            world: "WC12".to_owned(),
            pos: [-830.5, 70.0, -1580.25],
            hp: 4200,
            max_hp: 5000,
            mana: 80,
            max_mana: 100,
            last_seen_secs: 0,
        }
    }

    fn send(sync: &mut WsSync, ticket: u64, event: &WebSocketEvent, now: u64) -> Option<String> {
        let event = WebsocketEventEvent {
            owner: "wynntils_horizon",
            ticket: WebSocketTicket(ticket),
            token: WS_TOKEN,
            event,
        };
        sync.handle_event(&event, now)
    }

    fn hear(sync: &mut WsSync, name: &str, now: u64) {
        let text = member(name).encode().unwrap();
        assert_eq!(send(sync, 1, &WebSocketEvent::Text { text }, now), None);
    }

    fn names(sync: &WsSync, now: u64) -> Vec<&str> {
        sync.peers(now).iter().map(|p| p.name.as_str()).collect()
    }

    fn connected() -> (WsSync, FakeHost) {
        let (mut sync, mut host) = (WsSync::default(), FakeHost::default());
        sync.connect(&mut host, URL).unwrap();
        send(&mut sync, 1, &WebSocketEvent::Open, 0).unwrap();
        (sync, host)
    }

    #[test]
    fn valid_urls_are_accepted() {
        for url in [
            "ws://example.org",
            "wss://example.org:8443/party?id=1",
            "WSS://example.org/a@b:c",
            "wss://[2001:db8::1]",
            "wss://[2001:db8::1]:443/",
        ] {
            assert_eq!(validate_url(url), Ok(url));
        }
        assert_eq!(validate_url(" ws://a.b "), Ok("ws://a.b"));
    }

    #[test]
    fn bad_urls_are_refused() {
        for url in [
            "",
            "example.org",
            "http://example.org",
            "https://example.org",
            "ws:/example.org",
            "wsss://example.org",
            "ws://",
            "wss:///path",
            "wss://:443",
            "wss://user:pw@example.org",
            "wss://exa mple.org",
            "wss://a\nb",
            "wss://example.org:",
            "wss://example.org:0",
            "wss://example.org:+80",
            "wss://example.org:65536",
        ] {
            assert!(validate_url(url).is_err(), "{url:?}");
        }
    }

    #[test]
    fn members_survive_the_wire() {
        let text = member("Salted_1").encode().unwrap();
        let read = PeerMember::decode(&text, 42).unwrap().unwrap();
        let expected = PeerMember {
            // Positions are sent to a tenth of a block.
            pos: [-830.5, 70.0, read.pos[2]],
            last_seen_secs: 42,
            ..member("Salted_1")
        };
        assert_eq!(read, expected);
        assert!((read.pos[2] + 1580.25).abs() <= 0.06);
    }

    #[test]
    fn members_that_receivers_would_refuse_are_not_encoded() {
        let mut bad = member("Salted");
        bad.pos[1] = f64::NAN;
        assert_eq!(bad.encode(), None);
        assert_eq!(member("").encode(), None);
        assert_eq!(member("a\"b").encode(), None);
        let world = "WC\"1".to_owned();
        let bad = PeerMember {
            world,
            ..member("Salted")
        };
        assert_eq!(bad.encode(), None);
    }

    #[test]
    fn bad_messages_are_refused() {
        let good = member("Salted").encode().unwrap();
        for (from, to) in [
            ("Salted", "§cSalted"),
            ("Salted", "SeventeenLetters_"),
            ("\"WC12\"", "12"),
            ("[-830.5,", "["),
            ("-830.5", "1e300"),
            ("4200", "-1"),
            ("4200", "1.5"),
            ("5000", "4294967296"),
            ("\"mana\"", "\"other\""),
            ("}", ""),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good);
            assert!(PeerMember::decode(&bad, 0).is_err(), "{bad}");
        }
        let long = good + &" ".repeat(MAX_MESSAGE_BYTES);
        assert!(PeerMember::decode(&long, 0).is_err());
        assert_eq!(PeerMember::decode(r#"{"type":"hello"}"#, 0), Ok(None));
    }

    #[test]
    fn nothing_happens_until_the_player_connects() {
        let (mut sync, mut host) = (WsSync::default(), FakeHost::default());
        assert!(!sync.broadcast(&mut host, &member("Me"), 10_000));
        assert!(!sync.disconnect(&mut host));
        assert!(host.opened.is_empty() && host.sent.is_empty() && host.closed.is_empty());
        assert!(sync.format_status(0)[0].contains("off"));

        assert!(sync.connect(&mut host, "http://example.org").is_err());
        assert!(host.opened.is_empty());
    }

    #[test]
    fn nothing_is_sent_before_the_handshake() {
        let (mut sync, mut host) = (WsSync::default(), FakeHost::default());
        sync.connect(&mut host, URL).unwrap();
        assert_eq!(host.opened, [(URL.to_owned(), WS_TOKEN)]);
        assert!(!sync.broadcast(&mut host, &member("Me"), 0));
        let told = send(&mut sync, 1, &WebSocketEvent::Open, 0).unwrap();
        assert!(!told.contains("secret"), "{told}");
        assert!(sync.broadcast(&mut host, &member("Me"), 0));
        assert_eq!(host.sent, [(1, member("Me").encode().unwrap())]);
    }

    #[test]
    fn refused_connections_are_reported() {
        let mut sync = WsSync::default();
        let mut host = FakeHost {
            refusal: Some(WebSocketRefusal::NotPermitted),
            ..FakeHost::default()
        };
        let error = sync.connect(&mut host, URL).unwrap_err();
        assert!(error.contains("aren't enabled"), "{error}");
        assert_eq!(sync.format_status(0)[1], format!("Last error: {error}"));
    }

    #[test]
    fn broadcasts_are_two_seconds_apart() {
        let (mut sync, mut host) = connected();
        let sent: Vec<u64> = (500..7_000)
            .step_by(50)
            .filter(|&now| sync.broadcast(&mut host, &member("Me"), now))
            .collect();
        assert_eq!(sent, [500, 2_500, 4_500, 6_500]);

        // Neither a new connection nor a failure gets around it.
        sync.connect(&mut host, URL).unwrap();
        send(&mut sync, 2, &WebSocketEvent::Open, 6).unwrap();
        assert!(!sync.broadcast(&mut host, &member("Me"), 7_000));
        host.send_error = Some(WebSocketError::Busy);
        assert!(!sync.broadcast(&mut host, &member("Me"), 8_500));
        host.send_error = None;
        assert!(!sync.broadcast(&mut host, &member("Me"), 8_550));
        assert!(sync.broadcast(&mut host, &member("Me"), 10_500));
    }

    #[test]
    fn a_connection_unknown_to_the_host_is_given_up() {
        let (mut sync, mut host) = connected();
        host.send_error = Some(WebSocketError::NotFound);
        assert!(!sync.broadcast(&mut host, &member("Me"), 0));
        assert!(!sync.is_open());
    }

    #[test]
    fn stale_peers_are_dropped() {
        let (mut sync, mut host) = connected();
        hear(&mut sync, "Bob", 100);
        hear(&mut sync, "alice", 110);
        assert_eq!(names(&sync, 130), ["alice", "Bob"]);
        assert_eq!(names(&sync, 131), ["alice"]);
        // Reading leaves them; the next broadcast tick or message removes them.
        assert_eq!(sync.peers.len(), 2);
        sync.broadcast(&mut host, &member("Me"), 131_000);
        assert_eq!(sync.peers.len(), 1);
        hear(&mut sync, "Carol", 141);
        assert_eq!(sync.peers.len(), 1);
        assert_eq!(names(&sync, 141), ["Carol"]);
    }

    #[test]
    fn a_new_message_replaces_the_peer() {
        let (mut sync, _) = connected();
        hear(&mut sync, "Bob", 100);
        hear(&mut sync, "bob", 120);
        assert_eq!(names(&sync, 150), ["bob"]);
    }

    #[test]
    fn the_player_is_not_a_peer() {
        let (mut sync, mut host) = connected();
        hear(&mut sync, "Me", 0);
        sync.broadcast(&mut host, &member("Me"), 0);
        assert!(names(&sync, 0).is_empty());
        hear(&mut sync, "me", 1);
        assert!(names(&sync, 1).is_empty());
    }

    #[test]
    fn the_number_of_peers_is_limited() {
        let (mut sync, _) = connected();
        for index in 0..MAX_PEERS + 10 {
            hear(&mut sync, &format!("p{index}"), 0);
        }
        assert_eq!(sync.peers(0).len(), MAX_PEERS);
        // Those already known are still updated.
        hear(&mut sync, "p0", 20);
        assert_eq!(names(&sync, 40), ["p0"]);
    }

    #[test]
    fn unreadable_messages_change_nothing() {
        let (mut sync, _) = connected();
        for event in [
            WebSocketEvent::Text {
                text: "{".to_owned(),
            },
            WebSocketEvent::Binary { data: vec![1, 2] },
        ] {
            assert_eq!(send(&mut sync, 1, &event, 0), None);
        }
        assert!(sync.is_open() && sync.peers(0).is_empty());
    }

    #[test]
    fn a_closed_connection_is_reported_and_not_reopened() {
        let (mut sync, mut host) = connected();
        hear(&mut sync, "Bob", 0);
        let closed = WebSocketEvent::Closed {
            code: 1008,
            reason: "§cbad\nkey".to_owned(),
        };
        let told = send(&mut sync, 1, &closed, 0).unwrap();
        assert_eq!(
            told,
            "Companion sync: connection closed (code 1008): cbadkey"
        );
        assert!(sync.peers(0).is_empty());
        assert!(!sync.broadcast(&mut host, &member("Me"), 60_000));
        assert_eq!(host.opened.len(), 1);

        sync.connect(&mut host, URL).unwrap();
        assert!(send(&mut sync, 2, &WebSocketEvent::Failed, 0).is_some());
        assert_eq!(sync.link, Link::Off);
    }

    #[test]
    fn events_of_other_connections_are_ignored() {
        let (mut sync, mut host) = connected();
        sync.connect(&mut host, URL).unwrap();
        assert_eq!(host.closed, [1]);
        let closed = WebSocketEvent::Closed {
            code: 1000,
            reason: String::new(),
        };
        assert_eq!(send(&mut sync, 1, &closed, 0), None);
        assert_eq!(sync.link, Link::Connecting(WebSocketTicket(2)));

        assert!(sync.disconnect(&mut host));
        assert_eq!(host.closed, [1, 2]);
        assert_eq!(send(&mut sync, 2, &closed, 0), None);
        assert_eq!(sync.last_error, None);
    }

    #[test]
    fn status_lists_the_peers_and_hides_the_key() {
        let (mut sync, _) = connected();
        hear(&mut sync, "Bob", 10);
        assert_eq!(
            sync.format_status(15),
            [
                "Companion sync: connected to wss://sync.example.org/guild",
                "Members: 1",
                "  Bob [WC12] -830, 70, -1580 - HP 4200/5000 - Mana 80/100 - 5s ago",
            ]
        );
    }
}
