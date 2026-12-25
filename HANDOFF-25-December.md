# Handoff, 25 December 2026, 02:50

## On the game now
`gore-and-graphics` at **5aab37b**, and `target\release\sandbox.exe` is built from it (608 tests, clippy and the hidden start check pass). `Run Sandbox.bat` is `cargo run --release`, so whatever's on that branch is what the user plays. Older versions: `target\play\sandbox-before-*.exe`; the last one before the new town is `-0240`.

Went on tonight: nobody frozen, rifle hits worked out off the game's thread, hitting people who are down, cheap window glass and loose debris, bowel that comes to rest, and the town from the Tesco Extra to the Esso.

Driving through it at 30 mph, one run each: middle 6.2 ms, 99th 14.9, worst 32.7 (before the town 4.6 / 14.3 / 26.9). A shooting in the new town hasn't been timed since it was joined, and nobody has played it through.

## Finished pieces not on the game yet, in this order
All of it is committed. Worktrees are under `.claude\worktrees\`.

1. **Big blasts, `claude/hurt-lag` 29130bd.** 5 kg by a front: worst frame 300 -> 69 ms, but a rocket at a front 52 -> 60. Needs joining and the full suites. Then a shotgun at a shelf (one 90 ms frame), hand tools, and the ~2 s burst of 100 ms frames, whose cause isn't proved.
2. **Holding somebody, `claude/feel` 2517af9, unfinished.** G holds and lets go, Q shoves or throws, LMB uses the other hand, RMB puts a blade to the throat or aims past them. Two tests in `grab` fail: a dagger at the throat after walking misses 8 in 10, and an arming sword missed walking. Cure it in the game, don't loosen the tests.
3. **Arm and clunk, `claude/feel-clunk` d947d26.** The hollow arm across the view in a machete swing (written, not proved), a click during a swing gives a second blow, but the sledgehammer stopped landing. `--hands <dir> "flying"` shows flying into loose things, which nobody has seen yet; only the engine test passes.
4. **Powersets, `claude/powersets` 64c33a2, unfinished** (`POWERS.md`). The frame, Viltrumite, and the old powers as Sorcerer, Limitless and Telekinetic. `[` `]` change set, 1 to 6 pick, `\` on and off, Z flies. Its tests have never been compiled. Throwing a car missed every time. Then Superman (a draft, `kryptonian.rs`), Jean Grey (possess people), then many more, a commit each. Join holding first, for G and Q.
5. **Crystal Leisure Centre, `claude/town-crystal` d36179e, unfinished.** Outside done, foyer nearly; the test that walks in from Bell Street hits something by the desk. Then the Ryemarket (a draft, `town/ryemarket.rs`).
6. **Better picture, `claude/town-looks` ec93d6b.** Glass and light done; to be joined with the town. Then dirt, roads, brick, bodywork, insides, sky (`target\survey\QUALITY.md`).
7. **Stronger destruction, `claude/destruction`** (worktree agent-a5ba070ca508c1cf8, 1 unsaved file): strength by real pressures, fronts that fall, hand tools, a fireball.
8. **Clothes, `claude/clothes`** (worktree agent-a3d7ff602706d0f1e, 17 unsaved files) and work uniforms.
9. **Sound, `claude/sound`** (worktree agent-ab0cfbf43b3ae8723, 18 unsaved files). The user finds it "VERY AI". Real recordings are fine in principle; download nothing until they say yes to the four sets listed in the log.
10. Later: typical houses and gardens round Rectory Road, the rest of Oldswinford, police hats, bald and alike people, a car's physics (10 to 12 ms a frame).

## The open plots
Nine pieces of ground in `sandbox/src/shop/outside/town/open.rs` stay blank and unnamed, with no plans for them. The user will put something there themself.

## How to work
- **What the user asks for above all:** no lag, faster work, less usage, and every working piece on the game at once so they catch faults early. Say in a few plain words what changed and what hasn't been checked.
- `bash target/night/join.sh <commit>[,<commit>] "Merge what it is"` joins pieces with the game, runs every suite and clippy, and lands them by `land.sh`, which waits until the game's closed. `HOLD=1` in front stops before landing, for a lag check. It works in the worktree `town-ship`, which must be clean.
- Lag check, new against the game's own exe: `GLENGINE_CLOCK=pictures sandbox.exe --town <dir> 60 ride`, and `--hurting <dir> street`. `GLENGINE_STALLS=<file>` lists slow frames.
- `target/night/polite.ps1` puts our test games and builds on low priority while the user plays. Start it first.
- Helpers run only the tests they touch, and one test game at a time in all.
- Everybody in the game is an adult. Private houses are typical ones, not copies.
- Never push. Never touch `Handoff.MD`, `Run Sandbox.bat` or the user's other loose files. No test window on their screen, hidden runs silent. Stop only our own processes. Never ship 83841d0.
- Full log, with every request word for word: `target\night\NIGHT-LOG.md`.
