# Room for a whole town

What a frame costs, what that does as the town grows, and what's being done about it. Kept up to date so anybody can carry on.

## Limits

At the game's window size on the desktop (i5-14600KF, RTX 5070, 2560x1440 at 179 Hz), measured on a quiet PC:

| what | limit |
| --- | --- |
| middle frame, standing, walking or driving, in a town ten times the size | 5.5 ms |
| longest frame doing any of those | 16.7 ms |
| a violent minute (`--visit`) | fewer than 1 frame in 100 over 16.7 ms, none over 33 |
| main and card memory | go by what's near, not by the town's size |
| starting | no slower than on 24 December |

## How it's measured

- `sandbox --town <dir> [people] [scenes]` goes through seven scenes hidden: standing in the shop, running from there to the High
  Street, standing in that, over its roofs, down it at 30 mph with no car, in a crowd of 120 more, and 9 s in a real car. `people` walk
  each town's High Street, 60 if it isn't said.
- `GLENGINE_TOWNS=10` puts ten of the town side by side, for any mode: ground, buildings, furniture and the shop's outside, 480 by
  416 m each. What's inside the shop is only there once.
- `GLENGINE_CLOCK="steady pictures"` takes one step of the world every frame, 60 frames a second, with background work going on beside.
- `python tools/town.py <out> <sandbox.exe> [another]` runs 1, 3 and 10 towns three times each, builds in turns, and does a run again if
  others had over a tenth of the processor.
- "main memory MB" is what's really in main memory. Before 6a3100d's next commit it was what Windows calls private, which has what's on
  the card in it too: in the shop that was 2,514 MB, of which 1,065 in main memory and 1,432 on the card. **Every figure below marked
  "both" is the two together.** `tools/town.py` gives each by itself.
- "frame" is the processor's part without the wait for a hidden window. "card" is the sum of its passes.

## Measured so far, 24 December

**None of these times is from a quiet PC.** The two compared runs had 56% (one town) and 48% (three) of the processor taken by a game
and other builds, one run each. Counts don't depend on that; times do, and are for finding what's big, not for judging against the
limits. Not measured yet: ten towns, `--visit` on this branch, the full time to start, the laptop.

Standing in the shop, which looks the same however big the town is, middle frame:

| | one town | three towns | depends on load |
| --- | --- | --- | --- |
| bodies | 30,246 | 77,800 | no |
| things looked at to be drawn | 10,255 | 19,199 | no |
| draws | 1,604 | 1,606 | no |
| main and card memory, both, at the first scene, GB | 4.3 | 7.4 | no |
| card memory, most in the run, GB | 3.1 | 4.0 | no |
| till everybody can be drawn, s | 19 (28 in another run) | 39 | yes |
| gathering what to draw, ms | 0.78 | 1.87 | yes |
| picking out what's in sight, ms | 0.64 | 1.38 | yes |
| a step: finding what's awake, ms | 0.23 | 1.19 | yes |
| a step: after solving, ms | 0.43 | 1.72 | yes |
| puppets, ms (137 and 251 of them) | 0.40 | 0.73 | yes |

The three-town run also had 11 people off their feet in this scene where the other had 4, so its whole frame (38 ms against 13) says
nothing about size.

Draws in the High Street go from 1,244 to 2,160 and over the roofs from 1,142 to 2,111.

Runs while the load wasn't recorded, one town:

| | shop | street, nobody fallen |
| --- | --- | --- |
| frame, middle / 99 in 100 under, ms | 6.5 / 13.6 | 6.1 / 9.7 |
| physics | 1.6 | 1.6 |
| drawing, of which writing the passes down | 1.7, 0.8 | 1.6, 0.8 |
| people | 0.9 | 0.8 |
| gathering | 0.65 | 0.7 |
| card, of which the g-buffer and lighting | 4.9: 2.9, 0.7 | 3.2: 1.6, 0.75 |

### People off their feet

The biggest cost by far, whatever the town's size. With 1 person whole in the street (194 bodies awake) physics was 1.6 ms; in runs
with 10 it was 18 to 21 ms (570 to 610 awake).

- A trace of one run noted no ground under somebody 33 times, some of them the same person again, somebody about to be run into 17
  times and a push never. The first 14 were all for want of ground, at three spots on the pavement near (285, 144), (278, 137) and (235, 85). Whether that's a gap in the ground or
  something they'd stepped up onto isn't known. Until it is, the later scenes are of a street with people lying in it, not an ordinary one.
