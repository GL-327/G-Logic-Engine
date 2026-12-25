# The town past the High Street: what's built, what's known and what's a guess

The present street and the shop are in `HIGH-STREET.md` and `STORE.md`. This is what's being built on to them: the ring road all the way round, and Hagley Road from it to the Tesco Express at the Esso in Oldswinford. Each fact is one of these, as there:

- **Found**: a source says or shows it.
- **Worked out**: from something found: measured off a photograph or the laser scan, or from the order things come in.
- **Guess**: typical of a place like it. Nothing public says.

It's all built from a survey made on 24 December 2026 of OpenStreetMap, the Environment Agency's 1 m laser scan, photographs on Wikimedia Commons (looked at, none of them used in the game), the Food Standards Agency's list and Historic England's. What the build needs of it is in the repository; the survey itself, with its sources, was in `target/survey/` of the main checkout.

## The ground

`sandbox/src/shop/outside/heights.bin` is the ground every 4 m, 281 across from x -260 and 433 down from z -476, two bytes a height, in centimetres above the sales floor. Worked out (laser scan). It took the place of three tables that were cut from an earlier reading of the same scan.

- Those were right on the High Street and wrong further east. Measured before they went: within 6 cm down the middle of the High Street, 0.9 m out at (300, 60), 2.6 m at (400, 0) and 9.5 m at (400, -100), and Lower High Street was up to 3 m out at its north end.
- The High Street, 20 m either side of its middle, and the shop's own ground are held at what they were, and so is anything the old tables had to within 12 cm. The rest is the new scan's, with a slope between of 12 to 16 m.
- Checked by writing down where every door, roof and kerb was before and after: of 82 shop doors on the High Street none moved, and of 3,763 corners of its kerbs, roads and pavements one did, by 2 cm. What did move is what was wrong: the ring road's corner by up to 2.2 m, Lower High Street's end by 3.2 m, and the backs over towards the river by up to 11.5 m.

The speed work's walkers dropped through the present street near (285, 144), (278, 137) and (235, 85). Three faults were behind it and places like it, all in what was there, and they're put right for the old streets and the new:

- **Slits by the buildings' feet.** The pavement's pieces stop a few centimetres to 40 cm short of the walls in places, and somebody walking close in had nothing under them. Where no other piece comes next, a piece is now solid 45 cm further than it's drawn.
- **Nothing under the shops behind their windows.** At the first two places the walkers were inside the line of the shopfronts, past the sill, where the shop's floor doesn't reach. There's ground under every building in those streets now.
- **Pieces that weren't solid, or not where they were drawn.** Three, 99 m², were only drawn: two of them were Crown Lane. Others stood up to 40 cm higher than they looked, as a square whose corners aren't in one plane was made solid as if a sheet were stretched over it. They're cut into flat ones and each is made straight down from its own corners, so what's stood on is what's seen.

Three tests keep it so, over the present streets and their pavements: `nobody_falls_through_the_pavements` walks everywhere that can be walked to from the middle of the High Street, 25 cm at a time, in at the shops' doors as well; `walkers_feel_ground_under_them_all_down_the_high_street` feels for the ground as people do, every 20 cm along the edges of each piece of pavement and 6 cm either side; and `the_ground_is_solid_where_its_seen_to_be` casts down on every piece. It costs some 2,800 more solid things than there were, of 20,848.

## How it's divided

`sandbox/src/shop/outside/town/` has it. The town's in squares of 64 m, 18 across from x -256 and 28 down from z -512, and `town::near` makes all that's in any one of them, and `town::far` what's seen of it from 128 m and further, from nothing but the tables and which one it is. `outside/squares.rs` puts each together with whatever of the streets round the shop is in it, and the engine has it come and go (see `PERFORMANCE.md`). `GLENGINE_SQUARES=0` leaves the town out, to see what it costs. A building is in the square its middle's in, all of it; paving and what stands in the street go by their own middles.

| File | What it does |
| --- | --- |
| `roads_data.rs` | the roads' middles and widths, paths, what the land is, and the trees |
| `houses_data.rs` | the outlines and heights of 749 buildings the game hadn't got |
| `net.rs` | makes kerbs, pavements, lines and rounded corners out of the roads, each a flat outline laid over the land |
| `marks.rs` | what's painted on the roads and let into them, and kerbs let down |
| `cut.rs` | cuts a patch of ground up between all of those, with nothing overlapping and nothing missed |
| `ground.rs` | the ground of a square, solid just where it's drawn, and how it looks from far off |
| `under.rs` | the subways, and the bridges at the top of the ring |
| `open.rs` | ground that's kept open |
| `stood.rs` | lamps, lights, rails, walls, signs, stops, trees |
| `trees.rs` | trees as they are in December |
| `plots.rs` | front gardens, drives, low walls, hedges, car parks |
| `houses.rs` | the buildings: out of the kit of fronts, or by hand |

