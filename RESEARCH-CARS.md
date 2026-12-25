# Cars, tires, wheels, steering and suspension: numbers and formulas for a real-time rigid-body car

Research only. Nothing was sent to any site except public page fetches and generic searches.

## How to read the tags

| Tag | Meaning |
|---|---|
| **[F]** | Found in a page or file I actually read this session (source ID given). |
| **[D]** | Derived by me by arithmetic from [F] numbers (the arithmetic is shown). |
| **[M]** | Standard textbook formula or typical range written from memory (Pacejka 2012, Gillespie, Milliken, Dixon, Wong). I did **not** re-open the book this session. Check before you rely on it. |
| **[E]** | Estimate. No source found. A starting value to calibrate against section 6. |

## Sources

| ID | Source | URL |
|---|---|---|
| S1 | MathWorks Vehicle Dynamics Blockset, Combined Slip Wheel CPI. Default MF 6.2 set for a "mid-size passenger car 235/45R18" (about 150 coefficients) | https://www.mathworks.com/help/vdynblks/ref/combinedslipwheelcpi.html |
| S2 | Siemens Simcenter Tire / Altair MF-Tyre/MF-Swift manual (reduced-input rule, parameter list). The saved PDF has no example .tir values. | https://2024.help.altair.com/2024/hwdesktop/hwx/topics/motionview/MFTyre-MFSwift_Help.pdf |
| S3 | NHTSA inertia database, Heydinger et al., SAE 1999-01-1336 (496 measured vehicles). Full text mirror. | https://www.lfs.net/attachment/44487 and https://saemobilus.sae.org/content/1999-01-1336 |
| S4 | Eibach 2016 MX-5 (ND) sheet: OE spring rates, OE bar sizes, measured bar rates | https://images.carid.com/eibach/suspension-systems/pdf/e10-55-019-01-22-product-information.pdf |
| S5 | MX-5 ND technical specification | https://www.roadster.blog/2015/11/mx-5-roadster-nd-technical-specification.html |
| S6 | VW newsroom, Golf 7 data and running gear | https://www.volkswagen-newsroom.com/en/vehicle-data-golf-7-profile-20039 and https://www.volkswagen-newsroom.com/en/the-new-golf-das-auto-international-driving-presentation-2797/the-new-golf-running-gear-suspensions-2847 |
| S7 | auto-data.net, Golf VII Variant 1.4 TSI (track, kerb weight, turning circle) | https://www.auto-data.net/en/compare&carId1=18425&carId2=&carId3= |
| S8 | Friction and rolling-resistance table quoting Wong "Theory of Ground Vehicles" 2nd ed. 1993 and Bosch Automotive Handbook 4th ed. | https://hpwizard.com/tire-friction-coefficient.html |
| S9 | Ozerem and Morrey (Oxford Brookes), brush-based thermo-physical tyre model. Structure follows Kelly and Sharp 2012. | https://radar.brookes.ac.uk/radar/file/9c79f105-7bed-4abf-be0d-4e6be7d9eb46/1/fulltext.pdf |
| S10 | Horne hydroplaning equation (10.35 sqrt(p) mph) via Wikipedia, and the NASA original | https://www.wikipedia.org/wiki/Aquaplaned and https://ntrs.nasa.gov/api/citations/19640000612/downloads/19640000612.pdf |
| S11 | Assetto Corsa community tyre file (a game, not measured data) | https://gitlab.eng.unimelb.edu.au/fwongkwok/mur-assettocorsa/-/commit/3d86876063c74c6c27114564b194cb76df530c5e.diff |
| S12 | MX-5 ND instrumented test (0.90 g skidpad, 158 ft from 70 mph), mirror of a magazine test | https://integrityexports.com/wp-content/uploads/2015/06/2016-mazda-mx-5-miata-club-test-review |
| S13 | SAE 2026-26-0607, tyre vertical dynamic stiffness and damping on Flat-Trac (abstract only) | https://saemobilus.sae.org/papers/experimental-evaluation-tyre-vertical-dynamic-stiffness-damping-ride-model-applications-using-flat-trac-2026-26-0607 |
| S14 | Vortex Studio documentation, Pacejka 1989 secondary coefficient tables (another published set, not verified, not used below) | https://vortexstudio.atlassian.net/wiki/spaces/VSD2504/pages/4070350345 |
| S15 | Honda technical review (RRC about 0.008 to 0.010, snippet only) | https://global.honda/en/technical-review/PDF/031-1/31-1_76e.pdf |
| S16 | APR Mk7 GTI spring listing (OEM front 184 lb/in, snippet only) | https://www.goapr.com/products/suspension/spring/parts/SUS00014 |
| S17 | ADAC 2021 summer tyre test summary for 205/55R16 (Golf VII, wear 24.8k to 55.3k km) | https://www.wheel-size.com/articles/adac-2021-summer-tire-test-r16/ |
| B1 | Pacejka, Tire and Vehicle Dynamics, 3rd ed. (equations of section 1 follow Ch. 4, not re-read) | https://shop.elsevier.com/books/tire-and-vehicle-dynamics/pacejka/978-0-08-097016-5 |
| B2 | Besselink, Schmeitz, Pacejka 2010, MF-Swift with inflation pressure (not read) | https://typeset.io/pdf/an-improved-magic-formula-swift-tyre-model-that-can-handle-3t2es08140.pdf |

Pages that blocked me (403 or binary only): eng-tips 205/60R15 .tir post, UNCC and DTIC theses, O'Reilly Appendix 3 of Pacejka, Car and Driver and Yahoo mirrors of the Golf test, Mazda USA spec PDF (image only). No full .tir for a 205/55R16 or a semi-slick could be fetched.

---

## 1. Tire force model

### 1.1 Conventions (use these so the published signs work)

- Wheel frame: x forward, y left, z up. `vx`, `vy` are the contact-point velocity in the wheel plane. `Ω` is spin rate, `Re` effective rolling radius.
- Slip ratio `κ = (Ω·Re − vx) / max(|vx|, vmin)`. Positive when driven, so `PKX1 > 0` gives `Fx > 0`.
- Slip angle `α = atan(vy / max(|vx|, vmin))`. With `PKY1 < 0` (the published sets) `Fy < 0` for `vy > 0`, so the force opposes the slip velocity.
- `γ* = sin(camber)`, `dfz = (Fz − Fz0') / Fz0'`, `Fz0' = LFZO·FNOMIN`, `ε = 1e-6`. `atan` is the plain arctangent.

### 1.2 Pure slip, MF 6.1/6.2 without turn slip [M, Pacejka 2012 Ch. 4; coefficient names match S1]

```
Longitudinal
  Cx   = PCX1·LCX
  μx   = (PDX1 + PDX2·dfz)(1 − PDX3·γ*²)·LMUX         (6.2 adds pressure terms)
  Dx   = μx·Fz
  Kxk  = Fz (PKX1 + PKX2·dfz)·exp(PKX3·dfz)·LKX        (slip stiffness, N per unit κ)
  Bx   = Kxk / (Cx·Dx + ε)
  SHx  = (PHX1 + PHX2·dfz)·LHX ;   κx = κ + SHx
  Ex   = (PEX1 + PEX2·dfz + PEX3·dfz²)(1 − PEX4·sgn(κx))·LEX     (cap at 1)
  SVx  = Fz (PVX1 + PVX2·dfz)·LVX·LMUX
  Fx0  = Dx·sin( Cx·atan( Bx·κx − Ex(Bx·κx − atan(Bx·κx)) ) ) + SVx

Lateral
  Cy   = PCY1·LCY
  μy   = (PDY1 + PDY2·dfz)(1 − PDY3·γ*²)·LMUY
  Dy   = μy·Fz
  Ky   = PKY1·Fz0'·(1 + pressure term)·sin( 2·atan( Fz / (PKY2·Fz0'·LFZO) ) )·(1 − PKY3|γ*|)·LKY
  By   = Ky / (Cy·Dy + ε)
  Kyγ  = Fz (PKY6 + PKY7·dfz)·LKYC                      (camber stiffness)
  SVyγ = Fz (PVY3 + PVY4·dfz)·γ*·LKYC·LMUY
  SHy  = (PHY1 + PHY2·dfz)·LHY + (Kyγ·γ* − SVyγ)/(Ky + ε)
  SVy  = Fz (PVY1 + PVY2·dfz)·LVY·LMUY + SVyγ
  αy   = α + SHy
  Ey   = (PEY1 + PEY2·dfz)(1 + PEY5·γ*² − (PEY3 + PEY4·γ*)·sgn(αy))·LEY   (cap at 1)
  Fy0  = Dy·sin( Cy·atan( By·αy − Ey(By·αy − atan(By·αy)) ) ) + SVy
```

Why this form: `Dx, Dy` are the peak (μ·Fz), `Kxk, Ky` the slope at zero slip, `C` sets the curve shape, `E` the curvature after the peak. The load sensitivity lives only in `PDX2/PDY2` (peak) and in the `sin(2·atan)` term of `Ky` (stiffness rises with load, peaks near `Fz = PKY2·Fz0`, then falls).

### 1.3 Combined slip, MF 6.1 (cheap enough for 1 kHz) [M]

```
Fx = Gxα·Fx0
  Bxα = (RBX1 + RBX3·γ*²)·cos(atan(RBX2·κ))·LXAL ;  Cxα = RCX1 ;  Exα = REX1 + REX2·dfz (cap 1)
  SHxα = RHX1 ;   αs = α + SHxα
  Gxα = cos(Cxα·atan(Bxα·αs − Exα(Bxα·αs − atan(Bxα·αs))))
      / cos(Cxα·atan(Bxα·SHxα − Exα(Bxα·SHxα − atan(Bxα·SHxα))))

Fy = Gyκ·Fy0 + SVyκ
  Byκ = (RBY1 + RBY4·γ*²)·cos(atan(RBY2(α − RBY3)))·LYKA ;  Cyκ = RCY1
  Eyκ = REY1 + REY2·dfz (cap 1) ;  SHyκ = RHY1 + RHY2·dfz ;  κs = κ + SHyκ
  Gyκ = cos(Cyκ·atan(Byκ·κs − Eyκ(Byκ·κs − atan(Byκ·κs))))
      / cos(Cyκ·atan(Byκ·SHyκ − Eyκ(Byκ·SHyκ − atan(Byκ·SHyκ))))
  SVyκ = μy·Fz·(RVY1 + RVY2·dfz + RVY3·γ*)·cos(atan(RVY4·α))·sin(RVY5·atan(RVY6·κ))·LVYKA
```

### 1.4 Aligning moment (MF 6.1, structure) [M]

```
Mz = −t·Fy' + Mzr + s·Fx
  αt  = α + SHt ;   SHt = QHZ1 + QHZ2·dfz + (QHZ3 + QHZ4·dfz)·γ*
  Bt  = (QBZ1 + QBZ2·dfz + QBZ3·dfz²)(1 + QBZ4·γ* + QBZ5|γ*|)·LKY/LMUY
  Ct  = QCZ1
  Dt  = Fz (R0/Fz0')(QDZ1 + QDZ2·dfz)(1 + QDZ3·γ* + QDZ4·γ*²)·LTR
  Et  = (QEZ1 + QEZ2·dfz + QEZ3·dfz²)(1 + (QEZ4 + QEZ5·γ*)(2/π)·atan(Bt·Ct·αt))
  t   = Dt·cos( Ct·atan( Bt·αt − Et(Bt·αt − atan(Bt·αt)) ) )·cos(α)          (pneumatic trail, m)
        in combined slip use αt,eq = sgn(αt)·sqrt(αt² + (Kxk/Ky)²·κ²)
  Fy' = Fy − SVyκ
  Mzr = Dr·cos(atan(Br·αr))·cos(α)          (residual; Dr uses QDZ6..QDZ9, Br uses QBZ9)
  s   = R0 (SSZ1 + SSZ2·Fy/Fz0' + (SSZ3 + SSZ4·dfz)·γ*)·LS                  (Fx moment arm)
```

For real time you can drop `Mzr` and the turn-slip block (`PDXP*`, `PKYP*`, `PDYP*`, `QDTP*`, `QCRP*`, `QBRP*`, `QDRP*`). Keep pneumatic trail: it is what the steering wheel feels. Typical `t` at small slip is 25 to 45 mm and falls to near zero at the limit [M].

### 1.5 Brush model, if you want a 6-parameter fallback [M, Pacejka Ch. 3]

```
isotropic combined slip:  σ = sqrt(σx² + σy²),   σx = κ/(1+κ),   σy = tan(α)/(1+κ)
θ = Cσ / (3·μ·Fz)                 (Cσ = slip stiffness in N per unit slip, one for x, one for y)
F(σ) = 3·μ·Fz·θσ·(1 − |θσ| + (θσ)²/3)    for |θσ| < 1
F(σ) = μ·Fz                                for |θσ| ≥ 1
Fx = F·σx/σ ,  Fy = F·σy/σ      (use θx, θy and an ellipse if Cx ≠ Cy)
pneumatic trail t = (a/3)·(1 − 3|θσ| + 3(θσ)² − |θσ|³)/(1 − |θσ| + (θσ)²/3)/... ≈ a/3 at zero slip, 0 at |θσ| = 1  (a = half contact length)
```

### 1.6 Full coefficient set, road tire (S1, MathWorks default "235/45R18", MF 6.2, all [F])

Use as a template. Scale it to your tire with `FNOMIN`, `LMUX`, `LMUY` (section 1.7). Pressure terms are the `PP*` entries. One caution: `PPY1 = −0.62` as printed means cornering stiffness falls with pressure in that formula. Test the sign against Besselink 2010 (B2) before you trust pressure sweeps.

Not printed in the page text I could read: `FNOMIN`, `NOMPRES`, `UNLOADED_RADIUS`, `WIDTH`, `VERTICAL_STIFFNESS`, `VERTICAL_DAMPING`, `QBZ7`, `QBZ8`, `QDZ5`, `PTX*`, `PTY*`. Those I give as [E] in 1.7 to 1.9.

Block-level values: `LONGITUDINAL_STIFFNESS = 388714 N/m`, `LATERAL_STIFFNESS = 157087 N/m`, `PCFX1 = 0.18539`, `PCFX2 = 0`, `PCFX3 = 0`, `PCFY1 = 0.16318`, `PCFY2 = 0`, `PCFY3 = 0.24909`, `Q_RA1 = 0.67594`, `Q_RA2 = 0.73800`, `Q_RB1 = 1.04487`, `Q_RB2 = −1.19176`. All scale factors `L*` default to 1.

