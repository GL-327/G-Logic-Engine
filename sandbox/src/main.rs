mod arsenal;
mod brawl;
mod closeups;
mod clothes;
mod cost;
mod crowd;
mod bleeding;
mod drive_test;
mod feel;
mod fallen;
mod fight;
mod glass;
mod hands;
mod health;
mod hud;
mod hurting;
mod motoring;
mod moving;
mod panel;
mod playtest;
mod powershots;
mod bodies;
mod who;
mod portraits;
mod range;
mod shooting;
mod shop;
mod smash;
mod still;
mod street;
mod town;
mod track;
mod tracks;
mod trials;
mod visit;
mod volume;
mod wounds;
mod xray;

use glengine::glam::{Mat4, Quat, Vec2, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::{Material, PointLight};
use glengine::{anatomy_slice, Action, Build, GUNS, R556, dress, hold, GAMBESON, HOSE, TROUSERS, SHIRT, SHOES, brick_wall, crash_car, fit_out, fixture_near, Fixture, glass_window, metal_bar, spawn_human, spawn_item, stone_cottage, Context, Intent, ItemKind, Player, Destructible, Game, KeyCode, Metal, Mortar, MouseButton, PowerMove, Powers, Slashing, BLUE_LIAS, HAM_STONE};
use std::f32::consts::{FRAC_PI_2, PI};

const HELP: &str = "playing: WASD walk, Shift run, Ctrl or C crouch | mouse look | Tab: spawn anything | LMB: punch, fire, or hold and move the mouse to swing | Space: kick | RMB: guard, aim, or turn the weapon in your hands | M: switch simple/complex slashing | E: pick up | X: drop | R: reload | T: slow motion | P: last shot | J or F2: health overlay | Y: wound paths | Z: jump | V: get back up | F6: sound off and on | F7, F8: volume | G: grab, tap or hold | I: Infinity on or off | [ and ]: switch power (pick one in the Tab panel to use it: hold LMB to charge, release to fire; RMB steers Blue) | F1: fly or play
\nflying: click: grab mouse | WASD/space/ctrl: fly | LMB: fire | 1-9 0 -: pick a gun | P: print what the last shot did | RMB: cannonball | Q: rocket | C: crash car | arrows: drive it | \
G: person | K: anatomy cross-sections | V: sword | B: axe | H: window | T: slow motion | F: crate | R: reset | F6: sound off and on | F7, F8: volume | F12: screenshot";

const WINDOW_CENTER: Vec3 = Vec3::new(-4.1, 1.42, 1.5);
const TEMPERED_CENTER: Vec3 = Vec3::new(-5.6, 1.42, 1.5);
const COTTAGE: Vec3 = Vec3::new(-8.35, 0.0, -4.5);
/// A spare garden wall down the east yard for the smoke test to throw things at.
const TEST_WALL: Vec3 = Vec3::new(7.6, 0.0, -3.5);
const DUMMY: Vec3 = Vec3::new(2.0, 0.0, 2.2);
const SECOND: Vec3 = Vec3::new(1.6, 0.0, 0.0);
/// A third, left alone until a rifle round in the chest, to see the wound close up.
const THIRD: Vec3 = Vec3::new(-1.8, 0.0, 0.0);
/// What people wear in the street: a linen shirt, wool hose and turnshoes.
const CLOTHES: [glengine::Garment; 3] = [SHIRT, TROUSERS, SHOES];
/// Where the anatomy cross-sections are laid out, behind the default view.
const ATLAS: Vec3 = Vec3::new(-4.0, 0.0, 25.0);
/// Momentum (N·s) behind a one-handed sword cut and a two-handed axe blow. The sword stops at a
/// spine; the axe goes through.
const SWORD: f32 = 30.0;
const AXE: f32 = 90.0;
/// T cycles through these. The slowest is 1000x, enough to watch cracks run across a pane.
const TIME_SCALES: [f32; 4] = [1.0, 0.2, 0.02, 0.001];

#[derive(Default)]
struct TestGround {
    wounds: Vec<wounds::PendingWound>,
    brawl: Option<brawl::Brawl>,
    strangers: brawl::Strangers,
}

#[derive(Default)]
struct Sandbox {
    /// `--smoke <dir>`: runs the crash test on a timer, saves frames, quits.
    smoke: Option<std::path::PathBuf>,
    smoke_stage: usize,
    frames: u32,
    /// Wall-clock seconds, for fps. `ctx.time` runs slow during the slow-motion part.
    real_time: f32,
    shots: u32,
    car: Option<glengine::ObjectId>,
    /// The anatomy cross-sections, once laid out: where to look at each from, and what it is.
    atlas: Vec<(Vec3, Vec3, &'static str)>,
    atlas_view: usize,
    /// `--anatomy <dir>`: saves a picture of every cross-section, then quits.
    atlas_shots: Option<std::path::PathBuf>,
    /// `--gore <dir>`: hits the gore dummy with everything in turn, saves frames, quits.
    gore: Option<std::path::PathBuf>,
    /// `--glass <dir>`: shoots house and car windows, saves frames, quits.
    glass: Option<glass::Glass>,
    /// `--wreck <dir>`: knocks the cottage about, saves frames, quits.
    wreck: Option<std::path::PathBuf>,
    /// `--tour <dir>`: pictures of the street with nothing going on, then quits.
    tour: Option<std::path::PathBuf>,
    /// `--range <dir>`: every gun at every target, then quits.
    range: Option<(std::path::PathBuf, Option<range::Range>)>,
    /// `--trials`: people put through it, then quits.
    trials: Option<trials::Trials>,
    /// The longest frame so far, in seconds of wall-clock time.
    worst_frame: f32,
    /// How many of each person's injuries `--gore` has printed so far.
    reported: Vec<usize>,
    /// Which of `GUNS` is in hand, and seconds until it can fire again.
    gun: usize,
    cycling: f32,
    last_shot: Option<usize>,
    last_frame: Option<std::time::Instant>,
    walkers: Option<street::Walkers>,
    /// The world the game's played in.
    shop: Option<shop::Shop>,
    visit: Option<visit::Visit>,
    smash: Option<smash::Smash>,
    town: Option<town::Town>,
    feel: Option<feel::Feel>,
    hands: Option<hands::Hands>,
    closeups: Option<closeups::Closeups>,
    views: Option<closeups::Views>,
    tracks: Option<tracks::Tracks>,
    cost: Option<cost::Cost>,
    fight: Option<fight::Fight>,
    shooting: Option<shooting::Shooting>,
    moving: Option<moving::Moving>,
    /// Whose body it is, when it's not just a camera flying about.
    player: Option<Player>,
    panel: bool,
    /// The panel's page for who "person" puts down, and who that is.
    choosing: bool,
    who: who::Who,
    normal_game: bool,
    by_hand: bool,
    volume: volume::Volume,
    test_ground: Option<TestGround>,
    track: Option<track::Track>,
    start_track: bool,
    track_benchmark: Option<std::path::PathBuf>,
    health: health::Overlay,
    health_frame: bool,
    chase: bool,
    play_test: Option<playtest::PlayTest>,
    brawl: Option<brawl::Brawl>,
    portraits: Option<portraits::Portraits>,
    bodies: Option<bodies::Bodies>,
    who_pictures: Option<who::Pictures>,
    clothes: Option<clothes::Clothes>,
    wounds: Option<wounds::Wounds>,
    xray: Option<xray::Xray>,
    bleeding: Option<bleeding::Bleeding>,
    powers: Powers,
    power_shots: Option<powershots::PowerShots>,
    arsenal: Option<arsenal::Arsenal>,
}

impl Game for Sandbox {
    /// Every mode that runs by itself and quits, unless `GLENGINE_SHOW` is set to watch one.
    fn hidden(&self) -> bool {
        (!self.normal_game || self.visit.is_some() || self.smash.is_some() || self.town.is_some() || self.feel.is_some() || self.hands.is_some()) && std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn played(&self) -> bool {
        self.by_hand
    }

    fn start(&mut self, ctx: &mut Context) {
        if self.brawl.is_some() {
            return;
        }
        if let Some(xray) = &mut self.xray {
            build_plain(ctx);
            xray.start(ctx);
            return;
        }
        if let Some(bleeding) = &mut self.bleeding {
            build_plain(ctx);
            bleeding.start(ctx);
            return;
        }
        if self.start_track {
            self.track = Some(track::Track::enter(ctx, self.track_benchmark.take()));
            return;
        }
        // the laptop draws the scene at three-quarters size: this gives its picture, though not its speed, on a
        // better card
        if let Some(scale) = std::env::var("GLENGINE_SCALE").ok().and_then(|scale| scale.parse().ok()) {
            ctx.renderer.set_render_scale(scale);
        }
        // pictures and timings that are compared come out the same every run, from the first frame, the town
        // they're taken in included
        if self.closeups.is_some() || self.views.is_some() || self.tracks.is_some() || self.cost.is_some() || self.shooting.is_some() || self.wreck.is_some() || self.wounds.is_some() || self.portraits.is_some() || self.bodies.is_some() || self.who_pictures.is_some() || self.clothes.is_some() || self.atlas_shots.is_some() {
            ctx.repeat(1, 2);
        }
        // a fight given a seed plays out the same every run, a step of the world a frame as at 60 frames a second
        if let Some(seed) = self.fight.as_ref().and_then(|fight| fight.seed) {
            ctx.repeat(seed, 1);
        }
        // the arsenal runs a step of the world a frame, as at 60 frames a second: a 40 kg gun in two hands is held by what the
        // hands do each frame, and frames of a few milliseconds are not what it's played at
        if self.arsenal.is_some() {
            ctx.repeat(1, 1);
        }
        if self.moving.is_some() {
            ctx.repeat(1, 1);
            return;
        }
        // these stand their own people on bare ground
        if self.closeups.is_some() || self.tracks.is_some() || self.cost.as_ref().is_some_and(|cost| !cost.town()) {
            return;
        }
        println!("{HELP}\nDriving: {}", motoring::DRIVE_HELP);
        if self.normal_game {
            if self.visit.is_some() || self.smash.is_some() || self.town.is_some() || self.feel.is_some() || self.hands.is_some() {
                ctx.repeat(1, 1);
                ctx.pretend_grabbed();
            }
            self.enter_shop(ctx);
            if let Some(town) = &mut self.town {
                town.fill(ctx);
            }
            return;
        }
        build_level(ctx);
        self.walkers = Some(street::build(ctx));
        // start at the far end of the street looking up it, so the houses and the park are the first thing seen
        look_at(ctx, Vec3::new(1.2, 2.4, 54.0), Vec3::new(1.0, 1.6, 20.0));
        if self.smoke.is_some() {
            // the first shot is timed to a fraction of a millisecond, so start slowed right down
            ctx.time_scale = 0.001;
        }
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if let Some(visit) = &mut self.visit {
            match visit.play(ctx, self.player.as_ref().map(|p| p.human)) {
                Some(wanted) => wanted.into_iter().for_each(|entry| self.choose(ctx, entry, true)),
                None => {
                    // the same script doesn't come to the same every time, and what it costs goes by this
                    let wounds: usize = ctx.humans.iter().map(|human| human.injuries.len()).sum();
                    println!("{wounds} wounds on {} people, {} marks", ctx.humans.len(), ctx.gore.decals(&ctx.world).len());
                    println!("{}", ctx.timings.report());
                    return ctx.quit();
                }
            }
        }
        if let Some(smash) = &mut self.smash {
            match smash.play(ctx, self.player.as_ref()) {
                Some(wanted) => wanted.into_iter().for_each(|entry| self.choose(ctx, entry, true)),
                None => return ctx.quit(),
            }
        }
        if let Some(town) = &mut self.town {
            match town.play(ctx, &mut self.player, dt) {
                Some(wanted) => wanted.into_iter().for_each(|entry| self.choose(ctx, entry, true)),
                None => return ctx.quit(),
            }
        }
        if let Some(feel) = &mut self.feel {
            match feel.play(ctx, self.player.as_ref().map(|p| p.human)) {
                Some(wanted) => wanted.into_iter().for_each(|entry| self.choose(ctx, entry, true)),
                None => return ctx.quit(),
            }
        }
        if let Some(hands) = &mut self.hands {
            match hands.play(ctx, self.player.as_ref().map(|p| p.human)) {
                Some(wanted) => wanted.into_iter().for_each(|entry| self.choose(ctx, entry, true)),
                None => return ctx.quit(),
            }
        }
        self.health_frame = false;
        if let Some(xray) = &mut self.xray {
            self.health_frame = true;
            xray.update(ctx, &mut self.health);
            return;
        }
        if let Some(bleeding) = &mut self.bleeding {
            self.health_frame = true;
            bleeding.update(ctx, &mut self.health);
            return;
        }
        if let Some(brawl) = &mut self.brawl {
            if !brawl.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(arsenal) = &mut self.arsenal {
            if !arsenal.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(moving) = &mut self.moving {
            if !moving.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(tracks) = &mut self.tracks {
            if !tracks.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(closeups) = &mut self.closeups {
            if !closeups.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(cost) = self.cost.as_mut().filter(|cost| !cost.town()) {
            if !cost.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(dir) = self.atlas_shots.clone() {
            // a frame to settle on each view, then its picture
            self.frames += 1;
            if self.atlas.is_empty() {
                self.atlas = anatomy_atlas(ctx);
            }
            let Some(&(eye, target, name)) = self.atlas.get(self.frames as usize / 2) else { return ctx.quit() };
            look_at(ctx, eye, target);
            if self.frames % 2 == 1 {
                ctx.renderer.screenshot(dir.join(format!("anatomy_{:02}_{name}.bmp", self.frames / 2)));
            }
            return;
        }
        if let Some(walkers) = &mut self.walkers {
            walkers.update(ctx, dt);
        }
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, self.player.as_ref().map(|p| p.human));
            let wide = ctx.window().inner_size().width as f32;
            shop.bill.draw(ctx, wide);
            shop.people.draw(ctx, wide);
        }
        let now = std::time::Instant::now();
        if let Some(last) = self.last_frame.replace(now) {
            self.worst_frame = self.worst_frame.max((now - last).as_secs_f32());
        }
        self.frames += 1;
        self.real_time += dt;
        if let Some(fight) = &mut self.fight {
            if !fight.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(shooting) = &mut self.shooting {
            if !shooting.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(dir) = self.gore.clone() {
            self.gore_test(ctx, &dir);
            return;
        }
        if let Some(test) = &mut self.glass {
            if !test.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some((dir, range)) = &mut self.range {
            if !range.get_or_insert_with(|| range::Range::build(ctx)).update(ctx, dir) {
                ctx.quit();
            }
            return;
        }
        if let Some(wounds) = &mut self.wounds {
            if !wounds.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(views) = &mut self.views {
            if !views.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(cost) = &mut self.cost {
            if !cost.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(clothes) = &mut self.clothes {
            if !clothes.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(portraits) = &mut self.portraits {
            if !portraits.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(bodies) = &mut self.bodies {
            if !bodies.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(pictures) = &mut self.who_pictures {
            if !pictures.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(test) = &mut self.power_shots {
            if !test.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(test) = &mut self.play_test {
            if !test.update(ctx, dt) {
                ctx.quit();
            }
            return;
        }
        if let Some(trials) = &mut self.trials {
            if !trials.update(ctx) {
                ctx.quit();
            }
            return;
        }
        if let Some(dir) = self.tour.clone() {
            self.tour(ctx, &dir);
            return;
        }
        if let Some(dir) = self.wreck.clone() {
            self.wreck_test(ctx, &dir);
            return;
        }
        if let Some(dir) = self.smoke.clone() {
            self.smoke_test(ctx, &dir);
            return;
        }
        if ctx.input.key_pressed(KeyCode::F12) {
            self.shots += 1;
            let path = format!("screenshot_{:03}.bmp", self.shots);
            ctx.renderer.screenshot(&path);
            println!("saved {path}");
        }
        self.volume.update(ctx, dt);
        if let Some(ground) = &mut self.test_ground {
            ground.wounds.retain_mut(|wound| wound.update(ctx));
            if ground.brawl.as_mut().is_some_and(|brawl| !brawl.update(ctx, dt)) {
                ground.brawl = None;
            }
            ground.strangers.update(ctx, dt, self.player.as_ref().map(|p| p.human));
        }
        self.health_frame = true;
        ctx.extra_particles.extend(self.powers.particles());
        ctx.extra_lights.extend(self.powers.lights());
        if ctx.input.key_pressed(KeyCode::Tab) {
            self.panel = !self.panel;
            ctx.grab_cursor(!self.panel);
        }
        if self.panel {
            if ctx.input.key_pressed(KeyCode::KeyM) {
                if let Some(player) = &mut self.player {
                    player.toggle_slashing();
                }
            }
            if self.choosing {
                match self.who.draw(ctx) {
                    Some(who::Asked::Spawn) => self.who.put_down(ctx),
                    Some(who::Asked::Become) => {
                        if let Some(mut old) = self.player.take() {
                            old.drop_it(ctx);
                        }
                        self.player = Some(self.who.become_them(ctx));
                        self.choosing = false;
                    }
                    Some(who::Asked::Back) => self.choosing = false,
                    None => {}
                }
            } else if let Some((entry, have)) = panel::draw(ctx, self.normal_game, self.test_ground.is_some(), self.track.is_some(), self.powers.active.then_some(self.powers.selected)) {
                self.choose(ctx, entry, have);
            }
            if let Some(track) = &mut self.track {
                track.update(ctx, true);
            } else if let Some(player) = &mut self.player {
                player.update(ctx, Intent::default(), dt);
                use_powers(ctx, player, &mut self.powers, dt);
            }
            return;
        }
        if let Some(track) = &mut self.track {
            track.update(ctx, false);
            return;
        }
        if let Some(player) = &mut self.player {
            play(ctx, player, dt, &mut self.chase, self.health.on, &mut self.powers);
            if let Some(town) = &self.town {
                town.drive(ctx);
            }
            if let Some(hands) = &mut self.hands {
                hands.look(ctx, Some(player.human));
            }
            if ctx.input.key_pressed(KeyCode::F1) {
                self.choose(ctx, panel::Entry::Fly, true);
            }
            if !ctx.cursor_grabbed() && ctx.input.mouse_pressed(MouseButton::Left) {
                ctx.grab_cursor(true);
            } else if ctx.input.key_pressed(KeyCode::Escape) {
                ctx.grab_cursor(false);
            }
            return;
        }
        if ctx.input.key_pressed(KeyCode::F1) {
            self.choose(ctx, panel::Entry::Body, true);
            return;
        }
        if !ctx.cursor_grabbed() {
            if ctx.input.mouse_pressed(MouseButton::Left) {
                ctx.grab_cursor(true);
            }
            return;
        }
        if ctx.input.key_pressed(KeyCode::Escape) {
            ctx.grab_cursor(false);
            return;
        }

        fly_camera(ctx, dt);
        let eye = ctx.camera.position;
        let aim = ctx.camera.forward();
        let ahead = Vec3::new(eye.x + aim.x * 3.0, 0.0, eye.z + aim.z * 3.0);

        // 1 to 9, 0 and minus pick a gun
        const GUN_KEYS: [KeyCode; 11] = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
            KeyCode::Digit0,
            KeyCode::Minus,
        ];
        if let Some(gun) = GUN_KEYS.iter().position(|&k| ctx.input.key_pressed(k)) {
            self.gun = gun;
            println!("{}", GUNS[gun].name);
        }
        let gun = &GUNS[self.gun];
        self.cycling -= dt;
        let (pulled, every) = match gun.action {
            Action::Semi => (ctx.input.mouse_pressed(MouseButton::Left), 0.0),
            Action::Auto(rate) => (ctx.input.mouse_down(MouseButton::Left), 60.0 / rate),
            Action::Manual(time) => (ctx.input.mouse_pressed(MouseButton::Left), time),
            Action::Spooled(rate, _) => (ctx.input.mouse_down(MouseButton::Left), 60.0 / rate),
            Action::Tool(_) => (false, 0.0),
        };
        if pulled && self.cycling <= 0.0 {
            self.cycling = every;
            let muzzle = eye + aim * gun.grip_to_muzzle + ctx.camera.right() * 0.12 - Vec3::Y * 0.1;
            // sighted to meet where the camera looks 50 m out
            self.last_shot = Some(ctx.pull_trigger(gun, muzzle, eye + aim * 50.0 - muzzle, Vec3::ZERO));
        }
        if ctx.input.key_pressed(KeyCode::KeyP) {
            if let Some(shot) = self.last_shot.and_then(|s| ctx.shots.get(s)) {
                println!("{}", shot.report().join("\n"));
            }
        }
        if ctx.input.mouse_pressed(MouseButton::Right) {
            let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(eye + aim).with_velocity(aim * 35.0);
            ctx.spawn(ball, Material::STEEL);
        }
        if ctx.input.key_pressed(KeyCode::KeyQ) {
            if let Some(hit) = ctx.world.raycast(eye, aim, 200.0) {
                // about what an RPG-7 warhead carries, in about a kilogram of steel (an estimate)
                ctx.queue_explosion(hit.point + hit.normal * 0.2, 0.8);
                ctx.burst_casing(hit.point + hit.normal * 0.2, 0.8, 1.0);
            }
        }
        if ctx.input.key_pressed(KeyCode::KeyC) {
            launch_car(ctx);
        }
        if ctx.input.key_pressed(KeyCode::KeyG) {
            let person = spawn_human(ctx, ahead, ctx.camera.yaw + PI, 1.75, 75.0);
            dress(ctx, person, &CLOTHES);
        }
        if ctx.input.key_pressed(KeyCode::KeyK) {
            if self.atlas.is_empty() {
                self.atlas = anatomy_atlas(ctx);
                self.atlas_view = 0;
            }
            let (eye, target, name) = self.atlas[self.atlas_view % self.atlas.len()];
            self.atlas_view += 1;
            look_at(ctx, eye, target);
            println!("anatomy: {name}");
        }
        for (key, force) in [(KeyCode::KeyV, SWORD), (KeyCode::KeyB, AXE)] {
            if ctx.input.key_pressed(key) {
                swing(ctx, force);
            }
        }
        if ctx.input.key_pressed(KeyCode::KeyH) {
            glass_window(ctx, ahead + Vec3::Y * 1.3, 1.2, 1.0, ctx.camera.yaw, Destructible::glass());
        }
        if let Some(index) = ctx.cars.len().checked_sub(1) {
            motoring::controls(ctx, index, &mut self.chase, self.health.on);
            motoring::dashboard(ctx, index);
            let car = &mut ctx.cars[index];
            let held = |key| ctx.input.key_down(key) as i32 as f32;
            car.throttle = held(KeyCode::ArrowUp);
            car.brake = held(KeyCode::ArrowDown);
            car.steer = held(KeyCode::ArrowLeft) - held(KeyCode::ArrowRight);
        }
        if ctx.input.key_pressed(KeyCode::KeyT) {
            let next = TIME_SCALES.iter().position(|&s| s == ctx.time_scale).map_or(0, |i| (i + 1) % TIME_SCALES.len());
            ctx.time_scale = TIME_SCALES[next];
            println!("time scale {}", ctx.time_scale);
        }
        if ctx.input.key_pressed(KeyCode::KeyF) {
            let crate_ = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 500.0).with_position(eye + aim * 3.0);
            ctx.spawn_destructible(crate_, Material::WOOD, Destructible::wood());
        }
        if ctx.input.key_pressed(KeyCode::KeyR) {
            self.choose(ctx, panel::Entry::Reset, true);
        }
    }

    fn after_physics(&mut self, ctx: &mut Context) {
        if !self.health_frame {
            return;
        }
        let start = std::time::Instant::now();
        self.health.draw(ctx, self.player.as_ref().map(|p| p.human));
        ctx.timings.health += start.elapsed().as_secs_f32();
    }
}

/// A frame of being someone: what the keys and mouse ask of them, and what's on the screen meanwhile.
fn play(ctx: &mut Context, player: &mut Player, dt: f32, chase: &mut bool, health_open: bool, powers: &mut Powers) {
    let prompt = work_controls(ctx, player, dt, chase, health_open, powers);
    let hint = "Tab spawn anything    LMB swing or fire    RMB aim or guard    E pick up    G grab    X drop    R reload    Z jump    [ ] powers    F1 fly    F6 sound off    F7 F8 volume";
    hud::draw(ctx, player, prompt, if player.driving.is_some() { "" } else { hint }, powers);
}

/// Has them do what the keys and mouse ask for, and says which key would do something now and what.
fn work_controls(ctx: &mut Context, player: &mut Player, dt: f32, chase: &mut bool, health_open: bool, powers: &mut Powers) -> Option<(&'static str, String)> {
    let held = |key| ctx.input.key_down(key) as i32 as f32;
    let mouse = ctx.input.mouse_delta * 0.0022 * ctx.cursor_grabbed() as i32 as f32;
    let (left, right) = (ctx.input.mouse_pressed(MouseButton::Left), ctx.input.mouse_down(MouseButton::Right));
    let by_hand = ctx.input.key_down(KeyCode::AltLeft);
    if ctx.input.key_pressed(KeyCode::KeyM) {
        player.toggle_slashing();
    }
    let complex = player.slashing == Slashing::Complex;
    // with a power picked, the left button charges it instead of punching or swinging
    let casting = powers.active && ctx.cursor_grabbed();
    // with something in a bare hand, the left button throws it
    let grabs = player.grabs(ctx);
    // a mop, or paper off the shelf in a bare hand, is rubbed on what's looked at and not swung or thrown
    let paper = ctx.grabbed(player.human).and_then(|(id, _)| ctx.goods(ctx.objects.get(id)?.goods? as usize)).is_some_and(|goods| ["Kitchen Roll", "Toilet", "Tissue", "Cloth", "Wipes"].iter().any(|n| goods.name.contains(n)));
    let mops = player.has_mop() || paper;
    let wipes = mops && ctx.cursor_grabbed() && ctx.input.mouse_down(MouseButton::Left) && !casting;
    let intent = Intent {
        walk: Vec2::new(held(KeyCode::KeyD) - held(KeyCode::KeyA), held(KeyCode::KeyW) - held(KeyCode::KeyS)),
        run: ctx.input.key_down(KeyCode::ShiftLeft),
        crouch: ctx.input.key_down(KeyCode::ControlLeft) || ctx.input.key_down(KeyCode::KeyC),
        mouse: Vec2::new(mouse.x, -mouse.y),
        cut: ctx.cursor_grabbed() && left && !right && !by_hand && !complex && !casting && !mops,
        thrust: ctx.cursor_grabbed() && left && right && !by_hand && !complex && !casting,
        swing: ctx.cursor_grabbed() && ctx.input.mouse_down(MouseButton::Left) && (complex || by_hand) && !casting && !mops,
        aim: right && glengine::gadget_of(player.held).is_none(),
        pulled: ctx.input.mouse_pressed(MouseButton::Left) && ctx.cursor_grabbed() && !casting,
        trigger: ctx.input.mouse_down(MouseButton::Left) && !casting,
        strike: if ctx.cursor_grabbed() && ctx.input.key_pressed(KeyCode::Space) {
            Some(glengine::Strike::Kick)
        } else if ctx.cursor_grabbed() && ctx.input.mouse_pressed(MouseButton::Left) && !casting && !grabs {
            Some(glengine::Strike::Punch)
        } else {
            None
        },
        hands: if ctx.input.mouse_down(MouseButton::Right) || casting && ctx.input.mouse_down(MouseButton::Left) { glengine::Hands::Guard } else { glengine::Hands::Free },
        grab: ctx.input.key_down(KeyCode::KeyG),
        throw: grabs && !casting && !paper && ctx.cursor_grabbed() && ctx.input.mouse_pressed(MouseButton::Left),
        hold_out: if grabs { ctx.input.scroll * 0.06 } else { 0.0 },
        glance: None,
    };
    if let Some(car) = player.driving {
        motoring::at_the_wheel(ctx, player, car, dt);
        if player.driving.is_some() {
            motoring::controls(ctx, car, chase, health_open);
            motoring::dashboard(ctx, car);
        }
        player.update(ctx, intent, dt);
        use_powers(ctx, player, powers, dt);
        return None;
    }
    if ctx.input.key_pressed(KeyCode::KeyX) {
        player.drop_it(ctx);
    }
    if ctx.cursor_grabbed() && ctx.input.key_pressed(KeyCode::KeyZ) {
        player.jump(ctx);
    }
    if ctx.input.key_pressed(KeyCode::KeyV) {
        player.get_up(ctx);
    }
    if ctx.input.key_pressed(KeyCode::KeyI) {
        powers.infinity_active ^= true;
    }
    for (key, next) in [(KeyCode::BracketLeft, false), (KeyCode::BracketRight, true)] {
        if ctx.input.key_pressed(key) {
            powers.select(if next { powers.selected.next() } else { powers.selected.prev() });
            powers.active = true;
        }
    }
    if ctx.input.key_pressed(KeyCode::Backslash) {
        powers.select(powers.selected.other_set());
        powers.active = true;
    }
    let car = motoring::outside(ctx, player);
    let near = player.in_reach(ctx).filter(|_| player.driving.is_none());
    if let Some(item) = near.filter(|_| ctx.input.key_pressed(KeyCode::KeyE)) {
        player.take(ctx, item);
    }
    if ctx.input.key_pressed(KeyCode::KeyR) {
        if let Some(ItemKind::Gun(gun)) = player.held.map(|h| h.kind) {
            player.rounds = gun.magazine;
        }
    }
    if ctx.input.key_pressed(KeyCode::KeyT) {
        ctx.time_scale = if ctx.time_scale < 1.0 { 1.0 } else { 0.1 };
    }
    if ctx.input.key_pressed(KeyCode::KeyP) {
        if let Some(shot) = player.last_shot.and_then(|s| ctx.shots.get(s)) {
            println!("{}", shot.report().join("\n"));
        }
    }
    if wipes {
        player.wipe(ctx);
    }
    player.update(ctx, intent, dt);
    let grabbed = ctx.cursor_grabbed();
    let stash = ctx.stash_near(ctx.camera.position, ctx.camera.forward()).filter(|_| car.is_none() && !player.is_down(ctx));
    if let Some(stash) = stash.filter(|_| ctx.input.key_pressed(KeyCode::KeyF)) {
        ctx.work_stash(stash, player.human);
    }
    player.work_tool(ctx, glengine::ToolInput {
        primary: grabbed && ctx.input.mouse_down(MouseButton::Left),
        primary_pressed: grabbed && ctx.input.mouse_pressed(MouseButton::Left),
        secondary_pressed: grabbed && ctx.input.mouse_pressed(MouseButton::Right),
        reload_pressed: ctx.input.key_pressed(KeyCode::KeyR),
        wheel: if grabbed { ctx.input.scroll } else { 0.0 },
        flick: intent.mouse.length() / dt.max(1e-3),
    });
    use_powers(ctx, player, powers, dt);
    let fixture = fixture_near(ctx, ctx.camera.position, ctx.camera.forward()).filter(|_| car.is_none() && stash.is_none());
    if let Some(fixture) = fixture.filter(|_| ctx.input.key_pressed(KeyCode::KeyF)) {
        fixture.work(ctx);
    }
    match (near, &car, fixture) {
        _ if player.is_down(ctx) => Some(("V", "Get back up".into())),
        _ if stash.is_some() => stash.map(|s| ("F", ctx.stash_says(s, player.human))),
        (None, None, Some(fixture)) => Some(("F", fixture.says(ctx))),
        (Some(item), ..) => Some(("E", item.kind.name())),
        // a car says which key itself
        (None, Some(car), _) => Some(("", car.clone())),
        _ if player.grabs(ctx) => Some(("G", if paper { "Let go    LMB wipe with it" } else { "Let go    LMB throw it" }.into())),
        _ => player.grabbable(ctx).map(|thing| ("G", if thing.name.is_empty() { "Grab".into() } else { format!("Grab {}", thing.name) })),
    }
}

/// Works whatever power is picked for this frame, with the sound the engine has.
fn use_powers(ctx: &mut Context, player: &Player, powers: &mut Powers, dt: f32) {
    let sound = ctx.sound.clone();
    powers.update(ctx, player, sound.as_deref(), dt);
}

impl Sandbox {
    /// Builds the shop and stands the player in the mall, looking in through its doors.
    fn enter_shop(&mut self, ctx: &mut Context) {
        self.shop = Some(shop::build(ctx));
        let (eye, target) = self.visit.as_ref().and_then(|v| v.from).unwrap_or(shop::START);
        look_at(ctx, eye, target);
        self.choose(ctx, panel::Entry::Body, true);
    }

    fn clear_scene(&mut self, ctx: &mut Context) {
        self.player = None;
        self.track = None;
        self.walkers = None;
        self.shop = None;
        self.car = None;
        self.last_shot = None;
        self.atlas.clear();
        self.powers.reset(ctx);
        ctx.clear();
        ctx.lights.clear();
    }

    /// Does what was picked from the panel.
    fn choose(&mut self, ctx: &mut Context, entry: panel::Entry, have: bool) {
        match (entry, &mut self.player) {
            (panel::Entry::Item(kind), Some(player)) if have => {
                let at = ctx.camera.position + ctx.camera.forward() * 0.6;
                let item = spawn_item(ctx, kind, at, Quat::IDENTITY);
                player.take(ctx, item);
            }
            // left, the page to choose who; right, whoever was chosen last, ahead
            (panel::Entry::Person, _) if have => {
                self.choosing = true;
                glengine::prepare(self.who.build, &self.who.garments());
            }
            (panel::Entry::Person, _) => self.who.put_down(ctx),
            (panel::Entry::Speed(speed), _) => ctx.time_scale = speed,
            (panel::Entry::Power(power), _) => {
                self.powers.select(power);
                self.powers.active = true;
                // picking Infinity turns it on, since clicking has nothing else to do for it
                self.powers.infinity_active |= power == PowerMove::LimitlessInfinity;
            }
            (panel::Entry::PowersOff, _) => self.powers.active = false,
            (panel::Entry::Slashing(slashing), Some(player)) => player.set_slashing(slashing),
            (panel::Entry::Health, _) => self.health.on ^= true,
            (panel::Entry::Fly, player) => {
                if let Some(mut player) = player.take() {
                    player.drop_it(ctx);
                    ctx.camera.position += Vec3::Y * 0.6 - ctx.camera.forward();
                    ctx.renderer.set_hidden_head_meshes(None, None);
                }
            }
            (panel::Entry::Body, player) => {
                let at = ctx.camera.position + ctx.camera.forward().with_y(0.0) * 0.5;
                let ground = ctx.world.raycast(at, Vec3::NEG_Y, 100.0).map_or(at.with_y(0.0), |hit| hit.point);
                if let Some(mut old) = player.take() {
                    old.drop_it(ctx);
                }
                // the man someone is until they choose otherwise, at the height and weight the player always was
                let new = Player::spawn_as(ctx, ground, ctx.camera.yaw, 1.78, 80.0, Build::FIT_MAN);
                dress(ctx, new.human, &CLOTHES);
                new.train(ctx);
                self.player = Some(new);
            }
            (panel::Entry::GoToTrack, _) => {
                self.clear_scene(ctx);
                self.test_ground = None;
                self.panel = false;
                self.track = Some(track::Track::enter(ctx, None));
            }
            (panel::Entry::Reset, _) if self.track.is_some() => {
                self.track.as_mut().unwrap().rebuild(ctx);
            }
            (panel::Entry::GoToPlain, _) => {
                self.clear_scene(ctx);
                self.test_ground = Some(TestGround::default());
                build_plain(ctx);
                look_at(ctx, Vec3::new(0.0, 1.6, 6.0), Vec3::Y);
            }
            (panel::Entry::ClearGround | panel::Entry::Reset, _) if self.test_ground.is_some() => {
                self.clear_scene(ctx);
                self.test_ground = Some(TestGround::default());
                build_plain(ctx);
            }
            (panel::Entry::Reset | panel::Entry::BackToShop, _) => {
                self.clear_scene(ctx);
                self.test_ground = None;
                self.enter_shop(ctx);
            }
            (panel::Entry::Wound(name), _) => {
                if let Some(ground) = &mut self.test_ground {
                    let yaw = ctx.camera.yaw;
                    let at = ctx.camera.position.with_y(0.0) + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 4.5;
                    ground.wounds.extend(wounds::PendingWound::spawn(ctx, name, at, yaw));
                }
            }
            (panel::Entry::Brawl, _) => {
                if let Some(ground) = &mut self.test_ground {
                    let yaw = ctx.camera.yaw;
                    let at = ctx.camera.position.with_y(0.0) + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 9.0;
                    ground.brawl.get_or_insert_with(|| brawl::Brawl::on_ground(at, yaw, ctx.time));
                }
            }
            (panel::Entry::Law, _) => {
                if let Some(shop) = &mut self.shop {
                    shop.people.law = !shop.people.law;
                }
            }
            (panel::Entry::ArmedWalker | panel::Entry::HostileWalker, _) => {
                if let Some(ground) = &mut self.test_ground {
                    let yaw = ctx.camera.yaw;
                    let at = ctx.camera.position.with_y(0.0) + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 8.0;
                    ground.strangers.spawn(ctx, at, yaw + PI, matches!(entry, panel::Entry::HostileWalker));
                }
            }
            _ => panel::spawn(ctx, entry),
        }
    }

    /// A sword at the neck, an axe through the thighs, a rifle round into the chest, a cannonball
    /// into what's left and a rocket at the feet, with a picture after each.
    /// Prints what's happened to everyone since last time, and how they're doing.
    fn report(&mut self, ctx: &Context) {
        self.reported.resize(ctx.humans.len(), 0);
        for (i, human) in ctx.humans.iter().enumerate() {
            let new = &human.injury_report()[self.reported[i]..];
            if new.is_empty() {
                continue;
            }
            self.reported[i] = human.injuries.len();
            let v = &human.vitals;
            let state = if !v.alive { "dead" } else if !v.conscious { "unconscious" } else { "conscious" };
            println!(
                "person {i}: {state}, {:.0}% of blood lost, {:.0} mmHg, bleeding {:.0} mL/s, breathing {:.0}%, legs {:?}, grip {:.1?}",
                v.blood_lost() * 100.0,
                v.pressure,
                v.bleeding().max(0.0),
                v.breathing * 100.0,
                human.legs,
                human.grip
            );
            for line in new.iter().take(14) {
                println!("  {line}");
            }
            if new.len() > 14 {
                println!("  and {} more", new.len() - 14);
            }
        }
    }

    fn gore_test(&mut self, ctx: &mut Context, dir: &std::path::Path) {
        const MARKS: [f32; 16] = [0.3, 0.5, 0.8, 1.0, 1.6, 2.0, 2.6, 3.0, 3.8, 4.5, 5.5, 6.0, 6.6, 8.2, 8.6, 9.0];
        if self.smoke_stage >= MARKS.len() || ctx.time < MARKS[self.smoke_stage] {
            return;
        }
        let stage = self.smoke_stage;
        self.smoke_stage += 1;
        let timer = std::time::Instant::now();
        let shot = |ctx: &mut Context, name: &str| ctx.renderer.screenshot(dir.join(format!("gore_{name}.bmp")));
        if stage.is_multiple_of(2) && stage > 0 {
            self.report(ctx);
        }
        let overview = |ctx: &mut Context| look_at(ctx, DUMMY + Vec3::new(0.9, 1.3, 2.2), DUMMY + Vec3::Y * 0.95);
        match stage {
            0 => {
                overview(ctx);
                shot(ctx, "0_start");
                // a second one to the side, for a blow that breaks a leg without cutting it
                // the second in a gambeson, to see what padding takes out of a blow
                let second = spawn_human(ctx, DUMMY + SECOND, 0.0, 1.75, 75.0);
                dress(ctx, second, &[GAMBESON, HOSE, SHOES]);
                let third = spawn_human(ctx, DUMMY + THIRD, 0.0, 1.75, 75.0);
                dress(ctx, third, &CLOTHES);
            }
            1 => {
                look_at(ctx, DUMMY + Vec3::new(0.0, 1.47, 1.1), DUMMY + Vec3::Y * 1.47);
                swing(ctx, SWORD);
            }
            2 => {
                overview(ctx);
                shot(ctx, "1_sword");
            }
            3 => {
                look_at(ctx, DUMMY + Vec3::new(0.0, 0.6, 1.1), DUMMY + Vec3::Y * 0.6);
                swing(ctx, AXE);
                // a 4 kg iron ball at 30 m/s on the second one's left shin: enough to break it, not smash it
                let mace = Body::new_dynamic(Shape::sphere(0.05), 7640.0).with_position(DUMMY + SECOND + Vec3::new(0.09, 0.3, 1.0)).with_velocity(Vec3::NEG_Z * 30.0);
                ctx.spawn(mace, Material::STEEL);
            }
            4 => {
                overview(ctx);
                shot(ctx, "2_axe");
            }
            5 => {
                // the third, untouched so far, takes one in the chest
                let muzzle = DUMMY + THIRD + Vec3::new(0.3, 1.3, 3.0);
                ctx.fire(&R556, muzzle, DUMMY + THIRD + Vec3::new(0.03, 1.29, 0.0) - muzzle, 1.0);
                // and one through the left thigh, which should break the femur
                let low = DUMMY + SECOND + Vec3::new(0.12, 0.7, 3.0);
                ctx.fire(&R556, low, DUMMY + SECOND + Vec3::new(0.11, 0.7, 0.0) - low, 1.0);
                // close on the chest the moment the round goes in, before they flinch
                look_at(ctx, DUMMY + THIRD + Vec3::new(0.2, 1.4, 0.55), DUMMY + THIRD + Vec3::Y * 1.3);
                shot(ctx, "3_rifle");
            }
            6 => {
                overview(ctx);
                shot(ctx, "3b_after");
            }
            7 => {
                let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(DUMMY + Vec3::new(0.0, 0.8, 2.0)).with_velocity(Vec3::NEG_Z * 25.0);
                ctx.spawn(ball, Material::STEEL);
            }
            8 => shot(ctx, "4_cannonball"),
            9 => {
                ctx.queue_explosion(DUMMY + Vec3::new(0.3, 0.2, 0.5), 0.5);
                ctx.burst_casing(DUMMY + Vec3::new(0.3, 0.2, 0.5), 0.5, 0.7);
            }
            10 => shot(ctx, "5_rocket"),
            11 => {
                // 10-degree ramp leading into a flat gutter at a brick kerb, plus bare wood and gloss paint
                let slope = Quat::from_rotation_x(10.0_f32.to_radians());
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.04, 0.9))).with_position(Vec3::new(-1.0, 0.16, 6.0)).with_rotation(slope), Material::CONCRETE);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.08, 0.06))).with_position(Vec3::new(-1.0, 0.08, 7.02)), Material::BRICK);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.7, 0.03, 0.7))).with_position(Vec3::new(1.2, 0.03, 6.2)), Material::WOOD);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.45, 0.03, 0.45))).with_position(Vec3::new(2.45, 0.03, 6.2)), glengine::CAR_PAINT);
                ctx.gore.spray(Vec3::new(-1.0, 0.45, 5.55), Vec3::NEG_Y, 500, 1.2, 0.12);
                ctx.gore.spray(Vec3::new(1.2, 0.30, 6.2), Vec3::NEG_Y, 500, 1.2, 0.15);
                ctx.gore.spray(Vec3::new(2.45, 0.30, 6.2), Vec3::NEG_Y, 500, 1.2, 0.12);
            }
            12 => {
                ctx.gore.spray(Vec3::new(-1.0, 0.45, 5.55), Vec3::NEG_Y, 500, 1.2, 0.12);
                ctx.gore.spray(Vec3::new(1.2, 0.30, 6.2), Vec3::NEG_Y, 500, 1.2, 0.15);
                ctx.gore.spray(Vec3::new(2.45, 0.30, 6.2), Vec3::NEG_Y, 500, 1.2, 0.12);
            }
            13 => {
                look_at(ctx, Vec3::new(-2.1, 1.15, 7.6), Vec3::new(-1.0, 0.12, 6.2));
                shot(ctx, "6_slope");
            }
            14 => {
                look_at(ctx, Vec3::new(1.75, 1.25, 7.45), Vec3::new(1.75, 0.03, 6.2));
                shot(ctx, "7_wood");
            }
            _ => {
                let t = ctx.timings;
                let fps = t.frames as f32 / t.frame_time.max(0.001);
                println!("{} frames in {:.1}s ({fps:.0} fps avg), slowest frame {:.0} ms", t.frames, t.frame_time, t.slowest_frame * 1000.0);
                println!("the world stood still for {:.2} s and fell {:.2} s behind, {:.1} ms a step", t.stopped, t.behind, t.physics * 1000.0 / t.steps.max(1) as f32);
                println!("blood updates: {:.1} ms average, {:.1} ms max", t.soak * 1000.0 / t.frames.max(1) as f32, t.slowest_soak * 1000.0);
                println!("{}", t.report());
                ctx.quit();
            }
        }
        if std::env::var_os("GLENGINE_PROFILE").is_some() {
            eprintln!("stage {stage}: {:.1} ms, worst frame so far {:.1} ms", timer.elapsed().as_secs_f64() * 1000.0, ctx.timings.slowest_frame * 1000.0);
        }
    }

    /// Looks round everything standing still, saving a picture from each spot, and says how long an
    /// ordinary frame takes with nothing going on.
    fn tour(&mut self, ctx: &mut Context, dir: &std::path::Path) {
        // a second to settle, then looking at each spot and taking its picture a few frames later
        if ctx.time < 1.0 + self.smoke_stage as f32 * 0.15 {
            return;
        }
        let (stage, shoot) = (self.smoke_stage / 2, self.smoke_stage % 2 == 1);
        self.smoke_stage += 1;
        if shoot {
            ctx.renderer.screenshot(dir.join(format!("tour_{stage:02}.bmp")));
            return;
        }
        if stage == 0 {
            // every other door opened, and the cars' lamps on
            (0..ctx.doors.len()).step_by(2).for_each(|i| Fixture::Door(i).work(ctx));
            ctx.cars.iter_mut().for_each(|c| c.ignition.lights = true);
        }
        // the last few from in front of the first house's doors, whichever way each faces
        let door = |ctx: &Context, i: usize| ctx.doors.get(i).and_then(|d| ctx.objects.get(d.object)).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| (b.position, b.rotation));
        // through a window and in at a doorway of a terrace house, the pub, the shop and the church
        const INSIDE: [(Vec3, Vec3); 8] = [
            (Vec3::new(-10.6, 1.6, 36.2), Vec3::new(-16.0, 1.0, 37.8)),
            (Vec3::new(-14.6, 1.6, 37.0), Vec3::new(-11.0, 1.0, 38.5)),
            (Vec3::new(4.2, 1.6, 55.0), Vec3::new(10.5, 1.0, 54.0)),
            (Vec3::new(5.6, 1.7, 52.0), Vec3::new(11.0, 1.0, 55.5)),
            (Vec3::new(-4.2, 1.6, 55.0), Vec3::new(-10.5, 1.0, 54.0)),
            (Vec3::new(-6.0, 1.7, 52.0), Vec3::new(-11.0, 1.0, 55.5)),
            (Vec3::new(-3.0, 1.6, 83.0), Vec3::new(-12.0, 1.0, 82.0)),
            (Vec3::new(-6.0, 1.7, 79.0), Vec3::new(-14.0, 1.0, 83.0)),
        ];
        let views = street::VIEWS.len() + INSIDE.len();
        match street::VIEWS.get(stage).or_else(|| INSIDE.get(stage.wrapping_sub(street::VIEWS.len()))) {
            Some(&(eye, target)) => look_at(ctx, eye, target),
            None if stage < views + 3 => {
                if let Some((at, turn)) = door(ctx, stage - views) {
                    look_at(ctx, at + turn * Vec3::new(0.9, 0.35, if stage == views { -2.4 } else { 1.7 }), at);
                }
            }
            None if stage > views + 2 => {
                println!("{} frames in {:.1}s, slowest {:.0} ms, {} bodies", self.frames, self.real_time, self.worst_frame * 1000.0, ctx.world.body_count());
                println!("{}", ctx.timings.report());
                for supply in &ctx.electrics {
                    println!("{}", supply.report().join("; "));
                }
                ctx.quit();
            }
            None => {}
        }
    }

    /// Cannonballs into the cottage's front wall, a rocket at its corner, the same for a stack of
    /// crates, then a car into what's left, with a picture after each and how long frames took.
    fn wreck_test(&mut self, ctx: &mut Context, dir: &std::path::Path) {
        const MARKS: [f32; 16] = [0.2, 0.5, 0.9, 1.6, 1.7, 2.0, 3.2, 3.3, 3.6, 4.6, 5.8, 8.0, 8.1, 8.4, 8.5, 8.7];
        if self.smoke_stage >= MARKS.len() || ctx.time < MARKS[self.smoke_stage] {
            return;
        }
        let stage = self.smoke_stage;
        self.smoke_stage += 1;
        let shot = |ctx: &mut Context, name: &str| ctx.renderer.screenshot(dir.join(format!("wreck_{name}.bmp")));
        let front = COTTAGE + Vec3::new(2.5, 0.0, 0.0);
        let throw = |ctx: &mut Context, from: Vec3, at: Vec3| {
            let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(from).with_velocity((at - from).normalize() * 35.0);
            ctx.spawn(ball, Material::STEEL);
        };
        match stage {
            0 => {
                look_at(ctx, front + Vec3::new(5.0, 2.6, 3.0), front + Vec3::Y * 2.0);
                throw(ctx, front + Vec3::new(5.0, 1.8, 0.8), front + Vec3::new(0.0, 1.8, 0.9));
                throw(ctx, front + Vec3::new(5.0, 2.6, -0.6), front + Vec3::new(0.0, 2.6, -0.5));
            }
            1 => shot(ctx, "0_balls"),
            2 => throw(ctx, front + Vec3::new(5.0, 1.0, 2.8), front + Vec3::new(0.0, 1.0, 3.0)),
            3 => shot(ctx, "1_balls_settled"),
            4 => ctx.queue_explosion(front + Vec3::new(0.3, 1.0, -2.6), 0.8),
            5 => shot(ctx, "2_rocket"),
            6 => shot(ctx, "3_rocket_settled"),
            7 => {
                look_at(ctx, Vec3::new(4.6, 1.8, -2.6), Vec3::new(4.6, 0.8, -6.0));
                throw(ctx, Vec3::new(4.4, 1.2, -2.0), Vec3::new(4.4, 1.0, -6.0));
            }
            8 => shot(ctx, "4_crates"),
            9 => {
                shot(ctx, "5_crates_settled");
                look_at(ctx, front + Vec3::new(6.0, 2.6, 3.0), front + Vec3::Y * 1.5);
                self.car = Some(crash_car(ctx, front + Vec3::new(8.0, 0.0, 1.2), -PI / 2.0, 14.0).body);
            }
            10 => {
                shot(ctx, "6_car");
                let report = ctx.cars.last().map(|c| c.damage_report(ctx)).unwrap_or_default();
                println!("car: {}", report.join(", "));
            }
            11 => {
                shot(ctx, "7_end");
                let parked = Vec3::new(3.2, 0.0, 4.5);
                glengine::spawn_car(ctx, parked, 0.4, 0.0);
                look_at(ctx, parked + Vec3::new(0.2, 1.75, 3.2), parked + Vec3::new(0.5, 0.75, 1.2));
            }
            // a sledgehammer's worth to the bonnet, the wing and the door, and several to one spot
            12 => {
                let car = ctx.cars.last().map(|c| c.parts.iter().map(|p| (p.name.clone(), p.object)).collect::<Vec<_>>()).unwrap_or_default();
                for (name, dir, impact, times) in [("bonnet", Vec3::NEG_Y, 190.0, 1), ("left wing", Vec3::new(-1.0, -0.3, 0.0), 220.0, 4), ("left front door", Vec3::NEG_X, 250.0, 1)] {
                    let Some(object) = car.iter().find(|p| p.0 == name).map(|p| p.1) else { continue };
                    let Some(at) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position) else { continue };
                    for _ in 0..times {
                        ctx.damage(object, at - dir.normalize() * 0.02, dir, impact);
                    }
                }
            }
            13 => shot(ctx, "8_parked"),
            14 => {
                let parked = Vec3::new(3.2, 0.0, 4.5);
                look_at(ctx, parked + Vec3::new(-2.6, 1.9, -2.4), parked + Vec3::Y * 0.8);
            }
            _ => {
                shot(ctx, "9_parked_back");
                println!("{} frames in {:.1}s, slowest {:.0} ms, {} bodies", self.frames, self.real_time, self.worst_frame * 1000.0, ctx.world.body_count());
                println!("{}", ctx.timings.report());
                ctx.quit();
            }
        }
    }

    fn smoke_test(&mut self, ctx: &mut Context, dir: &std::path::Path) {
        // the first few marks are fractions of a millisecond apart: a rifle shot through tempered glass at 1000x
        const MARKS: [f32; 32] = [
            0.0, 0.0018, 0.0022, 0.0028, 0.003, 1.0, 1.2, 1.5, 2.15, 2.6, 5.0, 5.1, 5.3, 5.4, 5.5, 5.75, 6.0, 6.1, 6.2, 8.5, 8.6, 8.7, 8.75,
            10.5, 11.0, 11.5, 12.0, 12.6, 13.0, 13.3, 14.5, 15.0,
        ];
        if self.smoke_stage >= MARKS.len() || ctx.time < MARKS[self.smoke_stage] {
            return;
        }
        let stage = self.smoke_stage;
        self.smoke_stage += 1;
        let shot = |ctx: &mut Context, name: &str| ctx.renderer.screenshot(dir.join(format!("smoke_{name}.bmp")));
        match stage {
            0 => {
                look_at(ctx, TEMPERED_CENTER + Vec3::new(1.2, 0.2, 1.6), TEMPERED_CENTER);
                // 1.5 m in front of the pane, so it lands about 1.6 ms of game time later
                let muzzle = TEMPERED_CENTER + Vec3::new(0.3, 0.1, 1.5);
                ctx.fire(&R556, muzzle, TEMPERED_CENTER + Vec3::new(0.1, 0.15, 0.0) - muzzle, 1.0);
            }
            1 => shot(ctx, "0a_slowmo_cracks"),
            2 => shot(ctx, "0b_slowmo_cracks"),
            3 => shot(ctx, "0c_slowmo_cracks"),
            4 => {
                ctx.time_scale = 1.0;
                default_view(ctx);
            }
            5 => shot(ctx, "1_scene"),
            6 => {
                let eye = ctx.camera.position;
                ctx.fire(&R556, eye, WINDOW_CENTER + Vec3::new(0.15, 0.1, 0.0) - eye, 1.0);
                self.car = Some(launch_car(ctx));
            }
            7 => {
                look_at(ctx, WINDOW_CENTER + Vec3::new(0.5, 0.1, 1.3), WINDOW_CENTER);
                shot(ctx, "2_glass");
            }
            8 => {
                default_view(ctx);
                shot(ctx, "3_impact");
            }
            9 => shot(ctx, "4_crumple"),
            10 => shot(ctx, "5_aftermath"),
            11 => {
                let car = self.car.and_then(|id| ctx.objects.get(id)).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
                if let Some(car) = car {
                    let (center, front) = (car.position, car.rotation * Vec3::Z);
                    let side = car.rotation * Vec3::X;
                    look_at(ctx, center + front * 4.0 + side * 2.5 + Vec3::Y * 1.4, center + front * 1.5);
                }
            }
            12 => shot(ctx, "6_car"),
            13 => {
                // rocket at the bystander's feet behind the shopfront, then look at what's left
                let feet = Vec3::new(-4.1, 0.12, -0.1);
                ctx.queue_explosion(feet + Vec3::new(0.3, 0.3, 0.5), 0.5);
            }
            14 => look_at(ctx, Vec3::new(-1.8, 1.3, 1.8), Vec3::new(-4.1, 0.3, -0.1)),
            15 => shot(ctx, "7_gibs"),
            16 => look_at(ctx, COTTAGE + Vec3::new(10.5, 4.0, 3.2), COTTAGE + Vec3::new(1.5, 3.2, 0.0)),
            17 => shot(ctx, "8_cottage"),
            // a rocket against the front wall, next to the oak door
            18 => ctx.queue_explosion(COTTAGE + Vec3::new(2.9, 1.2, -0.9), 0.8),
            19 => shot(ctx, "9_cottage_blast"),
            20 => {
                look_at(ctx, TEST_WALL + Vec3::new(0.6, 1.1, 3.2), TEST_WALL + Vec3::Y * 0.8);
                shot(ctx, "10_wall_before");
            }
            21 => {
                let target = |x: f32, y: f32| TEST_WALL + Vec3::new(x, y, 0.0);
                // a ball thrown gently, which should just bounce off
                let ball = Body::new_dynamic(Shape::sphere(0.035), 900.0).with_position(target(-1.0, 1.0) + Vec3::Z * 2.0).with_velocity(Vec3::NEG_Z * 10.0);
                ctx.spawn(ball, Material::new(Vec3::new(0.8, 0.8, 0.2), 0.6, 0.0, glengine::render::Surface::Plain));
                // a brick thrown corner first, which should chip it
                let brick = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05125)), 1900.0)
                    .with_position(target(-0.2, 0.8) + Vec3::Z * 1.5)
                    .with_rotation(glengine::glam::Quat::from_euler(glengine::glam::EulerRot::XYZ, 0.6, 0.8, 0.3))
                    .with_velocity(Vec3::NEG_Z * 8.0);
                ctx.spawn(brick, glengine::BRICK);
                // a cannonball, which should break through and crack what's round it
                let shot_ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(target(0.9, 0.7) + Vec3::Z * 2.0).with_velocity(Vec3::NEG_Z * 35.0);
                ctx.spawn(shot_ball, Material::STEEL);
            }
            22 => {
                // three rounds into the same spot
                for k in 0..3 {
                    let muzzle = TEST_WALL + Vec3::new(-0.6, 1.3, 6.0);
                    let aim = TEST_WALL + Vec3::new(-0.6 + k as f32 * 0.01, 1.3, 0.0) - muzzle;
                    ctx.fire(&R556, muzzle, aim, 1.0);
                }
            }
            23 => shot(ctx, "11_wall_after"),
            // the dummy whole; a sword cut into the chest that the spine stops, an axe through the belly,
            // then an axe through both thighs
            24 => {
                look_at(ctx, DUMMY + Vec3::new(0.6, 1.1, 2.2), DUMMY + Vec3::Y * 0.95);
                shot(ctx, "12_dummy");
            }
            25 => {
                look_at(ctx, DUMMY + Vec3::new(0.0, 1.35, 1.1), DUMMY + Vec3::Y * 1.35);
                swing(ctx, SWORD);
            }
            26 => {
                look_at(ctx, DUMMY + Vec3::new(0.0, 1.05, 1.1), DUMMY + Vec3::Y * 1.05);
                swing(ctx, AXE);
            }
            27 => {
                look_at(ctx, DUMMY + Vec3::new(1.0, 1.4, 1.6), DUMMY + Vec3::Y * 1.0);
                shot(ctx, "13_dummy_cut");
            }
            28 => {
                look_at(ctx, DUMMY + Vec3::new(0.3, 1.25, 0.5), DUMMY + Vec3::new(0.0, 1.2, 0.05));
                shot(ctx, "14_dummy_wound");
            }
            29 => {
                look_at(ctx, DUMMY + Vec3::new(0.0, 0.7, 1.1), DUMMY + Vec3::Y * 0.7);
                swing(ctx, AXE);
            }
            30 => {
                look_at(ctx, DUMMY + Vec3::new(0.7, 0.45, 1.0), DUMMY + Vec3::new(0.0, 0.55, 0.0));
                shot(ctx, "15_dummy_legs");
            }
            _ => {
                let bodies = ctx.world.body_count();
                let fps = self.frames as f32 / self.real_time;
                println!("{} frames in {:.1}s ({fps:.0} fps avg), slowest frame {:.0} ms, {bodies} bodies", self.frames, self.real_time, self.worst_frame * 1000.0);
                println!("{}", ctx.timings.report());
                ctx.quit();
            }
        }
    }
}

