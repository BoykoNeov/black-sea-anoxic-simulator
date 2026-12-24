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
After 300 modern years: surface pH 8.23 (observed ~8.2), surface
pCO2 ~420 uatm (near balance with the air), deep DIC 4106 /
TA 4531 umol/kg (observed ~4100 / ~4400), deep in-situ pH 7.81
(literature ~7.45 is at 25 C on the seawater scale). Surface pH
in September 2099: Recovery 8.19, Middle 8.10, Fossil 7.98.

## Rim Current / eddies

Parameterised horizontal exchange between shelf and basin columns
(approximately volume-conservative), plus nutrient retention/export:
a weak Rim traps Danube nutrients on the shelf, a strong Rim exports
them offshore and spreads Cold Intermediate Layer water basin-wide.
Eddies also renew oxygen just below the Cold Intermediate Layer
(58 ± 31 m) with water at 290 umol/kg; none is added deeper, which gives
the steep oxycline at 80–110 m and leaves room for the suboxic layer.

## Oxygen use below the mixed layer

Sinking particles take up only 3–13 umol/kg of oxygen a year at 50–120 m,
too little for the oxygen there to react to anything. Dissolved organic
carbon carries the rest: Konovalov et al. (2006) need it to explain the
extra oxygen use in the upper oxycline. The model respires 2.7 mol
C/m2/yr of it at today's river load, below 46 m with an e-folding depth of
33 m. It is poor in nitrogen and phosphorus, so only carbon and oxygen
move, and both are booked at the surface where the matter is made. It
scales with the river load, which triples from 1960 to 1988; open-sea
primary production tripled too (Konovalov & Murray 2001).

## Warming response

Winter cooling is what carries most of the oxygen down, so the eddy
renewal and the winter mixed-layer depth follow the cold water formed per
winter (`cold_water_formation`): the mean winter heat deficit of surface
water against 8.35 °C, the CIL limit of Capet et al. (2020), over winters
that vary by ±1.3 °C. It is 1 today, 0.48 at +1 °C and 0.05 at +3 °C. 8%
of the renewal does not depend on winter. Warming alone, 60 years:

| Warming | Cold formed | O2 stock, mol/m2 | O2 = 20 at | Chemocline |
|---|---|---|---|---|
| -1 °C | 1.64 | 27.4 | 127 m | 158 m |
| 0 | 1.00 | 24.5 | 117 m | 150 m |
| +1 °C | 0.48 | 19.8 | 101 m | 122 m |
| +2 °C | 0.17 | 14.4 | 80 m | 94 m |
| +3 °C | 0.05 | 12.2 | 61 m | 78 m |
| +4 °C | 0.01 | 11.3 | 56 m | 70 m |

(The stock counts oxygen above the depth where O2 = 20 umol/kg, as in
Capet et al. 2016.)

## The oxygen record, 1955–2015

The timeline uses the measured winters: the yearly cold content of the CIL
for 1956–2019 (Capet et al. 2020, data at doi 10.5281/zenodo.3691960,
CC BY 4.0), with 182 MJ/m2 standing for "today", which gives the record the
same mean as the formula. Before 1956 it uses the 1956–1984 mean; after
2019 winters stay as mild as in 2009–2019 or get milder with the path.
Against the 53 yearly means of the Copernicus Marine series for 1955–2021
(doi 10.48670/moi-00213, method of Capet et al. 2016):

| Period | Years with data | Stock, model | Measured | O2 = 20, model | Measured |
|---|---|---|---|---|---|
| 1955–1959 | 5 | 28.8 | 26.9 | 140 m | 138 m |
| 1960–1969 | 9 | 25.7 | 26.3 | 132 m | 133 m |
| 1970–1976 | 6 | 24.9 | 26.2 | 122 m | 134 m |
| 1977–1984 | 8 | 22.8 | 22.8 | 116 m | 113 m |
| 1985–1991 | 7 | 24.9 | 22.6 | 118 m | 107 m |
| 1993–1996 | 4 | 27.1 | 26.5 | 125 m | 125 m |
| 2001–2010 | 4 | 23.5 | 18.6 | 118 m | 98 m |
| 2012–2016 | 5 | 19.3 | 16.7 | 102 m | 88 m |
| 2017–2021 | 5 | 17.1 | 15.8 | 93 m | 89 m |

