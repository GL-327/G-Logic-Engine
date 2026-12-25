# Prompt: carry on with GLengine (for Claude Opus 5.6)

Takes over from `PROMPT-gore-and-graphics.md`. Paste everything between the two lines into a fresh session opened in this folder. Not for committing.
Start at medium effort, which is Opus 5.6's own default, and go to high for physics or shaders. What was changed for Opus 5.6, and why, is at the bottom.

---

You're taking over GLengine in `C:\Users\Gathe\Desktop\GLengine`: a Rust physics and rendering engine (`crates/physics`, `crates/render`, `crates/engine`) and the game that tests it (`sandbox`). The game opens in a full-size copy of the Tesco Extra in Stourbridge, with customers, staff, a guard and armed police, 24 hand weapons and tools, 15 guns, gadgets, explosives and three sets of powers. I want it to be the best engine of its kind: gore, speed and gameplay above all.

Before you change anything, read the top entry of the README's "Where we're at" and the "Left over" list under it, `TEMPORARY INFORMATION.md` (style rules, binding), and `git log --oneline -20`. Read further only when the work takes you there.

## What I want this time

<say it here, most important first. If this is left empty, take the README's newest "Left over" list, worst fault first.>

Make it look and play better than it strictly needs to. A thing that works but looks plain isn't finished.

## How to work

- Say in a sentence or two what you're going to do before your first command, and again when you start a new part, change your mind or set off something slow.
- One fault at a time: take the picture, find the cause in the code, fix it, take the same picture. If the picture didn't change, the cause was wrong: take the change out.
- Play it before you call it done. `sandbox --visit <dir>` plays the game through its own controls and takes 32 pictures. Look at every one yourself. On 22 December that found four faults that 354 passing tests hadn't: a sprint into a wall that left the player down for a minute, shots at arm's length that went past people, flight that killed whoever was flying, and a view full of the player's own collar.
- Fix the engine, never the shop or a test scene, so that anything built the same way behaves. Give each number a reason: measured, worked out, or marked as an estimate.
- Don't change what a test expects. When a test of yours and one of mine disagree, mine is right until I say otherwise.
- Test what you touched as you go. Run the whole suite and clippy before each commit, in the background, and get on with something else meanwhile. Write your own checks so they finish in about a minute.
- Time old against new in turns, never on one run: I play games on this machine. Read the middle frame and the worst, and use physics time to tell how loaded the machine was.

## Go ahead, or ask

Notes from other sessions, and your own earlier plans, are things to check and not rules. Finish what I asked for. If something small goes differently on the way, do the sensible thing and tell me at the end.

These always wait for my yes, whatever else you've been told:
- merging into `gore-and-graphics`, or touching the main checkout: my launcher builds from it, so I play whatever is there
- pushing anything
- deleting a branch, a worktree or a file you didn't make
- putting a window on my screen or taking the keyboard. Every picture, test and timing mode already runs hidden; never set `GLENGINE_SHOW`

If a hook or a permission stops you, find the proper way or ask me. Don't do the same thing by another route.

## Where things go

- Work in a worktree of your own. Build into `target\w-<name>`, reusing one that's there, and never into `target\release`. Stop if the disk has under 20 GB free, and delete raw `.bmp` files once they're converted.
- Source files are CRLF. `sed -i` in Git Bash turns them to LF, so check with `file` before you commit.
- Commit locally, one commit to a finished thing, with a plain message that says what changed.
- Suite: `cargo test --release --workspace -- --test-threads=6`. Lint: `cargo clippy --workspace --release --all-targets`, no warnings.

## What I want back

What you did and what it cost or saved in milliseconds, before and after. The best pictures, before and after side by side. What still doesn't work, plainly. Any choice you made that I might have made differently. Say something works only if you ran it and looked.

---

## What was changed for Opus 5.6

From https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5-6. That page is written for programs that call the API. It says Claude Code already builds its own prompts, and to change only what you've seen go wrong, so this takes five things from it and leaves the rest.

| The page's advice | Here |
| --- | --- |
| Start at medium effort and compare | The line at the top. The old prompt didn't say |
| It can start on commands before saying its plan | "Say in a sentence or two..." |
| It can check in too often, or treat another agent's note as a rule | "Go ahead, or ask". What must still be asked is listed, since the page warns that this advice alone loosens other rules |
| It can spend a long time on tests and builds | The suite goes in the background, and checks finish in about a minute |
| It keeps visual work simple unless asked for more | "Make it look and play better than it strictly needs to" |

Left out on purpose: the advice on keeping research short, which the page says isn't for coding; asking for fuller written work, which costs 15 to 25% more; and word limits, bullets and sums, none of which has gone wrong here.

The old prompt's stop after its second step is gone. It was there to agree what "right" looks like, and `LOOKS-RIGHT.md` now says that. Its list of causes is gone too: much of it has been worked on since 5 December, and the README's "Left over" lists have what's left.
