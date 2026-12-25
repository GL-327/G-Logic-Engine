//! Two sets of test powers. Shrine: Cleave, Dismantle, a charged World-Cutting Slash and the Malevolent
//! Shrine domain. Limitless: Infinity, Blue, Red, Purple (Red fired into Blue) and the Infinite Void domain.
//! They work through the engine's own cutting (`strike`, `World::slice`) and forces; nothing here fakes a result.
//! The third set, Telekinesis, is in `telekinesis`.

use crate::car;
use crate::context::{Context, ObjectId};
use crate::human;
use crate::meshing::{rounded_box, tube};
use crate::mind::Stance;
use crate::player::Player;
use crate::sound::{SoundEngine, SoundKind};
use crate::telekinesis::Telekinesis;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use glengine_physics::{BodyHandle, Rng, Shape};
use glengine_render::{Material, MeshData, Particle, PointLight, Sun, Surface};
use std::f32::consts::TAU;

const HANDS: [usize; 2] = [9, 15];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMove {
    ShrineDismantle,
    ShrineCleave,
    ShrineWorldSlash,
    MalevolentShrine,
    LimitlessInfinity,
    LimitlessBlue,
    LimitlessRed,
    LimitlessPurple,
    InfiniteVoid,
    TkGrasp,
    TkPush,
    TkRend,
    TkRise,
    TkOrbit,
    TkFlight,
}

impl PowerMove {
    /// Shrine and Limitless, which `next` and `prev` go round.
    pub const ALL: [PowerMove; 9] = [
        PowerMove::ShrineDismantle,
        PowerMove::ShrineCleave,
        PowerMove::ShrineWorldSlash,
        PowerMove::MalevolentShrine,
        PowerMove::LimitlessInfinity,
        PowerMove::LimitlessBlue,
        PowerMove::LimitlessRed,
        PowerMove::LimitlessPurple,
        PowerMove::InfiniteVoid,
    ];

    /// The Telekinesis set, which `next` and `prev` go round when one of them is picked.
    pub const TELEKINESIS: [PowerMove; 6] = [
        PowerMove::TkGrasp,
        PowerMove::TkPush,
        PowerMove::TkRend,
        PowerMove::TkRise,
        PowerMove::TkOrbit,
        PowerMove::TkFlight,
    ];

    pub fn is_telekinesis(self) -> bool {
        Self::TELEKINESIS.contains(&self)
    }