- From 1955 to 2015 the stock falls from 28.0 to 17.3 mol/m2, by 38% (44%
  measured, 27 to 15; 31% in v0.52 and 3% before). The yearly rms error is
  2.6 mol/m2 and 12 m (3.1 and 15 in v0.52). With the measured winters alone
  the stock falls by 21%, with the nutrient load alone by 10%.
- Check that was not fitted: at a fixed nutrient load the stock goes from
  18 to 30 mol/m2 between the mildest and coldest winters at the 1960s load
  and from 12 to 25 at the 1980s load. Capet et al. (2016, Fig. 7) find
  about 20 to 30 for 1955–1975 and 16 to 26 for 1986–1998, so the mildest
  winters come out somewhat too low.
- Fitted to this record and the composite profile, under the condition that
  the modern redoxcline holds for 1,000 years: dissolved carbon, its depth,
  the renewal rate, its depth and width, and the 8% share. Shares of 4–12%
  fit about equally well, and those runs put the chemocline at +3 °C between
  68 and 82 m. Settings that keep it below 85 m fit clearly worse.
- Still missing: about half of the drop in 2001–2010. Only four years there
  have data, from few ship casts.
- Tested and not used: an open sea that lags the river load by 9 years, as
  its plankton and nitrogen suggest (Mikaelyan et al. 2013). Fitted on all
  years it is further from the record than the model without it (D87).
- Sulfide was not fitted, and its fast rise after 2015 is doubtful. The
  chemocline (H2S > 5 umol/kg) goes from 150 m in 2015 to 142 m in 2018,
  124 m in 2020 and 122 m in 2021. Two things cause this. H2S is almost flat
  at 4–6 umol/kg from 120 to 150 m by then, so a small increase moves the
  reading far: the 10 umol/kg depth only goes from 161 to 158 m in 2018–2020.
  And nitrate, which keeps sulfide down, runs out: its peak falls from 11.9
  umol/kg in 1955 to 6.9 in 2015, 4.0 in 2019 and 3.1 in 2021, so the
  1 umol/kg depth rises from 137 m in 2012 to 106 m in 2019.
  - The loss of nitrate is real: cruises in 2016–2019 found at most 4
    umol/L (Kondratev et al. 2023, Physical Oceanography).
  - The path of the sulfide differs. Cruises find its boundary (3 umol/L) at
    the same density, sigma-t 16.10–16.15, for about 20 years and in 10 of 11
    surveys of 2017–2019. Where it became shallower the density surfaces rose
    with it: 16.2 from 165 m in 1957 to 115 m in 2021 in the western deep
    basin, 15.8 from 143 m in 2010 to 124 m in 2020 in the northeast. In the
    model these surfaces stay in place and sulfide moves through them. A
    similar depth is therefore no confirmation. (These papers were read as
    abstracts and search excerpts; their sites were not reachable.)
  - Tried, not used: letting carbon sink on where O2, NO3 and H2S are all
    absent, instead of reducing sulfate there. The 3 umol/kg depth in 2021
    becomes 127 instead of 114 m, but 84 instead of 81 m in 2099.
- Unknown: no published projection of the chemocline was found, so the
  depths in 2099 (129, 83 and 63 m) have nothing to be tested against.
  A 5 km model also loses the CIL after 2040 under RCP8.5 (Ilicak & Tutak,
  EGU26-2209).

## Validation anchors (modern, 300-year spin-up)

| Quantity | Model | Observed |
|---|---|---|
| Chemocline depth | 149 m | ~130–170 m interior |
| Suboxic layer | 24 m | ~20–40 m |
| O2 at 150 m | 1 umol/kg | ~0 |
| Bottom H2S | 402 umol/kg | ~350–400 |
| Deep T / S | 9.0 °C / 22.33 | 8.9–9.1 °C / 22–22.5 |
| Anoxic volume | 90% | ~90% |
| CIL core | 7.7 °C at 48 m | 7–8 °C, 50–100 m |
| Shelf bottom O2 (Sep) | 98 umol/kg | hypoxic in bad years, esp. NW shelf |
| Coast bottom O2 (Sep) | 200 umol/kg | rarely hypoxic |
| Surface / deep pH | 8.24 / 7.80 | ~8.2 / 7.6–7.8 |
| Deep DIC / alkalinity | 4107 / 4532 umol/kg | ~4100 / ~4400 |
| Deep Mn2+ | 9.7 umol/kg | ~8–10 |
| MnO2 peak | ~56 nmol/kg at 152 m | ~50 nmol/kg, upper redoxcline |

