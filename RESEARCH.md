# Research notes

What real bodies, blood, masonry and debris do, gathered to tune GLengine against. Numbers marked *(snippet)* came from search summaries and should be checked against the full source before they're relied on; *(estimate)* is a calculation, not a measurement, and *(unsourced)* was written from general knowledge without looking a source up, so treat it as a starting guess. Gaps are listed at the end of each section.

## Joints

Range of motion, active, degrees (Norkin & White 1988, via McGraw-Hill goniometry tables):

| Joint | Range |
| --- | --- |
| Shoulder | flexion 0-180, extension 0-40, abduction 0-180, internal rotation 0-80, external 0-90 |
| Elbow | flexion 0-150 |
| Forearm | pronation 0-80, supination 0-80 |
| Wrist | flexion 0-60, extension 0-60, radial deviation 0-20, ulnar 0-30 |
| Hip | flexion 0-100 (passive about 112 ± 10, Van Arkel et al. 2015, J Biomech 48(14)), extension 0-30, abduction 0-40, adduction 0-20, internal rotation 0-40, external 0-50 |
| Knee | flexion about 138-142 supine (CDC joint ROM study) *(snippet)* |
| Ankle | plantarflexion 0-40, dorsiflexion 0-20 |
| Neck | flexion 80-90, extension 70, lateral bend 20-45, rotation about 90 *(snippet, weak)* |

Passive joint moments follow M = exp(β(θ − α)) (Silder et al. 2007, J Biomech 40(12)): hip flexors β 5.1, α 19.5°; hip extensors β 2.0, α 27.3°; knee flexors β 5.8, α 12.8°; knee extensors β 3.5, α 101.9°; ankle plantarflexors β 4.9, α −3.4°. Riener & Edrich 1999 has double-exponential fits (coefficients not retrieved).

Passive damping: knee about 1.0 N·m·s/rad (Riener & Fuhr 1998) *(snippet)*; shoulder about 0.1 *(weak)*.

Failure: neck Nij intercepts tension 6806 N, compression 6160 N, flexion 310 N·m, extension 135 N·m (Kleinberger et al. 1998, NHTSA); ACL ultimate load 2160 ± 157 N in young knees (Woo et al. 1991) *(snippet)*; shoulder dislocation at about 600 N muscle force in a cadaver study *(snippet)*.

Gaps: thoracic and lumbar ranges, knee rotation, ankle inversion/eversion.

## Body segments

de Leva (1996), adult male, as fractions of body mass, centre of mass as a fraction of length from the proximal end, radii of gyration as fractions of length (via the BMClab BodySegmentParameters notebook):

| Segment | Mass | CoM | k sagittal | k transverse | k long |
| --- | --- | --- | --- | --- | --- |
| Head | 0.0694 | 0.5976 | 0.362 | 0.376 | 0.312 |
| Upper trunk | 0.1596 | 0.2999 | 0.716 | 0.454 | 0.659 |
| Middle trunk | 0.1633 | 0.4502 | 0.482 | 0.383 | 0.468 |
| Lower trunk | 0.1117 | 0.6115 | 0.615 | 0.551 | 0.587 |
| Upper arm | 0.0271 | 0.5772 | 0.285 | 0.269 | 0.158 |
| Forearm | 0.0162 | 0.4574 | 0.276 | 0.265 | 0.121 |
| Hand | 0.0061 | 0.7900 | 0.628 | 0.513 | 0.401 |
| Thigh | 0.1416 | 0.4095 | 0.329 | 0.329 | 0.149 |
| Shank | 0.0433 | 0.4395 | 0.251 | 0.246 | 0.102 |
| Foot | 0.0137 | 0.4415 | 0.257 | 0.245 | 0.124 |

Thigh length about 0.245 × stature, foot about 0.152 × stature.

Gaps: segment densities, bone fraction per segment (Clarys & Marfell-Jones 1986), bone masses.

## How bodies move when hit

- A 5.56 mm round (about 4 g at 900 m/s, 3.6 kg·m/s) can't knock a 75 kg person over: at most 0.05 m/s even if all its momentum stayed in the body *(estimate)*. People fall when shot for physiological reasons.
- Knockout: muscle tone goes within tens of milliseconds and fighters are down within about 1 s; about two-thirds show a "fencing response", one arm out, one flexed (Hosseini & Lifshitz).
- Blunt blows on a 75 kg body, upper bounds *(estimate)*: 25 kg at 5 m/s gives 1.25 m/s with 75% of the energy lost to deformation; a punch up to 0.4 m/s (peak force about 4 kN, head accelerations 20-60 g); a bat 0.36 m/s; a sword 0.16 m/s.
- Pedestrian throw: Searle and Wood models, about ±10 km/h accurate; roughly 5, 13 and 25 m at 30, 50 and 70 km/h *(estimate)*.
- Crash dummy necks are 2-4 times stiffer than cadaver necks.

## Tissue and bone

| Property | Value |
| --- | --- |
| Density | brain 1040, fat 950, liver 1060, muscle 1050 kg/m³ *(snippet)* |
| Skin tensile strength | 21.6 ± 8.4 MPa at 54 ± 17% strain (excised); 27.2 MPa at 25% strain at impact speed (arXiv 1302.3022) |
| Cortical bone | tension 90-170 MPa, compression 70-200 MPa; femoral 135 MPa tension, 205 MPa compression (Annual Review of Biomedical Engineering) |
| Cancellous bone | compression 0.1-30 MPa |
| Femur | fractures at about 10 kN, about 550 J at the knee (SAE 741190); 10.6 ± 2.7 kN in knee impacts |
| Skull | intact to about 11.7 kN, fractures at about 19.4 kN (1967 Stapp study) |
| Ribs | 4 fractures at about 6 kN, extensive at 8.2 kN (same study) |
| Crash criteria | HIC under 1000 (36 ms); rib deflection 21 mm for 25% AIS 3+ risk |

Bending breaks a bone transversely or obliquely with a butterfly fragment on the tension side; a direct blow gives radiating oblique lines and comminution; axial load adds more pieces (Cohen et al. 2016, 2017).

Gaps: Young's moduli of muscle, lung, brain and liver; muscle failure strain; humerus and forearm fracture energies.

## Blades

- A sharp knife punctures skin at 10-20 N, 9-12 N at speeds up to 9 m/s; denim adds up to 50% (Ní Annaidh et al. 2013, Forensic Sci Int 233). Tip radius matters more than edge sharpness (Gilchrist et al. 2008).
- Swing energy: estimates of 60-130 J for a sword or axe, up to about 330 J *(informal, not measured)*.
- A chopping blow fractures an ulna at about 15 J (sheep radii and synthetic bone, DOI 10.1007/s00414-019-02022-3).
- Historical beheadings often took several strokes.
- Wounds across Langer lines gape more than along them.

Gaps: measured energies to cut through flesh, ribs, a limb or a neck; muscle retraction and arterial spasm.

## Blood

- Volume: about 70 ml/kg, 5.25 L for 75 kg. Haemorrhage classes: up to 15% (0.8 L), 15-30% (1.6 L), 30-40% (2.1 L, collapse), over 40% (failing) (ATLS, NCBI NBK470382).
- Arterial spurts: pulsatile, bright red; one historical estimate puts them at about 15 cm up and 46 cm sideways *(anecdote)*.
- Properties: density 1060 kg/m³, viscosity about 3 mPa·s at 37 °C and shear-thinning, surface tension about 47-52 mN/m, clots in about 5-10 minutes in a tube.
- Stains: impact angle from sin θ = width/length (NIST/OSAC 2024-S-0021). Small spatter dries in about 30 minutes at 24 °C, over 2 hours at 15 °C; colour goes red, maroon, brown, black as haemoglobin oxidises.
- Gunshots: back spatter from the entry wound, forward spatter from the exit; muzzle gas carries back spatter further at close range.