/// A level cut from left to right across whatever's 0.6 to 1.6 m in front of the camera.
fn swing(ctx: &mut Context, force: f32) {
    let (eye, aim, right) = (ctx.camera.position, ctx.camera.forward(), ctx.camera.right());
    let edge = [eye + aim * 0.6 - right * 0.5, eye + aim * 1.6 - right * 0.5];
    ctx.slash(edge, edge.map(|p| p + right), force);
}

fn launch_car(ctx: &mut Context) -> glengine::ObjectId {
    crash_car(ctx, Vec3::new(0.0, 0.0, 8.5), PI, 15.0).body
}

fn look_at(ctx: &mut Context, eye: Vec3, target: Vec3) {
    let dir = (target - eye).normalize();
    ctx.camera.position = eye;
    ctx.camera.yaw = (-dir.x).atan2(-dir.z);
    ctx.camera.pitch = dir.y.asin();
}

fn fly_camera(ctx: &mut Context, dt: f32) {
    let look = ctx.input.mouse_delta * 0.0022;
    ctx.camera.yaw -= look.x;
    ctx.camera.pitch = (ctx.camera.pitch - look.y).clamp(-1.55, 1.55);

    let keys = &ctx.input;
    let mut wish = Vec3::ZERO;
    let flat_forward = Vec3::new(ctx.camera.forward().x, 0.0, ctx.camera.forward().z).normalize_or_zero();
    for (key, dir) in [
        (KeyCode::KeyW, flat_forward),
        (KeyCode::KeyS, -flat_forward),
        (KeyCode::KeyD, ctx.camera.right()),
        (KeyCode::KeyA, -ctx.camera.right()),
        (KeyCode::Space, Vec3::Y),
        (KeyCode::ControlLeft, Vec3::NEG_Y),
    ] {
        if keys.key_down(key) {
            wish += dir;
        }
    }
    let speed = if keys.key_down(KeyCode::ShiftLeft) { 14.0 } else { 5.0 };
    ctx.camera.position += wish.normalize_or_zero() * speed * dt;
}

