//! What's on the screen while someone's being played: where they're looking, what's to hand, how they are and what they hold.

use glengine::glam::{Vec2, Vec4};
use glengine::render::Ui;
use glengine::*;

const WHITE: Vec4 = Vec4::new(0.95, 0.95, 0.93, 0.95);
const DIM: Vec4 = Vec4::new(0.8, 0.81, 0.8, 0.75);
const PANEL: Vec4 = Vec4::new(0.03, 0.035, 0.04, 0.55);
const BLOOD: Vec4 = Vec4::new(0.78, 0.06, 0.05, 0.95);
const AMBER: Vec4 = Vec4::new(0.95, 0.66, 0.16, 0.95);

/// Writes with a shadow, so it reads over a white shelf as well as a dark one.
fn write(ui: &mut Ui, at: Vec2, tall: f32, color: Vec4, text: &str) {
    ui.text(at + 1.5, tall, Vec4::new(0.0, 0.0, 0.0, 0.7 * color.w), text);
    ui.text(at, tall, color, text);
}

fn write_right(ui: &mut Ui, right: f32, y: f32, tall: f32, color: Vec4, text: &str) {
    write(ui, Vec2::new(right - Ui::text_width(tall, text), y), tall, color, text);
}

/// A few words by themselves, with `at` the middle of them.
pub fn say(ui: &mut Ui, at: Vec2, text: &str) {
    let long = Ui::text_width(17.0, text);
    let corner = Vec2::new((at.x - 0.5 * long).floor(), at.y);
    ui.rect(corner - 10.0, Vec2::new(long + 20.0, 38.0), PANEL);
    write(ui, corner, 17.0, WHITE, text);
}

/// A key to press and what it does, side by side.
fn key(ui: &mut Ui, at: Vec2, name: &str, what: &str) {
    if name.is_empty() {
        return write(ui, at + Vec2::new(10.0, 4.0), 15.0, WHITE, what);
    }
    let long = Ui::text_width(15.0, name).max(12.0) + 12.0;
    ui.rect(at, Vec2::new(long, 24.0), Vec4::new(0.95, 0.95, 0.93, 0.92));
    ui.text(at + Vec2::new(0.5 * (long - Ui::text_width(15.0, name)) + 1.0, 4.0), 15.0, Vec4::new(0.08, 0.08, 0.1, 1.0), name);
    write(ui, at + Vec2::new(long + 9.0, 4.0), 15.0, WHITE, what);
}

/// The edges of the picture close in as they weaken: nested frames, each a little fainter than the one outside it.
fn closing_in(ui: &mut Ui, size: Vec2, color: Vec4, how: f32) {
    const STEPS: usize = 12;
    let deep = 0.2 * size.y * how.sqrt() / STEPS as f32;
    for k in 0..STEPS {
        let (at, fade) = (deep * k as f32, (1.0 - k as f32 / STEPS as f32).powi(2) * how * 0.5);
        let color = Vec4::new(color.x, color.y, color.z, fade);
        let (w, h) = (size.x - 2.0 * at, size.y - 2.0 * at);
        ui.rect(Vec2::splat(at), Vec2::new(w, deep), color);
        ui.rect(Vec2::new(at, size.y - at - deep), Vec2::new(w, deep), color);
        ui.rect(Vec2::new(at, at + deep), Vec2::new(deep, h - 2.0 * deep), color);
        ui.rect(Vec2::new(size.x - at - deep, at + deep), Vec2::new(deep, h - 2.0 * deep), color);
    }
}

/// Whether the last shot fired went into someone in the last fifth of a second.
fn struck_someone(ctx: &Context, player: &Player) -> bool {
    player.last_shot.and_then(|s| ctx.shots.get(s)).is_some_and(|shot| ctx.time - shot.fired < 0.2 && shot.legs.iter().any(|leg| leg.person.is_some()))
}