- Spatter from wounds is mostly drops 1-4 mm across *(unsourced)*; on a non-absorbent floor blood spreads about 1.5-2 mm deep.
- Skin colour comes from melanin and from haemoglobin in the dermis; it looks redder where the skin is thin or richly supplied (face, ears, hands, knees, elbows), and fresh bruises are red-purple *(unsourced)*.

Gaps: flow rates from named vessels, droplet size bands, spatter distances.

## Bleeding and staying conscious

- Real arterial spurts carry tens of centimeters, so jets leave at about 1.7-2.5 m/s rather than the 5.5 m/s the pressure alone gives: a cut artery retracts into the tissue and spasms. The engine uses 2.2 m/s through an opening 0.4 of the vessel's radius, which puts a cut femoral artery at about 18 mL/s *(estimate, set to give death in minutes, not seconds)*.
- Unconscious about 10 s after blood stops reaching the brain (neck occlusion), about 20 s after cardiac arrest; brain death after 4-6 minutes.
- ATLS haemorrhage classes: under 15% lost, 15-30%, 30-40% (blood pressure falls, collapse), over 40%.
- The brain holds its own blood flow steady down to a mean arterial pressure of about 50 mmHg *(unsourced)*. The lungs hold about a minute of oxygen once breathing stops *(estimate)*.
- People Playground keeps about 5 L of blood, legs fail below about 30% left, bleeding comes from organ and vessel damage, separating the head or upper torso kills, and it has concussion. 3D games (Half Sword, Blade & Sorcery, GoreBox, Exanima, Euphoria) have good physics bodies, but injuries rarely change what the body can do (limping and dropping a weapon are rare), and ragdolls look floppy. That's the gap to beat.
- Gaps: flow from named transected arteries in mL/s, measured apnea desaturation times at rest (a search found none quickly).

## Vessels, spurts and organs out of wounds (4 December)

Looked up for the bleeding by vessel and the bowel by pressure. Most journal and textbook pages refused to be read, so little of this is a measured number seen at its source; each line says what it is.

- Blood: about 1055-1060 kg/m³, surface tension about 0.058-0.060 N/m *(snippet)*; viscosity about 65 mPa·s at a shear rate of 0.1 /s falling to about 5 at 1000 /s, at 40% haematocrit (Alexy et al. 2022, Front. Physiol.).
- Drops falling off a weapon are 4.15-6.15 mm across, by what they fall from (Kabaliuk et al. 2013, Forensic Sci. Int. 228:75).
- A pool on a tile stands 1.44 ± 0.19 mm deep, took 8 h 37 min to dry and cracked at about 25 h (Smith, Nicloux and Brutin 2020, Sci. Rep. 10:8598). A 25 µL drop can't be wiped off after about 60 min at 20 °C, 30 min at 24 °C, over 2 h at 15 °C (Ramsthaler et al. 2012, Int. J. Legal Med.).
- A pulse can still be felt at the wrist above a systolic 80 mmHg, at the groin above 70-80 and at the neck above 60-70 (ATLS teaching; Deakin and Low 2000 found the same order in 20 patients).
- Out about 7 s (5-10) after both carotids are shut (Rossen and Kabat 1944, shutting them from outside, not cutting them). A cut femoral artery "bleeds out in 3 to 5 minutes" is combat-casualty teaching with no measurement found behind it; a tourniquet study used 4 minutes as its limit.
- Blood lost into a broken bone's limb: femur 1-1.5 L, tibia 0.4-0.7, humerus 0.2-0.5, pelvis over 2 L *(secondary, sources disagree)*.
- Skin stops bleeding by itself in about 5 minutes (2.5-7.5; Ivy bleeding time, Thromb. Haemost. 1990;63:371).
- Not found anywhere: how far any named artery spurts, how far a cut end draws back or how long it takes to clamp, flow out of a cut carotid, femoral or jugular in mL/s, bleeding per cm² of cut muscle. The engine's loss at the cut end (0.6 for the big elastic arteries, 0.4 for the rest), the clamping to a fifth over twenty seconds and the rates at the nose, mouth and windpipe are *(estimates)*.
- Vessel bores used *(textbook, unchecked)*: aorta 25-30 mm, common carotid 6-8, subclavian 8-10, brachial 4-5, radial 2.5-3, common femoral 8-10, popliteal 5-6, internal jugular 10-15, venae cavae 20-25, portal vein 12-13. Measured by imaging: ascending aorta 27.5 mm in younger men and 35.1 in older, left common carotid 7.5-7.7 mm *(snippet)*.
- Pressure in the belly: 5-7 mmHg lying at rest, 16.7-20 sat or stood (n = 20), about 108 at a cough in that group and a median of about 66 in another of 53.
- What comes out of a stabbed belly: omentum alone in 47% of 379 patients and in 75% of 81, an organ in the rest, small bowel the commonest. Case reports have 12 cm of bowel through a 2 cm wound and 4 cm through a 3 cm one. No series ties the wound's length to what comes out.
- An open chest wound draws air in place of the windpipe once it's about two thirds of the windpipe's width (MSD Manual).
- Bowel wall fails at 0.5-1.2 MPa and 140-190% stretch (Egorov et al. 2002); colon 0.87 MPa and 63% (Christensen et al. 2015). Stiffness in life by MR elastography: brain white matter about 13.6 kPa and grey 5.2, liver 3.9-4.7, spleen about 17, kidney about 14 *(snippets)*.
- A blood-filled chest is "massive" past 1.5 L or a third of the blood. An epidural bleed is operated on past 30 mL; in 173 patients 6.8% died under 30 mL, 24% at 30-50 and 31% above 50. Half-conscious gasping follows about 40% of witnessed cardiac arrests in older series. Stiffness after death starts at 1-2 h; bruise colour is a poor guide to age.

## What injuries take away

