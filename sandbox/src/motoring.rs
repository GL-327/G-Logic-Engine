//! The player and cars: doors and locks, the key, and the wires for those without one.

use glengine::glam::{Vec2, Vec3, Vec4};
use glengine::physics::{Body, Shape};
use glengine::*;

const WHITE: Vec4 = Vec4::new(0.9, 0.9, 0.88, 0.95);
const DIM: Vec4 = Vec4::new(0.65, 0.67, 0.68, 0.85);
pub const DRIVE_HELP: &str = "Z handbrake | Right Shift clutch | U auto/manual | [ / ] shift | Y ABS | Backslash traction | F3 view";

const DIGITS: [KeyCode; 4] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];

fn pries(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Tool(t) if ["screwdriver", "crowbar", "claw hammer", "dagger"].contains(&t.name))
}

fn cuts(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Tool(t) if ["wire cutters", "dagger"].contains(&t.name))
}

/// Getting into a car, if there's one at hand. Returns what could be done, to show.
pub fn outside(ctx: &mut Context, player: &mut Player) -> Option<String> {
    let at = ctx.camera.position;
    let (car, door) = (0..ctx.cars.len()).find_map(|c| Some((c, ctx.cars[c].door_near(ctx, at)?)))?;
    let key = player.has(|k| matches!(k, ItemKind::CarKey(c) if c == car));
    if key && ctx.input.key_pressed(KeyCode::KeyL) {
        ctx.cars[car].ignition.locked ^= true;
    }
    if ctx.input.key_pressed(KeyCode::KeyF) {
        use_door(ctx, car, door);
    }
    let (locked, open, name) = (ctx.cars[car].ignition.locked, ctx.cars[car].doors[door].open, ctx.cars[car].doors[door].name.clone());
    if open && name == "right front door" && ctx.input.key_pressed(KeyCode::KeyE) {
        player.get_in(ctx, car);
        return None;
    }
    Some(match (open, locked) {
        (true, _) if name == "right front door" => format!("{name}: E get in   F shut"),
        (true, _) => format!("{name}: F shut"),
        (false, true) if key => format!("{name}, locked: L unlock"),
        (false, true) => format!("{name}, locked. Find its key, or break the window and reach in with F"),
        (false, false) => format!("{name}: F open{}", if key { "   L lock" } else { "" }),
    })
}

/// With the health view open, Y is its wound paths rather than ABS.
pub fn controls(ctx: &mut Context, car: usize, chase: &mut bool, health_open: bool) {
    let gears = ctx.cars[car].drive_readout(ctx).map_or(0, |d| d.gear);
    let control = &mut ctx.cars[car].drive_controls;
    control.clutch = ctx.input.key_down(KeyCode::ShiftRight) as u32 as f32;
    control.handbrake = ctx.input.key_down(KeyCode::KeyZ) as u32 as f32;
    if ctx.input.key_pressed(KeyCode::KeyU) {
        control.gear = if control.gear.is_some() { None } else { Some(gears) };
    }
    if let Some(gear) = &mut control.gear {
        let up = ctx.input.key_pressed(KeyCode::BracketRight) as i8;
        let down = ctx.input.key_pressed(KeyCode::BracketLeft) as i8;
        *gear = (*gear + up - down).clamp(-1, 6);
    }
    control.abs ^= !health_open && ctx.input.key_pressed(KeyCode::KeyY);
    control.traction_control ^= ctx.input.key_pressed(KeyCode::Backslash);
    *chase ^= ctx.input.key_pressed(KeyCode::F3);
    if *chase {
        ctx.chase_car(car);
    }
}

