# Destruction

Branch `claude/destruction`, from 0480843. `sandbox --smash <dir> [names]` stands whoever's played in front of each thing and breaks it;
`GLENGINE_CLOCK=1` times it by the clock and gives up on a scene after 15 s.

## Order of work

Each is a commit of its own, with the suites passed, reported as it's done.

1. The stall and the memory after a blast near a crowd, and blasts that went off seconds late.
2. Walls and shopfronts that come down when nothing holds them up. No brick left hanging in the air.
3. Blast strength in the shop, by pressure against distance and not by eye:
   - 5 kg in an aisle: the nearest bays gone, several metres of shelving each side thrown over and buckled, the next runs down like
     dominoes, goods everywhere, ceiling tiles, lights and signs down over a wide area, every window in reach out, the floor broken.
   - 1 kg: the nearest bay or two wrecked, the rest shaken, goods falling all along the run.
   - A grenade: little blast and many fragments. Holes and torn goods for 10 m, glass out, people cut down.
4. By hand: a sledgehammer cracks and breaks plaster and brick in a few swings and bends a shelf in one; an axe bites and leaves its mark;
   rifle rounds hole sheet metal, tills and shelves, chip brick, burst packs and bottles.
5. The fireball breaks up, rolls and turns to black smoke; dust and smoke have more shape.
6. 5949700 on `claude/town-fast-next`: a freed piece with its foot in the paving falls through the street. Never compiled. To settle with a
   test first: when a sunk piece comes out its entry leaves `sunk` and stays in `built_into`, so taking the piece away may take one off a
   `no_collide` count that's a joint's. Keep it only if nothing's left under the street and nothing jumps or jitters where it lies.

Sound stays muted (the user's choice, 4 December). The shake of the view is short and can be turned off.

## Done

### 1. The freeze after a blast (24 December)

- A sheet that had been crumpled could have a convex hull that never got finished: rounding had a point see a triangle here and there on a
  nearly flat side and not those between, so each point left more triangles than it took away, twice as many every time. The game stopped
  for good in `make_dents` and took all the memory it was given. A hull of n points has 2n - 4 triangles at the most; past that it's given
  up and done again with the points moved a hair each, so that no four are in a plane. Of 4,000 crumpled sheets 469 need that, and all come
  out right. Hulls that were right before are the same to the bit. Many of those 469 had been left with no hull or a wrong one.
- A blast waited until everyone near it had been made whole. It goes off at once now, and they get theirs when they're there.
- `GLENGINE_STALLS=<file>` writes a frame that hasn't ended after 4 s to `<file>.stuck`, which is how this was found.

The freeze was caught and traced in this branch's own build, before the hull was cured and with blasts that threw more about: three runs
stopped by hand at 6 to 11 GB. 0480843 has the same hull code. It stopped once too, past 9 GB, at 5 kg by a front after six other blasts,
and that run wasn't traced. Alone, 0480843's 5 kg by a front hadn't gone off when the scene ended 6.6 s later.

By the clock, beside other builds that kept the PC busy, one run of this commit, the scenes one after another:

| scene | goes off after | middle, ms | over 33 of 397 | worst, ms | GB after it |
| --- | --- | --- | --- | --- | --- |
| 1 kg in an aisle | 0.02 s | 21.2 | 60 | 127 | 4.4 |
| 1 kg by a column | 0.03 s | 23.4 | 59 | 89 | 5.6 |
| 1 kg by a front | 0.03 s | 24.5 | 67 | 276 | 5.7 |
| 5 kg by a front | 0.03 s | 108.8 | 125 of 127 | 275 | 5.8 |

Still far too slow afterwards: 300 to 4,400 loose pieces awake, 2,678 of the last's glass.

### 2. What's broken no longer costs what it did (25 December)

- With more than 140 loose bits awake, those there's least to see of go on as rubble, in their own shape and with their own look: a ray
  a step each instead of being solved. Breaking has 3 ms of a step in play, and what it hadn't time for breaks in the next.
- Bits of glass under 0.45 kg, and of anything else under 0.2, are litter: they go through each other, and lie still once they're slower
  than 0.15 m/s on something that isn't moving.

By the clock, one run each of the same build with this and without, one after the other, the PC 99% and 86% busy:

| scene | middle, ms | over 33 | worst, ms | awake after 1.6 s |
| --- | --- | --- | --- | --- |
| 5.56 rifle at a shop window | 31.5 -> 12.5 | 174 -> 2 of 397 | 100 -> 44 | 1,209 -> 346 |
| 1 kg by a front | 22.3 -> 11.3 | 35 -> 6 | 216 -> 66 | 869 -> 342 |
| 5 kg by a front | 64.4 -> 15.0 | 196 of 198 -> 28 of 397 | 237 -> 300 | 2,750 -> 396 |
| 1 kg in an aisle | 18.2 -> 12.1 | 50 -> 6 | 117 -> 78 | 1,608 -> 354 |

About 200 of those awake are people walking and doors, which aren't solved.

### 3. The single long frames of a smash (25 December)

- What was kept here of every mesh sent to the card was one stretch of memory, and all of it moved, a few hundred megabytes, when
  there was no more room after it: 275 of the 300 ms of the longest frame after 5 kg. Since the town, only what's asked for back is
  kept at all, and each on its own.
- A box's hull was put together from its six sides each time, most of what opening a shelf took (50 of 117 ms after a grenade in an
  aisle). It's a cube stretched. Shelves are opened for 4 ms of a step in play, and what there wasn't time for opens in the next.
- A blast's pushes ask only of what can move, and a ray for each is shared out: 50 ms after 5 kg in an aisle.
- Air drag on up to a thousand things is worked out on one thread: waiting for the last of several was 5 ms of a frame on a busy PC.

By the clock, one run of each, the PC 93% busy before and 80% after. The hulls, shelves, pushes and drag came between the two; the 300 ms
is from the runs in 2:

| scene | over 33 of 397 | worst, ms |
| --- | --- | --- |
| 5 kg by a front | 28 -> 30 | 300 -> 69 |
| 5 kg in an aisle | 4 -> 9 | 150 -> 54 |
| a car into a front | 28 -> 2 | 69 -> 41 |
| a rocket at a front | 17 -> 17 | 52 -> 60 |

What's left over 33 ms is spread thin, and a good part of it is one thread waiting for another that's lost its core to something else.
