//! How people hold themselves and walk when nothing's simulating them: poses, where each segment of a body is in one,
//! and walks recorded off simulated walkers (`human::Rehearsal`), so that someone drawn from them moves as they would
//! if they were let go of (see `puppet`).

use crate::build::{Build, Sex};
use crate::human::{joint_at, joint_specs, leg_pose, stance, stood, Rehearsal, ANKLE, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// The point between the hip joints, standing, at a height of 1.75 m.
pub(crate) const HIPS: Vec3 = Vec3::new(0.0, 0.93, 0.0);

/// How a body's held: where the point between its hip joints is, how the trunk is turned there, and how far each joint
/// is bent from standing, by `JOINTS` order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub(crate) hips: Vec3,
    pub(crate) turn: Quat,
    pub(crate) bends: [Quat; JOINT_COUNT],
}

impl Pose {
    pub(crate) const STOOD: Pose = Pose { hips: HIPS, turn: Quat::IDENTITY, bends: [Quat::IDENTITY; JOINT_COUNT] };

    /// `t` of the way from this one to `other`.
    pub(crate) fn mix(&self, other: &Pose, t: f32) -> Pose {
        Pose { hips: self.hips.lerp(other.hips, t), turn: self.turn.lerp(other.turn, t), bends: std::array::from_fn(|i| self.bends[i].lerp(other.bends[i], t)) }
    }
}

/// Where a segment is: how it's turned from standing, and where that puts the origin of the standing body's frame.
pub(crate) type Placed = (Quat, Vec3);

/// How the segments of a build are joined, worked out once.
pub(crate) struct Skeleton {
    /// The segments each joint is between and where it is, and which of `JOINTS` it is, those nearer the hips first.
    joints: [(usize, usize, Vec3, usize); JOINT_COUNT],
    /// How each segment stands against the man's the template is drawn on (see `human::stance`).
    stands: [Mat4; 16],
}

impl Skeleton {
    pub(crate) fn of(build: &Build) -> &'static Skeleton {
        static MADE: [OnceLock<Skeleton>; 2] = [const { OnceLock::new() }; 2];
        MADE[(build.sex == Sex::Female) as usize].get_or_init(|| {
            let specs = joint_specs();
            // the trunk's are listed from the top down
            let order: [usize; JOINT_COUNT] = std::array::from_fn(|k| if k < 3 { 2 - k } else { k });
            Skeleton {
                joints: order.map(|i| {
                    let (a, b, desc) = specs[i];
                    (a, b, stood(desc, build, b).anchor, i)
                }),
                stands: std::array::from_fn(|segment| stance(build, segment).unwrap_or(Mat4::IDENTITY)),
            }
        })
    }

    /// Where every segment is with the hips `at` and the trunk turned `turn`, for someone `scale` times 1.75 m tall.
    pub(crate) fn placed(&self, at: Vec3, turn: Quat, bends: &[Quat; JOINT_COUNT], scale: f32) -> [Placed; 16] {
        let mut placed = [(turn, at - turn * HIPS * scale); 16];
        for &(a, b, anchor, i) in &self.joints {
            let (turned, from) = placed[a];
            let (anchor, turn) = (anchor * scale, (turned * bends[i]).normalize());
            placed[b] = (turn, from + turned * anchor - turn * anchor);
        }
        placed
    }

    /// The bones the skin hangs from, from the template's frame to where each segment is.
    pub(crate) fn bones(&self, placed: &[Placed; 16], scale: f32) -> [Mat4; 16] {
        std::array::from_fn(|s| Mat4::from_scale_rotation_translation(Vec3::splat(scale), placed[s].0, placed[s].1) * self.stands[s])
    }

    /// The pose a body is in, given how each of its segments is turned from standing and where its hips are.
    pub(crate) fn pose(&self, hips: Vec3, turns: &[Quat; 16]) -> Pose {
        let mut bends = [Quat::IDENTITY; JOINT_COUNT];
        for &(a, b, _, i) in &self.joints {
            bends[i] = turns[a].inverse() * turns[b];
        }
        Pose { hips, turn: turns[0], bends }
    }
}

