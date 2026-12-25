//! The ground floors: fascias with names on them, big panes over low walls, ways in with their doors standing open, and behind the
//! glass a lit room with what the shop has in it (see `trades`).

use super::fascias::{self, Hand};
use super::ground::surface;
use super::outlines_data::Outline;
use super::scene::Frame;
use super::terrace::{self, within, Face, THICK};
use super::trades::{self, Trade};
use super::windows::{arc, ring, spandrels};
use super::works::{askew, paint, Facing, Sketch, Works};
use crate::shop::stuff;
use glengine::glam::Vec3;
use glengine::render::{Material, MeshData, Surface};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Panes in slim metal frames.
    Glass,
    /// Painted wood: flat columns with brackets, panels under the windows, small lights along the top.
    Timber,
    /// This many round arches in the wall, with the glass set back in them.
    Arches(usize),
    /// Open from side to side, with what's sold out in front.
    Open,
    /// A way through under the building.
    Passage,
    /// Two show windows that slope in to a door set well back.
    Splayed,
}

#[derive(Clone, Copy, Debug)]
pub struct Shop {
    /// What's written over it, and in smaller letters under that.
    pub name: &'static str,
    pub under: &'static str,
    pub wide: f32,
    pub hand: Hand,
    pub sign: u32,
    pub ink: u32,
    pub frames: u32,
    pub style: Style,
    /// Where the middle of its door is, from 0 at the left end to 1, how wide the way in is and how far back the door's set.
    pub door: f32,
    pub way: f32,
    pub back: f32,
    /// The most its room goes back, if the building does: in a wedge of one, two shops share what there is.
    pub deep: f32,
    /// How high the wall under the glass is, and what it's of.
    pub riser: (f32, Facing),
    /// The foot and the top of the fascia, over the pavement.
    pub head: [f32; 2],
    pub trade: Trade,
    /// The colours of its blind's stripes.
    pub blind: Option<(u32, u32)>,
    /// Whether it has a sign out on a bracket.
    pub hangs: bool,
}

/// What most of them are like.
pub const SHOP: Shop = Shop {
    name: "",
    under: "",
    wide: 6.0,
    hand: Hand::Sans,
    sign: 0x2a2a2c,
    ink: 0xffffff,
    frames: 0x2b2d30,
    style: Style::Glass,
    door: 0.5,
    way: 1.1,
    back: 0.5,
    deep: 10.0,
    riser: (0.35, Facing::Smooth(0x55524c)),
    head: [2.75, 3.45],
    trade: Trade::Empty,
    blind: None,
    hangs: false,
};

/// The room behind a shopfront, in its wall's space: four corners, the front two at w = 0.
pub struct Inside {
    pub frame: Frame,
    /// Its ends along the front, and how far over each has gone by the back.
    pub u: [f32; 2],
    pub lean: [f32; 2],
    pub deep: f32,
    pub floor: f32,
    pub ceiling: f32,
    /// Whether its left and right walls are the building's own with nothing against them outside.
    pub free: [bool; 2],
}

impl Inside {
    /// Its ends this far back.
    pub fn ends(&self, back: f32) -> [f32; 2] {
        [self.u[0] + self.lean[0] * back / self.deep, self.u[1] + self.lean[1] * back / self.deep]
    }

    /// Its left, back and right walls as they're seen from inside, each with how long it is.
    pub fn walls(&self) -> [(Frame, f32); 3] {
        let back = self.ends(self.deep);
        let corners = [(self.u[0], 0.0), (back[0], -self.deep), (back[1], -self.deep), (self.u[1], 0.0)];
        std::array::from_fn(|k| {
            let (a, b) = (corners[k], corners[k + 1]);
            (askew(self.frame, a, b), (b.0 - a.0).hypot(b.1 - a.1))
        })
    }

    /// Whether something would stand clear of the walls.
    pub fn takes(&self, u: [f32; 2], back: [f32; 2]) -> bool {
        back[1] <= self.deep - 0.1 && back.iter().all(|&b| { let ends = self.ends(b); u[0] >= ends[0] + 0.12 && u[1] <= ends[1] - 0.12 })
    }
}

/// How high the tops of the fascias are, which is where the wall over them starts.
pub fn over(shops: &[Shop]) -> f32 {
    shops.iter().map(|shop| shop.head[1]).fold(0.0, f32::max)
}

