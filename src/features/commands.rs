//! `/wynn`, run on the client: nothing is sent to the server.

use mod_api::Command;

use crate::core::state::WynnState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WynnCommand {
    Status,
    ToggleHud,
    Demo(bool),
    Dump,
}

/// Each usage and what it runs.
const USAGES: [(&str, WynnCommand); 5] = [
    ("wynn status", WynnCommand::Status),
    ("wynn hud toggle", WynnCommand::ToggleHud),
    ("wynn demo on", WynnCommand::Demo(true)),
    ("wynn demo off", WynnCommand::Demo(false)),
    ("wynn dump", WynnCommand::Dump),
];

pub fn register(commands: &mut Vec<Command>) {
    commands.extend(USAGES.iter().map(|(usage, _)| Command::new(usage)));
}

impl WynnCommand {
    /// The command a parsed literal path names; None when it isn't one of ours.
    pub fn from_literals(literals: &[String]) -> Option<Self> {
        USAGES
            .iter()
            .find(|(usage, _)| usage.split(' ').eq(literals.iter().map(String::as_str)))
            .map(|(_, command)| *command)
    }

    /// Runs it and returns the lines to answer with.
    pub fn run(self, state: &mut WynnState) -> Vec<String> {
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
            Self::Dump => Vec::new(),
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
        let parse = |line| WynnCommand::from_literals(&literals(line));
        assert_eq!(parse("wynn status"), Some(WynnCommand::Status));
        assert_eq!(parse("wynn hud toggle"), Some(WynnCommand::ToggleHud));
        assert_eq!(parse("wynn demo off"), Some(WynnCommand::Demo(false)));
        assert_eq!(parse("wynn dump"), Some(WynnCommand::Dump));
        assert_eq!(parse("wynn"), None);
        assert_eq!(parse("wynn demo"), None);
        assert_eq!(parse("time set day"), None);
    }

    #[test]
    fn commands_change_the_state() {
        let mut state = WynnState::default();
        WynnCommand::Demo(true).run(&mut state);
        assert!(state.hud().is_some());
        assert_eq!(WynnCommand::ToggleHud.run(&mut state), ["HUD off"]);
        assert!(state.hud().is_none());
    }
}
