# What's left, and the order to do it in (4 December)

Not for committing (like `Handoff.MD`). Written after pulling `main` up to 1888aa9. Sources: the README's
"Where we're at" leftovers, `Handoff.MD` (the "4 December, evening" entry is the newest), `Review.txt`, and
the code itself where a note could be checked.

## Where things stand

- `main` is level with GitHub. `cargo check --workspace --all-targets --release` passes. The full test
  suite has NOT been run on this laptop since the pull (README says 260 engine, 91 physics, 10 sandbox, 8
  renderer).
- Every stage below works to the rules in `Handoff.MD` and `TEMPORARY INFORMATION.md`: fix the engine, not
  the test scenes; look at pictures; time old against new in turns, three runs each; build into
  `target\w-<name>`, never the played `target\release`; nothing pushed unless asked.
- Routine work (diff review against the style rules, greps, picture runs) goes to small-model helpers;
  the physics and the wound code stay with the main session.

Three things the notes get wrong today:

1. **The village wake stall is already half fixed.** README line 275 and Handoff "00:45" say
   `rebuild_areas` regenerates every sleeping building's mesh. It doesn't any more: it appends
   `cached_opaque` / `cached_glass` (`sandbox/src/street.rs:376`), and `VillageBuilding::update` asks the
   tree (`query_aabb`, street.rs:454) instead of scanning every body. What's left is to measure it again.
