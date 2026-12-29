//! Turns the game's controller screen actions into what the mod's own screens understand.
//!
//! The game has already applied the player's bindings, dead zones, repeat and scroll speed, so
//! there is nothing to read from the hardware here.
//!
//! For `screen_action_pre`: answer `Flow::Cancel` once a screen has used an intent. Otherwise the
//! game goes on with its own handling, which over a mod's screen also reaches the mouse hooks (a
//! click for [`NavIntent::Confirm`], the wheel for [`NavIntent::Zoom`]), and the screen would act
//! twice.

use mod_api::{
    ScreenAction, ScreenActionInput, ScreenActionPreEvent, ScreenActionSource, ScreenDirection,
};

/// What the player wants from a screen, whichever button they pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NavIntent {
    /// A step of the selection, the pointer or the map. Positive is right and down.
    Move(f32, f32),
    /// Wheel lines, for a map's zoom or a list's scroll. Positive zooms in and scrolls up.
    Zoom(f32),
    Confirm,
    Cancel,
    NextTab,
    PrevTab,
}

/// What the event asks of the screen, or `None` if another mod has already dealt with it or it
/// isn't from a controller.
pub fn from_event(event: &ScreenActionPreEvent<'_>) -> Option<NavIntent> {
    if event.cancelled {
        return None;
    }
    from_input(event.input)
}

/// Leaves keyboard actions out: the screens already get those keys from `screen_key_pressed_pre`.
pub fn from_input(input: &ScreenActionInput) -> Option<NavIntent> {
    if input.source != ScreenActionSource::Controller {
        return None;
    }
    from_action(input.action)
}

/// `None` for a sideways scroll, and for actions this version of the mod doesn't know.
pub fn from_action(action: ScreenAction) -> Option<NavIntent> {
    match action {
        ScreenAction::Navigate(direction) => from_direction(direction),
        ScreenAction::Activate => Some(NavIntent::Confirm),
        ScreenAction::Back => Some(NavIntent::Cancel),
        ScreenAction::Scroll { y, .. } => (y.is_finite() && y != 0.0).then_some(NavIntent::Zoom(y)),
        ScreenAction::Page { forward } | ScreenAction::FocusNext { forward } => Some(if forward {
            NavIntent::NextTab
        } else {
            NavIntent::PrevTab
        }),
        _ => None,
    }
}

fn from_direction(direction: ScreenDirection) -> Option<NavIntent> {
    let (x, y) = match direction {
        ScreenDirection::Up => (0.0, -1.0),
        ScreenDirection::Down => (0.0, 1.0),
        ScreenDirection::Left => (-1.0, 0.0),
        ScreenDirection::Right => (1.0, 0.0),
        _ => return None,
    };
    Some(NavIntent::Move(x, y))
}

/// The arrow key that a [`NavIntent::Move`] stands for, on screens that already take the arrows.
pub fn arrow_key(x: f32, y: f32) -> &'static str {
    if x.abs() > y.abs() {
        if x > 0.0 {
            "key.keyboard.right"
        } else {
            "key.keyboard.left"
        }
    } else if y > 0.0 {
        "key.keyboard.down"
    } else {
        "key.keyboard.up"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_arrow_keys() {
        for (direction, key) in [
            (ScreenDirection::Up, "key.keyboard.up"),
            (ScreenDirection::Down, "key.keyboard.down"),
            (ScreenDirection::Left, "key.keyboard.left"),
            (ScreenDirection::Right, "key.keyboard.right"),
        ] {
            let Some(NavIntent::Move(x, y)) = from_direction(direction) else {
                panic!("{direction:?}");
            };
            assert_eq!(arrow_key(x, y), key);
        }
    }

    #[test]
    fn directions_are_steps_with_y_down() {
        for (direction, x, y) in [
            (ScreenDirection::Up, 0.0, -1.0),
            (ScreenDirection::Down, 0.0, 1.0),
            (ScreenDirection::Left, -1.0, 0.0),
            (ScreenDirection::Right, 1.0, 0.0),
        ] {
            assert_eq!(
                from_action(ScreenAction::Navigate(direction)),
                Some(NavIntent::Move(x, y)),
                "{direction:?}"
            );
        }
    }

    #[test]
    fn buttons_confirm_and_cancel() {
        assert_eq!(
            from_action(ScreenAction::Activate),
            Some(NavIntent::Confirm)
        );
        assert_eq!(from_action(ScreenAction::Back), Some(NavIntent::Cancel));
    }

    #[test]
    fn pages_and_focus_steps_change_tab() {
        for (forward, intent) in [(true, NavIntent::NextTab), (false, NavIntent::PrevTab)] {
            assert_eq!(from_action(ScreenAction::Page { forward }), Some(intent));
            assert_eq!(
                from_action(ScreenAction::FocusNext { forward }),
                Some(intent)
            );
        }
    }

    #[test]
    fn only_the_vertical_scroll_zooms() {
        let scroll = |x, y| from_action(ScreenAction::Scroll { x, y });
        assert_eq!(scroll(0.0, 1.5), Some(NavIntent::Zoom(1.5)));
        assert_eq!(scroll(3.0, -0.25), Some(NavIntent::Zoom(-0.25)));
        assert_eq!(scroll(1.0, 0.0), None);
        assert_eq!(scroll(0.0, f32::NAN), None);
        assert_eq!(scroll(0.0, f32::INFINITY), None);
    }

    #[test]
    fn keyboard_actions_are_left_to_the_key_hook() {
        let from = |source| from_input(&ScreenActionInput::new(ScreenAction::Back, source, None));
        assert_eq!(
            from(ScreenActionSource::Controller),
            Some(NavIntent::Cancel)
        );
        assert_eq!(from(ScreenActionSource::Keyboard), None);
    }
}
