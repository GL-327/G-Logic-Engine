//! Window, game loop and the glue that turns physics events into destruction and gore.
//!
//! ```no_run
//! use glengine::{Context, Game};
//!
//! struct MyGame;
//! impl Game for MyGame {
//!     fn update(&mut self, ctx: &mut Context, dt: f32) {}
//! }
//!
//! glengine::run("my game", MyGame);
//! ```

mod afar;
mod anatomy;
mod ballistics;
mod built;
mod build;
pub mod car;
mod carve;
mod cells;
mod cloth;
mod context;
mod depths;
mod drape;
pub mod drive;
mod electrics;
mod face;
mod figure;
mod film;
mod fire;
mod fittings;
mod fixtures;
mod flesh;
mod folk;
mod furniture;
mod gait;
mod gobbets;
mod gore;
mod grab;
mod gut;
mod hair;
mod hand;
mod health;
mod heavy;
mod holes;
mod human;
mod ignition;
mod injury;
mod input;
pub mod interior;
mod items;
mod landmarks;
mod likeness;
mod meshing;
mod mind;
mod opening;
mod outdoors;
mod parting;
pub mod packaging;
mod player;
pub mod powers;
mod prints;
mod puffs;
mod puppet;
mod racks;
mod rubble;
pub mod sound;
mod squares;
mod stalls;
mod stash;
mod steady;
pub mod structures;
mod tailor;
mod tear;
mod telekinesis;
mod thin;
mod tools;
mod vitals;
mod ways;
mod weapons;
mod witness;
mod workshop;

pub use context::{Context, Timings, Destructible, Failure, Grain, Object, ObjectId};
pub use glam;
pub use glengine_physics as physics;
pub use glengine_render as render;
pub use flesh::anatomy_slice;
pub use furniture::{
    basin, bath, bookcase, ceiling_lamp, chest_of_drawers, coffee_table, crate_box, dining_chair, dining_table, double_bed, fridge, kitchen_unit, oven, radiator, rug,
    single_bed, sink_unit, sofa, television, toilet, wardrobe, washing_machine,
};
pub use built::{Gives, Kit, Part, Solid};
pub use ballistics::{Action, Breakup, CaseMetal, ChannelPoint, Gun, Leg, Round, ShotChannel, ShotRecord, Substance, BUCKSHOT, FRAGMENT, GUNS, MUSKET_BALL, NAIL, R22LR, R45ACP, R50BMG, R556, R762X39, R762X51, R9MM, SLUG};
pub use electrics::{Appliance, Circuit, Electrics};
pub use interior::fit_out;
pub use gore::{Bleed, Gore, Splat};
pub use grab::InReach;
pub use input::{Input, KeyCode, MouseButton};
pub use anatomy::{Kind, Structure, JOINTS};
pub use build::{Build, Sex};
pub use cloth::{Cut, Fabric, Fit, Garment, GAMBESON, HOSE, SHIRT, SHOES, TROUSERS};
pub use carve::wound_mouths;
pub use hair::Hat;
pub use human::{dress, hold, prepare, ready, retire, spawn_built, spawn_human, spawn_person, Human, Person, ANKLE, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER, WRIST};
pub use injury::{Harm, Injury};
pub use outdoors::{
    apple_tree, beech_tree, cobbles, drystone_wall, grass, hedge, iron_railings, lamp_post, litter_bin, oak_tree, park_bench, picnic_table, post_box, silver_birch,
    slide, swing_set,
};
pub use tools::{gadget_of, ToolInput, ToolKind, Tools, GADGETS};
pub use items::{armoury, blade_particles, spawn_item, End, HandTool, Item, ItemKind, HAND_TOOLS};
pub use mind::{Mind, Stance};
pub use folk::{Folk, Mood, Temper};
pub use player::{Hands, Intent, Player, Slashing, Strike};
pub use racks::{Bay, Filling, Goods, Slot};
pub use powers::{PowerInput, PowerMove, Powers};
pub use puppet::{Hold, Puppet, PuppetId, Seat};
pub use sound::{SoundEngine, SoundKind};
pub use squares::{Contents, Fixed, Square, Stood};
pub use stalls::memory;
pub use stash::Stash;
pub use witness::{Deed, Learnt, News, Observer};
pub use meshing::{hull_mesh, rounded_box, tube, DentMesh};
pub use fixtures::{fixture_near, Fixture, HungDoor, Switch};
pub use health::{gravity, Inside};
pub use ignition::{Ignition, Key, Lead, Wire};
pub use car::{use_door, Door, crash_car, spawn_car, spawn_coupe, spawn_coupe_moving, spawn_roadster, still_car_mesh, CarModel, Car, CarPart, CrashCar, Damage, DriveControls, DriveFaults, DriveReadout, Stuff, CAR_PAINT};
pub use structures::{brick_wall, glass_window, masonry_building, masonry_mesh, metal_bar, stone_cottage, Metal, Mortar, Plan, BLUE_LIAS, BRICK, HAM_STONE, RED_SANDSTONE};
pub use ways::{Ground, Scare};
pub use vitals::{BloodSpace, Vitals};

