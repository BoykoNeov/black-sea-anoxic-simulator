# Physics and biogeochemistry

This is a *column* model, not a 3-D circulation model. Its job is to
get the vertical structure, seasonal cycle, redox interface and
scenario responses right for the right reasons, with parameters tied
to observations where possible. Horizontal processes (Rim Current,
eddies, coast-to-interior exchange) are parameterised.

## State and grids

Three columns: basin 0–2,200 m (5 m cells to 300 m, stretching to
100 m in the abyss), NW shelf 0–80 m and Bulgarian coast 0–44 m
(2 m cells). Tracers per
column: temperature, salinity, O2, H2S, NO3, NH4, PO4, dissolved
Mn(II), particulate MnO2, dissolved Fe(II), particulate Fe(III)
oxyhydroxide, DIC, total alkalinity, S0, CH4, silicate and
zooplankton (umol/kg).
Time step 2 days, operator-split: surface forcing → Bosphorus plume
→ Rim exchange → implicit vertical diffusion → convective adjustment
→ biogeochemistry.

## Density, stratification, mixing

- Density: EOS-80 sigma-theta (Millero & Poisson 1981).
- Brunt–Väisälä N2 from the density gradient at interfaces.
- Vertical diffusivity Kz follows microstructure observations
  (Gregg & Yakushev 2005; Zatsepin et al. 2007): order 10^-5 m2/s in
  the Cold Intermediate Layer, 1–4×10^-6 m2/s below it, suppressed
  where N2 is large:

      Kz = (2.5e-6 + 3.9e-5 cil(z)) / (1 + N2/3e-5)   [m2/s]

  plus a large Kz inside the seasonal mixed layer and a small
  Rim-eddy term across the chemocline; `cil(z)` is a tabulated decay
  with depth (`src/grid.rs`). Geothermal heat keeps the bottom ~450 m
  mixed.
- Diffusion is implicit (backward Euler, Thomas algorithm):
  unconditionally stable and conservative.
- Convective adjustment merges unstable layers in one pass (pool
  adjacent violators), which conserves every tracer. With winter
  cooling it forms the Cold Intermediate Layer (core 7.6 °C at ~52 m
  in the modern run; observed 7–8 °C, 50–100 m).

## Surface forcing

- SST seasonal cycle (7 °C winter, 22 °C summer, + warming offset),
  heat/freshwater fluxes distributed over the mixed layer.
- Air–sea O2 exchange: Garcia & Gordon (1992) solubility,
  Wanninkhof (2014) piston velocity with seasonal wind.
- Danube nutrient input to the shelf surface, seasonal with discharge.

## Bosphorus plume

Lower-layer inflow ~310 km3/yr, S≈36 at the shelf edge, T≈14 °C
(Ünlüata et al. 1990; outflow ~590 km3/yr). The plume entrains water
from the Cold Intermediate Layer and above (dilution of at least 5,
larger for a weaker inflow), then settles where its density matches or
sinks to the bed. The deep limb (28% of the volume) fades in over
300–800 m, and its least diluted water goes deepest, so it never puts
dense water above light; it has used up its oxygen on the way
down. The upper limb detrains below 135 m. The basin water is pushed up by the same volume, so
salt and every other tracer are conserved. While the deep basin is much
fresher than the plume, as after the reconnection, all of it sinks.

## Biogeochemistry

- Production: light-attenuated, nutrient-limited (Monod in DIN and
  PO4), temperature-dependent, spring-bloom boosted.
- Export: fixed fraction of production leaves the euphotic zone as
  sinking POC; flux follows a Martin curve F(z)=F50 (z/50)^-0.62,
  with enhanced remineralisation where particles accumulate at the
  pycnocline (106 ± 30 m). That layer takes its carbon from the water
  above 450 m; below it the plain Martin flux applies. Volumetric remineralisation is -dF/dz.
- Redox ladder partitions remineralisation by oxidant availability:
  aerobic respiration (O2:C = 138:106), denitrification, and
  sulfate reduction (2C : 1H2S) only once nitrate is nearly gone. Nutrients regenerate at Redfield
  ratios (C:N:P = 106:16:1).
