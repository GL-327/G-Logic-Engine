# Handoff, 25 December 2026, 05:10

This takes over from `HANDOFF-25-December.md`, which still has the older history. Every request, word for word, is in
`target\night\NIGHT-LOG.md`.

## On the game now
`gore-and-graphics` at **cdff403**, built into `target\release\sandbox.exe`. The version before it is `target\play\sandbox-before-0409.exe`.

New tonight: **big blasts don't freeze the game any more.** All 609 tests, clippy and the start check pass. Timed against the old version, two runs each unless it says:

| scene | frames over 33 ms, before | after |
| --- | --- | --- |
| 5 kg in an aisle | 4 and 2 | 0 and 0 |
| a car into a shop front | 17 and 27 | 2 and 1 |
| 5 kg by a shop front | 191 and 186 | 154 and 45 |
| a rocket at a front (7 runs each) | 0 to 1 | 0 in four runs, then 2, 6 and 7; the usual frame's about the same |

5 kg by a shop front is still slow: its worst frame is about 85 to 115 ms. The rocket's odd slow frames want looking at too.

## Not on the game yet

### 1. Arms bug out with a machete. The user asked for this first. NOT FOUND YET
Branch `claude/arms` e8336e7, worktree `agent-a7d3f07d4991e7359`. It's the game plus a scene and a measuring test, with no fix.
- Pictures: `sandbox --hands <dir> "swung past"`. A sheet of them is at `target\night\tools\machete\sheet.png`.
- Numbers: `bash target/night/tools/grab.sh tmp_arms` runs 5 weapons in 9 situations. `tmp_arms` is a measuring tool: take it out, or turn it into a real test, before landing.
- What was seen:
  - The hand and blade leave the view in the middle of a swing and come back.
  - The right wrist turns 104 to 119 degrees with every weapon. That counts the forearm's twist as well, so check how much of it is bend.
  - The arms shake more after walking: 3 to 6 rad/s, against 1 to 1.5 stood still.
  - A longsword was dropped while walking and swinging.
- Ruled out in those 45 cases: joints coming apart (3 cm at most) and elbows bending backwards.
- Not tried: hitting shelves or doors, several people at once, hurt arms, crouching, or the `M` slashing with the real mouse.
- `claude/feel-clunk` has two unproved changes to look at. c389f25 stops an arm close to the eye being drawn hollow. d947d26 makes a click during a swing a second blow, but the sledgehammer stopped landing.

### 2. Holding somebody. Works, but some tests fail now and then
Branch `claude/feel` 2ee4721, already joined with the game. Its built exe is `target\night\join\2ee4721\sandbox.exe`.
- G holds and lets go, Q shoves or throws, LMB uses the other hand, RMB puts a blade to the throat.
- Tonight's cure: the blade is rolled over in the fingers so its edge faces them, it waits until it's round in front, and it only cuts what it's meant for. All five holding tests pass on their own.
- **Why it hasn't landed:** in whole runs of the engine tests, a different test fails some of the time. It failed 4 of 5 whole runs with holding and 0 of 4 without.
  - `a_rifle_at_arms_length_hits_whoever_they_look_at` twice
  - `a_click_lands_whatever_theyre_holding` (sledgehammer) once
  - `a_blade_at_their_throat...` once, and 3 of 9 runs of a small set; it was always the dagger
  - `glass_breaks_progressively...` once
- One cause is likely but not proved: `Context::with_hidden` doesn't reset `crowded`, which would explain the glass one. Reset it and run again.
- The rifle and sledgehammer aren't explained. Both were 0 misses in 40 seeds on their own, with and without holding. `target\night\tools\new_diag.exe` and `game_diag.exe` print more when the rifle test fails; `fullruns.sh` runs them in turn.
- Not timed for lag yet.

### 3. Powersets
Branch `claude/powersets` 34c20ef, worktree `powersets` (`POWERS.md`). It has an older holding in it, so merge `claude/feel` into it first.
- **Viltrumite** is written. Its tests compile but have never been run. Look at Strike, Grab and throwing a car again.
- **Superman** (`Kryptonian`): heat vision, freezing breath, strike, grab, thunderclap, x-ray vision, flying. The game compiles with him; nothing's been run or looked at, and he has no tests.
- Play them hidden with `sandbox --sets <dir> Viltrumite` or `Kryptonian`, with `GLENGINE_CLOCK=pictures`.
- Clippy had a few warnings, which `join.sh` counts as failures.
- Then Jean Grey: possessing people, telekinesis, a mind blast, a shield, fire. `Player::from_human` is the likely way to take somebody over. Then many more, a commit each.

### 4. Stronger destruction. The user has asked for this again
Branch `claude/destruction` (worktree `agent-a5ba070ca508c1cf8`, 1 unsaved file). The order of work is in `DESTRUCTION.md`: walls and fronts that fall when nothing holds them up, strength by real pressures, hand tools, then a better fireball.

### 5. The town
- **It's out of date.** The user wants it checked against recent pictures or Google Street View. Look by eye and don't copy the pictures into the game. The old survey is in `target\survey`.
- **Take Hagley Road on past the Esso (127 Hagley Road) to Mary Stevens Hospice.** Check its address and the distance. Stop at the gate: nothing inside it and no patients.
- Nothing's been started on either.

### 6. An inside for every building
Real layouts for shops and public buildings where pictures or plans show them, and a sensible best guess where they don't. Keep a list of which are real and which are guessed. Private houses are typical ones with full insides, not copies of anybody's home.
- Crystal Leisure Centre: `claude/town-crystal` d36179e, worktree `agent-ada7a5968e96d0d56`. The outside's done and the foyer nearly; the test that walks in from Bell Street hits something by the desk. Then the Ryemarket (a draft, `town/ryemarket.rs`).
- Houses round Rectory Road and up Hagley Road.

### 7. After those
- Better picture: `claude/town-looks` ec93d6b (glass and light done), to be joined with the town, then `target\survey\QUALITY.md`.
- Clothes and work uniforms: `claude/clothes` (worktree `agent-a3d7ff602706d0f1e`, 17 unsaved files).
- Sound: `claude/sound` (worktree `agent-ab0cfbf43b3ae8723`, 18 unsaved files). Download nothing until the user says yes to the four sets in the log.
- One 90 ms frame when a shotgun hits a shelf, 5 kg by a shop front, and a car's physics (10 to 12 ms a frame).

## Settled

## How to work
- No lag, low usage, and every working piece on the game as soon as it passes. Say in a few plain words what changed and what hasn't been checked.
- `HOLD=1 bash target/night/join.sh <commit> "Merge what it is"` joins a piece with the game and runs every suite and clippy. Then check for lag, then `bash target/night/land.sh claude/live-<commit>`, which waits for the user's game to close. `town-ship` must be clean first; it's on `claude/live-2ee4721` now.
- Lag: `bash target/night/tools/smash.sh <game exe> <new exe> <scenes>` for breaking things. `--town <dir> 60 ride` and `--hurting <dir> street` with `GLENGINE_CLOCK=pictures` for the rest. Compare only runs made while nothing else is going.
- Start `target/night/polite.ps1` first. It puts our work on low priority while the user plays. It also takes our own runs of `target\release\sandbox.exe` for the user's game, which is harmless.
- One test game at a time, hidden and silent. Never stop the user's `sandbox.exe`.
- Never push. Never touch `Handoff.MD`, `Run Sandbox.bat` or the user's other loose files. Never ship 83841d0.
- Weekly usage was 86% at 05:04 and resets on 27 December at 19:00. Stop at a safe place at 95%.