/// How many poses a cycle of two steps is kept as.
const SAMPLES: usize = 24;
/// The speeds walks are recorded at, m/s, from a shuffle to a brisk walk, and the speeds runs are worked out at.
const WALKS: [f32; 4] = [0.45, 0.85, 1.25, 1.65];
const RUNS: [f32; 3] = [2.4, 3.6, 5.2];

/// One cycle of walking or running, from the left foot landing to its landing again, at a steady speed.
struct Cycle {
    speed: f32,
    /// How long it takes, s.
    lasts: f32,
    /// With the feet passing over the origin, facing +Z.
    poses: [Pose; SAMPLES],
}

/// How someone of a build stands and walks, at a height of 1.75 m.
pub(crate) struct Gait {
    stood: Pose,
    /// Where each ankle is standing, the left and then the right, and how far out the foot points, rad.
    pub(crate) stands: [(Vec3, f32); 2],
    cycles: Vec<Cycle>,
}

impl Gait {
    /// Recorded the first time it's asked for, which takes a few tenths of a second.
    pub(crate) fn of(build: &Build) -> &'static Gait {
        static MADE: [OnceLock<Gait>; 2] = [const { OnceLock::new() }; 2];
        MADE[(build.sex == Sex::Female) as usize].get_or_init(|| crate::workshop::apart(|| Gait::record(if build.sex == Sex::Female { Build::WOMAN } else { Build::MAN })))
    }

    fn record(build: Build) -> Gait {
        let cycles = WALKS.iter().filter_map(|&speed| Cycle::record(build, speed)).chain(RUNS.map(|speed| Cycle::run(&build, speed))).collect();
        let mut rehearsal = Rehearsal::new(build);
        for _ in 0..180 {
            rehearsal.step(None);
        }
        let stood = rehearsal.pose();
        let stood = Pose { hips: stood.hips.with_x(0.0).with_z(0.0), ..stood };
        let placed = Skeleton::of(&build).placed(stood.hips, stood.turn, &stood.bends, 1.0);
        let stands = [(LEFT, 6), (RIGHT, 12)].map(|(leg, foot)| {
            let (turn, from) = placed[foot];
            let toes = turn * Vec3::Z;
            (from + turn * joint_at(&build, leg + ANKLE), toes.x.atan2(toes.z).abs())
        });
        Gait { stood, stands, cycles }
    }

    /// The two recorded paces nearest `speed`, and how far it is from the first to the second.
    fn around(&self, speed: f32) -> (&Cycle, &Cycle, f32) {
        let above = self.cycles.iter().position(|c| c.speed >= speed).unwrap_or(self.cycles.len() - 1);
        let (slow, fast) = (&self.cycles[above.saturating_sub(1)], &self.cycles[above]);
        (slow, fast, if above == 0 { 1.0 } else { ((speed - slow.speed) / (fast.speed - slow.speed)).clamp(0.0, 1.0) })
    }

    /// How long a cycle takes at `speed`, s.
    pub(crate) fn lasts(&self, speed: f32) -> f32 {
        let (slow, fast, t) = self.around(speed);
        slow.lasts + (fast.lasts - slow.lasts) * t
    }

    /// The pose `phase` (0 to 1) of the way through a cycle at `speed`. Slower than the slowest walk, the steps come as
    /// often and are shorter, down to none at a stand.
    pub(crate) fn at(&self, speed: f32, phase: f32) -> Pose {
        let (slow, fast, t) = self.around(speed);
        let walking = if t > 0.999 { fast.pose(phase) } else { slow.pose(phase).mix(&fast.pose(phase), t) };
        let slowest = self.cycles[0].speed;
        if speed < slowest { self.stood.mix(&walking, speed / slowest) } else { walking }
    }
}