- Nitrification (NH4 + 2O2 → NO3) and anammox/denitrification in the
  suboxic layer; sulfide oxidation by O2 and by nitrate at the
  interface.
- Sediments: shelf oxygen demand, nutrient efflux, sediment
  denitrification, sulfide release under hypoxia; abyssal
  sulfide, methane and ammonium source, independent of the current
  nutrient load because the deep mud holds centuries of carbon.
- River particles release 0.6 mmol/m2/yr of phosphate in salt water,
  whatever the nutrient load (total river P is ~3 mmol/m2/yr).
- Phosphate scavenging onto the modelled Mn/Fe oxide particles
  (the phosphate dipole at the redoxcline), only above the sulfide
  onset, where the oxides dissolve and return 97% of it.
- The deep bed releases 73% of the phosphorus that settles on it once it
  is sulfidic (measured burial efficiency ~27%). Under oxic water iron
  binds phosphate in the mud; sulfide frees that store over ~3,000 yr.

## Mn/Fe redox shuttle

Dissolved Mn(II) and Fe(II) diffusing up from anoxic water are
oxidised to particulate MnO2 / Fe(III) oxyhydroxide — Mn(II) by O2
and, in the suboxic layer, by nitrate (2NO3 + 5Mn2+ -> N2 + 5MnO2);
Fe(II) by O2, faster and shallower. The oxide particles sink
(550 / 500 m/yr, implicit upwind) back into sulfidic water, where
they oxidise H2S (H2S + MnO2 -> S0 + Mn2+ + 2OH-) and ammonium
(2NH4 + 3MnO2 + 4H+ -> N2 + 3Mn2+), regenerating dissolved metal.
This catalytic cycle (Oguz et al. 2001; Yakushev et al. 2007) is
what keeps O2 and H2S from touching. Fe(II) is capped by FeS
precipitation, deep Mn(II) by MnCO3 precipitation above
9 umol/kg; shelf sediments release Mn/Fe under hypoxia, rivers
supply a surface source. Modern steady state: deep Mn2+ ~9.7
umol/kg, MnO2 peak ~60 nmol/kg at ~162 m (observed ~50 nmol/kg in
the upper redoxcline), deep Fe2+ ~0.4
umol/kg.

## Carbonate system (DIC / alkalinity / pH)

DIC and total alkalinity are prognostic tracers. Production draws
DIC down (alkalinity +1 per NO3 taken up, -1 per NH4);
remineralisation returns DIC, with alkalinity generation from
denitrification (+1 per NO3) and sulfate reduction (+2 per H2S);
nitrification and sulfide/metal oxidation consume alkalinity;
Danube input and sediment CaCO3 dissolution supply it. Air-sea
CO2 exchange uses the Wanninkhof piston velocity and the pCO2
gradient against a scenario atmospheric CO2 (420 ppm default;
timeline 310 ppm in 1950 to 430/600/850 ppm in 2100 by path).
pH/pCO2/aragonite saturation are solved from DIC+TA including
sulfide and ammonium alkalinity (Hiscock & Millero 2006), with
Mehrbach/Dickson-Millero K1/K2, Dickson KB, Millero Kw, Weiss K0.
After 300 modern years: surface pH 8.18 (observed ~8.2), surface
pCO2 ~490 uatm (supersaturated, as observed), deep DIC 4081 /
TA 4510 umol/kg (observed ~4100 / ~4400), deep in-situ pH 7.81
(literature ~7.45 is at 25 C on the seawater scale). Surface pH
in September 2099: Recovery 8.17, Middle 8.07, Fossil 7.96.

## Rim Current / eddies

Parameterised horizontal exchange between shelf and basin columns
(approximately volume-conservative), plus nutrient retention/export:
a weak Rim traps Danube nutrients on the shelf, a strong Rim exports
them offshore and spreads Cold Intermediate Layer water basin-wide.
Eddies also renew oxygen just below the Cold Intermediate Layer
(72 ± 15 m); none is added deeper, which gives the steep oxycline at
80–110 m and leaves room for the suboxic layer.

## Warming response

