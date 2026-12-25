//! What each sound is made of: a sample at a time, from sines, noise and filters.

use super::*;

pub(super) fn kind_duration(kind: SoundKind) -> f32 {
    match kind {
        SoundKind::Gunshot { caliber } => (0.55 + caliber * 25.0).clamp(0.55, 1.15),
        SoundKind::BulletImpact { hard } => if hard { 0.16 } else { 0.12 },
        SoundKind::Ricochet => 0.34,
        SoundKind::BladeSwing { weight } => (0.24 + weight * 0.04).clamp(0.24, 0.44),
        SoundKind::BladeCut => 0.18,
        SoundKind::FleshHit => 0.15,
        SoundKind::BladeClang => 0.75,
        SoundKind::BoneSnap => 0.08,
        SoundKind::GlassBreak { pane_size } => (0.35 + pane_size * 0.25).clamp(0.35, 0.75),
        SoundKind::MasonryBreak { mass } => (0.4 + mass.cbrt() * 0.12).clamp(0.4, 0.9),
        SoundKind::Explosion { kg_tnt } => (1.2 + kg_tnt.cbrt() * 0.45).clamp(1.2, 2.8),
        SoundKind::Footstep { .. } => 0.14,
        SoundKind::Impact { hard } => if hard { 0.22 } else { 0.18 },
        SoundKind::PainVocal { severe, .. } => if severe { 0.48 } else { 0.24 },
        SoundKind::SlashCrisp => 0.26,
        SoundKind::WorldSlash => 0.72,
        SoundKind::MalevolentDomain => 1.5,
        SoundKind::BlueHum => 0.42,
        SoundKind::RedCharge => 0.45,
        SoundKind::RedBlast => 0.65,
        SoundKind::HollowPurple => 1.35,
        SoundKind::InfiniteVoid => 1.4,
    }
}

