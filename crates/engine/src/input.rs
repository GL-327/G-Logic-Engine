use glam::Vec2;
use glengine_physics::HashSet;
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;

#[derive(Default)]
pub struct Input {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    buttons_held: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    /// Where the mouse is in the window, px from the top left, for when it isn't grabbed.
    pub cursor: Vec2,
    /// Raw mouse motion since last frame, in counts.
    pub mouse_delta: Vec2,
    /// Wheel notches since last frame, positive away from the user.
    pub scroll: f32,
}

impl Input {
    pub fn key_down(&self, key: KeyCode) -> bool {
        self.held.contains(&key)
    }

    /// True only on the frame the key went down.
    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }

    pub fn mouse_down(&self, button: MouseButton) -> bool {
        self.buttons_held.contains(&button)
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// Presses a key or lets it go, as the window does, or a script that plays the game.
    pub fn set_key(&mut self, key: KeyCode, down: bool) {
        if down {
            if self.held.insert(key) {
                self.pressed.insert(key);
            }
        } else {
            self.held.remove(&key);
        }
    }

    pub fn set_button(&mut self, button: MouseButton, down: bool) {
        if down {
            if self.buttons_held.insert(button) {
                self.buttons_pressed.insert(button);
            }
        } else {
            self.buttons_held.remove(&button);
        }
    }

    pub(crate) fn release_all(&mut self) {
        self.held.clear();
        self.buttons_held.clear();
    }

    pub(crate) fn end_frame(&mut self) {
        self.pressed.clear();
        self.buttons_pressed.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll = 0.0;
    }
}
