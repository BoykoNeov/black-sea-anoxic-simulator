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

      Kz = (5.3e-6 + 4.3e-5 cil(z)) / (1 + N2/6.7e-5)   [m2/s]

  plus a large Kz inside the seasonal mixed layer and a small
  Rim-eddy term across the chemocline; `cil(z)` is a tabulated decay
  with depth (`src/grid.rs`). Geothermal heat keeps the bottom ~450 m
  mixed.
- In the timelines `cil(z)` moves with the density layers: measured from where the
  halocline lay in 1985–1999, the years of the fit (116.7 m, D106).
- Diffusion is implicit (backward Euler, Thomas algorithm):
  unconditionally stable and conservative.
- Convective adjustment merges unstable layers in one pass (pool
  adjacent violators), which conserves every tracer. With winter
  cooling it forms the Cold Intermediate Layer (core 7.9 °C at ~58 m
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
sinks to the bed. The deep limb (33% of the volume) fades in over
300–800 m, and its least diluted water goes deepest, so it never puts
dense water above light; it has used up its oxygen on the way
down. The upper limb detrains below 178 m; in the timelines that
depth moves with the density layers (D106). The basin water is pushed up by the same volume, so
salt and every other tracer are conserved. While the deep basin is much
fresher than the plume, as after the reconnection, all of it sinks.

## Biogeochemistry

- Production: light-attenuated, nutrient-limited (Monod in DIN and
  PO4), temperature-dependent, spring-bloom boosted.
- Rivers and rain bring 30 mmol/m2/yr of nitrogen to the open sea at today's load, with
  one phosphate per 41 nitrogen as in the rivers (D111). The 30 is
  fitted (D108, D109, D111; what falls from the air alone is put near 190, organic nitrogen included).
- Export: fixed fraction of production leaves the euphotic zone as
  sinking POC; flux follows a Martin curve F(z)=F50 (z/50)^-0.62,
  with enhanced remineralisation where particles accumulate at the
  pycnocline (54 ± 30 m). That layer takes its carbon from the water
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
- Phosphate trap: sinking Mn/Fe oxides take up phosphate above the sulfide, at 0.7
  per year where they are plentiful. Where sulfide passes 0.3 umol/kg they
  dissolve and return 82% within some 13 m. The rest reaches the bed, which gives 73%
  of it back to the sulfidic water at all depths (D109).
- The deep bed releases 73% of the phosphorus that settles on it once it
  is sulfidic (measured burial efficiency ~27%). Under oxic water iron
  binds phosphate in the mud; sulfide frees that store over ~3,000 yr.

## Mn/Fe redox shuttle

Dissolved Mn(II) and Fe(II) diffusing up from anoxic water are
oxidised to particulate MnO2 / Fe(III) oxyhydroxide — Mn(II) by O2
and, in the suboxic layer, by nitrate (2NO3 + 5Mn2+ -> N2 + 5MnO2);
Fe(II) by O2, faster and shallower. The oxide particles sink
(550 / 500 m/yr, implicit upwind) back into sulfidic water, where
they oxidise H2S (H2S + MnO2 -> S0 + Mn2+ + 2OH-, D107) and ammonium
(2NH4 + 3MnO2 + 4H+ -> N2 + 3Mn2+), regenerating dissolved metal.
This catalytic cycle (Oguz et al. 2001; Yakushev et al. 2007) is
what keeps O2 and H2S from touching. Fe(II) is capped by FeS
precipitation, Mn(II) by MnCO3 precipitation above
9 umol/kg; shelf sediments release Mn/Fe under hypoxia, rivers
supply a surface source. Particles from the shelf bring 3 mmol/m2/yr
of manganese to the sulfidic water, spread over all its depths (fitted,
D110). Modern steady state: Mn2+ up to ~9.4 umol/kg near 175 m and 5.0
in the deep water, MnO2 peak ~76 nmol/kg at ~138 m (observed ~50 nmol/kg in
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
After 300 modern years: surface pH 8.20 (observed ~8.2), surface
pCO2 ~470 uatm in September (420 in the air), deep DIC 4130 /
TA 4559 umol/kg (observed ~4100 / ~4400), deep in-situ pH 7.80
(literature ~7.45 is at 25 C on the seawater scale). Surface pH
in September 2099: Recovery 8.17, Middle 8.07, Fossil 7.96.

## Rim Current / eddies

Parameterised horizontal exchange between shelf and basin columns
(approximately volume-conservative), plus nutrient retention/export:
a weak Rim traps Danube nutrients on the shelf, a strong Rim exports
them offshore and spreads Cold Intermediate Layer water basin-wide.
Eddies also renew oxygen just below the Cold Intermediate Layer
(67 ± 53 m) with water at 290 umol/kg, at 12% a year at most, which gives
the steep oxycline at 80–110 m and leaves room for the suboxic layer.

The same water brings its temperature (D113). In the casts the layers below the cold core
lie on a straight line in temperature and salinity between the core and the deep water, so
that is the temperature it has at each salinity. Salinity changes along with it to keep the density.
Temperature on density layers, °C, five-year means:

| sigma-t | 1980–84, model / casts | 1990–94 | 2000–04 | 2015–19 | 2020–24 | rms, 1955–2024 | v0.75 |
|---|---|---|---|---|---|---|---|
| 14.7 | 7.93 / 7.78 | 6.90 / 6.98 | 7.61 / 7.79 | 8.45 / 8.28 | 8.81 / 8.80 | 0.20 | 0.25 |
| 15.0 | 8.00 / 7.93 | 7.29 / 7.29 | 7.66 / 7.84 | 8.37 / 8.36 | 8.64 / 8.71 | 0.19 | 0.27 |
| 15.4 | 8.16 / 8.15 | 7.75 / 7.72 | 7.83 / 7.96 | 8.34 / 8.49 | 8.52 / 8.76 | 0.17 | 0.24 |
| 15.8 | 8.38 / 8.35 | 8.18 / 8.10 | 8.10 / 8.14 | 8.38 / 8.58 | 8.48 / 8.79 | 0.15 | 0.20 |
| 16.2 | 8.61 / 8.55 | 8.55 / 8.45 | 8.44 / 8.38 | 8.52 / 8.66 | 8.56 / 8.80 | 0.11 | 0.14 |

## Oxygen use below the mixed layer

Sinking particles take up only 3–13 umol/kg of oxygen a year at 50–120 m,
too little for the oxygen there to react to anything. Dissolved organic
carbon carries the rest: Konovalov et al. (2006) need it to explain the
extra oxygen use in the upper oxycline. The model respires 1.9 mol
C/m2/yr of it at today's river load, below 76 m with an e-folding depth of
70 m, and another 0.55 between 20 and 50 m (D112). It is poor in nitrogen and phosphorus, so only carbon and oxygen
move, and both are booked at the surface where the matter is made. It
follows the river load of nine years before (`Params::past_load`), to the
power 0.70 (0.84 up to v0.78, D116); the load triples from 1960 to 1988. Nine years is what plankton
and nitrogen of the open sea imply (Mikaelyan et al. 2013), and the oxygen
record on its own gives 8.7. Only the timelines know past loads: runs with a
fixed load, and changes made with the sliders, act at once.
In the timelines this respiration, and that of the particles that gather in the halocline, moves with
the density layers, from where they lay in 1985-1999. Its total per area stays the same (D116).

## Warming response

Winter cooling is what carries most of the oxygen down, so the eddy
renewal and the winter mixed-layer depth follow the cold water formed per
winter (`cold_water_formation`): the mean winter heat deficit of surface
water against 8.35 °C, the CIL limit of Capet et al. (2020), over winters
that vary by ±1.3 °C. It is 1 today, 0.48 at +1 °C and 0.05 at +3 °C. In
winters milder than today's, 28% of the renewal goes on however little cold
water forms; above that the renewal is proportional to the cold (D92, D106, D108, D116). The
measurements now include winters that form almost no cold water (2020, 2021, 2023, 2024). Five years
of them do not show where the sea would settle, and the depths depend strongly on this share. Warming
alone, 60 years:

| Warming | Cold formed | O2 stock, mol/m2 | O2 = 20 at | Chemocline |
|---|---|---|---|---|
| -1 °C | 1.64 | 24.8 | 130 m | 160 m |
| 0 | 1.00 | 20.5 | 109 m | 146 m |
| +1 °C | 0.48 | 17.8 | 92 m | 133 m |
| +2 °C | 0.17 | 16.1 | 84 m | 121 m |
| +3 °C | 0.05 | 15.3 | 81 m | 113 m |
| +4 °C | 0.01 | 14.8 | 80 m | 110 m |

Salt makes winter water dense too (D115). At 8 °C, 0.1 more salinity adds as much density as some 0.7 °C of
cooling. Since 2011 the surface of the open sea went from 18.0 to 18.8, and winter water from sigma-t 13.9 to 14.4
(median of the float profiles of January to March), although the winters got milder. In the timelines the
renewal therefore also grows with the surface salinity above 18.1, by 3.7 times today's rate per unit of
salinity down to sigma-t 14.4 and less below it, along a bell curve of width 0.75: 53% at 15.0,
17% at 15.4, 1% at 16.0 (D116). The winter water itself goes no deeper than 14.8, so eddies must carry its
oxygen on. Below 18.1 the renewal shrinks. Runs without
the record have no such term.

(The stock counts oxygen above the depth where O2 = 20 umol/kg, as in
Capet et al. 2016.)

## The oxygen record, 1955–2015

The timeline uses the measured winters: the yearly cold content of the CIL
for 1956–2019 (Capet et al. 2020, data at doi 10.5281/zenodo.3691960,
CC BY 4.0), and for 2020–2026 the same quantity from Argo floats (docs/OBSERVED.md, D114), with 182 MJ/m2 standing for "today", which gives the record the
same mean as the formula for 1956–2019. Before 1956 it uses the 1956–1984 mean; after
2026 winters stay as mild as in 2009–2026 or get milder with the path. That mean, 0.21 of today's cold,
is colder than most winters since 2020: it holds 2012 and 2017.
Cold content cannot fall below zero, but winters go on differing in warmth. For those that form no cold
water the record is negative, from the temperature of the core; it then sets the surface temperature only.

Against the 53 yearly means of the Copernicus Marine series for 1955–2021
(doi 10.48670/moi-00213, method of Capet et al. 2016):

| Period | Years with data | Stock, model | Measured | O2 = 20, model | Measured |
|---|---|---|---|---|---|
| 1955–1959 | 5 | 28.4 | 26.9 | 140 m | 138 m |
| 1960–1969 | 9 | 26.2 | 26.3 | 134 m | 133 m |
| 1970–1976 | 6 | 26.8 | 26.2 | 132 m | 134 m |
| 1977–1984 | 8 | 24.9 | 22.8 | 125 m | 113 m |
| 1985–1991 | 7 | 23.9 | 22.6 | 119 m | 107 m |
| 1993–1996 | 4 | 24.5 | 26.6 | 123 m | 125 m |
| 2001–2010 | 4 | 20.1 | 18.6 | 100 m | 98 m |
| 2012–2016 | 5 | 18.0 | 16.7 | 87 m | 88 m |
| 2017–2021 | 5 | 17.9 | 15.8 | 86 m | 89 m |

(Model values are yearly means, like the record. Up to v0.74 this table compared its Septembers,
which hold 0.8–1.0 mol/m2 less, D112.)

- From 1955 to 2015 the stock falls from 26.6 to 16.8 mol/m2 (Septembers), by 37% (44%
  measured, 27 to 15). The yearly rms error is 2.2 mol/m2 and 11 m. With the
  nutrient load alone the stock falls by 12%, with the measured winters alone
  by 10%, with the rising density layers alone by 10%, with the
  measured surface salinity alone by 4%.
- Check that was not fitted (made before v0.75, not repeated): at a fixed nutrient load the stock goes from
  19 to 29 mol/m2 between the mildest and coldest winters at the 1960s load
  and from 17 to 24 at the 1980s load. Capet et al. (2016, Fig. 7) find
  about 20 to 30 for 1955–1975 and 16 to 26 for 1986–1998.
- Fitted together, to the cast means of temperature, salinity and oxygen,
  to this record and to the rest of the composite profile, under the
  condition that the redoxcline holds for 1,000 years: diffusion, the plume,
  dissolved carbon, the eddy renewal and its depth.
- The drop after 1996 is real (docs/OBSERVED.md). On sigma-t 15.4 the model
  has 92 umol/kg in 1994, 47 in 2001 and 38 in 2003; measured are 65, 22
  and 36 (v0.55: 60 and 52 in 2001 and 2003).
- Since 2001 the stock is 1.7 mol/m2 above this record (2.7 in v0.74). Most of that is the
  record: against oxygen floats at the same dates the model is on average 0.1 too low in 2012–2022
  (1.0 too high in v0.74), and the floats hold 1.6 more than the record (docs/OBSERVED.md, D112).
- Still wrong: in 2020–2024 the upper layers hold too little (153 umol/kg on sigma-t 14.7, 175 measured; 90 and
  101 on 15.0). Layer 15.4 is right (33, 34 measured). Of the measured rise since 2015–2019, 38, 26 and 11 on 14.7, 15.0
  and 15.4, the model gives 25, 20 and 10 (v0.78: 20, 14 and 2; D116). In 1970–1976 the model is 31 too low on 14.7 (210, 241 measured).
  From spring to autumn the water at 20–50 m loses 22 umol/kg, against 34 in the floats. In
  1993–1996 the stock is 2.1 too low. In 1988 the model has 74
  umol/kg on sigma-t 15.4, against roughly 25–52 measured. The fall from 1994 to 2001 is
  right on sigma-t 15.4 (45, 43 measured); the level is about 25 too high in both years.
- From 1994 to 2001 sigma-t 15.4 warms by 0.23 °C, against 0.48 °C measured (0 up to v0.75). In
  2020–2024 the layers at 14.7 and 15.0 are right to 0.1 °C, those from 15.4 down 0.2–0.3 °C too cold: the
  warmth of the last winters reaches them too slowly.
- Tested and not used: eddies that bring oxygen in proportion to their share of core water,
  instead of 290 umol/kg everywhere (D113).

## Suboxic layer

Between the oxygen and the sulfide lies a layer with almost none of either.
Nitrate and manganese oxides keep the two apart there.

- Bacteria breathe oxygen until almost nothing is left, then nitrate, then
  sulfate. The switch is at 0.2 umol/kg O2 (half inhibition of nitrate use at
  0.2–0.8, Dalsgaard et al. 2014); anammox fades with an e-folding of
  1 umol/kg. Up to v0.54 the switch was at 3, so 13% of the respiration at
  20 umol/kg O2 used nitrate, and nitrate ran out while oxygen was left.
- Sulfide reacts with plentiful oxygen within days (100 per year; was 8).
- Nitrification runs at half speed at 0.33 umol/kg O2, as measured (0.33 +/-
  0.13, Bristow et al. 2016; D103). N2 fixation (4.9 umol N/kg/yr at most) is
  fitted to the nitrate maximum and the oxygen record.
- Where sulfide is present, ammonium and sulfide share the traces of oxygen in
  proportion to their rates. Up to v0.65 ammonium was served first in every time
  step, which destroyed nitrogen and made nitrate depend on the step (D103).
- Sulfide meets nitrate or manganese oxides first and is mostly oxidised only to
  elemental sulfur. Bacteria split that into three parts sulfide and one part sulfate
  (Neretin et al. 2003). Up to v0.69 all of it came back as sulfide, which wasted the
  oxidant and brought sulfide up as oxygen fell (D107).
- In v0.70, of the 125 mmol/m2 of nitrate made below 60 m in a year, sulfide took about 55,
  anammox and other denitrification about 15; the rest was mixed up to the plankton.
- Oxygen use is fitted to oxygen on density layers in nine periods
  (docs/OBSERVED.md), not to means at fixed depths, which smear the drop.

| Period | Suboxic layer, model | v0.54 | Measured |
|---|---|---|---|
| 1980–1989 | 29 m | 31 m | ~27 m |
| 1990–1999 | 28 m | 18 m | ~26 m |
| 2010–2014 | 43 m | 29 m | 38 m |
| 2015–2019 | 42 m | 33 m | 34 m |
| 2020–2024 | 34 m | 28 m | 27 m |
| Constant conditions, 300 years | 29 m | 17 m | – |

Nitrate peaks at 5.8, 6.5, 6.6, 6.3 and 4.3 umol/kg in 1977–84, 1985–89,
1993–98, 2001–03 and 2017–19; measured are 7.3, 5.4, 5.3, about 4 and 4–5.7
(v0.70: 6.1, 6.0, 6.9, 6.4 and 4.1). The last range is wide because a float
gives 5.7 and cruises report at most 4 (docs/OBSERVED.md).
The layer is widest in 2010–2019 because oxygen fell so fast before. Nitrate
runs low when oxygen does, because ammonium is then no longer turned into it.
It is 1–2 too high in 1993–2003 and 1.5 too low in 1977–84. By 2099 the model's layer is (v0.74)
25, 26 and 17 m thick on the three paths.

## Rising density layers

- Measured: sigma-t 16.2 lay at 164–167 m in 1955–1974, 148 m in 1985–1989,
  140 m in 2000–2009 and 127 m in 2020–2024 (means of 42,000 deep-basin casts,
  docs/OBSERVED.md). Papers give 165 to 115 m for the western deep basin from
  1957 to 2021. Deep salinity stayed the same; the salinity at 100 m rose from
  19.8 to 20.4.
- In the timelines the water between 10 and 1,000 m moves up or down until
  salinities 19.0 and 20.5 lie at their measured depths, with a delay of about
  a year (`physics::heave`). Up to v0.57 only 20.5 was held, and the rise faded
  out at 40 m, so the oxygen-rich upper layer stayed too thick (D93, D94).
- The surface salinity of the timelines is also measured: 18.2 in the 1950s,
  17.9 around 2002, 18.6 in 2020–2024 and 18.8 in 2025–2026 at 10 m (docs/OBSERVED.md). All tracers move with it. The rise is an input: the
  model does not explain it. After 2026 the depths (49 and 96 m) and the
  salinity stay as they are, since no projection was found.
- The sulfide boundary (3 umol/kg) then rises from 164 m in 1955 to 129 m in
  2015 and 123 m in 2020, at sigma-t 16.17, 16.12 and 16.10. Cruises find it
  at 16.10–16.15 for about 20 years and in 10 of 11 surveys of 2017–2019
  (papers read as abstracts and search excerpts). The model
  stays within 0.1 of that range (v0.56: up to 0.2 too light from 2017).
- Without the rise the chemocline of 2021 lies at 142 m instead of 128 m.
- Mixing and the Bosphorus plume move with the layers (D106). At fixed depths, up to
  v0.68, risen layers sank back and had to be lifted again and again; that false
  upwelling made 8 m of the chemocline's rise by 2099.
- No published projection of the chemocline was found, so the depths in 2099
  (129, 116 and 104 m) have nothing to be tested against. A 5 km model also
  loses the CIL after 2040 under RCP8.5 (Ilicak & Tutak, EGU26-2209).

## Sulfide and ammonium below the suboxic layer

- Checked on density layers against three cruises of R/V Knorr (docs/OBSERVED.md, D108),
  umol/kg:

  | sigma-t | H2S 1988, model / cruise | H2S 2001 | H2S 2003 | NH4 1988 | NH4 2001 |
  |---|---|---|---|---|---|
  | 16.3 | 12 / 9 | 9 / 6 | 9 / 13 | 7 / 7 | 6 / 5 |
  | 16.4 | 19 / 17 | 16 / 16 | 17 / 22 | 10 / 11 | 9 / 8 |
  | 16.5 | 29 / 28 | 27 / 27 | 27 / 30 | 14 / 15 | 13 / 13 |
  | 16.6 | 44 / 43 | 42 / 40 | 42 / 42 | 18 / 20 | 18 / 16 |
  | 16.7 | 65 / 64 | 64 / 55 | 64 / 58 | 24 / 26 | 24 / 19 |
  | 16.8 | 95 / 94 | 95 / 94 | 95 / 79 | 31 / 33 | 31 / 35 |
- About 190 mmol/m2/yr of sulfide are oxidised between 175 and 500 m, by oxygen that the
  Bosphorus plume carries into its upper limb. Sulfate reduction above 400 m makes about 40. So
  these layers take in more sulfide than they make, and most of it comes from below. Measured
  budgets say the same: more than half of the sulfide is oxidised inside the sulfidic layer
  (Konovalov & Murray 2001; Konovalov et al. 2005).
- Up to v0.70 the runs started with up to three times the measured ammonium in these layers,
  which turn over slowly. The surplus fed nitrification for decades (D108).
- Still wrong: under constant conditions deep sulfide creeps up, from 373 umol/kg at 2,000 m to
  412 after 300 years and 444 after 1,000.

## Phosphate on density layers

Checked against the same three cruises (docs/OBSERVED.md, D109), umol/kg:

| sigma-t | 1988, model / cruise | 2001 | 2003 | v0.71, 2001 |
|---|---|---|---|---|
| 15.0 | 0.8 / 0.6 | 0.9 / 0.6 | 0.9 / 0.8 | 3.8 |
| 15.4 | 1.0 / 1.1 | 1.1 / 1.0 | 1.0 / 1.2 | 4.3 |
| 15.8 | 1.3 / 0.4 | 1.2 / 0.4 | 1.2 / 1.2 | 4.7 |
| 15.9 | 1.6 / 0.4 | 1.4 / 0.5 | 1.4 / 1.1 | 4.8 |
| 16.0 | 2.3 / 1.9 | 1.8 / 2.3 | 2.0 / 2.6 | 4.9 |
| 16.1 | 4.0 / 5.0 | 2.9 / 4.2 | 3.2 / 5.4 | 5.1 |
| 16.2 | 5.1 / 5.9 | 4.5 / 5.4 | 4.6 / 6.1 | 5.3 |
| 16.3 | 5.2 / 5.3 | 5.2 / 4.9 | 5.1 / 5.6 | 5.7 |
| 16.5 | 4.8 / 4.9 | 5.1 / 4.8 | 5.0 / 5.0 | 6.0 |

- The oxides trap phosphate that comes up from the sulfidic water, carry it down and let it go
  where they dissolve. That gives the low values above the sulfide and the peak just below it.
- The 10,000-year run starts from a lake and never sees this profile. It ends at 4.8, 6.0, 7.2
  and 8.2 umol/kg at 300, 500, 1,000 and 2,000 m; measured are 5.2, 6.1, 7.7 and 8.3. The step
  above the sulfide is there too (1.0 on sigma-t 15.8, 4.6 on 16.2). Up to v0.73 it ended at 10.1
  at 2,000 m (D111).
- They dissolve where sulfide reaches 0.1 umol/kg (0.3 up to v0.75; D113). The rms misfit to the three cruises
  is 0.69 umol/kg (0.80).
- Still wrong: the steep rise sits a few metres too deep. The dip to 0.4 at sigma-t
  15.8-15.9 seen in 1988 and 2001 is missing. Surface water holds 0.2 where the cruises find
  below 0.1.
- The deep store changes over millennia. At today's river load it grows by 4% in 1,000 years; the
  measured budget has it below 5% (Dijkstra et al. 2014). At the load before
  fertilisers it is steady for 5,000 years. Held at today's load for 5,000
  years it reaches a mean of 8.0 (9.3 up to v0.73).

## Manganese on density layers

Dissolved Mn against casts of 2002 and 2015 (docs/OBSERVED.md, D110), umol/kg:

| sigma-t | July 2002, model / cast | September 2015 | v0.72, 2015 |
|---|---|---|---|
| 15.9 | 0.1 / 0.4 | 0.8 / 0.0 | 0.8 |
| 16.0 | 0.6 / 1.5 | 2.0 / 0.4 | 2.0 |
| 16.1 | 2.2 / 2.8 | 4.2 / 1.6 | 4.2 |
| 16.2 | 5.1 / 4.1 | 6.5 / 4.3 | 6.5 |
| 16.3 | 7.7 / - | 8.2 / 6.8 | 8.2 |
| 16.5 | 9.1 / - | 8.7 / 8.0 | 8.8 |
| 17.0 | 5.5 / - | 5.5 / 5.8 | 6.5 |
| 2,000 m | 5.1 / - | 5.1 / 5.1 | 9.2 |

- The 10,000-year run starts from a lake and never sees this profile. It ends with the same
  shape: 9.3 umol/kg at 200 m, 4.7 at 500 m and 3.6 at 2,000 m.
- Still wrong: in 2015 manganese starts about 0.07 in sigma-t too high up, some 6 m. The maximum
  is about 1 too high.

## The dome in the 2-D section

- Measured (casts of 1985–1999, docs/OBSERVED.md): sigma-t 16.2 lies at 127 m
  over the abyssal plain and at 162 m over the slope.
- The nine-column section cannot compute this, since it has no wind or Coriolis
  force. `Section::overturn` moves water up in the centre and down at the
  slopes until the halocline has its measured tilt, times the Rim Current
  setting (at most 2). The mean depth is left to the model. Water and tracers
  are conserved.
- The same tilt is kept at salinity 20.95, near sigma-t 16.2, where sulfide
  starts.
- Oxygen supply by eddies and respiration follow the density layers
  (`Grid::follow_layers`). Each depth is matched, through salinities 19.0 and
  20.5, to the depth the same layer has in the three-column model. Where layers
  are thicker, both are spread thinner, so their totals per area stay the same.
- Eddies mix neighbouring deep columns along the density layers
  (`Section::mix_along_layers`) at 1000 m2/s times the Rim Current setting. The
  rate is assumed; 300-2000 give nearly the same section (D101).
- The shelf edge exchanges water with the slope about once a month
  (`EDGE_RENEWAL`, assumed, D102). The bed off Varna at 120 m then keeps
  21 umol/kg of oxygen in September (measured 36-70 in 1985-1996).
- The Bosphorus inflow of the three-column model, per area, is given to all
  columns that reach the halocline, 750 km, but only the four deep ones can take
  it up (`PLUME_SHARE`, D105). These four mix only along density layers, not at
  equal depth.
- Chemocline after 60 years: 131 m in the centre, 137 m in the southern basin,
  161 m at the Anatolian and 174 m at the western slope. After 150 years it is
  the same within 2 m. Sulfide starts at sigma-t 16.09-16.12 in all four.
- With the real history (`Section::timeline`, D104) the section takes over the
  water of the three-column timeline in 1990, each layer at its depth in the
  dome, and follows the same record of river load, winters and surface salinity. The mean
  depth of the halocline moves with the record (`Section::heave`); the tilt is
  still that of 1985–1999. Start years 1985–2010 give the same nitrate in 2018
  within 0.4 umol/kg.

  | September 2018 | Section | Three columns | Measured, 2010s |
  |---|---|---|---|
  | Highest nitrate, umol/kg | 2.6–3.6 | 4.4 | 4–5.7 |
  | sigma-t 16.2, centre / slopes, m | 112 / 151 | 137 | 122 / 155 |
  | O2 on sigma-t 15.0 / 15.4 / 15.8 | - / 15–30 / - | 69 / 20 / 3 | 75 / 23 / 6 |
  | Sulfide starts at sigma-t | 16.07–16.09 | 16.11 | 16.10–16.15 |
  | Suboxic layer, m | 29–33 | 41 | 34 |

## Validation anchors (modern, 300-year spin-up)

| Quantity | Model | Observed |
|---|---|---|
| Chemocline depth | 149 m | ~130–170 m interior |
| Suboxic layer | 27 m | ~20–40 m |
| O2 at 150 m | 0 umol/kg | ~0 |
| H2S at 200 / 300 m | 30 / 88 umol/kg | 28 / 81 |
| NH4 at 200 m | 14 umol/kg | 14 |
| PO4 at 100 / 200 / 500 m | 1.0 / 4.9 / 6.4 umol/kg | 1.0 / 4.9 / 6.1 |
| Bottom H2S | 408 umol/kg | ~350–400 |
| Deep T / S | 9.1 °C / 22.32 | 8.9–9.1 °C / 22.3 |
| S at 100 / 200 / 500 m | 19.97 / 21.30 / 22.00 | 20.01 / 21.36 / 22.03 |
| Anoxic volume | 91% | ~90% |
| CIL core | 7.9 °C at 58 m | 7–8 °C, 50–100 m |
| Shelf bottom O2 (Sep) | 85 umol/kg | hypoxic in bad years, esp. NW shelf |
| Coast bottom O2 (Sep) | 198 umol/kg | rarely hypoxic |
| Surface / deep pH | 8.21 / 7.81 | ~8.2 / 7.6–7.8 |
| Deep DIC / alkalinity | 4137 / 4570 umol/kg | ~4100 / ~4400 |
| Highest / deep Mn2+ | 9.4 / 5.0 umol/kg | 8–9 / ~5 |
| MnO2 peak | ~77 nmol/kg at 138 m | ~50 nmol/kg, upper redoxcline |

Scenario sanity (60 years): 1970s eutrophication takes September
shelf-bottom O2 to 2 and the coast to 55; pre-industrial keeps the
shelf at 209; the "warming +3 °C" scenario (with 20% more nutrients and
weaker mixing) suffocates the shelf (1) and lifts the chemocline from 146
to 104 m. Eutrophication lifts it to 136 m.

## Parameter ensembles / uncertainty

`black-sea ensemble` propagates parameter uncertainty through the
model by Latin-hypercube sampling (seeded, reproducible, parallel
across cores). Eleven parameters are perturbed on top of the scenario or
timeline forcing at every step:

| parameter | range | distribution | rationale |
|---|---|---|---|
| nutrient load scale | 0.7-1.4 | log-uniform | Danube load budget uncertainty |
| mixing scale | 0.7-1.3 | uniform | winter convection / wind |
| Bosphorus scale | 0.6-1.6 | log-uniform | lower-layer transport estimates |
| Rim Current scale | 0.5-1.8 | log-uniform | eddy exchange strength; the casts do not narrow it, because production, nutrients and Kz can make up for it (D97) |
| warming offset | -0.5..+0.5 C | uniform | forcing offset |
| interior Kz scale | 0.78-1.35 | log-uniform | outside it the suboxic layer or the sulfide depth misses the casts, almost whatever the other parameters are (D96, D108, D115); the paleo ensemble keeps 0.35-2.8, the scatter of microstructure measurements |
| production scale | 0.7-1.4 | uniform | pmax / export production |
| Martin b | 0.45-0.85 | uniform | sediment-trap compilations |
| sediment scale | 0.5-2.0 | log-uniform | shelf SOD, abyssal sulfide source |
| oxygen in mild winters | 0.15-0.50 | uniform | share of the eddy renewal without cold water; beyond this range the model misses sulfide, nitrate or oxygen since 2010 (D95) |
| future halocline depth | -15..+15 m | uniform | reached in 2050 and then kept; it rose 16 m in the 20 years to 2022 and 3 m more by 2026, which is undone or happens once more (timelines only) |

The warming offset also changes the cold water formed in the winters after
2026, where the record ends. Measured winters and depths are never changed.

Outputs: p10/median/p90 of September diagnostics, hypoxic-member
fraction, yearly percentile bands (timeline mode), and Spearman rank
correlations between each parameter and key outputs.

Caveats, plainly: except for interior Kz the ranges are judgement-based
plausible ranges, none is a posterior fitted to data, and the spread covers parameter uncertainty
only — not structural error (1-D columns, parameterised Rim/eddy
transport) or forcing-scenario uncertainty. Treat bands as "how much
could plausible parameter choices move the answer", not as confidence
intervals.

Reference results (seed 42, September 2099; median, p10-p90):

| | Recovery (64) | Middle road (64) | Fossil & fertiliser (64) |
|---|---|---|---|
| Shelf-bottom O2, umol/kg | 124, 25-196 | 13, 1-88 | 0, 0-4 |
| Members hypoxic | 19% | 75% | 100% |
| Chemocline, m | 120, 102-140 | 110, 91-127 | 99, 83-117 |
| Chemocline change since 2025, m | +6, -9 to +17 | -4, -19 to +6 | -15, -28 to -2 |

The model without uncertainty gives 129, 116 and 104 m, 5-9 m deeper than the medians.

Much of the range of the chemocline is there in 2025 (104-142 m with
192 members in v0.74; measured 117-127). The change since 2025 leaves
that out and shows the future alone. On the Middle road the depth follows
the Rim Current (Spearman rho +0.57), the Bosphorus (-0.38), the future halocline (+0.34) and interior Kz (-0.33);
its change follows the future halocline (+0.90). With 64 members a correlation below about 0.25 can be chance: 160
members (seed 7, v0.77) gave a depth of 106 m (84-126) and a change of -6 m (-15 to -1).
Shelf O2 follows sediment fluxes (-0.70), mixing (+0.43) and Rim exchange
(+0.40).

## History matching (optional constraint)

`black-sea history-match` scores ensemble members against observed
anchors from the shared history (September 1988 and 2025, and the ship
and float casts of 1955-2024) with an
implausibility I = |model - observed| / sqrt(sigma_obs^2 +
sigma_discrepancy^2) per anchor. The discrepancy term is an explicit
allowance for structural error (1-D columns, parameterised transport,
stylised forcing); without it, history matching would reject
everything for the wrong reasons. Members with worst-anchor I below
the cutoff (default 3) are retained as "not ruled out yet" (NROY);
`--waves 2` resamples inside the retained bounding box and re-scores.
Anchors for 2025: chemocline 125 m, bottom H2S 375 umol/kg, anoxic volume 90%,
CIL core 8.6 C, deep T 9.0 C / S 22.3, O2 at 150 m ~0, shelf-bottom O2 ~90,
coast-bottom O2 180, surface pH 8.15; for 1988 shelf-bottom O2 ~10 umol/kg.
Sigmas are in `src/history.rs`.

Three anchors come from the casts (D98). At the default cutoff they allow:

| Anchor | Allowed | Model |
|---|---|---|
| Sigma-t where sulfide reaches 3 umol/kg, 2022 | 16.10 +/- 0.15 | 16.12 |
| Suboxic layer, mean absolute misfit over five periods since 1980 | below 11 m | 4.7 m |
| O2 on six density layers in nine periods, rms misfit in units of 4 umol/kg + 20% | below 2 | 0.9 |

What they do to the Middle road (v0.61; median, p10-p90; 384 runs, seeds 101 and 202,
none of them used to choose the limits):

| | All 384 | Without the casts, 285 kept | With the casts, 88 kept |
|---|---|---|---|
| Chemocline 2025, m | 118, 99-138 | 116, 98-137 | 119, 111-129 |
| Chemocline 2099, m | 100, 85-125 | 99, 85-123 | 103, 89-117 |
| Change, m | -15, -26 to -5 | -14, -26 to -5 | -16, -26 to -8 |

In v0.72 (192 runs, seed 101, 54 kept) the casts give 121 m (114-133) in 2025,
108 m (93-124) in 2099 and a change of -13 m (-22 to -6) on the Middle road.

The depth becomes more certain, the change hardly. The narrower depth in 2025 is
partly put in by hand: the density layers follow measured depths, so fixing the
density of the sulfide nearly fixes its depth. Without that anchor 2025 is
99-127 m and 2099 84-114 m. About one run in three to five is kept, so use at
least 96 members; with fewer than 15 kept the program says that the bands are rough.

This is a constraint, not a posterior: retained members are plausible, not
probable, and the discrepancy choices matter as much as the observations. The
unconstrained ensemble remains the default everywhere; history matching is opt-in.

## Known limitations

- The rise of the density layers is prescribed from measurements up to 2022
  and then stops. If it goes on, the chemocline will be shallower than
  shown; ensembles vary this by ±15 m.
- No 3-D circulation: Rim Current, eddies, coastal upwelling and
  isopycnal ventilation pathways are parameterised, so spatial
  patterns (e.g. NW-shelf vs Bulgarian-coast hypoxia) are schematic.
- The dome of the 2-D section is prescribed for the halocline; the sulfide
  follows it. Its nitrate peaks at 4.1-4.5 umol/kg after 60 years
  under constant conditions. With the real history it is
  2.6-3.5 in 2018, too low against 4-5.7, and the sulfide starts about 0.03 in
  sigma-t too high up, 3 m (D107, D109). The map and the ring have no dome.
- Sulfide starts in slightly too dense water in the 1990s (sigma-t 16.24 in 1997,
  16.10-16.15 measured) and comes back to 16.11 by 2018.
- Sulfate reduction above 400 m makes about 40 mmol/m2 of sulfide a year; estimates for the
  whole water column are 80-540 (Albert et al. 1995, in Konovalov & Murray 2001).
- Timelines settle for 100 years under 1950 forcing before they start.
  Winters for 1956–2026 are measured; nutrient loads are stylised from
  the known shape of the Danube record.
- Production is a bulk rate law; fish are an index. Mn(III),
  thiosulfate and CaCO3 precipitation in surface water are not
  explicit.
- Under constant modern forcing the chemocline is at 146, 148 and 143 m
  after 60, 1,000 and 5,000 years; the suboxic layer stays 25-29 m thick.
  O2 is up to 28 umol/kg low at 60-80 m and up to 10 high at 100 m.
- The paleo run ends with a mean PO4 of 6.7 umol/kg (about 7 observed), deep
  NH4 near 105 but only ~42 at 500 m (51 observed), and a chemocline at
  161 m. Its lake-mud phosphate store is an assumption.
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

Results (gradual): deep salinity 3.5 -> 22.3, chemocline ~76 m at
6 ka and 161 m at the end, bottom H2S passes 300 umol/kg around
5.2 ka and ends at 445, sapropel burial proxy peaks at ~3.8 near 6.4 ka
against 1.4 at present. The lake mud starts with 14 mol/m2 of iron-bound
phosphate, about a metre of sediment at 17 umol/g (total P measured in
Black Sea mud is ~18), and releases most of it. Sustained anoxia starts
at ~7,700 BP (gradual) or ~7,200 BP (flood), against ~7.5-7.8 ka observed (Arthur & Dean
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
forcing, seed 7: NW shelf 5/30, coast 0/30). Ensemble members get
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
not to forecast fish stocks. Sep-2099 shelf O2 is 151 / 11 / 0 on
the three paths; the anchovy index is 0.85 / 0.35 / 0.33.