fn next_noise(rng: &mut u32) -> f32 {
    let mut x = *rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *rng = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn adv(phase: &mut f32, freq: f32, dt: f32) -> f32 {
    *phase = (*phase + freq * dt).fract();
    (*phase * TAU).sin()
}

fn bandpass_tick(x: f32, f_hz: f32, q: f32, s: &mut [f32], dt: f32) -> f32 {
    let f = (2.0 * (PI * f_hz.clamp(40.0, 16_000.0) * dt).sin()).min(0.95);
    let damp = (1.0 / q.max(0.5)).min(1.5);
    s[0] += f * s[1];
    let hp = x - s[0] - damp * s[1];
    s[1] += f * hp;
    s[1]
}

fn gunshot_core(t: f32, caliber: f32, pitch: f32, noise: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let scale = (caliber / 0.009).clamp(0.55, 2.2);
    let crack = if t < 0.0045 {
        let u = t / 0.0045;
        (1.0 - 2.0 * u) * 0.85 + noise * 0.45
    } else {
        0.0
    };
    let body_env = (-t / (0.045 * scale)).exp();
    let thump = (TAU * (150.0 / scale.sqrt() * pitch * (-t * 18.0).exp() + 36.0) * t).sin() * (-t / 0.09).exp();
    let blast = noise * body_env * 0.9;
    let tail = noise * (-t / (0.24 * scale)).exp() * 0.25;
    crack + blast + thump * 0.65 + tail
}

pub(super) fn synthesize_voice(v: &mut Voice, dt: f32) -> f32 {
    let t = v.t;
    let u = (t / v.duration).clamp(0.0, 1.0);
    let n = next_noise(&mut v.rng);
    let p = v.pitch;

    match v.kind {
        SoundKind::Gunshot { caliber } => {
            let direct = gunshot_core(t, caliber, p, n);
            let echo1 = gunshot_core(t - 0.045, caliber, p * 0.96, n) * 0.22;
            let echo2 = gunshot_core(t - 0.115, caliber, p * 0.92, n) * 0.11;
            v.state[0] += ((echo1 + echo2) - v.state[0]) * 0.14;
            (direct + v.state[0]).clamp(-1.6, 1.6)
        }
        SoundKind::BulletImpact { hard } => {
            if hard {
                let s1 = adv(&mut v.phases[0], 1950.0 * p, dt) * (-t * 65.0).exp();
                let s2 = adv(&mut v.phases[1], 4300.0 * p, dt) * (-t * 95.0).exp();
                let snap = n * (-t * 140.0).exp();
                (s1 * 0.45 + s2 * 0.35 + snap * 0.7) * 0.9
            } else {
                let thud = adv(&mut v.phases[0], 145.0 * p * (-t * 12.0).exp(), dt) * (-t * 36.0).exp();
                v.state[0] += (n - v.state[0]) * 0.12;
                (thud * 0.7 + v.state[0] * (-t * 50.0).exp() * 0.5) * 0.85
            }
        }
        SoundKind::Ricochet => {
            let f = (2500.0 - 1650.0 * u + 480.0 * (u * 14.0).sin()) * p;
            let whine = adv(&mut v.phases[0], f.max(350.0), dt) * (-t * 8.5).exp() * (1.0 - (-t * 180.0).exp());
            let tick = n * (-t * 220.0).exp() * 0.65;
            tick + whine * 0.6
        }
        SoundKind::BladeSwing { weight } => {
            let env = (u * PI).sin().powf(1.3);
            let center = (260.0 + 620.0 * (u * PI).sin()) / (0.7 + weight * 0.3).clamp(0.7, 1.6) * p;
            bandpass_tick(n * 1.4, center, 2.4, &mut v.state[0..2], dt) * env
        }
        SoundKind::BladeCut => {
            let hiss = bandpass_tick(n, 3200.0 * p, 1.8, &mut v.state[0..2], dt) * (-t * 55.0).exp();
            let tear = bandpass_tick(n, (750.0 - 350.0 * u) * p, 2.6, &mut v.state[2..4], dt) * (-t * 16.0).exp();
            hiss * 0.65 + tear * 0.9
        }
        SoundKind::FleshHit => {
            let f = (96.0 - 52.0 * u) * p;
            let thud = adv(&mut v.phases[0], f, dt) * (-t * 26.0).exp();
            v.state[0] += (n - v.state[0]) * 0.08;
            thud * 0.85 + v.state[0] * (-t * 34.0).exp() * 0.55
        }
        SoundKind::BladeClang => {
            let base = 760.0 * p;
            let ratios = [1.0, 1.58, 2.41, 3.63, 5.12];
            let decays = [4.0, 5.5, 7.5, 11.0, 16.0];
            let mut sum = 0.0;
            for i in 0..5 {
                sum += adv(&mut v.phases[i], base * ratios[i], dt) * (-t * decays[i]).exp() * (0.42 / (1.0 + i as f32 * 0.45));
            }
            let strike = n * (-t * 180.0).exp() * 0.45;
            sum + strike
        }
        SoundKind::BoneSnap => {
            let spike = n * (-t * 220.0).exp();
            let r1 = adv(&mut v.phases[0], 1450.0 * p, dt) * (-t * 95.0).exp();
            let r2 = adv(&mut v.phases[1], 2850.0 * p, dt) * (-t * 130.0).exp();
            (spike * 0.8 + r1 * 0.45 + r2 * 0.35) * 1.1
        }
        SoundKind::GlassBreak { pane_size } => {
            let crack = n * (-t * 160.0).exp() * 0.65;
            let count = (6 + (pane_size * 5.0) as usize).clamp(6, 12);
            let mut chimes = 0.0;
            for i in 0..count {
                let h = v.seed.wrapping_mul(2654435761 ^ (i as u32 + 1));
                let delay = (i as f32 / count as f32) * 0.24 + ((h & 255) as f32 / 255.0) * 0.04;
                if t > delay {
                    let lt = t - delay;
                    let freq = (2200.0 + ((h >> 8) & 1023) as f32 * 5.0) * p;
                    let fm = (TAU * freq * 1.41 * lt).sin() * 0.35;
                    chimes += (TAU * freq * lt + fm).sin() * (-lt * 26.0).exp() * 0.16;
                }
            }
            crack + chimes
        }
        SoundKind::MasonryBreak { mass } => {
            let low_f = (115.0 / mass.cbrt().clamp(0.7, 2.5)) * p;
            v.state[0] += (n - v.state[0]) * 0.06;
            let crunch = (v.state[0] * 3.0 + adv(&mut v.phases[0], low_f, dt) * 0.8).tanh() * (-t * 11.0).exp();
            let grit = bandpass_tick(n, 1400.0 * p, 1.5, &mut v.state[2..4], dt) * (-t * 16.0).exp();
            let rattle = if ((t * 32.0 + (v.seed & 7) as f32).sin()) > 0.55 { n * 0.35 } else { 0.0 } * (1.0 - u);
            crunch * 0.75 + grit * 0.45 + rattle
        }
        SoundKind::Explosion { kg_tnt } => {
            let s = kg_tnt.cbrt().clamp(0.6, 4.0);
            let f_sub = (85.0 / s.sqrt() * (-t * 5.0).exp() + 24.0) * p;
            let sub = adv(&mut v.phases[0], f_sub, dt) * (-t / (0.35 * s)).exp();
            let shock = n * (-t / (0.06 * s)).exp();
            v.state[0] += (n - v.state[0]) * (0.04 / s.sqrt()).clamp(0.015, 0.08);
            let rumble = (v.state[0] * 2.8).tanh() * (-t / (0.85 * s)).exp();
            (sub * 1.1 + shock * 0.8 + rumble * 0.9).clamp(-1.8, 1.8)
        }
        SoundKind::Footstep { hard } => {
            let heel = (-t * 65.0).exp();
            let toe = if t > 0.048 { (-(t - 0.048) * 75.0).exp() * 0.7 } else { 0.0 };
            let env = heel + toe;
            if hard {
                let tap = adv(&mut v.phases[0], 860.0 * p, dt) * 0.35 + bandpass_tick(n, 1500.0, 2.0, &mut v.state[0..2], dt) * 0.5;
                tap * env
            } else {
                v.state[0] += (n - v.state[0]) * 0.07;
                (adv(&mut v.phases[0], 115.0 * p, dt) * 0.45 + v.state[0] * 0.65) * env
            }
        }
        SoundKind::Impact { hard } => {
            if hard {
                let ring = adv(&mut v.phases[0], 640.0 * p, dt) * (-t * 38.0).exp() + adv(&mut v.phases[1], 1710.0 * p, dt) * (-t * 60.0).exp() * 0.5;
                (ring * 0.5 + n * (-t * 190.0).exp() * 0.6) * 0.9
            } else {
                let knock = adv(&mut v.phases[0], (210.0 - 90.0 * u) * p, dt) * (-t * 30.0).exp();
                v.state[0] += (n - v.state[0]) * 0.1;
                knock * 0.8 + v.state[0] * (-t * 60.0).exp() * 0.5
            }
        }
        SoundKind::PainVocal { pitch, severe } => {
            let f0 = (122.0 * pitch.clamp(0.6, 1.6)) * (1.0 - 0.18 * u);
            v.phases[0] = (v.phases[0] + f0 * dt).fract();
            let ph = v.phases[0] * TAU;
            let glottal = (ph.sin() + 0.5 * (ph * 2.0).sin() + 0.25 * (ph * 3.0).sin()) * 0.55 + n * 0.08;
            let f1 = bandpass_tick(glottal, if severe { 520.0 } else { 580.0 }, 4.8, &mut v.state[0..2], dt);
            let f2 = bandpass_tick(glottal, if severe { 1050.0 } else { 1220.0 }, 5.5, &mut v.state[2..4], dt);
            let env = (t / 0.025).min(1.0) * (1.0 - u).powf(1.4);
            (f1 * 0.7 + f2 * 0.35) * env * 0.65
        }
        SoundKind::SlashCrisp => {
            let sweep = (4200.0 * (-t * 14.0).exp() + 720.0) * p;
            let air = adv(&mut v.phases[0], sweep, dt) * 0.55;
            let ring = adv(&mut v.phases[1], 2450.0 * p, dt) * 0.25 + adv(&mut v.phases[2], 3720.0 * p, dt) * 0.18;
            let snap = bandpass_tick(n, 3600.0, 2.5, &mut v.state[0..2], dt);
            (air + ring + snap * 0.65) * (-t * 13.0).exp()
        }
        SoundKind::WorldSlash => {
            let razor = adv(&mut v.phases[0], (5200.0 * (-t * 10.0).exp() + 480.0) * p, dt) * (-t * 7.5).exp();
            let sub = adv(&mut v.phases[1], (155.0 * (-t * 5.0).exp() + 28.0) * p, dt) * (-t * 3.6).exp();
            let tear = bandpass_tick(n, 2200.0 * (1.0 - 0.6 * u), 2.2, &mut v.state[0..2], dt) * (-t * 4.8).exp();
            (razor * 0.5 + sub * 0.85 + tear * 0.65).clamp(-1.5, 1.5)
        }
        SoundKind::MalevolentDomain => {
            let taiko = adv(&mut v.phases[0], 54.0 * (-t * 3.0).exp() + 36.0, dt) * (-t * 2.2).exp();
            let bell = (adv(&mut v.phases[1], 185.0, dt) * 0.5
                + adv(&mut v.phases[2], 293.0, dt) * 0.35
                + adv(&mut v.phases[3], 468.0, dt) * 0.2)
                * (-t * 1.9).exp();
            // Rapid slashing barrage layered on top of the temple boom.
            let cycle = (t * 14.0).fract();
            let slash_env = (-cycle * 9.0).exp() * (1.0 - u * 0.4);
            let slash = (adv(&mut v.phases[4], 3200.0 * (1.0 - cycle * 0.7), dt) * 0.45 + n * 0.35) * slash_env;
            (taiko * 0.8 + bell * 0.45 + slash * 0.55).clamp(-1.5, 1.5)
        }
        SoundKind::BlueHum => {
            let env = (u * PI).sin().powf(0.6);
            let h1 = adv(&mut v.phases[0], 68.0 * p, dt);
            let h2 = adv(&mut v.phases[1], 71.5 * p, dt);
            let h3 = adv(&mut v.phases[2], 136.0 * p, dt) * 0.4;
            let swirl = bandpass_tick(n, 280.0 + 180.0 * (t * 8.0).sin(), 4.5, &mut v.state[0..2], dt);
            ((h1 + h2) * 0.45 + h3 + swirl * 0.3) * env
        }
        SoundKind::RedCharge => {
            let env = u.sqrt() * (1.0 - (u - 0.92).max(0.0) / 0.08);
            let f = (220.0 + 1250.0 * u * u) * p;
            let s1 = adv(&mut v.phases[0], f, dt);
            let s2 = adv(&mut v.phases[1], f * 2.01, dt) * 0.45;
            (s1 + s2) * env * 0.6
        }
        SoundKind::RedBlast => {
            let snap = bandpass_tick(n, 2900.0, 1.6, &mut v.state[0..2], dt) * (-t * 45.0).exp();
            let boom = adv(&mut v.phases[0], (130.0 * (-t * 8.0).exp() + 34.0) * p, dt) * (-t * 5.2).exp();
            let rush = n * (-t * 6.5).exp() * 0.55;
            (snap * 0.7 + boom * 0.95 + rush).clamp(-1.6, 1.6)
        }
        SoundKind::HollowPurple => {
            let env = (t / 0.05).min(1.0) * (1.0 - u).powf(0.75);
            let azure = adv(&mut v.phases[0], 110.0 + 40.0 * (t * 6.0).sin(), dt);
            let crimson = adv(&mut v.phases[1], 164.8 - 30.0 * (t * 7.0).cos(), dt);
            let sub = adv(&mut v.phases[2], 42.0 * p, dt) * 0.8;
            let roar = bandpass_tick(n, 480.0 + 900.0 * (1.0 - u), 1.8, &mut v.state[0..2], dt);
            ((azure + crimson) * 0.4 + sub + roar * 0.75) * env
        }
        SoundKind::InfiniteVoid => {
            let chime = (adv(&mut v.phases[0], 2637.0, dt) * 0.35
                + adv(&mut v.phases[1], 3520.0, dt) * 0.25
                + adv(&mut v.phases[2], 4186.0, dt) * 0.18)
                * (-t * 2.4).exp();
            let drone = adv(&mut v.phases[3], 42.0, dt) * (u * PI).sin() * 0.55;
            chime + drone
        }
    }
}

pub(super) fn synthesize_car(car: &mut CarVoice, dt: f32) -> f32 {
    let f0 = (car.rpm.max(650.0) / 60.0) * 2.0;
    car.phase_eng = (car.phase_eng + f0 * dt).fract();
    let p = car.phase_eng * TAU;
    let load = car.load;
    let raw_eng = 0.45 * p.sin()
        + 0.30 * (2.0 * p).sin()
        + 0.18 * (3.0 * p).sin()
        + 0.12 * (0.5 * p).sin()
        + load * (0.16 * (4.0 * p).sin() + 0.10 * (5.0 * p).sin());
    let exhaust = (raw_eng * (1.0 + load * 0.9)).tanh() * (0.35 + 0.45 * load);

    let n = next_noise(&mut car.rng);
    let intake = bandpass_tick(n, (f0 * 3.2).clamp(120.0, 1400.0), 2.5, &mut car.bp[0..2], dt) * (0.08 + 0.22 * load);

    let squeal = if car.slip > 0.25 {
        let amp = ((car.slip - 0.25) / 0.75).clamp(0.0, 1.0);
        let mod_hz = 1.0 + 0.025 * (car.phase_sq1 * 0.3).sin();
        let s1 = adv(&mut car.phase_sq1, 1140.0 * mod_hz, dt);
        let s2 = adv(&mut car.phase_sq2, 1390.0 * mod_hz, dt);
        (s1 * 0.45 + s2 * 0.35 + n * 0.12) * amp * 0.45
    } else {
        0.0
    };

    let wind = if car.speed > 8.0 {
        let w = ((car.speed - 8.0) / 35.0).powi(2).clamp(0.0, 0.35);
        bandpass_tick(n, 420.0, 1.1, &mut car.bp[2..4], dt) * w
    } else {
        0.0
    };

    exhaust + intake + squeal + wind
}