const PIER: f32 = 0.2;
/// How far back the glass is.
const GLASS: f32 = 0.12;

/// The shops along one side of a building.
pub fn row(works: &mut Works, frame: Frame, long: f32, face: &Face, foot: f32, outline: &Outline) {
    if face.shops.is_empty() {
        return;
    }
    let total: f32 = face.shops.iter().map(|shop| shop.wide).sum();
    let top = over(face.shops);
    let mut from = 0.0;
    for (k, shop) in face.shops.iter().enumerate() {
        let to = from + shop.wide * long / total;
        let door = from + (to - from) * shop.door;
        let middle = frame.at(door, 0.0, 0.0);
        let floor = surface(middle.x, middle.z) - frame.origin.y + 0.03;
        if shop.head[1] < top - 0.02 {
            terrace::wall(works, frame, [from, to], [shop.head[1], top], face.wall);
        }
        let mut inside = room(frame, [from, to], [k == 0, k + 1 == face.shops.len()], floor, shop.head[0] + 0.25, shop.deep, outline);
        front(works, frame, [from, to], foot, floor, shop, face.wall, &inside);
        if shop.trade == Trade::Through {
            // round the corner from its own shop, all there is behind the glass is a window to dress
            (inside.deep, inside.lean) = (0.9, [0.0; 2]);
        }
        #[cfg(test)]
        if let Some(u) = way_in(frame, [from, to], shop) {
            works.doors.push((shop.name, frame.at(u, floor, 1.2), frame.at(u, floor, -1.2 - shop.back)));
        }
        let storey = std::mem::replace(&mut works.storey, 2);
        trades::fit(works, &inside, shop);
        works.storey = storey;
        from = to;
    }
}

/// Where along a front its way in is, if it's got one: clear of the leaf that stands open against one side of it.
#[cfg(test)]
fn way_in(_: Frame, u: [f32; 2], shop: &Shop) -> Option<f32> {
    let pier = if shop.style == Style::Timber { 0.3 } else { PIER };
    let span = [u[0] + pier, u[1] - pier];
    match shop.style {
        Style::Passage | Style::Open | Style::Splayed => Some(0.5 * (u[0] + u[1])),
        Style::Arches(count) => Some(u[0] + (u[1] - u[0]) * ((count / 2) as f32 + 0.5) / count as f32 + 0.1),
        _ if shop.way < 0.3 => None,
        _ => {
            let way = shop.way.min(span[1] - span[0] - 0.1);
            Some((span[0] + (span[1] - span[0]) * shop.door).clamp(span[0] + 0.5 * way, span[1] - 0.5 * way))
        }
    }
}

/// The biggest room up to `most` deep that goes in behind a shopfront, its sides along the building's own if it's at the end of it.
fn room(frame: Frame, u: [f32; 2], ends: [bool; 2], floor: f32, ceiling: f32, most: f32, outline: &Outline) -> Inside {
    let ring: Vec<[f32; 2]> = outline.ring.iter().map(|&p| within(frame, p)).collect();
    let within_walls = |p: [f32; 2]| {
        let mut odd = false;
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
        odd
    };
    // the way the building's side goes from this end of the front
    let slope = |end: usize| {
        if !ends[end] {
            return 0.0;
        }
        let at = [u[end], 0.0];
        let Some(k) = (0..ring.len()).find(|&k| (ring[k][0] - at[0]).hypot(ring[k][1] - at[1]) < 0.3) else { return 0.0 };
        let next = ring[if end == 0 { (k + ring.len() - 1) % ring.len() } else { (k + 1) % ring.len() }];
        let (du, dw) = (next[0] - ring[k][0], next[1] - ring[k][1]);
        if dw > -2.0 || (du / dw).abs() > 0.9 { 0.0 } else { du / -dw }
    };
    // whether the building's side at this end stands clear of the next one
    let free = |end: usize| {
        let at = [u[end], 0.0];
        let corner = (0..ring.len()).find(|&k| (ring[k][0] - at[0]).hypot(ring[k][1] - at[1]) < 0.3);
        ends[end] && corner.is_some_and(|k| outline.joined >> if end == 0 { (k + ring.len() - 1) % ring.len() } else { k } & 1 == 0)
    };
    let slopes = [slope(0), slope(1)];
    let mut deep = most;
    while deep > 2.5 {
        let fits = |back: f32| [(0, 0.22), (1, -0.22)].iter().all(|&(end, by)| within_walls([u[end] + slopes[end] * back + by, -back]));
        if fits(deep + 0.3) && fits(deep * 0.66) && fits(deep * 0.33) {
            break;
        }
        deep -= 0.25;
    }
    // at the end of the building its own wall's in the way, which is thicker than what's between two shops
    let within = ends.map(|end| if end { THICK + 0.01 } else { 0.06 });
    Inside { frame, u: [u[0] + within[0], u[1] - within[1]], lean: slopes.map(|slope| slope * deep), deep, floor, ceiling, free: [free(0), free(1)] }
}