fn default_view(ctx: &mut Context) {
    look_at(ctx, Vec3::new(4.6, 2.5, 7.2), Vec3::new(-1.8, 1.35, -4.2));
}

fn build_plain(ctx: &mut Context) {
    ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
}

fn build_level(ctx: &mut Context) {
    default_view(ctx);

    let tarmac = Material { color: Vec3::new(0.24, 0.24, 0.25), ..Material::CONCRETE };
    ctx.spawn(Body::new_static(Shape::Plane), tarmac);

    // raised Blue Lias pavements down each side of a 6.4 m Somerset street, as far as the ring road's kerb at z 5.2
    for x in [-4.5, 4.5] {
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.3, 0.06, 8.85))).with_position(Vec3::new(x, 0.06, -3.65)), BLUE_LIAS);
    }

    // West side: weathered Ham stone cottage facing east onto the lane, and a glazed stone bay beside it
    stone_cottage(ctx, COTTAGE, FRAC_PI_2, HAM_STONE, Mortar::LIME.weathered(0.8), 7);
    fit_out(ctx, COTTAGE, FRAC_PI_2);
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.48, 0.35, 0.18))).with_position(Vec3::new(-4.85, 0.47, 1.5)), BLUE_LIAS);
    for x in [-3.19, -6.51] {
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.18, 1.05, 0.22))).with_position(Vec3::new(x, 1.17, 1.5)), BLUE_LIAS);
    }
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.025, 0.70, 0.10))).with_position(Vec3::new(-4.85, 1.52, 1.5)), BLUE_LIAS);
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.85, 0.10, 0.28))).with_position(Vec3::new(-4.85, 2.32, 1.5)), BLUE_LIAS);
    glass_window(ctx, WINDOW_CENTER, 1.35, 1.1, 0.0, Destructible::glass());
    glass_window(ctx, TEMPERED_CENTER, 1.35, 1.1, 0.0, Destructible::tempered_glass());
    let bystander = spawn_human(ctx, Vec3::new(-4.1, 0.12, -0.1), 0.0, 1.65, 60.0);
    dress(ctx, bystander, &CLOTHES);

    // Crash lane down the middle: mortared brick wall between gate piers, with a bystander in front
    brick_wall(ctx, Vec3::new(0.0, 0.0, -6.5), 4.0, 1.8, 0.0, Mortar::CEMENT);
    for x in [-2.35, 2.35] {
        let pier = Body::new_static(Shape::cuboid(Vec3::new(0.28, 1.1, 0.28))).with_position(Vec3::new(x, 1.1, -6.5)).with_density(2400.0);
        ctx.spawn_destructible(pier, Material::BRICK, Destructible { inner: Material::BRICK, ..Destructible::concrete() });
    }
    let walker = spawn_human(ctx, Vec3::new(0.3, 0.0, -4.9), 0.0, 1.78, 78.0);
    dress(ctx, walker, &CLOTHES);
    let dummy = spawn_human(ctx, DUMMY, 0.0, 1.75, 75.0);
    dress(ctx, dummy, &CLOTHES);
    // an arming sword held out in the right hand, about 1.4 kg of steel
    let blade = Body::new_dynamic(Shape::cuboid(Vec3::new(0.0025, 0.02, 0.45)), 7850.0).with_position(DUMMY + Vec3::new(-0.2, 0.8, 0.45));
    let sword = ctx.spawn(blade, Material::STEEL);
    hold(ctx, dummy, 1, sword);

    // East yard: test brick wall, stacked timber crates, and cantilevered steel/iron street brackets
    brick_wall(ctx, TEST_WALL, 3.0, 1.5, 0.0, Mortar::CEMENT);
    for i in 0..3 {
        for j in 0..(3 - i) {
            // each stood on the lids of the two under it
            glengine::crate_box(ctx, Vec3::new(3.85 + j as f32 * 0.5 + i as f32 * 0.25, 0.12 + i as f32 * 0.468, -6.0), 0.0);
        }
    }
    for (z, metal) in [(3.2, Metal::MILD_STEEL), (4.2, Metal::CAST_IRON)] {
        let post = Body::new_static(Shape::cuboid(Vec3::new(0.15, 0.79, 0.15))).with_position(Vec3::new(5.65, 0.91, z));
        let post = ctx.spawn(post, BLUE_LIAS);
        let section = Vec2::splat(0.02);
        let root = Vec3::new(5.8, 1.35, z);
        let bar = metal_bar(ctx, root, root + Vec3::X * 2.0, section, metal);
        let handle = |id| ctx.objects.get(id).unwrap().body.unwrap();
        ctx.world.add_joint(handle(post), handle(bar[0]), metal.weld(root, section));
    }

    ctx.lights = vec![
        PointLight { position: Vec3::new(-3.2, 3.5, 1.8), radius: 11.0, color: Vec3::new(1.0, 0.84, 0.6), intensity: 24.0 },
        PointLight { position: Vec3::new(3.2, 3.5, -2.0), radius: 11.0, color: Vec3::new(1.0, 0.84, 0.6), intensity: 24.0 },
        PointLight { position: Vec3::new(-3.2, 3.5, -6.5), radius: 11.0, color: Vec3::new(1.0, 0.84, 0.6), intensity: 24.0 },
    ];
}

