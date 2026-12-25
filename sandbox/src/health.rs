//! The health overlay: everything inside people drawn over them where it is, with what's been done to it
//! picked out, and beside it one person's vital signs, bleeding, working parts and every injury they have.

use glengine::glam::{Vec2, Vec3, Vec4};
use glengine::*;

const TEXT: f32 = 9.5;
const LINE: f32 = 14.0;
const WIDE: f32 = 372.0;
const PALE: Vec4 = Vec4::new(0.86, 0.88, 0.88, 1.0);
const DIM: Vec4 = Vec4::new(0.55, 0.58, 0.6, 1.0);
const GOOD: Vec4 = Vec4::new(0.35, 0.85, 0.5, 1.0);
const WARN: Vec4 = Vec4::new(0.98, 0.72, 0.22, 1.0);
const BAD: Vec4 = Vec4::new(1.0, 0.24, 0.18, 1.0);
const MAX_CHANNEL_SEGMENTS: usize = 256;

#[derive(Default)]
pub struct Overlay {
    pub on: bool,
    /// Whose details are up, if not whoever's being looked at.
    picked: Option<usize>,
    scroll: usize,
    tracer: bool,
}

fn mix(t: f32) -> Vec4 {
    if t > 0.5 { WARN.lerp(GOOD, (t - 0.5) * 2.0) } else { BAD.lerp(WARN, t * 2.0) }
}

fn harm_color(harm: Harm) -> Vec4 {
    match harm {
        Harm::Bruised => Vec4::new(0.62, 0.42, 0.9, 1.0),
        Harm::Concussed => Vec4::new(0.85, 0.6, 0.95, 1.0),
        Harm::Dislocated => Vec4::new(1.0, 0.85, 0.25, 1.0),
        Harm::Broken => Vec4::new(1.0, 0.55, 0.12, 1.0),
        Harm::Burned => Vec4::new(1.0, 0.4, 0.05, 1.0),
        _ => BAD,
    }
}

impl Overlay {
    pub fn show(&mut self, on: bool, second: bool) {
        self.on = on;
        self.tracer = second;
    }

    pub fn pick(&mut self, human: usize) {
        self.picked = Some(human);
        self.scroll = 0;
    }