    /// The list of techniques this one is in.
    fn set(self) -> &'static [PowerMove] {
        if self.is_telekinesis() { &Self::TELEKINESIS } else { &Self::ALL }
    }

    /// The first technique of the other set.
    pub fn other_set(self) -> Self {
        if self.is_telekinesis() { Self::ALL[0] } else { Self::TELEKINESIS[0] }
    }

    pub fn name(self) -> &'static str {
        match self {
            PowerMove::ShrineDismantle => "Shrine: Dismantle",
            PowerMove::ShrineCleave => "Shrine: Cleave",
            PowerMove::ShrineWorldSlash => "Shrine: World-Cutting Slash",
            PowerMove::MalevolentShrine => "Domain: Malevolent Shrine",
            PowerMove::LimitlessInfinity => "Limitless: Infinity",
            PowerMove::LimitlessBlue => "Limitless: Amplified Blue",
            PowerMove::LimitlessRed => "Limitless: Reversal Red",
            PowerMove::LimitlessPurple => "Limitless: Hollow Purple",
            PowerMove::InfiniteVoid => "Domain: Infinite Void",
            PowerMove::TkGrasp => "Telekinesis: Grasp",
            PowerMove::TkPush => "Telekinesis: Force Push",
            PowerMove::TkRend => "Telekinesis: Rend",
            PowerMove::TkRise => "Telekinesis: Rise",
            PowerMove::TkOrbit => "Telekinesis: Orbit",
            PowerMove::TkFlight => "Telekinesis: Flight",
        }
    }

    pub fn next(self) -> Self {
        let set = self.set();
        let i = set.iter().position(|&m| m == self).unwrap_or(0);
        set[(i + 1) % set.len()]
    }

    pub fn prev(self) -> Self {
        let set = self.set();
        let i = set.iter().position(|&m| m == self).unwrap_or(0);
        set[(i + set.len() - 1) % set.len()]
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PowerInput {
    pub lmb_down: bool,
    pub lmb_pressed: bool,
    pub lmb_released: bool,
    pub rmb_down: bool,
    pub mouse_delta: Vec2,
    pub toggle_infinity: bool,
    /// Sat in a car: Infinity would push the seat away.
    pub seated: bool,
    pub rmb_pressed: bool,
    /// The wheel, in notches, positive away from the user.
    pub wheel: f32,
    /// Where the keys ask to fly: right, up, ahead, each -1 to 1.
    pub fly: Vec3,
    pub boost: bool,
}

struct PowerParticle {
    pos: Vec3,
    vel: Vec3,
    radius: f32,
    softness: f32,
    color: Vec4,
    life: f32,
    max_life: f32,
}

struct SlashWave {
    pos: Vec3,
    vel: Vec3,
    span_dir: Vec3,
    normal: Vec3,
    /// A point on the plane it cuts along, fixed where it was fired so every cut of a thing lies in one plane.
    plane_point: Vec3,
    width: f32,
    energy: f32,
    life: f32,
    caster: usize,
}

struct BlueOrb {
    pos: Vec3,
    vel: Vec3,
    power: f32,
    life: f32,
    caster: usize,
    hum_cooldown: f32,
}

struct RedOrb {
    pos: Vec3,
    vel: Vec3,
    power: f32,
    life: f32,
    caster: usize,
}

struct PurpleOrb {
    pos: Vec3,
    vel: Vec3,
    radius: f32,
    life: f32,
    caster: usize,
}

struct MalevolentDomain {
    center: Vec3,
    shrine_obj: ObjectId,
    life: f32,
    slash_accum: f32,
    /// Which of the solids in range is cut next, so every one of them gets its turn instead of the dice picking some twice.
    next_solid: usize,
    saved_sun: Sun,
    caster: usize,
}

struct VoidDomain {
    center: Vec3,
    life: f32,
    saved_sun: Sun,
    caster: usize,
}

pub struct Powers {
    pub selected: PowerMove,
    /// Whether the mouse works the selected technique. Off, only what's already been thrown carries on.
    pub active: bool,
    pub infinity_active: bool,
    charging: Option<(PowerMove, f32)>,
    drag_accum: Vec2,
    charge_sound_cd: f32,
    prev_lmb: bool,
    slashes: Vec<SlashWave>,
    blues: Vec<BlueOrb>,
    reds: Vec<RedOrb>,
    purples: Vec<PurpleOrb>,
    frozen_bullets: Vec<(Vec3, Vec3, f32)>,
    malevolent: Option<MalevolentDomain>,
    void_domain: Option<VoidDomain>,
    particles: Vec<PowerParticle>,
    pub(crate) tk: Telekinesis,
    rng: Rng,
}

impl Default for Powers {
    fn default() -> Self {
        Self::new()
    }
}

impl Powers {
    pub fn new() -> Self {
        Self {
            selected: PowerMove::ShrineDismantle,
            active: false,
            infinity_active: false,
            charging: None,
            drag_accum: Vec2::ZERO,
            charge_sound_cd: 0.0,
            prev_lmb: false,
            slashes: Vec::new(),
            blues: Vec::new(),
            reds: Vec::new(),
            purples: Vec::new(),
            frozen_bullets: Vec::new(),
            malevolent: None,
            void_domain: None,
            particles: Vec::new(),
            tk: Telekinesis::new(),
            rng: Rng::new(0x5A17_C0DE),
        }
    }

    /// Drops everything in flight and puts the light back, for when the scene it was in is cleared.
    pub fn reset(&mut self, ctx: &mut Context) {
        self.tk.stand_down(ctx);
        if let Some(old) = self.malevolent.take() {
            ctx.sun = old.saved_sun;
        }
        if let Some(old) = self.void_domain.take() {
            ctx.sun = old.saved_sun;
        }
        *self = Self { selected: self.selected, active: self.active, infinity_active: self.infinity_active, ..Self::new() };
    }

    pub fn select(&mut self, technique: PowerMove) {
        if self.selected != technique {
            self.selected = technique;
            self.charging = None;
            self.drag_accum = Vec2::ZERO;
        }
    }

    pub fn hud_label(&self) -> Option<String> {
        let charge = match self.charging {
            Some((PowerMove::ShrineWorldSlash, t)) => format!(" [{:.0}%]", (t / 0.9 * 100.0).min(100.0)),
            Some((PowerMove::LimitlessBlue, t)) => format!(" [{:.0}%]", (t / 1.0 * 100.0).min(100.0)),
            Some((PowerMove::LimitlessRed, t)) => format!(" [{:.0}%]", (t / 0.8 * 100.0).min(100.0)),
            Some((PowerMove::LimitlessPurple, t)) => format!(" [{:.0}%]", (t / 0.85 * 100.0).min(100.0)),
            Some((PowerMove::ShrineDismantle, t)) if t > 0.12 => format!(" [{:.0}%]", (t / 0.8 * 100.0).min(100.0)),
            _ => String::new(),
        };
        let charge = if self.selected.is_telekinesis() { self.tk.hud(self.selected) } else { charge };
        let inf = if self.infinity_active { " | Infinity: ON" } else { " | Infinity: OFF" };
        Some(format!("{}{}{}", self.selected.name(), charge, inf))
    }

    pub fn particles(&self) -> Vec<Particle> {
        let mut out: Vec<Particle> = self.tk.particles();
        out.extend(self
            .particles
            .iter()
            .map(|p| {
                let fade = (p.life / p.max_life).clamp(0.0, 1.0);
                Particle {
                    position: p.pos,
                    radius: p.radius * (0.65 + 0.35 * fade),
                    velocity: p.vel,
                    softness: p.softness,
                    color: Vec4::new(p.color.x, p.color.y, p.color.z, p.color.w * fade),
                }
            }));
        for &(pos, dir, radius) in &self.frozen_bullets {
            out.push(Particle {
                position: pos,
                radius: radius * 1.6,
                velocity: dir * 0.08,
                softness: 0.0,
                color: Vec4::new(1.2, 0.9, 0.45, 0.95),
            });
            out.push(Particle {
                position: pos,
                radius: radius * 3.0,
                velocity: Vec3::ZERO,
                softness: 4.5,
                color: Vec4::new(0.45, 1.4, 3.8, 0.45),
            });
        }
        out
    }

    pub fn lights(&self) -> Vec<PointLight> {
        let mut out = Vec::new();
        for b in &self.blues {
            out.push(PointLight {
                position: b.pos,
                radius: 7.5 + b.power * 3.0,
                color: Vec3::new(0.18, 0.58, 1.0),
                intensity: 3.5 + b.power * 3.0,
            });
        }
        for r in &self.reds {
            out.push(PointLight {
                position: r.pos,
                radius: 6.5 + r.power * 2.5,
                color: Vec3::new(1.0, 0.14, 0.1),
                intensity: 4.0 + r.power * 3.5,
            });
        }
        for p in &self.purples {
            out.push(PointLight {
                position: p.pos,
                radius: 13.0,
                color: Vec3::new(0.72, 0.22, 1.0),
                intensity: 7.5,
            });
        }
        if let Some(m) = &self.malevolent {
            out.push(PointLight {
                position: m.center + Vec3::Y * 3.0,
                radius: 14.0,
                color: Vec3::new(0.9, 0.12, 0.1),
                intensity: 3.0,
            });
        }
        if let Some(v) = &self.void_domain {
            out.push(PointLight {
                position: v.center + Vec3::Y * 4.0,
                radius: 18.0,
                color: Vec3::new(0.45, 0.72, 1.0),
                intensity: 2.8,
            });
        }
        out
    }

    /// Reads the mouse from `ctx.input` and works the selected technique for `player` while `active`.
    pub fn update(&mut self, ctx: &mut Context, player: &Player, sound: Option<&SoundEngine>, dt: f32) {
        let live = self.active && ctx.cursor_grabbed();
        let down = live && ctx.input.mouse_down(crate::input::MouseButton::Left);
        let pressed = live && ctx.input.mouse_pressed(crate::input::MouseButton::Left);
        let released = !down && self.prev_lmb;
        self.prev_lmb = down;
        let input = PowerInput {
            lmb_down: down,
            lmb_pressed: pressed,
            lmb_released: released,
            rmb_down: live && ctx.input.mouse_down(crate::input::MouseButton::Right),
            mouse_delta: ctx.input.mouse_delta,
            toggle_infinity: false,
            seated: player.driving.is_some(),
            rmb_pressed: live && ctx.input.mouse_pressed(crate::input::MouseButton::Right),
            wheel: if live { ctx.input.scroll } else { 0.0 },
            fly: {
                let held = |key| ctx.input.key_down(key) as i32 as f32;
                use crate::input::KeyCode;
                Vec3::new(held(KeyCode::KeyD) - held(KeyCode::KeyA), held(KeyCode::Space) - held(KeyCode::ControlLeft), held(KeyCode::KeyW) - held(KeyCode::KeyS))
            },
            boost: ctx.input.key_down(crate::input::KeyCode::ShiftLeft),
        };
        if !self.active {
            self.tk.stand_down(ctx);
        }
        let aim_origin = ctx.camera.position;
        let aim_dir = player.look();
        self.update_with(ctx, player.human, (aim_origin, aim_dir), input, sound, dt);
    }

    pub fn update_with(
        &mut self,
        ctx: &mut Context,
        caster: usize,
        aim: (Vec3, Vec3),
        input: PowerInput,
        sound: Option<&SoundEngine>,
        dt: f32,
    ) {
        let (aim_origin, aim_dir) = aim;
        let step = (dt * ctx.time_scale).max(1e-5);
        self.charge_sound_cd = (self.charge_sound_cd - step).max(0.0);
        // the Telekinesis set works from the whole of the input; what the others would do with it is left alone
        let input = if self.selected.is_telekinesis() {
            self.tk.update(ctx, self.selected, caster, aim, &input, sound, step);
            PowerInput { seated: input.seated, ..Default::default() }
        } else {
            self.tk.stand_down(ctx);
            input
        };

        if input.toggle_infinity {
            self.infinity_active = !self.infinity_active;
        }

        let (caster_center, caster_vel, r_hand_pos, r_hand_vel, l_hand_pos) = caster_kinematics(ctx, caster, aim_origin, aim_dir);
        let aim_dir = aim_dir.normalize_or(Vec3::NEG_Z);
        let aim_right = aim_dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let aim_up = aim_right.cross(aim_dir).normalize_or(Vec3::Y);
        // what's thrown leaves the hand and crosses the line of sight where the crosshair lands, or 12 m out if that's nearer,
        // so it doesn't rise over whatever stands behind a near target
        let own = held_bodies(ctx, caster);
        let reach = ctx.world.raycast_filtered(aim_origin, aim_dir, 80.0, |body, _| !is_own(ctx, body, caster, &own)).map_or(80.0, |hit| hit.distance);
        let mark = aim_origin + aim_dir * reach.max(12.0);
        let shot = if (mark - r_hand_pos).dot(aim_dir) > 0.5 { (mark - r_hand_pos).normalize_or(aim_dir) } else { aim_dir };

        if input.lmb_pressed {
            self.drag_accum = Vec2::ZERO;
            match self.selected {
                PowerMove::LimitlessInfinity => {
                    self.infinity_active = !self.infinity_active;
                }
                PowerMove::ShrineCleave => {
                    self.cast_cleave(ctx, caster, aim_origin, aim_dir, sound);
                }
                PowerMove::MalevolentShrine => {
                    self.deploy_malevolent_shrine(ctx, caster, caster_center, aim_dir, sound);
                }
                PowerMove::InfiniteVoid => {
                    self.deploy_infinite_void(ctx, caster, caster_center, sound);
                }
                PowerMove::ShrineDismantle
                | PowerMove::ShrineWorldSlash
                | PowerMove::LimitlessBlue
                | PowerMove::LimitlessRed
                | PowerMove::LimitlessPurple => {
                    self.charging = Some((self.selected, 0.0));
                }
                PowerMove::TkGrasp | PowerMove::TkPush | PowerMove::TkRend | PowerMove::TkRise | PowerMove::TkOrbit | PowerMove::TkFlight => {}
            }
        }

        if input.lmb_down {
            self.drag_accum += input.mouse_delta;
            if let Some((kind, t)) = &mut self.charging {
                *t += step;
                let charge_t = *t;
                match kind {
                    PowerMove::ShrineWorldSlash => {
                        let ready = charge_t >= 0.9;
                        let col = if ready { Vec4::new(4.8, 0.35, 0.25, 0.95) } else { Vec4::new(2.2, 0.12, 0.15, 0.85) };
                        for _ in 0..2 {
                            let off = self.rng_unit() * 0.22;
                            self.emit_particle(r_hand_pos + off, -off * 3.0 + r_hand_vel, 0.025, 3.8, col, 0.18);
                        }
                        if self.charge_sound_cd <= 0.0 && !ready {
                            if let Some(s) = sound {
                                s.play(SoundKind::RedCharge, r_hand_pos, 0.35);
                            }
                            self.charge_sound_cd = 0.45;
                        }
                    }
                    PowerMove::LimitlessBlue => {
                        let p = (charge_t / 1.0).clamp(0.15, 1.0);
                        self.emit_vortex_burst(r_hand_pos, 0.18 + p * 0.28, Vec4::new(0.25, 1.5, 4.6, 0.92), 5.0, 3);
                        if self.charge_sound_cd <= 0.0 {
                            if let Some(s) = sound {
                                s.play(SoundKind::BlueHum, r_hand_pos, 0.45 * p);
                            }
                            self.charge_sound_cd = 0.36;
                        }
                    }
                    PowerMove::LimitlessRed => {
                        let p = (charge_t / 0.8).clamp(0.15, 1.0);
                        self.emit_vortex_burst(r_hand_pos, 0.09 + p * 0.12, Vec4::new(5.2, 0.25, 0.2, 0.95), 5.3, 2);
                        if self.charge_sound_cd <= 0.0 {
                            if let Some(s) = sound {
                                s.play(SoundKind::RedCharge, r_hand_pos, 0.55);
                            }
                            self.charge_sound_cd = 0.38;
                        }
                    }
                    PowerMove::LimitlessPurple => {
                        let p = (charge_t / 0.85).clamp(0.0, 1.0);
                        let meet = l_hand_pos.lerp(r_hand_pos, 0.5) + aim_dir * 0.35;
                        let blue_at = l_hand_pos.lerp(meet, p);
                        let red_at = r_hand_pos.lerp(meet, p);
                        self.emit_vortex_burst(blue_at, 0.16, Vec4::new(0.25, 1.5, 4.6, 0.9), 5.0, 2);
                        self.emit_vortex_burst(red_at, 0.16, Vec4::new(5.0, 0.25, 0.2, 0.9), 5.3, 2);
                        if p > 0.85 {
                            self.emit_vortex_burst(meet, 0.32, Vec4::new(3.4, 0.45, 5.6, 0.95), 5.8, 3);
                        }
                        if self.charge_sound_cd <= 0.0 {
                            if let Some(s) = sound {
                                s.play(SoundKind::RedCharge, meet, 0.55);
                            }
                            self.charge_sound_cd = 0.4;
                        }
                    }
                    _ => {}
                }
            }
        }

        if input.lmb_released {
            if let Some((kind, charge_t)) = self.charging.take() {
                let swing_vec = self.swing_plane_dir(aim_right, aim_up, r_hand_vel);
                match kind {
                    PowerMove::ShrineDismantle => {
                        let count = if charge_t < 0.2 { 1 } else { (3 + (charge_t * 2.5) as usize).min(5) };
                        self.fire_dismantle(caster, (r_hand_pos, shot, r_hand_vel), swing_vec, count, charge_t, sound);
                    }
                    PowerMove::ShrineWorldSlash if charge_t >= 0.9 => {
                        self.fire_world_slash(ctx, caster, aim_origin, aim_dir, swing_vec, sound);
                    }
                    PowerMove::LimitlessBlue => {
                        let power = (charge_t / 1.0).clamp(0.35, 1.4);
                        let vel = shot * (16.0 + 6.0 * power) + r_hand_vel * 0.65;
                        self.blues.push(BlueOrb { pos: r_hand_pos + shot * 0.35, vel, power, life: 4.5, caster, hum_cooldown: 0.0 });
                        if let Some(s) = sound {
                            s.play(SoundKind::BlueHum, r_hand_pos, 0.85);
                        }
                    }
                    PowerMove::LimitlessRed => {
                        let power = (charge_t / 0.8).clamp(0.4, 1.4);
                        if charge_t < 0.2 {
                            self.detonate_red(ctx, r_hand_pos + shot * 1.4, shot, power * 0.85, caster, sound);
                        } else {
                            let vel = shot * 38.0 + r_hand_vel * 0.65;
                            self.reds.push(RedOrb { pos: r_hand_pos + shot * 0.3, vel, power, life: 1.6, caster });
                            if let Some(s) = sound {
                                s.play(SoundKind::RedBlast, r_hand_pos, 0.65);
                            }
                        }
                    }
                    PowerMove::LimitlessPurple if charge_t >= 0.55 => {
                        let launch_pos = aim_origin + aim_dir * 1.3;
                        self.spawn_purple(ctx, launch_pos, aim_dir * 28.0 + caster_vel * 0.5, caster, sound);
                    }
                    _ => {}
                }
            }
        }

        if self.infinity_active && !input.seated {
            self.step_infinity(ctx, caster, caster_center, caster_vel, step);
        } else if !self.frozen_bullets.is_empty() {
            for (pos, _, _) in self.frozen_bullets.drain(..) {
                ctx.gore.sparks(pos, Vec3::NEG_Y, 1);
            }
        }
        self.step_slashes(ctx, step, sound);
        self.step_blues(ctx, aim_origin, aim_dir, input.rmb_down, step, sound);
        self.step_reds(ctx, step, sound);
        self.collide_red_into_blue(ctx, sound);
        self.step_purples(ctx, step);
        self.step_malevolent(ctx, step, sound);
        self.step_void_domain(ctx, step);
        self.step_particles(step);
    }

    fn swing_plane_dir(&self, aim_right: Vec3, aim_up: Vec3, hand_vel: Vec3) -> Vec3 {
        let mut dir = aim_right * self.drag_accum.x - aim_up * self.drag_accum.y;
        if dir.length_squared() < 16.0 {
            dir = hand_vel;
        }
        dir.normalize_or((aim_right * 0.85 + aim_up * 0.52).normalize())
    }

    fn fire_dismantle(
        &mut self,
        caster: usize,
        // where the hand is, which way it's thrown, and how fast the hand is moving
        (origin, aim_dir, hand_vel): (Vec3, Vec3, Vec3),
        swing_dir: Vec3,
        count: usize,
        charge_t: f32,
        sound: Option<&SoundEngine>,
    ) {
        let width = 1.5 + charge_t.min(1.0) * 0.7;
        // N·s behind each blade: cuts brick and timber outright, concrete once charged (see Destructible)
        let energy = 380.0 + charge_t.min(1.0) * 650.0;
        let axis = aim_dir.cross(swing_dir).normalize_or(Vec3::Y);
        for i in 0..count {
            let spread = if count == 1 { 0.0 } else { (i as f32 / (count - 1) as f32 - 0.5) * 0.42 };
            let dir = (Quat::from_axis_angle(axis, spread) * aim_dir).normalize();
            let span = (swing_dir - dir * swing_dir.dot(dir)).normalize_or(dir.any_orthonormal_vector());
            let normal = dir.cross(span).normalize_or(Vec3::Y);
            // kept in its own plane, or the cuts it makes would drift off it
            let vel = dir * 48.0 + (hand_vel - normal * hand_vel.dot(normal)) * 0.5;
            self.slashes.push(SlashWave {
                pos: origin + dir * 0.45,
                vel,
                span_dir: span,
                normal,
                plane_point: origin + dir * 0.45,
                width,
                energy,
                life: 0.75,
                caster,
            });
        }
        if let Some(s) = sound {
            s.play(SoundKind::SlashCrisp, origin, 0.85);
        }
    }

    /// Touch it and it comes apart, whatever it is: the cut is as hard as what it lands on is tough.
    fn cast_cleave(&mut self, ctx: &mut Context, caster: usize, aim_origin: Vec3, aim_dir: Vec3, sound: Option<&SoundEngine>) {
        const REACH: f32 = 4.0;
        let own = held_bodies(ctx, caster);
        let Some(hit) = ctx.world.raycast_filtered(aim_origin, aim_dir, REACH, |body, _| !is_own(ctx, body, caster, &own)) else { return };
        let Some(id) = ctx.object_of(hit.body) else { return };
        let toughness = ctx.objects.get(id).and_then(|o| o.destructible).map_or(0.0, |d| d.toughness);
        let tangent = hit.normal.any_orthonormal_vector();
        let bitangent = hit.normal.cross(tangent).normalize();

        if ctx.human_of(id).is_some() {
            let force = cleave_force(toughness);
            let cuts = 8;
            for i in 0..cuts {
                let angle = i as f32 / cuts as f32 * std::f32::consts::PI;
                let dir = tangent * angle.cos() + bitangent * angle.sin();
                let edge = [hit.point - dir * 0.35 + hit.normal * 0.08, hit.point + dir * 0.35 + hit.normal * 0.08];
                let swept = edge.map(|p| p - hit.normal * 0.25);
                ctx.strike(edge, swept, force, Some(caster));
                self.emit_slash_arc(hit.point, dir, hit.normal, 0.55, Vec4::new(4.2, 0.3, 0.25, 0.95));
            }
        } else {
            let metal = ctx.objects.get(id).is_some_and(|o| o.material.surface == Surface::Metal);
            let held = ctx.world.body(hit.body).filter(|b| b.is_dynamic()).map(|b| (hit.body, b.transform().inverse()));
            // straight down through it, whichever way it's facing
            let plane = aim_dir.cross(Vec3::Y).normalize_or(tangent);
            let cut_along = hit.normal.cross(plane).normalize_or(bitangent);
            if stands_on(ctx, caster) != Some(id) && !cut_object(ctx, id, hit.point, plane, cleave_force(toughness)) {
                ctx.damage(id, hit.point, aim_dir, cleave_force(toughness));
            }
            ctx.gore.gash(metal, hit.point, hit.normal, cut_along * 0.45, 0.014, held);
            self.emit_slash_arc(hit.point, cut_along, hit.normal, 0.7, Vec4::new(4.4, 3.8, 3.8, 0.95));
        }
        ctx.flash(hit.point, Vec3::new(1.0, 0.2, 0.15), 3.0, 4.0, 0.12);
        if let Some(s) = sound {
            s.play(SoundKind::SlashCrisp, hit.point, 1.0);
        }
    }

    /// Everything inside a 12 m wide, 45 m long sheet along the swing is cut through, people and walls alike.
    fn fire_world_slash(
        &mut self,
        ctx: &mut Context,
        caster: usize,
        origin: Vec3,
        aim_dir: Vec3,
        swing_dir: Vec3,
        sound: Option<&SoundEngine>,
    ) {
        let span = (swing_dir - aim_dir * swing_dir.dot(aim_dir)).normalize_or(aim_dir.any_orthonormal_vector());
        let plane_normal = aim_dir.cross(span).normalize_or(Vec3::Y);
        const WIDTH: f32 = 12.0;
        const RANGE: f32 = 45.0;

        // people: a blade a meter wide per lane, lanes overlapping, each swept the whole way
        let samples = 15usize;
        for i in 0..samples {
            let u = (i as f32 / (samples - 1) as f32 - 0.5) * WIDTH;
            let row_start = origin + aim_dir * 0.6 + span * u;
            let row_end = row_start + aim_dir * RANGE;
            let edge = [row_start - span * 0.5, row_start + span * 0.5];
            let swept = [row_end - span * 0.5, row_end + span * 0.5];
            ctx.strike(edge, swept, 12_000.0, Some(caster));
        }

        // solids: whatever the sheet's plane goes through, by its bounding box
        let own = held_bodies(ctx, caster);
        let reach = |half: Vec3, axis: Vec3| half.dot(axis.abs());
        let cut: Vec<(ObjectId, Vec3)> = ctx
            .world
            .bodies()
            .filter(|(_, b)| !matches!(b.shape, Shape::Plane))
            .filter(|&(_, b)| {
                let (lo, hi) = b.aabb();
                let (center, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                let rel = center - origin;
                rel.dot(plane_normal).abs() <= reach(half, plane_normal)
                    && (rel.dot(aim_dir) - (RANGE * 0.5 + 0.3)).abs() <= RANGE * 0.5 + reach(half, aim_dir)
                    && rel.dot(span).abs() <= WIDTH * 0.5 + reach(half, span)
            })
            .filter(|&(h, _)| !is_own(ctx, h, caster, &own))
            .filter_map(|(h, b)| Some((ctx.object_of(h)?, b.position)))
            .collect();
        for (id, at) in cut {
            let (metal, held) = match ctx.objects.get(id) {
                Some(obj) => (
                    obj.material.surface == Surface::Metal,
                    obj.body.and_then(|b| ctx.world.body(b)).filter(|b| b.is_dynamic()).map(|b| (obj.body.unwrap(), b.transform().inverse())),
                ),
                None => continue,
            };
            if cut_object(ctx, id, origin, plane_normal, 25_000.0) {
                ctx.gore.gash(metal, at, -aim_dir, span * 1.4, 0.025, held);
                if metal {
                    ctx.gore.sparks(at, -aim_dir, 10);
                }
            }
        }

        sever_joints(ctx, origin, plane_normal, RANGE + WIDTH);

        // Visual sheet of HDR white-crimson arcs out to 45 m.
        for s in 0..16 {
            let d = 1.5 + (s as f32 / 15.0) * (RANGE - 2.0);
            let center = origin + aim_dir * d;
            self.emit_slash_arc(center, span, plane_normal, WIDTH * 0.5, Vec4::new(5.5, 0.45, 0.35, 0.98));
        }
        ctx.flash(origin + aim_dir * 4.0, Vec3::new(1.0, 0.25, 0.2), 8.0, 18.0, 0.25);
        if let Some(s) = sound {
            s.play(SoundKind::WorldSlash, origin + aim_dir * 2.0, 1.2);
        }
    }

    fn deploy_malevolent_shrine(
        &mut self,
        ctx: &mut Context,
        caster: usize,
        caster_center: Vec3,
        aim_dir: Vec3,
        sound: Option<&SoundEngine>,
    ) {
        if let Some(old) = self.malevolent.take() {
            ctx.sun = old.saved_sun;
            ctx.despawn(old.shrine_obj);
        }
        let flat = aim_dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let shrine_pos = (caster_center - flat * 2.8).with_y(caster_center.y - 0.9);
        let ground_y = ctx.world.raycast(shrine_pos + Vec3::Y * 3.0, Vec3::NEG_Y, 8.0).map_or(shrine_pos.y, |h| h.point.y);
        let base_pos = shrine_pos.with_y(ground_y);
        let yaw = (-flat.x).atan2(-flat.z);
        let transform = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), base_pos);
        let mesh = shrine_monument_mesh();
        let shrine_obj = ctx.spawn_mesh(&mesh, transform);

        let saved_sun = ctx.sun;
        ctx.sun.intensity = saved_sun.intensity * 0.35;
        ctx.sun.ambient = saved_sun.ambient * 0.45;
        ctx.sun.color = Vec3::new(0.85, 0.35, 0.32);

        self.malevolent = Some(MalevolentDomain {
            center: caster_center.with_y(ground_y),
            shrine_obj,
            life: 14.0,
            slash_accum: 0.0,
            next_solid: 0,
            saved_sun,
            caster,
        });
        ctx.flash(base_pos + Vec3::Y * 2.5, Vec3::new(1.0, 0.12, 0.1), 6.0, 24.0, 0.6);
        if let Some(s) = sound {
            s.play(SoundKind::MalevolentDomain, base_pos, 1.15);
        }
    }

    fn deploy_infinite_void(&mut self, ctx: &mut Context, caster: usize, center: Vec3, sound: Option<&SoundEngine>) {
        if let Some(old) = self.void_domain.take() {
            ctx.sun = old.saved_sun;
        }
        let saved_sun = ctx.sun;
        ctx.sun.intensity = saved_sun.intensity * 0.18;
        ctx.sun.ambient = saved_sun.ambient * 0.65;
        ctx.sun.color = Vec3::new(0.45, 0.65, 1.0);

        self.void_domain = Some(VoidDomain {
            center,
            life: 12.0,
            saved_sun,
            caster,
        });
        ctx.flash(center + Vec3::Y * 2.0, Vec3::new(0.4, 0.75, 1.0), 7.0, 26.0, 0.7);
        if let Some(s) = sound {
            s.play(SoundKind::InfiniteVoid, center, 1.1);
        }
    }

    fn step_infinity(&mut self, ctx: &mut Context, caster: usize, center: Vec3, caster_vel: Vec3, dt: f32) {
        const OUTER: f32 = 2.4;
        const INNER: f32 = 0.45;

        // Asymptotically halt incoming bullets (including fast rounds that would tunnel in one step).
        let mut bi = 0;
        while bi < ctx.bullets.len() {
            let b = &mut ctx.bullets[bi];
            let to_b = b.position - center;
            let d = to_b.length();
            let step_vec = b.velocity * dt;
            let step_len = step_vec.length();
            let t_closest = if step_len > 1e-4 {
                ((-to_b).dot(step_vec) / (step_len * step_len)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let closest = b.position + step_vec * t_closest;
            let d_closest = closest.distance(center);
            if d > OUTER && d_closest > OUTER {
                bi += 1;
                continue;
            }
            let dir = to_b.normalize_or((closest - center).normalize_or(Vec3::NEG_Z));
            let incoming = b.velocity.dot(center - b.position) > 0.0;
            if !incoming && d > 0.9 {
                bi += 1;
                continue;
            }
            let eff_d = d.min(d_closest.max(INNER));
            let gap = (eff_d - INNER).max(0.02);
            let keep = (-dt * 0.45 / gap).exp();
            b.velocity *= keep;
            // Prevent supersonic bullets from tunneling past `INNER` in a single physics step.
            if incoming && step_len > (d - INNER).max(0.05) {
                let target_pos = center - b.velocity.normalize_or(-dir) * (INNER + 0.05);
                b.position = target_pos;
                b.velocity *= 0.08;
            }
            if eff_d < 1.1 {
                b.velocity.y += 9.81 * dt;
            }
            if b.position.distance(center) < INNER {
                let out = (b.position - center).normalize_or(dir);
                b.position = center + out * INNER;
                if b.velocity.dot(out) < 0.0 {
                    b.velocity -= out * b.velocity.dot(out);
                }
            }
            if b.velocity.length() < 16.0 && b.position.distance(center) <= 0.85 {
                let frozen_pos = b.position;
                let frozen_dir = b.velocity.normalize_or(-dir);
                let radius = b.round.caliber * 0.5;
                ctx.bullets.swap_remove(bi);
                if self.frozen_bullets.len() < 128 {
                    self.frozen_bullets.push((frozen_pos, frozen_dir, radius));
                }
                continue;
            }
            if self.rng.f32() < 0.25 {
                self.emit_particle(b.position, Vec3::ZERO, 0.022, 4.5, Vec4::new(0.55, 1.5, 3.8, 0.75), 0.14);
            }
            bi += 1;
        }
        // Gently slide frozen bullets off tangentially if the caster walks into them.
        self.frozen_bullets.retain_mut(|(pos, _, _)| {
            let off = *pos - center;
            let d = off.length();
            if d < INNER {
                let out = off.normalize_or(Vec3::Z);
                *pos = center + out * INNER;
                *pos += (caster_vel - out * caster_vel.dot(out)) * dt * 0.5;
            }
            d < OUTER
        });

        // Everything else is let in no faster than the gap left between it and the user allows, so it comes ever
        // more slowly and never arrives. SLOWING is per second of gap (a guess, tuned so a thrown ball stops in a third of a second).
        const SLOWING: f32 = 10.0;
        let own = held_bodies(ctx, caster);
        let half_of = |b: &glengine_physics::Body| {
            let (lo, hi) = b.aabb();
            (hi - lo) * 0.5
        };
        let near: Vec<BodyHandle> = ctx
            .world
            .bodies()
            .filter(|&(_, b)| b.is_dynamic() && b.position.distance(center) <= OUTER + half_of(b).length())
            .filter(|&(h, _)| !is_own(ctx, h, caster, &own))
            .map(|(h, _)| h)
            .collect();
        for h in near {
            let Some(b) = ctx.world.body_mut(h) else { continue };
            let to_b = b.position - center;
            let d = to_b.length();
            let dir = to_b / d.max(1e-4);
            let gap = (d - INNER - half_of(b).dot(dir.abs())).max(0.0);
            let closing = (caster_vel - b.linear_velocity).dot(dir);
            let allowed = SLOWING * gap;
            if closing > allowed {
                b.wake();
                b.linear_velocity += dir * (closing - allowed) * (1.0 - (-dt * 25.0).exp());
                b.angular_velocity *= (-dt * 4.0).exp();
            }
        }
    }

    fn step_slashes(&mut self, ctx: &mut Context, dt: f32, sound: Option<&SoundEngine>) {
        let mut idx = 0;
        let mut own: Vec<(usize, Vec<BodyHandle>)> = Vec::new();
        while idx < self.slashes.len() {
            let prev_pos = self.slashes[idx].pos;
            let vel = self.slashes[idx].vel;
            self.slashes[idx].pos += vel * dt;
            self.slashes[idx].life -= dt;
            let s = &self.slashes[idx];
            let next_pos = s.pos;
            let half = s.span_dir * (s.width * 0.5);
            let edge = [prev_pos - half, prev_pos + half];
            let swept = [next_pos - half, next_pos + half];
            let force = s.energy;
            let caster = s.caster;
            let normal = s.normal;
            let plane_point = s.plane_point;
            let span_dir = s.span_dir;
            let dir = s.vel.normalize_or(Vec3::Z);

            ctx.strike(edge, swept, force, Some(caster));

            let mut hit_info: Option<(ObjectId, Vec3, Vec3)> = None;
            for frac in [-0.4, 0.0, 0.4] {
                let from = prev_pos + span_dir * (s.width * frac);
                let step_vec = next_pos - prev_pos;
                if !own.iter().any(|(c, _)| *c == caster) {
                    own.push((caster, held_bodies(ctx, caster)));
                }
                let held = &own.iter().find(|(c, _)| *c == caster).unwrap().1;
                if let Some(hit) = ctx.world.raycast_filtered(from, dir, step_vec.length() + 0.1, |body, _| !is_own(ctx, body, caster, held)) {
                    if let Some(id) = ctx.object_of(hit.body) {
                        if ctx.human_of(id).is_none() {
                            hit_info = Some((id, hit.point, hit.normal));
                            break;
                        }
                    }
                }
            }
            if let Some((id, pt, hit_n)) = hit_info {
                if let Some(obj) = ctx.objects.get(id) {
                    let metal = obj.material.surface == Surface::Metal;
                    let held = obj.body.and_then(|b| ctx.world.body(b)).filter(|b| b.is_dynamic()).map(|b| (obj.body.unwrap(), b.transform().inverse()));
                    ctx.gore.gash(metal, pt, hit_n, span_dir * 0.65, 0.015, held);
                    if metal {
                        ctx.gore.sparks(pt, hit_n, 6);
                    }
                }
                // nobody cuts the floor from under their own feet
                let built = ctx.objects.get(id).filter(|o| o.built.is_some()).and_then(|o| o.destructible).map(|d| d.toughness);
                if stands_on(ctx, caster) != Some(id) && !cut_object(ctx, id, plane_point, normal, force * 1.4) {
                    ctx.damage(id, pt, dir, force * 1.4);
                }
                // a building takes something out of it: it went on through floor after floor as if they weren't there
                if let Some(toughness) = built {
                    self.slashes[idx].energy -= toughness;
                    if self.slashes[idx].energy < toughness * 0.5 {
                        self.slashes[idx].life = 0.0;
                    }
                }
                if let Some(snd) = sound {
                    snd.play(SoundKind::SlashCrisp, pt, 0.65);
                }
            }

            let arc_pos = next_pos;
            let arc_w = self.slashes[idx].width * 0.5;
            self.emit_slash_arc(arc_pos, span_dir, normal, arc_w, Vec4::new(4.2, 0.35, 0.25, 0.92));

            if self.slashes[idx].life <= 0.0 {
                self.slashes.swap_remove(idx);
            } else {
                idx += 1;
            }
        }
    }

    fn step_blues(&mut self, ctx: &mut Context, aim_origin: Vec3, aim_dir: Vec3, steering: bool, dt: f32, sound: Option<&SoundEngine>) {
        const PULL_RADIUS: f32 = 14.0;
        let mut idx = 0;
        while idx < self.blues.len() {
            if steering {
                let target = aim_origin + aim_dir * 9.0;
                let pull = (target - self.blues[idx].pos) * 7.0;
                self.blues[idx].vel = self.blues[idx].vel.lerp(pull, (dt * 6.0).min(1.0));
            } else {
                self.blues[idx].vel *= (-dt * 1.6).exp();
            }
            let vel = self.blues[idx].vel;
            self.blues[idx].pos += vel * dt;
            self.blues[idx].life -= dt;
            self.blues[idx].hum_cooldown -= dt;

            let orb_pos = self.blues[idx].pos;
            ctx.wake_near(orb_pos, PULL_RADIUS * 0.5);
            let power = self.blues[idx].power;
            let caster = self.blues[idx].caster;

            if self.blues[idx].hum_cooldown <= 0.0 {
                if let Some(s) = sound {
                    s.play(SoundKind::BlueHum, orb_pos, 0.7 * power.min(1.2));
                }
                self.blues[idx].hum_cooldown = 0.32;
            }

            // Pull bullets into the vortex.
            for b in &mut ctx.bullets {
                let d_vec = orb_pos - b.position;
                let d2 = d_vec.length_squared();
                if d2 < PULL_RADIUS * PULL_RADIUS && d2 > 0.04 {
                    let dir = d_vec / d2.sqrt();
                    let tang = dir.cross(Vec3::Y).normalize_or_zero();
                    b.velocity += (dir * (180.0 * power / d2.max(0.5)) + tang * 45.0) * dt;
                }
            }

            // Pull dynamic bodies & crush those trapped in the core.
            let own = held_bodies(ctx, caster);
            let bodies: Vec<(BodyHandle, ObjectId)> = ctx
                .world
                .bodies()
                .filter(|&(h, b)| b.is_dynamic() && b.position.distance_squared(orb_pos) < PULL_RADIUS * PULL_RADIUS && !is_own(ctx, h, caster, &own))
                .filter_map(|(h, _)| Some((h, ctx.object_of(h)?)))
                .collect();

            let mut crush_ids = Vec::new();
            for (h, id) in bodies {
                let Some(b) = ctx.world.body_mut(h) else { continue };
                let to_orb = orb_pos - b.position;
                let dist = to_orb.length();
                if dist < 0.1 {
                    continue;
                }
                let dir = to_orb / dist;
                let tang = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                // strong enough to beat a person's footing (friction holds about 8 m/s²) from a few meters off; a guess
                let accel = (160.0 * power / (dist * dist + 0.65)).min(120.0);
                let swirl = (16.0 * power / (dist + 0.5)).min(24.0);
                b.wake();
                b.linear_velocity += (dir * accel + tang * swirl) * dt;
                b.linear_velocity.y += 9.81 * dt * 0.65;
                if dist < 1.05 {
                    crush_ids.push((id, b.position, dir));
                }
            }
            for (id, pt, dir) in crush_ids {
                if self.rng.f32() < 0.25 {
                    ctx.damage(id, pt, dir, 140.0 * power);
                }
            }

            self.emit_vortex_burst(orb_pos, 0.45 + 0.25 * power, Vec4::new(0.22, 1.45, 4.8, 0.94), 5.0, 5);

            if self.blues[idx].life <= 0.0 {
                self.blues.swap_remove(idx);
            } else {
                idx += 1;
            }
        }
    }

    fn step_reds(&mut self, ctx: &mut Context, dt: f32, sound: Option<&SoundEngine>) {
        let mut idx = 0;
        while idx < self.reds.len() {
            let prev = self.reds[idx].pos;
            let next = prev + self.reds[idx].vel * dt;
            let move_vec = next - prev;
            let caster = self.reds[idx].caster;

            let own = held_bodies(ctx, caster);
            let hit = ctx.world.raycast_filtered(prev, move_vec.normalize_or(Vec3::Z), move_vec.length() + 0.18, |body, _| !is_own(ctx, body, caster, &own));

            self.reds[idx].pos = next;
            self.reds[idx].life -= dt;
            self.emit_vortex_burst(next, 0.16, Vec4::new(5.2, 0.25, 0.2, 0.96), 5.3, 3);

            if let Some(hit) = hit {
                let orb = self.reds.swap_remove(idx);
                self.detonate_red(ctx, hit.point, orb.vel.normalize_or(Vec3::Z), orb.power, orb.caster, sound);
            } else if self.reds[idx].life <= 0.0 {
                let orb = self.reds.swap_remove(idx);
                self.detonate_red(ctx, orb.pos, orb.vel.normalize_or(Vec3::Z), orb.power, orb.caster, sound);
            } else {
                idx += 1;
            }
        }
    }

    fn detonate_red(&mut self, ctx: &mut Context, center: Vec3, push_bias: Vec3, power: f32, caster: usize, sound: Option<&SoundEngine>) {
        const RADIUS: f32 = 9.0;
        ctx.wake_near(center, RADIUS);
        ctx.loosen_goods(center, RADIUS * 0.4, 160);
        let own = held_bodies(ctx, caster);
        let targets: Vec<(BodyHandle, ObjectId, Vec3)> = ctx
            .world
            .bodies()
            .filter(|&(h, b)| b.position.distance_squared(center) < RADIUS * RADIUS && !is_own(ctx, h, caster, &own))
            .filter_map(|(h, b)| Some((h, ctx.object_of(h)?, b.position)))
            .collect();

        for (h, id, pos) in targets {
            let away = ((pos - center).normalize_or(push_bias) * 0.75 + push_bias * 0.25).normalize_or(Vec3::Y);
            let dist = pos.distance(center);
            let falloff = (1.0 - dist / RADIUS).clamp(0.05, 1.0);
            let impact = 1600.0 * power * falloff;
            ctx.damage(id, pos, away, impact);
            if let Some(b) = ctx.world.body_mut(h) {
                if b.is_dynamic() {
                    b.wake();
                    b.linear_velocity += away * (32.0 * power * falloff);
                }
            }
        }
        for _ in 0..24 {
            let dir = self.rng_unit();
            let spd = self.rng.range(10.0, 28.0);
            self.emit_particle(center + dir * 0.2, dir * spd, 0.16, 5.3, Vec4::new(5.4, 0.28, 0.18, 0.96), 0.36);
        }
        ctx.flash(center, Vec3::new(1.0, 0.18, 0.12), 9.0, 16.0, 0.24);
        if let Some(s) = sound {
            s.play(SoundKind::RedBlast, center, 1.1);
        }
    }

    fn collide_red_into_blue(&mut self, ctx: &mut Context, sound: Option<&SoundEngine>) {
        let mut bi = 0;
        while bi < self.blues.len() {
            let mut hit_ri = None;
            for (ri, r) in self.reds.iter().enumerate() {
                if r.pos.distance_squared(self.blues[bi].pos) <= 2.2 * 2.2 {
                    hit_ri = Some(ri);
                    break;
                }
            }
            if let Some(ri) = hit_ri {
                let blue = self.blues.swap_remove(bi);
                let red = self.reds.swap_remove(ri);
                let mid = (blue.pos + red.pos) * 0.5;
                let vel = red.vel.normalize_or(blue.vel.normalize_or(Vec3::NEG_Z)) * 28.0;
                self.spawn_purple(ctx, mid, vel, red.caster, sound);
            } else {
                bi += 1;
            }
        }
    }

    fn spawn_purple(&mut self, ctx: &mut Context, pos: Vec3, vel: Vec3, caster: usize, sound: Option<&SoundEngine>) {
        self.purples.push(PurpleOrb { pos, vel, radius: 1.8, life: 2.2, caster });
        ctx.flash(pos, Vec3::new(0.75, 0.2, 1.0), 10.0, 22.0, 0.4);
        if let Some(s) = sound {
            s.play(SoundKind::HollowPurple, pos, 1.25);
        }
    }

    /// Hollow Purple takes what's in its way out of the world: people are torn apart, and solids are cut along the
    /// six faces of a box round it and what's inside the box deleted.
    fn step_purples(&mut self, ctx: &mut Context, dt: f32) {
        let mut idx = 0;
        while idx < self.purples.len() {
            let prev = self.purples[idx].pos;
            let vel = self.purples[idx].vel;
            self.purples[idx].pos += vel * dt;
            self.purples[idx].life -= dt;
            let p_pos = self.purples[idx].pos;
            let radius = self.purples[idx].radius;
            let vel_dir = self.purples[idx].vel.normalize_or(Vec3::NEG_Z);
            let caster = self.purples[idx].caster;

            ctx.wake_along(prev, p_pos, radius + 0.4);
            ctx.loosen_goods(p_pos, radius, 200);
            let edge = [prev - Vec3::Y * radius, prev + Vec3::Y * radius];
            let swept = [p_pos - Vec3::Y * radius, p_pos + Vec3::Y * radius];
            ctx.strike(edge, swept, 24_000.0, Some(caster));

            let right = vel_dir.cross(Vec3::Y).normalize_or(Vec3::X);
            let axes = [vel_dir, right, right.cross(vel_dir)];
            let own = held_bodies(ctx, caster);
            let hits: Vec<(ObjectId, Vec3, bool)> = ctx
                .world
                .bodies()
                .filter(|(_, b)| !matches!(b.shape, Shape::Plane))
                .filter(|&(_, b)| {
                    // the box's corners reach 1.74 times as far as its faces
                    let (lo, hi) = b.aabb();
                    p_pos.clamp(lo, hi).distance_squared(p_pos) <= (radius * 1.74) * (radius * 1.74)
                })
                .filter(|&(h, _)| !is_own(ctx, h, caster, &own))
                .filter_map(|(h, b)| Some((ctx.object_of(h)?, b.position, b.is_dynamic())))
                .collect();

            for (id, pos, dynamic) in hits {
                if ctx.objects.get(id).is_none() {
                    continue;
                }
                if ctx.human_of(id).is_some() {
                    ctx.damage(id, pos, vel_dir, 12_000.0);
                } else if ctx.cars.iter().any(|c| c.parts.iter().any(|p| p.object == id)) {
                    car::part_contact(&mut ctx.cars, id, 15_000.0, true);
                    ctx.damage(id, pos, vel_dir, 50_000.0);
                } else if is_item(ctx, id) {
                    continue;
                } else if ctx.objects.get(id).is_some_and(|o| o.destructible.is_some()) {
                    erase_box(ctx, id, p_pos, axes, radius);
                } else if dynamic && pos.distance_squared(p_pos) <= radius * radius {
                    ctx.despawn(id);
                }
            }

            if let Some(g) = ctx.world.raycast(p_pos, Vec3::NEG_Y, radius + 0.9) {
                ctx.gore.scorch(g.point, g.normal, radius * 0.95);
            }

            // Violet lightning + core vortex particles.
            for _ in 0..8 {
                let u = self.rng_unit();
                let col = if self.rng.f32() < 0.35 { Vec4::new(5.5, 4.6, 6.0, 0.98) } else { Vec4::new(3.2, 0.4, 5.8, 0.94) };
                self.emit_particle(p_pos + u * radius * 0.75, -u * 2.5 + vel_dir * 4.0, 0.28, 5.8, col, 0.22);
            }

            if self.purples[idx].life <= 0.0 {
                self.purples.swap_remove(idx);
            } else {
                idx += 1;
            }
        }
    }

    /// Cleave and Dismantle at once on everything in range: people are cut, and solids sliced through.
    fn step_malevolent(&mut self, ctx: &mut Context, dt: f32, sound: Option<&SoundEngine>) {
        let Some(mut domain) = self.malevolent.take() else { return };
        domain.life -= dt;
        if domain.life <= 0.0 {
            ctx.sun = domain.saved_sun;
            ctx.despawn(domain.shrine_obj);
            return;
        }
        const RADIUS: f32 = 28.0;
        ctx.wake_near(domain.center, RADIUS * 0.4);
        domain.slash_accum = (domain.slash_accum + dt * 28.0).min(8.0);
        let count = (domain.slash_accum as usize).min(6);
        domain.slash_accum -= count as f32;

        let own = held_bodies(ctx, domain.caster);
        let people: Vec<(ObjectId, Vec3)> = (0..ctx.humans.len())
            .filter(|&h| h != domain.caster)
            .flat_map(|h| ctx.humans[h].parts.iter().copied())
            .filter_map(|part| Some((part, ctx.world.body(ctx.objects.get(part)?.body?)?.position)))
            .filter(|&(_, at)| at.distance_squared(domain.center) <= RADIUS * RADIUS)
            .collect();
        // solids big enough to be worth cutting: smaller pieces are left to lie
        let solids: Vec<(ObjectId, Vec3)> = ctx
            .world
            .bodies()
            .filter(|&(_, b)| !matches!(b.shape, Shape::Plane) && b.position.distance_squared(domain.center) <= RADIUS * RADIUS)
            .filter(|&(h, b)| {
                let (lo, hi) = b.aabb();
                (hi - lo).max_element() > 0.12 && !is_own(ctx, h, domain.caster, &own)
            })
            .filter_map(|(h, b)| {
                let id = ctx.object_of(h)?;
                let breakable = ctx.objects.get(id)?.destructible.is_some();
                (id != domain.shrine_obj && breakable && ctx.human_of(id).is_none() && !is_item(ctx, id)).then_some((id, b.position))
            })
            .collect();

        for _ in 0..count {
            let cleave = self.rng.f32() < 0.5;
            let d1 = self.rng_unit();
            let d2 = self.rng_unit();
            if !people.is_empty() && (solids.is_empty() || self.rng.f32() < 0.5) {
                let (part, pos) = people[(self.rng.next_u64() as usize) % people.len()];
                let toughness = ctx.objects.get(part).and_then(|o| o.destructible).map_or(0.0, |d| d.toughness);
                let force = if cleave { cleave_force(toughness) } else { 320.0 };
                let edge = [pos - d1 * 0.45 + d2 * 0.15, pos + d1 * 0.45 + d2 * 0.15];
                let swept = edge.map(|p| p - d2 * 0.3);
                ctx.strike(edge, swept, force, Some(domain.caster));
                self.emit_slash_arc(pos, d1, d2, 0.7, Vec4::new(4.8, 0.25, 0.22, 0.95));
            } else if !solids.is_empty() {
                let (id, pos) = solids[domain.next_solid % solids.len()];
                domain.next_solid += 1;
                let toughness = ctx.objects.get(id).and_then(|o| o.destructible).map_or(0.0, |d| d.toughness);
                cut_object(ctx, id, pos + d1 * 0.1, d2, if cleave { cleave_force(toughness) } else { 600.0 });
                self.emit_slash_arc(pos, d1, d2, 1.1, Vec4::new(4.4, 3.6, 3.6, 0.92));
            } else {
                let ang = self.rng.range(0.0, TAU);
                let dist = self.rng.range(1.5, RADIUS * 0.8);
                let pos = domain.center + Vec3::new(ang.cos() * dist, self.rng.range(0.4, 3.5), ang.sin() * dist);
                self.emit_slash_arc(pos, d1, d2, 0.9, Vec4::new(4.0, 0.25, 0.25, 0.88));
            }
        }
        if count > 0 && self.rng.f32() < 0.3 {
            if let Some(s) = sound {
                s.play(SoundKind::SlashCrisp, domain.center + self.rng_unit() * 6.0, 0.45);
            }
        }

        self.malevolent = Some(domain);
    }

    fn step_void_domain(&mut self, ctx: &mut Context, dt: f32) {
        let Some(mut domain) = self.void_domain.take() else { return };
        domain.life -= dt;
        if domain.life <= 0.0 {
            ctx.sun = domain.saved_sun;
            return;
        }
        const RADIUS: f32 = 26.0;

        // Paralyze every non-caster human inside Infinite Void.
        for h in 0..ctx.humans.len() {
            if h == domain.caster {
                continue;
            }
            let Some((_, chest)) = human::part(ctx, h, 2) else { continue };
            if chest.position.distance_squared(domain.center) > RADIUS * RADIUS {
                continue;
            }
            let human = &mut ctx.humans[h];
            human.walk(None);
            human.arms = [None; 2];
            human.kick = None;
            human.gaze = None;
            human.grasp = [false; 2];
            human.mind.stance = Stance::Up;
            let parts = human.parts.clone();
            for part_id in parts {
                if let Some(body) = ctx.objects.get(part_id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                    body.linear_velocity *= (-dt * 12.0).exp();
                    body.angular_velocity *= (-dt * 14.0).exp();
                    body.linear_velocity.y += 9.81 * dt * 0.92;
                }
            }
        }

        // Gently suspend floating dynamic debris.
        let debris: Vec<BodyHandle> = ctx
            .world
            .bodies()
            .filter(|&(h, b)| {
                b.is_dynamic()
                    && b.mass() < 120.0
                    && b.position.distance_squared(domain.center) <= RADIUS * RADIUS
                    && ctx.object_of(h).and_then(|id| ctx.human_of(id)).is_none()
            })
            .map(|(h, _)| h)
            .collect();
        for h in debris {
            if let Some(b) = ctx.world.body_mut(h) {
                b.linear_velocity *= (-dt * 3.0).exp();
                b.linear_velocity.y += 9.81 * dt * 0.96;
                b.angular_velocity *= (-dt * 3.0).exp();
            }
        }

        // Starfield & void ring particles.
        for _ in 0..5 {
            let ang = self.rng.range(0.0, TAU);
            let r = self.rng.range(4.0, RADIUS * 0.9);
            let y = self.rng.range(0.4, 7.5);
            let pos = domain.center + Vec3::new(ang.cos() * r, y, ang.sin() * r);
            let col = if self.rng.f32() < 0.5 {
                Vec4::new(3.8, 4.2, 5.5, 0.9)
            } else {
                Vec4::new(0.4, 1.4, 4.8, 0.85)
            };
            self.emit_particle(pos, Vec3::Y * 0.15, 0.055, 5.0, col, 0.65);
        }

        self.void_domain = Some(domain);
    }

    fn step_particles(&mut self, dt: f32) {
        self.particles.retain_mut(|p| {
            p.pos += p.vel * dt;
            p.life -= dt;
            p.life > 0.0
        });
    }

    fn emit_particle(&mut self, pos: Vec3, vel: Vec3, radius: f32, softness: f32, color: Vec4, life: f32) {
        if self.particles.len() >= 1200 {
            self.particles.swap_remove(0);
        }
        self.particles.push(PowerParticle { pos, vel, radius, softness, color, life, max_life: life });
    }

    fn emit_slash_arc(&mut self, center: Vec3, span: Vec3, normal: Vec3, half_width: f32, color: Vec4) {
        let forward = normal.cross(span).normalize_or(Vec3::Z);
        for i in 0..5 {
            let u = i as f32 / 4.0 * 2.0 - 1.0;
            let curve = (1.0 - u * u) * half_width * 0.22;
            let pos = center + span * (u * half_width) + forward * curve;
            self.emit_particle(pos, forward * 2.5 + span * (u * 1.5), 0.04 + (1.0 - u.abs()) * 0.03, 3.8, color, 0.16);
        }
    }

    fn emit_vortex_burst(&mut self, center: Vec3, radius: f32, color: Vec4, softness: f32, count: usize) {
        for _ in 0..count {
            let dir = self.rng_unit();
            let tang = dir.cross(Vec3::Y).normalize_or(dir.any_orthonormal_vector());
            self.emit_particle(center + dir * radius * 0.45, tang * 4.5 - dir * 1.5, radius * 0.35, softness, color, 0.18);
        }
    }

    fn rng_unit(&mut self) -> Vec3 {
        self.rng.unit_vector()
    }
}

/// How wide the line a cut leaves is, in meters. A guess: enough to see between two flat faces, less than a mortar joint.
const KERF: f32 = 0.006;

/// A plane that only grazes an object, by no more than this (m), is moved into it a millimetre at a time, at most `GRAZE_STEPS` of
/// them (see `slice_clean`).
const GRAZE: f32 = 0.03;
const GRAZE_STEPS: usize = 30;

/// The least either side of a cut may be, in meters: a plane along a face is not a cut.
const MIN_THICKNESS: f32 = 0.001;

/// How hard a Cleave hits what's `toughness` (N·s) tough: always more than it takes, and never less than a sword blow.
fn cleave_force(toughness: f32) -> f32 {
    (toughness * 4.0).max(260.0)
}

/// The part of a building `caster` is standing on.
pub(crate) fn stands_on(ctx: &Context, caster: usize) -> Option<ObjectId> {
    let hips = ctx.humans.get(caster)?.parts.first().and_then(|&part| ctx.objects.get(part)?.body)?;
    let from = ctx.world.body(hips)?.position;
    let under = ctx.world.raycast_filtered(from, Vec3::NEG_Y, 1.6, |_, body| !body.is_dynamic())?;
    ctx.object_of(under.body).filter(|&id| ctx.objects.get(id).is_some_and(|o| o.built.is_some()))
}

/// What `caster` has in their hands, which their own techniques leave alone.
pub(crate) fn held_bodies(ctx: &Context, caster: usize) -> Vec<BodyHandle> {
    ctx.items
        .iter()
        .filter(|i| i.holder(ctx) == Some(caster))
        .flat_map(|i| [Some(i.object), i.end])
        .flatten()
        .filter_map(|id| ctx.objects.get(id)?.body)
        .collect()
}

pub(crate) fn is_own(ctx: &Context, body: BodyHandle, caster: usize, held: &[BodyHandle]) -> bool {
    held.contains(&body) || ctx.object_of(body).and_then(|id| ctx.human_of(id)) == Some(caster)
}

fn is_item(ctx: &Context, id: ObjectId) -> bool {
    ctx.items.iter().any(|i| i.object == id || i.end == Some(id))
}

/// `Context::slice_object` (`slice_chip` for `chips`) through `point`, and when the plane only grazes the object, because a corner of it is
/// a hair across the plane and too small a piece to cut off, with the plane moved into the object, a millimetre
/// at a time, until the corner is a piece that can be cut, and then thrown away as dust. Without that the corner
/// is left poking through the cut, and catches on the other side as the two slide apart.
fn slice_clean(ctx: &mut Context, id: ObjectId, point: Vec3, normal: Vec3, chips: bool) -> Option<Vec<ObjectId>> {
    let slice = |ctx: &mut Context, point: Vec3| if chips { ctx.slice_chip(id, point, normal) } else { ctx.slice_object(id, point, normal) };
    if let Some(pieces) = slice(ctx, point) {
        return Some(pieces);
    }
    let body = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b))?;
    let Shape::Hull(hull) = &body.shape else { return None };
    let apart = normal.normalize_or_zero();
    let (lo, hi) = hull.vertices.iter().map(|&v| apart.dot(body.to_world(v))).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
    let at = apart.dot(point);
    // the side the plane is a hair from, and the way to move it to leave that side
    let (near, inward) = if at - lo < hi - at { (at - lo, 1.0) } else { (hi - at, -1.0) };
    if near < 0.0 || near > GRAZE {
        return None;
    }
    for step in 1..=GRAZE_STEPS {
        let moved = point + apart * inward * (step as f32 * 0.001);
        let Some(pieces) = slice(ctx, moved) else { continue };
        let dust = |ctx: &Context, piece: ObjectId| ctx.objects.get(piece).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_some_and(|b| (b.position - moved).dot(apart) * inward < 0.0);
        let (dust, kept): (Vec<ObjectId>, Vec<ObjectId>) = pieces.into_iter().partition(|&p| dust(ctx, p));
        for piece in dust {
            ctx.despawn(piece);
        }
        return Some(kept);
    }
    None
}

