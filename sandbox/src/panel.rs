//! The dev panel: everything there is to spawn, in columns, clicked with the mouse.

use glengine::glam::{Vec2, Vec3, Vec4};
use glengine::physics::{Body, Shape};
use glengine::render::{Material, Ui};
use glengine::*;
use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub enum Entry {
    Item(ItemKind),
    Person,
    Car,
    Roadster,
    Coupe,
    Crate,
    Wall,
    Window,
    ToughenedWindow,
    SteelBar,
    Cannonball,
    Blast(f32),
    /// Runs the world at this share of its own speed.
    Speed(f32),
    /// A new body for the player.
    Body,
    /// Shows or hides the health overlay.
    Health,
    Slashing(Slashing),
    /// Out of the body, flying.
    Fly,
    Reset,
    Section,
    GoToPlain,
    GoToTrack,
    BackToShop,
    ClearGround,
    Brawl,
    /// Someone armed going about their business, and someone armed coming for the player.
    ArmedWalker,
    Law,
    HostileWalker,
    Wound(&'static str),
    /// Picks a power and turns the mouse over to it.
    Power(PowerMove),
    /// Back to fists.
    PowersOff,
}

const LINE: f32 = 19.0;
const TEXT: f32 = 12.0;
/// The room between one column and the next, px.
const GAP: f32 = 26.0;
const CORNER: Vec2 = Vec2::new(18.0, 16.0);

fn columns(ctx: &Context, normal_game: bool, on_ground: bool, on_track: bool, power: Option<PowerMove>) -> Vec<(&'static str, Vec<(String, Entry)>)> {
    let item = |kind: ItemKind| (kind.name(), Entry::Item(kind));
    // a rotary gun hangs from a harness and is among the gadgets, but it's a gun
    let guns = GUNS.iter().chain(GADGETS.iter().filter(|g| !matches!(g.action, Action::Tool(_)))).map(|g| item(ItemKind::Gun(g))).collect();
    // what's left of a bottle isn't something to ask for
    let tools = |sharp: bool| HAND_TOOLS.iter().filter(|t| t.sharp() == sharp && t.name != "broken bottle").map(|t| item(ItemKind::Tool(t))).collect::<Vec<_>>();
    let goes_off = |g: &&Gun| matches!(g.action, Action::Tool(ToolKind::Launcher | ToolKind::Grenade | ToolKind::Charge | ToolKind::Firebomb));
    let explosives = GADGETS.iter().filter(goes_off).map(|g| item(ItemKind::Gun(g))).collect::<Vec<_>>();
    let mut gadgets = GADGETS.iter().filter(|g| matches!(g.action, Action::Tool(_)) && !goes_off(g)).map(|g| item(ItemKind::Gun(g))).collect::<Vec<_>>();
    gadgets.extend((0..ctx.cars.len()).map(|c| item(ItemKind::CarKey(c))));
    let things = vec![
        ("person...".into(), Entry::Person),
        ("hatchback".into(), Entry::Car),
        ("roadster".into(), Entry::Roadster),
        ("coupe".into(), Entry::Coupe),
        ("crate".into(), Entry::Crate),
        ("brick wall".into(), Entry::Wall),
        ("window".into(), Entry::Window),
        ("toughened window".into(), Entry::ToughenedWindow),
        ("steel bar".into(), Entry::SteelBar),
        ("cannonball at 35 m/s".into(), Entry::Cannonball),
        ("0.1 kg of TNT".into(), Entry::Blast(0.1)),
        ("1 kg of TNT".into(), Entry::Blast(1.0)),
        ("5 kg of TNT".into(), Entry::Blast(5.0)),
    ];
    let mut world = vec![
        ("a new body".into(), Entry::Body),
        ("health overlay".into(), Entry::Health),
        ("fly".into(), Entry::Fly),
        ("simple slashing".into(), Entry::Slashing(Slashing::Simple)),
        ("complex slashing".into(), Entry::Slashing(Slashing::Complex)),
    ];
    if !on_track {
        world.extend([
            ("ordinary speed".into(), Entry::Speed(1.0)),
            ("quarter speed".into(), Entry::Speed(0.25)),
            ("1/20 speed".into(), Entry::Speed(0.05)),
        ]);
    }
    if normal_game && !on_track && !on_ground {
        world.push(("police on or off".into(), Entry::Law));
    }
    world.push(("start again".into(), Entry::Reset));
    if normal_game {
        world.push(("TEST GROUND".into(), Entry::Section));
        if on_track {
            world.push(("back to the shop".into(), Entry::BackToShop));
        } else {
            world.push(("go to the track".into(), Entry::GoToTrack));
        }
        if on_ground {
            world.extend([
                ("back to the shop".into(), Entry::BackToShop),
                ("clear the ground".into(), Entry::ClearGround),
                ("start a brawl".into(), Entry::Brawl),
                ("armed walker".into(), Entry::ArmedWalker),
                ("hostile walker".into(), Entry::HostileWalker),
            ]);
            world.extend(crate::wounds::names().map(|name| (name.replace('_', " "), Entry::Wound(name))));
        } else {
            world.push(("go to the plain".into(), Entry::GoToPlain));
        }
    }
    let mark = |m: PowerMove| format!("{}{}", if power == Some(m) { "> " } else { "" }, m.name());
    let mut powers: Vec<(String, Entry)> = PowerMove::ALL.iter().chain(&PowerMove::TELEKINESIS).map(|&m| (mark(m), Entry::Power(m))).collect();
    powers.push(("fists".into(), Entry::PowersOff));
    vec![("GUNS", guns), ("BLADES", tools(true)), ("CLUBS AND TOOLS", tools(false)), ("GADGETS AND KEYS", gadgets), ("EXPLOSIVES", explosives), ("THINGS", things), ("POWERS", powers), ("WORLD", world)]
}

/// One column of the panel as it's drawn: a long one is cut into several.
struct Sheet<'a> {
    title: &'a str,
    entries: Vec<(String, Entry)>,
    width: f32,
}