To change a road's width or line, change its corners in `ROADS`: the kerbs, corners, lines and pavements follow. A road that would have clipped a building was made narrower there, not the building: 14 were, all lanes and ways in but for two side streets.

## The roads

| Part | How it's known |
| --- | --- |
| The middle of every road, one-way parts, lanes, crossings and which have lights | Found (OpenStreetMap) |
| How high they lie | Found (laser scan), smoothed over 9 m along each road |
| Widths from kerb to kerb: 10 m round the ring, 8 m down Hagley Road and 7 to 12 m at the lights and the Esso | Worked out, good to about a metre |
| Pavement widths and the roundness of corners | Guess: 2.2 m round the ring, 2.6 m down Hagley Road, corners of 5 and 8 m |
| Double yellow lines round the ring and down Hagley Road | Found (photographs of 2010 to 2022), but that they run all the way is a Guess |
| Lane and centre lines, stop lines, zigzags, give-way lines | Guess: what the rules for road markings ask for |
| Red-brown surfacing up to the lights at the ring road, and either side of the crossing past the Bird in Hand; the yellow box at Hall Street | Found (C:3940330, C:3940326, 2014; C:6128661, 2019); where each starts and stops Worked out to 5 m |
| Drains, covers and mended places | Guess |
| Where the ground's grass, yard or paving | Partly Found (the map's parks, fields and car parks); round shops and offices a Guess |

## Under and over

| Part | How it's known |
| --- | --- |
| Subways: New Road at Market Street and at its east end, St John's Road at Duke Street, and Foster Street to the bus station | Where each runs, and which ends have steps: Found (OpenStreetMap, laser scan). How deep: Worked out from the road over them. Walls, lamps and paving: Guess |
| The one under Bath Road, by the Tesco | **Not built.** The scan's hollows at its two ends are filled in |
| The top of the ring: three low bridges over a hollow with paths through it | Found that they're there (OpenStreetMap), heights Worked out (laser scan); the look a **Guess**. The retaining walls and studded paving the council writes of aren't there yet |

## What stands along them

| Part | How it's known |
| --- | --- |
| Trees: where and how tall | Found (laser scan), 977 of them |
| Bus stops, post box, telephone kiosks, bicycle stands | Found (OpenStreetMap), moved to the pavement's edge |
| Traffic lights | Which crossings: Found. Where each pole is: Guess |
| Lamps, one every 33 m on one side and then the other | That they're grey with one short arm: Found. Places: **Guess** |
| Blue rails on Bath Road, at Hagley Road's corner and on the bend at Foster Street; bollards at the start of Hagley Road | Found (photographs), places Worked out |
| The green signs: over the road at Foster Street, and two at Oldswinford | Found (C:4015362, C:3940326, 2014). The second at Oldswinford's words weren't read but for A491 |
| Boarding round 27 to 29 Hagley Road | The nightclub there was pulled down from 2021. What's there now isn't known: an empty plot, a **Guess** |

## Between them

| Part | How it's known |
| --- | --- |
| Which houses stand back from the pavement, and how far | Found (OpenStreetMap), Worked out |
| What's in front of them: grass, blocks, flags or tarmac, a path to each door, a drive and a car where there's room, a low wall or a hedge or nothing | **Guess**, by the sort of house and the street: a street's walls are all of a height and a brick |
| Car parks: where they are | Found (OpenStreetMap), 19 of them |
| Their bays, 2.4 by 4.8 m with 6.2 m between rows, and which have cars in | **Guess** |
| Cars out in front of the two dealers on Hagley Road | Found that there are (C:7112442, 2022); which, a **Guess**. All the cars are the six shapes nobody made, with number plates nobody has |
| Trees: which kind each is | **Guess**, but for the pollarded planes by the dealers (C:7112442, 2022), the birches on the bank at Bath Road (C:7114330, 2022) and the conifers among those on Hagley Road's fields (C, 2013). It's December: most are bare |

`every_front_door_can_be_walked_to_from_the_pavement` walks from each of 660 front doors to the pavement and wants no wall, hedge, tree or car in the way.

## The buildings

Every outline is Found (OpenStreetMap) and every height Worked out (laser scan). What each one is comes from the map where it says; the rest is the kit's **Guess**.

### Kept open