- Spinal cord: above C3-C5 (the diaphragm's nerve) breathing stops; C6-C8 tetraplegia; thoracic, the legs; lumbar, the hips and legs.
- Concussion: about 100 g linear or about 5000 rad/s². Rowson et al. 2012 (Ann Biomed Eng 40): 50% risk at 6383 rad/s² with 28.3 rad/s; concussive impacts averaged 5022 rad/s² and 22.3 rad/s, subconcussive 1230 rad/s² and 5.5 rad/s. The 100 g figure is from a secondary summary.
- Cut structures: sciatic nerve, no knee flexion and foot drop; femoral nerve, the knee buckles; peroneal, foot drop; tibial, no push-off; Achilles tendon, no push-off; patellar or quadriceps tendon, the knee can't be straightened; radial nerve, wrist drop; median or ulnar, grip lost; axillary, the arm can't be lifted out to the side.
- Broken bones: a broken femur, tibia or pelvis can't bear weight; a broken humerus or forearm can't lift or hold a weapon; flail chest is three or more ribs broken in two or more places. A closed femur fracture loses 1-1.5 L into the thigh *(trauma teaching figure)*.
- Femur shaft fracture under axial impact: about 10 kN (Powell et al. 1975, cadavers), 7.56 kN for 30-50 ms loads (King, Fan and Vargovick 1973); geriatric femurs 1.3-8.4 kN.

## Muscles and balance

- Peak torques (N·m): hip 150-250, knee extension 230-300 and flexion 110-160, ankle plantarflexion 150-220 and dorsiflexion 40-60, shoulder 60-120, elbow flexion 110-150 and extension 60-90, wrist 25-35, neck 40-100, trunk 150-300.
- Hill torque-velocity: a fit to knee extension in men 18-25 (PMC6820133) gives about 82% of isometric torque at 60°/s, 57% at 180°/s and 41% at 300°/s, which is a hyperbola with an unloaded speed of about 20 rad/s and curvature a/T0 ≈ 0.33. Other joints' unloaded speeds are estimates. Lengthening muscle resists with up to about 1.5 times isometric *(textbook, not checked against a source here)*.
- Timing: activation 10-20 ms, electromechanical delay 20-40 ms, stretch reflex 25-35 ms (M1) and 50-70 ms (M2), reaction 180-250 ms.
- Balance: ankle strategy about 90-100 ms, hip strategy about 100-120 ms, stepping 250-400 ms. Hof's extrapolated center of mass (position plus velocity over √(g/l)) against the base of support decides whether standing still can recover (Hof 2007; Curtze, Buurke and McCrum 2023 on the margin of stability). How far the center of pressure can go within the foot was not found as a number; the engine uses about 80% of the way to the toes and heel *(estimate)*.
- A punch moves the hand at 7-10 m/s.
- The heel pad compresses a few millimeters under body weight *(estimate of about 150 kN/m stiffness)*.

## Wound ballistics

- Temporary cavity peaks at about 11-12.5 bullet diameters; claims of 30-40 are exaggerated (Fackler 1987).
- Rifle bullets yaw 1-3° in flight; a pointed bullet can turn 180° in tissue.
- The M16 round loses about a third of its mass as fragments, which do most of its extra damage; it fragments reliably above about 2,700 ft/s *(secondary source)*.
- Musket balls fragment mainly on hitting bone.
- The temporary cavity stretches tissue round the path: muscle, lung and bowel are elastic and mostly survive it; liver, spleen, kidney and brain are not and split *(unsourced)*.
- The engine's channel: point first to about 12 cm, then tumbling with drag on its side; the cavity's radius from the energy lost per meter over about 4.6 MJ/m³, set so a 5.56 mm round opens about 3 cm point first and about 10 cm tumbling *(unsourced; no published profile was found to set them against)*. Fackler used both 10% and 20% gelatin; M193 fragments in 20% gel and M80 doesn't (Fackler et al. 1988). Measured yaw depths and cavity sizes per round weren't found in a quick search.

## Blasts

- Hopkinson-Cranz scaling: a blast is the same at the same scaled distance Z = R/W^(1/3) (m/kg^(1/3), W in kg of TNT).
- Side-on peak overpressure, Mills (1987) fit to the Kingery-Bulmash curves: P = 1772/Z³ - 114/Z² + 108/Z kPa, about 250 kPa at Z = 2 and 30 kPa at Z = 5 *(unsourced: the fit was recalled, not checked against the paper)*.
- Normal reflection off a rigid face (Rankine-Hugoniot for air, γ = 1.4): P_r/P = 2 + 6P/(P + 7P₀), about 2 for weak blasts and up to 8 for strong ones.
- Positive-phase impulse per area is taken as about 180·W^(1/3)/Z Pa·s *(a rough fit to the Kingery-Bulmash impulse curve between Z = 1 and 10, not checked point by point)*, raised by the same reflection factor.
- Unreinforced masonry walls fail at roughly 35-70 kPa of long-duration overpressure (Glasstone and Dolan); short blasts from small charges are impulse-governed, so walls take far more pressure than that.
- People: lung injury from about 200 kPa, half dying near 700 kPa for a few milliseconds (recalled from the Bowen curves) *(unsourced)*.
- An RPG-7 PG-7V warhead carries about 0.7 kg of explosive *(unsourced)*; the sandbox rocket uses 0.8 kg TNT.

## Cloth, grip and breaking by energy

- A gambeson (padded jack) is a dozen or more layers of linen quilted together, said to turn many cuts and blunt blows *(unsourced)*. The engine's figures (a blade loses about 18 N·s through it, it soaks up about 45% of a blow's energy) are estimates, not measurements.
- Men's maximum hand grip is about 400-500 N; skin on a wooden or leather grip has a friction coefficient of about 0.5-0.7 *(unsourced)*.
- Bone fracture energies used: skull about 100 J, ribs 120, tibia 120, femur 250, humerus 90, forearm 60, hand 40 *(rough figures from impact tests, to be checked against sources)*. A boxer's punch carries about 100 J.

## Reactions to being hurt

- Startle reflex 50-100 ms, voluntary reaction 180-250 ms (also under Muscles and balance).
- People shot often go down at once without any physical cause, from pain or fear (psychological incapacitation) *(unsourced)*; a central nervous system hit or a broken leg drops them for physical reasons. The engine stands in for the psychological part with a pain threshold *(a modelling choice, not a measured number)*.
- Contusions: a bruise is blood leaking from crushed capillaries under intact skin; fresh ones are red-purple and darken over hours to days *(unsourced)*.

## Masonry and stone

- Clay brick: compressive strength 2.3-12.5 MPa depending on firing; flexural about 7-10% of compressive (2.5-3.6 MPa); modulus about 300 × strength.
- Bond is the weak link, so cracks run along the joints. Bond strength can fall up to 40% in two years from drying shrinkage, and peaks at about 75% brick saturation. Mortar joints are about 3 times stronger in tension at 1/s strain rate than quasi-statically *(secondary)*.
- Blast debris from masonry walls fits power laws with exponents −0.80 to −1.07, over 800,000 fragments from one block-wall series (DTRA-TR-17-21).
- Bullets into stone (Sci Rep 2022, PMC9587296): 5.56 mm into limestone leaves a crater 23 mm deep, 65 mm across, 25 cm³; into sandstone 12.5 mm deep, 47 mm across, 8 cm³. The 7.62 × 39 mm round cuts shallower craters. Crater floors are powder with radial cracks.
- Ham Hill stone (Middle Bed): flexural strength 8.2 MPa across the bedding, low abrasion resistance (BRE).
- Blue Lias: interbedded limestone and mudstone, 20-50% limestone (BGS).
- Lime mortar: NHL 3.5 is 3.5-10 MPa at 28 days and NHL 5 is 5-15 MPa; on site about 2.5 and 4 MPa at 91 days.
- Welsh slate: 2800 kg/m³, flexural strength 39-59 MPa, splits along cleavage. US slates lose about a third of their strength soaked.
- Rubble walls fail by the two faces separating from the core and bulging out (de Felice et al. 2022).

Gaps: bond strength in MPa, brick fracture energy, debris fractions (whole, broken, dust), throw distances, Ham Hill and Lias density and porosity, oak fracture energy.

## Fragmentation

- Sizes follow Weibull/Rosin-Rammler, F(>s) = exp(−(s/s0)^k), with k about 3-6 by mass, or power laws N(>m) ∝ m^−b with b about 0.5-1.5. Composite power laws appear as impact energy rises (Oddershede et al. 1993).
- Grady: typical fragment size s = (24·Gc/(ρ·ε̇²))^(1/3). For concrete with Gc = 100 J/m² and ρ = 2300 kg/m³: about 1 m at 1/s, 10 mm at 10³/s, 2 mm at 10⁴/s. These are upper bounds, sometimes ten times too big.
- Fines: the share under 75 µm grows roughly in step with energy per mass (Ballantyne et al. 2015). Drop tests show two mechanisms, bulk breakage into big pieces and micro-comminution into fines.
- Comminution laws: Rittinger E/m = K(1/d2 − 1/d1); Bond E/m = Wi(1/√P − 1/√F).

## How games do destruction

- Pre-fractured pieces held by a graph of strains that break by impulse, with damage thresholds per cluster level (Unreal Chaos).
- Physics objects demoted to mesh particles, with dust hiding the switch (Deliver At All Costs, about 100 physics objects per building, 60 fps).
- Settled debris put to sleep or made static; live bodies capped, culled off-screen.
- Voronoi with dense sites near the impact for fine debris there and big pieces further off (Houdini), noise on the broken faces.
- Ragdolls: 2× mass ratios between linked bodies are fine, 10× jitters; very tight limits are unstable; joint drives tuned as ω = √(k/I), ζ = c/(2√(k·I)) on the lighter body (Unity, PhysX/Omniverse, Jolt swing-twist constraints).

## Builds, fat, muscle and clothes (5 December)