use glam::Vec2;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

/// Physics runs at a fixed rate regardless of frame rate (scaled down in slow motion).
pub const FIXED_DT: f32 = 1.0 / 60.0;

/// Steps a frame may take to keep up with real time, and how long they may take together, s. Past either the
/// world falls behind instead, which looks better than a picture that keeps stopping.
const MAX_STEPS: u32 = 6;
const STEPS_TAKE: f32 = 0.007;

pub trait Game {
    /// No window on screen: for a run that only takes pictures or timings, so it doesn't cover what someone's
    /// doing or take the keyboard from them.
    fn hidden(&self) -> bool {
        false
    }
    /// Somebody's sitting at it, and it's to be heard. A run that goes by itself leaves this alone, watched or not: several do at
    /// once, all day, and none of them may make a noise.
    fn played(&self) -> bool {
        false
    }
    fn start(&mut self, _ctx: &mut Context) {}
    /// `dt` is real time since the last frame, so a fly camera keeps its speed in slow motion, or as much of it as the world
    /// has time to go through.
    /// Scale by `ctx.time_scale` for anything that should slow down with the world.
    fn update(&mut self, ctx: &mut Context, dt: f32);
    fn after_physics(&mut self, _ctx: &mut Context) {}
}

pub fn run(title: &str, game: impl Game) {
    // a fault on the game's own thread left its window up, frozen, with the others still waiting for it
    let (said, game_thread) = (std::panic::take_hook(), std::thread::current().id());
    std::panic::set_hook(Box::new(move |fault| {
        said(fault);
        if std::thread::current().id() == game_thread {
            std::process::exit(101);
        }
    }));
    workshop::share_frames();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App { title: title.to_owned(), game, ctx: None, last_frame: Instant::now(), accumulator: 0.0, step_took: 0.0, stalls: None, shown_for: None };
    event_loop.run_app(&mut app).expect("event loop error");
    if let Some(stalls) = &mut app.stalls {
        let report = app.ctx.as_ref().map_or_else(String::new, |ctx| format!("{} steps, {:.2} s let go of\n{}", ctx.timings.steps, ctx.timings.behind, ctx.timings.report()));
        stalls.write(&report);
    }
}

struct App<G> {
    title: String,
    game: G,
    ctx: Option<Context>,
    last_frame: Instant,
    accumulator: f32,
    /// What each step of the world took in the last frame that had any, s.
    step_took: f32,
    stalls: Option<stalls::Stalls>,
    /// How long the screen shows each picture, if there's one to show them.
    shown_for: Option<Duration>,
}

impl<G: Game> App<G> {
    fn frame(&mut self) {
        if let Some(stalls) = &mut self.stalls {
            stalls.begin();
        }
        let begun = Instant::now();
        let waited = self.ctx.as_ref().map_or(0.0, |ctx| ctx.timings.waiting);
        self.play();
        let took = begun.elapsed();
        let Some(ctx) = &mut self.ctx else { return };
        ctx.timings.busy += took.as_secs_f32() - (ctx.timings.waiting - waited).max(0.0);
        if let Some(stalls) = &mut self.stalls {
            let window = (ctx.timings.waiting - waited).max(0.0) * 1000.0;
            stalls.frame(ctx.time, took.as_secs_f32() * 1000.0 - window, window);
        }
        if ctx.by_clock {
            std::thread::sleep(Duration::from_secs_f32(FIXED_DT).saturating_sub(took));
        } else if let Some(shown) = self.shown_for {
            // Pictures nobody sees kept every core at work, with none to spare when something happened. A little ahead of the
            // screen, since a sleep runs over, and one that's late is seen where one too many isn't.
            std::thread::sleep(shown.mul_f32(0.9).saturating_sub(took));
        }
    }

