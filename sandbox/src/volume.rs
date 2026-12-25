//! The keys that turn the sound off, down and up, and how far up it is now.

use crate::hud;
use glengine::glam::Vec2;
use glengine::*;

/// What a press of F7 or F8 does to it, out of 1.
const NOTCH: f32 = 0.1;
/// How long it's said for, s.
const SAID_FOR: f32 = 2.0;

#[derive(Default)]
pub struct Volume {
    said_for: f32,
}

impl Volume {
    pub fn update(&mut self, ctx: &mut Context, dt: f32) {
        let Some(sound) = ctx.sound.clone() else { return };
        self.said_for -= dt;
        let up = ctx.input.key_pressed(KeyCode::F8) as i32 - ctx.input.key_pressed(KeyCode::F7) as i32;
        if ctx.input.key_pressed(KeyCode::F6) || up != 0 {
            // turning it up or down is asking to hear it
            sound.set_muted(up == 0 && !sound.is_muted());
            sound.set_volume(((sound.volume() / NOTCH).round() + up as f32) * NOTCH);
            self.said_for = SAID_FOR;
        }
        if self.said_for > 0.0 {
            let says = if sound.is_muted() { "Sound off    F6 on".into() } else { format!("Sound {:.0}%", sound.volume() * 100.0) };
            let wide = ctx.window().inner_size().width as f32;
            hud::say(&mut ctx.ui, Vec2::new(wide * 0.5, 40.0), &says);
        }
    }
}

#[cfg(test)]
mod tests {
    /// No run that goes by itself may ever be heard, one that's thought of tomorrow included.
    #[test]
    fn only_a_game_started_by_hand_is_heard() {
        let started = |args: &[&str]| crate::by_hand(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert!(started(&[]) && started(&["--track"]));
        assert!(!started(&["--track", "--benchmark"]));
        let modes: Vec<&str> = include_str!("main.rs").split('"').filter(|s| s.starts_with("--") && s.len() > 2 && s[2..].chars().all(|c| c.is_ascii_lowercase())).collect();
        assert!(modes.contains(&"--visit") && modes.contains(&"--hurting") && modes.len() > 30, "{modes:?}");
        for mode in modes.into_iter().filter(|m| *m != "--track") {
            assert!(!started(&[mode]) && !started(&[mode, "."]), "{mode} would be heard");
        }
    }
}