Looked up for the man and woman builds, the fat and muscle sliders, genitalia as anatomy, skin by site and clothes ease. Where a source refused to load it is said so. *(computed)* means I downloaded the dataset and worked the figure out myself; the arithmetic is stated.

### 1. Outline anthropometry

**ANSUR II** (Gordon et al. 2014, *2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*, NATICK/TR-15/007; DTIC refused the PDF, so I read the copy at tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf). Population: serving US Army personnel, 4,082 men (mean age 30.2, BMI 27.7, 85.5 kg) and 1,986 women (age 28.9, BMI 25.5, 67.8 kg), ages 17-58, so fitter and leaner than US civilians. The means below are from the public per-person files (ANSUR_II_MALE_Public.csv, ANSUR_II_FEMALE_Public.csv, same site) *(computed)*; I checked stature, biacromial breadth, hip breadth, flexed biceps and thigh circumference against the printed tables in the report and they agree. SD is the plain population SD. Millimetres.

| Dimension | Men mean (SD) | Women mean (SD) | Men / stature | Women / stature |
| --- | --- | --- | --- | --- |
| Stature | 1756.2 (68.5) | 1628.5 (64.2) | 1 | 1 |
| Cervicale height | 1517.3 (63.3) | 1395.7 (59.5) | 0.864 | 0.857 |
| Acromial (shoulder) height | 1440.7 (63.3) | 1335.1 (58.1) | 0.820 | 0.820 |
| Waist height (omphalion) | 1056.5 (52.1) | 980.1 (50.0) | 0.602 | 0.602 |
| Trochanterion height | 900.9 (49.2) | 845.4 (44.7) | 0.513 | 0.519 |
| Bideltoid breadth | 510.4 (32.5) | 450.3 (28.7) | 0.291 | 0.277 |
| Biacromial breadth | 415.7 (19.2) | 365.3 (18.3) | 0.237 | 0.224 |
| Bicristal breadth | 275.4 (17.5) | 273.3 (22.3) | 0.157 | 0.168 |
| Hip breadth (standing, widest) | 345.7 (24.2) | 353.8 (26.7) | 0.197 | 0.217 |
| Chest breadth | 289.4 (18.3) | 269.3 (18.6) | 0.165 | 0.165 |
| Chest depth | 253.8 (26.2) | 247.4 (27.3) | 0.145 | 0.152 |
| Waist breadth | 326.4 (34.7) | 299.9 (33.0) | 0.186 | 0.184 |
| Waist depth | 237.8 (34.7) | 213.0 (31.4) | 0.135 | 0.131 |
| Buttock depth | 245.8 (26.5) | 232.9 (24.3) | 0.140 | 0.143 |
| Neck circumference | 397.6 (25.8) | 329.8 (19.2) | | |
| Chest circumference | 1058.7 (87.4) | 946.9 (82.7) | | |
| Waist circumference (omphalion) | 940.6 (111.7) | 860.9 (99.9) | | |
| Buttock circumference | 1019.5 (76.7) | 1021.2 (75.9) | | |
| Thigh circumference (top of thigh) | 625.1 (58.4) | 616.1 (55.8) | | |
| Calf circumference | 392.3 (29.7) | 373.3 (28.5) | | |
| Biceps circumference, flexed | 358.1 (34.6) | 305.6 (30.7) | | |
| Forearm circumference, flexed | 310.1 (22.0) | 264.1 (18.5) | | |
| Wrist / ankle circumference | 175.9 / 229.3 | 154.8 / 215.7 | | |

What matters for the outline: the man's shoulders are wider than the woman's by 14% in absolute terms (biacromial 416 against 365 mm) and 5.5% relative to stature; the woman's standing hip breadth is 2.3% *more* than the man's in absolute terms and 10% more relative to stature, though the bicristal (iliac crest) breadth is nearly equal. Hip breadth over biacromial breadth is 0.83 for men and 0.97 for women *(computed from the means)*. Chest breadth over stature is the same in both (0.165); the man's chest is deeper in absolute terms only.

How the outline grows with fat: ANSUR means by BMI band, in centimetres *(computed from the public files; BMI from the measured weight and stature)*.

Men (n per band: 68, 1002, 1904, 921, 187):

| BMI | Waist circ | Waist breadth | Waist depth | Hip breadth | Buttock circ | Chest circ | Chest depth | Thigh circ | Calf circ | Biceps flexed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| under 20 | 73.6 | 26.7 | 17.9 | 30.8 | 87.0 | 89.0 | 20.5 | 49.9 | 33.7 | 28.6 |
| 20-25 | 82.5 | 29.2 | 20.4 | 32.5 | 94.2 | 96.7 | 22.7 | 56.4 | 36.5 | 32.5 |
| 25-30 | 93.5 | 32.5 | 23.5 | 34.4 | 101.7 | 105.6 | 25.3 | 62.5 | 39.1 | 35.8 |
| 30-35 | 104.9 | 35.8 | 27.0 | 36.5 | 109.0 | 114.2 | 27.8 | 67.8 | 41.7 | 38.7 |
| 35 and over | 116.2 | 39.2 | 30.7 | 38.8 | 116.8 | 123.0 | 30.1 | 73.7 | 44.5 | 41.9 |

Women (n per band: 81, 868, 847, 171, 19; the top band is thin):

| BMI | Waist circ | Waist breadth | Waist depth | Hip breadth | Buttock circ | Chest circ | Chest depth | Thigh circ | Calf circ | Biceps flexed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| under 20 | 70.3 | 24.9 | 17.0 | 31.5 | 89.5 | 82.9 | 21.0 | 51.7 | 32.7 | 25.5 |
| 20-25 | 79.7 | 28.0 | 19.3 | 33.9 | 97.3 | 89.5 | 23.1 | 58.1 | 35.9 | 28.7 |
| 25-30 | 90.6 | 31.4 | 22.6 | 36.4 | 105.5 | 98.2 | 25.9 | 64.2 | 38.3 | 31.8 |
| 30-35 | 100.8 | 34.4 | 26.2 | 38.7 | 113.3 | 107.1 | 28.7 | 69.8 | 41.1 | 35.6 |
| 35 and over | 112.7 | 38.5 | 30.3 | 42.3 | 123.5 | 113.8 | 31.0 | 77.5 | 44.1 | 38.0 |

Across the range a man's waist depth goes 17.9 to 30.7 cm and a woman's 17.0 to 30.3; bicristal breadth moves only 26 to 30 cm (men) and 25 to 32 (women), so extra fat widens the soft-tissue outline far more than the pelvis. The ANSUR "chest circumference" landmark for women (bust level or not) was not re-read.

**NHANES 2015-2018** (Fryar, Carroll, Gu, Afful, Ogden, *Anthropometric Reference Data for Children and Adults: United States, 2015-2018*, NCHS Vital Health Stat 3(46), 2021; read from the CDC Stacks PDF, tables 3, 5, 9, 11, 14, 15, 19, 20, 22, 23, 28, 29). Civilian US population, adults 20 and over, all race groups, mean (standard error of the mean); percentiles are in the report.

| Measure | Men | Women |
| --- | --- | --- |
| Stature, cm | 175.3 (0.19) | 161.3 (0.19) |
| Weight, kg | 90.6 (0.63) | 77.5 (0.63) |
| BMI | 29.4 (0.19) | 29.8 (0.24) |
| Waist circumference, cm | 102.9 (0.53); 5th-95th percentile 77.6-132.6 | 98.4 (0.59); 73.3-129.7 |
| Mid-upper arm circumference, cm | 34.7 (0.14) | 32.3 (0.17) |
| Upper leg length, cm (hip joint to knee region) | 41.4 (0.09) | 37.1 (0.10) |

The civilian man's waist is 9 cm bigger than ANSUR's soldier's (102.9 against 94.1) and the woman's 12 cm (98.4 against 86.1), which says where the fat slider's upper half should reach: the ANSUR 30-35 BMI band (waist 105 cm men, 101 cm women) is close to the civilian average waist, though the civilian average BMI is 29.4 and 29.8. The mean NHANES woman (161.3 cm) is 1.6 cm shorter than ANSUR's. Sample sizes: 5,092 men and 5,510 women for height.