pub fn dashboard(ctx: &mut Context, car: usize) {
    let Some(readout) = ctx.cars[car].drive_readout(ctx) else { return };
    let control = ctx.cars[car].drive_controls;
    let gear = |n: i8| match n {
        -1 => "R".to_owned(),
        0 => "N".to_owned(),
        n => n.to_string(),
    };
    let selected = control.gear.filter(|&g| g != readout.gear).map_or_else(String::new, |g| format!(" > {}", gear(g)));
    let [fl, fr, rl, rr] = readout.tread_celsius;
    let fault = readout.faults;
    let battery = fault.battery || ctx.cars[car].ignition.battery <= 0.10;
    let mut warnings: Vec<_> = [
        (fault.coolant_leak, "Coolant leak"), (readout.water_celsius >= 110.0, "High water temperature"),
        (fault.oil_leak, "Oil leak"), (readout.oil_pressure_low, "Low oil pressure"),
        (readout.oil_celsius >= 135.0, "High oil temperature"),
        (fault.fuel_leak, "Fuel leak"), (readout.fuel_litres <= 0.0, "Fuel empty"),
        (battery, "Battery"), (fault.gearbox, "Gearbox"), (fault.shaft, "Driveshaft"),
        (fault.steering, "Steering rack/column"), (fault.brake_circuit[0], "FL/RR brake circuit"),
        (fault.brake_circuit[1], "FR/RL brake circuit"),
        (!fault.engine_intact, "Engine damaged"), (readout.engine_seized, "Engine seized"),
    ].into_iter().filter(|(active, _)| *active).map(|(_, text)| text.to_owned()).collect();
    for (i, label) in ["FL", "FR", "RL", "RR"].into_iter().enumerate() {
        let alignment = readout.alignment[i];
        let tire = if readout.tire_off_rim[i] { "tire off rim" } else { "puncture" };
        let wheel: Vec<_> = [
            (readout.wheel_missing[i], "wheel detached"),
            (alignment.toe.abs() > 0.015 || alignment.camber.abs() > 0.015 || alignment.lost_stiffness > 0.05, "suspension"),
            (readout.tire_punctured[i], tire),
            (readout.bent_rim[i], "bent rim"),
        ].into_iter().filter(|(active, _)| *active).map(|(_, text)| text).collect();
        if !wheel.is_empty() {
            warnings.push(format!("{label} {}", wheel.join(", ")));
        }
    }
    let x = 18.0;
    let height = 83.0 + 15.0 * warnings.len().div_ceil(2) as f32;
    ctx.ui.rect(Vec2::new(x - 6.0, 39.0), Vec2::new(440.0, height), Vec4::new(0.04, 0.05, 0.055, 0.83));
    ctx.ui.text(Vec2::new(x, 44.0), 16.0, WHITE, &format!("{:3.0} km/h    {:4.0} rpm    {}{selected}", readout.speed * 3.6, readout.rpm, gear(readout.gear)));
    ctx.ui.text(Vec2::new(x, 66.0), 11.0, WHITE, &format!("Tread °C   FL {fl:.0}   FR {fr:.0}   RL {rl:.0}   RR {rr:.0}"));
    let mode = if !readout.modeled { "Jointed suspension" } else if control.gear.is_none() { "Auto" } else { "Manual" };
    let setting = |on| if on { "on" } else { "off" };
    ctx.ui.text(Vec2::new(x, 84.0), 11.0, WHITE, &format!("Water {:.0} °C    Oil {:.0} °C", readout.water_celsius, readout.oil_celsius));
    ctx.ui.text(Vec2::new(x, 102.0), 11.0, DIM, &format!("{mode}    ABS {}    TC {}", setting(control.abs), setting(control.traction_control)));
    for (i, warning) in warnings.iter().enumerate() {
        ctx.ui.text(Vec2::new(x + (i % 2) as f32 * 220.0, 120.0 + (i / 2) as f32 * 15.0), 9.0, Vec4::new(1.0, 0.68, 0.25, 1.0), warning);
    }
}