    /// Draws it, with `me` the person the player is, if they're anyone.
    pub fn draw(&mut self, ctx: &mut Context, me: Option<usize>) {
        if ctx.input.key_pressed(KeyCode::KeyJ) || ctx.input.key_pressed(KeyCode::F2) {
            self.on ^= true;
        }
        if !self.on {
            return;
        }
        let (eye, look) = (ctx.camera.position, ctx.camera.forward());
        let middle = |ctx: &Context, h: usize| {
            let parts = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).filter_map(|b| ctx.world.body(b));
            let (at, mass) = parts.fold((Vec3::ZERO, 0.0), |(at, mass), b| (at + b.position * b.mass(), mass + b.mass()));
            (mass > 0.0).then(|| at / mass)
        };
        // whoever's nearest the middle of the view, or the player themselves with nobody there
        let seen: Vec<(usize, Vec3)> = (0..ctx.humans.len()).filter(|&h| Some(h) != me).filter_map(|h| Some((h, middle(ctx, h)?))).filter(|s| s.1.distance(eye) < 40.0 && (s.1 - eye).dot(look) > 0.0).collect();
        let facing = seen.iter().map(|&(h, at)| (h, (at - eye).normalize().dot(look))).filter(|s| s.1 > 0.86).max_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0);
        // everyone in turn, then back to whoever's in the middle of the view (M is the slashing switch)
        if ctx.input.key_pressed(KeyCode::KeyN) {
            self.picked = match (self.picked, facing) {
                (Some(p), _) => (p + 1 < ctx.humans.len()).then_some(p + 1),
                (None, Some(f)) => Some((f + 1) % ctx.humans.len()),
                (None, None) => (!ctx.humans.is_empty()).then_some(0),
            };
            self.scroll = 0;
        }
        if ctx.input.key_pressed(KeyCode::KeyY) {
            self.tracer ^= true;
        }
        self.picked = self.picked.filter(|&p| p < ctx.humans.len());
        let who = self.picked.or(facing).or(me);

        for &(h, at) in &seen {
            if Some(h) == who || at.distance(eye) < 9.0 {
                inside(ctx, h, Some(h) == who, self.tracer && Some(h) == who);
            }
            label(ctx, h, at, Some(h) == who);
        }
        if let Some(h) = who.filter(|&h| Some(h) == me) {
            inside(ctx, h, true, self.tracer);
        }
        if let Some(h) = who {
            let pages = self.sheet(ctx, h, Some(h) == me);
            if ctx.input.key_pressed(KeyCode::PageDown) || ctx.input.key_pressed(KeyCode::Period) {
                self.scroll = (self.scroll + 1).min(pages);
            }
            if ctx.input.key_pressed(KeyCode::PageUp) || ctx.input.key_pressed(KeyCode::Comma) {
                self.scroll = self.scroll.saturating_sub(1);
            }
        }
    }

    /// One person's details down the right of the screen. Returns how many more pages of injuries there are.
    fn sheet(&self, ctx: &mut Context, h: usize, me: bool) -> usize {
        let size = ctx.window().inner_size();
        let (wide, high) = (size.width as f32, size.height as f32);
        let left = wide - WIDE - 10.0;
        let human = &ctx.humans[h];
        let all = human.structures();
        let (v, pain) = (&human.vitals, human.mind.pain);
        let mut lines: Vec<(String, Vec4)> = Vec::new();
        let mut say = |text: String, color: Vec4| lines.push((text, color));

        let state = match (v.alive, v.conscious) {
            (false, _) => ("DEAD", BAD),
            (_, false) => ("UNCONSCIOUS", WARN),
            _ if human.mind.stance == Stance::Down => ("down, awake", WARN),
            _ => ("awake", GOOD),
        };
        say(format!("PERSON {}{}   {}", h + 1, if me { " (you)" } else { "" }, state.0), state.1);
        if let Some(cause) = v.failing() {
            say(format!("{}: {cause}", if v.alive { "dying of" } else { "cause" }), BAD);
        }
        let gauges = [
            ("heart", format!("{:.0} bpm", v.heart_rate(pain)), if v.heart_beating { 1.0 - ((v.heart_rate(pain) - 80.0) / 80.0).clamp(0.0, 1.0) } else { 0.0 }),
            ("pressure", format!("{:.0} mmHg", v.pressure), (v.pressure / 93.0).min(1.0)),
            ("blood", format!("{:.2} of {:.2} L, {:.0}% lost", v.blood, v.full, v.blood_lost() * 100.0), 1.0 - (v.blood_lost() / 0.5).min(1.0)),
            ("breathing", format!("{:.0} a minute, {:.0}% of a breath", v.breaths(), v.breathing * 100.0), v.breathing),
            ("oxygen", format!("{:.0}%", v.saturation * 98.0), v.saturation),
            ("brain", format!("{:.0}% oxygen, {:.0}% lost", v.brain_oxygen * 100.0, v.brain_damage * 100.0), v.brain_oxygen * (1.0 - v.brain_damage)),
            ("pain", format!("{:.0}%", pain.min(1.0) * 100.0), 1.0 - pain.min(1.0)),
        ];
        let first_gauge = lines.len();
        let mut say = |text: String, color: Vec4| lines.push((text, color));
        for (name, value, good) in &gauges {
            say(format!("{name:<10}{value}"), mix(*good));
        }
        let bleeding = v.bleeding();
        say(format!("BLEEDING  {bleeding:.1} mL/s{}", if bleeding > 0.05 { format!(", dead in {:.0} s", ((0.4 * v.full - (v.full - v.blood)) * 1000.0 / bleeding).max(0.0)) } else { String::new() }), if bleeding > 0.5 { BAD } else { DIM });
        for (from, flow) in v.leaks().into_iter().filter(|l| l.1 > 0.02).take(6) {
            say(format!("  {:>6.2}  {}", flow, from.map_or("internal".into(), |s| all[s].name.clone())), WARN);
        }
        say("BLOOD SPACES".into(), DIM);
        for (space, volume) in v.blood_spaces() {
            let color = if volume > 0.02 { BAD } else { DIM };
            say(format!("  {:<16}{:.0} mL", space.name(), volume * 1000.0), color);
        }
        say("WORKING".into(), DIM);
        let share = |x: f32| format!("{:>3.0}", x * 100.0);
        let joint = |j: usize| human.muscles[j][0].min(human.muscles[j][1]);
        say(format!("  neck {}%  back {}% {}%", share(joint(0)), share(joint(1)), share(joint(2))), mix(joint(0).min(joint(1)).min(joint(2))));
        for (name, side, k) in [("left", LEFT, 0), ("right", RIGHT, 1)] {
            let leg = [HIP, KNEE, ANKLE].map(|j| joint(side + j));
            let arm = [SHOULDER, ELBOW, WRIST].map(|j| joint(side + j));
            say(format!("  {name:<5} leg {} {} {}  {}", share(leg[0]), share(leg[1]), share(leg[2]), if human.legs[k] { "bears weight" } else { "CAN'T BEAR WEIGHT" }), mix(if human.legs[k] { leg.iter().copied().fold(1.0, f32::min) } else { 0.0 }));
            say(format!("  {name:<5} arm {} {} {}  grip {}%", share(arm[0]), share(arm[1]), share(arm[2]), share(human.grip[k])), mix(arm.iter().copied().fold(human.grip[k], f32::min)));
        }

        let off = ctx.came_off(h);
        if !off.is_empty() {
            lines.push((format!("COME OFF  {} pieces, {:.1} kg", off.len(), off.iter().map(|o| o.1).sum::<f32>()), BAD));
            lines.extend(off.iter().take(7).map(|(what, mass)| (format!("  {mass:>6.2} kg  {what}"), WARN)));
        }

        // every injury, worst first, those to the same thing together
        let mut hurts: Vec<(usize, Vec<Harm>, f32)> = Vec::new();
        for i in &human.injuries {
            match hurts.iter_mut().find(|h| h.0 == i.structure) {
                Some(h) => h.1.push(i.harm),
                None => hurts.push((i.structure, vec![i.harm], i.time)),
            }
        }
        let rank = |h: &(usize, Vec<Harm>, f32)| {
            let matters = match all[h.0].kind {
                Kind::Organ | Kind::Airway => 1.0,
                Kind::Artery => 0.9,
                Kind::Bone | Kind::Joint | Kind::Nerve => 0.7,
                Kind::Muscle | Kind::Tendon | Kind::Vein => 0.5,
                _ => 0.2,
            };
            h.1.iter().map(|&x| gravity(x)).fold(0.0, f32::max) + matters
        };
        hurts.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
        lines.push((format!("INJURIES  {} to {} parts", human.injuries.len(), hurts.len()), DIM));
        let room = (((high - 30.0) / LINE) as usize).saturating_sub(lines.len() + 2).max(3);
        let pages = hurts.len().saturating_sub(1) / room;
        let page = self.scroll.min(pages);
        for (structure, harms, time) in hurts.iter().skip(page * room).take(room) {
            let words: Vec<&str> = harms.iter().map(|h| h.describe()).collect();
            let worst = harms.iter().copied().max_by(|a, b| gravity(*a).total_cmp(&gravity(*b))).unwrap_or(Harm::Bruised);
            lines.push((format!("  {} {}  {:.0} s ago", all[*structure].name, words.join(", "), ctx.time - time), harm_color(worst)));
        }
        if hurts.is_empty() {
            lines.push(("  none".into(), GOOD));
        }
        lines.push((format!("J or F2: hide   Y: wound paths   N: next person, then whoever I look at{}", if pages > 0 { format!("   < >: page {} of {}", page + 1, pages + 1) } else { String::new() }), DIM));

        ctx.ui.rect(Vec2::new(left - 8.0, 8.0), Vec2::new(WIDE + 10.0, lines.len() as f32 * LINE + 12.0), Vec4::new(0.02, 0.03, 0.035, 0.84));
        for (i, (text, color)) in lines.iter().enumerate() {
            let y = 15.0 + i as f32 * LINE;
            if let Some((_, _, good)) = i.checked_sub(first_gauge).and_then(|g| gauges.get(g)) {
                ctx.ui.rect(Vec2::new(left, y + TEXT + 1.0), Vec2::new(WIDE - 10.0, 1.5), Vec4::new(0.2, 0.22, 0.24, 1.0));
                ctx.ui.rect(Vec2::new(left, y + TEXT + 1.0), Vec2::new((WIDE - 10.0) * good.clamp(0.0, 1.0), 1.5), mix(*good));
            }
            // nothing runs off the edge
            let fits = (WIDE / (TEXT / 7.0 * 6.0)) as usize;
            let text: String = text.chars().take(fits).collect();
            ctx.ui.text(Vec2::new(left, y), TEXT, *color, &text);
        }
        self.figure(ctx, h, Vec2::new(left - 168.0, 24.0));
        pages
    }

    /// A front view of them as they lie or stand now, with everything hurt marked on it.
    fn figure(&self, ctx: &mut Context, h: usize, at: Vec2) {
        ctx.ui.rect(at - Vec2::new(6.0, 16.0), Vec2::new(164.0, 300.0), Vec4::new(0.02, 0.03, 0.035, 0.84));
        let shown = ctx.see_inside(h);
        let (lo, hi) = shown.iter().flat_map(|part| [part.from, part.to]).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let scale = (270.0 / (hi.y - lo.y).max(0.2)).min(150.0);
        let place = |p: Vec3| at + Vec2::new(76.0 + (p.x - (lo.x + hi.x) * 0.5) * scale, 284.0 - (p.y - lo.y) * scale);
        // whole parts first, so what's hurt is never hidden
        for hurt in [false, true] {
            for part in shown.iter().filter(|p| p.harm.is_some() == hurt) {
                let color = match (part.harm, part.kind) {
                    (Some(harm), _) => harm_color(harm),
                    (None, Kind::Bone | Kind::Cartilage) => Vec4::new(0.8, 0.8, 0.74, 0.35),
                    (None, Kind::Organ) => Vec4::new(0.5, 0.65, 0.6, 0.14),
                    _ => continue,
                };
                ctx.ui.line(place(part.from), place(part.to), (part.thick * scale).max(1.2), color);
            }
        }
    }
}