#[allow(clippy::too_many_arguments)]
fn front(works: &mut Works, frame: Frame, u: [f32; 2], foot: f32, floor: f32, shop: &Shop, wall: Facing, inside: &Inside) {
    let sign = paint(shop.sign).material();
    let ink = paint(shop.ink).material();
    let head = shop.head[0];
    let timber = shop.style == Style::Timber;
    if let Style::Arches(count) = shop.style {
        return arches(works, frame, u, foot, floor, shop, wall, count);
    }
    // the fascia, with the name on it
    let mut s = Sketch::new(frame);
    let proud = if timber { 0.12 } else { 0.07 };
    s.boxed(u, shop.head, [-GLASS, proud], sign);
    let tall = shop.head[1] - shop.head[0];
    if timber {
        s.boxed([u[0] - 0.02, u[1] + 0.02], [shop.head[1] - 0.1, shop.head[1]], [0.0, proud + 0.14], sign);
        s.boxed([u[0], u[1]], [shop.head[1] - 0.17, shop.head[1] - 0.1], [0.0, proud + 0.06], sign);
    }
    if !shop.name.is_empty() {
        // what's under the cornice, if it has one
        let tall = if timber { tall - 0.16 } else { tall };
        let (high, line) = if shop.under.is_empty() { (0.52 * tall, 0.25 * tall) } else { (0.44 * tall, 0.42 * tall) };
        let room = [u[0] + 0.25, u[1] - 0.25];
        let raised = if tall > 0.55 { 0.02 } else { 0.004 };
        fascias::centred(&mut s, shop.name, room, (head + line, proud + 0.002), high, shop.hand, ink, raised);
        if !shop.under.is_empty() {
            fascias::centred(&mut s, shop.under, room, (head + 0.14 * tall, proud + 0.002), 0.16 * tall, Hand::Sans, ink, 0.003);
        }
    }
    works.thing(frame, u, shop.head, [-GLASS - 0.1, proud], s, stuff::SIGN);
    if let Some(colours) = shop.blind {
        blind(works, frame, [u[0] + 0.15, u[1] - 0.15], head, colours);
    }
    if shop.hangs {
        hanging(works, frame, u[1] - 0.35, head + 0.1, shop);
    }
    // a pier at each end
    let pier = if timber { 0.3 } else { PIER };
    for ends in [[u[0], u[0] + pier], [u[1] - pier, u[1]]] {
        if timber {
            let wood = paint(shop.frames).material();
            let mut s = Sketch::new(frame);
            s.boxed(ends, [foot, head], [-THICK, 0.06], wood);
            s.boxed([ends[0] - 0.02, ends[1] + 0.02], [floor, floor + 0.3], [0.06, 0.09], wood);
            s.boxed([ends[0] + 0.05, ends[1] - 0.05], [floor + 0.45, head - 0.35], [0.06, 0.075], wood);
            // the bracket that carries the fascia's end
            s.boxed([ends[0] + 0.03, ends[1] - 0.03], [head - 0.22, head + 0.05], [0.06, 0.17], wood);
            s.boxed([ends[0], ends[1]], [head + 0.05, shop.head[1]], [0.06, 0.2], wood);
            works.thing(frame, ends, [foot, head], [-THICK, 0.06], s, stuff::TIMBER);
        } else {
            terrace::wall(works, frame, ends, [foot, head], wall);
        }
    }
    let span = [u[0] + pier, u[1] - pier];
    match shop.style {
        Style::Passage | Style::Open => {}
        Style::Splayed => splayed(works, frame, span, foot, floor, shop),
        _ => glazed(works, frame, span, foot, floor, shop),
    }
    // the pavement comes in as far as the door
    let slab = Facing::Smooth(if shop.style == Style::Passage { 0x8a8378 } else { 0x6f6a63 });
    works.block(frame, span, [foot, floor], [-0.45, 0.0], slab.material(), stuff::TARMAC);
    if shop.style == Style::Passage {
        passage(works, inside);
    }
}