    fn play(&mut self) {
        let Some(ctx) = &mut self.ctx else { return };
        let now = Instant::now();
        let elapsed = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        ctx.timings.frame_time += elapsed;
        ctx.timings.slowest_frame = ctx.timings.slowest_frame.max(elapsed);
        if elapsed > 0.15 && std::env::var_os("GLENGINE_PROFILE").is_some() {
            eprintln!("slow frame at {:.3}s: {:.1} ms", ctx.time, elapsed * 1000.0);
        }
        ctx.begin_frame();
        ctx.work_on_explosions();
        ctx.cut_those_waiting();
        let fixed = if ctx.steady { 1 } else { ctx.fixed_steps };
        // No more than the world can keep up with, going by what its steps took last time. What a game does each frame, holding
        // somebody up in flight or dragging something along, it does for this long, and told of more than the world then goes
        // through it overdid it: a slow frame threw whoever was flying into the ceiling.
        let steps = (STEPS_TAKE / self.step_took.max(1e-4)).clamp(1.0, MAX_STEPS as f32).floor();
        let dt = if fixed > 0 { fixed as f32 * FIXED_DT } else { elapsed.min(steps * FIXED_DT) };
        let game_dt = dt * ctx.time_scale;
        ctx.time += game_dt;

        let game = Instant::now();
        self.game.update(ctx, dt);
        ctx.timings.game += game.elapsed().as_secs_f32();
        self.accumulator += game_dt;
        ctx.work_on_explosions();
        squares::tend(ctx);

        // slow motion takes proportionally smaller steps rather than fewer, so things still move
        // every frame and fast debris is resolved more finely
        let start = Instant::now();
        let step = FIXED_DT * ctx.time_scale.min(1.0);
        let mut steps = 0;
        if fixed > 0 {
            self.accumulator = 0.0;
            for k in 0..fixed {
                ctx.step_physics_frame(step, k == 0);
            }
            steps = fixed;
        }
        while self.accumulator >= step && steps < MAX_STEPS && start.elapsed().as_secs_f32() < STEPS_TAKE {
            ctx.step_physics_frame(step, steps == 0);
            self.accumulator -= step;
            steps += 1;
        }
        ctx.timings.steps += steps;
        if steps > 0 {
            self.step_took = start.elapsed().as_secs_f32() / steps as f32;
        }
        // spiral-of-death guard: drop time we can't catch up on
        if self.accumulator >= step {
            ctx.timings.behind += self.accumulator;
            self.accumulator = 0.0;
        }

        // what's drawn is always the same way behind the clock, between the last two steps, or everything would stand still for
        // two or three pictures and then jump
        ctx.share = if fixed > 0 { 1.0 } else { (self.accumulator / step).clamp(0.0, 1.0) };
        if ctx.share < 1.0 {
            ctx.world.show_part_way(ctx.share);
        }
        let game = Instant::now();
        self.game.after_physics(ctx);
        ctx.timings.game += game.elapsed().as_secs_f32();
        ctx.render(game_dt);
        if let Some(sound) = &ctx.sound {
            sound.advance(dt);
        }
        ctx.world.show_as_it_is();
        ctx.input.end_frame();
    }
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ctx.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title(&self.title).with_inner_size(PhysicalSize::new(1280, 720)).with_visible(!self.game.hidden());
        let window = Arc::new(event_loop.create_window(attributes).expect("failed to create window"));
        let mut ctx = Context::new(window);
        ctx.sound = match sound::output(self.game.played(), self.game.hidden(), std::env::var_os("GLENGINE_SOUND").map(Into::into)) {
            sound::Output::Speakers => Some(Arc::new(SoundEngine::aloud())),
            sound::Output::File(path) => Some(Arc::new(SoundEngine::to_file(path))),
            sound::Output::Nowhere => None,
        };
        ctx.in_play = true;
        let refreshes = ctx.window().current_monitor().and_then(|m| m.refresh_rate_millihertz()).filter(|_| !self.game.hidden());
        self.shown_for = refreshes.map(|r| Duration::from_secs_f64(1000.0 / r as f64));
        self.game.start(&mut ctx);
        ctx.renderer.make_room();
        self.ctx = Some(ctx);
        self.stalls = stalls::Stalls::asked_for();
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.frame();
            return;
        }
        let Some(ctx) = &mut self.ctx else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => ctx.renderer.resize(size.width, size.height),
            WindowEvent::Focused(false) => {
                ctx.input.release_all();
                ctx.grab_cursor(false);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    ctx.input.set_key(code, event.state.is_pressed());
                }
            }
            WindowEvent::CursorMoved { position, .. } => ctx.input.cursor = Vec2::new(position.x as f32, position.y as f32),
            WindowEvent::MouseInput { state, button, .. } => ctx.input.set_button(button, state.is_pressed()),
            // a notch is a line; a touchpad reports pixels, about 40 to the notch
            WindowEvent::MouseWheel { delta, .. } => {
                ctx.input.scroll += match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (Some(ctx), DeviceEvent::MouseMotion { delta }) = (&mut self.ctx, event) {
            ctx.input.mouse_delta += Vec2::new(delta.0 as f32, delta.1 as f32);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(ctx) = &self.ctx else { return };
        if ctx.quit_requested {
            event_loop.exit();
        } else if self.game.hidden() {
            // a window that isn't shown is never asked to redraw
            self.frame();
        } else {
            ctx.window().request_redraw();
        }
    }
}
