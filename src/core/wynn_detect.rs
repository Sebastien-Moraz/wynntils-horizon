//! Tells Wynncraft's servers from others by the address the player joined.

const DOMAINS: [&str; 3] = ["wynncraft.com", "wynncraft.net", "wynncraft.org"];

/// The host part of a server address: lower case, without its port or trailing dot.
pub fn normalize_host(address: &str) -> String {
    let address = address.trim();
    let host = match address.rsplit_once(':') {
        // More than one colon is a bare IPv6 address, not a port.
        Some((host, _)) if !host.contains(':') => host,
        _ => address,
    };
    host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase()
}

/// Whether `address` is one of Wynncraft's domains or a subdomain of one.
pub fn is_wynncraft(address: &str) -> bool {
    let host = normalize_host(address);
    DOMAINS.iter().any(|domain| {
        host.strip_suffix(domain)
            .is_some_and(|sub| sub.is_empty() || (sub.len() > 1 && sub.ends_with('.')))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_wynncraft_addresses() {
        for address in [
            "play.wynncraft.com",
            "wynncraft.com",
            "PLAY.WynnCraft.COM:25565",
            "eu.wynncraft.net.",
            "lobby.beta.wynncraft.org.:25565",
            " media.wynncraft.com ",
        ] {
            assert!(is_wynncraft(address), "{address}");
        }
    }

    #[test]
    fn refuses_other_addresses() {
        for address in [
            "",
            ":25565",
            ".wynncraft.com",
            "notwynncraft.com",
            "play.wynncraft.com.evil.net",
            "wynncraft.co",
            "127.0.0.1:25565",
            "[::1]:25565",
            "::1",
        ] {
            assert!(!is_wynncraft(address), "{address}");
        }
    }
}
