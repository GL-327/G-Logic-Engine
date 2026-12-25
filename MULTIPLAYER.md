# Multiplayer: what a first version needs

Nothing of it is built. This is the order to do it in, and what in the engine stands in the way.

**Who's in charge.** One PC, the host, runs the world: physics, wounds, blood and the shop's people. The others send what their
player is asking for and draw what they're told. Every PC running the same world in step isn't on: it would have to come out the same
to the last bit on each, and it doesn't (see 2 and 3).

**What's sent.** From each player, their `Intent` for each step of the world, numbered: a few dozen bytes. From the host, twenty or so
times a second: where each person's sixteen segments are (puppets need only a place, a heading and what they're doing), whatever is
awake and near that player, and things that happen once (a shot, a wound, a packet off a shelf, a break). What's asleep isn't sent.

## TODO, in order

1. [ ] **More than one player in one game.** The sandbox has one `Player`, and the engine takes the camera for their eyes: `Player::act`
   goes by `ctx.camera`, gadgets (`tools.rs`, one `Tools` in the `Context`) and Telekinesis point along it, and one head is hidden from
   it. Each player wants an eye, gadgets and powers of their own. Split screen, or a second player worked by a script, would show it.
2. [ ] **Steps that don't go by the clock.** A frame takes as many steps as fit in 7 ms and lets go of the rest (`App::play`), and
   `Player::update` is called once a frame and not once a step. The host has to number its steps, and what players ask for has to be
   used in the step it's for.
3. [ ] **Work done beside the game.** People's bodies, wounds, clothes and broken faces are made on other threads and turn up when
   they're ready (`workshop::later`, `Context::can_wait`). Only the host may let that change the world. Random numbers come from many
   places (`Context::next_seed`, the blood's, the shop's), so what they decide has to be sent and never worked out twice.
4. [ ] **A way to name things.** `ObjectId`s, `BodyHandle`s and places in `Context::humans` are handed out as things are made and used
   again. Everything that's sent needs a number that means the same on both PCs.
5. [ ] **A snapshot.** Write out what's in reach of a player and read it into a second `Context` in the same program, with no network.
   Most of the work is here: broken things, cut people and blood have no saved form at all.
6. [ ] **Drawing what's a little behind.** Others are drawn between the last two snapshots, as `World::show_part_way` does between two
   steps. A player's own body can't wait for the host: it has to answer at once (`steady.rs`) and be put right gently.
7. [ ] **Only then a connection**: two PCs on one network, the host's address typed in, one shop, two players, no guns. Then what's
   late or lost, people joining half way, and cheating.

**Done so far:** `Intent` is plain values that don't say where they came from (`TODO(multiplayer)` in `player.rs`).
