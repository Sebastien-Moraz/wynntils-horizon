//! `/wynn`, run on the client: nothing is sent to the server.

use mod_api::{Command, CommandArgumentValue, CommandInvocation};

use crate::core::state::WynnState;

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
    Spells(bool),
    WpList,
    WpAdd(String),
    WpRemove(String),
    WpPois(bool),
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
    "wynn spells on",
    "wynn spells off",
    "wynn wp list",
    "wynn wp add <name:word>",
    "wynn wp remove <name:word>",
    "wynn wp pois on",
    "wynn wp pois off",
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
            ["wynn", "spells", "on"] => Some(Self::Spells(true)),
            ["wynn", "spells", "off"] => Some(Self::Spells(false)),
            ["wynn", "wp", "list"] => Some(Self::WpList),
            ["wynn", "wp", "add"] => arg.map(|name| Self::WpAdd(name.to_owned())),
            ["wynn", "wp", "remove"] => arg.map(|name| Self::WpRemove(name.to_owned())),
            ["wynn", "wp", "pois", "on"] => Some(Self::WpPois(true)),
            ["wynn", "wp", "pois", "off"] => Some(Self::WpPois(false)),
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
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
