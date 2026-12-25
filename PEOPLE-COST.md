# What people cost once they're down, hurt or dead

What's measured, what's been done about it, and what hasn't helped. For `claude/town-people`. All of 24 December 2026 was on a PC that
other work kept 75 to 97% busy, so counts are sound and times are only good for comparing runs made in turns.

## Limits

- a step of the world under 4 ms with 30 people down;
- in the violent minute, fewer than 1 frame in 100 over 16.7 ms and none over 33;
- memory level over ten minutes of fighting.

## How to measure

- **A violent minute that plays out the same each time:** `sandbox --visit <dir>`, with `GLENGINE_CLOCK` not set. Everything that's worked
  out beside the game is then waited for in the step that asked for it. Two runs of one build had the same people, joints and bodies
  awake for the first 50 s, and 2 to 5 loose crumbs of 1,249 apart after. A build whose changes are exact has the same counts all
  through. So: compare counts first, then what a step went on. How long whole frames took means nothing in it, since they wait for
  all of that. It takes three to four minutes.
- **Never compare builds by a few visits with `GLENGINE_CLOCK=steady`.** Bodies, wounds and cloth then arrive when they're done, which
  depends on what else the PC's doing, and who's hit goes by that. One and the same exe had 563 to 1,680 frames over 16.7 ms in five
  visits, and another 344 and 1,786. Three such runs each made 0fa3957 look twice as slow as 15755ef, and it isn't: a step cost 0.69 to
  0.86 ms for each 100 contacts in both 15755ef and 4b4ef52.
- `sandbox --fallen <dir> [street] [out|shot|cut] [1,5,10,30]` puts so many people down at once, on open ground or in the High Street, and
  says what a step goes on as they fall, for the 7 s after and for the 10 s after that, and who's still awake.
- `GLENGINE_STALLS=<file>` says what every frame over 16.7 ms was doing.
- **What the user feels:** `sandbox --hurting <dir> street` with `GLENGINE_CLOCK=pictures`: ten people in the High Street shot and cut open
  one after another at the same times in every run, by the clock, and how long frames took as each was first hit and after. It takes
  three minutes. Run builds in turns; the same build has been 1,746 and 717 frames over 16.7 ms on the busiest and the quietest PC so far.

## What a step goes on

Base build: 2f2ec11. Thrown off their feet on open ground, the middle step in ms, and as it's over 1 in 100 of them:

| people | falling | 3 to 10 s after | 10 to 20 s after | everybody's own code (`people`), after |
| --- | --- | --- | --- | --- |
| 1 | 0.34 / 0.58 | 0.29 / 0.68 | 0.31 / 0.68 | 0.13 |
| 5 | 0.97 / 1.86 | 0.72 / 1.41 | 0.45 / 0.78 | 0.22 |
| 10 | 1.51 / 2.56 | 1.48 / 2.78 | 0.88 / 1.19 | 0.92 |
| 30 | 4.01 / 5.57 | 3.18 / 5.93 | 2.77 / 3.70 | 2.63 |

Most of them are up again by the end, and somebody on their feet is never at rest. Ten in the High Street cost 3.12 / 5.34 falling and
2.36 / 3.95 after, 0.8 of it going through all the town's bodies. So **ten people down don't cost 18 to 21 ms by themselves**. In the
one run where that was looked into, with 390 bodies awake, 163 of them weren't people: they were what somebody woken inside something
solid, at (285, 144) in the street, had burst it into, and it had torn them apart. They'd walked into it as puppets, found no ground and been
woken there. That isn't mended yet.

In the violent minute it's the loose things: up to 1,249 awake at once with 4,650 contacts, 23 ms a step, against 4 to 6 people's worth.

## What's been done

1. **The hurt come to rest.** Nobody hurt and awake on the ground ever slept: they curl up a little less every step as it fades, and each
   change of what their joints were asked for woke them (`World::drive`). Now it has to add up to 3 degrees, or a quarter of the
   muscle. In the test they're worked out in 631 steps of 1,200 where it was all of them
   (`hurt_on_the_ground_they_come_to_rest`).
2. **What's flying about is looked for among what can be moving** (`World::moving`), not in all the town's 30,000 bodies or objects, for
   glass, for shelves and for what goes through people. In the same violent minute everybody's own code went from 1.58 to 1.26 ms a
   frame, with the PC busier for the second.
