# What right looks like

The definition of done for the gore and graphics work. Change anything here before step 3 starts. Not for committing.

Each item says what a real one looks like, which picture will prove it, and how far today's picture is from it. Numbers marked (R) are from `RESEARCH.md`. The rest is how forensic pathology and surgical texts describe these wounds, written from memory and not looked up again for this list: tell me if you want any of it sourced before it is built to.

Today's pictures are in `target\measure\today`, taken with `python tools\shots.py target\w-measure\release\sandbox.exe target\measure\today`. The same command gives the same pictures again (330 of 330 matched, pixel for pixel, on 5 December). They were taken on this machine's RTX 5070, so the scene is drawn at full size; the laptop draws it at three-quarters and scales it up, which `GLENGINE_SCALE=0.75` in front of the same command reproduces. Close-ups are named `<case>_m<opening>_<when>`: `fresh` is 0.17 s after the wound, then `2s`, `10s` and `1h`. Their scale is in `scale.txt` there: 1 px/mm means a 720 mm high frame, 16 px/mm a 45 mm one.

"How far" is one of: **close** (right in kind, wrong in detail), **part** (some of it is there), **far** (reads as something else), **missing** (the engine doesn't do it).

## 1. A fresh incised wound

**Right.** Longer than it is deep, with clean straight edges: no scraped or bruised margin, nothing bridging the gap. Skin is under tension, so it gapes into a spindle, widest in the middle and tapering to a point at each end, wider across the skin's tension lines than along them (R): a cut across a thigh stands 1 to 2 cm open, one along it stays nearly shut. One end is often shallower where the blade left. The edges turn out a little where fat pushes past them. The walls show, in order from the surface: dermis as an off-white band 1 to 3 mm thick with pinpoint bleeding along it; fat as wet pale-yellow lobules a few millimeters across that bulge out past the skin edge; the deep fascia as a thin white glistening sheet; muscle, dark red, in bundles about a millimeter across, drawn back so the belly has a hollow where it was cut across its fibers and hardly any where it was cut along them. For the first second the walls are pale, then blood fills from the depth and from the edges, lies along the lower lip and spills at its lowest point. Everything in it is wet and takes sharp highlights.

**Proof.** `gash_thigh_m0_fresh` and `blade_slash_m0_fresh` (2 px/mm), `blade_draw_m0_fresh` (4 px/mm), `wrist_cut_m0_fresh`: at 4x the rim is one smooth line with no steps or slivers, the dermis band is unbroken all the way round, lobules and bundles can be told apart, and the far wall is darker than the near one by how the light falls, not by a painted gradient. `gash_thigh` (across the thigh) beside `gash_chest` (oblique) shows the difference in gape.

**Today: part.** The spindle shape and the taper are there. Fat shows as a flat yellow stripe on the upper lip only. The inside is one flat dark red with no bundles to be told at 2 px/mm and nothing to say how deep it is. The rim is stepped at the mesh's scale with pale slivers along the lower lip. No eversion, no bulge, no pale first second: blood is there at once as full-width bands.

## 1b. A light cut

**Right.** A knife's edge drawn down someone's side with a few newtons behind it parts the epidermis and some of the dermis and nothing else. It is a hair-fine line that doesn't gape (under a millimeter), pale for a moment, then a row of small beads of blood along it that join into a thin line and may send one narrow trickle down. No fat shows. Depth follows the force and how far the edge is drawn: a scratch under half a millimeter hardly bleeds; 1 to 3 mm into the dermis gapes less than 2 mm and beads; only firm pressure gets through to fat and opens it by several millimeters. (R: a sharp point goes through skin at 10 to 20 N.)

**Proof.** `blade_tap_m0_fresh` and `blade_draw_m0_fresh`, and a new case to add: a knife laid on the flank and drawn down it at about 3 N, 10 N and 30 N, pictured at 8 px/mm or closer, with the depth of each printed.

**Today: far.** `blade_tap` (1 J) leaves a thin red line, which is right. `blade_draw` (4 J, 6 N) opens an eye 68 mm long and about a centimeter wide with yellow fat showing: a gash, where it should be a line. Two things to check before believing a cause: how `flesh::blade_reach` turns so little energy into that depth, and the least a wound can be open, which is about 1.4 mm each side whatever made it (`FINE * 0.53` in `Carve::clears`, so the wall grid has something to draw) on a skin mesh of 9 mm.

## 2. A laceration

**Right.** Skin split by a blunt blow, usually over bone (shin, scalp, brow). Ragged, irregular edges with a scraped and bruised margin a few millimeters to a centimeter wide, red-purple. Strands of nerve, vessel and fibrous tissue bridge the gap in its depth, which is what tells it from a cut. One side is often undermined, the skin sheared off what lies under it. Crushed fat, hair and dirt carried in. Over the skull it is often star-shaped. It bleeds less briskly than a cut at first.

**Proof.** `ball_shin_m0_fresh` (4 px/mm) and `ball_head_m0_2s`: ragged outline, bruised margin, at least a few strands across the gap, bone seen at the bottom of the shin's.

**Today: far.** `ball_shin` is a clean rectangular window with layered sides, as if punched out, with a straight rod of blood standing out of it. No scraped margin, no bruise round it, no bridges.

## 3. An entry wound

**Right.** A round or oval hole a little smaller than the bullet, because skin stretches and springs back: a 9 mm round leaves 6 to 8 mm. Its edge is turned in. Round it is an abrasion collar, a ring of scraped skin 1 to 2 mm wide, red-brown and darkening as it dries, wider on one side if the bullet came in at a slant, often with a dark ring of wiped-off grease inside it. Nothing stands proud of the skin and no fat shows: it is a dark hole. It bleeds little at first, a slow dark ooze. Over bone at contact range it tears into a star.

**Proof.** `9mm_chest_m0_fresh` (16 px/mm), `9mm_head_m1_fresh` (16 px/mm), `556_torso_m0_fresh` (24 px/mm): round hole of the right width for the scale, collar visible, edge turned in, nothing pale standing round it.

**Today: far.** The hole is a polygon two to three times too wide. A flat white ribbon stands round it (the seam between skin and wound wall). A yellow slab of fat shows inside like a wedge. No collar. The blood beside it has straight-sided, crystal-like edges, and the stream from the 5.56 is a glossy segmented rod. At this scale the skin's own relief is a net of cells 2 to 4 mm across, about ten times too coarse.

## 4. An exit wound

**Right.** Larger than the entry and irregular: a slit, a star or a crescent, with the edges turned out and tags of fat and muscle hanging in it. No abrasion collar unless the skin was pressed against something. It bleeds more. A rifle round that broke up leaves a ragged crater several centimeters across (R: the 5.56 fragments above about 820 m/s). In the skull the bone is bevelled outwards.

**Proof.** `556_thigh_m1_fresh`, `9mm_hand_m1_fresh`, `308_head_m0_2s`: edges turned out, tags of tissue, clearly bigger and rougher than the same shot's entry.

**Today: far.** `556_thigh_m1` is the same kind of hole as the entry with a white flap and a yellow lump; nothing is turned out. The 9 mm head exit is hidden by hair, which is right, but the hair round it isn't matted or wet.

## 5. An amputation's face

**Right.** Not a flat slice. The skin draws back 1 to 2 cm from the cut. Each muscle draws back by its own amount, so the face is stepped and the bone stands proud by 1 to 3 cm. The muscles sit in compartments parted by white sheets of fascia. The bone's end is a pale ring of cortex round red marrow that oozes. Arteries have pulled back into the muscle and spurt from inside it; veins gape; nerves are white cords. Within a few seconds the whole face is covered in blood that runs off its lowest edge.

**Proof.** `arm_off_m0_2s`, `leg_off_m0_2s`, `head_off_m0_2s`, `fingers_off_m0_fresh`: bone proud of the muscle, muscle bellies at different heights with white between them, skin edge back from the face, the face wet and bleeding from its low edge.

**Today: part.** The layers are in the right order, but as a flat diagram: even rings of skin, yellow fat and one red field, bone flush with it, the neck's spine too small, no compartments to be seen at 1 to 2 px/mm, and it looks dry. The artery's stream leaves it as a kinked wire.

## 6. Blood

You've asked for flow, bleeding, pooling and staining to be far more real, so this goes near the top of step 3.

Blood is about 1060 kg/m³, shear-thinning, and stands about 1.5 mm deep on a floor it doesn't soak into (R). Small spatter dries in about half an hour at 24 °C; a pool takes hours; the color goes from red through maroon and brown towards black (R).

### 6a. A film on skin
**Right.** Scarlet and see-through where thin, so the skin shows orange-red through it; deep crimson to nearly black where it is half a millimeter or more. The edge is a meniscus: thicker and darker than the middle, with a bright line of highlight along it. Smooth and glossy. **An hour on:** matt and brown-red, dried from the thin edges inward, cracked along skin creases.
**Today: far.** Flat dark red with a speckled grain inside and edges that are straight-sided or serrated. No thin, see-through part.

### 6b. A run down skin
**Right.** Starts at the lowest point of the wound's lip. One to three rivulets 2 to 4 mm wide, each with a thick bead at its head and a thin, paler tail behind, wandering a little with the skin's relief and its hairs, moving a few centimeters a second, later blood following the wetted track. It drips off at the bottom. **An hour on:** a thin dark track with darker edges and a dried drop at its end.
**Today: far.** `gash_thigh_m0_10s`: four straight parallel bands 8 to 10 mm wide, the same width top to bottom, starting across the whole wound, with granular edges. On someone who has fallen and rolled (`leg_off_m0_2s`, `blast_m0_2s`) they cross into loops and scribbles with white highlights like ribbon.

### 6c. A bead
**Right.** A dome 2 to 5 mm across standing on dry skin with a steep edge, a dark core and one bright highlight. A scratch gives a row of them along its line. **An hour on:** flat, dark, crusted.
**Today: part.** `blade_tap` leaves a thin red line, which is right; the beads on it are blobs that run together.

### 6d. A pool
**Right.** 1.44 ± 0.19 mm deep on tile (R), with a smooth rounded outline that surface tension draws, lobes where the floor dips, a meniscus at the edge, and a surface that mirrors the sky. Deep dark red. After ten minutes or so it gels, darker, with a straw-colored rim of serum. **An hour on:** skinned over, dry and dark at the rim, still wet in the middle (R: dry right through at about 8.5 h, cracked at about 25 h).
**Today: far.** `leg_off_whole_10s`: round matt discs with evenly spaced spines like a flower, all much alike. Nothing reflects. No clotting or drying of pools at all (not started).

### 6e. A soak in cloth
**Right.** Wicks along the weave, so the edge is feathered and the patch is bigger than the wound under it; darkest and wettest in the middle. Wet cloth is darker, clings to the skin and shines a little. It drips from the hem once it can hold no more. **An hour on:** stiff, maroon to brown, with a darker ring at its edge.
**Today: part.** `gash_dressed`: the shirt takes a stain but doesn't look wet or cling, and the edge isn't feathered. To be looked at closer once there is a close picture through cloth.

### 6f. A smear
**Right.** Streaks along the way the hand or body moved, thinning to a feathered trailing edge, with finger marks in a handprint. A pool that was part dry when wiped leaves its dried rim behind as a ring.
**Today: missing.** No smears, handprints or footprints (not started).

### 6g. Bleeding itself
**Right.** Cut dermis oozes from many small points within a second or two. A vein wells dark and steady and stops when pressed. An artery is bright, comes in beats, and weakens as pressure falls. Skin stops by itself in about five minutes (R); a pool gels in ten or so. On someone lying down, blood gathers in the hollows of the body, drips from its lowest point, and soaks into hair and cloth before it reaches the floor.
**Today: part.** What bleeds, how fast and for how long goes by the vessel cut and the person's pressure (in the engine since the "bleeding by vessel" pass). What is wrong is everything in 6a to 6f: how that blood looks and moves once it is out.

## 7. An arterial pattern on a wall

**Right.** A cut carotid beside a wall throws a stream at each heartbeat, and the stream's end rises and falls with the pressure wave, so the wall takes a line of separate arcs, one a beat, each a row of large long stains with their spines pointing the way the blood was travelling, heaviest at the top of the arc. The arcs shift along and drop as the person moves and falls, and get smaller as pressure fails. The big stains sag into vertical runs that reach the floor and pool there. Bright red.

**Proof.** `throat_room_whole_2s` and `_10s`, `groin_room_whole_10s`: separate arcs that can be counted against the pulse, separate stains within each, lower and smaller later.

**Today: far.** One tight cluster of thin vertical streaks in a band about 30 cm wide. No arcs, no separate stains. `groin_room` leaves nothing visible on the wall at all.

## 8. Skin, eyes, lips and hair, in daylight and in shade

**Right.** *Skin* in sun has a soft edge to its shadows with a red tinge in it, from light scattering under the surface; a sheen on forehead, nose and cheekbones; redder cheeks, nose, ears and knuckles (R). Pores show only from very close. In shade it is lit by the sky and still looks alive, not grey; creases darken to red-brown, not black. An ear with the sun behind it glows red. *Eyes* are wet: a sharp highlight on the cornea, a white that isn't pure white and is shaded under the upper lid, a darker ring round the iris, a line of tear along the lower lid, fine tapered lashes in small clumps. *Lips* are a different surface from skin: redder, smoother, with fine upright lines, a soft border and a slight wet sheen inside. *Hair* reads as a mass with a band of highlight across the strands, a soft edge against the sky, and an uneven hairline of short fine hairs.

**Proof.** `portrait_01` to `06` (faces), `portrait_09_eyes`, `portrait_07_side`, `portrait_08_hand`, and the same faces turned away from the sun (to be added to `--portraits`: there is no shade picture yet). Finer faces are item 10.

**Today: part.** Skin is evenly colored and matt with a fine sparkle of noise, shadows on it are stepped, and there is no red in their edge. Eyes have a fair iris, but lashes are thick straight rods, the inner corner is a pink blob, and there is no wet line. Lips are thin and nearly the skin's own color. Hair is a brush of flat spikes with a saw-toothed outline and an abrupt hairline. All six faces are one shape.

## 9. The world

**Right.** Grass with no black dashes in it. Mortar lines that stay lines at any angle and distance. Brick, stone and slate that don't shimmer or draw arcs as the view moves.

**Proof.** `town_street`, `town_cottage`.

**Today: part.** `town_cottage`: the brick wall on the right draws curved bands (its mortar lines beating against the pixel grid). Grass is one flat green from here. Neither town view is close on grass or slate yet: a third view will be added for those.

## 10. What people are made of

**Right.** Fine enough that the face stops looking like a mannequin and a small wound can be small. A face needs its eyelid crease, lip border and nostril rim, which are about a millimeter; a light cut is under a millimeter wide. So, as targets to be measured against what they cost, not promises: the face at 1.5 mm with lips, lids and nostrils at 0.75 mm (today 4 and 2); the body at 4 to 5 mm and hands at 2 (today 9 and 4.5); skin split down to half a millimeter round a wound as it is made; tissue cells of 3 mm in the head and hands (today 6 everywhere; halving them everywhere is eight times the memory); wound walls on the wound's true surface, with no least width. People's faces differ in shape, not only in color.

**Proof.** The portraits and every close-up above at their stated scales, with the count of skin vertices, cells and wall vertices and the cost of building them printed beside each.

**Today: far.** Skin is 9 mm on the body, 5.5 on the head and 4.5 on the hands (`flesh.rs`), cells are 6 mm (`cells.rs`), walls 2.6 mm (`carve.rs`). Six faces, one shape.

## 11. Layers that are things of their own, and a ballistic dummy mode

**Right.** Skin, fat, each muscle, each bone, each organ, the vessels and the blood can each be drawn alone, hidden or made see-through. In the dummy mode, switched on and off while it runs, soft tissue is clear gel with a slight tint, bones and organs are solid inside it, blood is blue so its path shows, and a round's track stays in the gel as it does in ordnance gelatin: the narrow neck, the cavity where it yawed, the cracks the stretch left. What is hurt underneath is worked out exactly as in the ordinary view.

**Proof.** A new picture mode: the same shot and the same cut in both views, side by side.

**Today: part.** Every structure has a shape (`anatomy.rs`), and the shader paints those onto a cut face. `--xray` draws the bones solid and a shot's channel. But only skin has a surface of its own: fat, muscle and organs are drawn only where something has cut through them. There is no dummy mode.

**One caution.** You want this to stand in for tests on people and on costly dummies. Many of the engine's tissue and wound numbers are estimates (the README and `RESEARCH.md` say which), and none has been checked against a measured shot. Before anyone relies on it, each round needs firing into a plain gel block in the engine and setting against published gelatin results (depth, where it yaws, how wide the cavity), as `--drive` does for the cars. I'd add that table with this item.

## 12. Bodies

**Right.** A man's and a woman's build, each from measured breadths and girths, and what differs inside as well as out: the pelvis, where fat lies (hips, thighs and breasts on a woman, the belly on a man), the breasts as fat and gland, the organs of the pelvis. On top of the build, two sliders: fat, which thickens the layer under the skin where that sex carries it, and muscle, which swells each muscle's own form, so both change what a blade or a round meets and not only the outline. External genitalia are anatomy like the rest (skin, erectile tissue, testes, urethra, and their vessels, so a wound there bleeds by what was cut) and can be switched off for either sex, which leaves the smooth figure of today.

**Proof.** `--portraits` with both builds at three settings of each slider, front, side and back, unclothed and clothed; `--anatomy` slices through each pelvis and through a thin and a fat belly; the same shot into a thin and a fat thigh.

**Today: missing.** One build, a man's, smooth. Everyone is that one body scaled by height: there is a single template (`flesh::template`, used in 104 places) holding the shapes, the tissue cells, the skin and the collision hulls. Builds, sliders and the finer skin of item 10 all need the same change first, a template for each distinct body in place of one for everybody, so they are best done together.

## 13. Clothes

**Right.** A wardrobe for each build, every piece put on or taken off by itself and in any color: underwear (briefs and boxers, knickers, a bra), shirts and blouses, T-shirts, trousers, skirts, dresses, socks and shoes. Each has a fit, from close (it follows the body, creasing at the joints) to loose (it hangs from where it is held, the shoulders or the waist, and swings), and is cut to the body it is on, so it sits right on any setting of the sliders with no skin showing through and no cloth inside the body. Layers lie over each other in order. Cloth is cut, holed, soaked and torn as it is now.

**Proof.** A new picture mode: each garment on each build, close and loose, standing, arms raised and sitting, in three colors; the armpit, the collar and the hem close up.

**Today: part.** Five pieces, cut for the one build: a long shirt, hose, trousers, a padded jack and shoes (`cloth.rs`). A color can already be set through the garment's fabric. There is no fit to choose, no underwear, skirt, dress or blouse, and one garment doesn't lie on another. Known faults from the README: a spike at the shoulder of the collar, a fold at the back of the armpit, cut cloth with no thickness.

## 14. Moving

**Right.** For the player: the body answers at once and without a lurch. Walking starts within a tenth of a second of the key, stops in a step or two, and turns where the view turns; feet stay where they are planted; the head and the view don't bob or jitter; aiming and swinging follow the mouse with no wait that the body's own weight doesn't explain. For everyone else: they walk in curves, not straight lines joined by turns on the spot; slow before a corner, lean into it, shorten their steps on stairs and slopes; go round each other; start and stop like people, with the weight shifting first.

**Proof.** This can't be a still. A new mode that drives the player through a set of moves (start, stop, turn, sidestep, run, swing, aim) and some walkers along a set route, and prints: the delay from key to movement, the time to walking speed and to a stop, how far a planted foot slips, how much the head and the view shake (the size of their jerk), the time for an aim to settle, and for walkers how sharply their heading changes and how long they stand stuck. Before and after, as for frame cost.

**Today: far, by your account and the README's.** None of it has been measured. The README says: balance and walking push the whole figure from outside instead of working through its joints; a step moves the foot along a set path; aim takes about a second and a half to settle; two-handed weapons stay in guard; there is no climbing; walkers fight one attacker at a time and move stiffly.

## What can't be judged from a still

Whether edges crawl or sparkle as the view moves. That needs two frames a small camera step apart and the count of pixels that changed between them: to be added with the stable-pixels work, since it is that work's own proof.