2. **The three unfinished worktrees aren't on this laptop.** `..\GLengine-react`, `..\GLengine-shatter`,
   `..\GLengine-flap` and their briefs in `target\research\` don't exist here; they were never committed,
   so they're on whichever machine wrote the evening entry, or gone.
3. **Handoff.MD's "Priority Master TODO" is all unticked and "Nothing is committed" is stale.** Nearly all
   nine items went in with 8a97675.

## Stage 0: tidy up and get a baseline (do first, about half a day)

- [ ] Handoff.MD: tick the master list against the README, drop the "Nothing is committed" paragraph, put
      the three corrections above in.
- [ ] README: rewrite the village item (line 275) to what the code does now.
- [ ] Full suite on a quiet laptop:
      `$env:CARGO_TARGET_DIR='target\w-check'; cargo test --release --workspace -- --test-threads=4`, then
      `cargo clippy --workspace --release --all-targets`. Run `a_floor_with_most_supports_gone_sags_and_comes_down`
      (interior.rs:1000) ten times alone to see whether it's still flaky.
- [ ] Timings, three runs each, nothing else running: `--tour`, `--gore`, `--wreck`, `--wounds <dir> blade_slash`.
      These numbers decide the order of stages 1 and 5, so write them in the README.
- [ ] Yours to decide: two helper worktrees from 1 December under `.claude\worktrees` (182 commits behind
      `main`, one with 8 uncommitted files), a leftover `git stash` holding the Handoff notes that are now
      back in the file, and whether `Run Sandbox.bat` should be tracked.
- [ ] Yours to do: bring `GLengine-react`, `-shatter`, `-flap` and `target\research\brief-*.md` over from
      the other machine if they still exist. If not, stage 4 starts those again from the README's description.

## Stage 1: the stall when a wound opens (Handoff's next job)

Numbers from the README, taken while other builds ran: a slash 67 ms, a chop 134, a head coming off 0.6 to
0.8 s (fifteen wounds at 7 to 55 ms of `Flesh::show` and up to 20 of `come_apart` each).

What the code does (`crates/engine/src/carve.rs`, `flesh.rs`):
- `show` (carve.rs:768) copies all ~107,000 skin triangles so `reindex_skin` (flesh.rs:975) can compare
  every one, before and after, to find the few that moved.
- `open_skin` (carve.rs:655) reads only binned vertices near the wound, but still makes two flag lists and a
  values list the length of the whole skin, and walks every triangle to pick out the near ones.

How:
- [ ] Test first, in flesh.rs: `the_skin_index_after_wounds_matches_one_built_from_scratch`. Cut, shoot and
      smash one person, then compare `skin_bins` with a `SkinBins` filled fresh from `triangles`. It should
      pass today; it's what keeps the next two steps honest.
- [ ] `open_skin`: get its candidate triangles from `SkinBins::inside(carve.low - 0.03, carve.high + 0.03)`
      (flesh.rs:956) instead of the full walk, and key the flags and values by the near vertices only.
- [ ] `open_skin` returns the triangle slots it changed (taken out, moved in by `swap_remove`, added);
      `reindex_skin` takes that list, and `show` and `follow` stop cloning the triangles.
- [ ] Time `come_apart` (carve.rs:1030) and `blade_reach` (flesh.rs:1536) by part before touching them.
- [ ] `Review.txt` 5, 6 and 7 are on the same path. Check each against today's code, fix or strike off:
      5 (`carves` only grows; there's a 96 cap for carves that open nothing at carve.rs:960, but `shoot`
      still records empty ones), 6 (`soak`, flesh.rs:2372, up to 17 ms), 7 (`notches` only grows).
- [ ] Done when, in turns against the old build: `show` under 5 ms of a slash (13 now), a head off under
      0.3 s, `a_click_cuts_whoever_is_in_front` and the `a_sword_*` tests unchanged, `--wounds` pictures
      the same as before. The 5 ms and 0.3 s are my targets, not measured limits.

## Stage 2: the game's own swings cut from the skin

`items::swing` (items.rs:581) still works a chop's depth out as `0.5 * weight * speed^2 / (CUT_WORK * across)`
from where the collision hull was met, 8 to 27 mm off the drawn skin. `Context::chop` (context.rs:882)
already uses `flesh::blade_reach`. When swings were switched over, a click only cut forearm skin.

- [ ] Print energy and force for a click's swing beside the `blade_chop` case's. The gap is either the
      weight behind the edge (`ARM_BEHIND`, two hands) or the speed the edge has reached when it lands.
      Put it right where it's wrong; don't soften `blade_reach`'s tissue costs to suit.
- [ ] Then `swing`'s chop and draw branches call `blade_reach` with `holder`, and the hull reckoning goes.
- [ ] Tests: the existing ones unchanged, plus `a_full_swing_at_a_forearm_reaches_bone_and_a_tap_only_scratches`
      in items.rs. Pictures: `--wounds <dir> blade_tap|blade_draw|blade_slash|blade_chop`, and `--play`.

## Stage 3: what a wound looks like (pictures decide, `--wounds` and `--anatomy`)

In the README's order of how bad they are:
- [ ] The middle of a real wound is dark red with black speckle and no readable muscle; the dermis along the
      top rim is broken (`gbuffer.wgsl` cut-face painting against the walls `carve.rs` makes at `FINE`).
- [ ] An artery on a wall leaves one straight band instead of stains in a wavy line with an arc a beat
      (`Gore::land`, `Gore::run_down`); the stream kinks when the person lurches (`Gore::jet`).
- [ ] Light cuts: thick red lips and a long trickle; a scratch doesn't bead.
- [ ] Cut faces don't dry: the shader needs each wound's age.
- [ ] Then the schematic organs, bone's cortex and honeycomb, bowel drawn by the same painting.

## Stage 4: things that leave the body, and how people react

Depends on stage 0's answer about the missing worktrees.
- [ ] Reactions and dying: shock by blood lost, crawling, agonal breathing, posturing, pain faces. It broke
      `a_hand_goes_to_a_chest_wound` (mind.rs:335): that test stays as it is.
- [ ] Skin flaps and parts hanging by skin; stomach, colon, lung and brain leaving the body.
- [ ] Glass that keeps breaking, sheet metal that tears. It broke `a_dent_goes_as_deep_as_its_pushed_and_creases`
      (meshing.rs:602): same rule.
- [ ] The 9 mm round through a hand that goes on to break both femurs (a bug, small, could go in stage 1).

## Stage 5: frame rate

- [ ] `--gore` is 7 to 8 frames a second. The biggest single cost is the whole skin drawn again in seven
      frames out of ten while anyone bleeds (23 to 29 ms): upload only the vertices that changed.
- [ ] `--wreck` physics is 90 to 98 ms a frame against 55 before the December pass. Find the commit:
      `git bisect` between the town pass and 8a97675 with `--wreck`'s printed timing as the test.
- [ ] The idle town with its 18 walkers: measure (stage 0), then decide.

## Stage 6: people close up

Collar spike and crumpled back collar, the fold behind the armpit, lower-lash dots, stepped shadows on
skin, cut cloth with no thickness (`drape.rs`, `cloth.rs`, `flesh.rs`). Two helpers got nowhere with these
on 4 December, so this one stays with the main session, one fault at a time, each with a `--portraits` or
`--wounds` picture before and after.

## Stage 7: cars

Roadster windscreen pillars too wide, coupe boot slabby, lamps plain (`car/body.rs` station tables); the
slalom is 58 mph against 66 to 70 for the roadster and coupe (`--drive`). Then the README's car leftovers:
ball wheels while parts are loose, belted-driver crash, fuel leak, getting in and out.

## Only you can do these

- Listen to the sound (nobody has).
- Click through "armed walker", "hostile walker" and the POWERS column in the Tab panel.
- Play it and say what's wrong: two-handed weapons that stay in guard, anything else.

## Not planned here

Somerset terrain, weather, joint-torque balance and walking (SIMBICON), glTF import, convex decomposition,
doors that latch, furniture that comes apart when woken, people who can't be removed once spawned, the two
church-tower lintels. All still listed in the README; each wants its own plan when its turn comes.

## One thing to settle

`Handoff.MD` says the first game is a racing game, so cars come first. The README says it's a medieval
Somerset fighting game, and the newest handoff entry is all gore. This plan follows the newest entry (gore,
then frame rate, then cars). If cars should come first, stage 7 moves up to follow stage 1.