/// Sat at the wheel: the key if they have it, the wires if they don't.
pub fn at_the_wheel(ctx: &mut Context, player: &mut Player, car: usize, dt: f32) {
    if ctx.input.key_pressed(KeyCode::KeyE) {
        use_door(ctx, car, 0);
        player.get_out(ctx);
        return;
    }
    let key = player.has(|k| matches!(k, ItemKind::CarKey(c) if c == car));
    let (pry, cut) = (player.has(pries), player.has(cuts));
    let held = DIGITS.map(|k| ctx.input.key_down(k));
    let turning = ctx.input.key_down(KeyCode::KeyA) || ctx.input.key_down(KeyCode::KeyD);
    let (turned, turn_held) = (ctx.input.key_pressed(KeyCode::KeyI), ctx.input.key_down(KeyCode::KeyI));
    let (work, twist) = (ctx.input.key_pressed(KeyCode::KeyH), ctx.input.key_pressed(KeyCode::KeyG));
    let lamps = ctx.input.key_pressed(KeyCode::KeyO);
    let ignition = &mut ctx.cars[car].ignition;
    ignition.lights ^= lamps;

    if key {
        match ignition.key {
            Key::Out | Key::Off if turned => {
                ignition.key = Key::On;
                ignition.steering_locked = false;
            }
            Key::On if turned && ignition.running => ignition.key = Key::Off,
            // turned on past the spring, for as long as it's held there
            Key::On if turned => ignition.key = Key::Start,
            Key::Start if !turn_held => ignition.key = Key::On,
            _ => {}
        }
    } else if turning {
        ignition.heave(dt);
    }
    if work {
        if !ignition.cowl_off {
            ignition.cowl_off = pry;
        } else if !ignition.bared {
            ignition.bared = cut;
        }
    }
    if ignition.bared {
        let first = held.iter().position(|&h| h);
        let second = held.iter().rposition(|&h| h).filter(|&s| Some(s) != first);
        ignition.touching = first.zip(second);
        if let Some((a, b)) = ignition.touching.filter(|_| twist) {
            ignition.twist(a, b);
        }
    }

    let mut lines: Vec<(String, Vec4)> = Vec::new();
    let state = match (ignition.running, ignition.cranking(), ignition.powered()) {
        (true, ..) => "engine running",
        (_, true, _) => "turning over",
        (_, _, true) => "ignition on",
        _ => "dead",
    };
    lines.push((format!("{state}   battery {:.0}%{}{}", ignition.battery * 100.0, if ignition.fuse { "" } else { "   fuse blown" }, if ignition.starter { "" } else { "   starter wrecked" }), WHITE));
    if key {
        lines.push(("I: turn the key on, then hold it to start   O: lights   E: get out".into(), DIM));
    } else {
        lines.push(("no key   O: lights   E: get out".into(), DIM));
        if ignition.steering_locked {
            lines.push(("steering locked: heave on the wheel with A or D to break it".into(), DIM));
        }
        lines.push(match (ignition.cowl_off, ignition.bared) {
            (false, _) if pry => ("H: prise the cowl off the steering column".into(), DIM),
            (false, _) => ("the column's cowl needs prising off with something: a screwdriver would do".into(), DIM),
            (true, false) if cut => ("H: cut the wires out of the switch and bare their ends".into(), DIM),
            (true, false) => ("the wires need cutting and baring: wire cutters, or a dagger".into(), DIM),
            _ => ("hold two numbers to touch those wires together, G with them to twist them (or undo it)".into(), DIM),
        });
    }
    lines.push(("W/S pedals (S reverse in auto) | A/D steer".into(), DIM));
    lines.push((DRIVE_HELP.into(), DIM));
    let wires = ignition.cowl_off.then(|| (ignition.wires, ignition.joined.clone(), ignition.touching));
    let top = ctx.window().inner_size().height as f32 - 96.0 - lines.len() as f32 * 18.0;
    for (i, (line, color)) in lines.iter().enumerate() {
        ctx.ui.text(Vec2::new(18.0, top + i as f32 * 18.0), 11.0, *color, line);
    }
    let Some((wires, joined, touching)) = wires else { return };
    for (i, wire) in wires.iter().enumerate() {
        let at = Vec2::new(18.0 + i as f32 * 150.0, top - 62.0);
        let picked = touching.is_some_and(|(a, b)| a == i || b == i);
        let thick = if wire.thick { 9.0 } else { 5.0 };
        ctx.ui.rect(at + Vec2::new(16.0, 7.0 - thick * 0.5 - if picked { 5.0 } else { 0.0 }), Vec2::new(96.0, thick), wire.color.powf(0.6).extend(1.0));
        // the bared copper
        ctx.ui.rect(at + Vec2::new(112.0, 7.0 - thick * 0.3 - if picked { 5.0 } else { 0.0 }), Vec2::new(16.0, thick * 0.6), Vec3::new(0.85, 0.5, 0.25).extend(1.0));
        ctx.ui.text(at, 13.0, WHITE, &(i + 1).to_string());
        let with: Vec<String> = joined.iter().filter_map(|&(a, b)| if a == i { Some(b + 1) } else if b == i { Some(a + 1) } else { None }).map(|w| w.to_string()).collect();
        let label = if with.is_empty() { wire.name.to_string() } else { format!("{} with {}", wire.name, with.join(", ")) };
        ctx.ui.text(at + Vec2::new(16.0, 20.0), 10.0, DIM, &label);
    }
}