/// One bay of a shop window: the low wall, the panes over it and the bars between them.
fn glazed(works: &mut Works, frame: Frame, span: [f32; 2], foot: f32, floor: f32, shop: &Shop) {
    let head = shop.head[0];
    let metal = Material { roughness: 0.4, ..paint(shop.frames).material() };
    let timber = shop.style == Style::Timber;
    let way = shop.way.min(span[1] - span[0] - 0.1);
    let door = (span[0] + (span[1] - span[0]) * shop.door).clamp(span[0] + 0.5 * way, span[1] - 0.5 * way);
    // no way in at all is all window
    let opening = if way < 0.3 { [span[1]; 2] } else { [door - 0.5 * way, door + 0.5 * way] };
    let sill = floor + shop.riser.0;
    let lights = if timber { head - 0.42 } else { head };
    for part in [[span[0], opening[0]], [opening[1], span[1]]] {
        let wide = part[1] - part[0];
        if wide < 0.12 {
            continue;
        }
        let mut s = Sketch::new(frame);
        let riser = if timber { paint(shop.frames).material() } else { shop.riser.1.material() };
        s.boxed(part, [foot, sill], [-GLASS - 0.12, -0.03], riser);
        s.back(part, [foot, sill], -GLASS - 0.12, riser);
        if timber {
            s.boxed([part[0], part[1]], [sill - 0.05, sill + 0.02], [-GLASS, 0.03], metal);
            let panels = (wide / 0.9).round().max(1.0) as usize;
            for k in 0..panels {
                let (a, b) = (part[0] + wide * k as f32 / panels as f32, part[0] + wide * (k + 1) as f32 / panels as f32);
                s.boxed([a + 0.08, b - 0.08], [floor + 0.12, sill - 0.12], [-0.03, -0.012], riser);
            }
        }
        let panes = (wide / if timber { 1.3 } else { 1.9 }).ceil().max(1.0) as usize;
        let bar = |s: &mut Sketch, u: [f32; 2], v: [f32; 2]| s.all_round(u, v, [-GLASS - 0.04, -GLASS + 0.04], metal);
        bar(&mut s, part, [sill, sill + 0.05]);
        bar(&mut s, part, [head - 0.06, head]);
        if timber {
            bar(&mut s, part, [lights - 0.03, lights + 0.03]);
        }
        for k in 0..=panes {
            let at = (part[0] + wide * k as f32 / panes as f32).clamp(part[0] + 0.025, part[1] - 0.025);
            bar(&mut s, [at - 0.025, at + 0.025], [sill + 0.05, head - 0.06]);
            if k < panes {
                let to = part[0] + wide * (k + 1) as f32 / panes as f32;
                let (across, up) = ([at + 0.025, to - 0.025], [sill + 0.05, if timber { lights - 0.03 } else { head - 0.06 }]);
                works.pane(frame, across, up, -GLASS);
                let storey = std::mem::replace(&mut works.storey, 2);
                trades::dress_pane(works, Frame { origin: frame.at(0.0, 0.0, -GLASS), ..frame }, across, up, shop);
                works.storey = storey;
                if timber {
                    works.pane(frame, [at + 0.025, to - 0.025], [lights + 0.03, head - 0.06], -GLASS);
                    for j in 1..5 {
                        let u = at + (to - at) * j as f32 / 5.0;
                        s.front([u - 0.01, u + 0.01], [lights, head - 0.06], -GLASS + 0.012, metal);
                    }
                }
            }
        }
        works.thing(frame, part, [foot, sill], [-GLASS - 0.12, -0.03], s, if timber { stuff::TIMBER } else { shop.riser.1.stuff() });
    }
    if way < 0.3 {
        return;
    }
    // the way in: glass back to the door on both sides, a light over it and the door standing open against one of them
    let back = -GLASS - shop.back;
    let over = floor + 2.15;
    if head - over > 0.2 {
        let mut s = Sketch::new(frame);
        s.all_round(opening, [over, over + 0.08], [back - 0.04, back + 0.04], metal);
        works.thing(frame, opening, [over, over + 0.08], [back - 0.04, back + 0.04], s, stuff::SHEET);
        works.pane(frame, opening, [over + 0.08, head], back);
    }
    if shop.back > 0.25 {
        for (at, other) in [(opening[0], -GLASS), (opening[1], back)] {
            let side = askew(frame, (at, other), (at, if other == back { -GLASS } else { back }));
            works.pane(side, [0.03, shop.back - 0.03], [floor + 0.05, head], 0.0);
        }
        let mut s = Sketch::new(frame);
        s.under(opening, head - 0.005, [back, -GLASS], paint(0xe8e6df).material());
        for at in [opening[0], opening[1]] {
            s.all_round([at - 0.03, at + 0.03], [floor, head], [back - 0.04, back + 0.04], metal);
        }
        works.thing(frame, opening, [head - 0.02, head], [back, -GLASS], s, stuff::BOARD);
    }
    let leaves = if way > 1.35 { 2 } else { 1 };
    let long = (way / leaves as f32 - 0.05).min(0.95);
    for leaf in 0..leaves {
        let hinge = if leaf == 0 { opening[0] + 0.05 } else { opening[1] - 0.05 };
        leaf_of(works, frame, (hinge, back - 0.03), long, [floor + 0.01, over], metal, leaf == 1);
    }
}

