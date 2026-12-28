use std::collections::HashMap;
use std::time::Duration;

use sdl2::GameControllerSubsystem;
use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;

use crate::search::SearchEdit;
use Navigation::{Browse, SkipLetter};

const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(130);
const STICK_PRESS_THRESHOLD: i16 = 20_000;
const STICK_RELEASE_THRESHOLD: i16 = 12_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Navigation {
    Browse(i32),
    SkipLetter(i32),
}

pub struct Input {
    controllers: GameControllerSubsystem,
    connected: HashMap<u32, GameController>,
    navigation: HeldNavigation,
    stick: Option<Navigation>,
    quit: bool,
    button_pressed: bool,
    back_pressed: bool,
    play_pressed: bool,
    search_edits: Vec<SearchEdit>,
}

impl Input {
    pub fn new(controllers: GameControllerSubsystem) -> Self {
        Self {
            controllers,
            connected: HashMap::new(),
            navigation: HeldNavigation::default(),
            stick: None,
            quit: false,
            button_pressed: false,
            back_pressed: false,
            play_pressed: false,
            search_edits: Vec::new(),
        }
    }

    pub fn quit_requested(&self) -> bool {
        self.quit
    }

    pub fn take_button_press(&mut self) -> bool {
        std::mem::take(&mut self.button_pressed)
    }

    pub fn take_back_press(&mut self) -> bool {
        std::mem::take(&mut self.back_pressed)
    }

    pub fn take_play_press(&mut self) -> bool {
        std::mem::take(&mut self.play_pressed)
    }

    pub fn take_search_edits(&mut self) -> Vec<SearchEdit> {
        std::mem::take(&mut self.search_edits)
    }

    pub fn navigation_steps(&mut self, elapsed: Duration) -> Vec<Navigation> {
        self.navigation.take_steps(elapsed)
    }

    pub fn handle(&mut self, event: &Event) {
        self.button_pressed |= matches!(
            event,
            Event::KeyDown { repeat: false, .. } | Event::ControllerButtonDown { .. }
        );
        match *event {
            Event::Quit { .. } => self.quit = true,
            Event::KeyDown {
                keycode: Some(Keycode::Escape),
                repeat: false,
                ..
            } => self.back_pressed = true,
            Event::KeyDown {
                keycode: Some(Keycode::Backspace),
                ..
            } => self.search_edits.push(SearchEdit::Erase),
            Event::KeyDown {
                keycode: Some(Keycode::Return | Keycode::KpEnter),
                repeat: false,
                ..
            }
            | Event::ControllerButtonDown {
                button: Button::A | Button::Start,
                ..
            } => self.play_pressed = true,
            Event::TextInput { ref text, .. } => {
                self.search_edits.push(SearchEdit::Type(text.clone()));
            }
            Event::KeyDown {
                keycode: Some(key),
                repeat: false,
                ..
            } => self.press(key_navigation(key)),
            Event::KeyUp {
                keycode: Some(key), ..
            } => self.release(key_navigation(key)),
            Event::ControllerButtonDown { button, .. } => self.press(button_navigation(button)),
            Event::ControllerButtonUp { button, .. } => self.release(button_navigation(button)),
            Event::ControllerAxisMotion {
                axis: Axis::LeftX,
                value,
                ..
            } => self.move_stick(value),
            Event::ControllerDeviceAdded { which, .. } => self.connect(which),
            Event::ControllerDeviceRemoved { which, .. } => self.disconnect(which),
            _ => {}
        }
    }

    fn press(&mut self, navigation: Option<Navigation>) {
        if let Some(navigation) = navigation {
            self.navigation.press(navigation);
        }
    }

    fn release(&mut self, navigation: Option<Navigation>) {
        if let Some(navigation) = navigation {
            self.navigation.release(navigation);
        }
    }

    fn move_stick(&mut self, value: i16) {
        let pushed = stick_navigation(self.stick, value);
        if pushed != self.stick {
            self.release(self.stick);
            self.press(pushed);
            self.stick = pushed;
        }
    }

