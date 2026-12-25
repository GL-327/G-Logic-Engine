//! The test world: a full-size supermarket, stocked and staffed (see `plan` for whose, and what of it is measured).

// colours are written as they are for a screen, and some end like a number's type
#![allow(clippy::mistyped_literal_suffixes)]

mod back;
mod bill;
mod breaking;
mod day;
mod express;
mod fresh;
mod front;
mod goods;
mod havoc;
mod hides;
mod inside;
mod locals;
mod outside;
mod passers;
mod people;
mod pictures;
pub mod plan;
mod shelving;
mod signs;
mod stuff;
pub mod trolley;

use glengine::glam::Vec3;
use glengine::{Context, Observer};
pub use breaking::Breaking;
pub use day::Day;
pub use havoc::Havoc;
pub use outside::{ground_height, town::lie, towns};
pub use people::{a_few, stranger};
pub use pictures::Pictures;

/// Where someone new to it stands, in the mall, and what they see first.
pub const START: (Vec3, Vec3) = (Vec3::new(46.6, 1.7, -23.4), Vec3::new(36.0, 1.75, -24.6));

pub struct Shop {
    pub bill: bill::Bill,
    pub people: people::People,
    passers: Vec<passers::Passers>,
    locals: locals::Locals,
    mall: outside::Mall,
}

/// Puts up the building and what's inside, with what there is of the town far off, and gives what everything costs.
fn building(ctx: &mut Context) -> (outside::Mall, Vec<u32>) {
    let mut scene = outside::scene::Scene::new();
    let (mall, posters) = outside::build(ctx, &mut scene);
    scene.storey = 1;
    let prices = inside::build(ctx, &mut scene, &posters);
    let began = std::time::Instant::now();
    let (meshes, triangles) = scene.finish(ctx);
    println!("building: {meshes} meshes of {triangles} triangles, put together in {:.2} s", began.elapsed().as_secs_f32());
    (mall, prices)
}

/// Builds the whole of it: the building, the streets round it, and everybody.
pub fn build(ctx: &mut Context) -> Shop {
    let (mall, prices) = building(ctx);
    let megabytes = || glengine::memory() / 1_000_000;
    let shop = megabytes();
    outside::lay_streets(ctx, START.0);
    let streets = megabytes();
    // before there's anybody to walk through them
    for hide in hides::build(ctx) {
        ctx.add_stash(hide.name, hide.lid, hide.hinge, hide.opens, hide.inside, hide.turn);
    }
    // these first, as their clothes are cut with everybody else's
    let passers = passers::build(ctx);
    let people = people::build(ctx);
    let locals = locals::Locals::new(if outside::town::on() { vec![express::place(), outside::town::oldswinford::taproom::place()] } else { Vec::new() });
    println!("main memory: {shop} MB with the shop up, {streets} with the streets, {} with the people; {} MB of meshes on the card", megabytes(), ctx.renderer.pooled() / 1_000_000);
    Shop { bill: bill::Bill::new(prices), people, passers, locals, mall }
}

impl Shop {
    /// Who ought to be moving now, in here and out in the town, each with a number of their own.
    pub fn busy(&self, ctx: &Context) -> Vec<(usize, Observer, String)> {
        let out = self.passers.iter().enumerate().flat_map(|(n, passers)| passers.busy(ctx).into_iter().map(move |(k, who, what)| (k + 10_000 * (n + 1), who, what)));
        self.people.busy(ctx).into_iter().chain(out).collect()
    }

    /// Everything in it that goes on by itself.
    /// `player` is which of the context's people is being played.
    pub fn update(&mut self, ctx: &mut Context, dt: f32, player: Option<usize>) {
        self.mall.update(ctx);
        self.people.update(ctx, dt, player);
        self.passers.iter_mut().for_each(|passers| passers.update(ctx, dt, player));
        self.locals.update(ctx, dt, player);
        self.bill.update(ctx);
    }
}