| Block | Coefficients |
|---|---|
| Longitudinal pure | PCX1 1.58523, PDX1 1.02391, PDX2 −0.08424, PDX3 0, PEX1 0.110313, PEX2 0.313469, PEX3 0, PEX4 0.001606, PKX1 21.3873, PKX2 14.0007, PKX3 −0.405326, PHX1 0.000212599, PHX2 0.00115951, PVX1 1.5924e-5, PVX2 1.0432e-4, PPX1 −0.349461, PPX2 0.387840, PPX3 −0.096995, PPX4 0.063227 |
| Longitudinal combined | RBX1 12.7633, RBX2 9.57871, RBX3 0, RCX1 1.02796, REX1 −0.452025, REX2 −0.473049, RHX1 0.000233272 |
| Lateral pure | PCY1 1.34300, PDY1 0.878268, PDY2 −0.064460, PDY3 0, PEY1 −0.809777, PEY2 −0.600181, PEY3 0.099173, PEY4 −6.55780, PEY5 0, PKY1 −15.5715, PKY2 1.73127, PKY3 0.365350, PKY4 1.98177, PKY5 0, PKY6 −0.884005, PKY7 −0.237260, PHY1 −0.00183371, PHY2 0.00346401, PVY1 −0.00675428, PVY2 0.0363792, PVY3 −0.163544, PVY4 −0.491003, PPY1 −0.620596, PPY2 −0.064782, PPY3 −0.164649, PPY4 0.283194, PPY5 0 |
| Lateral combined | RBY1 10.7589, RBY2 7.70420, RBY3 3.4028e-6, RBY4 0, RCY1 1.06692, REY1 0.308245, REY2 7.4878e-6, RHY1 0.0118479, RHY2 7.6365e-6, RVY1 0.0560024, RVY2 7.4849e-6, RVY3 0, RVY4 98.4047, RVY5 2.02759, RVY6 15.7623 |
| Aligning | QBZ1 11.6667, QBZ2 −1.30355, QBZ3 0, QBZ4 0.177918, QBZ5 −0.162481, QBZ6 0, QBZ9 30.1446, QBZ10 0, QCZ1 1.29027, QDZ1 0.0886973, QDZ2 −0.00586348, QDZ3 0.380560, QDZ4 0, QDZ6 0.00160915, QDZ7 −0.00211036, QDZ8 −0.139219, QDZ9 0.00816586, QDZ10 0, QDZ11 0, QEZ1 −2.19802, QEZ2 1.01851, QEZ3 0, QEZ4 0.278380, QEZ5 −0.548415, QHZ1 0.00148361, QHZ2 0.00202018, QHZ3 0.240317, QHZ4 −0.210114, PPZ1 −0.443928, PPZ2 0, SSZ1 0.00915000, SSZ2 0.0389831, SSZ3 0, SSZ4 0 |
| Overturning | QSX1 −0.00788308, QSX2 0.954630, QSX3 0.0155856, QSX4 0.125905, QSX5 1.01110, QSX6 20.1939, QSX7 0.310818, QSX8 −0.0430824, QSX9 0.636494, QSX10 0.142438, QSX11 0.346767, QSX12..14 0, PPMX1 0 |
| Rolling resistance | QSY1 0.00699078, QSY2 0, QSY3 0.00153535, QSY4 8.5571e-5, QSY5 0, QSY6 0, QSY7 0.894439, QSY8 −0.403228 |
| Turn slip | PDXP1 0.396718, PKYP1 1.00587, PDYP1 0.404830, PHYP1 0.992732, PHYP2 0.150353, PHYP4 −3.98989, PECP1 0.502379, QDTP1 10.0179, QCRP1 0.200628, QCRP2 0.0995736, QBRP1 0.0997107, QDRP1 1.01433 (others 0) |

Checks I ran on the set [D]:

- Friction peaks are low for a road tire: `μx = 1.02`, `μy = 0.88` at nominal load. Multiply `LMUX`, `LMUY` by 1.1 to 1.25 for a summer tire (target 1.0 to 1.1 peak).
- Camber thrust: `Kyγ = Fz·|PKY6| = 0.884·Fz` per rad of camber, about 61 N per degree at 4 kN. About 5 to 6 % of cornering stiffness per degree, which is realistic.
- Load sensitivity: `μy` falls 0.064 for every +100 % of `dfz`. Peak force still rises with load, but less than linearly.

### 1.7 Scaling the set to 205/55R16 (road) and 205/50R16 (ND, semi-slick available)

| Item | Value | Tag |
|---|---|---|
| `FNOMIN` rule | 0.8 × (load index in N). Load index 91 = 615 kg = 6033 N, so `FNOMIN = 4826 N` | rule [F] S2, load index table [M] |
| `UNLOADED_RADIUS` 205/55R16 | `0.0254·16/2 + 0.55·0.205 = 0.3160 m` | [D] |
| `UNLOADED_RADIUS` 205/50R16 | `0.2032 + 0.1025 = 0.3057 m` | [D] |
| `NOMPRES` | 220 kPa (32 psi) | [E] |
| Peak μ at nominal load, summer road tire | 1.0 to 1.1 (set `LMUX`, `LMUY` about 1.1 to 1.2 on the S1 set) | [E] |
| Semi-slick (e.g. 205/50ZR16 trackday tire on the ND, S/Wikipedia list) | `LMUX`, `LMUY` 1.25 to 1.40 over the road set; `PDY2` about −0.12 to −0.20 (stronger load sensitivity); `LKY` 1.1 to 1.2; narrower temperature window (1.9 below) | [E] |
| Slick game reference (not measured) | Hoosier-style: `DX_REF 1.80`, `DY_REF 1.74`, `LS_EXPY 0.72` (load exponent), relaxation 0.096 m | [F] S11, game data |