Winter cooling is what carries most of that oxygen down, so the eddy
renewal follows the cold water formed per winter (`cold_water_formation`):
the mean winter heat deficit of surface water against 8.35 °C, the CIL
limit of Capet et al. (2020), over winters that vary by ±1.3 °C. It is 1
today, 0.48 at +1 °C and 0.05 at +3 °C. 30% of the renewal does not
depend on winter. Warming alone, 60 years:

| Warming | Cold formed | O2 stock, mol/m2 | O2 = 20 at | Chemocline |
|---|---|---|---|---|
| -1 °C | 1.64 | 27.9 | 121 m | 156 m |
| 0 | 1.00 | 26.7 | 116 m | 153 m |
| +1 °C | 0.48 | 25.2 | 110 m | 146 m |
| +2 °C | 0.17 | 23.7 | 104 m | 127 m |
| +3 °C | 0.05 | 22.7 | 101 m | 119 m |
| +4 °C | 0.01 | 22.1 | 99 m | 116 m |

The 30% is a judgement; with 10, 20 and 40% the chemocline at +3 °C is at
98, 110 and 127 m. Against published work:

- Agrees: warmer winters mean less CIL and less oxygen (Capet et al. 2016,
  2020). The oxygen limit rises first and the sulfide onset follows
  decades later, so the suboxic layer widens before it narrows; the
  widening by its upper boundary is observed (Konovalov & Murray 2001).
  The CIL is gone by mid-century on the fossil path; a 5 km model loses it
  after 2040 under RCP8.5 (Ilicak & Tutak, EGU26-2209).
- Too weak: from 1955 to 2015 the stock fell from 27 to 15 mol/m2 and
  O2 penetration from 140 to 90 m (Capet et al. 2016); the timeline gives
  27.7 to 26.8 and no shoaling. CIL cold content fell from 191 to 60 MJ/m2
  (Capet et al. 2020); here from 121 to 19. The model settles from its
  1950 start during the same decades, and has no eutrophication signal in
  the open basin of the size observed.
- Unknown: no published projection of the chemocline was found, so the
  depth on the fossil path (123 m in 2099) has nothing to be tested against.

## Validation anchors (modern, 300-year spin-up)

| Quantity | Model | Observed |
|---|---|---|
| Chemocline depth | 158 m | ~130–170 m interior |
| Suboxic layer | 26 m | ~20–40 m |
| O2 at 150 m | 2 umol/kg | ~0 |
| Bottom H2S | 402 umol/kg | ~350–400 |
| Deep T / S | 9.0 °C / 22.33 | 8.9–9.1 °C / 22–22.5 |
| Anoxic volume | 90% | ~90% |
| CIL core | 7.7 °C at 48 m | 7–8 °C, 50–100 m |
| Shelf bottom O2 (Sep) | 104 umol/kg | hypoxic in bad years, esp. NW shelf |
| Coast bottom O2 (Sep) | 202 umol/kg | rarely hypoxic |
| Surface / deep pH | 8.18 / 7.81 | ~8.2 / 7.6–7.8 |
| Deep DIC / alkalinity | 4081 / 4510 umol/kg | ~4100 / ~4400 |
| Deep Mn2+ | 9.7 umol/kg | ~8–10 |
| MnO2 peak | ~60 nmol/kg at 162 m | ~50 nmol/kg, upper redoxcline |

Scenario sanity (60 years): 1970s eutrophication takes September
shelf-bottom O2 to 3 and the coast to 62; pre-industrial keeps the
shelf at 211; the "warming +3 °C" scenario (with 20% more nutrients and
weaker mixing) suffocates the shelf (4) and lifts the chemocline from 153
to 116 m. Eutrophication lifts it to 132 m.

## Parameter ensembles / uncertainty

`black-sea ensemble` propagates parameter uncertainty through the
model by Latin-hypercube sampling (seeded, reproducible, parallel
across cores). Nine parameters are perturbed on top of the scenario or
timeline forcing at every step:

