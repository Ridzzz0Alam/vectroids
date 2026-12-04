//! Front-end independent player input: abstract [`Action`]s and the per-step [`InputState`].

/// A game command, independent of which physical key or button produced it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Turn the ship counter-clockwise.
    RotateLeft,
    /// Turn the ship clockwise.
    RotateRight,
    /// Fire the main engine.
    Thrust,
    /// Fire the engine backwards: accelerate opposite to the nose.
    Reverse,
    /// Shoot a bullet.
    Fire,
    /// Jump to a random position.
    Hyperspace,
    /// Toggle the pause overlay.
    Pause,
    /// Leave the game.
    Quit,
    /// Accept a menu choice (start game, submit name).
    Confirm,
    /// Show or hide the frame-rate readout (view-only; gameplay ignores it).
    ToggleFps,
}

impl Action {
    /// Number of distinct actions.
    pub const COUNT: usize = 10;

    /// Every action, in index order.
    pub const ALL: [Action; Action::COUNT] = [
        Action::RotateLeft,
        Action::RotateRight,
        Action::Thrust,
        Action::Reverse,
        Action::Fire,
        Action::Hyperspace,
        Action::Pause,
        Action::Quit,
        Action::Confirm,
        Action::ToggleFps,
    ];

    /// Stable slot of this action inside [`InputState`]'s arrays.
    const fn index(self) -> usize {
        self as usize
    }
}

/// Which actions are held down, and which were newly pressed since the last physics step.
///
/// Front-ends call [`press`](Self::press) / [`release`](Self::release) as events arrive and
/// [`end_step`](Self::end_step) after each `GameState::step`, so a single key press triggers
/// one-shot actions (fire, hyperspace, pause) exactly once even when a frame runs several steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    held: [bool; Action::COUNT],
    pressed: [bool; Action::COUNT],
}

impl InputState {
    /// An input state with nothing held or pressed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `action` as held; it also counts as pressed if it was not already held.
    pub fn press(&mut self, action: Action) {
        let i = action.index();
        if !self.held[i] {
            self.pressed[i] = true;
        }
        self.held[i] = true;
    }

    /// Marks `action` as no longer held.
    pub fn release(&mut self, action: Action) {
        self.held[action.index()] = false;
    }

    /// Releases every action (e.g. when the window loses focus).
    pub fn release_all(&mut self) {
        self.held = [false; Action::COUNT];
    }

    /// True while `action` is held down (continuous actions: rotate, thrust).
    pub fn is_held(&self, action: Action) -> bool {
        self.held[action.index()]
    }

    /// True if `action` went down since the last [`end_step`](Self::end_step) (one-shot actions).
    pub fn was_pressed(&self, action: Action) -> bool {
        self.pressed[action.index()]
    }

    /// Iterates over the actions currently held.
    pub fn held_actions(&self) -> impl Iterator<Item = Action> + '_ {
        Action::ALL.into_iter().filter(|a| self.is_held(*a))
    }

    /// Clears the "pressed" edges; call once after each physics step has consumed them.
    pub fn end_step(&mut self) {
        self.pressed = [false; Action::COUNT];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_indices_match_all_order() {
        for (i, action) in Action::ALL.iter().enumerate() {
            assert_eq!(action.index(), i);
        }
    }

    #[test]
    fn press_sets_held_and_pressed_until_end_step() {
        let mut input = InputState::new();
        input.press(Action::Fire);

        assert!(input.is_held(Action::Fire));
        assert!(input.was_pressed(Action::Fire));

        input.end_step();
        assert!(input.is_held(Action::Fire));
        assert!(!input.was_pressed(Action::Fire));
    }

    #[test]
    fn repeated_press_while_held_is_not_a_new_press() {
        let mut input = InputState::new();
        input.press(Action::Fire);
        input.end_step();
        input.press(Action::Fire);

        assert!(!input.was_pressed(Action::Fire));
    }

    #[test]
    fn release_then_press_is_a_new_press() {
        let mut input = InputState::new();
        input.press(Action::Thrust);
        input.end_step();
        input.release(Action::Thrust);
        assert!(!input.is_held(Action::Thrust));

        input.press(Action::Thrust);
        assert!(input.was_pressed(Action::Thrust));
    }

    #[test]
    fn tap_within_one_frame_is_still_seen_as_pressed() {
        let mut input = InputState::new();
        input.press(Action::Hyperspace);
        input.release(Action::Hyperspace);

        assert!(!input.is_held(Action::Hyperspace));
        assert!(input.was_pressed(Action::Hyperspace));
    }

    #[test]
    fn release_all_clears_every_held_action() {
        let mut input = InputState::new();
        input.press(Action::RotateLeft);
        input.press(Action::Thrust);
        input.release_all();

        assert_eq!(input.held_actions().count(), 0);
    }

    #[test]
    fn held_actions_lists_only_held_ones() {
        let mut input = InputState::new();
        input.press(Action::RotateRight);
        input.press(Action::Fire);

        let held: Vec<Action> = input.held_actions().collect();
        assert_eq!(held, vec![Action::RotateRight, Action::Fire]);
    }
}
