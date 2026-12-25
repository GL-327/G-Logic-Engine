# Prompt for whoever carries on with GLengine (ChatGPT / Codex, Gemini / Antigravity, Claude) continue

You're taking over GLengine, a Rust physics and rendering engine with a playable sandbox, in this folder (`main` branch). Read `TEMPORARY INFORMATION.md` (style rules) and the README first. Never commit this file, that one, `Review.txt` or `RESEARCH-CARS.md`. Check `git status` and `git log -5` before you touch anything: someone else may be working. One tool edits a set of files at a time; say at the bottom of this file what you're on, and take it off when done.

## What I want
A hyper-realistic racing game is the first game to be made with this, so **cars must work, drive, break and look like real ones**. People, gore and glass are done as first versions; keep them working. It must run well on my laptop (Intel UHD 620, 4 cores).

Use cheap models for routine work (`codex exec -m gpt-reserve` or `gpt-6-luna`, haiku, a small Gemini), good ones for the physics.

## Done and committed on `main` (local, NOT pushed: check `git status -sb`)
Wounds, ragdolls, skin, clothes, people who fight, health overlay, test ground in the Tab panel, glass that breaks into shards that cut. The last commit took away a 10 second freeze after blasts and made bodies lie down properly.

## Gore pass, 3 December (local commits after 56086cd, which is the last one pushed)
Done: whole necks, shoulders 15 mm lower where they belong, two shadow maps, thinner flying blood, a cannonball that bores right through (`Smash::new`'s `flight`), torn walls wherever a lump comes off the next segment (`part_seams`), cuts dark inside (`Wall::open`), blood drops that merge (`blood_pipeline`), and close-ups in `--wounds` (`_near`, `_near2`).
Still open, worst first: skin showing through the shirt at the armpits (19_gash_dressed_near), faces like mannequins (`anatomy::head_forms`, `face.rs`, `skin_flush` and `lips` in gbuffer.wgsl), blood on skin and cloth that never dries, organs that don't fall out, `Review.txt` 5 and 6, and what the second shadow map costs a frame.
Then: full tests with `-- --test-threads=1`, clippy, README, a default-target `cargo build --release` for my `target\release\sandbox.exe`, and push.

## Later on 3 December

Pushed to GitHub as feca51e. Done since the gore pass above: shirts that bend with the arm and have a neck hole, faces (lids, folds, brows, mouth), hair, blood that glints and dries, skin that isn't plastic, bowel out of an opened belly (`gut.rs`), and a quicker clutch. 147 engine, 71 physics, 6 renderer, 2 sandbox and 1 doc test pass; clippy is clean.

Pushed after that, up to ecffffa: hands press on the wound that bleeds most (`mind::sore`, `Human::press`), runs of blood don't break up, staining takes 3.9 ms every fourth step instead of 6.8, and dried blood is browner. 148 engine tests pass. `target/release/sandbox.exe` was rebuilt at 12:48 with all of it.

Car numbers from `--drive` today: braking peak 1.05 g and 1.12 g, body bounce 1.24 and 1.39 Hz, wheel hop 12 to 14 Hz, slalom 56 and 57 mph (targets 60 to 64 and 66 to 70). The rear side panels survive a 14 m/s head-on (tested).

Codex (gpt-reserve) is on bruises that darken with time, uncommitted in `..\GLengine-drive`: review it, run the tests, then merge. Left: bowel can't be cut or trodden on. Splitting skin still costs up to 30 ms on the step a big wound opens. The second shadow map and the openness of cuts haven't been timed on a quiet laptop. Then car plan 5.

## The big request of 3 December, 13:00

In the user's order. Gore first, cars a close second, houses third.

1. **Gore.** Damage possible everywhere at a finer scale, faces that look real, blades that cut with the whole edge, more organs, no clipping (skin, wounds, cloth, bowel), everything on the README's people leftovers: one face shape for everyone, grey skin in shade, the shirt crease, SSAO grain, bowel that can be cut. Where the limits are: skin mesh 9 mm on the body, 5.5 mm on the head, 4.5 mm on hands (`flesh.rs` `SKIN_CELL`, `HEAD_CELL`, `HAND_CELL`); tissue cells 6 mm (`cells::CELL`); wound walls 2.6 mm (`carve::FINE`). Plan: let a carve split the skin finer round it (as `Flesh::wet` does for blood) and let cells be 3 mm in the head and hands only, since everywhere would be eight times the memory.
2. **People and the player move well.** Walking, running, turning, stopping and sidestepping are done and tested. Left: arms and swings that answer quickly, jumping and climbing, a limp, NPCs that react and move less stiffly, the camera.
3. **Cars** that are right in shape, materials and damage: they're for a racing game with pedestrians.
4. **Houses**: sturdy inside, brick and stone that crack and crumble.
5. **The street becomes a proper town, then a big shader upgrade and VFX** (blood, bullets, everything).
6. **When all that's done**, two sets of powers among the test tools. Shrine: cleave, dismantle, world-cutting slash and its domain, picked from a menu, then drawn or aimed at a target. Limitless: amplified blue and reversal red, infinity, infinite void. Both charge up and carry the body's or arm's momentum; red fired into blue makes hollow purple.

Codex (gpt-reserve) now: houses in `..\GLengine-houses` (branch `houses`), car effects (skid marks, smoke, sparks, hot brakes) in `..\GLengine-cars` (branch `car-effects`), then blade edges in `..\GLengine-drive`. Gemini (Antigravity, Flash) is on the cars' bodies, wheels and lamps in `..\GLengine-shape` (branch `car-shape`); its report will be `target/shape-report.md` there. All uncommitted until Claude has reviewed and tested them.

## 4 December, 00:50: Priority Master TODO List (Active — for any AI continuing if quota runs out)

Work through these items in full. Keep this checklist updated as each item is completed and tested:

- [x] **1. Buildings: Mortar/Cement Strength, Zero Bowing, & Full Interiors**
  - Fix masonry/brick walls bowing in the middle and collapsing far too easily: strengthen mortar & cement-mortar tensile/shear/bending resistance, tighten bed-edge crack/rocking behaviour and solver joint stiffness, ensure proper coursed/stretcher bond load transfer, and tie walls structurally to floors/roofs/lintels so buildings feel solid like real brick, cement, and stone rather than collapsing at a push.
  - Restore and add full interiors (`fit_out` — rooms, floors, stairs, doors, windows, furniture, lighting/electrics) to sandbox buildings so village/street buildings aren't hollow shells.
- [ ] **2. Buggy Textures, Shader Upgrade, & Camera Head Clipping** (part done: what is left is in the README leftovers)
  - Stop the first-person camera from clipping through the player's own head, face, and hair (hide/cull local player head & hair from primary camera pass while keeping them in shadow cascades, and keep camera clear of near-plane clipping).
  - Fix buggy/poor procedural textures (horizontal streaks on stone walls, flat neon grass, dFdx/dFdy facet artifacts, cloth/road/brick/wood surfacing) and upgrade shaders (richer PBR materials, natural grass/tarmac/brick/stone variation, bloom/glare, cleaner SSAO & contact shadows, atmospheric polish).
- [x] **3. Armed Walking NPCs in Sandbox / Test Modes**
  - Bring back walking NPCs around the street/town and test ground carrying weapons (swords, axes, knives, pistols, rifles), navigating around obstacles/buildings/cars instead of walking straight into walls, and reacting/fighting naturally.
- [ ] **4. Eliminate Clipping (Especially Gore People)** (part done: what is left is in the README leftovers)
  - Fix cloth clipping through skin (armpits, shoulders, elbows, hips, bent limbs in `drape.rs` / `cloth.rs`), limb-through-torso/limb ragdoll clipping, bowel/organ clipping (`gut.rs`), wound-wall & skin seam gaps (`carve.rs` / `flesh.rs`), hair clipping through skull/face, and held-item hand clipping.
- [ ] **5. Fix Immense Destruction Lag Spikes** (part done: what is left is in the README leftovers)
  - Eliminate multi-hundred-ms / multi-second hitches during explosions, car crashes, building wakes, and gore impacts:
    - Cache per-building dormant meshes in `sandbox/src/street.rs` (`rebuild_areas`) instead of regenerating all sleeping buildings in an area on wake, and replace `VillageBuilding::update` O(buildings × bodies) scans with BVH/spatial queries.
    - Fix `Review.txt` bottlenecks (#5 unbounded `Flesh::carves`, #6 full-body `Flesh::wet` / `stain` triangle scans, #1–#4, #7–#13).
    - Bound/parallelize synchronous fracture, chip, hole-cutting, and flesh-splitting spikes per frame and speed up awake-island settling/solving.
- [ ] **6. Cars Mimicking Real Brand Cars** (part done: what is left is in the README leftovers)
  - Overhaul car body shapes, proportions, wheel arches, flush fitment, rims/tires, deep headlamps/taillamps, grilles, bumpers, mirrors, glass curvature, and interiors so cars look and drive like real-world iconic cars (e.g. VW Golf GTI / Focus hatchback, Mazda MX-5 roadster, plus sport coupe/saloon silhouettes), and tighten `drive/` & `car.rs` calibration (`--drive` targets).
- [x] **7. Gore Ragdolls: Zero Shaking, Passive Balance + Stand Still, & Deep Anatomical Detail**
  - Stop ragdolls/standing humans from shaking, buzzing, or twitching (fix muscle PD / 30 ms delay oscillation, joint limit chatter, and downed ragdoll jitter).
  - Make standing humans stand calmly still when unperturbed, yet passively shift weight (ankle + hip + step balance through joints) when pushed or off-balance.
  - Push gore & anatomical detail much further: finer localized skin/wound carving, richer internal organs/vessels/muscle layers visible and reactive in wounds, darkening bruises over time, and fixing remaining `Review.txt` wound/piece bugs.
- [x] **8. JJK Test Powers (Shrine & Limitless) + Remaining Incomplete Roadmap Items**
  - **Shrine**: Cleave (contact spiderweb/grid cuts scaled to target toughness), Dismantle (ranged flying invisible/glinting slash waves), World-Cutting Slash (chant/charge, bisects everything along plane across space), and Malevolent Shrine domain (relentless automatic Cleave + Dismantle across radius with shrine structure & dark atmosphere), selectable from menu and aimed/drawn with arm momentum.
  - **Limitless**: Neutral Infinity ( repulsive/slowing field stopping incoming projectiles, debris, blades, and people asymptotically), Lapse Blue (charged gravitational pull orb carrying arm momentum, crushing/dragging debris & people), Reversal Red (charged explosive repulsor orb), Hollow Purple (firing Red into Blue or combining them into an annihilating sphere that carves/obliterates everything in its path), and Infinite Void domain (sensory freeze + cosmic void sky/field).
  - Complete remaining unfinished items listed in `README.md` / `Handoff.MD` / `Review.txt`.
- [x] **8.5. Procedural Sound System & Expanded VFX**
  - Add real-time pure-Rust audio output and procedural spatial sound effects: footsteps, gunshots, bullet cracks/impacts/ricochets, blade whooshes/clangs/flesh cuts, bone snaps, glass shatters, stone/brick collapses, explosions, car engine/exhaust/tire squeal/crashes, and Shrine/Limitless power audio.
  - Add rich VFX: muzzle flashes, bullet impact sparks/dust/smoke plumes, blood mist & arterial jets, explosion fireballs/shockwaves/lingering smoke, car tire smoke/sparks, and Shrine/Limitless visual effects.
- [x] **9. Resting / Sliding Sharp Blade Edge Cuts**
  - When a sharp blade edge rests, presses, or slides against a person (even without a high-speed swing), cut/slit their clothing and lightly score/cut their skin based on edge alignment, contact normal force, and tangential draw distance.

## 4 December, 00:45: next job, the village wake stall

Measured (`--tour` with a ball dropped by the first village building, release build, nothing else running): building the woken house's 1659 stones takes only 22 ms; rebuilding its area's merged mesh takes 171 ms, because `rebuild_areas` (sandbox/src/street.rs) calls `masonry_mesh` again for every building still asleep in that area. Keep each building's dormant mesh (or the area mesh less that building) instead of regenerating it. After the wake, frames ran 110-160 ms for the rest of the run: find out whether that's the 1659 woken bodies or each of the 48 buildings scanning every body every frame in `VillageBuilding::update`. Nothing of this is changed yet.

## 3 December, midnight

On `main`, pushed: wound profiles (each round's yaw depth and breakup, fragments and bone shards; Codex's bugs fixed: breakup by struck speed, the base no longer slowed, fragment seeds and speeds, shard injuries before bleeding), the rocket's casing fragments (Gurney speed, a Poisson count a person capped at three because each costs about a tenth of a second of carving), and village round 4 (48 buildings, merged dormant far buildings; a building waking costs up to about 0.8 s, posts lie flat on the greens).

Merged into `main` at midnight (tests pass): `insides` (bleeding into chest, belly, pericardium, skull, thigh; Codex's version put a healthy person's thighs at infinity through the NO_CRACK slot, never reached the skin mesh, and killed everyone concussed; all fixed; the swelling hasn't been seen in a picture) and `furniture` (finished from Gemini's half: joins on touching faces, opt-in bottom-face plane contacts).

Then (eb26281, pushed): one broken skull in five tears the meningeal artery (was every one), and `sandbox --bleeding` now breaks the femur (an open break) and the skull; the thigh darkens but whether it swells can't be told from the pictures.

`pools` found, fixed and merged (e88f59f, pushed, 00:30 on 4 December): its blood never showed because stains were dropped oldest first at the 700 cap, and a steady bleed lays about 350 drop stains a second, so everything older than two seconds went, pools and bullet holes included. That was on `main` too: now the smallest blood stain goes first (4e37e56). In `pools` the downhill streaks were also never made while the list was full, `merge_pools` used list positions that had gone stale, and the test's own splats covered the result; all fixed, and blood now visibly runs down the test ramp as one streak, soaks into the boards and beads on paint. The "blood updates" timing is clothes soaking (`flesh::soak`), on main too, not the pools.

Codex tells untruths in its reports ("visible in the inspected capture" when nothing was): check every picture yourself.

## 3 December, 22:15

`main` is 244f214, pushed: X-ray round 2 merged, broken bones drawn in their pieces, blunt blows splitting thin skin over shin and skull, gambesons slit by blades they stop, the omentum out first from an opened belly. Codex is running `town` (round 4), `wound` (brief `profiles.md`), `insides` (brief `insides.md`) and `furniture` (brief `furniture2.md`, finishing Gemini's half-done work); outputs are `<name>.out` in the scratchpad and a report in each worktree's `target/`. `pools` (brief `pools2.md`) is still to start. Review each diff and its pictures before merging; Codex has made things up before (round 2's fragments).

## 3 December, 21:25

X-ray round 2 reviewed and fixed before merging: its wound channels were saved in world space (they floated where the person had stood once they fell), so they now sit on the body in the template frame (`Context::on_body`); its fragments were made up (drawn only if a round had already broken on something else, and twice), so they're out until rounds really break up; its per-vertex cut-wall colours dropped the per-pixel tissue layers and the blood film, so they're out and the shader's layers gain the deep fascia instead. The tracer is now the shot's flight in the world. M was both the slashing switch and the health view's "whoever I look at": N now goes round everyone and back.

Antigravity's quota ran out at 20:53 (resets in about 111 h): `furniture` and `pools` stopped half done, uncommitted in their worktrees (about 500 and 730 changed lines). Codex is the only helper; give it those to finish from `furniture.md` and `pools.md`.

Next briefs ready in the scratchpad: `profiles.md` (each round's yaw depth, fragments and bone shards, Fackler's profiles) and `insides.md` (bleeding into the chest, belly, pericardium, skull and thigh, with what it does and shows: swelling, pallor, blue lips).

## 3 December, 21:10

`main` is at the README commit after 572b40e, pushed; `target/release/sandbox.exe` is that build. Landed since 18:00: town round 2, limping, the simple/complex slashing toggle (M), the new lighting (sky, AO, exposure, reflections; contact shadows and AO measured depth wrongly and banded faces, fixed), and wounds that only read the skin near them (blast stall in `--gore` 3.25 s to 0.10 s on a quiet machine; timings taken while helpers compile are useless).

Running:
- `town` (Codex, brief `town4.md`, report `town4.out` in the scratchpad): round 3 (dormant far buildings, cut gables, pitched roofs) is committed on the branch but not merged: the village is bare grey ground, one roof is broken, gables still stepped, its tests are missing. Round 4 fixes those.
- `xray` (Codex, brief `xray2.md`, report `xray2.out`): round 1 (overlay drawn this frame, bones solid, fracture marks, tracer toggle, blunt bruising) is committed on the branch; round 2 adds the `--xray` picture mode, bullet channels with temporary cavity, yaw and fragments, the side figure from the pose, layered cut walls, blunt breaks by type and torn organs. Tracer key must not be X (X drops).
- `furniture` (Gemini, conversation 93bf668d), `pools` (Gemini, conversation badec792): reports in each worktree's `target/`.

Next for gore: internal bleeding that shows (thigh swelling, haemothorax stopping a lung), skull fractures bleeding into the brain, fragments from cased charges, the neck crumple.

## 3 December, 18:00

`main` is at 750a6b5, pushed, and `target/release/sandbox.exe` is that build. Since 16:55 it has: the new car bodies (Gemini's `car-shape`, merged), hands pressed on wounds slowing bleeding, and the house fix. Opening a door used to wake three whole houses and tear them apart (sole plate across the doorway, frame not nailed down, furniture inside the walls): 88 ms a physics step, 10 fps, the street in slow motion. Now `World::drop_cut_loose` wakes only what stood on a lost support, and the tour's physics went from 38.6 to 24.4 ms a frame. 172 engine and 72 physics tests pass, clippy clean.

Still running, each in its own worktree:
- `light` (`..\GLengine-light`): the shaders and `crates/render/src/sky.rs` are written and committed (6f88dc6): sky from Rayleigh/Mie/ozone scattering baked to a texture plus nine SH terms for ambient, clouds and cloud shadows, a straight-down shadow map giving how much sky each point sees (interiors dark), half-size SSAO with a 4x4 blur, metered exposure, reflections from last frame, lacquered car paint (`Surface::Paint`). Codex is wiring `renderer.rs` to them (brief in the scratchpad `light2.md`, report `light2.out`). Review its diff, look at tour and portrait pictures, check its GPU times (budget: under 4 ms more a frame), then merge.
- `town` (`..\GLengine-town`): Codex's second round (brief `town2.md`, report `town2.out`): `masonry_building` with real terrace/shop/pub/church/garage shapes, kerbs, flagstones, fields and hills to the horizon, readable signs. Review and merge.

- `furniture` (`..\GLengine-furniture`, Gemini flash, conversation 93bf668d): furniture that comes apart when woken. Report: `target/furniture-report.md` there.
- `limp` (`..\GLengine-limp`, Gemini flash, conversation b1eb3a19): a hurt leg makes a person limp. Report: `target/limp-report.md` there.

Next after those: clipping, stiff people, hair, hitches at blasts; driving numbers and rear side panel crash damage; then Shrine and Limitless in the test tools.

## Cars: the plan
Numbers, formulas and sources are in `RESEARCH-CARS.md` (tires and suspension, then powertrain, brakes and aero, then crash and damage). Every value is tagged found, derived or estimate: keep the tags' meaning in comments for guesses. No maker's names in the game or code: call them the hatchback (car A there) and the roadster (car B).

The car today (`crates/engine/src/car.rs`) is 85 rigid parts on welds, with ball wheels. Keep its parts, their names and their joints: they're what breaks. What changes:

1. **Model** (`crates/engine/src/drive/`: `tire.rs`, `suspension.rs`, `powertrain.rs`, `brakes.rs`, `mod.rs`). Plain maths on numbers, no `World`, no `Context`: given the body's velocity and turning, the ground under each wheel and the driver's controls, it gives the force and torque on the body and moves its own state on (wheel spin, wheel height, engine speed, clutch, temperatures, wear, fuel). Magic Formula 6.2 with combined slip, relaxation length, load, camber and pressure; 3-node tire heat, wear, flat spots; springs, two-slope dampers, bump stops, bars, camber and toe with travel, steering geometry; torque curve, friction, flywheel, clutch that slips and heats, gears with real ratios and shift times, stall, limiter, open and limited-slip differentials; discs that heat, fade and cool, ABS and traction control that can be turned off; drag, lift and side force with yaw. Steps at about 1 kHz. Tests drive both cars on a flat plane with a small integrator and check the validation targets in the research (0-100, 100-0, top speed, skidpad g, understeer, roll per g, coastdown), with the result printed.
2. **Rigid groups** (DONE, commit 74c98f6: `World::bind`, `unbind`, `take_let_go`, `step_with`, tests in `group.rs`; binding again after a crash is left to `car.rs`) in `crates/physics`: bodies that share one solver body while they're solid together, each keeping its own shape for collisions, so a car that isn't being hit is one stiff thing and costs one body. A hit that would bend it lets the group go *before* that step is solved, with every part's velocity right, and its joints do the rest; once nothing's yielded for half a second the parts are grouped again as they lie. Also a hook that runs each solver substep, to apply the model's forces.
3. **Joining them** in `car.rs`: the wheels stand on rays across and along the tread, so kerbs and edges are felt; the model's forces go to the group, or to whichever part the suspension's mounted on once it's come apart. Controls: steering that moves at the speed hands do, throttle, brake, clutch, gears by hand or automatic, handbrake. A HUD with speed, revs, gear and temperatures, a chase camera and the driver's eyes.
4. **Damage that changes how it drives**: a mount that's moved changes that wheel's toe and camber; arms and rods bend and part; tires burst and come off rims, rims bend; a holed radiator loses water and the engine cooks, a cracked sump, gearbox, rack, brake lines, fuel leaks, battery; panels that rub.
5. **Looks**: body curves, gaps, lamps with depth, interior, rims and tires good enough close up. Then skid marks, tire smoke, dust, sparks, and sound.
6. **A track** and `sandbox --drive <dir>`: runs every validation target in the real game and prints a table against real cars, with pictures.

## Rules
- Rust only (shaders in WGSL). No new dependencies without a reason. Match the code around you. Say what a maths choice is and why in a line or two. No mention of AI tools in the repo, no CLAUDE.md or AGENTS.md.
- Files use CRLF. Build small pieces. Never say something's tested unless you ran it.
- Before finishing: `cargo test --release --workspace` and `cargo clippy --workspace --release --all-targets` clean, and take out every debug switch you added.
- Look at pictures, don't guess: `--wounds <dir> [name]`, `--portraits <dir>`, `--gore <dir>`, `--wreck <dir>`, `--play <dir>`. A hidden window (`Start-Process -WindowStyle Hidden`) still takes pictures. Use a timeout, and only stop a process you started (check its PID and command line; I may be playing).
- Timings: compare old and new builds in turns, three runs each. The laptop slows down when it's hot and single runs mislead.
- I play `target\release\sandbox.exe` through `Sandbox.lnk`. Build your own work into another target folder, and rebuild mine when it's tested and not running.
- Put unfinished work in the README. Don't push unless I say so.

## Who's on what (2026-12-03, late morning)
- Pushed to GitHub up to 56086cd (cars 1 to 4, roadster, track, the four numbers). Since then, local on `main`: whole necks, two shadow maps, skin light.
- Codex (gpt-reserve), in `..\GLengine-drive`, branch `drive-model`, uncommitted: the slalom driver and the hatchback's idle sprint. Review it, run the tests, commit there, then merge `main` and fast-forward.
- Claude, in this folder on `main`: gore. Pictures before and after with `sandbox --wounds`, `--portraits`, `--gore`. Order: (1) flying blood near the camera looks like red confetti, (2) dead bodies lie with arms in the air or arched back over folded legs, (3) see-through gaps like the .50 forearm, (4) blood that dries on skin and cloth, (5) faces still look like mannequins.
- To measure when the laptop's quiet: the second shadow map seemed to cost about 2 ms a frame in `--gore`.
- Review.txt: 11 of 13 are fixed. Left: 5 (`Flesh::carves` grows without end) and 6 (`Flesh::wet` looks at every triangle in one box round all the blood).
- Cars, after that: plan 5, looks, skid marks, smoke, sparks, sound.
- The cannonball test in `human.rs` has a wall-clock limit (0.25 s a step) and can fail when the laptop's busy: run it alone before believing it.

## 4 December, evening
- On `main` (see the README entry "Cut faces, blood as a stream, blade depth" and its leftovers): layered cut faces in `gbuffer.wgsl`, an artery's blood as a stream with wall stains that run (`gore.rs`), blade depth from the drawn skin (`flesh::blade_reach`, `Context::chop`, `Flesh::scratch`). 260 engine tests pass, clippy clean.
- Next, in this order: the stalls when a wound opens (`Flesh::show`: `open_skin`, `reindex_skin`; `come_apart`), the game's own swings graded from the skin (`items::swing`), wound interiors that still go dark, the wall pattern of an arterial spurt, then flaps and organs leaving the body, reactions and dying, glass and metal.
- Unfinished and uncommitted, each breaking one existing test: `..\GLengine-react` (reactions and dying), `..\GLengine-shatter` (glass and metal); `..\GLengine-flap` is hardly begun. Their briefs are in `target\research\brief-react.md`, `brief-shatter.md`, `brief-flap.md` with the shared rules in `codex-common.md`.

## Active now (4 December, later): where the nine-item request stands

All of this went in with 8a97675 and is on GitHub. Scratch notes, pictures and each helper's output are under the session scratchpad (`...\scratchpad\<helper name>\`); `scratchpad\RULES.md` is the brief every helper works to, `scratchpad\buildings\bond-notes.md` is the masonry handover.

Done, with tests and pictures looked at:
- **7. Ragdolls.** Standing people are still (0.000 m/s residual, head within 0.5 mm over 6 s), sway and come back from a shove (2 cm light, 8 cm firm, a step for a hard one), and knocked-out or dead bodies are asleep within 2 s. Causes found and fixed: `collide.rs` `plane_hull` kept points up a round hull's sides and dropped the touching ones, so everything round rocked on the ground plane for ever; the thighs' hulls overlap 4 mm at the crotch and fought the hips (flesh now has a `give`, `Body::give`); the previous helper's balance had dead zones (a 6 cm rock at the head, for ever) hidden by wiping every velocity each frame (both gone: plain damped control, ankles keep a planted foot flat); standing bodies fell asleep and woke with a kick every 2 s (anyone balancing is kept awake; `met` is cleared when everything sleeps). A person's limbs collide with each other inside their own group (`Body::collides_in_group`) while what they hold passes through them. Tests at the bottom of `human.rs` (`left_alone_they_stand_quite_still` and the four after it) and in `collide.rs`.
- **1. Buildings.** Intact mortared masonry is one rigid group until something breaks it (`bond()` in `structures.rs`, `World::bind_bonded`). A 4 m half-brick wall: 0.001 mm left alone, under 0.02 mm with 300 N leant on it, one brick out to a 900 J hammer in lime and in cement, a car through at 10 m/s, a ragged hole from a cannonball. The whole town woken stands still (`the_whole_town_woken_stands_still` in `street.rs`). Buildings have floors, stairs, doors, furniture and lights. It blew up at first because the town's builders put things inside each other (1,796 overlaps) and because fragments were mortared to a rigid group; overlapping things now pass through each other instead of being thrown.
- **3. NPCs.** 18 walkers on the street, 7 armed; they go round walls and cars, carry weapons at their side, freeze then flee or fight at a bang. "armed walker" and "hostile walker" in the Tab panel's WORLD (not clicked by anyone yet). `--parade <dir>` takes pictures.
- **8. Powers.** Shrine and Limitless in the Tab panel's POWERS column; `[` and `]` switch, I toggles Infinity, Z jumps. They cut with real slices (`Context::slice_object`). `--powers <dir>` takes pictures.
- **2 (camera).** The player's own head is hidden from the first-person camera and still casts a shadow. `--play <dir> head` takes the views.
- **8.5. Sound and effects.** `Context::sound`, `play_sound`; gunshots, impacts, ricochets, blasts, blade and bone, glass and masonry, hard knocks, cries, car engine and tyres, footsteps on each foot landing. Fireball, smoke, shock ring, muzzle flash, splinters, blood mist. Nobody has listened to it: the helpers can't hear.
- **6. Cars.** All three take a 14 m/s barrier hit with 0.4 to 0.6 m of crush, the cabin whole and about 3 m/s rebound. Bodies are drawn from station tables of each real car's profile (`car/body.rs`, tested). Drive table in `scratchpad\cars\drive8\table.txt`. `--cars <dir>` takes twelve views and a crash of each.
- **5. Lag (part).** Resting-body tree rebuilds, contact-event lookups, bullet holes batched per step, glass cut tests in parallel. Limb-against-limb collision costs nothing extra now (no close look at soft pairs that aren't pressing).

Also done since (all uncommitted, tests named are in the tree):
- **Town layout.** `nothing_in_the_town_is_built_inside_anything_else` in `sandbox/src/street.rs` measures every pair: 2,665 built into each other at the start, 5 now (3 door frames in the terrace's brick front and 2 lintels in the church tower, from the wall builder in `structures.rs`; the test names them and fails on anything else). `road_piece` no longer turns the ring roads 90 degrees. One list of footprints (`keep_out()`) keeps hedges out of buildings.
- **Wall specks.** The dark dots on walls were the sides of each stone showing black beside mortar sunk square 3.5 mm behind the face. `meshing::masonry_mesh` now slopes the pointing back from the unit's edge (one hull, unit on the open faces, mortar on the rest).
- **Blade edges (9).** `items::edge_contact`, `flesh::edge_depth` and `press`: a sword lying edge down slits the shirt and scores the skin 0.5 to 3 mm, leant on or drawn it cuts over 5 mm, the flat cuts nothing (`a_sword_*` tests in `items.rs`).
- **Slashes and thrusts.** A chop looked for whoever it meets along 9 lines 10 cm apart, so a forearm across the blade sat between them until the edge was inside it and then nothing was cut: now every 2.5 cm (`items::swing`). A thrust's point arrived about 14 cm to the sword-hand side of the mark: it's steered onto the line now (`player.rs`, by `THRUST`). `a_click_cuts_whoever_is_in_front` passes unchanged.
- **Wound stalls (rest of 5).** Every wound re-indexed all 107k skin triangles (60 ms a time, six or more a gunshot): `flesh::reindex_skin` moves only what changed. Hair tufts are placed in parallel. Measured on a busy machine: a gunshot 140 to 400 ms before, 13 to 45 after; first skin build 250 before, 50 to 80 after. Left: a gunshot's carves at about 3 ms each, `soak` up to 17 ms, `held.damage` in `cells.rs` 36 ms on one first cut.
- **Shaders round 2.** Car paint smooth (flake fades by pixel size), hair and slate surfaces, the cars' ground, and `Renderer::reclaim` replaced by a free list so replacing a mesh writes only that mesh.

Still running when this was written:
- **Powers**: `powers::tests::a_steep_cut_lets_the_upper_part_slide_off_and_a_shallow_one_does_not` (a cut wall has to split into two rigid groups along the cut).
- **Skin and cloth clipping (4), wound detail**: white specks out of skin near wounds, spikes on sleeve and collar edges, a crack in the back skin at the armpit, eyelash and nape-hair specks, cut cloth with no thickness, `--wounds` near cameras missing the wound. Two helpers got nowhere with these; fault list and pictures in `scratchpad\clip\`.

Not started or left:
- The idle town's frame time, measured with nothing else running (`--tour` prints it at the end; the last run, with builds going, said people 2.9 ms, physics 22.8, skin 17.0, drawing 12.1 a frame over 229 frames, much of it the first second). A person awake is about 0.1 to 0.2 ms a physics step by `world.step` alone.
- Blades start cutting at the collider hull, which stands 8 to 27 mm off the drawn skin in places, so a shallow cut can stop short of the skin.
- Cars: roadster windscreen pillar too wide, coupe boot slabby, lamps plain; roadster and coupe slalom short (57.8 and 58.0 mph).
- `interior::tests::a_floor_with_most_supports_gone_sags_and_comes_down` was flaky in the full suite.
- Nobody has listened to the sound.
- Then: `cargo test --release --workspace -- --test-threads=4`, clippy, fresh `--tour`, `--wreck`, `--gore`, `--portraits`, `--cars`, `--powers` pictures, README's roadmap section (its controls and picture modes are already updated), and the user's `target\release\sandbox.exe` rebuilt when they're not playing.

## 5 December, evening: smoother gore, the woman's figure, destruction

Branch `gore-and-graphics`, local commits, nothing pushed. The session that took this request ran out of room at 17:15 ("Prompt is too long"); its two helpers kept running and finished, and their work was checked (pictures, code, tests) and merged by the next session. Worktrees `bodies`, `smooth` and `destruction` under `.claude\worktrees` hold the branches.
- **Woman's figure** (e3b0566): the first match to the user's reference counted her hair bun in her height, so every target was 4% low and her waist and hips 3.5 cm low. Measured from crown to sole and redrawn: waist 0.13 of her height across at 0.66, hips 0.21 at 0.52 to 0.54 rising straight from it, lower trapezius, calves full under the knee, breasts about 550 mL. Sheets in `target\measure\ideal10`. Left: shoulders (skeleton, shared by everyone) about 1.4 cm a side wider than the reference; feet apart where it has them together.
- **Smoother gore** (merged in dbeb6b9): the grain was the dither (now after encoding); a card of its own supersamples four to a pixel at the 1280x720 window, capped at 2560x1440 samples for bigger windows; procedural detail fades out before it's two pixels. Sheets in `target\w-smooth-shots\sheets`. Left: wound stair-steps from the walls' 2.6 mm grid (polygon bullet holes, pale zigzag on lower lips).
- **Destruction** (merged in b47ae4b): five causes of a hit house staying awake fixed in `crates/physics`, through-stones judged along their wall, `--wreck` repeatable. `--shoot` about 39% quicker, 3,707 bodies awake at the end against 206; `--wreck` physics a frame unchanged (rubble contacts). Left in the README: a blow still wakes the whole building for 0.6 s, debris jitters awake, frame and stone are separate pieces, flung things don't lose spin, glass and sheet metal not started.
- **Later that evening** three sessions took those leftovers and merged into `gore-and-graphics` (c4dd0aa, game rebuilt 21:28; tests and clippy clean on the merged result):
  - Wound walls curved through their corners (`Flesh::curve` in `carve.rs`) and lips wet over the cut's edge (`gbuffer.wgsl`). Walls have nine times the triangles; timed on a busy machine with no rise seen, laptop untimed. Sheets in `target\wall-smooth\sheets`. Left: small holes deep in a 5.56's track, a corner in the 9 mm chest entry's skin cut, gash walls stepping where fat meets muscle, crease crackle, eyebrows, stepped shadows on skin.
  - A woman's own skeleton (`human::stance`): shoulders 1 cm in a side, forearms 4 degrees further out, knees and feet together; her walking and her steps to catch a shove fixed (a man now stays up at 1.3 m/s too). Sheets in `target\measure\ideal11`. Left: her shoulders and upper arms 1.3 and 1.9 cm a side wider than the figure's.
  - Destruction, second pass: a blow wakes only what it cuts out, jointed debris stiffens into one piece once slow, the air slows spin; `--wreck` physics 62-69 down to 36-43 ms a frame. Sheets in `target\w-upbeat-runs\sheets`. Left (plans in the README): frame and stone as one piece, glass, sheet metal; the rocket's frame in `--wreck` (211-222 ms), `--shoot`'s worst frames, frame pieces on nails and roof debris still rattling, furniture hit over 100 J coming apart whole.