/// Cuts a breakable solid in two along the plane through `point` when `energy` (N·s) is as much as it takes to
/// break it. The halves are nudged apart so the cut shows. People, cars and held things are left to their own
/// damage. Returns whether it was cut.
fn cut_object(ctx: &mut Context, id: ObjectId, point: Vec3, normal: Vec3, energy: f32) -> bool {
    if ctx.human_of(id).is_some() || is_item(ctx, id) {
        return false;
    }
    if ctx.cars.iter().any(|c| c.parts.iter().any(|p| p.object == id)) {
        car::part_contact(&mut ctx.cars, id, energy, true);
        return ctx.damage(id, point, normal, energy);
    }
    let Some(toughness) = ctx.objects.get(id).and_then(|o| o.destructible).map(|d| d.toughness) else { return false };
    if energy < toughness {
        return false;
    }
    // the kerf is two planes, and the object is cut at whichever it goes through, by more than a hair: a corner left standing
    // inside the kerf is a tooth that catches on the other side as the two parts slide, and a plane along a face it was
    // already cut on, or a hair inside one, would only shave off a sliver that crumbles to rubble
    let apart = normal.normalize_or_zero();
    let (low, high) = (point - apart * KERF * 0.5, point + apart * KERF * 0.5);
    let clear = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_some_and(|body| {
        let Shape::Hull(hull) = &body.shape else { return false };
        let local = body.rotation.inverse() * apart;
        let (lo, hi) = hull.vertices.iter().map(|&v| local.dot(v)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        [low, high].iter().any(|&plane| {
            let offset = local.dot(body.to_local(plane));
            offset - lo > MIN_THICKNESS && hi - offset > MIN_THICKNESS
        })
    });
    if !clear {
        return false;
    }
    let body = ctx.objects.get(id).and_then(|o| o.body);
    let asleep = body.and_then(|b| ctx.world.body(b)).is_some_and(|b| b.is_sleeping());
    let bonded = (0.01..0.9999).contains(&apart.y.abs())
        && ctx.objects.get(id).is_some_and(|o| o.mortar.is_some())
        && body.and_then(|b| ctx.world.group_of(b)).and_then(|g| ctx.world.group(g)).is_some_and(|g| g.is_bonded());
    // masonry built asleep is held up by its mortar: what's near the cut that was asleep is put back to sleep after it
    let calm: Vec<BodyHandle> = match ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position).filter(|_| asleep) {
        Some(at) => ctx.world.bodies().filter(|(_, b)| b.is_sleeping() && b.position.distance(at) < 0.8).map(|(h, _)| h).collect(),
        None => Vec::new(),
    };
    // two cuts a kerf apart, and the slab between them is thrown away, so the cut shows as a line
    let side_of = |ctx: &Context, piece: ObjectId, at: Vec3| ctx.objects.get(piece).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map_or(0.0, |b| (b.position - at).dot(apart));
    let mut pieces: Vec<ObjectId> = Vec::new();
    let mut rest = Some(id);
    let mut cut = false;
    if let Some(first) = slice_clean(ctx, id, low, normal, false) {
        cut = true;
        match first.iter().copied().find(|&p| side_of(ctx, p, low) > 0.0) {
            Some(next) => {
                pieces.extend(first.into_iter().filter(|&p| p != next));
                rest = Some(next);
            }
            None => {
                pieces.extend(first);
                rest = None;
            }
        }
    }
    if let Some(rest) = rest {
        match slice_clean(ctx, rest, high, normal, true) {
            Some(second) => {
                cut = true;
                for piece in second {
                    if side_of(ctx, piece, high) < 0.0 {
                        ctx.despawn(piece);
                    } else {
                        pieces.push(piece);
                    }
                }
            }
            None => pieces.push(rest),
        }
    }
    if !cut {
        return false;
    }
    if asleep {
        let pieces = pieces.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect::<Vec<_>>();
        for body in calm.into_iter().chain(pieces) {
            if let Some(body) = ctx.world.body_mut(body) {
                body.sleep();
            }
        }
        return true;
    }
    // loose things come apart a little; what was asleep stays so, apart from what's let go (see `sever_joints`)
    for piece in pieces {
        let Some(body) = ctx.objects.get(piece).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) else { continue };
        if body.is_dynamic() {
            body.wake();
            if !bonded {
                body.linear_velocity += apart * (body.position - point).dot(apart).signum() * 1.5;
            }
        }
    }
    true
}