- Why some 400 more awake bodies cost 17 ms isn't known either.
- Anybody hurt is drawn whole at any distance once they have a face (`coarse` in `Context::render`). Triangles went from 2.8 to 17.6
  million during the one-town run and from 2.8 to 32.6 during the three-town run, with draws all but the same. That those people are why is
  read from the code, not proved.
- Main and card memory, both, went from 4.3 to 7.4 GB and from 7.4 to 11.8 GB in those runs, of about four minutes each. Which of the two
  grew isn't known.

For whoever takes this on (a separate helper's to do, not this branch's):

- `puppet::step` looks for the ground every few steps with a ray from 0.45 m above the feet, 0.95 m long, that leaves out light loose
  things. Two looks in a row that find nothing and they're woken (`dropped`). A ray that starts inside something doesn't see it, so
  somebody walked into a car or a low wall sees what's under that, and puppets aren't stopped by what's fixed.
- Somebody whose body is still being made is asked to wake again at every look, which is why one person comes up several times.
- They only go back to being puppets if they're unmarked, on their feet and not being watched from within 5 m (`Context::rest`), and only
  if whoever drives them asks. `Town::walk` asks every 45 frames, as the shop does. A graze from the fall is enough to stop it for good.
- `coarse` in `Context::render` is where the hurt lose their far form.
- `Figures` keeps a kind that was asked for as being made until somebody of that kind is drawn again, so a count of those can stay
  above none for ever once they've been woken. `Context::make_figures` counts people instead.
- To see it again: `GLENGINE_TOWNS=1 GLENGINE_CLOCK="steady pictures" sandbox --town <dir> 60 street`, and print in `step` where
  `dropped` is gone through. It takes about two minutes, half of that the figures.

### Ten towns, worked out and not measured

In a straight line from one and three: about 244,000 bodies, 18 GB of main and card memory, both, at the first scene, and
7.4 GB on the card at the most.

## Squares of 64 m

The town builder makes the new town in squares of 64 m, each by a function of the survey and the square's numbers. Nothing measured
says another size is better:

- a present town is 48.75 such squares, so on average a square is about 490 bodies and 14,400 merged triangles, and more on the High Street;
- one was built and put up in 0.37 to 0.66 s, on a busy PC and partly on several threads: some 8 to 14 ms a square, which fits a
  background thread but not a frame;
- at 30 mph there's 4.8 s between one and the next;
- ten towns are 488 squares, and all of `plan.png` is about 480, so the test is the right size.

### How they work (`crates/engine/src/squares.rs`)

`Context::lay_out(squares, height, at)` takes a list of `Square`s: the ground each covers, a function that gives what stands in it
(`Contents`), and one that gives its far form, one mesh. `sandbox/src/shop/outside/squares.rs` does it for the High Street and what's
round it; the shop is always there.

- All of a square's there within 128 m of the eye, or 24 m of anything moving further off, and it goes past 168 m.
- `Contents` is worked out in the workshop, with its pictures' bounds, its tree and which triangles go with which solid. It's sent to
  the card from another thread, and put in the world in one frame, one square a frame at the most.
- One that's within 24 m of the eye and isn't there is waited for. That's only after a jump, and it's a hitch and not a fall.
- A square goes by all it reaches over, not only by its own ground: one building sticks out 64 m, and 102 of 276 more than 5.
- A square that's had something broken in it, or has blood, scraps, rubble, anything loose or anything fixed there since in it, isn't let
  go of.
- Puppets where the ground's away go by `height`.

What a square's function has to keep to:

- it gives back plain data, the same every time, and never touches `Context`;
- a whole building belongs to one square, the one its middle's in, however far it sticks out. Its walls hold each other up, so half of
  one would come down. Paving and furniture go by their own middles;
- `Fixed::picture` splits what's drawn: a number for each storey and each quarter of the square, so shops' insides aren't drawn with the street;
- the far form has to have everything that's more than a dot at 128 m, which is 12 cm to a sample. Dropping small triangles alone lost
  every tree: leaves have to stand for one another.

The camera sees 900 m, and the route is 1.3 km.

### What a square's bodies cost to put in

490 fixed boxes into a world of 30,000 with 190 others falling, three runs of 40 each, middle of each run and the worst of all, ms. The
PC was busy, so a worst can be somebody else's doing; an ordinary step there was 0.5 to 0.6.

| | one by one, as it was | as a piece (`World::lay`) |
| --- | --- | --- |
| putting them in | 0.014 to 0.017, worst 0.22 | 0.022 to 0.025, worst 0.07 |
| the step after | 0.58 to 0.78, worst 4.9 | 0.74 to 0.83, worst 2.1 |
| taking them out | 0.24 to 0.28, worst 0.7 | 0.16 to 0.17, worst 0.4 |
| the step after that | 0.68 to 0.79, worst 10.3 | 0.65 to 0.74, worst 3.8 |