/// `--cars <dir>`: each car on a flat road from the front three-quarter, side, rear three-quarter, above, head on, from behind and the driver's seat.
pub struct Gallery {
    dir: std::path::PathBuf,
    shot: usize,
}

impl Gallery {
    pub fn new(dir: std::path::PathBuf) -> Self {
        Self { dir, shot: 0 }
    }
}

const CAR_NAMES: [&str; 3] = ["hatchback", "roadster", "coupe"];
const VIEWS: [(&str, Vec3, Vec3); 12] = [
    ("front-three-quarter", Vec3::new(2.6, 1.0, 3.3), Vec3::new(0.0, 0.55, 0.0)),
    ("side", Vec3::new(3.6, 0.65, 0.0), Vec3::new(0.0, 0.55, 0.0)),
    ("rear-three-quarter", Vec3::new(-2.6, 1.0, -3.3), Vec3::new(0.0, 0.55, 0.0)),
    ("top", Vec3::new(0.01, 4.8, 0.01), Vec3::new(0.0, 0.55, 0.0)),
    ("front", Vec3::new(0.0, 0.7, 3.8), Vec3::new(0.0, 0.55, 0.0)),
    ("rear", Vec3::new(0.0, 0.7, -3.8), Vec3::new(0.0, 0.55, 0.0)),
    ("high-three-quarter", Vec3::new(2.4, 2.0, 3.0), Vec3::new(0.0, 1.0, 0.0)),
    ("nose", Vec3::new(1.5, 0.7, 3.4), Vec3::new(0.2, 0.5, 2.0)),
    ("tail", Vec3::new(-1.5, 0.8, -3.4), Vec3::new(-0.2, 0.65, -2.0)),
    ("lamp-rear", Vec3::new(-1.3, 0.95, -3.0), Vec3::new(-0.65, 0.8, -2.0)),
    ("lamp-front", Vec3::new(1.3, 0.8, 3.1), Vec3::new(0.55, 0.6, 2.0)),
    ("drivers-seat", Vec3::ZERO, Vec3::ZERO),
];

impl Game for Gallery {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        std::fs::create_dir_all(&self.dir).expect("create car picture directory");
        for (car, name) in CAR_NAMES.into_iter().enumerate() {
            crash_numbers(ctx, name, car, 8.0);
        }
    }

    fn update(&mut self, ctx: &mut Context, _dt: f32) {
        let (car, view) = (self.shot / VIEWS.len(), self.shot % VIEWS.len());
        if car == CAR_NAMES.len() {
            let stage = self.shot - CAR_NAMES.len() * VIEWS.len();
            self.shot += 1;
            if stage == 3 * CAR_NAMES.len() {
                ctx.quit();
            } else {
                self.crash(ctx, stage / 3, stage % 3);
            }
            return;
        }
        self.shot += 1;
        ctx.clear();
        let road = glengine::render::Material::new(Vec3::splat(0.22), 0.94, 0.0, glengine::render::Surface::Stone);
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(40.0, 0.12, 40.0))).with_position(Vec3::new(0.0, -0.12, 0.0)), road);
        match car {
            0 => spawn_car(ctx, Vec3::ZERO, 0.0, 0.0),
            1 => spawn_roadster(ctx, Vec3::ZERO, 0.0, 0.0),
            _ => spawn_coupe(ctx, Vec3::ZERO, 0.0, Vec3::new(0.08, 0.1, 0.35)),
        };
        for _ in 0..90 {
            ctx.step_physics(FIXED_DT);
        }
        let (name, eye, target) = VIEWS[view];
        if name == "drivers-seat" {
            let mut driver = Player::spawn(ctx, Vec3::new(-2.0, 0.0, 0.0), 0.0);
            driver.get_in(ctx, 0);
            driver.update(ctx, Intent::default(), FIXED_DT);
        } else {
            super::look_at(ctx, eye, target);
        }
        ctx.renderer.screenshot(self.dir.join(format!("{}-{name}.bmp", CAR_NAMES[car])));
    }
}

/// The wall the crash tests drive into: a concrete block 1 m thick with its face at z = 8 m.
fn crash_scene(ctx: &mut Context, car: usize, gap: f32) {
    ctx.clear();
    let road = glengine::render::Material::new(Vec3::splat(0.22), 0.94, 0.0, glengine::render::Surface::Stone);
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(40.0, 0.12, 40.0))).with_position(Vec3::new(0.0, -0.12, 0.0)), road);
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, gap + 0.5)), glengine::render::Material::CONCRETE);
    match car {
        0 => spawn_car(ctx, Vec3::ZERO, 0.0, 14.0),
        1 => spawn_roadster(ctx, Vec3::ZERO, 0.0, 14.0),
        _ => spawn_coupe_moving(ctx, Vec3::ZERO, 0.0, 14.0),
    };
}