I found no published MF coefficient file for a real semi-slick. If you need one, the sources are Calspan TTC (FSAE consortium, members only), Milliken Research Associates tire data, or Michelin SiMix chassis datasets (https://chassis-simulation-datasets.michelin.com), all gated.

### 1.8 Relaxation length and low-speed handling

Physics: the carcass and tread deflect before the contact patch force changes. The lateral relaxation length is `σα ≈ Cfα / Kcarcass,y` [F in S9: `σy = Cfα/Ky`].

| Quantity | Value | Tag |
|---|---|---|
| `σα` for the S1 tire | `Cfα ≈ 62 kN/rad` (assuming `Fz0 = 4 kN`) divided by `LATERAL_STIFFNESS = 157087 N/m` gives **0.40 m** | [D], `Fz0` [E] |
| `σκ` | 0.15 to 0.35 m (shorter than `σα`) | [E] |
| MF-Tyre fits | `σα = PTY1·sin(2·atan(Fz/(PTY2·Fz0')))·(1 − PKY3|γ*|)·R0`, `σκ = Fz(PTX1 + PTX2·dfz)·exp(−PTX3·dfz)(R0/Fz0)`. Typical values PTX1 ~2.3, PTX2 ~1.4, PTX3 ~0.6, PTY1 ~2.1, PTY2 ~2.0 | [M], not in S1 text |
| Game slick relaxation | 0.096 m | [F] S11 |

Algorithm that keeps a parked car from creeping and survives substeps:

```
state per wheel: ux (m), uy (m)    // contact-point deflection, "stretched string"
per substep dt, with σx = σκ, σy = σα:
  a      = |vx| dt / σ                 // use exp update, not Euler: unconditionally stable
  ux'    = ux·e^(−a) − (vsx)·σ/|vx|·(1 − e^(−a))     for |vx| > vlow
  // equivalently the ODE   du/dt = −vs − (|vx|/σ)·u    with vsx = vx − Ω·Re, vsy = vy
  slip fed to the MF:  κ' = −ux/σx ,  tan(α') = uy/σy
  force:  F = F_MF(κ', α')                 // blend below

low speed (|vx| < vlow ≈ 1 to 3 m/s):
  w   = smoothstep(0.5·vlow, vlow, |vx|)
  Flow_x = −cx·ux − dx·dux/dt,  Flow_y = −cy·uy − dy·duy/dt   // linear spring-damper on the deflection
        cx = Kxk/σx ,  cy = |Ky|/σy ,  d = 2·ζ·sqrt(c·m_eff) with ζ ≈ 0.7..1
  F   = w·F_MF + (1 − w)·Flow
  clamp  |F| ≤ μ·Fz       // friction circle on the combined vector; this gives a true stick/slip at rest
```

A parked car with the handbrake on: `vs = 0`, so `ux` stays constant, `Flow` balances gravity on a slope, and the car holds until `|F|` reaches `μ·Fz`. The MF-Tyre manual does the same job with its own low-speed blend (parameters `VXLOW`, `LONGVL`); the exact defaults are in S2, I did not extract them [M].

### 1.9 Rolling resistance

```
My   = −sgn(vx)·Fz·R0·( QSY1 + QSY2·Fx/Fz0 + QSY3·|vx/Vref| + QSY4·(vx/Vref)^4 + (QSY5 + QSY6·Fz/Fz0)γ² )·(Fz/Fz0)^QSY7·(p/p0)^QSY8·LMY
Vref = 16.67 m/s (60 km/h)         [M]
f_rr = My / (Fz·R0)      (Fx term and camber term ignored below)
```

With the S1 numbers, at nominal pressure and load [D]:

| Speed | f_rr |
|---|---|
| 0 | 0.0070 |
| 50 km/h | 0.0083 |
| 100 km/h | 0.0102 |
| 130 km/h | 0.0122 |
| 200 km/h | 0.0227 (standing wave region; the quartic term takes over) |

Pressure: `(p/p0)^−0.403`, so 20 % less pressure gives 9 % more resistance. Cross-checks: ordinary passenger tires 0.008 to 0.010 [F, S15 snippet]; passenger car on concrete 0.015 and on asphalt 0.013, field 0.10 to 0.35 [F, S8, Wong/Bosch]. Wet = dry × 1.2 (S8 text).

### 1.10 Vertical stiffness and damping

| Quantity | Value | Tag |
|---|---|---|
| Vertical stiffness 205/55R16 at 220 kPa, nominal load | 200 to 240 kN/m (use 220 kN/m) | [E]. Sanity check: 4826 N / 20 mm deflection = 241 kN/m [D] |
| Pressure sensitivity | +22 % pressure (216 to 264 kPa) gave +12 to 14 % stiffness, so `k ∝ p^0.6` | [F] S13 |
| Rolling vs standing | Rolling stiffness is lower than standing; rises with speed | [F] S13 (no numbers) |
| Damping | 400 to 800 N·s/m (use 500) | [E]. The only measured number I found is a **motorcycle** tire in a thesis: 165570 N/m and 607 N·s/m (https://riuma.uma.es/bitstreams/fdb4a89a-fe5f-4ee1-8ca9-95cf3a5350a7/download) [F] |
| Model | `Fz = max(0, k·δ + c·δ̇)` with `δ` computed from a ray or sphere-sweep over the contact patch; add a progressive term `+k2·δ²` near rim contact | [M] |
| Radius loss | `Re ≈ R0 − Fz/k·(0.4..0.6) − …`; loaded radius about 297 mm at 4.8 kN for 316 mm free radius | [D] |
| Wheel hop check | `f = 1/(2π)·sqrt((kt + kw)/mu) = sqrt(240000/40)/(2π) = 12.3 Hz` for `mu = 40 kg`. Real cars: 10 to 15 Hz | [D], range [M] |
| Time step | `sqrt(kt/mu) = 77 rad/s`, so explicit stability needs `dt < 25 ms`. A 4 ms (240 Hz) substep is safe; use ≥ 1 kHz only if the damper is stiff | [D] |

---

## 2. Friction by surface and water

### 2.1 Surface multipliers (applied to `LMUX`, `LMUY`; relative to dry asphalt = 1.0)

Primary numbers [F, S8: Wong 1993 p.26]: peak / sliding coefficient.

| Surface | Peak μ | Sliding μ | Multiplier vs dry asphalt (0.85 peak) | Tag |
|---|---|---|---|---|
| Asphalt and concrete, dry | 0.80 to 0.90 | 0.75 | 1.00 (sliding/peak 0.88) | [F] |
| Asphalt, wet | 0.50 to 0.70 | 0.45 to 0.60 | 0.70 (0.60 to 0.82) | [F], ratio [D] |
| Concrete, wet | 0.80 | 0.70 | 0.94 | [F], [D] |
| Gravel (loose, packed road) | 0.60 | 0.55 | 0.70 | [F], [D] |
| Earth road, dry | 0.68 | 0.65 | 0.80 | [F], [D] |
| Earth road, wet | 0.55 | 0.40 to 0.50 | 0.65 | [F], [D] |
| Snow, hard-packed | 0.20 | 0.15 | 0.24 | [F], [D] |
| Ice | 0.10 | 0.07 | 0.12 | [F], [D] |
| Grass, dry | 0.40 to 0.55 | 0.35 to 0.45 | 0.55 | [E] (no source) |
| Grass, wet | 0.25 to 0.35 | 0.2 to 0.3 | 0.35 | [E] |
| Kerb, painted or smooth (dry) | 0.7 to 0.85 | 0.6 to 0.7 | 0.9 (wet 0.45) | [E] |
| Rumble strip, sausage kerb | friction as asphalt, add vertical bumps of 10 to 30 mm geometry | | | [E] |

Notes:

- Sliding values are what you get after the peak. In the MF model that is the tail set by `Cx` and `Ex` (about 0.88 of peak on dry asphalt).
- On loose or soft surfaces the slip stiffness also falls (estimate: gravel `LKX, LKY` 0.6, snow 0.4, ice 0.35; the peak occurs at larger slip). Add a sinkage drag term on soft ground (rolling resistance in 1.9; use Bosch: rolled gravel 0.02, unpaved 0.05, field 0.10 to 0.35 [F, S8]).
- Speed dependence of peak μ (falling about 5 to 10 % from 50 to 150 km/h on dry asphalt) [M].

### 2.2 Water depth and hydroplaning speed

| Formula | Value | Tag |
|---|---|---|
| Horne total hydroplaning, smooth or commercially treaded car tires | `Vp [mph] = 10.35·sqrt(p [psi])` (lift coefficient 0.7). At 35 psi gives 61 mph. In metric: `Vp [km/h] = 6.34·sqrt(p [kPa])`, so 220 kPa gives 94 km/h | [F] S10 |
| Horne neglects film depth; later fits used a pressure exponent as low as 0.21 for truck tires | | [F] S10 search text |
| Film-depth fit (Gallaway-based; attribution from a search summary, not verified) | `Vp [mph] = 26.04·WFT^−0.259`, `WFT` in inches, valid for films below about 0.095 in (2.4 mm) | [F] weak |
| Derived values | 1 mm gives 97 km/h; 2 mm gives 81 km/h; 2.4 mm gives 77 km/h | [D] |
| Tread depth, tire width and worn tread lower `Vp` | direction only | [F] qualitative |

Implementation [E]: `r = v/Vp`; wet multiplier on top of the wet-asphalt value: `fh = 1 − 0.9·smoothstep(0.7, 1.05, r)`, so the tire is nearly floating at `r ≥ 1`. Apply to `LMUX, LMUY` and also scale the slip stiffnesses by `1 − 0.7·smoothstep(0.8, 1.05, r)`. Lateral hydroplaning is reached at a lower `r` than straight-line (ADAC notes on 205/55R16 show good tires losing lateral grip first, S17 qualitative). Standing water of 0.5 to 1 mm is a damp road: use the wet multiplier only.

---

## 3. Tire temperature, pressure, wear, damage

### 3.1 Thermal model (three nodes: tread, carcass, inflation gas) [F structure: S9, based on Kelly and Sharp 2012]

```
Heat in:
  deflection power  Qdp_i = η_i·|vx|·|F_i|     i = x, y, z     (η = efficiency, estimate)
  Qdp = Qdp_x + Qdp_y + Qdp_z ;   tread gets RCT·Qdp, carcass gets (1 − RCT)·Qdp
  friction power    Qfp = RRT·( |vsx|·|Fx,slide| + |vsy|·|Fy,slide| )      (sliding part of the patch only)
Heat flow:
  tread-road     Q21 = h21·(Tt − Tr)·A_adhere
  tread-carcass  Q23 = h23·(Tt − Tc)
  tread-ambient  Q25 = h25·(Tt − Ta)
  carcass-gas    Q34 = h34·(Tc − Ti)
  carcass-ambient Q35 = h35·(Tc − Ta)
ODEs:
  dTt/dt = ( Qfp + Qdp_t − Q21 − Q23 − Q25 ) / (cp_t·m_t)
  dTc/dt = ( Qdp_c + Q23 − Q34 − Q35 ) / (cp_c·m_c)
  dTi/dt = Q34 / (cp_i·m_i)
Pressure (ideal gas, constant volume):  p_abs,hot = p_abs,cold·(Ti_hot / Ti_cold)
```

S9 gives the structure and says parameters were fitted to FSAE data but prints no values in the text. The values below are my estimates for a 205/55R16 [E]:

| Parameter | Value | Tag |
|---|---|---|
| Tread (surface + bulk) mass `m_t` | 1.5 kg, `cp` 1800 J/(kg·K) → 2.7 kJ/K | [E] |
| Carcass + belts + sidewalls `m_c` | 6 kg, `cp` 1500 J/(kg·K) → 9 kJ/K | [E] |
| Gas: V about 30 L, 3.2 bar abs, 293 K → 0.114 kg of air, `cv` 718 → 82 J/K | | [D] |
| Contact patch area | `Fz / p_contact`: 4 kN / 250 kPa → 0.016 m² (about 140 mm × 115 mm) | [E] |
| External convection `h` | `h = 10.45 − v + 10·sqrt(v) W/(m²·K)` (v in m/s, wind past the tire) | [M] |
| Tread-road conduction | `h21` 500 to 1500 W/(m²·K) | [E] |
| Heat fraction `RRT` | 0.5 to 0.8 of sliding frictional power | [E] |
| Time constants | tread about 5 to 15 s; carcass 100 to 300 s; cooling after a stop 10 to 20 min | [E] |

Check: a road tire reaches about 60 to 80 °C tread temperature after a few minutes of hard cornering, 90 to 110 °C for semi-slicks on track [E]. If your 1 g skidpad lap gets a road tire past 110 °C in two minutes, the heating is too strong.

### 3.2 Grip versus temperature

Real curves are measured on the tire; none was found for a road tire. Shapes to use [E]:

```
g(T) = g_floor + (1 − g_floor)·exp(−((T − Topt)/W)²)
road summer:   Topt 70 °C (tread), W 40 K, g_floor 0.80      (cold 20 °C road tire: g ≈ 0.85)
semi-slick:    Topt 85 °C (tread), W 30 K, g_floor 0.60
slick/racing:  Topt 80 to 100 °C,  W 20 to 25 K
μ = μ0·g(T),  Cα·(1 − 0.003·(T − Topt)) for T > Topt  (cornering stiffness falls with temperature, same idea as S9)
```

Game reference (not measured): a grip curve that peaks at 1.0 near 75 °C and falls to 0.6 at 0 and 300 °C; thermal transfer coefficients such as `SURFACE_TRANSFER 0.018`, `CORE_TRANSFER 0.0013`, `FRICTION_K 0.18`, `ROLLING_K 0.28`, `COOL_FACTOR 1.3` are from a community Hoosier tire file [F] S11. Use only to see magnitudes, units differ from SI.

### 3.3 Pressure rise

`p_gauge,hot = (p_gauge,cold + 101.3 kPa)·(Ti_hot/Ti_cold) − 101.3 kPa`, with temperatures in kelvin [D from ideal gas]. At 220 kPa gauge cold, 20 °C: `dp/dT = 321.3/293 = 1.10 kPa/K`; gas at 60 °C gives 262 kPa, at 80 °C gives 284 kPa (+64 kPa) [D]. Pressure effects on the tire: vertical stiffness `∝ p^0.6` [F, S13]; MF 6.2 `PP*` terms and the `PCFX3`/`PCFY3` stiffness terms of S1 [F]; rolling resistance `∝ p^−0.4` [F S1]; contact length shrinks with pressure.

### 3.4 Wear and flat spots

- Tread life: 24.8k to 55.3k km for 205/55R16 summer tires in ADAC 2021 (Golf VII) [F, S17]. Use a wear rate proportional to frictional energy: `d(depth)/dt = kw·Qfp_sliding·f(T)`, and calibrate `kw` so that a typical road mix removes 8 mm over 30k to 40k km [E]. Grip loss with wear: for a game tire the file maps 15 units of wear to 70 % grip [F, S11 game]; for road tires I would use −10 % at the wear indicator, −25 % on slicks near blistering [E].
- Overheating: above about `Topt + 40 K` add graining/blistering that lowers `g_floor` permanently [E].
- Flat spot from a locked wheel: chord depth `δ = ℓ²/(8·R)`; for `ℓ = 30 mm`, `R = 0.31 m` gives 0.36 mm [D geometry]. Vertical force ripple `ΔFz ≈ kt·δ = 220 kN/m × 0.36 mm ≈ 80 N` at wheel frequency (`f = v/(2π·R)`, 14 Hz at 100 km/h), decays as the tire wears in [E]. Larger `ℓ` is possible after long lockups; amplitude rises as `ℓ²`.

### 3.5 Puncture and bead loss (no measured data found, all [E])

| State | Vertical stiffness | Radius | Peak μ and `Cα` | Rolling resistance | Notes |
|---|---|---|---|---|---|
| Slow leak (p falls over minutes) | `∝ p^0.6` | slightly smaller | `Cα` falls with p (see S1 `PP*`) | up | Warning at −20 % |
| Flat (carcass collapsed, bead still on) | 25 to 35 % | `R_loaded` about 0.26 to 0.28 m (sidewall crushed) | μ 0.5 to 0.6 of normal, `Cα` 0.4 to 0.5 | ×3 to ×5, plus a drag pull towards the flat side | Heats rapidly; allow progressive destruction |
| Bead loss (tire off rim) | rim on road: very stiff and not damped, `kt` 1 to 3 MN/m | rim radius + flange 0.23 to 0.25 m | rim-on-asphalt μ 0.3 to 0.5 (metal), no slip stiffness: use an `Fx`/`Fy` friction cone only | ×10 | Strong yaw and steering pull; spark and noise effects |
| Run-flat | 60 to 80 % of normal | −5 to −10 mm | 0.85 | ×1.5 | |

---

## 4. Suspension, steering and tires: typical values and the two cars

### 4.1 Core formulas [M]

```
wheel rate          kw = ks·MR²            (MR = spring travel per wheel travel)
damper at wheel     cw = cd·MR²
ride frequency      fn = (1/2π)·sqrt(kw / ms_corner)     (ms_corner = sprung mass per corner)
ride-rate (with tire in series)   kr = kw·kt/(kw + kt) ;   kt about 220 kN/m so kr is 8 to 10 % below kw
critical damping    cc = 2·sqrt(kw·ms_corner)           ζ = cw/cc
roll stiffness      Kφ = (kw_spring + kw_bar)·t²/2     (N·m per rad; t = track)
roll gradient       dφ/day = ms·h_roll·g / (Kφ,total − ms·g·h_roll)    (rad per g), h_roll = CG height − roll-axis height at CG
understeer gradient K_us = Wf/Cαf − Wr/Cαr    (rad per g; Wf, Wr axle loads; Cα axle cornering stiffness; add roll steer, compliance, lateral transfer)
Ackermann geometry  cot δo − cot δi = w/L       (w = kingpin spacing ≈ track; 100 % Ackermann)
parking steer torque (per tire, about the king-pin) Mps = (μ/3)·sqrt(Fz³/(π·p_inflation))     (Gillespie)
```

Typical ride frequencies: comfort cars 1.0 to 1.5 Hz, sporty road 1.5 to 2.0, track cars 2.0 to 3.5, race cars above 3.5 [M]. Front a bit lower than rear (flat ride), ratio `ff/fr ≈ 0.8 to 0.95` [M].

### 4.2 Damper curves [M for shape; the two cars below are [E]]

Dyno rule: dampers are specified as force at a shaft speed of 0.52 m/s (Dixon, The Shock Absorber Handbook): typical road car rebound 1200 to 2200 N, compression 300 to 800 N, rebound about 2 to 4 times compression [M]. Use a piecewise linear, digressive curve:

```
F(v) = c1·v                       for |v| ≤ vk       (vk ≈ 0.10 m/s)
F(v) = c1·vk + c2·(|v| − vk)      for |v| > vk       c2 ≈ 0.3..0.5 c1 (digressive)
rebound (v > 0 extension) larger than compression.
Temperature: oil viscosity makes c fall by about 30 % between 20 and 80 °C [M].
```

Average damping ratio for ride: 0.25 to 0.4 (road), 0.5 to 0.7 (track) [M]. Rebound ζ about 0.4 to 0.7 and compression ζ about 0.15 to 0.35 [M].

Bump stops: free gap 30 to 60 mm (road), progressive rate 20 to 100 N/mm over 15 to 30 mm, hit force about 3 to 4 g of corner load; rebound stop 10 to 20 mm gap [M, E].

### 4.3 Kinematics, typical values (no measured K&C data found for either car; ranges [M], not car-specific)

| Quantity | MacPherson front | Double wishbone / multi-link | Notes |
|---|---|---|---|
| Static roll-center height | 60 to 120 mm | front 40 to 80, rear multi-link 100 to 150, beam 150 to 250 | RC moves up with compression for MacPherson |
| Camber gain in bump | −0.02 to −0.04 deg/mm | −0.02 to −0.05 | Negative = more negative on compression |
| Camber change per body roll | −0.4 to −0.6 deg/deg | −0.6 to −0.8 | |
| Bump steer | ≤ 0.01 to 0.02 deg/mm | same | Toe-out on bump front is the usual sign for understeer-friendly rear toe-in under load |
| Anti-dive (front, braking) | 10 to 30 % | 20 to 40 % | |
| Anti-squat (rear driven) | n.a. | 5 to 20 % | |
| Caster | 3 to 7° | 4 to 8° | |
| KPI | 8 to 14° | 6 to 12° | |
| Mechanical trail | 15 to 30 mm | 20 to 35 mm | Plus pneumatic trail 25 to 45 mm |
| Scrub radius | −10 to +20 mm | 0 to +40 mm | |
| Toe static | front 0 to +1 mm toe-in total, rear +1 to +3 mm | | |
| Static camber | front −0.5 to −1°, rear −1 to −1.5° (road) | front −1.5 to −2.5° (track) | |
| Compliance steer | rear: toe-in under lateral load ≤ 0.1 deg/kN | | |

### 4.4 Steering

| Item | MX-5 ND | Golf VII class | Tag |
|---|---|---|---|
| Steering ratio | 15.5:1 | 14 to 15.5 (typical hatch) | ND [F S5]; Golf [E] |
| Lock to lock | 2.7 turns | 2.6 to 2.8 | ND [F S5]; Golf [E] |
| Turning circle wall-to-wall | 10.4 m | 10.9 m (kerb? sources agree 10.9) | ND [F S5]; Golf [F S7] |
| Steering angle at road wheels | about ±31° (2.7×360°/15.5 = 62.7° lock to lock) | about ±31 to 36° | [D]; matches `L/(R − …)` geometry below |
| Check: ND outer wheel | `asin(2.31/5.0)` ≈ 27.5° outer, ≈ 35° inner | | [D] |
| Power assist | double-pinion electric (DP-EPAS) | electromechanical (column or pinion) | ND [F S5]; Golf [M] |
| Ackermann | 70 to 100 % on road cars, 0 to 50 % on tracks | | [M] |

Steering torque model [M/E]:

- No-assist torque at the rack side: `Mz_total = Σ[(t_pneum + t_mech)·Fy] + friction + self-centering from caster/KPI`. At 0.8 g front lateral load (about 3 kN per tire), `t ≈ 35 mm` gives about 105 N·m per wheel at the king-pin, which is about 8 to 10 N·m at the handwheel unassisted [D].
- Parking: using the Gillespie formula with `μ = 0.9, Fz = 3.8 kN, p = 220 kPa` gives 91 N·m per tire; across two tires and a 15:1 ratio at 80 % efficiency about 15 N·m at the handwheel unassisted [D].
- EPS: `T_assist = g(speed)·f(T_driver)` with a dead band of 0.5 to 1 N·m, boost 4 to 8 at parking speed fading to 1 to 1.5 at 120 km/h, saturating at about 5 to 7 N·m driver torque at standstill, and returning torque (active damping and friction compensation) added [E]. Driver torque at 1 g in a corner: 3 to 6 N·m [E].

### 4.5 Unsprung masses

| | Front corner | Rear corner | Tag |
|---|---|---|---|
| Golf VII class | 41 kg (wheel 8.5, tire 8.5, hub/knuckle 9, disc 8, caliper 3.5, shaft/links 4) | 33 kg | [E] (VW prints only that the rear modular suspensions weigh 38 kg and 49 kg complete [F, S6], not unsprung) |
| MX-5 ND | 31 kg | 30 kg | [E] |

Wheel plus tire polar inertia: 0.85 to 1.0 kg·m² (17 kg, radius of gyration 0.22 m) [E]; a 10 in FSAE tire/wheel is 0.16 kg·m² in the game file [F S11].

---

## 5. Two complete consistent parameter sets

Reference cars: (A) VW Golf VII 1.4 TSI class, FWD C-segment hatch; (B) Mazda MX-5 ND 1.5, light RWD roadster. Numbers marked F come from the sources; everything else is derived or estimated with the formulas of section 4.1. Unit: SI.

### 5.1 Car A: FWD C-segment hatchback, 1300 kg

| Parameter | Value | Tag |
|---|---|---|
| Total mass (with 75 kg driver, about half tank) | 1300 kg | [E] (1.4 TSI Variant kerb 1329 kg per S7 [F]) |
| Wheelbase `L` | 2.637 m | [F] S6 |
| Track front / rear | 1.540 / 1.515 m | [F] S7 (1549/1520), carsopedia (1541/1515) |
| Front weight fraction | 0.60 (a = 1.055 m, b = 1.582 m) | [D] from S3: Civic 60.4 %, Sentra 62.1 %, Saturn SL 59.8 %, Tercel 59.9 %, Protege 61.4 %, Corolla FX 61.2 % (from `1 − a/L`) |
| Axle loads | front 7652 N (3826 per wheel), rear 5100 N (2550 per wheel) | [D] |
| CG height | 0.54 m | [D] S3: 1987 Corolla FX hatch 0.543 m; sedans 0.50 to 0.53 m; Golf is taller than the sedans |
| Inertia Ixx (roll), Iyy (pitch), Izz (yaw), about the CG | 555, 2350, 2500 kg·m² | [D] scaled from S3 Saturn SL (1127 kg, L 2.598, track 1.44: 421, 1975, 2125) by mass and `L²` (Izz, Iyy) and by mass×`t²` (Ixx); Ixz ≈ 0 |
| Unsprung mass per corner | front 41 kg, rear 33 kg → sprung 1134 kg (front 696 per axle, rear 454 per axle) | [E] |
| Tire | 205/55R16 91V, `R0 = 0.316 m`, `FNOMIN = 4826 N`, nominal 220 kPa | [D], [E] |
| Tire vertical | `kt = 220 kN/m`, `ct = 500 N·s/m` | [E] |
| Tire model | S1 coefficient set, `FNOMIN = 4826`, `LMUX = LMUY = 1.15` | [E] |
| Front suspension | MacPherson strut, lower wishbone, subframe [F S6] | |
| Rear suspension | multilink (trailing link, spring link, upper link) in all versions per S6 page [F]; lightweight version for under 90 kW 38 kg, 49 kg performance version [F]. Earlier in my research an aftermarket listing mentioned a "rear beam" variant, so check your target market | |
| Ride frequency target | front 1.25 Hz, rear 1.45 Hz | [E] |
| Wheel rate front / rear | 21.5 / 18.8 N/mm (`kw = ms_corner·(2πf)²`: 348 kg → 21.5, 227 kg → 18.8) | [D] |
| Motion ratio front / rear | 0.93 / 0.75 | [E] |
| Spring rate front / rear (at the spring) | 24.9 / 33.4 N/mm. Cross-check: OEM GTI front spring 184 lb/in = 32.2 N/mm [F S16]; aftermarket sport kit 28.5 / 38 N/mm [F, snippet] | [D], [E] |
| Anti-roll bar wheel rate front / rear | 9 / 2 N/mm. Real factory bars: Mk7 GTI rear 20.2 mm; aftermarket Eibach 28 mm front, 25 mm rear [F, snippet] | [E] |
| Roll stiffness front / rear | 36.2 / 22.2 kN·m/rad (springs: `kw·t²/2` = 25.5 / 21.6; bars 10.7 / 0.6); total 58.4 kN·m/rad = 1019 N·m/deg; front fraction 62 % (above weight fraction → understeer) | [D] |
| Roll-axis height at front / rear | 0.09 / 0.12 m (static RC) | [E] |
| Roll gradient | `ms·h·g = 1134 × 9.81 × 0.44 = 4895 N·m/g`; gradient `4895/(58.4e3 − 4895)·57.3` = 5.3 deg/g | [D] |
| Damper (wheel level), low-speed slope `c1`, knee `vk = 0.10 m/s`, high-speed `c2` | rebound 3.5 kN·s/m / 1.8; compression 1.4 / 0.6 (front, MR 0.93). `ζ_reb,low` 0.55, `ζ_comp,low` 0.22; force at 0.52 m/s: 1.1 kN rebound, 0.39 kN compression | [E] |
| Bump stop | gap 45 mm front, 40 mm rear; rate 30 N/mm progressive over last 20 mm | [E] |
| Travel | bump 90 mm / rebound 80 mm front; bump 85 / rebound 85 mm rear | [E] |
| Camber | front −0.7° static, −0.035 deg/mm bump; rear −1.3° static, −0.03 deg/mm | [E] |
| Toe | front 0 (total ±0.1°), rear +0.1° each; bump steer < 0.01 deg/mm | [E] |
| Caster / KPI / mech. trail / scrub | 5.5° / 12° / 22 mm / +5 mm | [E] |
| Steering | ratio 14.5:1, 2.7 turns, lock about ±34° inner / ±28° outer, turning circle 10.9 m wall-to-wall, EPS | circle [F S7], rest [E] |
| Body frequencies (computed) | bounce front 1.25 Hz / rear 1.45 Hz; roll 1.4 Hz (`sqrt((58.4e3 − 4895)/(0.8·555 + 1134·0.44²))/(2π)`); wheel hop front 12.3 Hz | [D] |
| Drag, area | CdA 0.65 m² (Cd 0.30, A 2.2 m²) | [E] |

### 5.2 Car B: light RWD roadster, 1050 kg (Mazda MX-5 ND 1.5)

| Parameter | Value | Tag |
|---|---|---|
| Total mass (kerb + 75 kg driver) | 1050 kg | [F] S5; Car and Driver curb weight 2324 lb = 1054 kg [F, S12 and its listing] |
| Wheelbase | 2.310 m | [F] S5 |
| Track front / rear | 1.495 / 1.505 m | [F] S5 |
| Weight split | 50 / 50 (a = b = 1.155 m); Mazda claim, not re-verified | [F-claim] |
| Axle loads | 5150 N each axle (2575 N per wheel) | [D] |
| CG height | 0.47 m | [E] (NHTSA 1986 Toyota MR2, 1090 kg, 0.485 m [F S3]; a modern low roadster should be slightly lower) |
| Inertia Ixx, Iyy, Izz | 400, 1400, 1450 kg·m² | [E]. NHTSA-scaled Saturn SL numbers give 426 / 1452 / 1568; reduced about 8 % because Mazda cut yaw inertia by moving mass inboard [F, press claim in search] |
| Unsprung mass per corner | front 31 kg, rear 30 kg | [E] |
| Tire (stock) | 205/50R16 91W, `R0 = 0.3057 m` (also 205/45R17 on other trims, and 205/50ZR16 semi-slick option) | [F] tire sizes (S5/Wikipedia/Mazda USA); radius [D] |
| Tire model | S1 set with `FNOMIN = 4826 N`; `LMUX = LMUY = 1.15` (summer), 1.30 (semi-slick) | [E] |
| Front suspension | double wishbone | [F] (search: lightweight double-wishbone front, multi-link rear) |
| Rear suspension | multilink | [F] |
| Spring rate front / rear (OE) | **27 / 14 N/mm** (154 / 80 lb/in) | [F] S4 |
| Motion ratio front / rear | 0.85 / 0.95 | [E] |
| Wheel rate front / rear | 19.5 / 12.6 N/mm | [D] |
| Ride frequency | front `sqrt(19500/231.5)/(2π)` = **1.46 Hz**; rear 12.6 N/mm: `sqrt(12600/232.5)/(2π)` = **1.17 Hz** | [D]. The rear looks low for a flat ride; the rear motion ratio may be nearer 1.1, treat as a calibration point |
| Anti-roll bar front / rear | **23 mm bar, measured 16 N/mm; 11 mm bar, measured 3 N/mm** (Eibach replacements: front 27 mm tubular 47 to 55 N/mm, rear 11 mm solid 12 to 14 N/mm; PRO-KIT springs 33 / 18 N/mm) | [F] S4 |
| Roll stiffness front / rear | springs 21.8 / 14.3 kN·m/rad + bars 17.9 / 3.4 = 39.7 / 17.7; total 57.4 kN·m/rad = 1002 N·m/deg; front fraction 69 % | [D]. That is strongly understeering for a car with a neutral reputation. Either the rear bar "rate" in S4 is measured differently, or the rear spring MR is larger; calibrate the rear until the skidpad balance and the understeer gradient (section 6) are right |
| Roll gradient | `ms = 928 kg`, `h = 0.47 − 0.09 = 0.38`: `928·9.81·0.38 = 3459 N·m/g`, then 3459/(57.4e3 − 3459)·57.3 = **3.7 deg/g** | [D] |
| Damper (wheel level, MR-corrected) | rebound 2.7 / 1.2 kN·s/m, compression 1.1 / 0.45 (`vk = 0.1`) | [E] |
| Travel / bump stops | front bump 75 mm, rebound 70; rear bump 80, rebound 75; stops 20 mm | [E] |
| Camber | front −1.0° static, −0.04 deg/mm bump; rear −1.5° static, −0.03 deg/mm | [E] |
| Toe | front 0, rear +0.15° each | [E] |
| Steering | ratio 15.5:1, 2.7 turns, ±31° average lock, turning circle 10.4 m wall-to-wall, DP-EPAS | [F] S5, [D] |
| Brakes | vented 258 mm front / solid 255 mm rear (1.5 L); 280 / 280 mm for 2.0 L | [F] S5 |
| Body frequencies | bounce 1.46 / 1.17 Hz; roll `sqrt((57.4e3 − 3459)/(0.8·400 + 928·0.38²))/(2π)` ≈ 1.6 Hz | [D] |
| Drag, area | CdA 0.65 m² (Cd 0.35, A 1.85 m²) | [E] |

Check that the S3 inertia identity holds: the NHTSA static stability factor `SSF = T/(2h)` for the 1998 Civic is printed as 1.431 and `1.471/(2·0.513) = 1.434`, so the CG heights in S3 are consistent [D]. 1998 NHTSA values used: Saturn SL 1127 kg with driver, CG 1.044 m from the front axle and 0.534 m high, pitch/roll/yaw 1975/421/2125 kg·m²; Tercel 1053 kg, CG 0.953 m, 0.502 m, 2174/511/2227; Corolla FX hatch CG 0.944 m, 0.543 m [F, S3, text columns read by hand, alignment slightly uncertain].

---

## 6. Validation targets

| Test | Car A (hatch, 205/55R16) | Car B (ND) | Source |
|---|---|---|---|
| Skidpad (300 ft pad, peak steady g) | 0.82 to 0.88 g with all-season or summer road tires | **0.90 g** (magazine test) | B: [F] S12; A: [E] |
| 70-0 mph braking | about 165 to 175 ft | **158 ft** | B: [F] S12; A: [E] |
| 100-0 km/h | 37 to 41 m | **38.0 m** (from 158 ft: 48.2 m, mean decel 10.16 m/s² = 1.04 g; ABS) | B: [D]; A: [E] |
| Peak brake decel (dry, ABS) | 1.00 to 1.05 g | 1.04 g | [D] |
| 0-100 km/h | 8 to 9 s (1.4 TSI) | 8.3 s 0-62 mph for 1.5 (7.3 s for 2.0) | B: [F] S5; A: [E] |
| Understeer gradient (steady state at 0.3 g) | 2 to 3 deg/g | 0.5 to 1.5 deg/g (near neutral) | [M] typical road cars 1 to 4 deg/g |
| Tire-only understeer check, S1 tire at nominal load on Car A | `Wf/Cαf − Wr/Cαr = 7652/(2·52.7k) − 5100/(2·40.4k)` = 0.0726 − 0.0631 = **0.0095 rad/g = 0.54 deg/g**; the rest of 2 to 3 deg/g must come from roll-stiffness distribution, camber and compliance steer | | [D] using `Fz0 = 4000 N` [E] |
| Characteristic speed | `V_ch = sqrt(L/K)` = 87 km/h for K = 2.5 deg/g (Car A) | | [D] |
| Yaw-rate gain at 100 km/h | `r/δ = V/(L + K·V²)` = 27.78/(2.637 + 3.43) = 4.6 1/s per rad of road wheel (K = 2.5 deg/g) | | [D] |
| Yaw rate response | −3 dB near 1 to 2 Hz at 100 km/h, phase lag 45° around 1 Hz; lateral-acceleration lag 0.1 to 0.2 s after the steering input | | [M] |
| Roll gradient | 4 to 6 deg/g | 3 to 4.5 deg/g | [M] range; model values 5.3 and 3.7 [D] |
| Body bounce / pitch | 1.0 to 1.5 Hz | 1.2 to 1.6 Hz | [M] |
| Wheel hop | 10 to 15 Hz (model 12.3 Hz) | same | [M], [D] |
| Rolling resistance (coast-down) | `f` 0.010 at 100 km/h | 0.010 | [D] from S1; [F] S15 0.008 to 0.010 |
| Slalom (30.5 m cones) | 60 to 64 mph | 66 to 70 mph | [E]; I found no measured slalom. Spacing from one forum thread saying magazines use 100 ft, so weak |
| Lateral g in a constant-radius test per magazine pad | the sim should reach within ±0.03 g of the table once spring/bar/tire sets are matched | | |
| Turning circle | 10.9 m | 10.4 m | [F] S7, S5 |

Procedure: (1) set the car mass, split, CG, inertia; (2) drive the 300 ft skidpad at increasing speed and compare `ay,max` and the steering angle versus `ay` curve (slope below 0.3 g gives K); (3) brake from 100 km/h with ABS-like slip control and compare distance; (4) run a 0.5 deg/s ramp-steer for the understeer gradient and a step steer for yaw response; (5) drop one wheel onto 40 mm kerb and a 25 mm bump to check hop damping (should settle in 2 to 3 cycles); (6) park on a 12 % slope with the handbrake and confirm no creep over 60 s.

---

## 7. What I could not find

- A full published `.tir` set for a real **205/55R16** road tire and for any **semi-slick**. The S1 set is the one complete, citable MF 6.2 set; the semi-slick numbers are scaling estimates.
- Printed values of `FNOMIN`, `NOMPRES`, `R0`, `VERTICAL_STIFFNESS`, `PTX*`, `PTY*` for S1 (MathWorks keeps them in the tire file `vdynPassCar.mat`).
- Measured tire vertical stiffness and damping for a car tire (only motorcycle values and a percentage trend from an abstract).
- Real tire thermal parameters (capacities, h values) and a measured grip-versus-temperature curve; only the model structure.
- Hydroplaning: the exact Gallaway FHWA-RD-75-11 equation; the film-depth fit used here comes from a search summary.
- Kinematics (roll centers, camber gain, anti-dive, bump steer) and damper dyno curves for the Golf VII and MX-5 ND; no K&C data is published. Golf VII factory spring and bar rates are also missing (only GTI front 184 lb/in).
- MX-5 ND CG height and inertias (Mazda does not publish; weight split 50:50 is a Mazda claim that I did not open the source for).
- Measured slalom speeds, Golf test results (Car and Driver, Yahoo mirrors were blocked).
- Power steering torque maps (EPS boost curves are proprietary).
# Car powertrain, brakes, aero, sound: research notes

Cars used: **Car A** = naturally aspirated 2.0 L road engine, Mazda3 SKYACTIV-G 2.0 (114 kW). **Car B** = Mazda MX-5 ND 1.5 (light RWD), with the ND 2.0 and Toyota GT86 as comparators/track variants. (Honda Civic 1.8 R18 listed as a cross-check for Car A.)

Legend: **[F]** found in a fetched or searched source (URL given). **[T]** textbook/standard relation, from memory, not re-fetched this session (book named; verify before relying on constants). **[E]** estimate: mine, not found anywhere.

Honest headline: **no source gave a full torque-vs-rpm table** for any of these engines (manufacturers publish only images; dyno graphs are images). The curves below are [E] built through [F] anchor points. Search tools returned thin text and several sites (fastestlaps, GRM, SAE, Southampton, MIT) blocked fetch.

---
## 1. ENGINE

### 1.1 Rated data [F]
| Engine | Disp | Bore x stroke | CR | Peak power | Peak torque | Source |
|---|---|---|---|---|---|---|
| Car A Mazda3 2.0 | 1998 cc | 83.5 x 91.2 mm | 13.0 | 114 kW @ 6000 | 200 Nm @ 4000 | https://owners-manual.mazda.com/gen/en/mazda3/mazda3_8hc8ee19b/contents/10020101.html (bore/stroke: https://www.roadster.blog/2015/11/mx-5-roadster-nd-technical-specification.html) |
| Car B MX-5 ND 1.5 | 1496 cc | 74.5 x 85.8 mm | 13.0 | 96 kW (131 PS) @ 7000 | 150 Nm @ 4800 | same roadster.blog page; https://www.auto-motor-und-sport.de/test/mazda-mx-5-15-gegen-20-vergleichstest/technische-daten/ |
| MX-5 ND 2.0 (2019+) | 1998 cc | 83.5 x 91.2 | 13.0 | 135 kW @ 7000, redline 7500 | 205 Nm @ 4000 | https://en.wikipedia.org/wiki/Mazda_MX-5_(ND) |
| MX-5 ND 2.0 (2015-18) | 1998 cc | same | 13.0 | 118 kW @ 6000 | 200 Nm @ 4600 | AMS page above |
| Toyota GT86 FA20 | 1998 cc | 86 x 86 | 12.5 | 147 kW @ 7000 (152-153 kW from 2017) | 205 Nm @ 6400 (212 from 2017) | https://en.wikipedia.org/wiki/Toyota_86 ; https://www.carexpert.com.au/toyota/86/2017/powertrain-and-performance |
| Honda Civic 1.8 R18 (cross-check) | 1798 cc | n/a | n/a | 104 kW @ 6500 | 173-174 Nm @ 4300 | https://zeperfs.com/en/fiche7912-honda-civic-1-8-i-vtec.htm (via search snippet) |

Redline MX-5 1.5: 7500 rpm (JDM), https://www.roadster.blog/2015/03/mx-5-skyactiv-transmission.html.
Derived: torque at rated power point T = P/omega. Car A 6000 rpm: 181 Nm. Car B 7000 rpm: 131 Nm. GT86 7000: 200 Nm. Peak BMEP = 4 pi T / Vd: Car A 12.6 bar, Car B 12.6 bar, GT86 12.9 bar.

Dyno anchor [F] (rear-wheel, ND 2.0, DSPORT Dynojet 424xLC2): 135.5 whp @ 6100, 134.2 lb-ft (182 Nm) @ 3700; "slight dip" in torque 3800-4400 rpm; crank rating 155 hp / 148 lb-ft, so wheel/crank ratio about 87% (includes dyno variance). https://dsportmag.com/?p=15978. Other dyno figures (about 128-140 whp) from forum summaries, dyno types differ (search result, no URL fetched).

### 1.2 Full-load torque curves (Nm) [E], anchored on [F] peaks
| rpm | Car A 2.0 | Car B 1.5 | MX-5 2.0 (ND2) |
|---|---|---|---|
| 1000 | 120 | 98 | 130 |
| 1500 | 140 | 112 | 150 |
| 2000 | 165 | 122 | 165 |
| 2500 | 180 | 130 | 178 |
| 3000 | 190 | 137 | 190 |
| 3500 | 197 | 142 | 199 |
| 4000 | **200** [F] | 146 | **205** [F] |
| 4500 | 199 | 149 | 203 (small dip 4000-4500 per dyno) |
| 5000 | 195 | **150 at 4800** [F] | 200 |
| 5500 | 188 | 148 | 196 |
| 6000 | **181** (from 114 kW [F]) | 143 | 192 |
| 6500 | 165 (cut ~6500) | 137 | 188 |
| 7000 | n/a | **131** (from 96 kW [F]) | **184** (from 135 kW [F]) |
| 7500 | n/a | 118 (limiter) | 170 |
Validate by recomputing power = T*2*pi*N/60 and checking the rated-power points.

### 1.3 Part-throttle torque model [T] (Heywood ch. 5-6, 13; Hendricks mean-value model, SAE 860 series)
- Throttle flow (isentropic orifice): `mdot_th = Cd*A_th * p0/sqrt(R*T0) * psi(pr)`, pr = p_man/p0. `psi = sqrt( 2*g/(g-1) * (pr^(2/g) - pr^((g+1)/g)) )` for pr > 0.528 (g = 1.4), choked `psi = sqrt(g)*(2/(g+1))^((g+1)/(2(g-1)))` = 0.484 below.
- Manifold filling: `dp_man/dt = (R*T_man/V_man) * (mdot_th - mdot_cyl)`; V_man about 3-6 L for a 1.5-2.0 L engine [E].
- Cylinder flow (speed-density): `mdot_cyl = eta_v(N,p_man) * p_man * Vd * N / (120 * R * T_man)`. eta_v about 0.80-0.95, peak mid-rpm, VVT-dependent [E].
- Torque via Willans line: `T = (Vd/(4 pi)) * ( eta_i_slope * (p_man/p0 scaled by eta_v) * e0 - FMEP - PMEP )`, simplest form: `T(thr,N) = T_wot_gross(N) * p_man/p_amb - T_fric(N) - T_pump`, with `T_pump = Vd/(4 pi) * (p_amb - p_man)` (pumping loss) applied at part load. Spark retard multiplies by `cos`-like efficiency (about 1 - 0.0005*deg^2) [E].
- Fuel mass flow: `mdot_f = mdot_air/AFR`, AFR 14.7 (lambda 1); enrich at WOT only if the ECU does so (SKYACTIV runs near stoich, high CR) [E].

### 1.4 Friction MEP vs rpm
- Structure [F]: `FMEP = A + B*pmax + C*Sf + D*Sf^2`, Sf = omega*S/2, FMEP = PMEP + RMEP + AMEP, eta_m = BMEP/IMEP = 1 - FMEP/IMEP. https://x-engineer.org/mechanical-efficiency-friction-mean-effective-pressure-fmep/ (example coefficients there: A=0.3 bar, B=0.006, C=0.05, D=85e-5 with pmax 12 bar, S=82 mm).
- Original Chen-Flynn constants and Heywood's simple fit: I could **not** verify; MIT thesis https://dspace.mit.edu/bitstream/1721.1/80657/2/52940875-MIT.pdf (SI friction model with oil-viscosity scaling) returned HTTP 429. From memory [T, unverified]: Chen-Flynn `A=0.4 bar, B=0.005, C=0.09 bar/(m/s), D=0.0009 bar/(m/s)^2` with mean piston speed Up; Heywood fit for 4-cyl SI at WOT `FMEP[bar] = 0.97 + 0.15*(N/1000) + 0.05*(N/1000)^2`. Use as starting point and tune so that torque at redline matches the rated power.
- Mean piston speed [F]: `Up = 2*S*N/60` https://en.wikipedia.org/wiki/Mean_piston_speed ; Car B at 7000 rpm: 20.0 m/s; Car A at 6000: 18.2 m/s; typical road SI about 16 m/s, sporty 20-25 m/s.
- Torque from FMEP: `T_fric = FMEP * Vd / (4 pi)` (Pa, m3). With Heywood fit, Car B: 2000 rpm 1.47 bar = 17.5 Nm; 4000 rpm 2.0 bar = 24 Nm; 7000 rpm 4.5 bar = 54 Nm [E].
- Cold oil: scale rubbing term with viscosity, `FMEP_rub *= (mu_oil(T)/mu_oil(90C))^0.3` [E]; cold start FMEP can be 1.5-2x warm.

### 1.5 Engine braking [E, structure T]
Closed-throttle: `T_brake = (FMEP(N) + PMEP) * Vd/(4 pi)`, PMEP = p_amb - p_man_closed (p_man about 0.25-0.4 bar abs at idle to 0.15-0.2 bar at high rpm, so PMEP 0.6-0.85 bar). Car B at 3000 rpm: about (1.87 + 0.75) bar = 31 Nm; at 6000: about 55 Nm. Fuel cut on overrun (no fuel torque), injectors resume about 1200-1500 rpm [E]. Not published by Mazda.

### 1.6 Rotating inertia [E]
Crank + flywheel + clutch cover + pistons effective: about 0.12-0.18 kg m2 (1.5-2.0 L, single-mass or light DMF); about 0.20+ with DMF primary side. Check: `dN/dt = (T_engine - T_load)/J`; at J=0.15, 100 Nm excess gives 667 rad/s2 = 6366 rpm/s. Free-rev 1000-7000 in about 1 s with no load is plausible.

### 1.7 Idle, limiter, stall, starter [E unless marked]
- Idle target 650-800 rpm warm (Mazda about 700), 1000-1200 cold. PI on throttle bypass + spark advance (spark trims the fast torque reserve, +/- 5 Nm). Gains: Kp about 0.05 Nm/rpm, Ki about 0.1 Nm/(rpm s).
- Limiter: fuel cut at redline [F: 7500 for ND] with hysteresis 100-200 rpm; spark-retard soft-cut optional. Overrun above limiter possible only from the wheels.
- Stall: when engine speed < about 400-500 rpm and torque cannot recover (clutch load exceeds idle torque reserve about 20-30 Nm). Model: engine runs if N > N_stall (about 350) else combustion stops; restart needs starter.
- Starter: about 1.0-1.4 kW, pinion:ring ratio about 10-15, delivers cranking speed 150-300 rpm warm, 100-150 cold; peak flywheel torque 100-180 Nm brief, must exceed compression drag: about (FMEP_cold 4-6 bar) * Vd/4pi = 30-60 Nm average plus compression pulses (4-cyl: pulsating +/-50%). Battery 12 V sag to about 9 V.
- Fuel: Car B EPA-ish mixed 6.0 L/100 km [F] https://zeperfs.com/en/fiche5734-mazda-mx-5-iv-1-5.htm . BSFC `= 3600/(eta_b * LHV)` g/kWh; LHV gasoline 43 MJ/kg. Peak eta_b about 0.34-0.38 for 13:1 SKYACTIV, so best BSFC about 225-250 g/kWh around 3000-4500 rpm at 70-90% load; WOT near redline 280-320; idle/low load > 400 [E]. Fuel mass = P_brake * BSFC.
- Turbo lag [T, not applicable to these NA cars]: first-order boost: `dp_boost/dt = (p_target(N,thr, exhaust energy) - p_boost)/tau`, tau about 0.2-0.6 s rising as exhaust flow falls; below spool threshold rpm (about 1800-2500) p_target about 1.0-1.1 bar; torque = T_NA * (p_boost/p_amb) with intercooler eta 0.7-0.8. Wastegate caps p_target.

### 1.8 Thermal [E structure, T]
- Lumped: `C_eng * dTc/dt = Q_cool - UA_rad(v, fan)*(Tc - T_amb)*thermostat_open - Q_other`. C_eng (block, head, coolant, about 5-6 L coolant + 40 kg aluminium) about 25-35 kJ/K.
- Heat to coolant about 25-33% of fuel power; at WOT roughly equals brake power (about 90-100 kW for Car B at 7000). Oil heat: about 5-8% of fuel power.
- Thermostat starts open about 82-88 C, full open about 95-100 C [E]. UA_rad about 1.0-1.8 kW/K at 100 km/h plus fan; ND road radiator about 1.3 kW/K [E]. Radiator UA scales about v^0.5-0.7 plus fan floor.
- Overheating: knock retard begins about 105 C coolant; oil breakdown/limp-home above 115-120 C; head gasket/warp damage above about 130 C sustained [E]. Warn light about 110 C.
- Holed radiator: coolant leak flow `Q = Cd*A_hole*sqrt(2*dp/rho)`, dp (cap 1.1-1.4 bar) falls as level drops; UA_rad scales with remaining coolant fraction; once pump sucks air (level below about 40%) heat transfer collapses and temperature runs away within about 1-3 minutes under load [E].
- Oil loss: oil pressure `P_oil = k*N * (level_fraction factor)`; hot idle about 1.0-1.5 bar, 3000 rpm about 3-4 bar, 6000 about 4-5 bar [E]. Below about 0.5 bar at speed, bearing wear accumulates at rate proportional to (load*speed); seizure after about 10-60 s at wide-open throttle with oil starvation [E]. Low level uncovers pickup in hard cornering (surge) for sump engines.
- Valve train over-rev: float when valve-spring natural frequency margin is gone, about 1.10-1.20 x redline (Car B about 8300-9000 rpm) [E]; damage mode: piston-valve contact (interference) if float or if timing belt/chain event; 1 s above about 9000 rpm, kill engine with probability growing with excess `(N/N_float - 1)`. Rev limiter protection absent on downshifts: money shift below.

---
## 2. CLUTCH AND GEARBOX

### 2.1 Gear ratios and final drives [F]
MX-5 ND 6MT (same gearbox for 1.5 and 2.0), https://www.roadster.blog/2015/03/mx-5-skyactiv-transmission.html and https://www.auto-motor-und-sport.de/test/mazda-mx-5-15-gegen-20-vergleichstest/technische-daten/ :
| Gear | 1 | 2 | 3 | 4 | 5 | 6 | R |
|---|---|---|---|---|---|---|---|
| Ratio | 5.087 | 2.991 | 2.035 | 1.594 | 1.286 | 1.000 | 4.696 |
Final drive 2.866 (manual; LSD on JDM Special/Leather, 2.0 UK, Club); 6AT: ratios 3.538/2.060/1.404/1.000/0.713/0.582, final 4.100 (JDM) or 3.454 (USA). Tyres 195/50 R16 (1.5), 205/45 R17 (2.0) [F AMS].
Toyota GT86: final drive 4.10, 4.30 from 2017 [F Wikipedia]; Torsen LSD standard; TRD Griffon 4.8:1 final with mechanical LSD. **GT86 individual gear ratios: not found** (memory says about 3.63/2.19/1.54/1.21/1.00/0.77, unverified).
**Mazda3 2.0 gear ratios: not found.**
Rolling radius MX-5 195/50R16: unloaded 0.301 m, use about 0.297 m loaded [E]. Check: 6th at 7000 rpm gives about 273 km/h theoretical; at 100 km/h in 6th, about 2560 rpm.
Wheel speed from rpm: `v = N*2*pi*r/(60*i_gear*i_final)`.

### 2.2 Clutch torque capacity, slip, heat [T]
- `T_c = mu * n * F_clamp * r_eff`, n = 2 friction faces for a single disc; `r_eff = (Ro+Ri)/2` uniform wear, or `(2/3)(Ro^3-Ri^3)/(Ro^2-Ri^2)` uniform pressure (about 3% higher). Source for form: https://x-engineer.org/?p=1796 (search result).
- Typical road clutch: OD 215-240 mm, ID 140-150, mu 0.25-0.35 hot, clamp 4-6 kN; capacity 1.3-1.6 x peak engine torque (Car B about 200-240 Nm; Car A about 270-320 Nm) [E]. Example: Ro 105, Ri 70 mm -> r_eff 87.5 mm, mu 0.3, F 4.5 kN -> 236 Nm.
- State machine: locked if |T_transmitted needed| <= T_c; else slipping with `T = sign(dw)*T_c(pedal)`; pedal -> clamp via diaphragm spring curve (engaged force rises over about 10-15 mm of pedal, bite point about 30-60% travel).
- Heat: `Q = integral T_c*|w_slip| dt`; launch energy about `0.5*J_eq*(w_e^2)` minus: a 3000 rpm clutch drop of Car B 1st gear to 20 m/s can dump 60-120 kJ. Thermal mass pressure plate + flywheel about 9-12 kg steel x 480 J/kgK = about 5 kJ/K; temp rise = Q/5 kJ/K. Friction material fade above about 300 C (mu x0.7), burn above 400 C [E].

### 2.3 Shift times, synchros, missed shift [T/E]
- Synchro: cone torque `T_s = mu_s * F_s * r_cone / sin(alpha)`, synchronise time `t = J_eq * dw / T_s`; typical 0.1-0.25 s; manual shift handling about 0.3-0.6 s throttle-off in total for experienced driver, 0.15-0.25 s racing technique [E]. Torque interruption equals shift time.
- Automatic torque-converter 6AT: shift 0.2-0.4 s; DCT: 0.06-0.2 s with torque fill [E, no source retrieved].
- Missed shift / money shift: with clutch engaged, engine is slaved to wheels: `N_new = N_old * i_new/i_old` (including final drive cancels). Example 5th-to-2nd at 6000 rpm: 6000*2.991/1.286 = **13,950 rpm** [F ratios]. Real result: clutch or tyres slip (T_c limits), valve float/rod failure above about 1.15-1.2 x redline; apply: if N_new > N_float, engine damage accumulates, plus huge deceleration shock (engine inertia sync torque `J*dw/dt`).
- Grind when shifting without clutch: synchro torque cannot match; make shift fail if rev mismatch > threshold and synchro torque exceeded.

### 2.4 Driveline compliance, shunt, efficiency [E except where marked]
- Two-/three-mass model: engine+flywheel J_e, clutch (damper spring k 5-15 Nm/deg, with stages), gearbox + prop J, driveshafts k_ds, wheels. Wheel-referred torsional stiffness of RWD half-shafts + prop about 1.5-4 kNm/rad per axle, i.e. at engine in 1st gear divide by `(i1*i_f)^2` = 212 times. Total driveline lash (gearbox 0.5-1 deg, propshaft UJ + diff 0.2-0.5 deg, driveshaft splines 0.3 deg) about 1-3 deg at wheels, i.e. 200-600 deg at engine in 1st [E]; shunt = deadband crossing: `T_shaft = k*(theta - sign*lash/2)` outside deadband, damping 0.05-0.2 x critical; shuffle frequency 3-8 Hz in low gears.
- Efficiency: manual gearbox 97-99% (direct 6th at 1:1 about 99%), hypoid final 93-97% (higher at load), total 90-93% in gear [E]. Measured chassis dyno [F]: 87% (ND 2.0, includes tyre and roller) https://dsportmag.com/?p=15978.

---
## 3. DIFFERENTIALS

Definitions: `Tin` input; `Td` locking torque (bias torque). Result [F: https://en.wikipedia.org/wiki/Limited-slip_differential]:
- `T_slow = Tin/2 + Td/2`, `T_fast = Tin/2 - Td/2`; Td = 0 for an open diff (50:50, so torque capped by the weaker wheel: `Tin <= 2*T_low_wheel_grip`).
- TBR = T_high/T_low = `(Tin + Td)/(Tin - Td)`; inverse: `Td/Tin = (TBR - 1)/(TBR + 1)` (also appears in an LSD patent snippet, https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11254207 ). TBR 2 -> 33% lock, 3 -> 50%, 5 -> 67%.

| Type | Td model | Typical numbers |
|---|---|---|
| Open | Td = 0 | |
| Clutch pack (Salisbury, 1/1.5/2-way) [T] | `Td = Tpre + n_f * mu * r_m * F_ax`, `F_ax = (Tin/(2 r_pin)) / tan(beta)` per drive/coast ramp; beta ramp angle from the plane perpendicular to the axis; locked if Td >= Tin | preload 20-60 Nm road, 60-150 Nm race [E]; ramps 45/45 (2-way), 30-45 drive/60-80 coast (1.5-way); vertical 80-85 deg one-way [F Wikipedia]; mu 0.10-0.14 in oil [E]; 2 to 8 friction faces |
| Torsen (TBR gear type) [T] | `Td = Tin*(TBR-1)/(TBR+1)` only while both wheels carry torque; `T_high <= TBR * T_low`; no preload, zero lock if one wheel has no load, speed-independent | T-1 about 3-5.5, T-2/type B about 1.5-3 [E]; GT86 uses Torsen-type, ND Special/Club uses GKN torque-sensing "Super LSD" [F roadster.blog] |
| Viscous [T/F] | `Td = c_v * (w1 - w2)` (about linear for small slip), "hump" when silicone expands | softer, speed-sensitive; fails with overheat; aged about 60,000 mi acts nearly open [F Wikipedia]; c_v 1-10 Nm per rad/s [E] |

Integration tip: compute Td, clamp `|Td| <= Tin` unless open-slipping; apply sign by `w1 - w2`; add small viscous term for numerical stability. Gadola/Lenzo/Chindamo 2021 "Revisiting the mechanical limited-slip differential" is the derivation reference (open access at shura.shu.ac.uk/30090, fetch blocked).

---
## 4. BRAKES

### 4.1 Hardware [F]
| Car | Front disc | Rear disc | Source |
|---|---|---|---|
| MX-5 ND 1.5 | 258 mm vented | 255 mm solid | roadster.blog tech spec |
| MX-5 ND 2.0 | 280 vented | 280 solid | same; Brembo on Spirit Racing 12R |
| GT86 | 294 / 290 vented; Perf Pack 326/316; TRD 355 two-piece / 345 | | Wikipedia Toyota 86 |
Piston areas, pad sizes, disc mass: **not found**. Estimates: ND front floating single-piston caliper, 57 mm piston (A about 2.55e-3 m2), pad mid-radius about 0.100 m, disc mass 5-6 kg front, 3 kg rear [E]. Max axle load [F]: 610/605 kg (1.5), car weight 1050 kg with driver.

### 4.2 Formulas [T]
- Wheel brake torque `T_b = 2 * mu_pad * p * A_p * n_p * r_eff` (two pads, caliper floating: clamp = p*A_p). Example: p = 60 bar, A_p 2.55e-3, mu 0.4, r_eff 0.10 -> 1.22 kNm; at 0.30 m tyre -> 4.1 kN per wheel [E].
- Pedal to pressure: `p = (F_pedal * i_pedal * G_boost + F_assist_offset) / A_mc`; i_pedal 3.5-4.5, boost gain 3-6, master cyl bore 22.2 mm (A = 3.87e-4 m2). 200 N -> about 80 bar. Booster saturates at runout: assist max about `dp_vac * A_diaphragm` (0.8 bar x 0.033 m2 = 2.6 kN); beyond that gain = 1 (pedal force rises 1:1) [E]. Vacuum falls with engine on; no vacuum gives about 1/4-1/5 effect.
- Pad mu vs temperature [F-ish]: NAO pads rise 0.4 -> 0.6 between 100-180 C then fall by 350 C; organic resin degrades 200-600 C; semi-metallic more fade-resistant but harsher (search summary of https://pmc.ncbi.nlm.nih.gov/articles/PMC8509441 and the SAE 740415 fade paper, "load, speed and temperature fade", https://saemobilus.sae.org/content/740415 paywalled). Model [E]: road pad mu(T) = 0.35 at 20 C, 0.42 at 150-300 C, 0.36 at 400 C, 0.25 at 500 C, 0.15 at 600+; track pad mu 0.30 cold, 0.45 at 400-600 C, falling at 750+. Pressure/speed sensitivity: mu falls 5-10% going from 0.5 to 1.2 MPa, 3-5% from low to high speed.
- Disc thermal: `m*c*dT/dt = eta_disc*P_brake_axle_share - h(v)*A*(T - T_amb) - eps*sigma*A*(T^4 - Ta^4)`. c_iron 450-500 J/kgK (rises with T). Energy 100-0 km/h, 1125 kg: 434 kJ; 70% front -> 152 kJ/disc: with 5.5 kg disc c=470 -> +59 K per stop (no cooling), 10 stops +590 K [E arithmetic]. Partition: disc takes about 90-95%, pad rest.
- Cooling h(v): not reliably found. Example forced convection at 16 m/s, 0.175 m rotor gave h about 35 W/m2K (arXiv 2303.06568, flagged by search as inconsistent). Use `h = h0 + k*v^0.7`, h0 about 15 W/m2K (rotating), 40-100 W/m2K at 30-50 m/s for vented discs, effective area (faces+vanes) about 0.1-0.15 m2 front [E]. Ventilated channel adds 11% (slow) to 45% (fast) of cooling [Wits thesis, https://wiredspace.wits.ac.za/bitstreams/70742a90-f8e2-4ee4-8962-490d528b9ce2/download]. Radiation matters above 500 C.
- Fade: pad fade from mu(T) above; fluid fade: DOT3 dry 205 C / wet 140 C boil, DOT4 230/155, DOT5.1 260/180 (FMVSS 116 minima, from memory [T], verify). Caliper fluid temperature about `Tfluid = Tpad_back*0.3-0.5`. On boil: add compressible vapour volume; pedal travel increases, `p` falls; model as hydraulic compliance growth.
- Front/rear bias: ideal front fraction at decel `a = mu*g`: `phi_f = (b + mu*h)/L` (b CG to rear axle, L wheelbase). ND 50/50, h about 0.46 m [E], L 2.31: 70% front at 1 g, 60% at 0.5 g; fixed bias about 62-68% front with rear proportioning valve (knee about 30-40 bar, slope 0.3-0.5) [E].
- Handbrake: lever + cable to rear caliper/parking pads; about 25-35% of rear service torque; 400 N gives about 0.25-0.35 g [E].

### 4.3 ABS, TC, ESC [mix]
- Slip `lambda = (v - w*R)/v`. Peak tyre mu on asphalt at lambda 8-15% (dry), 15-20% (wet/snow loose). ABS target band 10-20% [F: patents, e.g. https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/4826257]: reduce about 20 ms, hold 60-70 ms, then re-apply [F patent 4826257]. Cycle rate in modern systems about 5-15 Hz per wheel [E]; reference speed from wheel speeds with decay. Decel threshold method: release when `w_dot < -(1.0-1.5)g/R` and slip > about 15%.
- TC [E]: per driven wheel slip > 10-15% over reference or `dw` high -> request engine torque reduction (spark retard/fuel cut) first, then brake the spinning wheel (acts like LSD).
- ESC [E, structure T; Bosch ESP]: `r_target = v*delta / (L + K_us*v^2)` (limited by `mu*g/v`); error `e = r_meas - r_target`; activation when |e| > about 3-5 deg/s or sideslip beta > about 3-5 deg; oversteer -> brake outside front; understeer -> brake inside rear + torque cut. Brake pressure PI on e; pulse during ABS.

---
## 5. AERODYNAMICS

### 5.1 Coefficients
- Cd: GT86/BRZ **0.27** [F https://en.wikipedia.org/wiki/List_of_automobile_drag_coefficients , Toyota 86 page]; Mazda3 sedan 0.26-0.29, hatch 0.31 [F same list]; 1989 MX-5 NA 0.38 [F]; Honda S2000 0.33 [F]. **ND MX-5 Cd and frontal area not found** (blank on ultimatespecs; Mazda doesn't publish). Frontal area formula from a database: `A = H*W*0.84` (search snippet) -> ND 1.225*1.735*0.84 = 1.79 m2 [F-derived]. Estimate used: Cd 0.36, A 1.72 m2, CdA 0.62 m2 [E]. Check [E]: top speed with 96 kW * 0.88 = 84 kW at wheels, rolling resistance Crr 0.011, solving `A_r*v + 0.5*rho*CdA*v^3 = 84 kW` gives about 212 km/h vs claimed 204, measured 209 (zeperfs aggregate of 17 magazines [F]) - consistent.
- Lift [E, typical open sports car / coupe; no ND data found]: Cl_f +0.05 to +0.15, Cl_r +0.10 to +0.20 (convertibles with roof up or RF lower). Lift/yaw relation reference: SAE 2010-01-1025. Sports prototype tunnel DOE with yaw, ride-height: SAE 2006-01-3621.
- Track version [E]: splitter + wing + diffuser: Cd 0.40-0.45, Cl_f -0.15..-0.25, Cl_r -0.25..-0.40 (ClA total about -0.9 m2). Downforce `F = 0.5*rho*v^2*ClA`: at 200 km/h (55.6 m/s) with -0.9 m2 ClA -> 1.7 kN; at 120 km/h about 0.6 kN. Balance: CoP at 40-45% front.
- Drag `F_d = 0.5*rho*Cd*A*v_rel^2`, rho 1.225 kg/m3 at 15 C, sea level; `rho = p/(R*T)`.
- Rolling resistance `F_r = Crr*m*g*(1 + v^2/(? ))`, simple `Crr = 0.009-0.013` (road 195/50R16), tyre-speed term `+ 1e-6 * v^2` per ... [E].

### 5.2 Yaw, side force [E, structure T Hucho "Aerodynamics of Road Vehicles"]
- `Cd(psi) = Cd0 * (1 + 0.0008*psi_deg^2)` (about +8% at 10 deg), `Cs = k_s*psi` with k_s 0.03-0.04 per deg up to about 15 deg (side force `Fy = q*A*Cs`), yaw moment about aero centre: centre of pressure ahead of CG by about 0.1-0.2 L for notchback/roadsters (yaw-destabilising); lift also rises with yaw (about +30% at 10 deg). Use relative wind: `psi = atan(v_cross/(v + v_wind_head))`.

### 5.3 Slipstream [partly F]
- Romberg, Chianese, Lajoie, SAE 710213 (1971), https://saemobilus.sae.org/content/710213 : two-body tandem tests; per secondary review: lead model benefits to about 1.5 car lengths, trailing model max benefit about 1 car length, benefit persists to about 4 lengths; Hucho/Ewald show platoon benefit even beyond gaps of 50% length.
- Model [E] for the trailing car: `Cd_follow/Cd = 1 - 0.35*exp(-g/(2L))`, g = gap, L = car length 3.9 m -> 0.25 L: -31%; 1 L: -21%; 2 L: -13%; 4 L: -5%. Lead car `-3%` inside 1.5 L. Follower also loses front lift (more rear lift relief) and radiator mass flow falls 10-20% close behind [E].
- Ride height sensitivity [E]: front Cl shifts about -0.02..-0.05 per 10 mm lower (with splitter, stronger and non-linear stall below about 20 mm); Cd +1-2% per 10 mm raised; pitch (nose dive under braking) raises front downforce but moves CoP forward.

### 5.4 Coastdown (for validation)
`m_eff*dv/dt = -(A + B*v + C*v^2)`, `C = 0.5*rho*CdA`; time: `t = m_eff/sqrt(A*C) * [atan(v1*sqrt(C/A)) - atan(v2*sqrt(C/A))]` (B = 0). Car B [E]: m_eff 1160 kg (1125 kg + rotating 3%), A = 120 N, C = 0.37 -> 100 -> 20 km/h in about 120 s, 100 -> 50 about 40 s. EPA publishes target coefficients A,B,C per vehicle in its Test Car List Data (https://www.epa.gov/node/156159) - **I did not open the CSV, MX-5 coefficients not retrieved**; an EPA-hosted Mazda filing lists road-load hp about 11.7-13.4 for MX-5/CX-5 rows, rows ambiguous (https://www3.epa.gov/otaq/datafiles/FOI_TTKXV02.0FFB_APP_INI_R00.PDF, not opened).

---
## 6. SOUND

- Firing frequency (4-stroke): `f_fire = (N/60) * (n_cyl/2)`. Inline-4: **2nd engine order** (2 firings/rev): 800 rpm 26.7 Hz; 3000 rpm 100 Hz; 6000 rpm 200 Hz; 7000 rpm 233 Hz. Harmonics at orders 2, 4, 6, 8, 10 with decaying amplitude (about 1, 0.5, 0.3, 0.2, 0.1 on load, intake/exhaust dependent); half orders 0.5/1.5 and order 1 from cylinder-to-cylinder imbalance (small). Mechanical noise: valvetrain order 4 (DOHC 16V chain, cam rate 0.5 order), injector tick, timing chain whine.
- Load: amplitude rises with throttle (exhaust pulse pressure); overrun gives burble-free low amplitude, fuel cut crackle absent on stoich ND.
- Intake resonance (Helmholtz) `f = (c/(2 pi)) * sqrt(A_neck/(V*L_eff))`, c = 343 m/s intake; typical intake plenum/duct tune about 100-250 Hz (matches orders 2-4 near 3000-4000 rpm) [E]. Intake runner quarter-wave `f = c/(4 L)`, L 0.3 m -> 286 Hz.
- Exhaust: quarter/half-wave `f_n = n*c_hot/(2L)` open-open, `c_hot = 20.05*sqrt(T_K)` m/s (T 800 K -> 567 m/s). Pipe L 2.5 m: fundamental about 113 Hz (open-open), 227 Hz second. Muffler Helmholtz about 60-150 Hz, drone near 2nd order at 2000-2400 rpm (about 70-80 Hz) [E].
- Tyre squeal: no tyre-specific measurement found. Related [F]: grip-monitoring vibration 500-1000 Hz that increases with slip (patent, https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/7168308 / 6959593); rail curve squeal 250-5000 Hz tied to wheel modes, stick-slip from falling friction with sliding speed (Thompson review, https://eprints.soton.ac.uk/421407/1/P246_Thompson_A_state_of_the_art_review_of_curve_squeal_noise_FINAL.pdf). Synth recipe [E]: tonal squeal appears when combined slip magnitude exceeds about 0.8-1.0 x peak-slip and tyre is at or past peak; fundamental f0 about 700-1200 Hz (dry, hard compound lower, hot rubber lower), plus harmonics at 2 f0, 3 f0 and a band-passed noise (2-6 kHz); amplitude `A = smoothstep((slip - slip_peak)/(0.4*slip_peak))`, f0 drifts up 5-15% with sliding speed `v_slide`; modulate with stick-slip at 20-120 Hz (grain) rate `~ v_slide/(0.5-2 mm)`; add low-frequency rumble 60-200 Hz for locked wheels sliding.

---
## 7. VALIDATION TARGETS

Car B ND MX-5 1.5 (6MT, 975 kg DIN / 1050 kg EU with 75 kg driver):
| Metric | Value | Source |
|---|---|---|
| 0-100 km/h | 8.3 s (AMS test; Mazda claim 8.5 s; RF 8.6 s) | https://en.wikipedia.org/wiki/Mazda_MX-5_(ND) ; AMS via search |
| 80-120 km/h | 4th 7.8 s, 5th 10.2 s (aggregate) | https://fastestlaps.com/models/mazda-mx-5-1-5 (blocked, search summary) |
| 100-0 km/h | 37.5 m (10.3 m/s2) | AMS via search |
| Top speed | 204 km/h claimed, 209 measured in one test | https://zeperfs.com/en/fiche5734-mazda-mx-5-iv-1-5.htm |
| Quarter mile | not found; [E] about 16.2-16.5 s at about 135 km/h (trap) from 0-100 8.3 s | estimate |
| Fuel | 6.0 L/100 km | zeperfs |
| Coastdown | none found; [E] 100->20 km/h about 120 s (section 5.4) | estimate |
| Axle load limit | 610/605 kg | roadster.blog |

MX-5 ND 2.0 (2015-18): 0-100 7.3 s (Wikipedia). Spirit Racing 12R (track): 147 kW, 216 Nm @ 4000, about 1050 kg, 5.4 s 0-100 claimed, 225 km/h, Brembo, LSD [F Wikipedia].
Toyota GT86: 0-100 7.6 s manual (6.0-6.2 s 0-97 estimated), top speed 226 km/h manual [F carexpert].
Car A Mazda3 2.0: no instrumented numbers retrieved ([E] 0-100 about 8.5-9.0 s, 100-0 about 38-40 m).

---
## NOT FOUND (so you know)
1. Any measured torque table in Nm per 500 rpm for the engines (only peaks and one dyno peak/dip description).
2. Heywood/Chen-Flynn coefficients (could not verify; MIT thesis rate-limited).
3. ND Cd, frontal area, lift/yaw coefficients; EPA A/B/C coastdown coefficients for the MX-5; any published coastdown time.
4. Gear ratios for GT86 and Mazda3 manuals; clutch size/capacity, caliper piston areas, pad size, disc mass, driveline stiffness and backlash values, shift-time measurements.
5. Real brake h(v) cooling curve, pad mu(T) tables for specific pads, tyre squeal measurements, ABS cycle frequency in Hz, slipstream percentages for real cars (only Romberg's qualitative range).
6. Quarter-mile and Mazda3 performance numbers.
Next-best primary sources to pull manually: Heywood ch. 13 (friction), Gillespie ch. 2-3 and 9 (resistance, brakes), Hucho "Aerodynamics of Road Vehicles", SAE 710213, SAE 740415, Gadola/Lenzo/Chindamo 2021, EPA Test Car List CSV, Mazda Technical Review no. 32 (2015) PDF (https://www.mazda.com/contentassets/c8bdee142bcb4b3b8da1a0f9b4a46785/files/2015_no021.pdf, Japanese, scanned text not extractable by my fetcher).
# Car crash structure and damage: measured numbers and formulas

Legend: **[found]** = read in the cited source this session. **[derived]** = my arithmetic from found numbers. **[estimate]** = not found; engineering judgement or memory, treat as a starting value to tune. Several PDFs (NHTSA NCAP plots, SAE papers, RCAR/IIHS pages) gave no text or 404; gaps are listed in section 9.

## 1. Frontal, offset, side, rear, rollover

### 1.1 Whole-car crush: the CRASH3 / WinSMASH model (usable directly as a force-crush law)

Force per unit width of damage, crush C (m), damaged width L:

- F/L = A + B*C   (N/m)
- Energy E = L*( A*C + B*C^2/2 + A^2/(2B) )   (the last term G = A^2/2B is energy absorbed before any residual crush shows)
- From a barrier test (speed V, mass m): V = b0 + b1*C, then A = m*b0*b1/L and B = m*b1^2/L. [found, J. Neades, "From Test Collisions to Stiffness Coefficients", https://jneades.com/wp-content/uploads/2016/12/Test-Collisions-to-Stiffness-Coefficients.pdf ; origin: NHTSA CRASH3 User's Guide, cited in https://www.arxiv.org/pdf/1408.4614v2]
- Worked example, NHTSA test of a Volvo 850: m 1442 kg, 56.3 km/h, mean residual crush 46.0 cm, width 1.67 m, b0 = 8 km/h (assumed), b1 = 29.15 /s. [found, same Neades paper] My SI result: A = 56 kN/m, B = 734 kN/m^2. At C = 0.46 m that gives 394 kN/m = **660 kN** over the full width, and the energy formula returns 176 kJ = the 56.3 km/h kinetic energy (checked). [derived]
- Fleet averages of 3,000+ NHTSA tests, 1973-2014 (printed as A in kg/cm and B in kg/cm^2; units look inconsistent, so use only the ratios and trends): A avg 83.8, B avg 12.2; model-year trend 1973-84 A 56.7, B 7.0, rising to 2005-14 A 103.2, B 16.1 (modern cars are stiffer). By type: sedan A 75.7, B 11.1; pickup A 86.4, B 11.7; van A 94.2, B 13.5. [found, Held 2017, https://www.jsheld.com/uploads/Vehicle-Frontal-Crush-Stiffness-Coefficients-Trends.pdf] Use the Volvo SI values above if you need absolute SI.
- Damage-onset speed (the b0 intercept): WinSMASH assumes **12 km/h frontal, 16 km/h rear** for NCAP/FMVSS 301 derived stiffnesses (no permanent crush below this into a rigid barrier). [found, Johnson 2011 VT thesis, https://vtechworks.lib.vt.edu/bitstream/handle/10919/76999/etd-05092011-204328_Johnson_NS_T_2011.pdf] The Neades example used 8 km/h (5 mph). Field crush measurement error is +/-3 in (7.6 cm), 95%. [found, same thesis]
- NHTSA moving deformable barrier face (1361 kg), damage-onset speed into a rigid wall: 15.2 mph with bottoming-out corrected, 9.45 mph uncorrected, 4.95 mph (Struble 2001); fitted d1 about 7.5 N/cm-class slope [found, same thesis, Tables 7 and 10].

### 1.2 Measured full-frontal results (56 km/h rigid wall, NCAP)

| Vehicle | Mass | Impact speed | Max static crush | Peak wall force | Source |
|---|---|---|---|---|---|
| 2024 Ford Mustang | 1778 kg target test weight | 56.33 km/h | 539 mm (point C4) | not in text | NHTSA M20240205, https://nrd-static.nhtsa.dot.gov/reports/vehdb/v10000/v14400/v14497R001.pdf [found] |
| 2012 Toyota Camry (test + FE model, NCAP 8545, 35 mph) | ~1500 kg class | 56 km/h | 650 mm max (dynamic, from force-displacement) | **~900 kN** | NCAC/FHWA summary https://www.ccsa.gmu.edu/wp-content/uploads/2016/06/2012-toyota-camry-tech-summary-v5.pdf [found] |
| 2024 Hyundai Santa Fe / other 2024 tests | | 56 km/h | 441 mm, 499 mm | | NHTSA reports (via search snippet) [found] |
| Volvo 850 (1994) | 1442 kg | 56.3 km/h | 460 mm mean over 6 points (419-495) | ~660 kN [derived] | Neades [found] |

Pulse numbers [derived]: v = 15.6 m/s, so average decel = v^2/(2*s_dyn). With s_dyn 0.6-0.65 m that is 190-205 m/s^2 = **19-21 g average**; a roughly triangular/stiffening pulse peaks near 1.5-2x the average, so **30-40 g peak, ~80-100 ms long** [estimate; the NHTSA pulse plots are images and I could not read them]. The Camry 900 kN / 1500 kg = 61 g of wall force is peak force on the whole car; rear-seat crossmember sees less because the engine and cabin are rigid.

Equal energy at other speeds (energy ~ V^2, crush ~ roughly proportional to V once above onset; V = b0 + b1*C): using the Volvo line V(km/h) = 8 + 1.05*C(cm):

| Speed | Mean crush (Volvo line, [derived]) |
|---|---|
| 15 km/h | 7 cm |
| 30 km/h | 21 cm |
| 50 km/h | 40 cm |
| 56 km/h | 46 cm (measured) |
| 64 km/h | 53 cm (extrapolated; real cars bottom out earlier) |

### 1.3 Test configurations (for scenarios and for judging your outcome)

| Test | Speed | Geometry | Source |
|---|---|---|---|
| NCAP full frontal | 56 km/h | rigid wall, full width | NHTSA reports above [found] |
| FMVSS 301 front | up to 48 km/h | fixed barrier, 0-30 deg | https://www.law.cornell.edu/cfr/text/49/571.301 [found] |
| FMVSS 301 rear | 80 +/-1 km/h | 70% overlap, MDB about 1368 kg, face 50 mm lower | same [found]; mass via NHTSA 2003 rule https://www.govinfo.gov/content/pkg/FR-2003-12-01/html/03-29805.htm [found] |
| FMVSS 301 side | 53 +/-1 km/h | FMVSS 214 MDB, crab 27 deg, 63 deg approach | 571.301 and https://www.law.cornell.edu/cfr/text/49/571.214 [found] |
| FMVSS 214 pole | up to 32 km/h | 254 mm diameter pole, 75/285 deg | 571.214 [found] |
| Euro NCAP ODB (retired 2020) | 64 km/h | 40% overlap deformable honeycomb | https://cdn.euroncap.com/media/85407/euro-ncap-protocol-crash-protection-frontal-impact-v09.pdf [found via search summary] |
| Euro NCAP MPDB (current) | 50 km/h each | 50% overlap moving deformable barrier | Euro NCAP news [found via search] |
| IIHS small overlap | about 64 km/h | 25% overlap, rigid barrier | IIHS protocol (numbers from search summary; intrusion cutoffs not found) |
| RCAR low speed | 15 km/h | front: 40% overlap rigid barrier, 10 deg; rear: 1400 kg barrier, 40% overlap, 10 deg; separate 10 and 5 km/h bumper test | https://www.rcar.org/_files/ugd/7822f6_a38c18d35a12434da33dd39bfc1ce560.pdf [found] |

Load paths and what carries what: the NHTSA load-cell-wall work says **the rails are the dominant structural members during the crush phase** and a 8x16 cell wall (125 mm cells) is needed to separate them from lesser paths (https://www.nhtsa.gov/sites/nhtsa.dot.gov/files/18esv-000393.pdf, via search summary [found]). The percentage split between upper (shotgun/A-pillar), lower (rail) and subframe paths was **not found**; a common textbook split of about 50-60% lower rail, 20-30% upper, 10-20% subframe/engine is [estimate].

### 1.4 Rails and crash cans: axial crush

Thin-wall square tube, mean crush force (Wierzbicki-Abramowicz super-folding element): **Pm ~ 13.06 * sigma0 * t^(5/3) * c^(1/3)** (c = side, t = wall, sigma0 = flow stress, ~ (yield+UTS)/2); fold half-wavelength **H ~ 0.98 * (c^2 * t)^(1/3)**; crush efficiency ~ 0.7-0.75 of tube length before bottoming. [estimate: coefficients from memory; the TU Delft review at https://repository.tudelft.nl/file/File_fecfd38e-ec6a-4314-ad6b-593c7874f2d3 prints the Abramowicz expression with a 0.99(c^2 t)^(1/3)-type fold term and reports it **over-predicts square tubes**, so expect measured Pm 10-40% below this]

Measured square-tube mean loads (Delft review, dataset from literature) [found]:

| Material | side c (mm) | wall t (mm) | Pm (kN) |
|---|---|---|---|
| Mild steel | 40 | 1.2 | 15.6 |
| Mild steel | 40 | 1.4 | 25.5 |
| Mild steel | 40 | 1.51 | 36.5 |
| Mild steel A513 | 50 | 1.49 | 44-51 |
| AISI 304 | 50 | 1.15 | 18-21 |
| Brass | 35 | 1.5 | 18 |

Quick scaling [derived]: for c = 50 mm, t = 1.5 mm, H ~ 15 mm (fold pitch 30 mm), about 4 folds in a 120 mm crash can stroke. A production steel crash can (c ~ 60-80 mm, t 1.5-2 mm, 100-150 mm long) therefore carries roughly 40-90 kN mean each [estimate from the table scaled by t^(5/3) c^(1/3)]; two cans at ~60 kN x 0.1 m = 12 kJ, which equals the kinetic energy of a 1.4 t car at 15 km/h (12.2 kJ). That matches RCAR's 15 km/h design target. The PMC paper (https://pmc.ncbi.nlm.nih.gov/articles/PMC7728082/) quotes steel crash boxes at 80-120 kN per kg of box [found, specific crush force], an independent check on the order of magnitude.

Peak vs mean: first-peak force is typically 1.3-2x the mean unless triggered with beads/notches [estimate]; fold-by-fold the force saw-tooths between ~0.7 and ~1.3 of the mean [estimate].

### 1.5 Joints: spot welds, bolts

- Spot weld shear-tension strength, minimum per AWS D8.1M (automotive): **STS = 4 * t^1.5 * (Rm/1000) * (-6.36e-7*Rm^2 + 6.58e-4*Rm + 1.674) kN**, t in mm, Rm = base tensile strength in MPa. [found, Periodica Polytechnica review https://pp.bme.hu/me/article/download/18934/9288 ; I reconstructed the garbled constant 1.674 and it reproduces the paper's 7.03 kN for t = 1 mm, Rm = 1600 MPa]
  - [derived] mild steel Rm 300, t 0.8: 1.6 kN; t 1.0: 2.2 kN (this is the **minimum** standard; real good welds run higher). Same paper's ISO-style form STS ~ 2.6*t*dw*Rm/1000 kN with dw = 5*sqrt(t) mm gives 3.9 kN for t = 1, Rm = 300 (their example for Rm 1600: AWS 7.0, ISO-form 20 kN; the three formulas differ by up to 300%).
  - Reported measurement: 1.0 mm DP780 to boron: 11.07 kN tensile-shear, 3.71 kN cross-tension (SAE 2010-01-0445 via search snippet [found]). Cross-tension is ~1/3 of shear: **a weld resists peeling far less than shearing**, which is why folded flanges unzip.
  - Nugget rule dw ~ 5*sqrt(t) mm [estimate/common practice].
- Bolts: ISO 898-1 stress areas M8 36.6, M10 58, M12 84.3 mm^2; class 8.8 UTS 800 MPa, 10.9 UTS 1000 MPa. Tensile break = As*UTS: M10 8.8 = 46 kN, M12 10.9 = 84 kN; shear ~ 0.6 of that. [derived from standard values I know; not fetched this session, so partly estimate] Subframe/engine mount strengths in real cars were **not found**.
- FMVSS 206 door hardware (what a door must carry before it may pop): latch 11,000 N perpendicular, 9,000 N longitudinal; 4,500 N in the secondary position; hinges 11,000 N longitudinal, 9,000 N transverse; latch must hold under 30 g inertia. [found, https://www.law.cornell.edu/cfr/text/49/571.206] Real doors usually exceed these; below them, a door should not burst open.

### 1.6 Side impact and rollover

- Side: struck door must not separate; unstruck doors must stay latched (571.214 above). Typical intrusion speeds and sill/B-pillar forces **not found**. [estimate for tuning: MDB 1368 kg at 53 km/h = 148 kJ; a door+sill+pillar absorbs a large part within 250-350 mm, B-pillar and sill reaching 50-100 kN class loads]
- Roof (FMVSS 216a): platen 762 x 1829 mm, 5 deg forward and 25 deg outboard, moved at <= 13 mm/s, stop at **127 mm**; each side must carry **3.0 x unloaded weight** (cars up to 2722 kg GVWR) before 127 mm, 1.5x above that; head-form load limit 222 N. [found, https://www.law.cornell.edu/cfr/text/49/571.216a]. IIHS old test rated peak SWR within 5 in: good >= 4.0, acceptable 3.25, marginal 2.5 (older US rule 2.5). [found, https://www.iihs.org/ratings/about-our-tests/roof-strength]
  - [derived] 1500 kg car, SWR 3.0: 44 kN (about 4.5 t) per side within 127 mm, i.e. average stiffness ~350 kN/m up to the peak. A rolling car lands on one corner with ~1-2 g of its own weight, so a roof that holds 3 x weight deforms plastically only when the car lands on it with real speed.
- Rollover dolly (FMVSS 208) parameters were **not found**.
- Fuel spill limits used as a leak model (FMVSS 301): 28 g from impact to rest, 142 g in the next 5 minutes, then 28 g per minute for 25 minutes; static rollover held 5 minutes per 90 deg step. [found, 571.301]

## 2. Low-speed knocks (5, 8, 15 km/h)

| Quantity | Value | Source |
|---|---|---|
| Regulatory no-damage bumper test | 4 km/h straight, 2.5 km/h corner (60 deg), bumper height ~45.5 cm | UN R42 summary, https://www.tuvsud.com/en-ae/e-ssentials-newsletter/automotive-essentials/e-ssentials-2-2018/investment-into-new-testing-equipment-for-bumper-testing [found via search; the R42 text itself not read] |
| Damage-onset into a rigid barrier | 12 km/h front, 16 km/h rear (WinSMASH); ~8 km/h in Neades' example | sources in 1.1 [found] |
| Restitution at 2-5 mph delta-V, factory bumpers | 0.2-0.4 | Howard et al. SAE 931842 (abstract only) [found] |
| Impact duration, staged low-speed car-to-car (0.8 to 5.4 m/s closing, foam and piston bumpers) | 98-215 ms, not correlated with speed | SAE 2002-01-0540 text, https://assets.noviams.com/novi-file-uploads/tbtla/Documents/Biomechanics_Defense_Experts_Referenced_Materials/12_sae_2002-01-0540_low_speed_collinear_impact_severity-d0dd0663.pdf [found] |
| RCAR 15 km/h | tests structure and repair cost; separate 10 and 5 km/h bumper test needs tall beams + crash boxes at common height | RCAR protocol [found] |

Energy for a 1400 kg car: 5 km/h 1.35 kJ, 8 km/h 3.5 kJ, 15 km/h 12.2 kJ [derived]. So:
- **5 km/h**: below every damage threshold. Cover flexes and springs back; foam/absorber returns. No residual crush. Scuffs and paint transfer only. (consistent with R42 4 km/h pass)
- **8 km/h**: at the damage-onset speed for many cars: cover cracks at clips/mounting tabs, small permanent set of beam or can; lights fine if the beam takes the load [estimate for what breaks first; threshold speed found].
- **15 km/h**: the RCAR design point. Cans fold 1-3 pitches (a few cm), bumper beam bends, cover cracked or torn, number plate and grille broken; condenser/radiator touched only if the beam deflects ~100+ mm onto it or the cans bottom out [estimate]. Crush from the line in 1.2: 7 cm.
- Pulse in a low-speed hit: use a half-sine, peak ~ pi/2 x average (the SAE 2002-01-0540 authors found a half-triangle assumption, peak = 2 x average, over-predicts peak acceleration vs tests [found]). Average decel for 1400 kg, 8 km/h (2.2 m/s) over 0.1-0.2 s with e = 0.3: dv = 2.9 m/s, avg 1.5-3 g [derived].
- Restitution vs closing speed v (m/s; the paper's variable units appear to be m/s, I inferred this from the shape [estimate]): all-data fit **e = 0.47477 - 0.26139*log10(v) + 0.03382*log10(v)^2 - 0.11639*log10(v)^3**; Antonetti's older exponential fit **e = 0.5992*exp(-0.2508 v + 0.01934 v^2 - 0.001279 v^3)** [found, SAE 2002-01-0540 text above]. Evaluates to e ~ 0.39 at 2 m/s and ~0.24 at 5 m/s [derived]. Foam-core bumpers bounce more than piston absorbers. Above ~15 mph (6.7 m/s) e is ~0.1-0.2 and often ignored [found, search summary of SAE papers]. Monson & Germane (SAE 1999-01-0097): restitution falls as impact speed (crush) rises [found, abstract].
- Material of the cover (PP/TPO, 2.5-3.5 mm) cracking temperature behaviour, hardness and cover tab break loads: **not found**. [estimate: cold (<0 C) covers crack, warm covers just spring back]

## 3. Suspension and wheel damage

Almost nothing measured was reachable (SAE curb-impact papers are paywalled). What was found:

- Wheel impact test, ISO 7141 / SAE J175 (the standard "kerb strike" load on a rim): striker mass **D = 0.6*W + 180 kg** (W = max static wheel load in kg), dropped **230 mm** onto the rim flange with 25 mm flange overlap, striker edge at 13 deg to the wheel; the rim must not fracture or lose air quickly. [found, https://cdn.standards.iteh.ai/samples/13732/f62479ad2d9a4e03bbbb0119e0e09fd9/ISO-7141-1981.pdf ; 13 deg from memory]
  - [derived] 400 kg wheel load: D = 420 kg; E = D*g*0.23 = 0.95 kJ; impact speed sqrt(2*9.81*0.23) = 2.1 m/s. That is the **survivable** rim hit; a 15 km/h kerb strike on a 1400 kg car with a quarter-car mass ~ 40 kg unsprung + share of the body exceeds it, so bent rims/tyre pinch appear around there. [estimate]
- Volvo classifies kerb events into two levels; the second (customer misuse) accepts structural deformation but no separation or breakage. [found, https://vehicledynamicsinternational.com/?p=3074 via search]
- Tyre damage depends on speed, angle and obstacle size; a sidewall bulge means cords are broken; low-profile tyres on big wheels are most vulnerable; damage can appear weeks later. [found, Continental/Tire Rack pages via search] No threshold energy found.
- Wheel loss, ball-joint pull-out, tie-rod and control-arm bending loads: **not found**. For tuning, your own code has ARM_BENDS 22 kN and MOUNT 160 kN; a typical lower control arm yields at about 15-30 kN axial/bending and a ball joint separates at about 20-40 kN [estimate, not sourced]. A static design case often quoted for suspension is 3 g vertical and 1.5-2 g lateral on the wheel load (4 kN x 3 = 12 kN vertical, 6-8 kN lateral) [estimate].
- Misalignment from a bent arm/tie rod: toe change ~ (lateral displacement of tie-rod end)/(track-rod lever, ~0.12-0.15 m) in radians: 5 mm bend gives ~2.3 deg toe (very visible, 20 mm/m) [derived]; camber from a 10 mm shift of the lower joint over a 0.30 m arm-to-top-mount lever ~ 1.9 deg [derived geometry].

## 4. Mechanical knock-on damage

| Item | Found | Source |
|---|---|---|
| Airbag deployment threshold | not regulated by FMVSS; suggested 16-18 mph (25-29 km/h) delta-V; NHTSA "moderate to severe" = equivalent to a fixed barrier at 8-14 mph; deployment decision within 45-50 ms of a frontal crash, inflation under 50 ms; driver bag 28-45 L, passenger ~140 L | https://wiki.ubc.ca/Documentation:FIB_book/Engineering_Design_Considerations_of_Frontal_Airbags_with_a_focus_on_deployment_and_inflation_mechanics [found] |
| Deploy thresholds in real cars | 50%-probability delta-V higher for Toyota than GM/Ford, SUVs/pickups higher than sedans, rising with model year; observed deployments from 3 to 51 mph delta-V; underride needs more | SAE 2019-01-0620, 2014-01-0496 abstracts [found] |
| EDR "event" trigger | delta-V >= 8 km/h within 150 ms (longitudinal, or lateral if recorded), or any non-reversible restraint deploying | https://www.law.cornell.edu/cfr/text/49/563.5 [found] |
| EDR recording | delta-V 0-250 ms at 100 Hz; pretensioner and airbag times recorded; pre-crash speed 5 s at 2 Hz (20 s at 10 Hz from 2031) | https://www.law.cornell.edu/cfr/text/49/563.7 [found] |
| Fuel cut inertia switch | aftermarket switch cuts at 10-12 g; OEM bags often ~7 g; no OEM figure found | https://www.pegasusautoracing.com (via search) [found] |
| Fuel leak limits | 28 g in crash, 142 g/5 min, 28 g/min after | 571.301 [found] |
| NCAP Mustang | both front airbags, knee bags and belt pretensioners fired; side/curtain bags did not; no fuel leak | NHTSA M20240205 [found] |

Not found: coolant loss rates, time to overheat, oil sump cracking loads, steering rack/gearbox/driveshaft failure loads, brake-line cut behaviour, battery, fire probabilities. Modelling formulas [estimate]:
- Radiator leak: Q = Cd*A*sqrt(2*dP/rho), Cd ~ 0.6, dP = system pressure (cap ~1.0-1.5 bar gauge when hot, 0 when cold), rho 1070 kg/m^3. A 3 mm hole at 1 bar: A = 7.1e-6 m^2, v = 13.7 m/s... Q = 0.6*7.1e-6*13.7 = 5.8e-5 m^3/s = **3.5 L/min** when hot; the 6-8 L system is empty in about 2 minutes. Cold engine: dribble only. Overheating follows loss of ~20-30% coolant (1.5-2 L) in a few minutes under load. [estimate; sources only say "a few minutes to a quarter mile"]
- Airbag logic suggestion: fire when integrated delta-V over 20 ms-wide windows exceeds a threshold ~ 20-25 km/h within ~ 30 ms-ish discrimination, pretensioner ~10 ms earlier at a lower threshold (typically fires on ~8 km/h events) [estimate]; time to fire 15-30 ms in a 56 km/h wall crash, bag full at ~50-60 ms [estimate; UBC says deployment decision 45-50 ms, inflation < 50 ms].
- Fire: needs fuel path (line/tank/filler neck rupture) + ignition (hot exhaust/catalyst >300 C, arcing wires, sparks, battery short). FMVSS 301 spill limits are the "allowed" leakage; anything above ~ 30 g/min in a pool near a hot exhaust is a plausible start [estimate].

## 5. Panels, paint, doors, bonnet, roof, glass

- Steel grades: outer panels (doors, bonnet, wings, roof) mild/bake-hardening BH180-BH210 steel, yield ~140-210 MPa; pillars and door rings press-hardened boron steel UTS > 1500 MPa; bumper beams martensitic >= 1500 MPa; hot-formed steel ~ 29% of one body-in-white (pillars, sills, door beams). [found: https://skill-lync.com course page, https://www.ssab.com/en/brands-and-products/docol/applications/structural-body-components, https://ahssinsights.org/tag/advanced-high-strength-steel/ via search]
- Thicknesses: **not found by search**. Typical practice [estimate]: outer panels 0.65-0.8 mm; inner panels 0.7-1.0; rails 1.2-2.0 mm; boron pillars/rails 1.2-2.0 mm; sills 1.0-1.8 mm; floor 0.7-0.8 mm; bumper beam 1.5-2.5 mm.
- Dent depth: AIP Advances/Nature papers relate dent depth to kinetic energy and yield (accuracy limited; overestimates versus FE); most hail energy goes into plastic deformation, rest to rebound and vibration; dent diameter grows as the sheet thins (found via search). No joules thresholds found. Energy balance for your sim [derived]: plastic energy = integral of sigma_y * t * (stretch area); for a spherical dent of depth d and radius a in a sheet, stretch strain eps ~ (d/a)^2/3 * ... use the pressure estimate E ~ pi * sigma_y * t * d^2 (spherical-cap membrane work, [estimate]): pi*200e6*0.0007*(0.003)^2 = 3.96 J for a 3 mm dent in 0.7 mm, 200 MPa sheet.
- Paint: scratch/scuff/crack thresholds **not found**. Your engine already flakes at 8% stretch, tears past 33%; automotive e-coat/primer/base/clear cracks at ~ 5-10% local strain [estimate].
- Doors: latch loads in 1.5; a front-hit door jams because the A-pillar/hinge pillar and sill rotate, closing the gap at the hinge side; it bursts open when the latch or striker fails below 9-11 kN or the B-pillar bends away (side hit) [estimate on mechanism; numbers found in 1.5].
- Bonnet: buckles in two transverse folds when the rails push the front, with the rear edge pivoting up toward the windscreen; if the primary latch fails and the secondary catch is the only restraint, it rises. Loads **not found** [estimate: hinge/latch strengths in the low 1-3 kN range].
- Roof: see 1.6. Glass: windshield laminated PVB; UN R43 uses a 227 g ball test (adhesion), a 2,260 g ball test (penetration) and a headform test, plus fragmentation counts for toughened side glass; test drop heights: ANSI Z26.1 ball drop 9.14 m (227 g laminated), ECE 9 m. [found via NHTSA comparison https://www.nhtsa.gov/document/nhtsas-evaluation-glazing-performance-tests; the R43 PDF text (https://www.mlit.go.jp/jidosha/un/UN_R043.pdf) held the test structure but I did not extract heights/counts]. FMVSS 205 still uses ANSI Z26.1-1996. NCAP requires windscreen retention (Mustang: 100%). Your engine already models glass; nothing new measured.

## 6. Contact

- Restitution: formulas in section 2.
- Metal-on-barrier friction: **not found**. A patent example used 0.15 (a simulation assumption, not a measurement); finite-element barrier studies list vehicle-barrier and tyre-barrier friction as influential parameters. [found, https://rosap.ntl.bts.gov (via search)]. For tuning [estimate]: painted steel on concrete 0.3-0.5 dry; bare/torn steel on concrete 0.5-0.7; tyre on barrier 0.6-0.8; use a rate-dependent value dropping with sliding speed.
- Sparks: no measured scrape-speed threshold found. [estimate] Visible sparks need bare steel (paint worn through) pressed on abrasive stone/concrete at > ~ 10 m/s relative speed; magnesium/steel fragments throw sparks at lower speed.
- Crush-contact stiffness: use the A/B model in 1.1 as the penalty law for car-to-wall contacts, with unloading along a steep line (restitution 0.1-0.4) rather than back along the loading line.

## 7. What makes damage look and feel right (BeamNG versus scripted), ranked

Published facts about BeamNG:
- Nodes are point masses (no rotation), beams are massless spring-dampers: Fs = -k*x - c*xdot (Hooke with damping). Beam types: normal, bounded (speed-dependent rates, dampers and bump stops), anisotropic (tyre sidewalls, ropes), support (compression only), L-beams and torsion bars (angular springs), pressured (tyres, air springs). Triangles on the surface give aero drag, pressure volumes and collision. [found, Gambi et al. ICSE-SEIP, BeamNG GmbH authors, https://beamng.tech/research/ICSE_SEIP%20-%20Alessio%20Gambi,%20BeamNG,%20Sebastiano%20Panichella%20(Research%20paper).pdf]
- One reference car: **714 nodes, 4,479 beams, 976 triangles**; loop runs up to **2 kHz**; a benchmark ran 46.7 million beams/s for one car (513% of real time on an i7 at 3.1 GHz). [found, same paper] Older marketing: ~400 nodes and ~4,000 beams per car at 2,000 steps/s [found, listing via search; may be outdated].
- Beam parameters: beamSpring default 4,300,000 N/m (examples from 40,000 for a suspension spring to 14,001,000 for a steering rack), beamDamp 580, beamDeform (force for permanent set) default 220,000 N, beamStrength (breaks, default unbreakable), deformLimit and deformLimitStress cap how much a beam shortens or hardens, breakGroup breaks sets of beams together (a part detaches). Node default 25 kg (examples 3 and 12.5 kg), friction 1; keep 3-3.5 cm between colliding nodes; stiff beams with light nodes explode (stability needs heavier nodes or softer/damped beams). [found, https://documentation.beamng.com/modding/vehicle/sections/beams/ and .../nodes/]
- Plastic deformation: beams that exceed beamDeform change rest length permanently, so the shape, the collision mesh and the force path all change together. [found, same pages]
- Tyres are node-beam too (flat tyres change trajectory, per-corner), engine and drivetrain are abstract. [found, ICSE paper]

Ranked by how much each adds to believable damage (my judgement from the above; the ranking itself is [estimate]):

1. **One structure drives everything**: the same beams carry load, deform plastically, and move the visible mesh, so damage depends on where force actually went (load path), not on a hit-point script.
2. **Plastic set with a yield force and a limit** (beamDeform + deformLimit): dents stay, rails fold shorter and stiffen, rather than springing back or being a texture swap. Your rails/welds do this per part; a per-beam yield inside panels is the missing level.
3. **Break groups**: parts come off whole when their mounts fail (bumper, door, wheel, hood) at a force, and break as a set.
4. **High update rate (2 kHz) with stiff beams**: crisp crush waves and vibration, no mushy contact; 0.5 ms steps. (Your step needs to resolve fold pitch: a 30 mm fold at 15 m/s crush speed lasts 2 ms, so you need <= 0.25 ms steps in crush zones [derived].)
5. **Enough resolution**: 700-4,500 beams is a car; yours has ~85 bodies with weld joints (each a 6-DOF joint) which is far coarser; panels deform through your DentMesh instead.
6. **Anisotropic/bounded beam types**: tyres, bump stops, dampers, support beams stop parts passing through each other.
7. **Collision triangles from the deforming skin**, so deformed metal collides as deformed (self-collision off by default).
8. **Pressure and aero**: tyre pressure, deflation changes handling; surface triangles give drag.
9. Scripted games swap a damage mesh by hit zone and magnitude: cheap, repeatable, but the same hit always looks the same and cannot make load-path effects (a bent rail pushing the wheel back, the door jamming from a pillar shift).

## 8. Suggested numbers to try in your engine (all [estimate] unless tied to a found value)

| Part | Starting value | Basis |
|---|---|---|
| Whole-car frontal crush law | F = L*(56 kN/m + 734 kN/m^2 * C), L = 1.67 m | Volvo 850 fit [derived] |
| Rail mean crush force (each of two) | 60-120 kN for ~1.5 mm steel, c 60-80 mm | Pm formula/table |
| Crash can | 40-90 kN mean, 100-150 mm stroke, fold pitch 25-35 mm | table above |
| Bumper beam bend | 15-30 kN midspan | [estimate] |
| Spot weld (1 mm mild steel) | 2.2-5 kN shear, ~1 kN peel | AWS D8.1 min / SAE data |
| Door latch/hinge | 11 kN / 9 kN | FMVSS 206 |
| Roof | peak 3 x weight at <= 127 mm | FMVSS 216a |
| Pillar/sill/door beam | hot-formed boron, > 1500 MPa | steel-industry sources |
| Airbag fire | delta-V above ~25 km/h equivalent, 8 km/h logs an event | UBC wiki, 49 CFR 563.5 |
| Bumper damage onset | 8-12 km/h front, 16 km/h rear | WinSMASH |
| Low-speed restitution | 0.4 at 2 m/s, 0.24 at 5 m/s, 0.1-0.2 above | SAE fits |

## 9. What I could not find (gaps)

- Peak deceleration traces and pulse duration in numbers (NCAP plots are images), load-path percentages (rail vs shotgun vs subframe), rail/crash-can forces from the NCAC Yaris/Camry/Accord model reports (the GMU Yaris slides are images; the Camry summary only gives ~900 kN and 650 mm). The 2010 Yaris validation PDF and several SAE/IIHS/RCAR pages gave no usable text.
- CRASH3 category A/B tables by wheelbase class (only fleet averages in odd units).
- Strength of subframe/engine mounts, ball joints, control arms, tie rods, hubs and rims beyond the wheel impact test; kerb-strike forces; tyre pinch thresholds.
- Radiator/coolant loss measurements, oil sump, steering rack, brake-line, battery, fire statistics; OEM inertia-switch g level; airbag firing times in ms from tests.
- Body panel thicknesses and yields per panel from a primary source; dent energy-depth data; paint scratch/crack thresholds.
- Metal-on-barrier friction, spark thresholds, rollover dolly parameters, IIHS intrusion cutoffs, UN R42/R43 full text numbers.