impl Cycle {
    fn record(build: Build, speed: f32) -> Option<Cycle> {
        /// Time to get going and into step, and to record, in steps of the world.
        const SETTLES: usize = 120;
        const RECORDED: usize = 200;
        const DT: f32 = 1.0 / 60.0;
        let mut rehearsal = Rehearsal::new(build);
        for _ in 0..30 {
            rehearsal.step(None);
        }
        let mut track = Vec::with_capacity(RECORDED);
        // when the left foot came down
        let mut landed = Vec::new();
        let mut last = None;
        for k in 0..SETTLES + RECORDED {
            rehearsal.step(Some(Vec3::Z * speed));
            let on = rehearsal.landed();
            if k >= SETTLES {
                if on == Some(0) && last == Some(1) {
                    landed.push(track.len());
                }
                track.push(rehearsal.pose());
            }
            last = on;
        }
        let (first, end) = (*landed.first()?, *landed.last()?);
        let count = landed.len() - 1;
        if count < 2 {
            return None;
        }
        // the hips go on at an even speed, with what they sway and bob about it kept
        let (from, to) = (track[first].hips, track[end].hips);
        let along = |k: f32| from.lerp(to, k / (end - first) as f32).with_y(0.0);
        let mut poses = [Pose::STOOD; SAMPLES];
        for (s, pose) in poses.iter_mut().enumerate() {
            // the same moment of every cycle, averaged
            let mut sum: Option<Pose> = None;
            for (n, pair) in landed.windows(2).enumerate() {
                let at = pair[0] as f32 + (pair[1] - pair[0]) as f32 * s as f32 / SAMPLES as f32;
                let k = at as usize;
                let mut here = track[k].mix(&track[(k + 1).min(end)], at - k as f32);
                here.hips -= along(at - first as f32);
                sum = Some(sum.map_or(here, |sum| sum.mix(&here, 1.0 / (n + 1) as f32)));
            }
            *pose = sum?;
        }
        let forward = (to - from).with_y(0.0).length() / ((end - first) as f32 * DT);
        Some(Cycle { speed: forward, lasts: (end - first) as f32 * DT / count as f32, poses })
    }