/// Where a part of car 0 is.
fn part_at(ctx: &Context, part: &str) -> Option<Vec3> {
    let object = ctx.cars[0].parts.iter().find(|p| p.name == part).map(|p| p.object);
    object.and_then(|o| ctx.objects.get(o)).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position)
}

const MEASURED: [&str; 4] = ["front bumper beam", "bulkhead", "driver's seat", "floor pan"];

/// A head-on hit at 14 m/s, run without drawing so that it comes out the same every time, with what moved
/// along the car written out, and how the front wheels stand afterwards.
fn crash_numbers(ctx: &mut Context, name: &str, car: usize, gap: f32) {
    crash_scene(ctx, car, gap);
    let [beam0, bulkhead0, seat0, floor0] = MEASURED.map(|p| part_at(ctx, p).unwrap_or(Vec3::ZERO));
    let mut worst = 0.0f32;
    for _ in 0..(360 + (gap / 14.0 * 60.0) as usize) {
        ctx.step_physics(FIXED_DT);
        let floor = ctx.cars[0].parts.iter().find(|p| p.name == "floor pan").and_then(|p| ctx.objects.get(p.object)).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
        worst = worst.max(floor.map_or(0.0, |b| (-b.linear_velocity.z).max(0.0)));
    }
    let [beam, bulkhead, seat, floor] = MEASURED.map(|p| part_at(ctx, p).unwrap_or(Vec3::ZERO));
    // lengths along the car in mm, from the floor pan
    let along = |a: Vec3, b: Vec3| (a.z - b.z) * 1000.0;
    println!("{name}: 14 m/s into a block {gap} m ahead");
    println!("  beam to floor {:.0} -> {:.0} mm: front crushed {:.0} mm", along(beam0, floor0), along(beam, floor), along(beam0, floor0) - along(beam, floor));
    println!("  bulkhead moved back {:.0} mm, driver's seat {:.0} mm; floor pan ended {:.1} m from where it started along z, rebounded at {:.1} m/s", along(bulkhead0, floor0) - along(bulkhead, floor), along(seat0, floor0) - along(seat, floor), floor.z - floor0.z, worst);
    if let Some(read) = ctx.cars[0].drive_readout(ctx) {
        let degrees = |w: usize| (read.alignment[w].toe.to_degrees(), read.alignment[w].camber.to_degrees());
        println!("  front left toe {:.2} camber {:.2}, front right toe {:.2} camber {:.2} (degrees)", degrees(0).0, degrees(0).1, degrees(1).0, degrees(1).1);
        println!("  wheels missing {:?}, punctured {:?}, bent rims {:?}", read.wheel_missing, read.tire_punctured, read.bent_rim);
    }
    println!("  damage: {}", ctx.cars[0].damage_report(ctx).join(", "));
}

impl Gallery {
    /// The same hit seen as it crushes, from above once it's still, and from the front.
    fn crash(&mut self, ctx: &mut Context, car: usize, phase: usize) {
        let name = CAR_NAMES[car];
        match phase {
            0 => {
                crash_scene(ctx, car, 8.0);
                for _ in 0..42 {
                    ctx.step_physics(FIXED_DT);
                }
                super::look_at(ctx, Vec3::new(5.5, 1.3, 5.0), Vec3::new(0.0, 0.5, 6.3));
                ctx.renderer.screenshot(self.dir.join(format!("{name}-crash-1-crush.bmp")));
            }
            1 => {
                for _ in 0..240 {
                    ctx.step_physics(FIXED_DT);
                }
                super::look_at(ctx, Vec3::new(0.01, 7.0, 5.5), Vec3::new(0.0, 0.5, 5.5));
                ctx.renderer.screenshot(self.dir.join(format!("{name}-crash-2-top.bmp")));
            }
            _ => {
                super::look_at(ctx, Vec3::new(3.0, 1.2, 3.3), Vec3::new(0.0, 0.5, 6.3));
                ctx.renderer.screenshot(self.dir.join(format!("{name}-crash-3-front.bmp")));
            }
        }
    }
}
