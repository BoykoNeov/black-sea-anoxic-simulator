# Observed reference data and Danube load forcing

## Composite observed profile (`src/observed.rs`)

Representative central-basin summer profile compiled from published
values — a digitised composite, **not a single cast**. Point values
±20%, feature depths ±20 m. Sources:

- Temperature and salinity: means of the deep-basin casts of 1985-1999.
  Oxygen from 60 m down: the same casts averaged along density layers and
  corrected for the bottle offset, see the next section.
- Suboxic zone structure, O2/H2S non-coexistence, ~30 m suboxic
  layer: Murray et al. 1989; Codispoti et al. 1991 (R/V Knorr 1988
  pump cast); Glazer et al. 2006 (Knorr 2001 voltammetry, H2S onset
  ~60 m deeper in SW vs west-central basin).
- Surface/CIL values (summer SST 25-26 °C, surface O2 ~250 µM,
  CIL O2 290-300 µM at 60-80 m, H2S first appears 110-130 m):
  Yakushev et al., NE basin 1997-2005 time series.
- H2S and NH4 from 80 m down: medians of three R/V Knorr cruises, taken on
  the density each depth has in this profile (D108), see "Sulfide and ammonium on
  density layers" below. Up to v0.70 they were read by depth, mostly from the centre of
  the sea, where every layer lies higher, and were about twice too high for H2S and
  nearly three times for NH4 at 200 m.
- NO3 and PO4: medians of the same cruises on the same densities (D109), NO3 from 1988 and 2001
  only. Up to v0.71 they were read by depth. PO4 was then 3.0 at 120 m (now 0.4) and
  6.8 at 300 m (now 5.2).
- Mn2+: casts of 2002 and 2015 on density layers, see "Manganese on density layers" below
  (D110). Up to v0.72 it was read by depth and rose to 9.5 µmol/kg at the bottom, where about
  5 is measured. Particulate Mn peak ~50 nmol/kg in the upper redoxcline: Trouwborst et
  al. 2006; ISME J 2022 (Sulfurimonas/Mn).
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
- Deeper layers from the same fit, m, 1990-94 / 2015-19 / 2020-24: sigma-t 16.4
  171 / 160 / 153, 16.6 218 / 205 / 198, 16.8 307 / 293 / 283. So they rise about
  as much as 16.2 does.
- Depth of salinities 19.0 and 20.5 and salinity at 10 m: the tables
  `HALOCLINE_TOP`, `HALOCLINE` and `SURFACE_SALINITY` in `src/config.rs`, which
  drive the timelines.
- Up to v0.53 the composite had salinity 21.3 at 100 m; the casts give 20.0.
- Oxygen has to be averaged along density layers. The layers lie at a
  different depth in every cast, so a mean at fixed depth smears the steep
  drop: 63 umol/kg at 100 m instead of 32.
- Bottles read 6-10 umol/kg at sigma-t 16.2-16.4, where there is sulfide and
  no oxygen (air gets into the sample; a known fault of the Winkler method).
  8 umol/kg are subtracted there, fading to nothing at 300. Float sensors
  read about 1 there and are used as they are.