Scenario sanity (60 years): 1970s eutrophication takes September
shelf-bottom O2 to 2 and the coast to 60; pre-industrial keeps the
shelf at 212; the "warming +3 °C" scenario (with 20% more nutrients and
weaker mixing) suffocates the shelf (1) and lifts the chemocline from 150
to 74 m. Eutrophication lifts it to 121 m.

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
Recovery (48 members) median 140, p10-p90 18-207 umol/kg, 17% hypoxic;
Middle road (64) median 7, 0-70, 84% hypoxic; Fossil & fertiliser
(48) median 0, 0-2, 100% hypoxic. Median chemocline: 127, 82 and 64 m. The futures separate cleanly despite
parameter uncertainty. On the Middle road, chemocline depth follows the
Rim Current (Spearman rho +0.80), then the nutrient load (-0.41) and
Bosphorus inflow (-0.37); shelf O2 follows sediment fluxes (-0.58), mixing
(+0.50), Kz (+0.37) and Rim exchange (+0.29), with nutrient-load uncertainty
weak (-0.21) because the shelf is already near the hypoxia floor.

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

- Density surfaces hardly move in the timelines, while in the real sea they
  have risen by tens of metres since the 1950s. sigma-t 16.15 also lies near
  75 m here against 110–170 m observed, so model results cannot be compared
  with measurements given on density.
- No 3-D circulation: Rim Current, eddies, coastal upwelling and
  isopycnal ventilation pathways are parameterised, so spatial
  patterns (e.g. NW-shelf vs Bulgarian-coast hypoxia) are schematic.
- Timelines settle for 100 years under 1950 forcing before they start.
  Winters for 1956–2019 are measured; nutrient loads are stylised from
  the known shape of the Danube record.
- In timeline ensembles the ±0.5 °C warming offset changes surface
  temperature but not the cold water formed, so their spread understates
  the uncertainty from winters.
- Production is a bulk rate law; fish are an index. Mn(III),
  thiosulfate and CaCO3 precipitation in surface water are not
  explicit.
- Under constant modern forcing the chemocline is at 150, 149 and 139 m
  after 60, 300 and 1,000 years and the suboxic layer 27, 24 and 17 m
  thick; both then hold near 144 m and 20 m to 5,000 years. O2 at
  50–70 m and H2S at 150–200 m are low, H2S at 1,000 m falls to about
  260 umol/kg, and NO3 near 90 m is a little high (~10 against 8).
- The paleo run ends with a mean PO4 of 6.0 umol/kg (7–8 observed), deep
  NH4 near 105 but only ~50 at 500 m (80 observed), and a chemocline at
  159 m. Its lake-mud phosphate store is an assumption.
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

Results (gradual): deep salinity 3.5 -> 22.2, chemocline ~99 m at
6 ka and 159 m at the end, bottom H2S passes 300 umol/kg around
6 ka and ends at 431, sapropel burial proxy peaks at ~2.6 near 6.3 ka
against 1.2 at present. The lake mud starts with 12 mol/m2 of iron-bound
phosphate, about a metre of sediment at 15 umol/g (total P measured in
Black Sea mud is ~18), and releases most of it. Sustained anoxia starts
at ~7,750 BP (gradual) or ~7,500 BP (flood), against ~7.5-7.8 ka observed (Arthur & Dean
1998). In the synthetic core Unit II starts at ~7,600 BP, but Unit I
at ~3,400 BP, close to the ~3 ka of real cores. Deep pH ends too
high (~8.2) because deep DIC is still catching up. Forcing shapes are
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
Modern September bottom O2 ~200 umol/kg (healthy); under 1970s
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
not to forecast fish stocks. Sep-2099 shelf O2 is 152 / 6 / 0 on
the three paths; the anchovy index is 0.88 / 0.34 / 0.33.