| parameter | range | distribution | rationale |
|---|---|---|---|
| nutrient load scale | 0.7-1.4 | log-uniform | Danube load budget uncertainty |
| mixing scale | 0.7-1.3 | uniform | winter convection / wind |
| Bosphorus scale | 0.6-1.6 | log-uniform | lower-layer transport estimates |
| Rim Current scale | 0.5-1.8 | log-uniform | eddy exchange strength |
| warming offset | -0.5..+0.5 C | uniform | forcing offset |
| interior Kz scale | 0.35-2.8 | log-uniform | microstructure scatter (factor of a few) |
| production scale | 0.7-1.4 | uniform | pmax / export production |
| Martin b | 0.45-0.85 | uniform | sediment-trap compilations |
| sediment scale | 0.5-2.0 | log-uniform | shelf SOD, abyssal sulfide source |

Outputs: p10/median/p90 of September diagnostics, hypoxic-member
fraction, yearly percentile bands (timeline mode), and Spearman rank
correlations between each parameter and key outputs.

Caveats, plainly: the ranges are judgement-based plausible ranges, not
posteriors fitted to data, and the spread covers parameter uncertainty
only — not structural error (1-D columns, parameterised Rim/eddy
transport) or forcing-scenario uncertainty. Treat bands as "how much
could plausible parameter choices move the answer", not as confidence
intervals.

Reference results (seed 42, September 2099 shelf-bottom O2):
Recovery (48 members) median 156, p10-p90 30-217 umol/kg, 15% hypoxic;
Middle road (64) median 25, 1-129, 66% hypoxic; Fossil & fertiliser
(48) median 1, 0-7, 96% hypoxic. Median chemocline: 165, 152 and 120 m. The futures separate cleanly despite
parameter uncertainty. On the Middle road, chemocline depth follows the
Rim Current (Spearman rho +0.60), then the Martin exponent (-0.40) and
nutrient load (-0.31); shelf O2 follows sediment fluxes (-0.67), mixing
(+0.41), Rim exchange (+0.38) and Kz (+0.36), with nutrient-load uncertainty
weak (-0.22) because the shelf is already near the hypoxia floor.

## History matching (optional constraint)

`black-sea history-match` scores ensemble members against observed
anchors from the shared history (September 1988 and 2025) with an
implausibility I = |model - observed| / sqrt(sigma_obs^2 +
sigma_discrepancy^2) per anchor. The discrepancy term is an explicit
allowance for structural error (1-D columns, parameterised transport,
stylised forcing); without it, history matching would reject
everything for the wrong reasons. Members with worst-anchor I below
the cutoff (default 3) are retained as "not ruled out yet" (NROY);
`--waves 2` resamples inside the retained bounding box and re-scores.
Anchors: chemocline 150 m, bottom H2S 375 umol/kg, anoxic volume 90%,
CIL core 7.5 C, deep T 9.0 C / S 22.3, O2 at 150 m ~0, shelf-bottom O2
~90 (2025) and ~10 umol/kg (1988 eutrophication peak), with sigmas in
`src/history.rs`. This is a constraint, not a posterior: retained
members are plausible, not probable, and the discrepancy choices
matter as much as the observations. The unconstrained ensemble
remains the default everywhere; history matching is opt-in.

## Known limitations

- No 3-D circulation: Rim Current, eddies, coastal upwelling and
  isopycnal ventilation pathways are parameterised, so spatial
  patterns (e.g. NW-shelf vs Bulgarian-coast hypoxia) are schematic.
- Timelines settle for 30 years under 1950 forcing before they start.
  Forcing is stylised from the known shape of Danube loads
  and warming, not a data-assimilated hindcast.
- Production is a bulk rate law; fish are an index. Mn(III),
  thiosulfate and CaCO3 precipitation in surface water are not
  explicit.
- Under constant modern forcing the chemocline is at 153, 158 and 142 m
  after 60, 300 and 1,000 years and the suboxic layer 31, 26 and 20 m
  thick; both then hold near 145 m and 20 m to 5,000 years. O2 at
  60–80 m and H2S at 150–200 m are low, H2S at 1,000 m falls to about
  260 umol/kg, and NO3 near 90 m is a little high (~10 against 8).
- The paleo run ends with a mean PO4 of 6.0 umol/kg (7–8 observed), deep
  NH4 near 105 but only ~50 at 500 m (80 observed), and a chemocline at
  160 m. Its lake-mud phosphate store is an assumption.
- Deep H2S inventory responds on millennial timescales; 150-year
  timeline runs show its direction, not its equilibrium.


