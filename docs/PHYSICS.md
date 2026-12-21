# Physics and biogeochemistry

This is a *column* model, not a 3-D circulation model. Its job is to
get the vertical structure, seasonal cycle, redox interface and
scenario responses right for the right reasons, with parameters tied
to observations where possible. Horizontal processes (Rim Current,
eddies, coast-to-interior exchange) are parameterised.

## State and grids

Basin column 0–2,200 m (5 m cells to 300 m, stretching to 100 m in
the abyss) and NW-shelf column 0–80 m (2 m cells). Tracers per
column: temperature, salinity, O2, H2S, NO3, NH4, PO4, dissolved
Mn(II), particulate MnO2, dissolved Fe(II), particulate Fe(III)
oxyhydroxide, DIC and total alkalinity (umol/kg).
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

      Kz = (0.8e-6 + 1.3e-5 exp(-z/70)) / (1 + N2/6e-5)   [m2/s]

  plus a large Kz inside the seasonal mixed layer and a small
  Rim-eddy term across the chemocline.
- Diffusion is implicit (backward Euler, Thomas algorithm):
  unconditionally stable and conservative.
- Convective adjustment mixes statically unstable pairs; with winter
  surface cooling this forms the Cold Intermediate Layer
  (core ~7.4 °C at ~68 m in the modern run; observed 7–8 °C, 50–100 m).

## Surface forcing

- SST seasonal cycle (7 °C winter, 22 °C summer, + warming offset),
  heat/freshwater fluxes distributed over the mixed layer.
- Air–sea O2 exchange: Garcia & Gordon (1992) solubility,
  Wanninkhof (2014) piston velocity with seasonal wind.
- Danube nutrient input to the shelf surface, seasonal with discharge.

## Bosphorus plume

Lower-layer inflow ~310 km3/yr, S≈38.5, T≈14.5 °C (Ünlüata et al.
1990; upper outflow ~610 km3/yr, S≈18). The inflow entrains ambient
water descending the slope; the model relaxes interior layers toward
diluted-plume properties (T 9.3 °C, S 23.05, low O2) with a
depth-dependent rate peaking in the deep intrusion and a weaker
upper intrusion, giving deep renewal on a several-century timescale.

## Biogeochemistry

- Production: light-attenuated, nutrient-limited (Monod in DIN and
  PO4), temperature-dependent, spring-bloom boosted.
- Export: fixed fraction of production leaves the euphotic zone as
  sinking POC; flux follows a Martin curve F(z)=F50 (z/50)^-0.62,
  with enhanced remineralisation where particles accumulate at the
  pycnocline. Volumetric remineralisation is -dF/dz.
- Redox ladder partitions remineralisation by oxidant availability:
  aerobic respiration (O2:C = 138:106), denitrification, then
  sulfate reduction (2C : 1H2S). Nutrients regenerate at Redfield
  ratios (C:N:P = 106:16:1).
- Nitrification (NH4 + 2O2 → NO3) and anammox/denitrification in the
  suboxic layer; sulfide oxidation by O2 and by nitrate at the
  interface.
- Sediments: shelf oxygen demand, nutrient efflux, sediment
  denitrification, sulfide release under hypoxia; abyssal
  sulfide/ammonium source scaling with nutrient load.
- Phosphate scavenging onto the modelled Mn/Fe oxide particles
  (the phosphate dipole at the redoxcline).

## Mn/Fe redox shuttle

Dissolved Mn(II) and Fe(II) diffusing up from anoxic water are
oxidised to particulate MnO2 / Fe(III) oxyhydroxide — Mn(II) by O2
and, in the suboxic layer, by nitrate (2NO3 + 5Mn2+ -> N2 + 5MnO2);
Fe(II) by O2, faster and shallower. The oxide particles sink
(150 / 500 m/yr, implicit upwind) back into sulfidic water, where
they oxidise H2S (H2S + MnO2 -> S0 + Mn2+ + 2OH-) and ammonium
(2NH4 + 3MnO2 + 4H+ -> N2 + 3Mn2+), regenerating dissolved metal.
This catalytic cycle (Oguz et al. 2001; Yakushev et al. 2007) is
what keeps O2 and H2S from touching. Fe(II) is capped by FeS
precipitation, deep Mn(II) by MnCO3 precipitation above
9 umol/kg; shelf sediments release Mn/Fe under hypoxia, rivers
supply a surface source. Modern steady state: deep Mn2+ ~9.4
umol/kg, MnO2 peak ~29 nmol/kg at ~132 m (observed ~50 nmol/kg in
the upper redoxcline), deep Fe2+ ~0.08 umol/kg. Elemental sulfur
(S0) fate is implicit.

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
Modern steady state: surface pH 8.19 (observed ~8.2), surface
pCO2 ~490 uatm (supersaturated, as observed), deep DIC 4029 /
TA 4399 umol/kg (observed ~4100 / ~4400), deep in-situ pH ~7.95
(literature ~7.45 is at 25 C on the seawater scale). Surface pH
in 2100: Recovery 8.30, Middle 8.17, Fossil 8.02.