CAESAR (the 3-D scan survey of US, Dutch and Italian civilians): reports appeared in search (DTIC ADA406674 and others, a TU Delft mirror) but I did not open them. No CAESAR figures here.

### 2. Segment parameters for women

de Leva (1996), *J Biomech* 29(9):1223-1230, Table 4, female columns, read from the full text at ebm.ufabc.edu.br/wp-content/uploads/2013/12/Leva-1996.pdf (a scan with OCR, so I cross-checked what could be checked: the female masses sum to 99.99%, the trunk parts sum to 42.57%, and the male columns match the table in "Body segments" above). The female sample is Zatsiorsky's 15 women (61.9 kg, stature printed as "173.5", presumably cm) against 100 men (73.0 kg, 174.1 cm). This is the "easy-to-use endpoints" block of Table 4, the same block the male table above comes from. Mass as % of body mass; CoM and radii of gyration as % of segment length, CoM from the proximal or cranial end.

| Segment | Length, mm (F / M) | Mass % | CoM % | k sagittal % | k transverse % | k long % |
| --- | --- | --- | --- | --- | --- | --- |
| Head (vertex to the "MIDG" point as printed) | 200.2 / 203.3 | 6.68 | 58.94 | 33.0 | 35.9 | 31.8 |
| Upper trunk | 142.5 / 170.7 | 15.45 | 20.77 | 74.6 | 50.2 | 71.8 |
| Middle trunk | 205.3 / 215.5 | 14.65 | 45.12 | 43.3 | 35.4 | 41.5 |
| Lower trunk | 181.5 / 145.7 | 12.47 | 49.20 | 43.3 | 40.2 | 44.4 |
| Upper arm | 275.1 / 281.7 | 2.55 | 57.54 | 27.8 | 26.0 | 14.8 |
| Forearm | 264.3 / 268.9 | 1.38 | 45.59 | 26.1 | 25.7 | 9.4 |
| Hand | 78.0 / 86.2 | 0.56 | 74.74 | 53.1 | 45.4 | 33.5 |
| Thigh | 368.5 / 422.2 | 14.78 | 36.12 | 36.9 | 36.4 | 16.2 |
| Shank | 432.3 / 434.0 | 4.81 | 44.16 | 27.1 | 26.7 | 9.3 |
| Foot | 228.3 / 258.1 | 1.29 | 40.14 | 29.9 | 27.9 | 13.9 |

Against the man: the woman's thigh is 14.78% of mass (man 14.16%), shank 4.81 (4.33), lower trunk 12.47 (11.17), and her upper trunk 15.45 (15.96), middle trunk 14.65 (16.33), upper arm 2.55 (2.71), forearm 1.38 (1.62): more mass low and less above, as expected. Her thigh CoM sits at 36.1% from the hip against 41.0% for the man. The printed female thigh length (368.5 mm) against the man's 422.2 mm, and the lower trunk lengths (181.5 against 145.7), look odd for samples of equal stature, so use the mass and CoM fractions and take lengths from the ANSUR heights above *(flag, not resolved)*. de Leva's female values rest on only 15 women.

### 3. Pelvis

- Sex differences in the lesser pelvis, CT pelvimetry, 211 women (age 18-84, mean 48) and 181 men (age 18-82, mean 44), Riga, Latvia (Kolesova, Kolesovs, Vetra 2017, *Anat Cell Biol* 50(4):265-274; read via Europe PMC). Mean ± SD, women / men, mm unless stated:

| Measure | Women | Men |
| --- | --- | --- |
| Inlet, transverse | 135.0 ± 8.5 | 126.8 ± 7.0 |
| Between acetabular centres ("biacetabular", their term) | 122.1 ± 8.3 | 113.8 ± 7.2 |
| Bispinous (ischial spines) | 112.2 ± 9.2 | 93.6 ± 8.4 |
| Bituberous (outlet) | 123.9 ± 10.4 | 103.5 ± 9.3 |
| Inlet, sagittal | 124.6 ± 10.3 | 119.2 ± 10.2 |
| Outlet, sagittal | 99.9 ± 9.8 | 96.0 ± 7.4 |
| Subpubic angle, degrees | 132 ± 12 | 94 ± 12 |
| Pelvic inclination, degrees | 64 ± 7 | 62 ± 6 |
| Sacral slope, degrees | 39 ± 7 | 39 ± 6 |

- The same study's "biacetabular" 114-122 mm is much smaller than the 170 mm hip-joint separation below; their landmark is not clear to me, so don't use it for the joint positions.
- Hip joint separation: Perreira, Hunter, Laird, Jamali, *Clin Orthop Relat Res* (doi 10.1007/s11999-010-1567-2), 3-D CT models of 50 patients (100 acetabula); interacetabular distance 169.3 ± 7.8 mm in men and 169.9 ± 10.0 in women (p = 0.75, no difference); interanterior-superior-iliac-spine distance 228.0 ± 14.7 (men) and 222.4 ± 18.6 (women), p = 0.37; interischial-spinous distance 90.2 ± 8.0 and 107.2 ± 6.7; acetabular cup diameter 51.1 ± 2.5 and 45.4 ± 2.0. Read via Europe PMC. The sex split of the 50 was not extracted. So the hip joints sit about 17 cm apart in both sexes, and the woman's wider hips (ANSUR) come from the trochanters and soft tissue, not from the joints *(my inference, not a measurement)*.
- Subpubic angle, 3-D CT of 100 Malaysian adults (Mohd Ali et al., *Anat Cell Biol* 2020, doi 10.5115/acb.19.135): men 68.6 ± 7.6° (50.8-84.6), women 87.4 ± 6.5° (74.0-106.5); a cut-off of 78.6° separates them at 94% sensitivity and specificity. Quoted in the same paper for Australian Caucasians: men 69.0 ± 7.3°, women 89.4 ± 7.5°. The Latvian angle (132 and 94) is defined by the inferior pubic rami in a coronal CT view; it differs from the Malaysian figure by about 45°, so the definitions clearly differ. The sex gap is 19° in one and 38° in the other.
- The Latvian sample is hospital patients (abdominal pain or inflammation), and age matters (bituberous breadth fell with age); the woman's pelvis is deeper and wider at every level in the cavity.

Where a woman's joints differ from a man's (5 December, evening), for her own skeleton (`human::stance`):