/// Breaks every joint, mortar or weld, that joins something on one side of the plane to something on the other, within
/// `reach` of `point` along the plane, and wakes everything touching the plane so what lost its support falls or slides.
fn sever_joints(ctx: &mut Context, point: Vec3, normal: Vec3, reach: f32) {
    let across = |body: &glengine_physics::Body| {
        let offset = (body.position - point).dot(normal);
        Some(match &body.shape {
            Shape::Hull(hull) => {
                let axis = body.rotation.inverse() * normal;
                hull.vertices.iter().map(|&v| v.dot(axis) + offset)
                    .fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)))
            }
            Shape::Sphere { radius } => (offset - radius, offset + radius),
            Shape::Plane => return None,
        })
    };
    let side = |ctx: &Context, handle: BodyHandle| {
        let (lo, hi) = across(ctx.world.body(handle)?)?;
        if lo >= -1e-4 { Some(1.0) } else if hi <= 1e-4 { Some(-1.0) } else { None }
    };
    let crossing: Vec<_> = ctx
        .world
        .joints()
        .filter(|(_, j)| j.a != j.b)
        .filter(|(_, j)| ctx.world.body(j.a).zip(ctx.world.body(j.b)).is_some_and(|(a, b)| a.position.distance(point) < reach && b.position.distance(point) < reach))
        .filter(|(_, j)| side(ctx, j.a).zip(side(ctx, j.b)).is_some_and(|(a, b)| a != b))
        .map(|(h, j)| (h, j.a, j.b))
        .collect();
    for (joint, _, _) in crossing {
        ctx.world.remove_joint(joint);
    }
    if (0.01..0.9999).contains(&normal.y.abs()) {
        let faces: Vec<_> = ctx.world.bodies().filter_map(|(h, b)| {
            ctx.objects.get(ctx.object_of(h)?)?.mortar?;
            if b.position.distance(point) >= reach {
                return None;
            }
            let (lo, hi) = across(b)?;
            if (-1e-4..0.06).contains(&lo) { Some((h, 1.0)) }
            else if hi <= 1e-4 && hi > -0.06 { Some((h, -1.0)) }
            else { None }
        }).collect();
        ctx.world.mark_cut(normal, faces);
    }
    // whatever touches the plane may have lost what held it up; awake, it stays if friction holds it and slides if not
    let touching: Vec<BodyHandle> = ctx
        .world
        .bodies()
        .filter(|(_, b)| b.is_dynamic() && b.position.distance(point) < reach)
        .filter(|(_, b)| {
            let (lo, hi) = b.aabb();
            ((lo + hi) * 0.5 - point).dot(normal).abs() <= ((hi - lo) * 0.5).dot(normal.abs()) + 0.01
        })
        .map(|(h, _)| h)
        .collect();
    for &body in &touching {
        if let Some(body) = ctx.world.body_mut(body) {
            body.wake();
        }
    }
}