    /// A run at `speed`, worked out rather than recorded: the simulated ones run with their feet trailing. The feet go
    /// round the paths runners' do, planted while they push and then kicked up behind and swung through (Novacheck 1998,
    /// The biomechanics of running), and the legs follow by the law of cosines.
    fn run(build: &Build, speed: f32) -> Cycle {
        // 160 steps a minute jogging to 185 flat out, and the share of a cycle each foot is down for
        let hard = ((speed - 2.0) / 3.5).clamp(0.0, 1.0);
        let lasts = 120.0 / (160.0 + 25.0 * hard);
        let down = 0.36 - 0.1 * hard;
        // where the ankle is over a cycle: how far ahead of the hips, how high, and how the foot's pitched, toes up. It
        // lands ahead and is carried back at just the speed they run at
        let travel = speed * lasts * down;
        let (lands, leaves) = (0.42 * travel, -0.58 * travel);
        let keys = [
            (0.0, lands, 0.085, 0.12),
            (0.06, lands - travel * 0.06 / down, 0.08, 0.0),
            (down * 0.6, lands - travel * 0.6, 0.085, 0.0),
            (down, leaves, 0.17, -0.75),
            (down + 0.13, leaves * 0.86, 0.36 + 0.16 * hard, -1.25),
            (down + 0.27, -0.06, 0.41 + 0.16 * hard, -0.7),
            (down + 0.43, 0.38 + 0.1 * hard, 0.34 + 0.08 * hard, 0.05),
            (0.94, lands + 0.09, 0.15, 0.2),
            (1.0, lands, 0.085, 0.12),
        ];
        let ankle = |phase: f32| {
            let phase = phase.rem_euclid(1.0);
            let k = keys.iter().rposition(|key| key.0 <= phase).unwrap_or(0).min(keys.len() - 2);
            let around = |i: isize| {
                // the cycle goes on past its ends
                let n = keys.len() as isize - 1;
                let key = keys[i.rem_euclid(n) as usize];
                (key.0 + i.div_euclid(n) as f32, Vec3::new(key.1, key.2, key.3))
            };
            let [a, b, c, d] = [-1, 0, 1, 2].map(|o| around(k as isize + o));
            let t = (phase - b.0) / (c.0 - b.0);
            // a curve through the four, each point's slope that between the ones either side of it
            let (into, out) = ((c.1 - a.1) / (c.0 - a.0) * (c.0 - b.0), (d.1 - b.1) / (d.0 - b.0) * (c.0 - b.0));
            let (t2, t3) = (t * t, t * t * t);
            b.1 * (2.0 * t3 - 3.0 * t2 + 1.0) + into * (t3 - 2.0 * t2 + t) + c.1 * (3.0 * t2 - 2.0 * t3) + out * (t3 - t2)
        };
        let lean = 0.1 + 0.1 * hard;
        let poses = std::array::from_fn(|s| {
            let phase = s as f32 / SAMPLES as f32;
            // lowest in the middle of each foot's push, highest between them
            let bob = -(0.028 + 0.01 * hard) * (2.0 * TAU * (phase - down * 0.5)).cos();
            let hips = HIPS + Vec3::Y * (bob - 0.045 - 0.02 * hard);
            let twist = 0.14 * (TAU * (phase - down * 0.5 + 0.18)).sin();
            let turn = Quat::from_rotation_y(-twist) * Quat::from_rotation_x(lean * 0.6);
            let mut bends = [Quat::IDENTITY; JOINT_COUNT];
            for (leg, side, off) in [(LEFT, 1.0, 0.0), (RIGHT, -1.0, 0.5)] {
                let at = ankle(phase + off);
                // the feet come in under the middle, as runners' do
                let to = Vec3::new(side * 0.055, at.y, at.x) - (hips + turn * Vec3::new(side * 0.09, 0.0, 0.0));
                let [hip, knee, _] = leg_pose(turn.inverse() * to, 1.0);
                // worked out for legs straight down from the hips (see `human::leg_bend`)
                let hip = hip * stance(build, if leg == LEFT { 4 } else { 10 }).map_or(Quat::IDENTITY, |place| Quat::from_mat4(&place).inverse());
                (bends[leg + HIP], bends[leg + KNEE]) = (hip, knee);
                bends[leg + ANKLE] = (turn * hip * knee).inverse() * Quat::from_rotation_x(-at.z);
                let swing = (TAU * (phase + off - down * 0.5 + 0.25)).sin();
                bends[leg + SHOULDER] = Quat::from_rotation_z(side * 0.12) * Quat::from_rotation_x(0.22 + 0.62 * swing * (0.7 + 0.3 * hard));
                bends[leg + ELBOW] = Quat::from_rotation_x(-1.45 + 0.35 * swing);
            }
            // the chest turns against the hips and leans a little further, and the head stays level and ahead
            bends[2] = Quat::from_rotation_y(twist) * Quat::from_rotation_x(lean * 0.2);
            bends[1] = Quat::from_rotation_y(twist * 0.8) * Quat::from_rotation_x(lean * 0.2);
            bends[NECK] = (turn * bends[2] * bends[1]).inverse() * Quat::from_rotation_x(lean * 0.3);
            Pose { hips, turn, bends }
        });
        Cycle { speed, lasts, poses }
    }

    fn pose(&self, phase: f32) -> Pose {
        let at = phase.rem_euclid(1.0) * SAMPLES as f32;
        let k = at as usize % SAMPLES;
        self.poses[k].mix(&self.poses[(k + 1) % SAMPLES], at.fract())
    }
}