3. **A face is tried against eight corners at a time** in `collide`, which comes out the same to the bit. With what else is above,
   finding contacts took 2.00 ms a step against 1.89, in a run in which parts nothing had been done to took 1.2 to 1.8 times as long.
   How much it saves on a quiet PC isn't known.

All 30 counts of the violent minute are the same with 2 and 3 as without them.

## People being hurt

The user on 24 December: "it lags A LOT when people are hurt". What `--hurting street` found, and what's been done, on top of 1 to 3:

4. **What froze the game** (0480843 to 64d1c83): the police's uniforms were cut on the spot as they were called (0.7 s); people were made
   whole inside walls and torn off them; glass cut whoever lay in it hundreds of times; somebody cut open was 260,000 triangles at any
   distance; bowel never came to rest. Of about 4,250 frames, over 16.7 / 33 / 50 ms: 1,664 / 189 / 27 before and 717 / 23 / 2 after, one
   run each and not at the same load.
5. **A round looks only near its own path.** Each of a rifle round's dozen holes went through all of its segment's 50,000 cells three
   times over, once to see whose they were, once to see what it met and once to see how much of the muscle there it cut, each time shared
   out between threads that a busy PC doesn't always have to give. The tissue along it was asked of the whole anatomy at every 3 mm, and
   every piece of them was asked whether it held each step of the path. Now it's the cells in the hole's own box, whose cells they are is
   found once for all the holes there, and which tissue it is comes from the anatomy that's sorted by place, to the same answer.
   In 388 shots with five rounds at 146 people, stood up, clothed and not, into every part of them and into earlier wounds, the injuries,
   cells gone, holes, channels and bleeding are the same to the bit. A 5.56 mm hit's own work on the game's thread went from 13.6 and
   15.9 ms to 10.2 and 12.9 in the test, which leaves out the waiting for other threads.
   By the clock no gain could be shown for it: in the user's case, one run each, the longest steps of a hit were 23 ms before and 38
   after, on a PC 84 and 98% busy.
6. **What a hit doesn't need at once is worked out beside the game.** In the step it lands the round is traced through them, and what's
   seen and felt of it is done: the push, what it hit, the bones it broke, the blood out of its holes and the bleeding. What each hole
   goes through and how much muscle it cut come from the workshop, on a copy, a frame or two later, and the holes are opened after that
   for 2 ms of each frame (it was 5) and at least one of them. One person's hits are done in order; whoever's still waiting holds nobody
   else up. Along with it: the hull round a broken bone's halves is found eight points at a time (30 of the 41 ms breaking bones took in
   the 14 longest hits), a round measures only the parts it can touch, and opening a hole goes through the cells in its own box.
   A hit's step, in ms of the game's own thread, whatever else the PC does, the middle of 36 and the most:

   | round | 64d1c83 | with 5 | with 6 | what waited, a frame |
   | --- | --- | --- | --- | --- |
   | 5.56x45 mm | 13.6 to 15.9 / 25.0 | 10.2 to 12.9 / 18.1 | 1.3 / 3.7 | 1.5 / 2.8 |
   | 7.62x39 mm | 5.9 to 8.3 / 13.7 | 4.9 to 6.2 / 9.9 | 0.8 / 1.9 | 0.9 / 2.3 |
   | .45 ACP | 6.2 to 7.9 / 16.3 | 4.5 to 5.0 / 8.2 | 0.8 / 1.7 | 1.0 / 1.9 |
   | .50 BMG | 7.9 to 8.9 / 15.3 | 8.2 to 8.6 / 16.3 | 0.9 / 1.7 | 0.9 / 2.6 |

   All at once, as in tests, the 388 shots leave the same wounds to the bit. As it's played, 80 shots differ from the same shots all at
   once by as much as two goes of the same shot do: 44 of 80 the same to the cell either way, nearly all the rest within 6 cells.

7. **Bowel comes to rest.** It never did, whatever c774695 says: in 30 s none of six people's was still for a second. A point that had
   got into them was put back on their skin and kept the way it had been moved as speed, 2 cm a step; it was only found to be in them
   once it was a centimetre deep, since a belly stands out further than what's collided with; and heaped against a belly there's no
   place for all of it. Now it lands without a bounce, lies on the skin itself, and once nothing's pulled at it for a second goes less
   and less of the way. At rest it's carried along with whoever it's out of till they've gone 2 cm, instead of being worked out again
   for every breath. Six people cut open, ms of a picture on the game's own thread: 1.5 to 4.8 for good before, and after 2.0 to 3.4
   for 5 s and then 0.04. People side by side weren't worth it any more.