/// Deletes the part of `id` inside the box of half-size `half` round `center` along `axes`: cuts it on the box's six
/// faces and removes the pieces whose middles are inside.
fn erase_box(ctx: &mut Context, id: ObjectId, center: Vec3, axes: [Vec3; 3], half: f32) {
    let mut pieces = vec![id];
    for axis in axes {
        for side in [-1.0, 1.0] {
            let face = center + axis * half * side;
            pieces = pieces.into_iter().flat_map(|piece| ctx.slice_object(piece, face, axis).unwrap_or_else(|| vec![piece])).collect();
        }
    }
    for piece in pieces {
        let inside = ctx.objects.get(piece).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_some_and(|b| {
            let rel = b.position - center;
            axes.iter().all(|a| rel.dot(*a).abs() <= half)
        });
        if inside {
            ctx.despawn(piece);
        }
    }
}

fn caster_kinematics(ctx: &Context, caster: usize, aim_origin: Vec3, aim_dir: Vec3) -> (Vec3, Vec3, Vec3, Vec3, Vec3) {
    let dir = aim_dir.normalize_or(Vec3::NEG_Z);
    let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let center = human::part(ctx, caster, 2)
        .map_or(aim_origin - Vec3::Y * 0.25, |(_, b)| b.position);
    let vel = human::part(ctx, caster, 2)
        .map_or(Vec3::ZERO, |(_, b)| b.linear_velocity);
    let (r_pos, r_vel) = human::part(ctx, caster, HANDS[1])
        .map_or((aim_origin + dir * 0.55 + right * 0.2 - Vec3::Y * 0.15, vel), |(_, b)| (b.position, b.linear_velocity));
    let l_pos = human::part(ctx, caster, HANDS[0])
        .map_or(aim_origin + dir * 0.55 - right * 0.2 - Vec3::Y * 0.15, |(_, b)| b.position);
    (center, vel, r_pos, r_vel, l_pos)
}