- Shoulders: ANSUR II's biacromial breadth over stature (table above), 0.224 for women against 0.237 for men, puts her shoulder joints 0.17 m from the middle where the man's are at 0.18, in the frame of a 1.75 m person.
- Hips: the hip joints are about 17 cm apart in both sexes (Perreira et al., above). At ANSUR's mean heights that's 9.1 cm out from the middle for her in the 1.75 m frame, within 2 mm of the man's 9 cm there, so hers stay where his are.
- Carrying angle at the elbow, in full extension *(search summaries; the papers weren't opened)*: 600 students, men 10.97 ± 4.27°, women 15.07 ± 4.95° (Paraskevas et al., *Surg Radiol Anat* 2004, doi 10.1007/s00276-003-0185-z); a goniometer study, men 11.6 ± 3.2°, women 16.7 ± 2.6°; Egyptian students (2024), 12.3° and 13.8°; textbooks give about 10° and 13°. A radiographic study of 422 patients (1976, PubMed 954311) found no sex difference. So about 4° more in women.
- Knee alignment *(search summaries)*: women stand more knock-kneed than men. Mechanical hip-knee-ankle angle in a CT study, men −2.24° (varus), women 0.00°; another, men −1.40°, women +0.67°; 32% of men and 17% of women have a constitutional varus of 3° or more (Bellemans et al.); in a Japanese series of 797 normal knees the sex difference held in the young and middle-aged but not the old (PubMed 26775257). The Q angle is 11.2 ± 3° in men and 15.8 ± 4.5° in women (Horton and Hall 1989), but men and women of the same height have similar Q angles (Grelsamer et al. 2005), so it isn't used here.
- The stance of the figure the user gave, measured off it as shares of her height from crown to sole *(computed)*: the knees' middles 0.036 from the middle of her (6.2 cm in the 1.75 m frame) and the ankles' 0.026 (4.5 cm), the thighs touching from the crotch down to 0.40 of her height and the knees 2.6 cm apart; each upper arm's middle 0.100 out at 0.70 of her height, the wrist's 0.130 at 0.50, the forearm leaning out about 8° from upright and the upper arm about 3°. With hip joints 9 cm out, that's each leg leaning in 3.0° from hip to ankle and the knee 1.5° knocked.

### 4. Subcutaneous fat thickness

**Annunziata et al. 2025**, *J Transl Med* 23:236 (doi 10.1186/s12967-025-06159-1), 6,270 ultrasound scans of adults (retrospective; country of the sample not stated in the part I read), portable 2.5 MHz B-mode probe (BodyMetrix); BMI by WHO class, age pooled; total subcutaneous thickness (tSAT), mm, mean ± SD, Table 3. Abdomen and thigh in both sexes, hip and triceps in women only, chest in men only.

| Site | Sex | Normal BMI (18.5-24.99) | Overweight (25-29.99) | Obese (30+) |
| --- | --- | --- | --- | --- |
| Abdomen | women | 17.48 ± 8.55 | 30.42 ± 9.38 | 45.00 ± 8.95 |
| Abdomen | men | 12.34 ± 7.38 | 22.19 ± 9.50 | 40.00 ± 12.10 |
| Thigh | women | 15.53 ± 6.89 | 20.26 ± 6.43 | 23.74 ± 6.81 |
| Thigh | men | 6.26 ± 2.85 | 8.94 ± 3.46 | 14.00 ± 4.15 |
| Hip | women | 10.79 ± 5.33 | 19.85 ± 5.71 | 24.12 ± 5.70 |
| Triceps | women | 14.47 ± 4.13 | 19.81 ± 4.60 | 22.06 ± 4.89 |
| Chest | men | 5.02 ± 3.14 | 10.18 ± 6.45 | 17.58 ± 5.85 |

The paper's own superficial plus deep layers do not always add to the tSAT figures (for example men's abdomen normal: 6.39 + 8.11 against 12.34); I give tSAT as printed. The page text was 115,975 characters and my read covered the first 100,000; the rest (probably the age tables) was not read.

- Second ultrasound set, adults with diabetes, Auckland (Derraik et al. 2014, *PLoS ONE* 9(1):e86637; 61 men, 79 women, mean age 44-45, linear-array ultrasound), subcutis thickness, adjusted mean (95% CI): abdomen men 17.88 (15.93-19.83), women 21.26 (19.54-22.99); thigh men 9.84 (8.21-11.48), women 17.68 (16.23-19.12) mm. Ranges seen across both sexes: abdomen 3.0-58.0 mm, thigh 2.3-60.4 mm.
- Fat percentage to thickness: Pineau, Lalys, Pellegrini, Battistini 2013, *ISRN Obes* (doi 10.1155/2013/462394), sedentary adults in Nancy, France, 88 women in the table (83 in the text; mean BMI 25.0) and 41 men (24.6), A-mode ultrasound against DXA: body fat by DXA 31.5 ± 7.5% (women) and 21.1 ± 7.2% (men); thickness beside the umbilicus 30.1 ± 22.7 mm (women) and 35.6 ± 18.7 (men); mid-thigh 23.8 ± 10.0 and 18.6 ± 6.9 mm. That is the only pairing of body fat % with thickness I could read; there is no site-by-site mapping curve.
- Leahy et al. 2012 (*Ultrasound Med Biol*, doi 10.1016/j.ultrasmedbio.2011.10.011), 83 men and 52 women aged 18-29: ultrasound thickness at the abdomen and thigh predicts body fat % in men (SEE 1.9%) and at the abdomen and medial calf in women (SEE 3.0%); I read only the abstract, so no equation coefficients.
- Gallagher et al. 2000 (*Am J Clin Nutr* 72:694-701, 1626 adults, BMI up to 35) links BMI to body fat %; only the abstract was read, so no table of body fat % at BMI 18.5, 25 and 30 *(not found)*.
- Skinfold and ultrasound are not the same thing; the engine would want ultrasound-style thickness (skin excluded), which is what the figures above are.

### 5. Muscle

ANSUR II percentiles for the untrained-to-fit range *(computed from the public files)*, cm; the "heavily trained" end comes from bodybuilders below.

| Girth, cm | Men p5 / p50 / p95 / max | Women p5 / p50 / p95 / max |
| --- | --- | --- |
| Biceps, flexed | 30.3 / 35.7 / 41.8 / 49.0 | 25.9 / 30.4 / 36.0 / 43.5 |
| Forearm, flexed | 27.5 / 31.0 / 34.7 / 40.2 | 23.5 / 26.3 / 29.6 / 34.2 |
| Thigh (top) | 53.2 / 62.4 / 72.3 / 84.3 | 52.7 / 61.3 / 71.1 / 87.0 |
| Calf | 34.6 / 39.2 / 44.3 / 52.3 | 32.8 / 37.2 / 42.3 / 48.2 |
| Neck | 36.0 / 39.5 / 44.3 / 51.4 | 30.2 / 32.8 / 36.3 / 42.4 |
| Bideltoid breadth | 45.9 / 50.9 / 56.7 / 63.7 | 40.6 / 45.0 / 49.9 / 55.8 |

These spreads mix muscle and fat, so a big number is not always a muscular one; the soldiers are fitter than average.

- Men, bodybuilders: de Moraes et al. 2019, *J Sports Sci Med* 18:772-779 (table 2), 24 male Brazilian bodybuilders, height 1.73 m, weight about 80 kg, BMI 27, at the weigh-in; mean ± SD: chest (expired) 110-112.5 cm, waist 77.5-79.2, hip 100.4-101.4, thigh 63.5-64.9, arm 41.9-42.7, calf 40.4-41.1, forearm 32.5-33.5 cm; muscle thickness elbow flexors 50.8-52.6 mm and triceps 52.3-54.7 mm. The table does not say whether "arm" is flexed or relaxed or at what level "thigh" is taken, nor how muscle thickness was measured (not read). Against the ANSUR mean: arm about 6.7 cm (+19%) larger than the flexed biceps 35.8, forearm +1.7 cm, calf +1.3 cm, thigh about the same (different level, see Gaps), and the waist 16 cm smaller than the ANSUR mean waist (competition lean).
- Katch, Katch, Moffatt, Gittleson 1980 (doi 10.1249/00005768-198012050-00007), 39 male lifters: bodybuilders (n=18) had lean body weight 74.6 kg and 9.3% fat, and "excess muscle" of 15.6 kg by the Behnke method; they differed from the lifters only in shoulder, chest, biceps and forearm girths (abstract read). Spenst, Martin, Drinkwater 1993, *J Sports Sci* (doi 10.1080/02640419308729956): skeletal muscle mass from limb girths 58.7 kg in bodybuilders against 38.4 kg for distance runners; muscle as a share of body mass 56.5% in non-athletic men and 65.1% in bodybuilders (abstract read).
- Natural physique athletes (González-Cano et al. 2024, *J Strength Cond Res* 38(5):951-956; 11 men, age 24.8): lean body mass 64.5 kg (amateur) and 69.8 kg (professional), BMI 24.5 and 25.5 (abstract read; girth tables not).
- Women: Melson 1987, University of North Texas master's thesis (read from the scanned thesis; the tables are partly scrambled): 20 highly trained female bodybuilders (age 26.9, 56.6 kg, 162.8 cm) against 20 non-strength-trained women (25.9, 59.0 kg, 165.0 cm): flexed biceps 30.6 ± 2.6 against 27.9 ± 2.0 cm (p = 0.0001), relaxed biceps 26.4 ± 1.4 against 25.4 ± 1.7 cm (not significant), triceps skinfold 13 ± 6 against 20 ± 5 mm. The trained women's flexed biceps (30.6) equals the ANSUR women's mean (30.6), so girth alone does not tell a trained woman from an average soldier; what differs is the fat (triceps skinfold 13 against 20 mm). The thigh and chest girths in the thesis table were not legible.
- No girth set for a heavily muscled woman of today's size was found *(gap)*. The women's end of the muscle slider has to take the men's proportional gain (+19% arm) and be flagged *(estimate)*.