One by one, every fourth or fifth square has the tree over everything at rest made again, 4 to 5 ms in one step. A piece brings a tree of its
own, made on any thread. So the bodies needn't be spread over frames at all.

### Before and after

One town, nobody in the street, one run of each after the other on a busy PC, middle / 99 in 100 under. "Before" is c4b4ae4.

| | shop | street | over the roofs | 30 mph |
| --- | --- | --- | --- | --- |
| frame before, ms | 6.3 / 9.3 | 5.6 / 8.0 | 4.9 / 6.8 | 5.8 / 8.5 |
| frame after, ms | 3.7 / 5.9 | 3.9 / 6.4 | 4.2 / 6.3 | 4.6 / 7.5 |
| bodies before | 32,961 | 33,314 | 33,906 | 34,301 |
| bodies after | 21,852 | 23,159 | 23,270 | 24,524 |
| draws before | 1,606 | 1,165 | 1,069 | 753 |
| draws after | 1,590 | 564 | 467 | 527 |
| memory before, both, MB | 3,776 | 3,712 | 3,705 | 3,704 |
| memory after, both, MB | 3,262 | 3,235 | 3,188 | 3,215 |

Squares coming and going took 0.6 ms or less in 99 frames of 100 at 30 mph, and 2.1 at the worst. The card's times went up in the shop
(4.9 to 6.5 ms), where it draws the same as before: other programs were using it.

57 fixed pictures of the streets (`--shop <dir> hs_,out_,front_sw`) are the same but for 0.02% of the pixels at the most. Most of the
bodies left are the shop's own.

### As the town grows

Nobody in the street, one run each on a busy PC, middle / 99 in 100 under. The 99s are the PC's more than the game's.

| | one town | three | ten | three, before squares |
| --- | --- | --- | --- | --- |
| frame in the shop, ms | 3.7 / 5.9 | 5.9 / 13.0 | 4.9 / 16.2 | 7.9 / 18.3 |
| frame in the street, ms | 3.9 / 6.4 | 5.8 / 10.5 | 4.0 / 11.6 | 8.2 / 22.5 |
| frame over the roofs, ms | 4.2 / 6.3 | 4.6 / 12.6 | 4.4 / 13.6 | 10.7 / 19.7 |
| frame at 30 mph, ms | 4.6 / 7.5 | 4.8 / 12.1 | 4.6 / 17.6 | 9.0 / 20.5 |
| bodies, street | 23,159 | 23,418 | 22,836 | 76,261 |
| things looked at, street | 11,427 | 11,353 | 10,717 | 17,572 |
| draws, street | 564 | 773 | 1,023 | 2,067 |
| triangles, street, thousands | 626 | 1,181 | 2,134 | 2,377 |
| laying the squares out, s | 0.30 | 0.45 | 1.04 | |

What still grows is the far forms: draws, triangles, and the card's memory.

### What a player would notice

- **Popping.** `--town <dir> 0 swap` photographs six views with what's past 128 m plain and then all there, without moving. 8 to 12
  squares change in each. At most 0.02% of the pixels change by more than 24 of 255, and the 160 by 90 patch that changes most looks the
  same enlarged.
- **Coming back.** `--town <dir> 0 back` blows a shopfront in, shoots people, goes 240 m off for 9 s and comes back. 3,491 loose things
  before and 3,480 after, and the glass, rubble, bodies and blood are where they were.
- **Falling.** 24 scraps of that were under the pavement, the same before leaving as after. The build from before squares does it too, 31 of
  them: a blast sends some through the ground. Not looked into.
- **A real car** over the squares' edges at 30 mph goes on as if they weren't there. It costs 10 to 12 ms of physics a frame on either
  build, with a wreck beside it, which is far over the limit and hasn't been looked into either.
- **At 60 m/s** down the street no frame was over 16.7 ms, and squares took 0.9 ms or less in 99 frames of 100.

### Rays

A drop of blood asks what's in its way every step, and with a tree for each square it asked every one of them. Rays and boxes in a world
of 30,000 with 36 squares, against the same all in one tree, by the middle of 3,000 turns with the two a moment apart, which is steady
where times aren't:

| | a short ray | a long one | a box |
| --- | --- | --- | --- |
| each square asked in turn | 1.32 to 1.36 | 1.11 to 1.12 | 1.39 to 1.41 |
| one small tree over them | 1.17 to 1.21 | 1.03 to 1.04 | 1.21 to 1.22 |