/// Cross-sections through the gore dummy's anatomy laid out in a row like atlas pages, with where
/// to look at each from.
fn anatomy_atlas(ctx: &mut Context) -> Vec<(Vec3, Vec3, &'static str)> {
    let mut views = Vec::new();
    // across the body, stood up and seen from below with the front at the top, as a CT scan is read
    let levels = [("head", 1.64), ("neck", 1.5), ("chest", 1.335), ("upper_abdomen", 1.19), ("lower_abdomen", 1.08), ("pelvis", 0.93), ("thighs", 0.7), ("calves", 0.33)];
    for (k, (name, y)) in levels.into_iter().enumerate() {
        let center = ATLAS + Vec3::new(k as f32 * 0.8, 1.5, 0.0);
        let place = Mat4::from_rotation_translation(Quat::from_rotation_x(-FRAC_PI_2), center) * Mat4::from_translation(-Vec3::new(0.0, y, 0.03));
        anatomy_slice(ctx, &Build::MAN, place, Vec3::Y * y, Vec3::Y);
        views.push((center + Vec3::Z * 0.34, center, name));
    }
    // down the middle seen from the left with the front to the left, then front to back seen from the front
    let x = ATLAS.x + levels.len() as f32 * 0.8 + 0.6;
    for (k, (name, point, normal, turn)) in [("midline", Vec3::ZERO, Vec3::X, Quat::from_rotation_y(-FRAC_PI_2)), ("coronal", Vec3::Z * -0.01, Vec3::Z, Quat::IDENTITY)].into_iter().enumerate() {
        let feet = Vec3::new(x + k as f32 * 1.0, 0.6, ATLAS.z);
        anatomy_slice(ctx, &Build::MAN, Mat4::from_rotation_translation(turn, feet), point, normal);
        let middle = feet + Vec3::Y * 0.88;
        views.push((middle + Vec3::Z * 1.45, middle, name));
    }
    // and close enough to count millimetres: a point of the body on its level's page, or on the two lengthwise ones
    let page = |level: usize, left: f32, front: f32| ATLAS + Vec3::new(level as f32 * 0.8 + left, 1.47 + front, 0.0);
    let closeups = [
        ("close_thigh", page(6, 0.105, 0.035)),
        ("close_calf", page(7, 0.09, 0.0)),
        ("close_brain", page(0, 0.03, 0.03)),
        ("close_heart", page(2, 0.02, 0.04)),
        ("close_lung", page(2, -0.09, 0.0)),
        ("close_liver", page(3, -0.07, 0.03)),
        ("close_kidney", page(3, 0.08, -0.04)),
        ("close_bowel", page(4, 0.0, 0.03)),
        ("close_hip", page(5, 0.07, 0.0)),
        ("close_spine", Vec3::new(x + 0.05, 1.7, ATLAS.z)),
        ("close_femur", Vec3::new(x + 1.105, 1.3, ATLAS.z - 0.01)),
        ("close_knee", Vec3::new(x + 1.09, 1.1, ATLAS.z - 0.01)),
    ];
    views.extend(closeups.map(|(name, at)| (at + Vec3::Z * 0.09, at, name)));
    ctx.lights.push(PointLight { position: ATLAS + Vec3::new(4.0, 3.0, 2.5), radius: 12.0, color: Vec3::ONE, intensity: 30.0 });
    views
}