### 6. Breasts

- Volume, MRI, 15 healthy women aged 22-44 (Hussain, Roberts, Whitehouse, Garcia-Finana, Percy 1999, *Br J Radiol* 72:236-245): left breast 561 mL (95% CI 553-569), right 567 mL; each breast varies by 76 mL (13.6%) over the menstrual cycle; left-right difference averages 39.7 mL (7%). SD across women not given in the abstract.
- Composition, 3-D MRI, 58 healthy Asian women aged 20-61 (mean 34) (Fwu et al. 2015, *Transl Oncol*, doi 10.1016/j.tranon.2015.04.005, Table 2, four quadrants summed *(computed)*): right breast 270 cm³ total (uncorrected for position; 259 cm³ corrected), fibroglandular 54 cm³; left breast 265 cm³ and 53 cm³. Mean percent density per quadrant 15.6-26.1%, so about 80% of the volume is fat and about 20% fibroglandular on average for this sample. Smaller than the British set above; the two differ in population, ethnicity and method.
- Fat and gland against body size (Nayeem et al. 2014, *Int J Breast Cancer* 2014:961679, 137 premenopausal women aged 30-40 in Texas, mean BMI 28.7, 54% white, 30% Hispanic, 16% Black; read via Europe PMC): percent glandular tissue falls with BMI (Pearson correlations about -0.5 to -0.7 with weight, BMI, fat mass, waist and hip), while total volume and fat volume rise with BMI (about +0.6 to +0.8); glandular volume is roughly flat. So the fat share of the breast goes up as the fat slider does; the gland barely changes. Absolute volumes were not in the tables I read.
- Not found: base width, projection, density in kg/m³ for breast tissue (the file's fat 950 kg/m³ above is still a *(snippet)*), cup-size mapping, any volume SD or percentile from a large sample. Search snippets (not opened) reported MRI volumes of 764-771 mL (n=22, pre-surgical) and 3D scans of 454 ± 157 cm³ against MRI 687 ± 312 cm³ in reconstruction candidates *(snippets)*. A 100-1500 mL range was not found in a source.

### 7. External genitalia (clinical figures)

| Measure | Value | Source |
| --- | --- | --- |
| Penis, flaccid pendulous length | 9.16 ± 1.57 cm (n = 10,704) | Veale et al. 2015, *BJU Int* 115(6):978-986, doi 10.1111/bju.13010 (abstract read via Europe PMC) |
| Penis, flaccid stretched length | 13.24 ± 1.89 cm (n = 14,160) | same |
| Penis, erect length | 13.12 ± 1.66 cm (n = 692) | same |
| Penis, flaccid circumference | 9.31 ± 0.90 cm (n = 9,407) | same |
| Penis, erect circumference | 11.66 ± 1.10 cm (n = 381) | same |
| Flaccid diameter | about 2.96 cm | 9.31 / π *(computed)* |
| Testis volume, each | 23.94 ± 4.17 mL in 76 healthy men (varicocele side 21.07 ± 3.69, other side 23.37 ± 4.62) | Salbas and Büyüktoka 2025, *Diagnostics* 15(17):2150, Lambert formula L×W×H×0.71; scrotal-ultrasound referrals, mean age 39; country not stated in what I read |
| Testis stiffness, healthy | 8.09 ± 1.59 kPa (shear-wave elastography) | same |
| Clitoral glans width / length | 4.62 ± 2.54 mm / 6.89 ± 4.97 mm (ranges 1-22 / 3-65) | Kreklau et al. 2018, *BJOG*, doi 10.1111/1471-0528.15387 (Table 2, 657 white women aged 15-84, mean age 47.3; read from the accepted manuscript) |
| Clitoris to urethra | 22.63 ± 7.66 mm | same |
| Introitus | 27.91 ± 10.36 mm | same |
| Perineum (posterior fourchette to anus) | 21.34 ± 8.54 mm | same |
| Labia majora length, right / left | 79.7 ± 15.3 / 80.0 ± 15.4 mm | same |
| Labia minora length, right / left | 42.1 ± 16.4 / 43.0 ± 16.3 mm | same |
| Labia minora width, right / left | 13.4 ± 7.9 / 14.2 ± 7.6 mm | same |
| Labia minora (Lloyd et al. 2005, *BJOG* 112:643-646, 50 premenopausal British women, tape measure under anaesthesia) | length 60.6 mm (20-100), width 21.8 mm (7-50) | via Hayes and Temple-Smith, *ANZJOG* (doi 10.1111/ajo.13298) review table *(secondary)*; the Lloyd abstract has no numbers and the paper itself was not opened |

- Labia minora length falls with age and perineum length too (r = -0.36 and -0.10, Kreklau); labia majora length rises slightly with BMI (r = 0.15). Veale's pooled sample is clinical measurement only; relation to height is weak (r 0.2-0.6 for stretched or erect length).
- Testis shape: I found no dimensions for a normal testis in a source I read. As an estimate, taking the proportions of one example (3.91 × 2.62 × 2.38 cm for 12.8 mL, a single infertility patient in Cai, Wu, Li, Chen, "Validity of measurements of testicular volume obtained by a built-in software of ultrasound systems", PMC7705484) and scaling to 24 mL with Lambert's 0.71 gives about 4.4 × 2.9 × 2.7 cm *(estimate)*.
- Vessels, calibre in mm:

| Vessel | Diameter | Source |
| --- | --- | --- |
| Internal pudendal artery: take-off / past the rectal branch / at the split into bulbourethral and dorsal penile | 2.4 / 1.9 / 1.5 | Selvaggi, Manner, Sakinis, Olausson 2022, *J Plast Surg Hand Surg* 56(2):63-68 (12 male bodies, CT angiography, both sides combined; abstract read); artery length 111.2 mm (left), 120.1 mm (right) |
| Cavernous (deep) penile artery, flaccid | 0.48-0.58 | Chen et al. 2018, *BMC Med Imaging*, doi 10.1186/s12880-018-0284-2 (260 men with erectile dysfunction, 54 controls; "mean value of 0.48-0.58 mm" no difference by grade) |
| Cavernous artery, normal, before / after injection | 0.3-0.5 / 0.6-1.0 | Radiopaedia *(snippet, not opened)* |
| Internal pudendal, proximal / distal; common penile; distal penile arteries | 2.7 ± 0.3 / 2.3 ± 0.4; 1.8; 1.3 | angiographic series of 284 patients *(snippet, not opened; the paper was not identified)* |
| Dorsal penile artery | 1.3-3.5 (wall 0.3-0.9) | dissection study *(snippet, not opened; the range looks large against the CT figure and I would not use it)* |

Not found: deep dorsal vein of the penis calibre, any clitoral artery or dorsal nerve of the clitoris dimensions, bulb and crura size, any calibre of the female internal pudendal artery. Flow for these vessels was not looked for.

### 8. Skin thickness

**Wang et al. 2023**, *Skin Res Technol* (doi 10.1111/srt.13219, PMC9838783), 189 healthy Chinese volunteers (85 men, 104 women), age 22-75 (mean 41), 22 or 75 MHz ultrasound at 13 sites; thickness read in micrometres (the table header says mm but the values, 115-3000, can only be µm), mean ± SD. Epidermis is 0.115-0.150 mm everywhere and does not differ by sex at most sites.

| Site | Epidermis µm (all) | Dermis µm, all | Dermis µm, men | Dermis µm, women |
| --- | --- | --- | --- | --- |
| Forehead | 116 | 1722 | 1947 | 1544 |
| Cheek | 116 | 1802 | 2063 | 1610 |
| Forearm, front | 134 | 999 | 1105 | 913 |
| Forearm, back | 135 | 1209 | 1344 | 1100 |
| Upper arm, inner | 141 | 915 | 1011 | 836 |
| Upper arm, outer | 137 | 1342 | 1512 | 1202 |
| Lower leg, inner | 139 | 1183 | 1276 | 1107 |
| Lower leg, outer | 147 | 1231 | 1252 | 1183 |
| Thigh, front | 150 | 1056 | 1182 | 956 |
| Thigh, outer | 141 | 1320 | 1451 | 1215 |
| Chest | 115 | 1822 | 1834 | 1813 |
| Back | 128 | 2839 | 2962 | 2771 |
| Abdomen | 132 | 1560 | 1674 | 1469 |

So epidermis plus dermis runs about 1.1-1.3 mm on the forearm, 1.1-1.5 mm on the upper arm, 1.3-1.4 mm on the lower leg, 1.2-1.5 mm on the thigh, 1.7 mm on the abdomen, 1.9 mm on the chest, and about 3.0 mm on the back (men 3.1, women 2.9) *(sums of the means above)*; men's dermis is thicker than women's at every site, by 1% (chest) to 26% (outer upper arm), mostly 10-25%. The engine's 2.5 mm is about right for the back and about double the arm. Different method: Derraik et al. 2014 above measured dermis at 2.10 (men) and 1.99 mm (women) at the abdomen and 1.89 and 1.65 at the thigh (adjusted means, diabetes patients, epidermis a small part of it), higher than Wang's 1.67 and 1.47 abdomen, 1.18 and 0.96 front thigh; so the numbers carry about ±0.4 mm of method. A 1995 study of 22 sites at 20 MHz in 18 volunteers aged 24-41 found limb skin thinner than trunk skin and women thinner than men (abstract read, no numbers retrieved).

### 9. Clothes

Ease is garment circumference minus body circumference, total (not per quarter). No Aldrich *Metric Pattern Cutting* table was reachable; the numbers below are from pages I read, the cm conversions are mine.

- Threads magazine #221 (Spring 2023), Louise Cutting, "Ease Into Place", Fit and Ease table for blouses and dresses (the girth is not named; I read it as the bust), converted at 2.54 cm per inch: close-fitting 0-3 in (0-7.6 cm); fitted 3-4 (7.6-10.2); semifitted 4-5 (10.2-12.7); loose-fitting 5-8 (12.7-20.3); very loose 8+ (over 20.3). For jackets: fitted 3.75-4.25 (9.5-10.8); semifitted 4.375-5.375 (11.1-13.7); loose 5.875-10 (14.9-25.4); close-fitting not given. Minimum "wearing ease": bust 2.5-3 in (6.4-7.6 cm), waist 1 in or more for dresses and 1-1.5 in (2.5-3.8 cm) for skirts and pants, hips 2-3 in (5.1-7.6 cm).
- SewGuide, Sarina Tariq (blog, 2018, updated 2026), men's shirts, ease the same at chest, waist and hip: extreme-slim 9 cm, slim 12 cm, normal 16 cm, loose 20 cm. General bust ease: standard 2.5 in (6.4 cm); looser yet fitted 3-5 in (7.6-12.7); slightly loose shirts 6-8 in (15.2-20.3). Waist fitted 1-2 in (2.5-5.1), looser 3-6 in (7.6-15.2); hip fitted 2-3 in (5.1-7.6), loose and very loose 6 in or more (15.2+). A blog, so *(secondary)*.
- New Mexico State University Guide C-228 (Hamilton, *Pattern Alteration*, revised 2015), Table 1, fitted garment: bust 3-4 in (7.6-10.2 cm), hips 2-4 in (5.1-10.2), waist not listed.
- Sakata, Kim, Takatera 2021, *Int J Clothing Sci Technol* 33(3):448-464 (abstract only): measured ease in women's fit and straight shirts of 1-7 cm at the bust and 2-6 cm at the hips.
- A calculator page listed bust ease in cm as close 2.5-5, fitted 5-8, semi-fitted 8-10, loose 10-15, oversized 15-20 (snippet, not opened); a different table from the Threads and Simplicity ones.

Suggested ease for the engine, centimetres added to the body girth *(estimate: bust and chest take the middle of the Threads blouse and the SewGuide shirt figures; waist and hip are interpolated, since no source gave semi-fitted or close-fitting there)*:

| Fit | Bust or chest | Waist | Hip |
| --- | --- | --- | --- |
| Close-fitting | 2-5 | 1-3 | 2-4 |
| Fitted | 8-10 | 3-5 | 5-8 |
| Semi-fitted | 11-13 | 6-9 | 8-11 |
| Loose | 15-20 | 10-15 | 12-18 |

For a man's shirt use SewGuide's flat figure at all three girths: 9, 12, 16, 20 cm for extreme-slim, slim, normal, loose.

Fabric areal weight, g/m²:

| Fabric | Range | Source |
| --- | --- | --- |
| T-shirt jersey | 120-150 (cotton jersey); a standard tee at 180 (160 to cut cost); light 120-150, mid 150-180, heavy 180-254 | SewGuide; Makers Row (quoting Printful, May 2026) *(retailer pages)* |
| Shirt or blouse cotton | poplin 120-150, shirting 130-200 | SewGuide; Minerva Patterns Journal 2026 gives shirtings 100-150 and poplin 150-250 *(they disagree)* |
| Denim | 250-350 light, 350-400 mid, 400+ heavy (thin dressmaking denim 200-300) | SewGuide (conflicts with itself); Minerva Patterns 250-350 |
| Light dress fabric | sheer voile and chiffon under 100 (polyester chiffon 40-70); soft dresses 100-150; dresses in general 150-250 | Minerva Patterns; SewGuide |
| Underwear knit | 104-206 in seven measured knit underwear fabrics: cotton/elastane single jersey 173 and 203, viscose/elastane 206, modal/elastane 194, polyester/elastane 104 (single jersey), nylon/elastane interlock 192, polyester/elastane warp knit 178 | Zulifqar et al. 2023, *Industria Textila* 74(4):479 ff., Table 1 (read; the table text was partly scrambled, so the pairing of each weight to each fibre is as I read it, not certain) |

The two blog sources and the 2026 trade pages are not standards; the underwear figures are measured but from seven fabrics only. Typical vendor weights are quoted at a fixed construction and finish, so engine values of about 150 for jersey, 120 for shirt cotton, 340 for denim, 100 for a light dress and 180 for underwear sit inside or at the edge of the ranges quoted *(estimate)*.

Gaps: CAESAR tables (not opened); chest and bust circumference landmark definitions for women; ANSUR thigh circumference is at the top of the thigh, not mid-thigh, so it is not comparable with bodybuilder mid-thigh girths; Gallagher 2000 body-fat-at-BMI table and the Leahy 2012 equations (abstracts only); any thickness-by-site map for lean/average/obese adults from one study that also gives body fat %; Aldrich and other pattern-book ease charts in cm; a heavily trained woman's girths from a modern sample; breast base dimensions, projection, density and a large-sample volume distribution; testis dimensions; clitoral and dorsal-vein calibres, penile vessel calibre from a source I opened beyond the cavernous artery and the internal pudendal CT study; Lloyd 2005's full text; PMC pages and DTIC and cdc.gov PDF links refused automated fetches (PMC, DTIC 403; I used Europe PMC and mirrors).