/// Their insides drawn over them.
fn inside(ctx: &mut Context, h: usize, all: bool, tracer: bool) {
    let shown = ctx.see_inside(h);
    for hurt in [false, true] {
        for part in shown.iter().filter(|p| p.harm.is_some() == hurt) {
            let color = match (part.harm, part.kind) {
                (Some(harm), _) => harm_color(harm).with_w(0.9),
                (None, Kind::Bone) if all => Vec4::new(0.96, 0.96, 0.9, 0.9),
                (None, Kind::Cartilage) if all => Vec4::new(0.78, 0.9, 0.94, 0.65),
                (None, Kind::Organ) if all => Vec4::new(0.3, 0.78, 0.7, 0.78),
                (None, Kind::Artery) if all => Vec4::new(0.95, 0.16, 0.12, 0.85),
                (None, Kind::Vein) if all => Vec4::new(0.2, 0.35, 0.95, 0.7),
                (None, Kind::Nerve) if all => Vec4::new(0.95, 0.9, 0.25, 0.75),
                (None, Kind::Muscle) if all => Vec4::new(0.72, 0.2, 0.16, 0.22),
                (None, Kind::Tendon) if all => Vec4::new(0.88, 0.84, 0.75, 0.35),
                (None, Kind::Other) if all => Vec4::new(0.9, 0.68, 0.24, 0.16),
                _ => continue,
            };
            let (Some((from, near)), Some((to, _))) = (ctx.project(part.from), ctx.project(part.to)) else { continue };
            let width = (part.thick * near).max(if all { 1.5 } else { 1.0 });
            ctx.ui.line(from, to, width, color);
            // the break itself where it's split the bone, or across the middle of a crack that hasn't
            if let Some(harm) = part.harm.filter(|&harm| harm == Harm::Broken || harm == Harm::Crushed) {
                let split = shown.iter().any(|q| q.structure == part.structure && q.broken_off);
                if part.broken_off || !split {
                    let along = (to - from).normalize_or_zero();
                    let across = Vec2::new(-along.y, along.x);
                    let at = if part.broken_off { to } else { (from + to) * 0.5 };
                    let reach = if harm == Harm::Crushed { width * 3.0 } else { width * 2.0 };
                    ctx.ui.line(at - across * reach, at + across * reach, 2.0, harm_color(harm).with_w(1.0));
                }
            }
        }
    }
    if tracer {
        // where each shot that hit them flew, in the world as it was then: through people it's the channel below,
        // which moves with them
        for shot in ctx.shots.iter().filter(|shot| shot.legs.iter().any(|leg| leg.person == Some(h))) {
            let mut flown = Vec::new();
            let mut from = shot.muzzle;
            for leg in &shot.legs {
                flown.push((from, leg.entry));
                if leg.person.is_none() {
                    flown.extend(leg.exit.map(|exit| (leg.entry, exit)));
                }
                from = leg.exit.unwrap_or(leg.entry);
            }
            flown.extend(shot.rest.map(|rest| (from, rest)));
            for (a, b) in flown {
                let (Some((a, _)), Some((b, _))) = (ctx.project(a), ctx.project(b)) else { continue };
                ctx.ui.line(a, b, 1.5, Vec4::new(1.0, 0.85, 0.3, 0.75));
            }
        }
        let mut segments = 0;
        'channels: for shot in ctx.shots.iter().rev().take(32) {
            for channel in &shot.channels {
                let color = match channel.tissue {
                    glengine::render::Tissue::Artery | glengine::render::Tissue::ArterialBlood => Vec4::new(1.0, 0.12, 0.08, 0.95),
                    glengine::render::Tissue::Vein | glengine::render::Tissue::Blood => Vec4::new(0.18, 0.3, 1.0, 0.9),
                    glengine::render::Tissue::Liver | glengine::render::Tissue::Spleen | glengine::render::Tissue::Lung | glengine::render::Tissue::Kidney => Vec4::new(1.0, 0.65, 0.18, 0.95),
                    _ => Vec4::new(0.1, 0.9, 1.0, 0.85),
                };
                for pair in channel.path.windows(2) {
                    if segments == MAX_CHANNEL_SEGMENTS {
                        break 'channels;
                    }
                    segments += 1;
                    let (a, b) = (&pair[0], &pair[1]);
                    let (Some(a_at), Some(b_at)) = (ctx.on_body(channel.human, channel.segment, a.rest), ctx.on_body(channel.human, channel.segment, b.rest)) else { continue };
                    let (Some((from, near)), Some((to, _))) = (ctx.project(a_at), ctx.project(b_at)) else { continue };
                    let temporary = ((a.temporary + b.temporary) * 0.5 * near * 2.0).clamp(2.0, 24.0);
                    let permanent = ((a.permanent + b.permanent) * 0.5 * near).clamp(1.5, 14.0);
                    ctx.ui.line(from, to, temporary, Vec4::new(0.7, 0.25, 0.95, 0.16));
                    ctx.ui.line(from, to, permanent, color.with_w(0.42));
                    if matches!(channel.tissue, glengine::render::Tissue::Artery | glengine::render::Tissue::Vein | glengine::render::Tissue::Liver | glengine::render::Tissue::Spleen | glengine::render::Tissue::Lung | glengine::render::Tissue::Kidney) {
                        ctx.ui.line(from, to, 2.0, color);
                    }
                }
            }
        }
        for quad in ctx.cuts(h) {
            for k in 0..4 {
                let (Some((from, _)), Some((to, _))) = (ctx.project(quad[k]), ctx.project(quad[(k + 1) % 4])) else { continue };
                ctx.ui.line(from, to, 2.0, Vec4::new(0.75, 0.25, 0.95, 0.8));
            }
        }
    }
    if all {
        blood_spaces(ctx, h);
    }
}