fn shrine_monument_mesh() -> MeshData {
    let dark_wood = Material::new(Vec3::new(0.09, 0.055, 0.045), 0.72, 0.0, Surface::Wood);
    let vermilion = Material::new(Vec3::new(0.45, 0.05, 0.04), 0.55, 0.0, Surface::Wood);
    let stone = Material::new(Vec3::new(0.18, 0.17, 0.18), 0.88, 0.0, Surface::Stone);
    let bone = Material::new(Vec3::new(0.72, 0.68, 0.6), 0.6, 0.0, Surface::Plain);

    let mut mesh = MeshData::default();
    let v = Vec3::new;
    // Stepped stone plinth.
    mesh.append(&rounded_box(v(-1.9, 0.0, -1.6), v(1.9, 0.35, 1.6), 0.04, stone));
    mesh.append(&rounded_box(v(-1.5, 0.35, -1.25), v(1.5, 0.62, 1.25), 0.03, stone));
    // Four dark timber pillars.
    for x in [-1.15, 1.15] {
        for z in [-0.9, 0.9] {
            mesh.append(&tube(v(x, 0.62, z), v(x, 3.1, z), 0.14, 0.12, 10, dark_wood));
        }
    }
    // Sanctum box & jaw/horn ornaments.
    mesh.append(&rounded_box(v(-0.75, 0.62, -0.55), v(0.75, 2.25, 0.55), 0.03, dark_wood));
    mesh.append(&rounded_box(v(-1.45, 2.85, -1.1), v(1.45, 3.12, 1.1), 0.03, vermilion));
    // Tiered curved roof & ridge beam.
    mesh.append(&rounded_box(v(-2.2, 3.1, -1.55), v(2.2, 3.34, 1.55), 0.05, dark_wood));
    mesh.append(&rounded_box(v(-1.85, 3.34, -1.1), v(1.85, 3.65, 1.1), 0.05, dark_wood));
    mesh.append(&rounded_box(v(-2.35, 3.65, -0.22), v(2.35, 3.92, 0.22), 0.04, vermilion));
    for x in [-2.15, 2.15] {
        mesh.append(&tube(v(x, 3.8, 0.0), v(x * 1.15, 4.25, 0.0), 0.08, 0.02, 8, bone));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use glengine_render::Material;

    #[test]
    fn power_move_cycle_and_hud_label_work() {
        let mut powers = Powers::new();
        assert_eq!(powers.selected, PowerMove::ShrineDismantle);
        assert_eq!(powers.selected.next(), PowerMove::ShrineCleave);
        assert_eq!(powers.selected.prev(), PowerMove::InfiniteVoid);
        assert!(powers.hud_label().unwrap().contains("Infinity: OFF"));
        powers.infinity_active = true;
        assert!(powers.hud_label().unwrap().contains("Infinity: ON"));
    }

    #[cfg(windows)]
    #[test]
    fn red_into_blue_creates_hollow_purple_and_infinity_slows_bullets() {
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
            let player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            let mut powers = Powers::new();

            // Red entering within 2.2 m of Blue triggers Hollow Purple.
            powers.blues.push(BlueOrb { pos: Vec3::new(0.0, 1.5, -5.0), vel: Vec3::ZERO, power: 1.0, life: 2.0, caster: player.human, hum_cooldown: 0.0 });
            powers.reds.push(RedOrb { pos: Vec3::new(0.0, 1.5, -4.0), vel: Vec3::NEG_Z * 20.0, power: 1.0, life: 1.0, caster: player.human });
            powers.collide_red_into_blue(ctx, None);
            assert!(powers.blues.is_empty() && powers.reds.is_empty());
            assert_eq!(powers.purples.len(), 1);

            // Infinity asymptotically halts an incoming bullet.
            ctx.pull_trigger_from(&crate::ballistics::GUNS[1], Vec3::new(0.0, 1.2, -1.8), Vec3::Z, Vec3::ZERO, None);
            let start_speed = ctx.bullets[0].velocity.length();
            powers.infinity_active = true;
            for _ in 0..30 {
                powers.step_infinity(ctx, player.human, Vec3::new(0.0, 1.2, 0.0), Vec3::ZERO, 1.0 / 60.0);
                ctx.step_physics(1.0 / 60.0);
            }
            assert!(ctx.humans[player.human].injuries.is_empty(), "bullet should not reach player through Infinity");
            let stopped = !powers.frozen_bullets.is_empty()
                || ctx.bullets.first().is_some_and(|b| b.velocity.length() < start_speed * 0.1);
            assert!(stopped, "expected bullet to be halted/frozen by Infinity");
        });
    }

    /// What the tests below are done on: flat ground, and someone standing on it facing -Z.
    #[cfg(windows)]
    fn on_ground(ctx: &mut Context) -> Player {
        use glengine_physics::Body;
        ctx.clear();
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(40.0, 0.5, 40.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
        let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
        for _ in 0..10 {
            player.update(ctx, crate::player::Intent::default(), 1.0 / 60.0);
            ctx.step_physics(1.0 / 60.0);
        }
        player
    }

    /// Frames of the left button held from `from` to `to`, with the mouse moving `swipe` each one.
    #[cfg(windows)]
    fn hold(from: usize, to: usize, swipe: Vec2) -> impl Fn(usize) -> PowerInput {
        move |k| PowerInput {
            lmb_pressed: k == from,
            lmb_down: (from..to).contains(&k),
            lmb_released: k == to,
            mouse_delta: if (from..to).contains(&k) { swipe } else { Vec2::ZERO },
            ..Default::default()
        }
    }

    #[cfg(windows)]
    fn run(ctx: &mut Context, player: &mut Player, powers: &mut Powers, frames: usize, input: impl Fn(usize) -> PowerInput) {
        let dt = 1.0 / 60.0;
        for k in 0..frames {
            player.update(ctx, crate::player::Intent::default(), dt);
            let (eye, aim) = (ctx.camera.position, player.look());
            powers.update_with(ctx, player.human, (eye, aim), input(k), None, dt);
            ctx.step_physics(dt);
            ctx.time += dt;
        }
    }

    /// A concrete pillar 1.8 m high standing with its middle at `at`, `toughness` N·s tough. Free to fall when `loose`:
    /// the halves of anything fixed crumble to rubble when it's cut, as everything fixed does when it breaks.
    #[cfg(windows)]
    fn block(ctx: &mut Context, at: Vec3, toughness: f32, loose: bool) {
        use glengine_physics::Body;
        let stuff = crate::context::Destructible { toughness, ..crate::context::Destructible::concrete() };
        let shape = Shape::cuboid(Vec3::new(0.4, 0.9, 0.4));
        let body = if loose { Body::new_dynamic(shape, 2400.0) } else { Body::new_static(shape) };
        ctx.spawn_destructible(body.with_position(at), Material::CONCRETE, stuff);
    }

    /// How many separate solids (not people, not the ground) have their middle within `reach` of `at`.
    #[cfg(windows)]
    fn solids_near(ctx: &Context, at: Vec3, reach: f32) -> usize {
        ctx.world
            .bodies()
            .filter(|&(h, b)| !matches!(b.shape, Shape::Plane) && b.position.distance(at) <= reach && ctx.object_of(h).is_some_and(|id| ctx.human_of(id).is_none()))
            .count()
    }

    #[cfg(windows)]
    fn volume_near(ctx: &Context, at: Vec3, reach: f32) -> f32 {
        ctx.world
            .bodies()
            .filter(|&(_, b)| b.position.distance(at) <= reach)
            .filter_map(|(_, b)| if let Shape::Hull(h) = &b.shape { Some(h.volume()) } else { None })
            .sum()
    }

    #[cfg(windows)]
    #[test]
    fn dismantle_cuts_a_block_in_two_and_a_person_behind_it_is_not_spared() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::ShrineDismantle);
            let at = Vec3::new(0.0, 0.9, -5.0);
            block(ctx, at, 200.0, true);
            let victim = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, -9.0), 0.0, 1.75, 75.0);
            assert_eq!(solids_near(ctx, at, 1.0), 1);
            // charged for a third of a second, the mouse dragged sideways so the blade is flat
            run(ctx, &mut player, &mut powers, 90, hold(0, 20, Vec2::new(12.0, 0.0)));
            let pieces = solids_near(ctx, at, 1.0);
            assert!(pieces >= 2, "the block should be in pieces, found {pieces}");
            assert!(!ctx.humans[victim].injuries.is_empty(), "the slash should have gone on through the person behind");
            // a block too tough for the charge is only dented, not cut
            let hard = Vec3::new(0.0, 0.9, -9.0);
            block(ctx, hard, 50_000.0, true);
            run(ctx, &mut player, &mut powers, 90, hold(0, 20, Vec2::new(12.0, 0.0)));
            assert_eq!(solids_near(ctx, hard, 1.0), 1, "50 000 N·s of toughness should stop a 575 N·s blade");
        });
    }

    #[cfg(windows)]
    #[test]
    fn cleave_cuts_whatever_it_touches_however_tough() {
        crate::context::tests::with_test_context(|ctx| {
            on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::ShrineCleave);
            let click = |k: usize| PowerInput { lmb_pressed: k == 0, ..Default::default() };
            for (i, toughness) in [45.0, 400.0, 30_000.0].into_iter().enumerate() {
                let at = Vec3::new(0.0, 0.9, -2.5) + Vec3::X * 10.0 * i as f32;
                block(ctx, at, toughness, true);
                // stood beside it, looking straight at it
                let mut player = Player::spawn(ctx, at.with_y(0.0) + Vec3::Z * 2.5, 0.0);
                run(ctx, &mut player, &mut powers, 6, |_| PowerInput::default());
                run(ctx, &mut player, &mut powers, 30, click);
                assert!(solids_near(ctx, at, 1.0) >= 2, "a block of {toughness} N·s should be cut in two");
            }
            let victim = crate::human::spawn_human(ctx, Vec3::new(40.0, 0.0, -1.2), 0.0, 1.75, 75.0);
            let mut player = Player::spawn(ctx, Vec3::new(40.0, 0.0, 0.0), 0.0);
            run(ctx, &mut player, &mut powers, 6, |_| PowerInput::default());
            run(ctx, &mut player, &mut powers, 30, click);
            assert!(!ctx.humans[victim].injuries.is_empty(), "a person it touches should be cut");
        });
    }

    #[cfg(windows)]
    #[test]
    fn world_slash_cuts_what_lies_in_its_sheet_and_nothing_else() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::ShrineWorldSlash);
            let (near, far, aside, above) = (Vec3::new(0.0, 0.9, -8.0), Vec3::new(1.5, 0.9, -30.0), Vec3::new(9.0, 0.9, -12.0), Vec3::new(0.0, 4.0, -15.0));
            for at in [near, far, aside, above] {
                block(ctx, at, 3000.0, at != above);
            }
            let victim = crate::human::spawn_human(ctx, Vec3::new(-2.0, 0.0, -20.0), 0.0, 1.75, 75.0);
            // charged for over 0.9 s with the mouse dragged sideways: a flat sheet at the height of the eyes
            run(ctx, &mut player, &mut powers, 140, hold(0, 60, Vec2::new(12.0, 0.0)));
            assert!(solids_near(ctx, near, 1.0) >= 2, "the block 8 m off should be cut");
            assert!(solids_near(ctx, far, 1.0) >= 2, "the block 30 m off should be cut");
            assert_eq!(solids_near(ctx, aside, 1.0), 1, "the block 9 m to the side is outside the 12 m sheet");
            assert_eq!(solids_near(ctx, above, 1.0), 1, "the block above the sheet is not in its plane");
            let cut = ctx.humans[victim].injuries.len();
            assert!(cut > 0, "the person at 20 m should be cut: {cut} injuries");
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_shrine_cuts_everything_in_range_over_time() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::MalevolentShrine);
            let at = Vec3::new(5.0, 0.9, -6.0);
            block(ctx, at, 500.0, true);
            // a wooden crate and a brick wall, 10 m and 12 m off
            let wooden = Vec3::new(-8.0, 0.4, -6.0);
            ctx.spawn_destructible(glengine_physics::Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 400.0).with_position(wooden), Material::WOOD, crate::context::Destructible::wood());
            let wall = Vec3::new(8.0, 1.2, -8.0);
            let bricks = crate::structures::brick_wall(ctx, wall.with_y(0.0), 1.35, 2.4, 0.0, crate::structures::Mortar::CEMENT).len();
            let victim = crate::human::spawn_human(ctx, Vec3::new(-4.0, 0.0, -6.0), 0.0, 1.75, 75.0);
            let far = crate::human::spawn_human(ctx, Vec3::new(60.0, 0.0, 0.0), 0.0, 1.75, 75.0);
            let sun = ctx.sun;
            run(ctx, &mut player, &mut powers, 420, |k| PowerInput { lmb_pressed: k == 0, ..Default::default() });
            assert!(solids_near(ctx, at, 1.0) >= 2, "the block in range should have been cut");
            assert!(solids_near(ctx, wooden, 1.0) >= 2, "the crate in range should have been cut");
            let after = wall_bodies(ctx, wall).len();
            assert!(after > bricks + 5, "bricks of the wall in range should have been cut: {bricks} bricks, {after} bodies");
            assert!(!ctx.humans[victim].injuries.is_empty(), "the person in range should have been cut");
            assert!(ctx.humans[far].injuries.is_empty(), "the person 60 m off is outside the shrine");
            assert!(ctx.humans[player.human].injuries.is_empty(), "the one who made it is not cut");
            assert!(ctx.sun.intensity < sun.intensity);
        });
    }

    #[cfg(windows)]
    fn thrown_at_the_user(ctx: &mut Context, infinity: bool) -> (f32, f32) {
        use glengine_physics::Body;
        let mut player = on_ground(ctx);
        let mut powers = Powers::new();
        powers.infinity_active = infinity;
        let chest = crate::human::part(ctx, player.human, 2).unwrap().1.position;
        // four kilos of iron at 20 m/s, a little high so gravity brings it down onto the chest
        let ball = Body::new_dynamic(Shape::sphere(0.05), 7800.0).with_position(chest + Vec3::new(0.0, 0.3, -6.0)).with_velocity(Vec3::new(0.0, 1.0, 20.0));
        let id = ctx.spawn(ball, Material::STEEL);
        let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
        let mut closest = f32::MAX;
        for _ in 0..180 {
            run(ctx, &mut player, &mut powers, 1, |_| PowerInput::default());
            let center = crate::human::part(ctx, player.human, 2).unwrap().1.position;
            closest = closest.min(ctx.world.body(handle).unwrap().position.distance(center));
        }
        (closest, ctx.world.body(handle).unwrap().linear_velocity.length())
    }

    #[cfg(windows)]
    #[test]
    fn infinity_stops_a_thrown_ball_short_of_the_user() {
        crate::context::tests::with_test_context(|ctx| {
            let (without, _) = thrown_at_the_user(ctx, false);
            let (with, speed) = thrown_at_the_user(ctx, true);
            assert!(without < 0.35, "with nothing in the way the ball should reach them: closest {without:.2} m");
            assert!(with > 0.45, "Infinity should keep it out of its 0.45 m: closest {with:.2} m");
            assert!(speed < 3.0, "and it should have all but stopped: {speed:.1} m/s");
        });
    }

    #[cfg(windows)]
    #[test]
    fn blue_pulls_a_crate_and_a_person_towards_it() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::LimitlessBlue);
            let crate_start = Vec3::new(3.0, 0.4, -9.0);
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 500.0).with_position(crate_start), Material::WOOD);
            let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
            let victim = crate::human::spawn_human(ctx, Vec3::new(-3.0, 0.0, -9.0), 0.0, 1.75, 75.0);
            let start = crate::human::part(ctx, victim, 0).unwrap().1.position;
            run(ctx, &mut player, &mut powers, 120, hold(0, 40, Vec2::ZERO));
            let crate_now = ctx.world.body(handle).unwrap().position;
            let person_now = crate::human::part(ctx, victim, 0).unwrap().1.position;
            assert!(crate_now.x < crate_start.x - 1.0, "the crate should be drawn towards the orb: x {:.2} from {:.2}", crate_now.x, crate_start.x);
            assert!(person_now.x > start.x + 0.5, "the person should be drawn towards it too: x {:.2} from {:.2}", person_now.x, start.x);
        });
    }

    #[cfg(windows)]
    #[test]
    fn red_throws_what_it_hits_away() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::LimitlessRed);
            // a plain iron pillar, so only the push moves it
            let on_line = Vec3::new(0.0, 0.9, -8.0);
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::new(0.3, 0.9, 0.3)), 800.0).with_position(on_line), Material::STEEL);
            let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
            let bystander = crate::human::spawn_human(ctx, Vec3::new(2.5, 0.0, -9.0), 0.0, 1.75, 75.0);
            let before = crate::human::part(ctx, bystander, 0).unwrap().1.position;
            run(ctx, &mut player, &mut powers, 90, hold(0, 50, Vec2::ZERO));
            let after = ctx.world.body(handle).unwrap().position;
            assert!(after.z < on_line.z - 2.0, "the pillar should be shoved on away from the user: z {:.2} from {:.2}", after.z, on_line.z);
            let moved = crate::human::part(ctx, bystander, 0).unwrap().1.position.distance(before);
            assert!(moved > 0.5 || !ctx.humans[bystander].injuries.is_empty(), "the person beside it should be hit by the blast: moved {moved:.2} m");
        });
    }

    #[cfg(windows)]
    #[test]
    fn purple_erases_a_tunnel_through_a_wall_and_whoever_is_behind_it() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            let wall = Vec3::new(0.0, 1.5, -8.0);
            let stuff = crate::context::Destructible::concrete();
            ctx.spawn_destructible(Body::new_dynamic(Shape::cuboid(Vec3::new(3.0, 1.5, 0.25)), 2400.0).with_position(wall), Material::CONCRETE, stuff);
            let victim = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, -14.0), 0.0, 1.75, 75.0);
            let whole = volume_near(ctx, wall, 5.0);
            powers.spawn_purple(ctx, Vec3::new(0.0, 1.6, -3.0), Vec3::NEG_Z * 28.0, player.human, None);
            run(ctx, &mut player, &mut powers, 90, |_| PowerInput::default());
            let left = volume_near(ctx, wall, 5.0);
            // the purple is 1.8 m across, so about 3.6 x 3.6 x 0.5 m of the 6 x 3 x 0.5 m wall goes
            assert!(left < whole * 0.7, "a hole should be gone: {left:.2} m3 of {whole:.2}");
            assert!(left > whole * 0.2, "and the rest of the wall left standing: {left:.2} m3 of {whole:.2}");
            assert!(!ctx.humans[victim].injuries.is_empty(), "the person behind the wall should be cut");
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_void_holds_whatever_is_thrown_in_it() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::InfiniteVoid);
            let id = ctx.spawn(Body::new_dynamic(Shape::sphere(0.05), 7800.0).with_position(Vec3::new(8.0, 1.5, 0.0)).with_velocity(Vec3::new(0.0, 0.0, -20.0)), Material::STEEL);
            let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
            run(ctx, &mut player, &mut powers, 60, |k| PowerInput { lmb_pressed: k == 0, ..Default::default() });
            let speed = ctx.world.body(handle).unwrap().linear_velocity.length();
            assert!(speed < 1.0, "it should be all but still: {speed:.2} m/s");
        });
    }

    /// A 4 m by 2.4 m mortared brick wall in front of the user, and everything of it that isn't the footing.
    #[cfg(windows)]
    fn small_wall(ctx: &mut Context, length: f32) -> Vec<BodyHandle> {
        let ids = crate::structures::brick_wall(ctx, Vec3::new(0.0, 0.0, -6.0), length, 2.4, 0.0, crate::structures::Mortar::CEMENT);
        ids.into_iter().filter_map(|id| ctx.objects.get(id)?.body).collect()
    }

    /// Cuts the wall with a World-Cutting Slash through (0, `height`, 0) swung along `swing`, and lets it settle for `seconds`.
    #[cfg(windows)]
    fn cut_wall(ctx: &mut Context, player: &mut Player, height: f32, swing: Vec3, seconds: f32) {
        let mut powers = Powers::new();
        powers.fire_world_slash(ctx, player.human, Vec3::new(0.0, height, 0.0), Vec3::NEG_Z, swing, None);
        run(ctx, player, &mut powers, (seconds * 60.0) as usize, |_| PowerInput::default());
    }

    #[cfg(windows)]
    fn wall_bodies(ctx: &Context, wall: Vec3) -> Vec<BodyHandle> {
        ctx.world.bodies().filter(|&(_, b)| !matches!(b.shape, Shape::Plane) && b.position.distance(wall) < 4.0).map(|(h, _)| h).collect()
    }

    #[cfg(windows)]
    #[test]
    fn a_horizontal_cut_splits_only_the_bricks_it_crosses() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let bricks = small_wall(ctx, 4.0);
            // through the middle of a course, at 1.2375 m (1.2 m is a mortar joint, which no brick is cut at)
            let plane = 1.2375;
            let crossed = bricks.iter().filter(|&&b| ctx.world.body(b).is_some_and(|b| { let (lo, hi) = b.aabb(); lo.y < plane && hi.y > plane })).count();
            let before: Vec<(BodyHandle, Vec3)> = bricks.iter().filter_map(|&b| Some((b, ctx.world.body(b)?.position))).collect();
            let wall = Vec3::new(0.0, 1.2, -6.0);
            let count = wall_bodies(ctx, wall).len();
            cut_wall(ctx, &mut player, plane, Vec3::X, 2.0);
            let after = wall_bodies(ctx, wall);
            assert!(crossed >= 15, "a 4 m course is about 18 bricks: {crossed}");
            assert!(after.len() >= count + crossed * 9 / 10 && after.len() <= count + 2 * crossed, "{count} bodies, {crossed} crossed, {} after", after.len());
            // the rest is as it was, held by its mortar
            let moved = before.iter().filter(|(b, at)| ctx.world.body(*b).is_some_and(|b| b.position.distance(*at) > 0.03)).count();
            assert!(moved == 0, "{moved} untouched bricks have moved");
            // the cut leaves a line you can see between: the nearest faces on the two sides are apart
            let faces: Vec<(f32, f32)> = after.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.aabb()).map(|(lo, hi)| (lo.y, hi.y)).collect();
            let above = faces.iter().filter(|f| (plane..plane + 0.01).contains(&f.0)).map(|f| f.0).fold(f32::MAX, f32::min);
            let below = faces.iter().filter(|f| (plane - 0.01..plane).contains(&f.1)).map(|f| f.1).fold(f32::MIN, f32::max);
            assert!(above - below > 0.002, "the cut should leave a gap: {below} to {above}");
            // and nothing joins the top to the bottom
            let up = |b: BodyHandle| ctx.world.body(b).filter(|b| b.position.z < -3.0).map(|b| b.position.y > plane);
            let joined = ctx.world.joints().filter(|(_, j)| up(j.a).zip(up(j.b)).is_some_and(|(a, b)| a != b)).count();
            assert_eq!(joined, 0, "joints across the cut");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_cut_along_a_mortar_joint_breaks_the_joints_and_nothing_else() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            small_wall(ctx, 4.0);
            let wall = Vec3::new(0.0, 1.2, -6.0);
            let count = wall_bodies(ctx, wall).len();
            cut_wall(ctx, &mut player, 1.2, Vec3::X, 1.0);
            assert_eq!(wall_bodies(ctx, wall).len(), count, "no brick is crossed by a plane along a joint");
            let up = |b: BodyHandle| ctx.world.body(b).filter(|b| b.position.z < -3.0).map(|b| b.position.y > 1.2);
            let joined = ctx.world.joints().filter(|(_, j)| up(j.a).zip(up(j.b)).is_some_and(|(a, b)| a != b)).count();
            assert_eq!(joined, 0, "joints across the cut");
        });
    }

    /// Cuts a 1.35 m wall along a plane rising at `degrees` through (0, 1.5) and says how many of the bricks above it ended up
    /// more than 0.3 m from where they were after `seconds`, out of how many there are that the cut did not go through. The wall is short enough that the plane comes out
    /// of its end faces, not its foot: a cut that comes out of the ground leaves the upper part standing on it.
    #[cfg(windows)]
    fn slid_after_cutting_at(ctx: &mut Context, degrees: f32, seconds: f32) -> (usize, usize) {
        let mut player = on_ground(ctx);
        let bricks = small_wall(ctx, 1.35);
        let (rise, through) = (degrees.to_radians().tan(), 1.5);
        let upper = |p: Vec3| p.y > p.x * rise + through;
        let started: Vec<(BodyHandle, Vec3)> = bricks.iter().filter_map(|&b| Some((b, ctx.world.body(b)?.position))).filter(|(_, p)| upper(*p)).collect();
        cut_wall(ctx, &mut player, through, Vec3::new(1.0, rise, 0.0).normalize(), seconds);
        // the bricks the cut went through are pieces now, and not counted
        let whole: Vec<&(BodyHandle, Vec3)> = started.iter().filter(|(b, _)| ctx.world.body(*b).is_some()).collect();
        let slid = whole.iter().filter(|(b, at)| ctx.world.body(*b).is_some_and(|b| b.position.distance(*at) > 0.3)).count();
        (slid, whole.len())
    }

    /// What the wall is just after the cut of `slid_after_cutting_at`: the pieces with a corner through the far side of the kerf
    /// as it is cut, then, a moment later, the number of rigid groups holding the pieces above the plane, the number holding those
    /// below, the pieces that are in none of them (leaving out chips), and the joints from one side to the other; and how far
    /// the top comes off the bottom, in meters, when it is pushed away at 2 m/s.
    #[cfg(windows)]
    fn halves_of_a_cut_wall(ctx: &mut Context, degrees: f32) -> ([usize; 5], f32) {
        let mut player = on_ground(ctx);
        small_wall(ctx, 1.35);
        let (rise, through) = (degrees.to_radians().tan(), 1.5);
        let (normal, centre) = (Vec3::new(rise, -1.0, 0.0).normalize(), Vec3::new(0.0, through, -6.0));
        let mut powers = Powers::new();
        powers.fire_world_slash(ctx, player.human, Vec3::new(0.0, through, 0.0), Vec3::NEG_Z, Vec3::new(1.0, rise, 0.0).normalize(), None);
        let in_wall = |ctx: &Context, h: BodyHandle| ctx.world.body(h).filter(|b| b.position.z < -3.0 && b.is_dynamic()).map(|b| (b.position - centre).dot(normal) < 0.0);
        let teeth = ctx
            .world
            .bodies()
            .filter(|(h, _)| in_wall(ctx, *h).is_some())
            .filter(|(h, b)| {
                let Shape::Hull(hull) = &b.shape else { return false };
                let across: Vec<f32> = hull.vertices.iter().map(|&v| normal.dot(b.to_world(v) - centre)).collect();
                let (lo, hi) = across.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &d| (lo.min(d), hi.max(d)));
                // through the far face of the kerf: a piece above that reaches the lower face, or below it the upper
                if in_wall(ctx, *h) == Some(true) { hi > KERF * 0.5 - 0.0005 } else { lo < -KERF * 0.5 + 0.0005 }
            })
            .count();
        run(ctx, &mut player, &mut powers, 6, |_| PowerInput::default());
        let (mut up, mut down) = (glengine_physics::HashSet::default(), glengine_physics::HashSet::default());
        let mut loose = 0;
        for (h, b) in ctx.world.bodies().filter(|(h, _)| in_wall(ctx, *h).is_some()) {
            match (ctx.world.group_of(h), in_wall(ctx, h) == Some(true)) {
                (Some(g), true) => { up.insert(g); }
                (Some(g), false) => { down.insert(g); }
                (None, _) => loose += usize::from(b.mass() > 0.3),
            }
        }
        let joined = ctx.world.joints().filter(|(_, j)| in_wall(ctx, j.a).zip(in_wall(ctx, j.b)).is_some_and(|(a, b)| a != b)).count();
        // and the top comes away from the bottom when it is pushed, which it could not if anything still held it
        let top: Vec<BodyHandle> = ctx.world.bodies().map(|(h, _)| h).filter(|&h| in_wall(ctx, h) == Some(true)).collect();
        for &h in &top {
            if let Some(b) = ctx.world.body_mut(h) {
                b.linear_velocity = -normal * 2.0;
            }
        }
        let height = |ctx: &Context| top.iter().filter_map(|&h| ctx.world.body(h)).map(|b| -normal.dot(b.position - centre)).sum::<f32>() / top.len() as f32;
        let before = height(ctx);
        let mut lift = 0.0f32;
        for _ in 0..12 {
            run(ctx, &mut player, &mut powers, 1, |_| PowerInput::default());
            lift = lift.max(height(ctx) - before);
        }
        ([up.len(), down.len(), loose, joined, teeth], lift)
    }

    #[cfg(windows)]
    #[test]
    fn a_cut_wall_comes_apart_in_two_rigid_halves_and_a_shallow_cut_leaves_the_top_standing() {
        // each in a world of its own, so the last wall's remains are not in the way of the next
        for degrees in [25.0, 35.0, 45.0, 55.0] {
            crate::context::tests::with_test_context(|ctx| {
                let ([up, down, loose, joined, teeth], lift) = halves_of_a_cut_wall(ctx, degrees);
                assert_eq!((up, down), (1, 1), "{degrees} degrees: one rigid group each side of the cut");
                assert_eq!(loose, 0, "{degrees} degrees: every piece of any size is held by one or the other");
                assert_eq!(joined, 0, "{degrees} degrees: nothing joins the top to the bottom");
                assert_eq!(teeth, 0, "{degrees} degrees: no piece reaches through the cut to the far side");
                assert!(lift > 0.1, "{degrees} degrees: pushed away from the cut, the top should come away from the bottom: {lift:.3} m");
            });
        }
        crate::context::tests::with_test_context(|ctx| {
            let (slid, of) = slid_after_cutting_at(ctx, 25.0, 3.0);
            assert!(slid * 10 <= of, "{slid} of the {of} bricks above a 25 degree cut should have stayed");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_thirty_degree_cut_stays_and_a_fifty_degree_cut_slides_to_the_ground() {
        for degrees in [30.0_f32, 50.0] {
            crate::context::tests::with_test_context(|ctx| {
                let mut player = on_ground(ctx);
                small_wall(ctx, 1.35);
                let (rise, through) = (degrees.to_radians().tan(), 1.5);
                let mut powers = Powers::new();
                powers.fire_world_slash(ctx, player.human, Vec3::Y * through, Vec3::NEG_Z,
                    Vec3::new(1.0, rise, 0.0).normalize(), None);
                let upper: Vec<_> = ctx.world.bodies().filter_map(|(h, b)| {
                    let at = b.position;
                    let stone = ctx.objects.get(ctx.object_of(h)?)?.mortar.is_some();
                    (stone && at.y > at.x * rise + through).then_some((h, at, b.mass()))
                }).collect();
                run(ctx, &mut player, &mut powers, 240, |_| PowerInput::default());
                let top: Vec<_> = upper.iter().filter_map(|&(h, at, _)| Some((ctx.world.body(h)?, at))).collect();
                let mass: f32 = top.iter().map(|(b, _)| b.mass()).sum();
                assert!(mass > 0.9 * upper.iter().map(|&(_, _, m)| m).sum::<f32>());
                if degrees < 40.0 {
                    for (b, at) in top {
                        assert!(b.position.distance(at) < 0.025, "shallow cut moved a brick from {at} to {}", b.position);
                    }
                } else {
                    let bottom = top.iter().map(|(b, _)| b.aabb().0.y).fold(f32::MAX, f32::min);
                    let x = top.iter().map(|(b, _)| b.position.x * b.mass()).sum::<f32>() / mass;
                    let speed = top.iter().map(|(b, _)| b.linear_velocity.length()).fold(0.0, f32::max);
                    assert!(bottom < 0.025 && x < -0.675 && speed < 0.2,
                        "steep cut ended {bottom:.3} m above ground, centred at x={x:.3} m, with a brick moving {speed:.3} m/s");
                }
            });
        }
    }

    #[cfg(windows)]
    #[test]
    fn dismantling_a_wall_cuts_the_bricks_in_its_way_and_does_not_flood_the_world() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = Powers::new();
            powers.select(PowerMove::ShrineDismantle);
            let wall = Vec3::new(0.0, 1.2, -6.0);
            small_wall(ctx, 4.0);
            let count = wall_bodies(ctx, wall).len();
            run(ctx, &mut player, &mut powers, 120, hold(0, 30, Vec2::new(12.0, 0.0)));
            let after = wall_bodies(ctx, wall).len();
            assert!(after > count + 5, "some bricks should be cut: {count} -> {after}");
            // a few slashes cross one course or two, so only about 20 bricks apiece can be cut
            assert!(after < count + 150, "the wall should not turn to rubble: {count} -> {after}");
        });
    }
}