## Rim Current / eddies

Parameterised horizontal exchange between shelf and basin columns
(approximately volume-conservative), plus nutrient retention/export:
a weak Rim traps Danube nutrients on the shelf, a strong Rim exports
them offshore and spreads Cold Intermediate Layer water basin-wide.

## Validation anchors (modern, 300-year spin-up)

| Quantity | Model | Observed |
|---|---|---|
| Chemocline depth | ~132 m | ~130–170 m interior |
| O2 at 150 m | ~0 umol/kg | ~0 |
| Bottom H2S | ~308 umol/kg | ~350–400 |
| Deep T / S | 9.0 °C / 22.38 | 8.9–9.1 °C / 22–22.5 |
| Anoxic volume | ~88% | ~90% |
| CIL core | 7.4 °C at 68 m | 7–8 °C, 50–100 m |
| Shelf bottom O2 (Sep) | ~129 umol/kg | hypoxic in bad years, esp. NW shelf |
| Surface pH | 8.19 | ~8.2 |
| Deep DIC / alkalinity | 4029 / 4399 umol/kg | ~4100 / ~4400 |
| Deep Mn2+ | 9.4 umol/kg | ~6-10 |
| MnO2 peak | 29 nmol/kg at 132 m | ~50 nmol/kg, upper redoxcline |

Scenario sanity: 1970s eutrophication drives September shelf-bottom
O2 to ~0; pre-industrial keeps it >200; warming +3 °C shoals the
chemocline and suffocates the shelf.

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
Recovery (48 members) median 149, p10-p90 23-231 umol/kg, 15% hypoxic;
Middle road (64) median 23, 1-127, 69% hypoxic; Fossil & fertiliser
(48) median 1, 0-8, 96% hypoxic. The futures separate cleanly despite
parameter uncertainty. Chemocline depth is dominated by Kz
(Spearman rho +0.84, Middle road), then Martin b (-0.47); shelf O2 by
sediment fluxes (-0.69), Kz (+0.46), mixing (+0.36) and Rim exchange
(+0.34), with nutrient-load uncertainty surprisingly weak (-0.20) at
2099 because the shelf is already near the hypoxia floor on that path.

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
- Timeline forcing is stylised from the known shape of Danube loads
  and warming, not a data-assimilated hindcast.
- No explicit zooplankton or fish; production is a bulk rate law.
  Mn(III) intermediates, S0/thiosulfate speciation and CaCO3
  precipitation in surface water are not explicit.
- Deep H2S inventory responds on millennial timescales; 150-year
  timeline runs show its direction, not its equilibrium.


## Paleo mode: Holocene reconnection

`black-sea paleo [--catastrophic] [--inflow X]` runs 10,000 BP to
present from a freshwater-lake initial state (deep S ~3.5, oxygenated,
no sulfide). Mediterranean spillover begins ~9.0 ka BP (initial
marine inflow, Soulet et al. 2011), peaks during basin filling
(7.0-5.5 ka), and relaxes to modern exchange; surface salinity lags
(~11 in the late Holocene, the Emiliania huxleyi / Unit I marker);
productivity bursts in the sapropel era; interior diffusivity
collapses as the halocline establishes. Sulfate reduction scales
with salinity squared — a freshwater lake has almost no sulfate and
cannot go euxinic. The catastrophic variant seals the lake until a
7.6 ka flood pulse (Ryan hypothesis).

Results (gradual): deep salinity 3.5 -> 22.7, chemocline shoals to
~92 m in the sapropel era then deepens to ~182 m at present
(pre-industrial-like; modern eutrophication shoals it to 132 m),
bottom H2S builds to ~270 umol/kg, sapropel burial proxy peaks
~1.2 at 7 ka vs ~0.94 present, and sustained anoxia onset is
~7.3 ka BP against the observed ~7.5-7.8 ka (Arthur & Dean 1998).
The catastrophic variant onsets later (~6.8 ka in earlier tuning)
because the flood pulse ventilates before anoxia rebuilds. Forcing
shapes are stylised; treat onset agreement as encouraging, not proof.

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
Modern September bottom O2 ~184 umol/kg (healthy); under 1970s
eutrophication it goes hypoxic (~33) while the NW shelf collapses
to ~2. Coast O2 is in diagnostics, GUI, CLI and WASM (diag slot 27,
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
0.35 thereafter). Grazing release raises the export fraction
(+0.22 at outbreak) — less surface recycling, more sinking carbon —
and an anchovy relative index combines Mnemiopsis pressure with
shelf hypoxia. Trophic parameters are deliberately simple and
documented as mushy; the module exists to reproduce the sign and
rough magnitude of the 1980s crash and its biogeochemical feedback,
not to forecast fish stocks. Timeline compare barely moves
(Sep-2099 shelf O2 169/15/1).