/// `prompt` is a key and what it would do now, `hint` a line of help for when there's nothing to do.
pub fn draw(ctx: &mut Context, player: &Player, prompt: Option<(&str, String)>, hint: &str, powers: &Powers) {
    let size = ctx.window().inner_size();
    let size = Vec2::new(size.width as f32, size.height as f32);
    let middle = (size * 0.5).floor();
    let human = &ctx.humans[player.human];
    let v = &human.vitals;
    let (alive, awake, pressure, lost, pain) = (v.alive, v.conscious, v.pressure, v.blood_lost(), human.mind.pain);
    let hit = struck_someone(ctx, player);
    let ui = &mut ctx.ui;

    if pain > 0.15 || lost > 0.08 {
        closing_in(ui, size, Vec4::new(0.25, 0.0, 0.0, 1.0), (0.45 * pain.min(1.5) + 1.6 * lost).min(1.0));
    }

    // the middle of the view: four ticks round a dot, a cross over them when a shot goes home
    for (x, y, w, h) in [(-10.0, -1.0, 6.0, 2.0), (4.0, -1.0, 6.0, 2.0), (-1.0, -10.0, 2.0, 6.0), (-1.0, 4.0, 2.0, 6.0), (-1.0, -1.0, 2.0, 2.0)] {
        ui.rect(middle + Vec2::new(x, y), Vec2::new(w, h), Vec4::new(1.0, 1.0, 1.0, 0.75));
    }
    if hit {
        for turn in [Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0)] {
            ui.line(middle + turn * 7.0, middle + turn * 14.0, 2.0, Vec4::new(1.0, 0.25, 0.2, 1.0));
        }
    }
    if let Some((name, what)) = &prompt {
        let long = Ui::text_width(15.0, name).max(12.0) + 21.0 + Ui::text_width(15.0, what);
        key(ui, Vec2::new((middle.x - 0.5 * long).floor(), middle.y + 62.0), name, what);
    }

    // how they are, bottom left
    let corner = Vec2::new(20.0, size.y - 64.0);
    ui.rect(corner - 10.0, Vec2::new(236.0, 60.0), PANEL);
    if !alive {
        write(ui, corner + Vec2::new(0.0, 10.0), 17.0, BLOOD, "Dead");
        write(ui, corner + Vec2::new(58.0, 13.0), 12.0, DIM, "Tab for a new body");
    } else if !awake {
        write(ui, corner + Vec2::new(0.0, 10.0), 17.0, AMBER, "Unconscious");
    } else {
        // half of it gone is as much as anyone lives through
        let left = (1.0 - lost / 0.5).clamp(0.0, 1.0);
        for (y, share, color, name) in [(2.0, left, BLOOD, "Blood"), (22.0, (pain / 1.2).min(1.0), AMBER, "Pain")] {
            write(ui, corner + Vec2::new(0.0, y - 2.0), 12.0, DIM, name);
            ui.rect(corner + Vec2::new(46.0, y), Vec2::new(120.0, 9.0), Vec4::new(1.0, 1.0, 1.0, 0.14));
            ui.rect(corner + Vec2::new(46.0, y), Vec2::new(120.0 * share, 9.0), color);
        }
        write(ui, corner + Vec2::new(174.0, 0.0), 12.0, DIM, &format!("{pressure:.0}"));
    }

    // what's in their hands, bottom right
    let right = size.x - 20.0;
    match player.held.map(|h| h.kind) {
        Some(ItemKind::Gun(gun)) if matches!(gun.action, Action::Tool(_)) => {
            write_right(ui, right, size.y - 44.0, 20.0, WHITE, &ctx.tools.status());
            write_right(ui, right, size.y - 66.0, 14.0, DIM, gun.name);
        }
        Some(ItemKind::Gun(gun)) => {
            let rest = format!("/{}", gun.magazine);
            write_right(ui, right, size.y - 42.0, 17.0, DIM, &rest);
            let low = player.rounds * 4 <= gun.magazine;
            write_right(ui, right - Ui::text_width(17.0, &rest) - 4.0, size.y - 58.0, 38.0, if low { AMBER } else { WHITE }, &player.rounds.to_string());
            write_right(ui, right, size.y - 80.0, 14.0, DIM, gun.name);
        }
        Some(kind) => write_right(ui, right, size.y - 44.0, 20.0, WHITE, &kind.name()),
        None => {}
    }
    if let Some(label) = powers.hud_label().filter(|_| powers.active || powers.infinity_active) {
        write_right(ui, right, size.y - 106.0, 16.0, Vec4::new(0.62, 0.86, 1.0, 0.98), &label);
    }
    let pockets = player.pockets.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ");
    if !pockets.is_empty() {
        write(ui, corner + Vec2::new(0.0, -32.0), 12.0, DIM, &format!("in pockets: {pockets}"));
    }
    if prompt.is_none() && !hint.is_empty() {
        let long = Ui::text_width(11.0, hint);
        write(ui, Vec2::new((middle.x - 0.5 * long).floor(), size.y - 24.0), 11.0, Vec4::new(0.85, 0.86, 0.85, 0.6), hint);
    }
}
