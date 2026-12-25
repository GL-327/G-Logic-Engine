//! `--arsenal <dir> [name]`: each new thing held in first person, then used on a person, a crate and a wall, with a
//! picture from the player's eyes and one from beside them for each, and what it did printed. Runs with its window hidden.

use crate::CLOTHES;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, BodyHandle, Shape};
use glengine::render::Material;
use glengine::*;
use std::path::PathBuf;

/// What each stage is called, and the thing it holds. They run in this order.
fn stages() -> Vec<(&'static str, ItemKind)> {
    let gadget = |name: &str| ItemKind::Gun(GADGETS.iter().find(|g| g.name == name).unwrap());
    let gun = |name: &str| ItemKind::Gun(GUNS.iter().chain(&GADGETS).find(|g| g.name == name).unwrap());
    let tool = |name: &str| ItemKind::Tool(HAND_TOOLS.iter().find(|t| t.name == name).unwrap());
    let mut list = vec![("grab beam", gadget("grab beam")), ("joiner", gadget("joiner")), ("nail gun", gun("nail gun")), ("chainsaw", gadget("chainsaw")), ("fire extinguisher", gadget("fire extinguisher")), ("rocket launcher", gadget("rocket launcher")), ("hand grenade", gadget("hand grenade")), ("petrol bomb", gadget("petrol bomb")), ("plastic explosive", gadget("plastic explosive"))];
    list.extend(FIREARMS.iter().map(|&name| (name, gun(name))));
    list.extend(HAND_WEAPONS.iter().map(|&name| (name, tool(name))));
    list.extend(CLOSE_UPS.iter().map(|&name| {
        let what = &name["look ".len()..];
        let kind = HAND_TOOLS.iter().find(|t| t.name == what).map(ItemKind::Tool).or_else(|| GUNS.iter().chain(&GADGETS).find(|g| g.name == what).map(ItemKind::Gun));
        (name, kind.unwrap())
    }));
    list.push(("panel", tool("dagger")));
    list
}

/// Each of the new hand weapons alone, side on, filling the picture.
const CLOSE_UPS: [&str; 20] = ["look petrol bomb", "look .44 revolver", "look sawn-off shotgun", "look minigun", "look crossbow", "look rocket launcher", "look hand grenade", "look plastic explosive", "look fire extinguisher", "look kitchen knife", "look bread knife", "look meat cleaver", "look machete", "look baseball bat", "look cricket bat", "look rolling pin", "look frying pan", "look garden spade", "look garden fork", "look wine bottle"];

/// The new guns, each fired at a person and then a crate.
const FIREARMS: [&str; 4] = [".44 revolver", "sawn-off shotgun", "minigun", "crossbow"];

/// The hand weapons from the shelves, each swung at a person, then a crate.
const HAND_WEAPONS: [&str; 12] = ["arming sword", "kitchen knife", "bread knife", "meat cleaver", "machete", "baseball bat", "cricket bat", "rolling pin", "frying pan", "garden spade", "garden fork", "wine bottle"];

/// Where the player stands, and what's put in front of them: a person, a crate and a brick wall.
const HERE: Vec3 = Vec3::ZERO;

struct Scene {
    player: Player,
    person: usize,
    crate_body: BodyHandle,
    /// Boards hung against a timber wall, for what's nailed.
    boards: Vec<BodyHandle>,
    /// Seconds into the stage, and which of its moments have gone.
    t: f32,
    moments: u32,
}

pub struct Arsenal {
    dir: PathBuf,
    only: Option<String>,
    at: usize,
    scene: Option<Scene>,
}

impl Arsenal {
    pub fn new(dir: PathBuf, only: Option<String>) -> Arsenal {
        Arsenal { dir, only, at: 0, scene: None }
    }

