//! The building as it's seen from the streets, the streets, the mall and the car park underneath.

mod cafe;
mod carpark;
mod cars;
mod far;
pub mod fascias;
mod fronts;
mod furniture;
pub mod ground;
mod high_street;
mod landmarks;
pub mod letters;
pub mod looks;
mod mall;
mod neighbours;
mod outlines_data;
mod posters;
pub mod scene;
mod squares;
mod shopfronts;
mod shops;
mod signs;
mod streets;
mod streets_data;
mod terrace;
pub mod town;
mod trades;
mod uses_data;
pub mod walls;
mod windows;
pub mod works;

use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::Context;
use scene::Scene;

pub use cafe::{a_board, seats};
pub use ground::surface as ground_height;
pub use mall::{disc, Mall, BELT_HEAD};
pub use posters::{Poster, Posters};

/// Where each copy of the town is, the real one first. There's only that, unless `GLENGINE_TOWNS` asks for more, to see what a
/// bigger one costs: the same streets again beside it, on down the High Street and either side of that, without the shop.
pub fn towns() -> Vec<Vec3> {
    const PLACES: [(f32, f32); 12] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (2.0, 0.0), (2.0, 1.0), (0.0, 2.0), (1.0, 2.0), (2.0, 2.0), (0.0, -1.0), (1.0, -1.0), (2.0, -1.0)];
    let many = std::env::var("GLENGINE_TOWNS").ok().and_then(|many| many.parse().ok()).unwrap_or(1);
    let wide = Vec3::new((ground::NODES.0 - 1) as f32, 0.0, (ground::NODES.1 - 1) as f32) * ground::CELL;
    PLACES.iter().take(many).map(|&(x, z)| Vec3::new(x, 0.0, z) * wide).collect()
}

/// Lays all of them, with everything near `at` there from the start.
pub fn lay_streets(ctx: &mut Context, at: Vec3) {
    squares::lay_out(ctx, &towns(), at);
}

pub fn build(ctx: &mut Context, scene: &mut Scene) -> (Mall, Posters) {
    let start = std::time::Instant::now();
    // the hills are past where it stops seeing otherwise, from either end of the town
    ctx.camera.far = if town::on() { 1900.0 } else { 900.0 };
    let objects = ctx.objects.len();
    // under everything, so nothing falls out of the world: the river's 12 m down and more
    ctx.spawn(Body::new_static(Shape::Plane).with_position(Vec3::Y * -30.0), Material { color: Vec3::new(0.24, 0.24, 0.25), ..Material::CONCRETE });
    walls::build(ctx, scene);
    let posters = posters::Posters::new(&mut ctx.renderer);
    signs::build(scene, &posters);
    let mall = mall::build(ctx, scene, &posters);
    carpark::build(ctx, scene, &posters);
    let (bodies, panes) = (scene.bodies, scene.panes);
    let meshes = far::build(ctx, &towns());
    println!("outside: {bodies} bodies, {panes} panes, {meshes} meshes far off, {} objects, {:.2} s", ctx.objects.len() - objects, start.elapsed().as_secs_f32());
    (mall, posters)
}