`--visit`, three runs of each in turns, ms a frame without the wait for the window: 11.8, 12.6 and 9.8 before squares, 13.5, 11.2 and 10.8
with them and the small tree. Blood was 0.5, 0.6 and 0.8 against 1.1, 1.5 and 0.6. The script doesn't come to the same twice, so it says how
many wounds and marks there were now, for the quiet runs to go by.

### What's hidden behind buildings: not worth hiding, on this PC

Before building anything to leave out what's behind something else, the most it could save was measured, on the new town (73541df) with
nobody walking about. The card was asked which things had any of them showing, and then only those were drawn: as good as any way of
hiding things could ever be, and with nothing spent on working it out. Middle frames, all of it and then only what shows:

| | shop | street | ring road | The Cross | over Hagley Road |
| --- | --- | --- | --- | --- | --- |
| things that show | 365 of 1,465 | 222 of 624 | 222 of 376 | 588 of 678 | 396 of 431 |
| draws | 1,758, 966 | 993, 640 | 477, 326 | 763, 672 | 439, 406 |
| triangles, thousands | 3,046, 1,270 | 1,006, 592 | 482, 361 | 1,275, 1,185 | 332, 302 |
| card, ms | 4.75, 4.27 | 3.86, 3.73 | 1.95, 1.93 | 2.65, 2.66 | 1.89, 1.88 |
| drawing on the processor, ms | 0.87, 0.93 | 0.85, 0.85 | 0.89, 1.13 | 1.35, 1.43 | 1.31, 1.30 |

Outdoors that's 0.13 ms of the card at the best and nothing of the processor, which sends its draws in one command however many there are.
Working out what's hidden would cost more. What's behind a wall is found out early anyway, since things are drawn nearest first. Merging
far squares would save the same nothing.

It'd be worth another look if the laptop turns out to be held up by triangles, and then the shop first: more than half of its three million
are behind shelves. The patch that asks the card is on the branch `measure-town`.

### The ride past people

`--town` without `GLENGINE_CLOCK` used to run in fixed steps, where each frame waits for bodies that are made beside the game in play:
puppets came to 192 ms in the worst 1 in 100 frames, and 0.7 as it's played. It's always as it's played now.

What did stutter was walkers falling through gaps in the pavement near (285, 144), (278, 137) and (235, 85): 19 to 211 of 1,381 frames over
33 ms in three rides. The gaps are mended in 20abb07 on `claude/town-build`, and nobody fell in the first run on that.

## The order of work

1. Loading by squares. **Done**, for the High Street and the new town.
2. Leaving out what's hidden, and merging far squares. **Measured, and not worth it here.**
3. Memory for what's loaded: a corner is 80 bytes, 20 of them bones that scenery hasn't got.
4. The scraps a blast sends through the pavement, if it's quick.
5. The quiet runs, for the limits.
6. A real car's physics, 10 to 12 ms a frame.

People off their feet, the far form for the hurt, what each keeps, and making figures sooner are a separate helper's, on `claude/town-people`.

## The laptop

Not measured, and nothing to go on but the README's older figures. As it is I'd expect it to miss 60 frames a second in the street by a
long way: 3 ms of g-buffer on an RTX 5070 is far more than a UHD 620 can do in a frame, and over 4 GB of main memory is a lot for it.

## From the Extra to the Esso, 24 December, late

`--town <dir> 60 out,foot` goes from the pavilion to the Esso at Oldswinford, 1.3 km: `out` without stopping at 30 mph, and `foot` at a walk over
eight lengths of it, 8 s of each. Both with `GLENGINE_CLOCK="steady pictures"`, nobody hurt, and **79 to 91% of the processor busy with other
builds**, so these are what it's like on a PC that's doing something else, and not what a frame costs. Middle, 99th of a hundred and worst, ms:

| | 30 mph | on foot |
| --- | --- | --- |
| frame | 6.7 / 16.0 / 220 | 6.9 / 11.5 / 48 |
| of it physics | 2.2 / 4.0 / 132 | 2.5 / 3.9 / 15 |
| of it squares coming and going | 0.0 / 1.1 / 214 | 0.0 / 0.9 / 40 |
| card | 2.3 / 5.0 / 8.5 | 2.3 / 6.0 / 8.1 |

Main memory was 2.3 to 2.5 GB all the way. In a run before it, with the processor at 76 to 100%, the same came to 7.5 / 29.5 / 94 and 10.9 / 25.7 / 35.

**The worst of them is a square that wasn't ready.** Squares are put together on threads that give way to everything else on the PC, and with every core
taken the next one hadn't been when the eye was 24 m from it, so the frame waited 0.2 s for it. That isn't put right.