/// Draws the panel, and says what was clicked: with the left button to have it, the right to put it down.
/// A column that's longer than the window is tall carries on in another beside it, and each is as wide as what's in it.
pub fn draw(ctx: &mut Context, normal_game: bool, on_ground: bool, on_track: bool, power: Option<PowerMove>) -> Option<(Entry, bool)> {
    let size = ctx.window().inner_size();
    let tall = ((size.height as f32 - CORNER.y * 2.0) / LINE - 2.6).floor().max(6.0) as usize;
    let mut sheets: Vec<Sheet> = Vec::new();
    for (title, entries) in columns(ctx, normal_game, on_ground, on_track, power) {
        let mut rest = entries.into_iter().peekable();
        let mut first = true;
        while rest.peek().is_some() {
            let chunk: Vec<_> = rest.by_ref().take(tall).collect();
            let wide = chunk.iter().map(|c| Ui::text_width(TEXT, &c.0)).fold(Ui::text_width(TEXT, title), f32::max);
            sheets.push(Sheet { title: if first { title } else { "" }, entries: chunk, width: wide + GAP });
            first = false;
        }
    }
    let cursor = ctx.input.cursor;
    let click = [MouseButton::Left, MouseButton::Right].map(|b| ctx.input.mouse_pressed(b));
    let rows = sheets.iter().map(|c| c.entries.len()).max().unwrap_or(0) as f32;
    let size = Vec2::new(sheets.iter().map(|c| c.width).sum::<f32>() + 12.0, LINE * (rows + 3.2));
    ctx.ui.rect(CORNER, size, Vec4::new(0.03, 0.035, 0.04, 0.88));
    let mut chosen = None;
    let mut across = 0.0;
    for Sheet { title, entries, width } in sheets {
        let left = CORNER + Vec2::new(12.0 + across, 10.0);
        across += width;
        ctx.ui.text(left, TEXT, Vec4::new(0.95, 0.72, 0.35, 1.0), title);
        for (k, (name, entry)) in entries.into_iter().enumerate() {
            let at = left + Vec2::new(0.0, LINE * (k as f32 + 1.2));
            if matches!(entry, Entry::Section) {
                ctx.ui.text(at, TEXT, Vec4::new(0.95, 0.72, 0.35, 1.0), &name);
                continue;
            }
            let over = (cursor - at + Vec2::new(4.0, 4.0)).cmpge(Vec2::ZERO).all() && (cursor - at).cmplt(Vec2::new(width - GAP * 0.5, LINE - 4.0)).all();
            if over {
                ctx.ui.rect(at - Vec2::new(4.0, 4.0), Vec2::new(width - GAP * 0.5, LINE), Vec4::new(0.3, 0.34, 0.4, 0.8));
                if click[0] || click[1] {
                    chosen = Some((entry, click[0]));
                }
            }
            ctx.ui.text(at, TEXT, Vec4::new(0.86, 0.87, 0.88, 1.0), &name);
        }
    }
    let foot = CORNER + Vec2::new(12.0, size.y - LINE);
    ctx.ui.text(foot, 10.0, Vec4::new(0.6, 0.62, 0.65, 1.0), "left click: have it    right click: put it down ahead    M: switch slashing    F6: sound off    F7 F8: volume    Tab: close");
    chosen
}