/// A glazed door standing open, straight back from its hinge.
fn leaf_of(works: &mut Works, frame: Frame, hinge: (f32, f32), long: f32, v: [f32; 2], metal: Material, right: bool) {
    let (a, b) = (hinge, (hinge.0, hinge.1 - long));
    let side = if right { askew(frame, b, a) } else { askew(frame, a, b) };
    let mut s = Sketch::new(side);
    let deep = [-0.02, 0.02];
    s.all_round([0.0, 0.09], v, deep, metal);
    s.all_round([long - 0.09, long], v, deep, metal);
    s.all_round([0.09, long - 0.09], [v[0], v[0] + 0.24], deep, metal);
    s.all_round([0.09, long - 0.09], [v[1] - 0.1, v[1]], deep, metal);
    s.all_round([if right { 0.03 } else { long - 0.07 }, if right { 0.07 } else { long - 0.03 }], [v[0] + 0.85, v[0] + 1.25], [0.02, 0.07], Material::new(Vec3::splat(0.5), 0.3, 1.0, Surface::Metal));
    works.thing(side, [0.0, long], [v[0], v[0] + 0.24], deep, s, stuff::SHEET);
    works.pane(side, [0.09, long - 0.09], [v[0] + 0.24, v[1] - 0.1], 0.0);
}

/// Two show windows sloping in to a door in the middle.
fn splayed(works: &mut Works, frame: Frame, span: [f32; 2], foot: f32, floor: f32, shop: &Shop) {
    let head = shop.head[0];
    let metal = paint(shop.frames).material();
    let middle = 0.5 * (span[0] + span[1]);
    let (half, back) = (0.5 * shop.way, -shop.back.max(1.2));
    let mouth = (0.36 * (span[1] - span[0])).max(half + 0.2);
    for (a, b) in [((span[0], -GLASS), (middle - mouth, -GLASS)), ((middle - mouth, -GLASS), (middle - half, back)), ((middle + half, back), (middle + mouth, -GLASS)), ((middle + mouth, -GLASS), (span[1], -GLASS))] {
        let side = askew(frame, a, b);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        if long < 0.1 {
            continue;
        }
        let mut s = Sketch::new(side);
        let sill = floor + shop.riser.0;
        s.all_round([0.0, long], [foot, sill], [-0.1, 0.03], shop.riser.1.material());
        for at in [0.0, long] {
            s.all_round([at - 0.03, at + 0.03], [sill, head], [-0.03, 0.03], metal);
        }
        works.thing(side, [0.0, long], [foot, sill], [-0.1, 0.03], s, shop.riser.1.stuff());
        works.pane(side, [0.03, long - 0.03], [sill, head], 0.0);
    }
    let mut s = Sketch::new(frame);
    s.under([middle - mouth, middle + mouth], head - 0.005, [back, -GLASS], paint(0xe8e6df).material());
    works.thing(frame, [middle - mouth, middle + mouth], [head - 0.02, head], [back, -GLASS], s, stuff::BOARD);
    works.block(frame, [middle - mouth, middle + mouth], [foot, floor], [back, -0.45], Facing::Smooth(0x6f6a63).material(), stuff::TARMAC);
    leaf_of(works, frame, (middle - half + 0.04, back - 0.03), 0.9, [floor + 0.01, floor + 2.15], metal, false);
}