    fn build(&self, ctx: &mut Context, kind: ItemKind, name: &str, plain: bool) -> Scene {
        ctx.clear();
        ctx.lights.clear();
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
        let mut player = Player::spawn(ctx, HERE, 0.0);
        dress(ctx, player.human, &CLOTHES);
        let item = spawn_item(ctx, kind, HERE + Vec3::new(0.0, 1.2, -0.4), Quat::IDENTITY);
        player.take(ctx, item);
        // a hand weapon's work is done at its own reach: an arm's length and a bit more than the weapon's
        let reach = match kind {
            ItemKind::Tool(tool) if HAND_WEAPONS.contains(&name) => -(0.5 + 0.8 * tool.tip),
            _ => -3.4,
        };
        let person = spawn_human(ctx, HERE + Vec3::new(-0.2, 0.0, reach), 0.0, 1.75, 75.0);
        dress(ctx, person, &CLOTHES);
        let crate_body = if plain {
            // a single block that moves as one, for what's to be knocked about
            let block = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.3)), 400.0).with_position(HERE + Vec3::new(1.5, 0.3, reach + 0.2));
            let id = ctx.spawn(block, Material::new(Vec3::new(0.65, 0.5, 0.3), 0.7, 0.0, glengine::render::Surface::Wood));
            ctx.objects.get(id).and_then(|o| o.body).unwrap()
        } else {
            let boxes = crate_box(ctx, HERE + Vec3::new(1.5, 0.0, -3.2), 0.3);
            boxes.iter().find_map(|&id| ctx.objects.get(id)?.body).unwrap()
        };
        brick_wall(ctx, HERE + Vec3::new(0.0, 0.0, -7.0), 6.0, 2.0, 0.0, Mortar::CEMENT);
        let mut boards = Vec::new();
        if name == "nail gun" {
            let timber = Material::new(Vec3::new(0.62, 0.46, 0.27), 0.7, 0.0, glengine::render::Surface::Wood);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(2.0, 1.3, 0.05))).with_position(HERE + Vec3::new(0.0, 1.3, -4.6)), timber);
            for (x, y) in [(1.1, 1.5), (-1.2, 1.2)] {
                // held against the wall by a hand until the nails are in
                let mut board = Body::new_dynamic(Shape::cuboid(Vec3::new(0.3, 0.09, 0.011)), 550.0).with_position(HERE + Vec3::new(x, y, -4.539));
                board.gravity_scale = 0.0;
                let id = ctx.spawn(board, timber);
                boards.extend(ctx.objects.get(id).and_then(|o| o.body));
            }
        }
        Scene { player, person, crate_body, boards, t: 0.0, moments: 0 }
    }

    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let list = stages();
        let mut next = self.at;
        while next < list.len() && self.only.as_ref().is_some_and(|only| !list[next].0.contains(only.as_str())) {
            next += 1;
        }
        let Some(&(name, kind)) = list.get(next) else { return false };
        if self.scene.is_none() || next != self.at {
            self.at = next;
            self.scene = Some(self.build(ctx, kind, name, name != "grab beam"));
        }
        let mut scene = self.scene.take().unwrap();
        scene.t += dt;
        let done = match name {
            "grab beam" => self.beam(ctx, &mut scene, dt),
            "joiner" => self.joiner(ctx, &mut scene, dt),
            "nail gun" => self.nail_gun(ctx, &mut scene, dt),
            "chainsaw" => self.chainsaw(ctx, &mut scene, dt),
            "fire extinguisher" => self.extinguisher(ctx, &mut scene, dt),
            "rocket launcher" => self.launcher(ctx, &mut scene, dt),
            "hand grenade" => self.grenade(ctx, &mut scene, dt),
            "petrol bomb" => self.petrol_bomb(ctx, &mut scene, dt),
            "plastic explosive" => self.charge(ctx, &mut scene, dt),
            firearm if FIREARMS.contains(&firearm) => self.firearm(ctx, &mut scene, dt, firearm),
            "panel" => self.panel(ctx, &mut scene),
            look if look.starts_with("look ") => self.look(ctx, &mut scene, kind, look),
            hand if HAND_WEAPONS.contains(&hand) => self.weapon(ctx, &mut scene, dt, hand),
            _ => true,
        };
        if done {
            self.at += 1;
        } else {
            self.scene = Some(scene);
        }
        true
    }

    /// Runs once as `scene.t` passes `when`.
    fn once(scene: &mut Scene, when: f32, slot: u32) -> bool {
        if scene.t >= when && scene.moments & (1 << slot) == 0 {
            scene.moments |= 1 << slot;
            return true;
        }
        false
    }

    fn eyes(&self, ctx: &mut Context, name: &str, what: &str) {
        ctx.renderer.screenshot(self.dir.join(format!("{}_{what}_eyes.bmp", name.replace(' ', "_").replace('.', ""))));
    }

    /// From beside the player and a little behind, at what they're doing.
    fn side(&self, ctx: &mut Context, name: &str, what: &str, target: Vec3) {
        crate::look_at(ctx, HERE + Vec3::new(2.6, 1.7, 0.9), target);
        ctx.renderer.screenshot(self.dir.join(format!("{}_{what}_side.bmp", name.replace(' ', "_").replace('.', ""))));
    }

    /// Holds the crate up, then the person by the arm, throws the person at the wall.
    fn beam(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        // looking at the crate (a little to the right and low), up with it, then at the person and up with them
        let keys: [(f32, f32, f32); 8] = [(0.0, 0.0, 0.0), (1.0, -0.44, -0.38), (2.4, -0.44, -0.38), (3.0, -0.44, 0.35), (3.4, 0.06, -0.1), (4.4, 0.06, -0.1), (5.4, 0.06, 0.4), (7.6, 0.06, 0.4)];
        let k = keys.iter().rposition(|key| key.0 <= t).unwrap_or(0).min(keys.len() - 2);
        let along = ((t - keys[k].0) / (keys[k + 1].0 - keys[k].0)).clamp(0.0, 1.0);
        scene.player.yaw = keys[k].1 + (keys[k + 1].1 - keys[k].1) * along;
        scene.player.pitch = keys[k].2 + (keys[k + 1].2 - keys[k].2) * along;
        let input = ToolInput {
            primary: (1.8..3.2).contains(&t) || (4.0..7.0).contains(&t),
            primary_pressed: Self::edge(t, dt, 1.8) || Self::edge(t, dt, 4.0),
            secondary_pressed: false,
            reload_pressed: Self::edge(t, dt, 6.6),
            wheel: if (2.4..2.6).contains(&t) { -0.1 } else { 0.0 },
            flick: 0.0,
        };
        scene.player.update(ctx, Intent::default(), dt);
        scene.player.work_tool(ctx, input);
        let crate_at = ctx.world.body(scene.crate_body).map_or(Vec3::ZERO, |b| b.position);
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.position);
        if Self::once(scene, 0.8, 0) {
            self.eyes(ctx, "grab beam", "held");
        }
        if Self::once(scene, 3.0, 1) {
            self.eyes(ctx, "grab beam", "crate");
        }
        if Self::once(scene, 3.1, 2) {
            self.side(ctx, "grab beam", "crate", crate_at);
            println!("grab beam: crate {:.2} m up, {} frozen", crate_at.y, ctx.tools.frozen());
        }
        if Self::once(scene, 6.0, 3) {
            self.eyes(ctx, "grab beam", "person");
        }
        if Self::once(scene, 6.1, 4) {
            self.side(ctx, "grab beam", "person", person);
            println!("grab beam: person's hips {:.2} m up, hurt: {:?}", person.y, ctx.humans[scene.person].injury_report());
        }
        if Self::once(scene, 7.4, 5) {
            self.side(ctx, "grab beam", "thrown", Vec3::new(0.0, 1.0, -5.0));
            println!("grab beam: thrown person {:.1} m from the player, hurt: {:?}", HERE.distance(person), ctx.humans[scene.person].injury_report());
        }
        t > 7.6
    }

    /// Ropes the person to the crate, then knocks the crate away and watches who it takes with it.
    fn joiner(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let keys: [(f32, f32, f32); 5] = [(0.0, 0.0, 0.0), (0.8, 0.06, -0.1), (1.3, 0.06, -0.1), (1.5, -0.44, -0.38), (3.6, -0.44, -0.38)];
        let k = keys.iter().rposition(|key| key.0 <= t).unwrap_or(0).min(keys.len() - 2);
        let along = ((t - keys[k].0) / (keys[k + 1].0 - keys[k].0)).clamp(0.0, 1.0);
        scene.player.yaw = keys[k].1 + (keys[k + 1].1 - keys[k].1) * along;
        scene.player.pitch = keys[k].2 + (keys[k + 1].2 - keys[k].2) * along;
        let input = ToolInput { secondary_pressed: Self::edge(t, dt, 1.0) || Self::edge(t, dt, 1.8), ..Default::default() };
        scene.player.update(ctx, Intent::default(), dt);
        scene.player.work_tool(ctx, input);
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.position);
        if Self::once(scene, 0.7, 0) {
            self.eyes(ctx, "joiner", "held");
        }
        if Self::once(scene, 1.4, 1) {
            self.eyes(ctx, "joiner", "first");
        }
        if Self::once(scene, 2.2, 2) {
            self.eyes(ctx, "joiner", "rope");
            println!("joiner: {}", ctx.tools.status());
        }
        if Self::once(scene, 2.3, 3) {
            self.side(ctx, "joiner", "rope", person);
        }
        if Self::once(scene, 2.5, 4) {
            if let Some(b) = ctx.world.body_mut(scene.crate_body) {
                b.linear_velocity = Vec3::new(5.0, 1.0, -1.0);
                b.wake();
            }
        }
        if Self::once(scene, 3.2, 5) {
            self.side(ctx, "joiner", "pulled", person);
            println!("joiner: person pulled to {:.2} {:.2} {:.2}, {} still joined, hurt: {:?}", person.x, person.y, person.z, ctx.tools.links(), ctx.humans[scene.person].injury_report());
        }
        t > 3.4
    }

    /// Walks up to the person with the saw running and leans on a thigh.
    fn chainsaw(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -3.4), |b| b.position);
        let target = if t < 1.0 { HERE + Vec3::new(0.0, 1.0, -4.0) } else { Vec3::new(-0.12, 0.9, person.z + 0.05) };
        Self::look_toward(&mut scene.player, eye, target);
        let walk = if (0.8..2.6).contains(&t) { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
        scene.player.update(ctx, Intent { walk, ..Default::default() }, dt);
        scene.player.work_tool(ctx, ToolInput { primary: t > 1.2, ..Default::default() });
        if Self::once(scene, 0.7, 0) {
            self.eyes(ctx, "chainsaw", "held");
        }
        if Self::once(scene, 1.6, 1) {
            self.eyes(ctx, "chainsaw", "running");
        }
        if Self::once(scene, 2.4, 2) {
            self.eyes(ctx, "chainsaw", "cutting");
        }
        if Self::once(scene, 2.5, 3) {
            crate::look_at(ctx, HERE + Vec3::new(1.8, 1.4, -1.6), person);
            ctx.renderer.screenshot(self.dir.join("chainsaw_cutting_side.bmp"));
        }
        if Self::once(scene, 3.6, 4) {
            crate::look_at(ctx, HERE + Vec3::new(1.8, 1.4, -1.6), person);
            ctx.renderer.screenshot(self.dir.join("chainsaw_after_side.bmp"));
            println!("chainsaw: person hurt: {} injuries, kerf {:?}", ctx.humans[scene.person].injury_report().len(), ctx.tools.status());
        }
        t > 3.8
    }

    /// One thing held still far from the rest, seen from its right and from above and behind.
    fn look(&self, ctx: &mut Context, scene: &mut Scene, kind: ItemKind, name: &str) -> bool {
        let far = Vec3::new(40.0, 1.5, -40.0);
        if scene.t < 0.05 {
            let item = spawn_item(ctx, kind, far, Quat::IDENTITY);
            for id in [Some(item.object), item.end].into_iter().flatten() {
                if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                    b.kind = glengine::physics::BodyKind::Static;
                }
            }
            return false;
        }
        // how far behind the hand and ahead of it it goes
        let (back, ahead) = match kind {
            ItemKind::Tool(tool) => (tool.butt, tool.tip),
            ItemKind::Gun(gun) => (gun.length - gun.grip_to_muzzle, gun.grip_to_muzzle),
            ItemKind::CarKey(_) => return true,
        };
        let (length, middle) = (ahead + back, far + Vec3::Z * (ahead - back) * 0.5);
        let d = (length * 0.75).max(0.3);
        let label = name.replace(' ', "_").replace('.', "");
        if Self::once(scene, 0.1, 0) {
            crate::look_at(ctx, middle + Vec3::new(d, 0.02, 0.0), middle);
            ctx.renderer.screenshot(self.dir.join(format!("{label}_side.bmp")));
        }
        if Self::once(scene, 0.2, 1) {
            crate::look_at(ctx, middle + Vec3::new(d * 0.5, d * 0.7, -d * 0.55), middle);
            ctx.renderer.screenshot(self.dir.join(format!("{label}_above.bmp")));
        }
        scene.t > 0.3
    }

    /// A first picture of whatever's held, from the eyes and from the side.
    fn held(&self, ctx: &mut Context, scene: &mut Scene, name: &str, slots: u32) {
        let label = name.replace(' ', "_").replace('.', "");
        if Self::once(scene, 0.6, slots) {
            self.eyes(ctx, name, "held");
        }
        if Self::once(scene, 0.7, slots + 1) {
            crate::look_at(ctx, HERE + Vec3::new(0.95, 1.35, -0.95), HERE + Vec3::new(0.25, 1.1, -0.35));
            ctx.renderer.screenshot(self.dir.join(format!("{label}_held_side.bmp")));
        }
    }

    /// Fires at the person from where they stand and then at the crate, with a picture of each.
    fn firearm(&self, ctx: &mut Context, scene: &mut Scene, dt: f32, name: &str) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -3.4), |b| b.position);
        let crate_at = ctx.world.body(scene.crate_body).map_or(Vec3::ZERO, |b| b.position);
        let slow = name == "crossbow";
        let at_crate = t >= if slow { 6.4 } else { 3.0 };
        let target = if t < 0.9 { HERE + Vec3::new(0.0, 1.0, -4.0) } else if at_crate { crate_at + Vec3::Y * 0.2 } else { person + Vec3::Y * 0.3 };
        Self::look_toward(&mut scene.player, eye, target);
        let (first, second) = if at_crate { (if slow { 6.5 } else { 3.1 }, if slow { 99.0 } else { 3.6 }) } else { (1.2, 1.8) };
        let held_down = name == "minigun" && ((1.2..2.4).contains(&t) || (3.1..3.7).contains(&t));
        let pulled = Self::edge(t, dt, first) || Self::edge(t, dt, second);
        scene.player.update(ctx, Intent { trigger: held_down || pulled, pulled: pulled || (held_down && Self::edge(t, dt, 1.2)), aim: t > 0.9, ..Default::default() }, dt);
        self.held(ctx, scene, name, 0);
        let label = name.replace(' ', "_").replace('.', "");
        let who = scene.person;
        if Self::once(scene, 1.25, 2) {
            self.eyes(ctx, name, "firing");
        }
        if Self::once(scene, if slow { 3.0 } else { 2.5 }, 3) {
            crate::look_at(ctx, person + Vec3::new(1.4, 0.7, 1.6), person + Vec3::Y * 0.3);
            ctx.renderer.screenshot(self.dir.join(format!("{label}_person_side.bmp")));
            println!("{name}: person hit: {} injuries, rounds left {}, spin {:.2}", ctx.humans[who].injury_report().len(), scene.player.rounds, scene.player.spin);
        }
        if Self::once(scene, if slow { 7.2 } else { 4.0 }, 4) {
            self.eyes(ctx, name, "crate");
            println!("{name}: crate at {:.2} {:.2} {:.2}, {} joints in the world", crate_at.x, crate_at.y, crate_at.z, ctx.world.joints().count());
        }
        t > if slow { 7.6 } else { 4.2 }
    }

    /// Fires the rocket at the wall with a crate and a bystander behind.
    fn launcher(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        if scene.t < 0.05 {
            let block = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.3)), 300.0).with_position(HERE + Vec3::new(0.2, 0.3, 3.0));
            ctx.spawn(block, Material::new(Vec3::new(0.65, 0.5, 0.3), 0.7, 0.0, glengine::render::Surface::Wood));
            let bystander = spawn_human(ctx, HERE + Vec3::new(-1.0, 0.0, 3.5), 0.0, 1.75, 75.0);
            dress(ctx, bystander, &CLOTHES);
        }
        let eye = ctx.camera.position;
        Self::look_toward(&mut scene.player, eye, if t < 0.9 { HERE + Vec3::new(0.0, 1.0, -4.0) } else { HERE + Vec3::new(1.0, 1.2, -7.0) });
        scene.player.update(ctx, Intent { aim: t > 0.9, ..Default::default() }, dt);
        scene.player.work_tool(ctx, ToolInput { primary_pressed: Self::edge(t, dt, 1.4), ..Default::default() });
        self.held(ctx, scene, "rocket launcher", 0);
        if Self::once(scene, 1.5, 2) {
            self.eyes(ctx, "rocket launcher", "firing");
            crate::look_at(ctx, HERE + Vec3::new(2.5, 1.6, 1.5), HERE + Vec3::new(0.0, 1.2, -1.0));
        }
        if Self::once(scene, 1.6, 5) {
            ctx.renderer.screenshot(self.dir.join("rocket_launcher_blast_side.bmp"));
        }
        if Self::once(scene, 2.2, 3) {
            crate::look_at(ctx, HERE + Vec3::new(3.0, 1.8, -2.0), HERE + Vec3::new(0.0, 1.0, -7.0));
            ctx.renderer.screenshot(self.dir.join("rocket_launcher_wall_side.bmp"));
            println!("rocket launcher: {}", ctx.tools.status());
        }
        if Self::once(scene, 3.4, 4) {
            self.eyes(ctx, "rocket launcher", "after");
            let blocks = ctx.world.bodies().filter(|(_, b)| b.position.z > 2.0 && b.position.z < 12.0).count();
            println!("rocket launcher: {blocks} bodies behind the player, wall rubble {}", ctx.world.bodies().count());
        }
        t > 3.6
    }

    /// Pulls the pin, throws it at the person and waits for it.
    fn grenade(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -3.4), |b| b.position);
        Self::look_toward(&mut scene.player, eye, if t < 0.9 { HERE + Vec3::new(0.0, 1.0, -4.0) } else { Vec3::new(-0.2, 1.2, -3.2) });
        scene.player.update(ctx, Intent::default(), dt);
        scene.player.work_tool(ctx, ToolInput { primary: (1.1..1.6).contains(&t), primary_pressed: Self::edge(t, dt, 1.1), flick: 1.8, ..Default::default() });
        self.held(ctx, scene, "hand grenade", 0);
        if Self::once(scene, 1.3, 2) {
            self.eyes(ctx, "hand grenade", "pin_out");
            println!("hand grenade: {}", ctx.tools.status());
        }
        if Self::once(scene, 1.9, 3) {
            crate::look_at(ctx, HERE + Vec3::new(3.0, 2.0, -1.0), person);
            ctx.renderer.screenshot(self.dir.join("hand_grenade_thrown_side.bmp"));
        }
        if Self::once(scene, 5.62, 4) {
            crate::look_at(ctx, HERE + Vec3::new(3.0, 2.0, -1.0), person);
            ctx.renderer.screenshot(self.dir.join("hand_grenade_burst_side.bmp"));
        }
        if Self::once(scene, 6.6, 5) {
            crate::look_at(ctx, HERE + Vec3::new(3.0, 2.0, -1.0), person);
            ctx.renderer.screenshot(self.dir.join("hand_grenade_after_side.bmp"));
            println!("hand grenade: person hurt: {} injuries", ctx.humans[scene.person].injury_report().len());
        }
        t > 6.8
    }

    /// Lights it, throws it at the person and watches what burns.
    fn petrol_bomb(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -3.4), |b| b.position);
        Self::look_toward(&mut scene.player, eye, if t < 0.9 { HERE + Vec3::new(0.0, 1.0, -4.0) } else { Vec3::new(-0.2, 1.4, -3.4) });
        scene.player.update(ctx, Intent::default(), dt);
        scene.player.work_tool(ctx, ToolInput { primary: (1.0..1.8).contains(&t), primary_pressed: Self::edge(t, dt, 1.0), flick: 3.2, ..Default::default() });
        self.held(ctx, scene, "petrol bomb", 0);
        if Self::once(scene, 1.5, 2) {
            self.eyes(ctx, "petrol bomb", "lit");
            println!("petrol bomb: {}", ctx.tools.status());
        }
        for (k, when) in [2.1, 4.0, 6.5, 9.0, 12.0].into_iter().enumerate() {
            if Self::once(scene, when, 3 + k as u32) {
                crate::look_at(ctx, HERE + Vec3::new(2.6, 1.7, -1.2), person);
                ctx.renderer.screenshot(self.dir.join(format!("petrol_bomb_burning{k}_side.bmp")));
                let burns = ctx.humans[scene.person].injury_report().iter().filter(|r| r.contains("burned")).count();
                println!("petrol bomb at {when} s: {} pools, {} alight, {burns} burns, pain {:.1}, alive {}, {} puffs", ctx.tools.fires().0, ctx.tools.fires().1, ctx.humans[scene.person].mind.pain, ctx.humans[scene.person].vitals.alive, ctx.tools.puff_count());
            }
        }
        if Self::once(scene, 3.4, 8) {
            self.eyes(ctx, "petrol bomb", "burning");
        }
        t > 12.2
    }

    /// Sticks a charge to the crate, steps back and presses the remote.
    fn charge(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let crate_at = ctx.world.body(scene.crate_body).map_or(HERE + Vec3::new(1.5, 0.3, -3.2), |b| b.position);
        Self::look_toward(&mut scene.player, eye, if t < 0.9 { HERE + Vec3::new(0.0, 1.0, -4.0) } else { crate_at });
        let walk = if (0.9..1.5).contains(&t) { Vec2::new(0.0, 1.0) } else if (2.2..3.0).contains(&t) { Vec2::new(0.0, -1.0) } else { Vec2::ZERO };
        scene.player.update(ctx, Intent { walk, ..Default::default() }, dt);
        scene.player.work_tool(ctx, ToolInput { primary_pressed: Self::edge(t, dt, 1.9), secondary_pressed: Self::edge(t, dt, 3.4), ..Default::default() });
        self.held(ctx, scene, "plastic explosive", 0);
        if Self::once(scene, 2.1, 2) {
            self.eyes(ctx, "plastic explosive", "stuck");
            println!("plastic explosive: {}", ctx.tools.status());
        }
        if Self::once(scene, 3.45, 3) {
            crate::look_at(ctx, HERE + Vec3::new(-1.5, 1.6, 0.5), crate_at);
            ctx.renderer.screenshot(self.dir.join("plastic_explosive_burst_side.bmp"));
        }
        if Self::once(scene, 4.2, 4) {
            self.eyes(ctx, "plastic explosive", "after");
            println!("plastic explosive: crate now at {:?}", ctx.world.body(scene.crate_body).map(|b| b.position));
        }
        t > 4.4
    }

    /// Sprays the person from a few meters, then close on a crate with the cloud in the face, then shoots a second one.
    fn extinguisher(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -3.4), |b| b.position);
        Self::look_toward(&mut scene.player, eye, person + Vec3::Y * 0.2);
        let walk = if (2.6..3.2).contains(&t) { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
        scene.player.update(ctx, Intent { walk, ..Default::default() }, dt);
        scene.player.work_tool(ctx, ToolInput { primary: (0.9..4.4).contains(&t), ..Default::default() });
        if Self::once(scene, 0.6, 0) {
            self.eyes(ctx, "fire extinguisher", "held");
        }
        if Self::once(scene, 0.7, 7) {
            crate::look_at(ctx, HERE + Vec3::new(0.95, 1.35, -0.95), HERE + Vec3::new(0.25, 1.0, -0.35));
            ctx.renderer.screenshot(self.dir.join("fire_extinguisher_held_side.bmp"));
        }
        if Self::once(scene, 1.5, 1) {
            self.eyes(ctx, "fire extinguisher", "spraying");
        }
        if Self::once(scene, 2.0, 2) {
            crate::look_at(ctx, HERE + Vec3::new(2.4, 1.5, -1.0), HERE + Vec3::new(0.0, 1.0, -2.2));
            ctx.renderer.screenshot(self.dir.join("fire_extinguisher_spraying_side.bmp"));
        }
        if Self::once(scene, 3.6, 3) {
            self.eyes(ctx, "fire extinguisher", "close");
            println!("fire extinguisher: {}, {} puffs, person at {:.2} {:.2} {:.2}", ctx.tools.status(), ctx.tools.puff_count(), person.x, person.y, person.z);
        }
        if Self::once(scene, 4.6, 4) {
            // a second one on the floor, shot
            let gun = GADGETS.iter().find(|g| g.name == "fire extinguisher").unwrap();
            let can = spawn_item(ctx, ItemKind::Gun(gun), HERE + Vec3::new(2.0, 0.45, -5.0), Quat::IDENTITY);
            let _ = can;
        }
        if Self::once(scene, 4.8, 5) {
            let rifle = GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
            ctx.fire(rifle.round, HERE + Vec3::new(2.0, 0.5, -1.0), Vec3::NEG_Z, 1.0);
        }
        if Self::once(scene, 5.0, 6) {
            crate::look_at(ctx, HERE + Vec3::new(-0.6, 1.5, -2.0), HERE + Vec3::new(2.0, 0.6, -5.0));
            ctx.renderer.screenshot(self.dir.join("fire_extinguisher_shot_side.bmp"));
            println!("fire extinguisher shot: {} puffs", ctx.tools.puff_count());
        }
        t > 5.3
    }

    /// The Tab panel as it is at the window's size.
    fn panel(&self, ctx: &mut Context, scene: &mut Scene) -> bool {
        crate::panel::draw(ctx, true, false, false, None);
        if Self::once(scene, 0.5, 0) {
            ctx.renderer.screenshot(self.dir.join("panel.bmp"));
        }
        scene.t > 0.7
    }

    /// Swings at the person, once as a cut and once as a thrust, then at the crate.
    fn weapon(&self, ctx: &mut Context, scene: &mut Scene, dt: f32, name: &str) -> bool {
        let t = scene.t;
        let eye = ctx.camera.position;
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::new(-0.2, 1.0, -1.35), |b| b.position);
        let crate_at = ctx.world.body(scene.crate_body).map_or(Vec3::ZERO, |b| b.position);
        let target = match t {
            t if t < 0.9 => HERE + Vec3::new(0.0, 1.0, -4.0),
            t if t < 3.8 => person + Vec3::Y * 0.35,
            _ => crate_at + Vec3::Y * 0.1,
        };
        Self::look_toward(&mut scene.player, eye, target);
        let cut = Self::edge(t, dt, 1.2) || Self::edge(t, dt, 4.2);
        let thrust = Self::edge(t, dt, 2.5);
        let blunt = matches!(HAND_TOOLS.iter().find(|t| t.name == name), Some(tool) if !tool.sharp());
        scene.player.update(ctx, Intent { cut: cut && !blunt, thrust: thrust && !blunt, ..Default::default() }, dt);
        // the player's own stroke is slow (about 4 m/s at the weapon), and a bat in someone's hands is swung at 25: what has no
        // edge is given the speed of a hard swing, towards the head, as the hands are taken to give it
        if blunt && Self::edge(t, dt, 1.25) {
            if let Some(item) = ctx.items.first().copied() {
                for id in [Some(item.object), item.end].into_iter().flatten() {
                    if let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                        body.linear_velocity += (person + Vec3::Y * 0.5 - body.position).normalize() * 16.0;
                    }
                }
            }
        }
        let label = name.replace(' ', "_").replace('.', "");
        let who = scene.person;
        let hurt = |ctx: &Context| ctx.humans[who].injury_report().len();
        if Self::once(scene, 0.7, 0) {
            self.eyes(ctx, name, "held");
        }
        if Self::once(scene, 0.8, 10) {
            crate::look_at(ctx, HERE + Vec3::new(0.95, 1.35, -0.95), HERE + Vec3::new(0.25, 1.15, -0.35));
            ctx.renderer.screenshot(self.dir.join(format!("{label}_held_side.bmp")));
        }
        for (k, when) in [1.3, 1.4, 1.5, 1.6].into_iter().enumerate() {
            if Self::once(scene, when, 6 + k as u32) {
                crate::look_at(ctx, HERE + Vec3::new(1.7, 1.5, -0.4), person + Vec3::Y * 0.2);
                ctx.renderer.screenshot(self.dir.join(format!("{label}_swing{k}_side.bmp")));
            }
        }
        if Self::once(scene, 1.5, 1) {
            self.eyes(ctx, name, "swing");
        }
        if Self::once(scene, 2.2, 2) {
            crate::look_at(ctx, HERE + Vec3::new(1.7, 1.5, -0.4), person + Vec3::Y * 0.2);
            ctx.renderer.screenshot(self.dir.join(format!("{label}_person_side.bmp")));
            println!("{name}: after the cut {} injuries: {:?}", hurt(ctx), ctx.humans[who].injury_report().iter().take(4).collect::<Vec<_>>());
        }
        if Self::once(scene, 2.85, 3) {
            self.eyes(ctx, name, "thrust");
        }
        if Self::once(scene, 3.6, 4) {
            println!("{name}: after the thrust {} injuries", hurt(ctx));
        }
        if Self::once(scene, 4.75, 5) {
            crate::look_at(ctx, HERE + Vec3::new(0.2, 1.5, 0.3), crate_at);
            ctx.renderer.screenshot(self.dir.join(format!("{label}_crate_side.bmp")));
            println!("{name}: the crate is at {:.2} {:.2} {:.2}", crate_at.x, crate_at.y, crate_at.z);
        }
        t > 5.0
    }

    /// Sets where the player is looking so that their eyes are on `point`.
    fn look_toward(player: &mut Player, eye: Vec3, point: Vec3) {
        let way = (point - eye).normalize();
        player.yaw = (-way.x).atan2(-way.z);
        player.pitch = way.y.asin();
    }

    /// Nails a board to the timber wall, then a burst at the person's chest.
    fn nail_gun(&self, ctx: &mut Context, scene: &mut Scene, dt: f32) -> bool {
        let t = scene.t;
        let eye = HERE + Vec3::new(0.0, 1.65, 0.0);
        let board = ctx.world.body(scene.boards[0]).map_or(Vec3::ZERO, |b| b.position);
        let (target, firing) = match t {
            t if t < 1.0 => (HERE + Vec3::new(0.0, 1.0, -4.0), false),
            t if t < 3.4 => (HERE + Vec3::new(1.1, 1.5, -4.54), (1.5..2.2).contains(&t)),
            _ => (HERE + Vec3::new(-0.2, 1.3, -3.4), (3.8..4.8).contains(&t)),
        };
        Self::look_toward(&mut scene.player, eye, target);
        if t > 2.8 {
            for &board in &scene.boards {
                if let Some(b) = ctx.world.body_mut(board) {
                    b.gravity_scale = 1.0;
                    b.wake();
                }
            }
        }
        scene.player.update(ctx, Intent { trigger: firing, pulled: firing, aim: t > 1.0, ..Default::default() }, dt);
        let person = ctx.humans[scene.person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.position);
        if Self::once(scene, 0.8, 0) {
            self.eyes(ctx, "nail gun", "held");
        }
        if Self::once(scene, 1.7, 1) {
            self.eyes(ctx, "nail gun", "firing");
        }
        if Self::once(scene, 3.2, 2) {
            self.eyes(ctx, "nail gun", "board");
            let pinned = ctx.world.joints().count();
            println!("nail gun: {} nails left, {pinned} joints in the world, board at {:.2} {:.2} {:.2}", scene.player.rounds, board.x, board.y, board.z);
        }
        if Self::once(scene, 3.3, 3) {
            crate::look_at(ctx, HERE + Vec3::new(1.6, 1.8, -3.5), board);
            ctx.renderer.screenshot(self.dir.join("nail_gun_board_side.bmp"));
        }
        if Self::once(scene, 5.1, 4) {
            self.eyes(ctx, "nail gun", "person");
            println!("nail gun: person hurt: {:?}, {} nails left", ctx.humans[scene.person].injury_report(), scene.player.rounds);
        }
        if Self::once(scene, 5.2, 5) {
            crate::look_at(ctx, person + Vec3::new(0.7, 0.6, 0.9), person + Vec3::Y * 0.45);
            ctx.renderer.screenshot(self.dir.join("nail_gun_person_close.bmp"));
        }
        t > 5.4
    }

    /// True on the frame `t` passes `when`.
    fn edge(t: f32, dt: f32, when: f32) -> bool {
        t >= when && t - dt < when
    }
}