fn blood_spaces(ctx: &mut Context, h: usize) {
    for (space, volume) in ctx.humans[h].vitals.blood_spaces() {
        if volume <= 0.001 {
            continue;
        }
        let (segment, center, axis, capacity) = match space {
            BloodSpace::LeftChest => (2, Vec3::new(0.07, 1.31, 0.0), Vec3::Y * 0.09, 1.5),
            BloodSpace::RightChest => (2, Vec3::new(-0.07, 1.31, 0.0), Vec3::Y * 0.09, 1.5),
            BloodSpace::Belly => (1, Vec3::new(0.0, 1.12, 0.015), Vec3::Y * 0.1, 1.0),
            BloodSpace::Pericardium => (2, Vec3::new(0.0, 1.31, 0.04), Vec3::Y * 0.045, 0.2),
            BloodSpace::Epidural | BloodSpace::Subdural => (3, Vec3::new(0.0, 1.66, 0.0), Vec3::Y * 0.045, 0.2),
            BloodSpace::LeftThigh => (4, Vec3::new(0.09, 0.52, 0.0), Vec3::Y * 0.13, 1.5),
            BloodSpace::RightThigh => (10, Vec3::new(-0.09, 0.52, 0.0), Vec3::Y * 0.13, 1.5),
        };
        let (Some(from), Some(to)) = (ctx.on_body(h, segment, center - axis), ctx.on_body(h, segment, center + axis)) else { continue };
        let (Some((from, near)), Some((to, _))) = (ctx.project(from), ctx.project(to)) else { continue };
        let width = (near * 0.12 * (volume / capacity).sqrt()).clamp(4.0, 44.0);
        ctx.ui.line(from, to, width, Vec4::new(0.82, 0.08, 0.04, 0.62));
    }
}

