# Observed reference data and Danube load forcing

## Composite observed profile (`src/observed.rs`)

Representative central-basin summer profile compiled from published
values — a digitised composite, **not a single cast**. Point values
±20%, feature depths ±20 m. Sources:

- Temperature, salinity and oxygen: means of the deep-basin casts of
  1985-1999, see the next section.
- Suboxic zone structure, O2/H2S non-coexistence, ~30 m suboxic
  layer: Murray et al. 1989; Codispoti et al. 1991 (R/V Knorr 1988
  pump cast); Glazer et al. 2006 (Knorr 2001 voltammetry, H2S onset
  ~60 m deeper in SW vs west-central basin).
- Surface/CIL values (summer SST 25-26 °C, surface O2 ~250 µM,
  CIL O2 290-300 µM at 60-80 m, H2S first appears 110-130 m):
  Yakushev et al., NE basin 1997-2005 time series.
- Deep H2S 350-400 µmol/kg, NH4 ~90-100, PO4 ~8: Knorr-era bottle
  data as summarised in Murray & Yakushev suboxic-zone reviews.
- Mn2+ onset at sigma-t 15.85, deep ~9-10 µmol/kg, particulate Mn
  peak ~50 nmol/kg in upper redoxcline: Trouwborst et al. 2006;
  ISME J 2022 (Sulfurimonas/Mn).
- DIC/alkalinity/pH anchors: Hiscock & Millero 2006 (deep DIC
  ~4100, TA ~4400 µmol/kg).

`black-sea observed` prints model-vs-observed RMSE per field after
the 300-year modern spin-up. GUI drive tab and the space overlay
observed O2/H2S points on the model profile.

## Ship and float casts, 1955-2024

- Source: World Ocean Database (NOAA NCEI; bottle, CTD and profiling-float
  files), public domain. 79,592 casts read, 42,052 of them over the deep
  basin.
- Density-layer depths per five years: a fit with separate terms for place
  (0.5 degree cell), month and period, so that a period with many casts near
  the slope or in one season does not shift the mean. East and west, summer
  and winter, ships and floats give the same rise.
- Depth of sigma-t 16.2, five-year means from 1955-59 to 2020-24: 164, 167,
  156, 165, 162, 162, 148, 142, 143, 140, 140, 135, 134, 127 m.
- Depth of salinity 20.5: the table `HALOCLINE` in `src/config.rs`, which
  drives the timelines.
- Up to v0.53 the composite had salinity 21.3 at 100 m; the casts give 20.0.

## Winter cold and oxygen, 1955-2021

- CIL cold content per year, 1956-2019: Capet et al. 2020 (Biogeosciences
  17, 6507), composite series from doi 10.5281/zenodo.3691960, CC BY 4.0.
  Copied into `src/config.rs` and used as the timeline's winters.
- Basin oxygen stock and depth of O2 = 20 umol/kg, yearly means 1955-2021
  with gaps: generated using E.U. Copernicus Marine Service Information,
  product BLKSEA_OMI_HEALTH_oxygen_trend, doi 10.48670/moi-00213 (method:
  Capet et al. 2016, Biogeosciences 13, 1287). Copied into
  `tests/validation.rs`.

## Danube nutrient load forcing (timeline)

Timeline nutrient forcing now follows published load history
instead of a purely stylised curve. Danube catchment emissions:
total N ~400 kt/yr in the 1950s rising to ~900 kt/yr in the 1980s;
P ~40 to >100 kt/yr (Mee et al. 2005; Daskalov et al. 2017 review).
1960: N 444, P 50 kt/yr; 1990: N 844, P 113 kt/yr. After 1990,
fertiliser collapse, P-free detergents and wastewater treatment cut
loads sharply (P-PO4 load fell ~3x in the early 1990s).

Model nutrient index (2025 = 1.0) anchors: 1950 0.50, 1960 0.62,
1970 0.95, 1980 1.55, 1988 1.85, 1990 1.80, 1995 1.25, 2000 1.12,
2005 1.05, 2015 1.00, 2025 1.00. This is an emissions-weighted
index, not a gauged river-mouth load series (which is patchy
pre-1990); discharge interannual variability is handled separately
by the stochastic-years module. Future paths remain scenarios.
