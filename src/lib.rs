//! A Wynncraft client overlay for Horizon. `core` reads the server's texts, `features` shows
//! them, and this file wires both to the game's hooks.
#![deny(unsafe_code)]

mod core;
mod features;

use std::sync::{Mutex, MutexGuard, PoisonError};

use mod_api::{
    ClientChatReceivedEvent, ClientHost, ClientTickPostEvent, CommandEvent, Flow,
    GuiLayerDrawEvent, Hooks, RegisterClientCommandsEvent, RegisterHudElementsEvent,
    RegistrationContext, Text,
};

use crate::core::state::WynnState;
use crate::features::commands::{self, WynnCommand};
use crate::features::{dump, hud, sync};

#[derive(Default)]
struct Shared {
    state: WynnState,
    ticks: u64,
    last_overlay_chat: Option<String>,
}

#[derive(Default)]
struct WynntilsMod {
    shared: Mutex<Shared>,
}

impl WynntilsMod {
    /// The state is whole between statements, so a panic elsewhere doesn't make it unusable.
    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[mod_api::horizon_mod]
impl Hooks for WynntilsMod {
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let shared = &mut *self.shared();
        sync::sync(host, &mut shared.state, shared.ticks);
        shared.ticks = shared.ticks.wrapping_add(1);
    }

    fn client_chat_received(
        &self,
        _: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        if event.overlay {
            let plain = event.message.plain();
            let mut shared = self.shared();
            if shared.state.on_wynncraft() {
                shared.state.update_action_bar(Some(&plain));
            }
            shared.last_overlay_chat = Some(plain);
        }
        Flow::Continue
    }

    fn register_hud_elements(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterHudElementsEvent<'_>,
    ) {
        event.elements.push(hud::element());
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        // The debug overlay's text is in the same corner.
        if event.layer != hud::ELEMENT || host.debug_overlay_visible() {
            return;
        }
        let view = self.shared().state.hud();
        if let Some(view) = view {
            hud::draw(event.draw, &view);
        }
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        commands::register(event.commands);
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let command = host
            .client_session()
            .client_command_invocation(event.command)
            .and_then(|invocation| WynnCommand::from_literals(&invocation.literals));
        let Some(command) = command else {
            return Flow::Continue;
        };
        let answer = match command {
            WynnCommand::Dump => {
                let shared = self.shared();
                dump::run(host, &shared.state, shared.last_overlay_chat.as_deref())
            }
            other => other.run(&mut self.shared().state),
        };
        for line in answer {
            // Refused only for text over the size or nesting limits, which these never reach.
            let _ = host.chat_line(Text::literal(format!("[Wynntils] {line}")));
        }
        Flow::Cancel
    }
}
