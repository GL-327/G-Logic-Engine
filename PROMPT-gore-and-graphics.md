# Prompt: make the gore and the graphics as good as they can be

Paste everything below the line into a fresh session opened in this folder. Not for committing.

---

You're taking over GLengine in `C:\Users\Gathe\Desktop\GLengine` (`main`, level with GitHub at 3e809c5). It is a Rust physics and rendering engine with a sandbox: people with full anatomy who can be cut, shot and blown apart, in a small Somerset town. I want the gore and the graphics to be genuinely excellent close up, not "better than yesterday". Read `Handoff.MD`, `TEMPORARY INFORMATION.md` (style rules, binding) and the README's "Where we're at" section before anything else; the README's leftovers are the honest list of what is wrong today.

## Why the last attempts fell short

On 4 and 5 December two rounds of wound work and one of surface work went in. Each made a small, real gain and none got close. Three reasons, and they matter more than any single fault:

1. **Nothing could be compared.** `--wounds` pictures differ run to run (skin tone, where blood runs) because `Context`'s seed comes from the clock (`crates/engine/src/context.rs:576`) and the sandbox can't set it. Before and after were judged by eye on different people.
2. **Symptoms were patched in the shader while the limits are in the geometry and the data.** The skin mesh is 9 mm on the body, 5.5 mm on the head and 4.5 mm on hands (`flesh.rs:27-31`); tissue cells are 6 mm (`cells.rs:10`); wound walls are faces on a 2.6 mm grid (`carve.rs:374`); blood on skin is one number per skin vertex that the shader thresholds with noise (`blood_over`, `blood_runs` in `gbuffer.wgsl`). A rim can't be cleaner than the grid it is built on, and a trickle can't be smoother than the vertices carrying it.
3. **There are not enough pixels, and they are not stable.** The scene is drawn at three-quarters of 1280x720 on the target laptop (Intel UHD 620, `renderer.rs:591`) and scaled up; a muscle bundle is two pixels wide. The only anti-aliasing is an FXAA pass added on 5 December; there are no motion vectors, so nothing accumulates over frames.

Also know this: on a quiet laptop `--gore` already runs at 7 to 8 frames a second (clothes and skin 23 to 29 ms, physics 21 to 25, drawing 18, blood 10 to 12). There is no spare time to spend. Anything added has to be paid for, and asking the graphics card for pass times loses the device on this machine, so cost has to be measured another way.

## What I want you to do, in this order

**1. Make it measurable first. Nothing else until this works.**
A way for picture modes to fix the seed (one small setter on `Context` is fine), so the same command gives the same picture twice. A fixed set of close-up cases at a stated scale: each wound type in `sandbox/src/wounds.rs` at a distance where the wound fills a third of the frame, plus `--anatomy`, `--portraits` and two town views. A script that puts before and after side by side at true size and at 4x. A frame-cost number that works on this laptop: a fixed camera and scene run for a few hundred frames with the average and the worst frame printed, run three times in turns against the old build.

**2. Write down what "right" looks like, then show me before building anything.**
For each thing below, a few lines saying what a real one looks like and what picture will prove it, drawing on `RESEARCH.md` (tissue, blades, blood, vessels, wound ballistics) and on forensic and surgical descriptions where it is thin: a fresh incised wound (gape along the skin's tension lines, clean everted edges, dermis, lobules of fat that bulge, fascia, muscle that retracts); a laceration; an entry and an exit wound; an amputation's face; blood as a film, a run, a bead, a pool, a soak, a smear, and each of those an hour later; an arterial pattern on a wall; skin, eyes, lips and hair in daylight and in shade. Say for each how far today's picture is from it. This list is the definition of done, so I'll read it and change it before you go on.

**3. Then the structural work, most visible first.** My reading of the causes; check each against the code and the pictures before trusting it.
- *Wound geometry.* Put wall vertices on the wound's true surface rather than the grid (`Carve::clears` looks to give a distance already), take normals from that surface, and make the walls' top row share the skin's cut edge so there is no crack or collar: the pale line still left round wounds is that seam. Give the skin's cut edge its real thickness and let it gape by how the skin is stretched there. Split skin finer round a wound the way `Flesh::wet` already does round blood.
- *Light inside a wound.* Today walls are lit by `Wall::open`, a guess that knows nothing of the room. Work out each wall vertex's view of the opening when the wound is made (a few rays inside the cavity, on the threads that already build walls) and light it by what reaches the wound's mouth.
- *Blood on skin.* Carry thickness, not just presence, at a finer scale than the skin mesh, and shade by it: colour by depth of film, a raised edge from the thickness gradient, gloss that goes as it dries. Blood on skin already dries (`Flesh::dry_blood`), but cut faces have no age in the shader, so they never dry, clot or darken.
- *Blood in flight and on walls.* The README's leftovers: streams that kink, one straight band on a wall where there should be an arc a beat, spines that are too regular.
- *Soft tissue.* Every piece is rigid, so nothing bulges, sags or hangs. A soft patch round a wound only, bounded in cost, for lips, flaps and fat.
- *Stable pixels.* Motion vectors (static things from depth, rigid bodies from last frame's transforms, people from last frame's bones, which `Renderer::set_bones` already receives) and then accumulation over frames with the camera jittered. That is real supersampling of a three-quarter-scale picture and should do more for "smooth" than anything else here; keep FXAA as the fallback and measure both.
- *Skin and faces.* Diffuse light on skin is a blur standing in for scattering (`lighting.wgsl`, by `brdf`): try a pre-integrated skin term, which costs a lookup. Stepped shadows on skin, grain in the ambient occlusion, sparkle on wet surfaces (widen roughness by how fast the normal changes).
- *The world.* Black dashes in grass are real blades built very dark (`crates/engine/src/outdoors.rs:202-217`). Mortar lines are thin geometry.

**4. Two quality levels.** The laptop has to stay playable; "perfect" may not fit on it. Tell me what frame rate the laptop level holds in `--gore` and in the town, and let a better card run everything at full resolution. Ask me for the floor if I haven't given one.

## How to work

- One fault at a time: picture, cause found in the code, fix, the same picture again. If the picture didn't change, the cause was wrong: say so and take the change out. Three of yesterday's hypotheses were wrong and only measuring showed it.
- A fix has a physical or anatomical reason, written in a line or two. No constants tuned until it looks right, no softened tissue numbers, no changed test expectations without asking me.
- This is an engine: fix the wound, blood and rendering code, never the sandbox's scenes.
- Use helpers for the building and picture-taking, a cheaper model for routine work and a strong one for shaders and physics; two that edit the same file go one after the other, or one in a worktree. Look at their pictures yourself before believing a report.
- Before calling anything done: `cargo test --release --workspace -- --test-threads=4` and `cargo clippy --workspace --release --all-targets` clean, no debug prints, the README's leftovers updated with what is still wrong. Build into `target\w-<name>`; rebuild my `target\release\sandbox.exe` only when it's tested and I'm not playing. Don't commit or push unless I say.
- Sound is switched off on purpose (`crates/engine/src/lib.rs:189`). Leave it.

## What I want back first

Step 1 working, shown by the same picture taken twice and matching, and step 2's list with today's pictures beside it. Then stop and let me read it. After that, work through step 3 in the order I agree, and after each item send the side-by-side, the cost in milliseconds, and what is still wrong, plainly.