## Paleo mode: Holocene reconnection

`black-sea paleo [--catastrophic] [--inflow X]` runs 10,000 BP to
present from a freshwater-lake initial state (deep S ~3.5, oxygenated,
no sulfide). Mediterranean spillover begins ~9.0 ka BP (initial
marine inflow, Soulet et al. 2011), peaks during basin filling
(7.0-5.5 ka), and relaxes to modern exchange; surface salinity lags
(near today's value by ~4.1 ka, Mertens et al. 2012);
productivity bursts in the sapropel era; interior diffusivity
collapses as the halocline establishes. Sulfate reduction scales
with salinity squared — a freshwater lake has almost no sulfate and
cannot go euxinic. The catastrophic variant seals the lake until a
7.6 ka flood pulse (Ryan hypothesis).

Results (gradual): deep salinity 3.5 -> 22.2, chemocline ~105 m at
6 ka and 160 m at the end, bottom H2S passes 300 umol/kg around
6 ka and ends at 431, sapropel burial proxy peaks at ~2.3 near 7.0 ka
against 1.2 at present. The lake mud starts with 12 mol/m2 of iron-bound
phosphate, about a metre of sediment at 15 umol/g (total P measured in
Black Sea mud is ~18), and releases most of it. Sustained anoxia starts
at ~7,650 BP (gradual) or ~7,500 BP (flood), against ~7.5-7.8 ka observed (Arthur & Dean
1998). In the synthetic core Unit II starts at ~7,550 BP, but Unit I
at ~3,350 BP, close to the ~3 ka of real cores. Deep pH ends too
high (~8.5) because deep DIC is still catching up. Forcing shapes are
stylised; treat onset agreement as encouraging, not proof.

Long-run numerics: dt = 30 days with biogeochemistry subcycled at
<=5 days (its nutrient caps are dt-sensitive; implicit diffusion is
not). Present-day paleo equilibrium differs somewhat from the
modern spin-up (deep DIC lower, chemocline deeper) because forcing
ends at pre-industrial nutrient/CO2 levels and the deep inventory
carries millennial memory — that memory is the point of the mode.


## Bulgarian coast column

Third column (Varna/Burgas, 0-44 m) between the Danube shelf and
the basin, with its own nutrient input (Kamchia + municipal
wastewater, ~45% of the Danube-shelf load per area) and weaker
exchange with the basin (Rim strength 0.55, volume ratio 0.05).
Modern September bottom O2 ~201 umol/kg (healthy); under 1970s
eutrophication it falls to the hypoxic limit (~60) while the NW
shelf collapses to ~3. Coast O2 is in diagnostics, GUI, CLI and WASM (diag slot 27,
profile appended in bs_run layout).

## Interannual variability

Opt-in stochastic years (`--variability 1 --seed N`, ensemble
`--variability`): Danube discharge lognormal (sigma 0.35, nutrient
scales as discharge^0.7), winter severity drives mixing (x0.35-2.2)
and a winter temperature offset. Seeded SplitMix64; amplitude 0
(default) is bit-identical to deterministic. `run --variability`
reports hypoxic-September frequency over the last 30 years (modern
forcing, seed 7: NW shelf 2/30, coast 0/30). Ensemble members get
independent weather seeds and report `hypoxic_year_frac`
(Septembers 2070-2099 below 60 umol/kg).

## Mnemiopsis module

Comb-jelly abundance 0-1 (`--mnemiopsis X`; timeline forcing:
invasion 1982, outbreak peak 1990, Beroe control after ~1997,
0.35 thereafter). It eats zooplankton (loss rate 0.35 to 0.85 per
unit at the outbreak). Grazing release raises the export fraction
(+0.22 at outbreak) — less surface recycling, more sinking carbon —
and an anchovy relative index combines Mnemiopsis pressure with
shelf hypoxia. Trophic parameters are deliberately simple and
documented as mushy; the module exists to reproduce the sign and
rough magnitude of the 1980s crash and its biogeochemical feedback,
not to forecast fish stocks. Sep-2099 shelf O2 is 165 / 17 / 1 on
the three paths; the anchovy index is 0.87 / 0.39 / 0.34.