- Oxygen on sigma-t 14.7 / 15.0 / 15.4 / 15.6 / 15.8 / 16.0, umol/kg:

  | Years | 14.7 | 15.0 | 15.4 | 15.6 | 15.8 | 16.0 |
  |---|---|---|---|---|---|---|
  | 1955-1969 | 239 | 175 | 93 | 60 | 34 | 16 |
  | 1970-1976 | 241 | 168 | 87 | 56 | 30 | 14 |
  | 1977-1984 | 184 | 118 | 48 | 27 | 14 | 6 |
  | 1985-1989 | 203 | 130 | 52 | 28 | 14 | 7 |
  | 1990-1992 | 182 | 115 | 45 | 25 | 14 | 8 |
  | 1993-1999 | 228 | 157 | 72 | 40 | 20 | 9 |
  | 2010-2014 | 118 | 66 | 18 | 8 | 4 | 2 |
  | 2015-2019 | 137 | 75 | 23 | 12 | 6 | 3 |
  | 2020-2024 | 175 | 101 | 34 | 17 | 7 | 4 |

  2020-2024 is corrected for floats 6903240 and 3902004, whose salinity had drifted (see "Why oxygen rose
  after 2020" below); up to v0.77 it read 184, 107, 37, 18, 8 and 4.

- Suboxic layer, from O2 = 10 umol/kg down to sigma-t 16.15: about 27 m in
  the 1980s, 26 m in the 1990s (both depend on the offset: 3 m less if it is
  6), then 38, 34 and 27 m in 2010-14, 2015-19 and 2020-24 from floats. The
  casts hold no sulfide, so its density is taken from the cruise papers.
- Highest nitrate, umol/kg: 7.3 in 1977-84, 5.4 in 1985-89, 5.3 in 1993-98
  (ships), 5.7 in 2018 (one float with a nitrate sensor). Cruises of 2016-2019
  in the deep basin report no more than 4 uM, at sigma-t 15.2-15.5 (Physical
  Oceanography, 2021-2023; read only as search excerpts, the journal's site did
  not answer). The two disagree, so 4-5.7 is taken as the range. Later float nitrate reads 3-6 in sulfidic
  water and is not used. For the 1960s papers give 2-3, the casts up to 8.
- Rasse et al. (2020, Biogeosciences 17, 6491): O2 falls to 3 umol/kg at
  sigma-t 15.79, nitrate starts to fall there and is gone at 16.30, where
  sulfide is 11 umol/kg.

## Temperature on density layers, 1955-2024

- Source: the World Ocean Database casts above, over beds deeper than 1,000 m, about 30,000 of them.
  Read on each layer, then the same fit as for the layer depths, with separate terms for place,
  month and period (`T_ON_LAYERS`), degC:

  | Years | 14.7 | 15.0 | 15.4 | 15.8 | 16.2 | Casts on 15.4 |
  |---|---|---|---|---|---|---|
  | 1955-59 | 7.42 | 7.52 | 7.78 | 8.09 | 8.42 | 1351 |
  | 1960-64 | 7.76 | 7.85 | 8.08 | 8.29 | 8.50 | 1432 |
  | 1965-69 | 7.78 | 7.87 | 8.10 | 8.33 | 8.52 | 557 |
  | 1970-74 | 7.68 | 7.84 | 8.12 | 8.37 | 8.56 | 654 |
  | 1975-79 | 7.42 | 7.65 | 8.01 | 8.32 | 8.56 | 2763 |
  | 1980-84 | 7.78 | 7.93 | 8.15 | 8.35 | 8.55 | 2419 |
  | 1985-89 | 7.00 | 7.30 | 7.77 | 8.20 | 8.52 | 6148 |
  | 1990-94 | 6.98 | 7.29 | 7.72 | 8.10 | 8.45 | 4836 |
  | 1995-99 | 7.18 | 7.34 | 7.62 | 8.00 | 8.39 | 901 |
  | 2000-04 | 7.79 | 7.84 | 7.96 | 8.14 | 8.38 | 85 |
  | 2005-09 | 7.66 | 7.82 | 8.05 | 8.26 | 8.47 | 596 |
  | 2010-14 | 8.09 | 8.11 | 8.27 | 8.43 | 8.56 | 2107 |
  | 2015-19 | 8.28 | 8.36 | 8.49 | 8.58 | 8.66 | 3662 |
  | 2020-24 | 8.80 | 8.71 | 8.76 | 8.79 | 8.80 | 2999 |

- Single years on 15.4: 8.17 in 1984, 7.59 in 1993, 7.48 in 1994, 7.96 in 2001, 8.04 in 2005, 8.37 in
  2011, 8.77 in 2022.
- The layers lie on a straight line in temperature and salinity between the cold core and
  the deep water (8.78 degC, 21.55). Over 61 years with 50 or more casts the line misses the mean by 0.00-0.04 degC
  and single years by 0.10-0.17 rms; the correlation is 0.98 on 15.0 and 0.70 on 16.2.

## Sulfide and ammonium on density layers, 1988-2003

- Three cruises of R/V Knorr, casts over the deep basin. 1988: NCEI Accession 9400101
  (Friederich, Codispoti & Sakamoto, MBARI Technical Report 90-3),
  <https://www.ncei.noaa.gov/data/oceans/archive/arc0001/9400101/>. 2001 and 2003: J. W.
  Murray, University of Washington, <https://www.ocean.washington.edu/cruises/Knorr2001/> and
  <https://www.ocean.washington.edu/cruises/Knorr2003/>.
- Method: each cast interpolated to the density layer, then the median over the casts, divided
  by 1.017 to get umol/kg. Three ways of measuring sulfide (colour, titration,
  voltammetry) agree. Only medians are copied into `src/observed.rs`, not the casts.

  | sigma-t | H2S 1988 | 2001 | 2003 | NH4 1988 | 2001 |
  |---|---|---|---|---|---|
  | 16.3 | 9 | 6 | 13 | 7 | 5 |
  | 16.4 | 17 | 16 | 22 | 11 | 8 |
  | 16.5 | 28 | 27 | 30 | 15 | 13 |
  | 16.6 | 43 | 40 | 42 | 20 | 16 |
  | 16.7 | 64 | 55 | 58 | 26 | 19 |
  | 16.8 | 94 | 94 | 79 | 33 | 35 |

  Most values rest on 16-46 casts for H2S and 10-60 for NH4; at 16.8 in 2001 on 4 and 2.
- At depth, uM: H2S 357 at 1500 m and 379 at 2000 m; NH4 94-98 and 98-101.
- Konovalov et al. (2005, Oceanography 18(2), Fig. 9, read off the axes) have 15-35 uM of
  sulfide on 16.5 over several decades, so the three cruises are not unusual.
- Where the sulfide goes: more than half of it is oxidised inside the sulfidic layer by oxygen
  from the Bosphorus plume (Konovalov & Murray 2001, J. Mar. Syst. 31, 217-243). Plume water
  with oxygen was seen at sigma-t 15.0-16.4 more than 200 km from the strait (Konovalov et al. 2003,
  Limnol. Oceanogr. 48, 2369).
- Not settled: the 1988 cruise has nitrate peaks of 7.9 umol/kg (6.6-8.2), while the ship
  casts above give 5.4 for 1985-1989. The 2001 cruise gives about 4.7 (3.4-5.7).

## Phosphate and nitrate on density layers, 1988-2003

- Source and method as for sulfide above. Pump casts and bottles of 1988 agree within 0.3
  umol/kg of phosphate on most layers.

  | sigma-t | PO4 1988 | 2001 | 2003 | NO3 1988 | 2001 |
  |---|---|---|---|---|---|
  | 15.0 | 0.6 | 0.6 | 0.8 | 5.3 | 3.0 |
  | 15.4 | 1.1 | 1.0 | 1.2 | 7.5 | 4.5 |
  | 15.6 | 1.1 | 0.9 | 0.8 | 6.7 | 4.2 |
  | 15.8 | 0.4 | 0.4 | 1.2 | 3.9 | 2.3 |
  | 15.9 | 0.4 | 0.5 | 1.1 | 1.8 | 1.1 |
  | 16.0 | 1.9 | 2.3 | 2.6 | 0.2 | 0.3 |
  | 16.1 | 5.0 | 4.2 | 5.4 | 0.1 | 0.1 |
  | 16.2 | 5.9 | 5.4 | 6.1 | 0.1 | 0 |
  | 16.3 | 5.3 | 4.9 | 5.6 | - | - |
  | 16.4 | 5.0 | 4.8 | 5.2 | - | - |
  | 16.5 | 4.9 | 4.8 | 5.0 | - | - |
  | 16.6 | 4.9 | 4.7 | 5.0 | - | - |

- Deeper, at 1,000 / 1,500 / 2,000 m: PO4 7.7 / 8.1 / 8.3. Upper 30 m, May to July: PO4 and NO3
  below 0.1.
- The dip at 15.8-15.9 varies a lot between casts: most lie between 0.1 and 2.

## Manganese on density layers, 2002 and 2015

- The R/V Knorr archives of 1988, 2001 and 2003 hold no dissolved manganese, so other casts are used.
- 2002: station 1331 of R/V Akvanavt in the north-east, read off Fig. 2 of Yakushev et al. (2005,
  Oceanography 18(2)), which plots it against sigma-t (+/-0.1 umol/kg). Ends at 16.24.
- 2015: stations 2 (2,107 m deep) and 3 (1,100 m) of R/V Pelagia, dissolved Mn by ICP-MS, Lenstra
  & Slomp (2020, doi 10.1594/PANGAEA.912836, CC BY 4.0). The data give depth only.
  Density at station 3 comes from profiles of Argo float 6901832 taken 7 and 40 km away in the
  same days. No float was near station 2; its density comes from its silicate and
  the silicate of the 1988 Knorr casts on density layers. That puts the start of its
  manganese 0.2-0.3 too light, so it is used only from sigma-t 16.4 down, where little depends on it.

  | sigma-t | 2002 | 2015, station 3 | 2015, station 2 |
  |---|---|---|---|
  | 15.9 | 0.4 | 0.0 | - |
  | 16.0 | 1.5 | 0.1-0.6 | - |
  | 16.1 | 2.8 | 1.1-2.0 | - |
  | 16.2 | 4.1 | 3.7-5.0 | - |
  | 16.3 | - | 6.4-7.1 | - |
  | 16.4 | - | 7.4 | 9.2 |
  | 16.5 | - | 7.5 | 8.6 |
  | 16.6 | - | 7.5 | 8.1 |
  | 16.8 | - | 6.9 | 7.1 |
  | 17.0 | - | 5.7 | 6.0 |

- Deeper, dissolved / total, uM: 4.6 / 4.2 at 1,082 m (station 3); 4.1 / 5.2 at 1,000 m, 5.4 / 4.8 at
  1,500 m and 5.2 / 5.1 at 2,077 m (station 2).
- Spencer & Brewer (1971, J. Geophys. Res. 76, 5877) found the same shape: about 460 ug/l (8.4
  uM) at the maximum, 40 m below the end of the oxygen, and 250 (4.6 uM) in the deep water. Read
  only as an abstract.
- What the bed gives off on the shelf in 2015, mmol/m2/day: 0.2-0.7 at 27-44 m, 0.03 at 65 m and
  none at 78 and 130 m (doi 10.1594/PANGAEA.912823). The deep bed was not measured.
- Particles (total minus dissolved) hold 5-50 nM between 80 m and the start of the sulfide.
- Not settled: particulate Mn on the Knorr in 2001 ranges from 0.01 to 1.6 uM at sigma-t 16.0-16.2,
  so the peak of about 50 nM is not a firm value.

## The dome: density layers by bed depth, 1985-1999

- Source: World Ocean Database, ship casts (bottle and CTD) with temperature and salinity,
  bed depth from ETOPO. Means over 0.5 degree cells after removing the
  differences between years; months are not corrected for. Depths in m.

  | Bed, m | S 19.0 | S 20.5 | sigma-t 15.4 | sigma-t 16.2 |
  |---|---|---|---|---|
  | 140-250 | 91 | 141 | 114 | 166 |
  | 250-1000 | 88 | 135 | 110 | 162 |
  | 1000-1700 | 82 | 128 | 103 | 155 |
  | 1700-2000 | 68 | 110 | 85 | 136 |
  | over 2000 | 62 | 101 | 78 | 127 |

- Floats and ships of 2010-2020 give the same shape: 155 m and 122 m for
  sigma-t 16.2 over beds of 250-1000 m and over 2000 m.
- Used for the section, west of 33 E (S 19.0 / S 20.5): western slope
  90 / 139, centre 60 / 96, southern basin 66 / 104, Anatolian slope 80 / 126.
- Salinity at 10 m on the north-western shelf: 17.3 over beds of 30-65 m, 17.5 at 65-100 m,
  17.9 at 100-140 m. At 100 m over the shelf edge it is 19.4.

## Oxygen over the shelf edge, 1985-1996

- Source: World Ocean Database, 1,646 ship casts with oxygen west of 33 E,
  bottle offset removed as above, bed depth from the cast or ETOPO. Plain means,
  umol/kg, for 42.5-45.2 N west of 32 E:

  | Bed, m | sigma-t 14.4 | 14.7 | 15.0 | 15.4 | Casts on 15.0 |
  |---|---|---|---|---|---|
  | 100-140 | 264 | 194 | 128 | 62 | 133 |
  | 140-250 | 268 | 194 | 127 | 56 | 31 |
  | 250-1000 | 259 | 193 | 119 | 57 | 100 |
  | over 1000 | 263 | 196 | 125 | 52 | 204 |

- So water of one density holds the same oxygen over the shelf edge as in the
  open sea: the bed leaves no mark in these means.
- At 120 m over beds of 100-140 m: 70 (11 casts), off Bulgaria 36 (5 casts).
- Lichtschlag et al. (2015, Biogeosciences 12, 5075): at the Crimean shelf edge,
  134 m, oxygen changes between 160 and 10 umol/l within hours. The bed takes up
  about 15 mmol/m2/day in the oxic zone, 7 in the hypoxic one.

## Oxygen floats, 2010-2026

- Source: Argo float data, collected and made freely available by the International
  Argo Program and the national programs that contribute to it (https://argo.ucsd.edu,
  doi 10.17882/42182), synthetic profiles of the 27 Black Sea floats with an oxygen sensor,
  read on 28 December 2026. Adjusted oxygen only; casts deeper than 450 m that start above 12 m;
  salinity at 195 m of 20.7-21.9, which removes floats with a failed salinity sensor.
  2,338 casts are left.
- Mean of the oxygen above the 20 umol/kg limit, each month of the year counted equally,
  and the model at the same dates, mol/m2:

  | | Casts | Floats | v0.74 | v0.75 |
  |---|---|---|---|---|
  | 2012-2014 | 507 | 19.0 | 19.3 | 18.2 |
  | 2015-2016 | 663 | 16.6 | 18.7 | 17.5 |
  | 2017-2019 | 508 | 17.9 | 18.7 | 17.6 |
  | 2020-2022 | 445 | 17.1 | 18.0 | 16.9 |
  | 2023-2026 | 204 | 18.3 | 18.2 | 17.1 |

- In 2012-2021 the floats average 17.8 and the Copernicus series 16.2, so the two sources
  differ by 1.6. Neither is corrected here for where the floats were: from 2015 their layers lay
  3-9 m shallower than the model's, which makes their stock lower, not higher.
- Oxygen by season, 2012-2019, each float counted equally, umol/kg (`O2_BY_SEASON`):

  | Depth, m | Dec-Feb | Mar-May | Jun-Aug | Sep-Nov |
  |---|---|---|---|---|
  | 22.5 | 291 | 303 | 296 | 269 |
  | 27.5 | 287 | 299 | 288 | 265 |
  | 32.5 | 280 | 291 | 278 | 257 |
  | 37.5 | 267 | 279 | 263 | 244 |
  | 42.5 | 247 | 260 | 243 | 225 |
  | 47.5 | 225 | 233 | 215 | 202 |

  Floats differ from one another by 7-20 umol/kg down to 40 m and by up to 45 at 47.5 m.

## Winter cold and oxygen, 1955-2021

- CIL cold content per year, 1956-2019: Capet et al. 2020 (Biogeosciences
  17, 6507), composite series from doi 10.5281/zenodo.3691960, CC BY 4.0.
  Copied into `src/config.rs` and used as the timeline's winters.
- The same quantity for 2020-2026 (D114): heat missing to 8.35 degC in all water below 8.35 degC and denser
  than sigma-t 14, MJ/m2, over beds deeper than 1,000 m. From the World Ocean Database casts to 2023 and,
  from 2024, 1,147 Argo profiles of 18 floats (https://doi.org/10.17882/42182, fetched 29 December 2026, so 2026 lacks
  its last days). One value per year, with separate terms for place, month and year.
- Check: the same method on the years of the published record gives a correlation of 0.985 over 59 years,
  and 0.995 with a slope of 1.01 and an rms difference of 7 MJ/m2 after the fit over the 15 years with casts since 2003.

  | Year | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 | 2024 | 2025 | 2026 |
  |---|---|---|---|---|---|---|---|---|---|---|
  | Published record | 126.7 | 23.3 | 4.9 | - | - | - | - | - | - | - |
  | Casts | 97 | 20 | 5 | 0 | 2 | 28 | 6 | -7 | 14 | 3 |
  | Core temperature, degC | 7.57 | 8.13 | 8.34 | 8.60 | 8.68 | 8.32 | 8.52 | 8.86 | 8.69 | 8.78 |
  | In the model | 126.7 | 23.3 | 4.9 | -30 | -42 | 27.7 | -18 | -69 | -43 | -57 |

  (The -7 of 2024 comes from the separate terms; no profile of that year holds any such water.)
- Almost no water is left below 8.35 degC, so cold content no longer tells the winters apart. The core
  temperature does. Where it is above 8.39 degC, the last row continues the straight line between
  the two in 2010-2019 (-148 MJ/m2 per degC, correlation -0.98). Negative means: no cold water, and this much warmer.
- Basin oxygen stock and depth of O2 = 20 umol/kg, yearly means 1955-2021
  with gaps: generated using E.U. Copernicus Marine Service Information,
  product BLKSEA_OMI_HEALTH_oxygen_trend, doi 10.48670/moi-00213 (method:
  Capet et al. 2016, Biogeosciences 13, 1287). Copied into
  `tests/validation.rs`.

- That product also gives a standard error per year, and the density at which
  O2 = 20: 18.5 +/- 1.8 mol/m2 in 2001, 21.9 +/- 0.7 in 2003, 16.4 +/- 1.2 in
  2005, 17.5 +/- 1.6 in 2010; sigma-t 15.85-15.89 in 1995-1996, 15.54-15.67 in
  2001-2005 and 15.31 in 2012.

## Where the model's extra oxygen sat (v0.57.0)

This comparison led to the refit of v0.58 (D94).

Each deep-basin oxygen cast against the model in the same year and month, with
the effect of place removed. Stock down to O2 = 20 umol/kg; ships corrected
for the bottle offset. For 2000-2009 there are only 8 usable casts.

| Model minus casts | 1955-69 | 1970-76 | 1977-84 | 1985-89 | 1990-92 | 1993-99 | 2010-14 | 2015-19 | 2020-24 |
|---|---|---|---|---|---|---|---|---|---|
| Stock, mol/m2 | +2.0 | +2.3 | +2.9 | +4.1 | +5.1 | -1.4 | +2.2 | +0.4 | +2.5 |
| of it lighter than sigma-t 14.4 | +6.6 | +8.0 | +4.8 | +6.6 | +5.7 | +0.6 | +2.2 | +2.7 | +8.4 |
| Depth of sigma-t 14.4, m | +20 | +27 | +17 | +20 | +17 | +2 | +6 | +9 | +27 |
| O2 on sigma-t 14.4, umol/kg | -47 | -61 | -49 | -22 | -18 | -5 | +23 | -37 | -62 |
| O2 on sigma-t 14.7, umol/kg | -58 | -77 | -55 | -47 | -34 | -42 | +8 | -23 | -68 |

- The excess is in the oxygen-rich water above sigma-t 14.4. That layer is too
  thick; its oxygen per litre is nearly right. Below it, down to 15.0, the
  model has too little.
- First cause: surface salinity. Measured at 10 m (basin mean) it is 18.23,
  18.18, 18.23, 18.30, 18.29, 18.02, 18.07, 18.07, 18.11, 17.93, 17.96, 18.08,
  18.30 and 18.62 in the five-year periods from 1955-59 to 2020-24. The model
  stays at 18.04-18.08.
- Second cause: only the salinity 20.5 is held at its measured depth. The
  prescribed rise fades to nothing at 40 m, so in 2020-24 salinity 18.7 is at
  60 m (measured 38) and 19.5 at 75 m (71).
- The casts disagree with the Copernicus series: 1.9 mol/m2 higher in 2015-2021
  and 1.2-2.4 lower in 1955-1991. In 1970-1992 the oxygen casts were taken where
  the layers lie up to 15 m shallower than in all casts, so the excess of those
  years is overstated. Floats read 94-95% saturation at 10 m since 2021
  (98-101% in 2011-2019), so their oxygen may be about 5% low.

## Why oxygen rose after 2020

- Source: Argo (https://doi.org/10.17882/42182, fetched 29 December 2026): 56 floats, 9,586 usable profiles for temperature
  and salinity; the floats with an oxygen sensor for oxygen. Beds are not looked up; profiles must
  reach 450 m.
- Sensor check: at 900 m the salinity is 22.256 and does not change. Floats 6903240 (+0.05 in 2020, +0.13 in 2021, +0.19 in
  2022) and 3902004 (+0.25 in 2022, broken after) read too salty there, so they put oxygen-rich
  water on too dense a layer. Subtracting the drift lowers oxygen on 14.7 / 15.0 / 15.4 in 2020-2024 by
  9 / 6 / 3 umol/kg. The rise stays, also without these floats.
- The oxygen sensors do not make it either: scaled to equal saturation at the surface the periods give 112, 114, 177 and 208 on 14.7.
- By period, with separate terms for place and month, drift removed. Oxygen in umol/kg; each float counts
  less the more profiles it has, so levels differ from the table above:

  | | 2010-14 | 2015-19 | 2020-24 | 2025-26 |
  |---|---|---|---|---|
  | O2 on 14.4 / 14.7 / 15.0 / 15.4 | 163 / 111 / 62 / 17 | 202 / 113 / 57 / 15 | 247 / 173 / 92 / 30 | 266 / 208 / 124 / 47 |
  | Salinity at 10 m | 18.09 | 18.31 | 18.60 | 18.79 |
  | Depth of salinity 19.0 / 20.5, m | 66 / 108 | 66 / 106 | 56 / 99 | 49 / 96 |
  | Coldest water, degC | 7.82 | 8.11 | 8.55 | 8.68 |

  2025-26 rests on 4 oxygen floats, one of which reads up to 9 in sulfidic water; it is not used in any fit.
- Density of the water at 10 m from January to March, sigma-t, all floats:

  | | 2011 | 2012 | 2013 | 2014 | 2015 | 2016 | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 | 2024 | 2025 | 2026 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Median | 13.88 | 14.22 | 14.10 | 13.91 | 14.02 | 14.10 | 14.36 | 14.05 | 14.22 | 14.26 | 14.22 | 14.42 | 14.31 | 14.21 | 14.35 | 14.43 |
  | Densest tenth | 14.11 | 14.43 | 14.22 | 14.06 | 14.30 | 14.30 | 14.50 | 14.40 | 14.38 | 14.41 | 14.50 | 14.65 | 14.70 | 14.47 | 14.59 | 14.63 |
  | O2 on 14.7 | - | - | 126 | 109 | 99 | 95 | 149 | 136 | 128 | 134 | 148 | 200 | 214 | 178 | 194 | 236 |

- Over 2013-2026 (14 years) oxygen on 14.4 / 14.7 / 15.0 / 15.4 correlates with the densest tenth at 0.97 / 0.86 / 0.78 / 0.72 and with
  the cold content at -0.20 / -0.22 / -0.31 / -0.44. Both rise over time, which alone gives some
  correlation; for the changes from year to year on 14.7 it is 0.68 with the density and 0.64 with the cold.
- The stock above 20 umol/kg did not rise: 15-20 mol/m2 in every year since 2013 with more than 12 casts, without a trend. The layers moved up into the ventilated water; the sea did not gain oxygen.

## Was the oxygen drop after 1996 real?

Our archive holds nine deep oxygen casts for 1997-2009, all of 2001 and from
the south-west, so other evidence was used:

- Oxygen on sigma-t 15.4, read off Fig. 6 of Konovalov et al. (2005,
  Oceanography 18(2)): 60-67 uM in 1994-1995, 22 in 2001, 36 in 2003.
- Masevich & Konovalov (2022, doi 10.22449/0233-7584-2022-1-89-104):
  2010 had the lowest oxygen of 1980-2019, from a data bank of their own.
- Temperature on sigma-t 15.4, yearly means of the archive casts
  (605, 82, 84 and 345 casts): 7.48 degC in 1994, 7.96 in 2001, 8.04 in
  2005, 8.37 in 2011. The same water lost cold and oxygen together.

So the drop is real, and most of it came before 2001.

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
