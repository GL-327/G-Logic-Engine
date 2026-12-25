//! What the outside is made of.

use super::scene::Skin;
use glengine::glam::Vec3;
use glengine::render::{Material, Surface};

pub const BRICKWORK: Material = Material::new(Vec3::new(0.125, 0.026, 0.017), 0.93, 0.0, Surface::Brickwork);
pub const ASHLAR: Material = Material::new(Vec3::new(0.55, 0.47, 0.34), 0.88, 0.0, Surface::Ashlar);
/// Roller shutters and louvred doors: the same grey, slatted (see `Surface::Cladding`).
pub const SHUTTER: Material = Material::new(Vec3::new(0.22, 0.23, 0.26), 0.5, 1.0, Surface::Cladding);
pub const CREAM: Material = Material::new(Vec3::new(0.76, 0.69, 0.49), 0.9, 0.0, Surface::Plain);
/// Window frames and the aluminium trim round them.
pub const FRAME: Material = Material::new(Vec3::new(0.07, 0.075, 0.085), 0.4, 0.6, Surface::Plain);
pub const ROOF: Material = Material::new(Vec3::new(0.27, 0.28, 0.3), 0.5, 0.5, Surface::Plain);
pub const CONCRETE: Material = Material::new(Vec3::new(0.5, 0.49, 0.47), 0.9, 0.0, Surface::Stone);


pub const BRICK_WALL: Skin = Skin { outer: SHOP_BRICK, inner: CREAM, edge: SHOP_BRICK };
/// The same seen from the sales floor, which is painted cream all round.
pub const BRICK_BEHIND: Skin = Skin { outer: CREAM, inner: SHOP_BRICK, edge: CREAM };
pub const STONE_WALL: Skin = Skin { outer: ASHLAR, inner: CREAM, edge: ASHLAR };
/// A wall of brick or stone with windows in it: dark reveals.
pub const BRICK_WINDOWS: Skin = Skin { outer: SHOP_BRICK, inner: CREAM, edge: FRAME };
pub const STONE_WINDOWS: Skin = Skin { outer: ASHLAR, inner: CREAM, edge: FRAME };
pub const DARK: Skin = Skin { outer: FRAME, inner: FRAME, edge: FRAME };
/// Window frames: dark on the street, painted like the walls inside (the survey's photographs of the travelators).
pub const GLAZING: Skin = Skin { outer: FRAME, inner: CREAM, edge: FRAME };
pub const SHUTTERED: Skin = Skin { outer: SHUTTER, inner: SHUTTER, edge: FRAME };
pub const PLAIN: Skin = Skin { outer: CREAM, inner: CREAM, edge: CREAM };
pub const ROOFING: Skin = Skin { outer: ROOF, inner: ROOF, edge: ROOF };

/// The shop's brick, a little redder than the town's: from far off the pale joints take some of its colour away.
pub const SHOP_BRICK: Material = Material::new(Vec3::new(0.155, 0.029, 0.013), 0.93, 0.0, Surface::Brickwork);
/// What's inside a stair or behind a landing that has windows but no lamps of its own to be lit by: pale, and faintly lit.
pub const INDOORS: Material = Material::new(Vec3::new(0.075, 0.072, 0.063), 0.8, 0.0, Surface::Lamp);
/// The shop's own panels: big, plain and a dark blue-grey, and the louvres and doors in the same (read off the photographs).
pub const PANEL: Material = Material::new(Vec3::new(0.07, 0.1, 0.132), 0.42, 0.25, Surface::Plain);
pub const LOUVRE: Material = Material::new(Vec3::new(0.085, 0.12, 0.155), 0.5, 1.0, Surface::Cladding);
/// A wall of them, cream inside, and one of them by itself.
pub const PANEL_WALL: Skin = Skin { outer: PANEL, inner: CREAM, edge: FRAME };
pub const PANELS: Skin = Skin { outer: PANEL, inner: CREAM, edge: PANEL };
pub const LOUVRES: Skin = Skin { outer: LOUVRE, inner: CREAM, edge: PANEL };
/// The stone along the top of a brick wall.
pub const COPING: Material = Material::new(Vec3::new(0.42, 0.39, 0.33), 0.9, 0.0, Surface::Stone);
pub const COPINGS: Skin = Skin { outer: COPING, inner: COPING, edge: COPING };
/// The pavilion's boards.
pub const NAVY_METAL: Material = Material::new(Vec3::new(0.017, 0.03, 0.062), 0.42, 0.2, Surface::Plain);
/// Plate steel painted black.
pub const BLACK_STEEL: Material = Material::new(Vec3::new(0.012, 0.012, 0.014), 0.6, 0.3, Surface::Plain);