/// Round arches in the wall with glass set back in them, the middle one the way in.
#[allow(clippy::too_many_arguments)]
fn arches(works: &mut Works, frame: Frame, u: [f32; 2], foot: f32, floor: f32, shop: &Shop, wall: Facing, count: usize) {
    let bay = (u[1] - u[0]) / count as f32;
    let radius = 0.5 * bay - 0.32;
    let crown = shop.head[1] - 0.45;
    let spring = crown - radius;
    let stone = Facing::Smooth(0xcbb993);
    let entrance = count / 2;
    for k in 0..count {
        let middle = u[0] + bay * (k as f32 + 0.5);
        let gap = [middle - radius, middle + radius];
        terrace::wall(works, frame, [middle - 0.5 * bay, gap[0]], [foot, shop.head[1]], wall);
        terrace::wall(works, frame, [gap[1], middle + 0.5 * bay], [foot, shop.head[1]], wall);
        let mut s = Sketch::new(frame);
        s.front(gap, [crown, shop.head[1]], 0.0, wall.material());
        spandrels(&mut s, gap, crown, -THICK, wall.material(), stone.material());
        ring(&mut s, middle, spring, radius, 0.22, 0.03, stone.material());
        for at in [gap[0], gap[1]] {
            s.boxed([at - 0.24, at + 0.02], [spring - 0.16, spring + 0.02], [0.0, 0.08], stone.material());
            s.side(gap[0], [foot, spring], [-THICK, 0.0], true, stone.material());
            s.side(gap[1], [foot, spring], [-THICK, 0.0], false, stone.material());
        }
        if let Some((colour, _)) = shop.blind {
            // a half round blind like the hood of a pram
            let cloth = paint(colour).material();
            let round = arc(middle, spring, radius, 10);
            for pair in round.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let out = |p: (f32, f32)| [middle + (p.0 - middle) * 0.98, spring - 0.12, 0.05 + 0.85 * (p.1 - spring) / radius];
                s.face(&[out(a), [a.0, a.1, 0.04], [b.0, b.1, 0.04], out(b)], cloth);
                s.face(&[out(b), [b.0, b.1, 0.04], [a.0, a.1, 0.04], out(a)], cloth);
            }
        }
        works.thing(frame, gap, [crown, shop.head[1]], [-THICK, 0.0], s, wall.stuff());
        let metal = paint(shop.frames).material();
        let set = -THICK + 0.05;
        if k == entrance {
            works.pane(frame, [gap[0], gap[1]], [floor + 2.2, spring], set);
            leaf_of(works, frame, (gap[0] + 0.05, set - 0.03), 0.95, [floor + 0.01, floor + 2.15], metal, false);
        } else {
            let mut s = Sketch::new(frame);
            let sill = floor + shop.riser.0;
            s.all_round(gap, [foot, sill], [set - 0.1, set + 0.1], stone.material());
            works.thing(frame, gap, [foot, sill], [set - 0.1, set + 0.1], s, stone.stuff());
            works.pane(frame, [gap[0], middle - 0.02], [sill, spring], set);
            works.pane(frame, [middle + 0.02, gap[1]], [sill, spring], set);
        }
    }
    works.block(frame, u, [foot, floor], [-0.45, 0.0], stone.material(), stuff::TARMAC);
    let mut s = Sketch::new(frame);
    let tall = 0.3;
    fascias::centred(&mut s, shop.name, u, (shop.head[1] - 0.37, 0.05), tall, shop.hand, paint(shop.ink).material(), 0.01);
    s.boxed(u, [shop.head[1] - 0.45, shop.head[1]], [0.0, 0.05], paint(shop.sign).material());
    works.thing(frame, u, [shop.head[1] - 0.45, shop.head[1]], [0.0, 0.05], s, stuff::SIGN);
}

