# Handover, 22 December

Not for committing. This is what `Handoff.MD` needs added at its end. It's a file of its own because your copy of `Handoff.MD` in the main folder has edits that aren't committed, and changing it on this branch as well would have stopped git merging.

## Where things are

- Everything is on the branch `store`, in `.claude\worktrees\store`. `blood`, `flesh`, `arsenal`, `powers`, `people` and `outside` are merged into it. Nothing is pushed.
- It isn't in `gore-and-graphics` until you say so. Your launcher still builds the old town.
- The `flesh` worktree has six files that aren't committed. They're only a profiler that was taken out on purpose, so there's nothing to rescue.
- `PROMPT-engine.md`, next to this file, is the prompt for whoever carries on. It takes over from `PROMPT-gore-and-graphics.md`.

## What the next session should know

- `sandbox --visit <dir>` is the test that matters. Run it after any change to people, the player, weapons or powers, and look at all 32 pictures. The suite passed all the way through while the player was spending 20 seconds of it on the floor.
- A body's own space starts at its centre of mass. For a point on something held, use `item.tip` and `item.grip`, which are already in that space, and not the lengths in `HandTool`.
- Anything made in the background goes through `workshop::later`, never `std::thread::spawn`. A parallel loop on a plain thread is shared out on the game's own threads and stalls the frame.
- `tools/cost.py` runs the old build first in every turn, and whichever goes second comes out about 0.6 ms slower. For small differences, run it both ways round.
- Fixed-step picture runs finish background work inside the frame, so their worst frames mean nothing. Use `--day <dir> clock` for stutter.

## Next, worst first

The README's "Left over" list under 22 December has them all. In order: the 60 to 200 ms frame when somebody's first wounded, the plain streets, then destruction, which had nothing done this time.

## Build folders

`target\w-render` belongs to `store`. The helpers' folders (`w-noyce`, `w-lag-phys`, `w-cars`, `w-noyce-base`, `w-lag-people`, `w-noyce-runs`) belong to branches that are merged, about 7 GB in all, and can go once you've agreed to the merge.