/// A couple of lines over someone's head.
fn label(ctx: &mut Context, h: usize, at: Vec3, chosen: bool) {
    let Some((on_screen, _)) = ctx.project(at + Vec3::Y * 1.05) else { return };
    let v = &ctx.humans[h].vitals;
    let (state, color) = match (v.alive, v.conscious) {
        (false, _) => ("dead".to_string(), BAD),
        (_, false) => (format!("out cold  {:.0} mmHg", v.pressure), WARN),
        _ => (format!("{:.0} bpm  {:.0} mmHg", v.heart_rate(ctx.humans[h].mind.pain), v.pressure), mix(v.pressure / 93.0 * v.brain_oxygen)),
    };
    let hurts = format!("{}: {state}", h + 1);
    let detail = format!("{} injuries  {:.1} mL/s", ctx.humans[h].injuries.len(), v.bleeding());
    let half = hurts.len().max(detail.len()) as f32 * 8.0 / 14.0 * 6.0;
    ctx.ui.rect(on_screen - Vec2::new(half + 4.0, 3.0), Vec2::new(half * 2.0 + 8.0, 26.0), Vec4::new(0.02, 0.03, 0.035, if chosen { 0.85 } else { 0.5 }));
    ctx.ui.text(on_screen - Vec2::new(half, 0.0), 8.0, color, &hurts);
    ctx.ui.text(on_screen + Vec2::new(-half, 12.0), 8.0, if v.bleeding() > 0.5 { BAD } else { PALE }, &detail);
}