/// Makes a thing that isn't to do with the player themselves, a few meters ahead.
pub fn spawn(ctx: &mut Context, entry: Entry) {
    let (eye, aim, yaw) = (ctx.camera.position, ctx.camera.forward(), ctx.camera.yaw);
    let flat = aim.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let ground = |ctx: &Context, out: f32| {
        let at = eye + flat * out;
        ctx.world.raycast(at + Vec3::Y * 0.5, Vec3::NEG_Y, 50.0).map_or(at.with_y(0.0), |hit| hit.point)
    };
    match entry {
        Entry::Item(kind) => {
            let at = ground(ctx, 1.5) + Vec3::Y * 0.5;
            spawn_item(ctx, kind, at, glengine::glam::Quat::from_rotation_y(yaw + 0.5 * PI));
        }
        Entry::Car => {
            let at = ground(ctx, 6.0);
            spawn_car(ctx, at, yaw + 0.5 * PI, 0.0);
        }
        Entry::Roadster => {
            spawn_roadster(ctx, ground(ctx, 6.0), yaw + 0.5 * PI, 0.0);
        }
        Entry::Crate => {
            let at = ground(ctx, 2.5);
            crate_box(ctx, at, yaw);
        }
        Entry::Wall => {
            let at = ground(ctx, 4.0);
            brick_wall(ctx, at, 3.0, 1.6, yaw, Mortar::CEMENT);
        }
        Entry::Window | Entry::ToughenedWindow => {
            let at = ground(ctx, 2.5) + Vec3::Y * 1.2;
            let glass = if matches!(entry, Entry::Window) { Destructible::glass() } else { Destructible::tempered_glass() };
            glass_window(ctx, at, 1.2, 1.0, yaw, glass);
        }
        Entry::SteelBar => {
            let at = ground(ctx, 2.5) + Vec3::Y * 0.6;
            let along = flat.cross(Vec3::Y);
            metal_bar(ctx, at - along, at + along, Vec2::splat(0.02), Metal::MILD_STEEL);
        }
        Entry::Cannonball => {
            let ball = Body::new_dynamic(Shape::sphere(0.06), 7200.0).with_position(eye + aim * 1.2).with_velocity(aim * 35.0);
            ctx.spawn(ball, Material::STEEL);
        }
        Entry::Coupe => {
            spawn_coupe(ctx, ground(ctx, 6.0), yaw + 0.5 * PI, CAR_PAINT.color);
        }
        Entry::Blast(charge) => {
            if let Some(hit) = ctx.world.raycast(eye + aim * 1.5, aim, 200.0) {
                ctx.queue_explosion(hit.point + hit.normal * 0.2, charge);
            }
        }
        Entry::Person | Entry::Speed(_) | Entry::Health | Entry::Slashing(_) | Entry::Body | Entry::Fly | Entry::Reset
        | Entry::Section | Entry::GoToTrack | Entry::GoToPlain | Entry::BackToShop | Entry::ClearGround | Entry::Brawl | Entry::Wound(_) | Entry::Power(_) | Entry::PowersOff | Entry::ArmedWalker | Entry::HostileWalker | Entry::Law => {}
    }
}