Nine pieces of ground are kept open: grass and trees with railings round them, nothing built there and no name. Their outlines are in `sandbox/src/shop/outside/town/open.rs`, and a test fails if one of the map's buildings is put on them.

### The kit of fronts

`sandbox/src/shop/outside/fronts.rs` puts up a building nobody's described. It picks one of twelve sorts by what it's for, how tall and how big it is, whether it's one of a row and how near the old town it is (`sort_of`), and then the sort's own bricks, windows, sills, lintels, eaves, gutters, pipes, chimneys and roof. A street shares its brick and its roof; paint, doors and window frames are each house's own. The same building always comes out the same.

| Sort | What it's like |
| --- | --- |
| `Terrace` | 1870s to 1900s: a door and a window each, two sashes over, doors in pairs, some with bays and some painted |
| `Villa` | bigger, with two-storey bays, dressed stone, quoins and moulded doors |
| `Semi` | 1930s: wide casements in fours, brick below and render above, hipped roofs |
| `PostWar` | 1950s to 70s: wide plain windows, panels between them, low roofs |
| `Flats`, `Offices` | even rows of wide windows, with bands of concrete at the floors |
| `Shops` | a shop you can walk into with rooms over it |
| `Shed`, `Showroom` | cladding on a low brick wall; glass from end to end |
| `Church`, `Garage` | tall round-headed windows; up-and-over doors |

A front on the ring road or Hagley Road (`seen` in `uses_data.rs`) has real windows in real openings. Every other side, and every building further off, has them drawn on the wall with sills and lintels that stand out, which is about a tenth of what there'd be to put up.

**When something's known of a building**, say so in a `Known`, with only what's known, and the kit guesses the rest. The ring road's are in `fronts::KNOWN`, and Oldswinford's go in `town/houses.rs`, in its own `KNOWN`:

    Known { id: 278793419, sort: Some(Sort::Shops), wall: Some(Render(0xece8dc)), roof: Some(Tiles::Slate(0x565b66)), door: Some(0x7a1f22), ..NOTHING }

- `id` is OpenStreetMap's number. `wall`, `upper` (the floors over the ground one, if they're something else) and `roof` are colours as they're seen in a photograph, by what they're of: `Brick`, `Pale` (buff brick), `Render`, `Stone`, `Panels`, `Smooth`.
- `shops` is what's along its first side, from the left as you face it: each a `Shop`, with its name, its sign's colours and what it sells (`Trade`), as in `high_street.rs`.
- `dress` adds anything else to that side: bands, gables, words, a clock (see `terrace::Dress`).

**A building that's one of a kind** is made by hand: a function that's given its outline goes in `MADE` in `town/houses.rs`, and it has `terrace::raise` for walls, floors and roofs, and everything in `works.rs` for the rest. Give it a far form of its own if a plain block won't do.

Two of the outlines are the Tesco Extra's own and the mall's. The kit had put a whole shop up over each, one inside the other: the floor of the second lay 43 cm up through the first, across the whole sales floor, and shoppers found 5 places to stand at the shelves of 1,213. They're in `MADE` with nothing to put up now, so that trees and gardens still keep off their ground.

What the tests hold it to: windows and doors are inside their walls and clear of one another, whatever the length of the wall; no building's in another; every shop can be walked into; and everything known is of a building there is. To see it, `sandbox --shop <dir> town_` takes 34 pictures from set places along the route (`shop/pictures.rs`): add one that looks at what you've made.

## Who's about

The same people are in the street, the Extra, the Express and the Cross, all of them grown up: `shop/people.rs` says who they are and what they've got on, and the engine's `hair.rs` and `face.rs` what's on their heads.

- **Why so many were bald.** Everybody's hair was worked out from what's left over of their own number times a fraction, and with a number as big as the shop gave them there's nothing left over: it was nought for all of them. So every man past 25 was bald, everybody went grey at the same age, and every woman had the same bob. It's from a number of their own for each now.
- **Hair**: eleven ways of wearing it, of which a man past 25 is bald, or bald on top, 2 to 8 times in a hundred by his age, with it gone back from his brow more and more often from 27 on. A quarter of men have beards. Half of women dye the grey out. **Guess**, all of it, held to by `few_men_are_bald_and_no_way_of_wearing_hair_is_most_peoples`.
- **Hats and glasses**: a woolly hat or a cap on about one in four of those who've come in from outside, and glasses on half of those past fifty and a quarter of the rest. **Guess**.
- **Builds**: eight in place of four, over half of them above a body mass index of 25. Worked out (Health Survey for England), but how many of each is a **Guess**.
- Everybody has a face, hair and clothes of their own close to. From past a few metres they're drawn as figures that whoever's dressed alike share, each in their own colours; the body in its clothes is worked out once for everybody dressed that way, and the head by itself.
- One man and one woman are made before the game starts, and the rest are drawn as them till their own is ready. Nobody was there to be seen at all for the first ten to twenty seconds before that.