    fn connect(&mut self, device_index: u32) {
        match self.controllers.open(device_index) {
            Ok(controller) => {
                self.connected.insert(controller.instance_id(), controller);
            }
            Err(error) => eprintln!("Failed to open controller: {error}"),
        }
    }

    fn disconnect(&mut self, instance_id: u32) {
        self.connected.remove(&instance_id);
        self.navigation = HeldNavigation::default();
        self.stick = None;
    }
}

#[derive(Default)]
struct HeldNavigation {
    held: Option<Navigation>,
    until_repeat: Duration,
    pending: Vec<Navigation>,
}

impl HeldNavigation {
    fn press(&mut self, navigation: Navigation) {
        self.held = Some(navigation);
        self.until_repeat = REPEAT_DELAY;
        self.pending.push(navigation);
    }

    fn release(&mut self, navigation: Navigation) {
        if self.held == Some(navigation) {
            self.held = None;
        }
    }

    fn take_steps(&mut self, elapsed: Duration) -> Vec<Navigation> {
        let mut steps = std::mem::take(&mut self.pending);
        if let (Some(navigation), true) = (self.held, steps.is_empty()) {
            self.until_repeat = self.until_repeat.saturating_sub(elapsed);
            if self.until_repeat.is_zero() {
                self.until_repeat = REPEAT_INTERVAL;
                steps.push(navigation);
            }
        }
        steps
    }
}

fn key_navigation(key: Keycode) -> Option<Navigation> {
    match key {
        Keycode::Left => Some(Browse(-1)),
        Keycode::Right => Some(Browse(1)),
        Keycode::PageUp => Some(SkipLetter(-1)),
        Keycode::PageDown => Some(SkipLetter(1)),
        _ => None,
    }
}

fn button_navigation(button: Button) -> Option<Navigation> {
    match button {
        Button::DPadLeft => Some(Browse(-1)),
        Button::DPadRight => Some(Browse(1)),
        Button::LeftShoulder => Some(SkipLetter(-1)),
        Button::RightShoulder => Some(SkipLetter(1)),
        _ => None,
    }
}

fn stick_navigation(current: Option<Navigation>, value: i16) -> Option<Navigation> {
    let threshold = if current.is_none() {
        STICK_PRESS_THRESHOLD
    } else {
        STICK_RELEASE_THRESHOLD
    };
    if value > threshold {
        Some(Browse(1))
    } else if value < -threshold {
        Some(Browse(-1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_tap_moves_one_step() {
        let mut held = HeldNavigation::default();
        held.press(Browse(1));
        held.release(Browse(1));
        assert_eq!(held.take_steps(Duration::from_millis(16)), [Browse(1)]);
        assert!(held.take_steps(REPEAT_DELAY).is_empty());
    }

    #[test]
    fn holding_repeats_after_the_delay() {
        let mut held = HeldNavigation::default();
        held.press(Browse(-1));
        assert_eq!(held.take_steps(Duration::ZERO), [Browse(-1)]);
        assert!(held.take_steps(REPEAT_DELAY / 2).is_empty());
        assert_eq!(held.take_steps(REPEAT_DELAY / 2), [Browse(-1)]);
        assert_eq!(held.take_steps(REPEAT_INTERVAL), [Browse(-1)]);
    }

    #[test]
    fn releasing_the_previous_direction_keeps_the_new_one_held() {
        let mut held = HeldNavigation::default();
        held.press(Browse(-1));
        held.press(Browse(1));
        held.release(Browse(-1));
        assert_eq!(held.held, Some(Browse(1)));
    }

    #[test]
    fn stick_does_not_flicker_around_the_press_threshold() {
        assert_eq!(stick_navigation(None, 15_000), None);
        assert_eq!(stick_navigation(None, 21_000), Some(Browse(1)));
        assert_eq!(stick_navigation(Some(Browse(1)), 15_000), Some(Browse(1)));
        assert_eq!(stick_navigation(Some(Browse(1)), 5_000), None);
    }
}