/// Cloth over the pavement on a frame.
fn blind(works: &mut Works, frame: Frame, u: [f32; 2], v: f32, (one, other): (u32, u32)) {
    let mut s = Sketch::new(frame);
    let (cloth, pale) = (paint(one).material(), paint(other).material());
    let (out, drop) = (1.15, 0.62);
    let stripes = ((u[1] - u[0]) / 0.32) as usize;
    for k in 0..stripes {
        let (a, b) = (u[0] + (u[1] - u[0]) * k as f32 / stripes as f32, u[0] + (u[1] - u[0]) * (k + 1) as f32 / stripes as f32);
        let material = if k % 2 == 0 { cloth } else { pale };
        let (up, low) = (v + 0.02, v + 0.02 - drop);
        s.face(&[[a, low, out], [b, low, out], [b, up, 0.09], [a, up, 0.09]], material);
        s.face(&[[a, up, 0.08], [b, up, 0.08], [b, low, out - 0.01], [a, low, out - 0.01]], material);
        s.front([a, b], [low - 0.2, low], out, material);
        s.back([a, b], [low - 0.2, low], out - 0.01, material);
    }
    works.thing(frame, u, [v - 0.25, v - 0.05], [0.09, 0.6], s, stuff::CLOTH);
}

/// A sign on a bracket over the pavement, with the first word of the name on both sides.
fn hanging(works: &mut Works, frame: Frame, u: f32, v: f32, shop: &Shop) {
    let mut s = Sketch::new(frame);
    let (iron, board) = (paint(0x16171a).material(), paint(shop.sign).material());
    let v = v + 0.75;
    s.all_round([u - 0.015, u + 0.015], [v + 0.62, v + 0.66], [0.0, 0.85], iron);
    s.all_round([u - 0.025, u + 0.025], [v, v + 0.6], [0.2, 0.8], board);
    let name = shop.name.split(' ').next().unwrap_or_default();
    for (a, b) in [((u + 0.026, 0.8), (u + 0.026, 0.2)), ((u - 0.026, 0.2), (u - 0.026, 0.8))] {
        let mut side = Sketch::new(askew(frame, a, b));
        fascias::centred(&mut side, name, [0.03, 0.57], (v + 0.22, 0.002), 0.26, shop.hand, paint(shop.ink).material(), 0.0);
        s.append(side);
    }
    works.thing(frame, [u - 0.03, u + 0.03], [v, v + 0.66], [0.0, 0.8], s, stuff::BLADE);
}

/// The sides, floor and ceiling of a way through, with doors at the end of it.
fn passage(works: &mut Works, inside: &Inside) {
    let ends = inside.ends(inside.deep);
    let floor = [[inside.u[0], -0.45], [inside.u[1], -0.45], [ends[1], -inside.deep], [ends[0], -inside.deep]];
    terrace::prism(works, inside.frame, &floor, [inside.floor - 0.3, inside.floor], Facing::Smooth(0x8a8378).material(), stuff::TARMAC);
    let walls = Facing::Render(0xd9dcc6);
    let ceiling = floor.map(|[u, w]| [u, w.min(-THICK)]);
    terrace::prism(works, inside.frame, &ceiling, [inside.ceiling, inside.ceiling + 0.06], walls.material(), stuff::BOARD);
    for (k, (side, long)) in inside.walls().into_iter().enumerate() {
        let mut s = Sketch::new(side);
        s.front([0.0, long], [inside.floor, inside.ceiling], 0.05, walls.material());
        if k == 1 {
            super::windows::glazing(&mut s, [0.3, long - 0.3], [inside.floor, inside.floor + 2.3], 0.06, super::windows::Glazing::Lights(4, 0.2), paint(0x3c4a3f));
        }
        works.thing(side, [0.0, long], [inside.floor, inside.ceiling], [-0.02, 0.05], s, stuff::BOARD);
    }
}

/// A mesh made into something that can be stood about: what's drawn, and a box round it.
pub fn boxed_up(mesh: MeshData, stuff: stuff::Stuff) -> glengine::Kit {
    let (low, high) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
    let mut kit = glengine::Kit { mesh, parts: Vec::new() };
    kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
    kit
}