## Oldswinford

What's done as itself there is in `sandbox/src/shop/outside/town/oldswinford/`: a file for each place, with its ground, what's painted on that, its walls and what stands round it. `mod.rs` has what of the roads is laid out there instead of in `roads_data.rs`, `check.rs` is what the tests go round each with, and `houses.rs` puts them up through `MADE`.

### The Esso and the Tesco Express, 127 Hagley Road

`esso.rs` has the plot, the canopy and the shop, `shop/express.rs` what's stood in the shop and who's there, and `shelving.rs` stocks its shelves off the Extra's own list. Shelves, tills and stands are always there, as the Extra's are; the rest comes and goes with its square.

| Part | How it's known |
| --- | --- |
| The shop's outline with its corner cut off, the canopy's, and that it's one storey with a flat roof, 3.3 m to the eaves | Found (OpenStreetMap), heights Worked out (laser scan) |
| The canopy: red band, white end with the badge on it, white ribbed underside, two pairs of square white columns, top 5.7 m and underside 4.7 | Found (C:2573159, **2011**), heights Worked out. Esso has changed its look since, and what it's like now isn't known. Which end is white: a **Guess** |
| Pumps: two islands of two | **Guess**, from the canopy's size. What they look like, what's on their screens and that they take cards: Guess |
| Way in at the north, way out at the south, one way | Found (OpenStreetMap). How wide each is, the arrows and the places to park: Guess |
| Six grey vent pipes, two joined over the top; a price sign by the way in; a clipped hedge behind the low wall at the corner | Found (C:2573159, C:1294454), places Worked out to 6 m. What's on the price sign and the prices: Guess |
| The telephone mast at the corner | Found (OpenStreetMap: Vodafone's, a tube). How tall, 14.7 m: Guess |
| Cash machine on the north side, by the path from Glasshouse Hill | Found that there's one there (OpenStreetMap); that it's in the wall Worked out from where the path stops |
| That the corner's cut off for the way in | **Guess**: it looks straight at the way in off the road and down the path |
| The shop's front, bricks, glass and sign, and everything in it: the counter, three machines to pay at, 13 bays of fridges, three runs of shelves, freezers, the store and the office | **Guess**: what the shops they have at Esso's are like. No photograph of it was found |
| Coffee machine and lottery stand | Found that it has them (listings); where they are Guess |
| Eight people, two of them staff | Guess |
| No car wash | Found: no listing or map has one |

What photographs would settle, most useful first: the shop's front from the pumps; the canopy and the price sign as they are now; the shop from just inside its door.

### The Cross, Glasshouse Hill

`cross.rs` has the outside, the patio and the car park, and `taproom.rs` what's in it and who.

| Part | How it's known |
| --- | --- |
| Outline, 18.6 by 12.3 m, two storeys, eaves and ridge | Found (OpenStreetMap), heights Worked out (laser scan) |
| Render: slate grey below over a darker plinth, white above, a string course between; red-brown plain tiles, hipped; two big grey stacks with stepped tops; dark small-paned casements in threes; a round window low down by the east door; a two-storey canted bay on Hagley Road; lanterns, chalk boards, a dish | Found (C:8348392, September 2025, and three earlier) |
| Two shaped gables with small curved shoulders, and the name in raised gold with "at oldswinford" under it on the one by the corner, with a stack on its point | Found. Where along the front the second one is: a **Guess** |
| How many windows there are along each wall and where, and what's on the chalk boards | **Guess**, as near as the photographs show |
| Doors: in the gable, at the east end, and from the car park | Found. The floor's 20.70 m up: a step up from the corner, one down at the east end and level at the back, Worked out from the ground outside each |
| A flat-roofed one-storey wing along the car park | Found. That it's 4 m deep: Guess |
| Patio on Hagley Road's side behind a brick wall with rails; a car park at the back, off both roads; a board with an arrow | Found. The tables, the marked places and the cars: Guess |
| Inside: one L-shaped bar in light and dark greys, televisions and a pool table | Found (CAMRA, 2024). Which way round it is and where everything goes, the fire, what's on the bar, the fruit machine and the decorations: **Guess** |
| Nine people, two of them behind the bar | Guess |

Upstairs, the kitchen and the toilets are shut: there's nothing behind those doors.