/// Whether it was started to be played, going by what it was started with, and not to do something by itself. Whatever isn't
/// named here is never heard.
fn by_hand(args: &[String]) -> bool {
    args.is_empty() || args == ["--track"]
}

fn main() {
    let by_hand = by_hand(&std::env::args().skip(1).collect::<Vec<_>>());
    let mut args = std::env::args().skip(1);
    let (mut smoke, mut atlas_shots, mut gore, mut glass, mut wreck, mut tour, mut range, mut trials) = (None, None, None, None, None, None, None, None);
    let (mut play_test, mut portraits, mut bodies, mut wounds, mut brawl, mut power_shots) = (None, None, None, None, None, None);
    let mut xray = None;
    let (mut clothes, mut who_pictures) = (None, None);
    let mut bleeding = None;
    let (mut closeups, mut views, mut tracks, mut cost, mut moving) = (None, None, None, None, None);
    let mut fight = None;
    let mut shooting = None;
    let mut arsenal = None;
    let mode = args.next();
    if mode.as_deref() == Some("--drive") {
        glengine::run("GLengine driving validation", drive_test::Validation::new(args.next().unwrap_or_else(|| ".".into()).into()));
        return;
    }
    if mode.as_deref() == Some("--cars") {
        glengine::run("GLengine car pictures", motoring::Gallery::new(args.next().unwrap_or_else(|| ".".into()).into()));
        return;
    }
    if mode.as_deref() == Some("--shop") {
        let dir = args.next().unwrap_or_else(|| ".".into()).into();
        glengine::run("GLengine shop pictures", shop::Pictures::new(dir, args.next()));
        return;
    }
    if mode.as_deref() == Some("--crowd") {
        let dir = args.next().unwrap_or_else(|| ".".into()).into();
        glengine::run("GLengine crowd", crowd::Crowd::new(dir, args));
        return;
    }
    if mode.as_deref() == Some("--hurting") {
        let dir = args.next().unwrap_or_else(|| ".".into()).into();
        glengine::run("GLengine people hurt", hurting::Hurting::new(dir, args.next().as_deref() == Some("street")));
        return;
    }
    if mode.as_deref() == Some("--still") {
        let dir = args.next().unwrap_or_else(|| ".".into()).into();
        glengine::run("GLengine people standing still", still::Still::new(dir, args));
        return;
    }
    if mode.as_deref() == Some("--fallen") {
        let dir = args.next().unwrap_or_else(|| ".".into()).into();
        glengine::run("GLengine people down", fallen::Fallen::new(dir, args));
        return;
    }
    if mode.as_deref() == Some("--day") {
        glengine::run("GLengine shop open", shop::Day::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next().as_deref() == Some("clock")));
        return;
    }
    if mode.as_deref() == Some("--havoc") {
        glengine::run("GLengine shop havoc", shop::Havoc::new(args.next().unwrap_or_else(|| ".".into()).into()));
        return;
    }
    if mode.as_deref() == Some("--break") {
        glengine::run("GLengine shop broken", shop::Breaking::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next()));
        return;
    }
    if mode.as_deref() == Some("--clothes") && std::env::args().nth(3).as_deref() == Some("shop") {
        glengine::run("GLengine clothes in the shop", clothes::InShop::new(args.next().unwrap_or_default().into()));
        return;
    }
    let start_track = mode.as_deref() == Some("--track");
    let track_benchmark = (start_track && args.next().as_deref() == Some("--benchmark"))
        .then(|| args.next().unwrap_or_else(|| ".".into()).into());
    let visit = match mode.as_deref() {
        Some("--visit") => Some(visit::Visit::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--stroll") => Some(visit::Visit::stroll(args.next().unwrap_or_else(|| ".".into()).into())),
        _ => None,
    };
    let town = (mode.as_deref() == Some("--town")).then(|| town::Town::new(args.next().unwrap_or_else(|| ".".into()).into(), args.by_ref()));
    let feel = (mode.as_deref() == Some("--feel")).then(|| feel::Feel::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next()));
    let hands = (mode.as_deref() == Some("--hands")).then(|| hands::Hands::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next()));
    let smash = (mode.as_deref() == Some("--smash")).then(|| smash::Smash::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next()));
    let normal_game = mode.is_none() || start_track || visit.is_some() || smash.is_some() || town.is_some() || feel.is_some() || hands.is_some();
    match mode.as_deref() {
        Some("--smoke") => smoke = Some(args.next().unwrap_or_else(|| ".".into()).into()),
        Some("--anatomy") => atlas_shots = Some(args.next().unwrap_or_else(|| ".".into()).into()),
        Some("--gore") => gore = Some(args.next().unwrap_or_else(|| ".".into()).into()),
        Some("--xray") => xray = Some(xray::Xray::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--bleeding") => bleeding = Some(bleeding::Bleeding::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--glass") => glass = Some(glass::Glass::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--wreck") => wreck = Some(args.next().unwrap_or_else(|| ".".into()).into()),
        Some("--tour") => tour = Some(args.next().unwrap_or_else(|| ".".into()).into()),
        Some("--range") => range = Some((args.next().unwrap_or_else(|| ".".into()).into(), None)),
        Some("--trials") => trials = Some(trials::Trials::new(args.next().map(Into::into))),
        Some("--clothes") => clothes = Some(clothes::Clothes::new(args.next().unwrap_or_else(|| ".".into()).into(), args.by_ref())),
        Some("--portraits") => portraits = Some(portraits::Portraits { dir: args.next().unwrap_or_else(|| ".".into()).into(), frame: 0 }),
        Some("--bodies") => bodies = Some(bodies::Bodies { dir: args.next().unwrap_or_else(|| ".".into()).into(), frame: 0 }),
        Some("--who") => who_pictures = Some(who::Pictures::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--wounds") => wounds = Some(wounds::Wounds { dir: args.next().unwrap_or_else(|| ".".into()).into(), only: args.next(), frame: 0, hurt: Vec::new() }),
        Some("--close") => {
            let dir: std::path::PathBuf = args.next().unwrap_or_else(|| ".".into()).into();
            match closeups::Closeups::new(dir, &args.next().unwrap_or_default()) {
                Ok(case) => closeups = Some(case),
                // one case to a run: these are their names
                Err(names) => return names.iter().for_each(|name| println!("{name}")),
            }
        }
        Some("--tracks") => tracks = Some(tracks::Tracks::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--views") => views = Some(closeups::Views { dir: args.next().unwrap_or_else(|| ".".into()).into(), frame: 0 }),
        Some("--shoot") => shooting = Some(shooting::Shooting::default()),
        Some("--fight") => {
            let dir = args.next().unwrap_or_else(|| ".".into()).into();
            fight = Some(fight::Fight::new(dir, args.next().and_then(|seed| seed.parse().ok())));
        }
        Some("--cost") => cost = Some(cost::Cost::new(args.next())),
        Some("--move") => moving = Some(moving::Moving::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--brawl") => brawl = Some(brawl::Brawl::new(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--parade") => brawl = Some(brawl::Brawl::parade(args.next().unwrap_or_else(|| ".".into()).into())),
        Some("--arsenal") => arsenal = Some(arsenal::Arsenal::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next())),
        Some("--powers") => power_shots = Some(powershots::PowerShots::new(args.next().unwrap_or_else(|| ".".into()).into(), args.next())),
        Some("--play") => {
            let dir = args.next().unwrap_or_else(|| ".".into()).into();
            play_test = Some(playtest::PlayTest::new(dir, args.next().as_deref() == Some("head")));
        }
        _ => {}
    }
    let sandbox = Sandbox { player: None, panel: false, choosing: false, who: who::Who::default(), normal_game, by_hand, volume: volume::Volume::default(), test_ground: None, track: None, start_track, track_benchmark, health: health::Overlay::default(), health_frame: false, chase: false, powers: Powers::new(), power_shots, arsenal, play_test, portraits, bodies, who_pictures, clothes, wounds, brawl, xray, bleeding, smoke, smoke_stage: 0, frames: 0, real_time: 0.0, shots: 0, car: None, atlas: Vec::new(), atlas_view: 0, atlas_shots, gore, glass, wreck, tour, range, trials, worst_frame: 0.0, last_frame: None, reported: Vec::new(), walkers: None, shop: None, visit, smash, town, feel, hands, closeups, views, tracks, cost, moving, fight, shooting, gun: 4, cycling: 0.0, last_shot: None };
    glengine::run("GLengine sandbox", sandbox);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shop_can_be_gone_back_to_as_often_as_anybody_likes() {
        use panel::Entry::*;
        Context::with_hidden(|ctx| {
            let mut game = Sandbox::default();
            game.enter_shop(ctx);
            let pictures = ctx.renderer.prints();
            for pressed in [Reset, GoToPlain, BackToShop, Reset, GoToTrack, BackToShop, Reset] {
                let shop = matches!(pressed, Reset | BackToShop);
                game.choose(ctx, pressed, true);
                assert_eq!(game.shop.is_some(), shop);
                if shop {
                    assert_eq!(ctx.renderer.prints(), pictures, "pictures from the shop before are still there");
                }
            }
        });
    }
}
