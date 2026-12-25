//! Faults follow the affected parts. A leak doesn't disconnect the ignition or the driveline.

use super::{Car, CarPart, PartSpec};
use crate::{Context, Object, ObjectId};
use glengine_physics::World;
use glengine_physics::Arena;

#[derive(Clone, Copy)]
enum Part {
    Block,
    Head,
    Radiator,
    Sump,
    Tank,
    FuelLine,
    Battery,
    Gearbox,
    LeftShaft,
    RightShaft,
    Rack,
    Column,
}

use Part::*;

const PARTS: [&str; Column as usize + 1] = [
    "engine block", "cylinder head", "radiator", "sump", "fuel tank", "fuel line",
    "battery", "gearbox", "left driveshaft", "right driveshaft", "steering rack", "steering column",
];

#[derive(Clone, Copy, Debug, Default)]
pub struct DriveFaults {
    pub engine_intact: bool,
    pub coolant_leak: bool,
    pub oil_leak: bool,
    pub fuel_leak: bool,
    pub fuel_feed_cut: bool,
    pub battery: bool,
    pub gearbox: bool,
    pub shaft: bool,
    pub steering: bool,
    /// Dual diagonal hydraulic circuits, independent of the mechanical parking brake.
    pub brake_circuit: [bool; 2],
}

pub(super) struct Mechanical {
    part: [usize; PARTS.len()],
    lines: [usize; 2],
    rear_drive: [Option<usize>; 2],
    punctured: [bool; PARTS.len()],
    cut_lines: [bool; 2],
}

impl Mechanical {
    pub(super) fn new(specs: &[PartSpec]) -> Self {
        let index = |name| specs.iter().position(|p| p.name == name).unwrap();
        Self {
            part: PARTS.map(index),
            lines: ["left brake line", "right brake line"].map(index),
            rear_drive: ["propeller shaft", "differential"].map(|name| specs.iter().position(|p| p.name == name)),
            punctured: [false; PARTS.len()],
            cut_lines: [false; 2],
        }
    }

    pub(super) fn faults(&self, parts: &[CarPart], world: &World, objects: &Arena<Object>) -> DriveFaults {
        let broken = |index: usize| {
            let part = &parts[index];
            objects.get(part.object).is_none_or(|o| o.body.is_none_or(|h| world.body(h).is_none()))
                || part.joints.iter().any(|&j| world.joint(j).is_none())
        };
        let failed = |part: Part| self.punctured[part as usize] || broken(self.part[part as usize]);
        DriveFaults {
            engine_intact: !failed(Block) && !failed(Head),
            coolant_leak: failed(Radiator),
            oil_leak: failed(Sump),
            fuel_leak: failed(Tank) || failed(FuelLine),
            fuel_feed_cut: broken(self.part[FuelLine as usize]),
            battery: failed(Battery),
            gearbox: failed(Gearbox),
            shaft: failed(LeftShaft) || failed(RightShaft) || self.rear_drive.into_iter().flatten().any(broken),
            steering: failed(Rack) || failed(Column),
            brake_circuit: std::array::from_fn(|i| self.cut_lines[i] || broken(self.lines[i])),
        }
    }

    pub(super) fn strike(&mut self, parts: &[CarPart], id: ObjectId, energy: f32) {
        // [E] Direct crushing of the radiator core, low sump, or tank can open a leak
        // before its fasteners let go. The loads here are for the affected part.
        for (part, threshold) in [(Radiator, 130.0), (Sump, 220.0), (Tank, 420.0)] {
            if energy > threshold && parts[self.part[part as usize]].object == id {
                self.punctured[part as usize] = true;
            }
        }
    }

    fn perforate(&mut self, parts: &[CarPart], id: ObjectId) {
        // Only the fluid assemblies and battery fail from a small through-hole.
        for part in [Radiator, Sump, Tank, FuelLine, Battery] {
            self.punctured[part as usize] |= parts[self.part[part as usize]].object == id;
        }
        for (index, cut) in self.lines.into_iter().zip(&mut self.cut_lines) {
            *cut |= parts[index].object == id;
        }
    }
}

pub(crate) fn perforate(ctx: &mut Context, id: ObjectId) {
    for Car { parts, wheels, driving, mechanical, .. } in &mut ctx.cars {
        if let Some(i) = wheels.iter().position(|&wheel| wheel == id) {
            driving.puncture(i);
            return;
        }
        mechanical.perforate(parts, id);
    }
}
