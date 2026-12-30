# Project documentation and decision log

This document records what this project is, how it got here, and —
most importantly — **every significant decision taken, why, what the
alternatives were, and what the consequences are**. It is the place
to look before changing anything: several choices that look arbitrary
in the code are deliberate, and a few known imperfections are
documented here rather than silently "fixed".

Companion documents: `README.md` (build/run/commands),
`docs/PHYSICS.md` (equations, parameters, validation anchors,
limitations). This file covers design rationale and history.

---

## 1. What the project is

A simulator of the Black Sea's anoxic deep water: two coupled 1-D
columns (the shallow, Danube-fed NW shelf, 0–80 m, and the 2,200 m
deep basin) with seasonal forcing, density-dependent vertical
mixing, an explicit nitrogen/phosphorus cycle, Martin-curve particle
export, redox chemistry (nitrification, denitrification/anammox,
sulfate reduction, sulfide oxidation), a Bosphorus inflow plume,
sediment fluxes, and parameterised Rim-Current exchange between the
columns.

Deliverables, all from the same Rust core:

- `black-sea.exe` — command-line interface (run / timeline /
  compare / ensemble / history-match / validate / gui).
- `black-sea-gui.exe` — double-clickable GUI (see D19).
- A library (`black_sea` crate) for embedding the physics.
- A web "space" version with a JavaScript port of the same physics
  (separate artifact, same parameters; see D16).

Design philosophy, set by the project owner at the outset: start
with a simple, analytically anchored core; keep a validation anchor
against observations at all times; expand toward research-grade
complexity only where the added process changes the answers.

## 2. Chronology (2026-12-14)

The project was built iteratively in one day, each step chosen
explicitly before the next began:

1. **Idea selection.** From a large list of candidate simulators,
   the Black Sea anoxic sea was chosen for originality (no common
   toy model exists), a clean validation anchor (chemocline depth,
   H2S inventory), and expandability.
2. **Web prototype.** Single-column O2/H2S diffusion-reaction model,
   then in sequence: seasons + winter convection; NW-shelf vs
   deep-basin transect; 1950–2100 timeline with three futures;
   Rim Current / eddy transport; shipwrecks/archaeology layer;
   side-by-side comparison of the three futures.
3. **Full web space.** The prototype became a revisitable page.
4. **Physics upgrade + Rust port (v0.2.0).** EOS-80 density,
   N2-suppressed Kz, implicit diffusion, convective adjustment,
   Garcia & Gordon / Wanninkhof gas exchange, explicit nutrient
   cycle, redox ladder, Bosphorus plume — structured as this
   zero-dependency Rust project for offline Windows use, with a
   prebuilt static `.exe`.
5. **Sync back.** The improved physics was ported to JavaScript and
   replaced the web space's engine, parameters unretuned; verified
   to reproduce the Rust anchors exactly.
6. **Layout fix.** Seasonal status text in the space changed length
   between summer and winter and shifted content below it; fixed by
   reserving fixed heights (see D17).
7. **Parameter ensembles (v0.3.0).** Latin-hypercube uncertainty
   runs in both Rust and the space, identical sampling.
8. **Windows GUI + optional history matching (v0.4.0).** GUI exe;
   history matching added as an opt-in capability only, explicitly
   *not* applied to the ensemble by default (owner decision, D18).
9. **This documentation (v0.4.1).**
10. **Mn/Fe redox shuttle + DIC/pH (v0.5.0).** Six new tracers
    (Mn2+, MnO2, Fe2+, FeOx, DIC, alkalinity), carbonate solver,
    CO2 forcing per timeline path; see D22.
11. **WASM build (v0.6.0).** The browser space runs the Rust core
    compiled to WebAssembly; the JavaScript physics port is
    retired. See D23.
12. **Paleo mode (v0.7.0).** Holocene reconnection 10,000 BP to
    present, gradual vs catastrophic; see D24.
13. **Coast column + interannual variability + Mnemiopsis
    (v0.8.0).** See D25.
14. **Observed profile overlay + Danube load forcing (v0.9.0).**
    See D26 and docs/OBSERVED.md.
15. **Halocline repair (v0.10.0).** See D27.
16. **x-z section (v0.11.0).** Nine coupled columns NW shelf to Bosphorus; see D28.
17. **Grid + ring + chemistry + ecology + sediment + hydraulics + DA
    (v0.12.0).** See D29-D32.
18. **Paleo fix (v0.13.0).** Lake ventilation + carbonate drift; see D33.
19. **Science batch (v0.14.0).** Burial shape, streamfunction
    advection, Danube-plume grid, EnKF, coast detail; see D34.

## 3. Architecture map

```
src/
  config.rs      Params, Uncertain, scenarios, seasonal forcing,
                 1950-2100 timeline forcing
  grid.rs        non-uniform vertical grids, hypsometry
  eos.rs         EOS-80 sigma-theta, N2, Garcia & Gordon O2
                 solubility, Wanninkhof piston velocity
  state.rs       Column state + observed-style initial profiles
  physics.rs     Kz(N2), implicit diffusion, convective adjustment,
                 surface forcing, Bosphorus plume, Rim exchange
  biogeochem.rs  production, Martin-curve export, redox ladder,
                 sediment fluxes, PO4 scavenging
  model.rs       operator-split time stepping (dt = 2 days)
  diagnostics.rs chemocline, suboxic layer, CIL, inventories,
                 shipwreck preservation
  ensemble.rs    LHS sampling, parallel members, percentile bands,
                 Spearman sensitivities
  history.rs     optional history matching vs observed anchors
  gui.rs         localhost GUI server + JSON endpoints
  gui.html       embedded GUI interface (sliders, canvas charts)
  io.rs          CSV output
  main.rs        CLI
  bin/black-sea-gui.rs   GUI executable entry point
tests/validation.rs      check values, anchors, ensemble/history tests
```

Data flow per time step (`model.rs`, operator splitting):
surface forcing → Bosphorus plume → Rim exchange → implicit
vertical diffusion → convective adjustment → biogeochemistry.

Units throughout: concentrations µmol/kg (≈ µM), temperature °C,
salinity PSU, rates per year unless a name says otherwise, depth
positive down.

## 4. Decision records

### D1. Two 1-D columns, not 3-D circulation
- **Context:** The science questions (chemocline depth, shelf
  hypoxia, futures, uncertainty) are vertical-structure questions.
  A 3-D model would need bathymetry, boundary conditions and
  calibration far beyond a vibe-coded project's validation budget.
- **Decision:** Shelf column + basin column, horizontal processes
  parameterised (Rim exchange, nutrient retention/export, eddy Kz).
- **Consequences:** Runs in ~1.5 s per 150 years; every parameter
  is inspectable; spatial patterns (which coast hypoxias first)
  are schematic and documented as such. This is the project's
  central, accepted limitation.

### D2. Non-uniform grids
- Basin 5 m cells to 300 m (chemocline/CIL resolution), 25 m to
  1,000 m, 100 m to 2,200 m; shelf uniform 2 m to 80 m.
- **Alternative:** uniform 5 m everywhere (440 cells) — 5× cost
  for no diagnostic benefit in the abyss.
- **Consequence:** Diagnostics that scan cells (chemocline) have
  5 m quantisation in the depth range that matters.

### D3. Operator splitting, dt = 2 days
- Processes applied sequentially per step; diffusion implicit.
- **Alternative:** fully coupled implicit solve — much more code,
  marginal accuracy gain at these rates.
- **Consequence:** Splitting error exists but is small against
  seasonal timescales; dt is fixed, not adaptive, for
  reproducibility across implementations (Rust/JS parity, D16).

### D4. Implicit (backward-Euler) diffusion, Thomas algorithm
- Unconditionally stable at any Kz (mixed-layer Kz ~2.5e-4 m2/s
  would force explicit dt of minutes), conservative, no-flux
  boundaries.
- **Optimisation decision:** one Thomas factorisation shared by
  all seven tracers per column per step (matrix depends only on
  grid/Kz/dt); bit-identical results, ~7× less factorisation work.

### D5. Kz from microstructure literature, suppressed by N2
- `Kz = (0.8e-6 + 1.3e-5 exp(-z/70)) / (1 + N2/6e-5)` m2/s, from
  Gregg & Yakushev (2005) / Zatsepin et al. (2007) ranges
  (~10^-5 in the CIL, 1–4×10^-6 below), plus mixed-layer and
  Rim-eddy terms.
- **Alternative:** hand-drawn diffusivity profile (the web
  prototype's approach) — rejected in the physics upgrade because
  it cannot respond to stratification changes under warming.
- **Consequence:** Warming shoals the chemocline through physics
  (stronger N2 → less mixing), not through a tuned knob. Kz scale
  is also the single most uncertain parameter, hence its wide
  ensemble range (D14).

### D6. EOS-80 density; convective adjustment forms the CIL
- Sigma-theta from Millero & Poisson (1981); static instability
  mixed pairwise until stable. The Cold Intermediate Layer is an
  emergent result of winter cooling + adjustment, not prescribed.
- **Optimisation decision:** density snapshot semantics preserved
  exactly while refreshing only mixed cells between sweeps;
  verified bit-identical output, ~2.3× overall speedup together
  with D4.
- **Known quirk, deliberately left:** surface heat/freshwater
  forcing distributes over a mixed-layer depth computed with
  default mixing (`physics.rs::surface_forcing`), while the Kz
  mixed-layer term uses the actual mixing parameter. Changing
  this would shift validated behaviour; it is recorded here so a
  future change is made knowingly and re-validated.

### D7. Gas exchange: Garcia & Gordon + Wanninkhof
- O2 solubility Garcia & Gordon (1992) combined fit; piston
  velocity Wanninkhof (2014) with seasonal wind (6–9 m/s).
- **Alternative:** fixed saturation relaxation (prototype) —
  rejected; solubility's temperature/salinity dependence is part
  of the warming response.

### D8. Explicit nutrient cycle; bulk production law
- State includes NO3, NH4, PO4. Production is Monod-limited
  (DIN, PO4), light-attenuated, temperature-dependent,
  spring-bloom boosted; no explicit phytoplankton/zooplankton
  biomass.
- **Rationale:** Nutrient limitation is what makes Danube load a
  meaningful lever; explicit plankton would add poorly constrained
  parameters without changing scenario ordering.
- River N:P ≈ 8 (Danube is P-rich vs Redfield); regeneration at
  Redfield C:N:P = 106:16:1, O2:C = 138:106.

### D9. Martin-curve export with pycnocline accumulation
- Export fraction 0.45 (shelf) / 0.50 (basin); flux
  F(z) = F50 (z/50)^-b, b = 0.62 nominal, remineralisation
  -dF/dz, enhanced ×(1 + 1.9·Gaussian at 125 m) for particle
  accumulation at the pycnocline.
- **Consequence:** The O2 demand maximum sits at the chemocline,
  which is where the real suboxic layer is maintained. b is an
  ensemble parameter (0.45–0.85) and the second-strongest control
  on chemocline depth (rho -0.47).

### D10. Redox ladder partitioned by oxidant availability
- Remineralisation splits aerobic / denitrification / sulfate
  reduction by smooth Monod-style fractions of O2 and NO3, rather
  than hard thresholds — avoids numerical chattering at the
  interface and produces a finite suboxic layer (~10 m).
- Plus nitrification, anammox, sulfide oxidation by O2 and by
  nitrate, sediment fluxes, PO4 scavenging (simplified Fe shuttle).
- **Explicitly excluded:** Mn/Fe shuttle dynamics, DIC/alkalinity/
  pH. Recorded as limitations, not oversights.

### D11. Bosphorus inflow as a diluted plume relaxation
- Observed lower-layer inflow ~310 km3/yr, S≈38.5 (Ünlüata et al.
  1990); what intrudes into the interior is entrained/diluted
  (T 9.3 °C, S 23.05). Modelled as depth-dependent relaxation
  toward plume properties (deep + upper intrusion), giving
  several-century deep renewal.
- **Alternative:** explicit inflow/outflow volume fluxes — needs
  a sea-level/continuity closure the column model doesn't have.
- **Consequence:** Deep T/S are anchored by construction; the
  bosphorus slider scales renewal rate, not salt budget directly.

### D12. Rim Current as parameterised exchange + nutrient routing
- Approximately volume-conservative shelf↔basin exchange
  (shelf:basin volume ratio 0.18), nutrient retention factor
  (weak Rim traps Danube nutrients on the shelf; strong Rim
  exports them), eddy Kz across the chemocline, CIL spreading.
- **Consequence:** The Rim slider produces the real trade-off:
  stronger Rim → better-oxygenated shelf, more export to the
  basin, slightly higher deep H2S. Verified monotonic in tests.

### D13. Stylised timeline forcing, three futures
- Shared history: nutrient load 0.55× (1950) → 2.4× peak (1988)
  → 1.0× (2025); warming -0.9 → +0.6 °C. Futures diverge in load
  and warming; warming also weakens mixing. Shape from the
  literature; explicitly **not** a data-assimilated hindcast, and
  labelled as such in every UI.
- September sampling for all headline diagnostics (worst shelf
  hypoxia season; consistent across CLI, GUI, space, ensembles).
- Shipwreck preservation: O2-dependent decay; anoxic = pickled.
  Positions schematic; the deep Greek merchant wreck (~400 BCE,
  ~2,000 m) is a real Black Sea MAP discovery.

### D14. Ensembles: Latin hypercube, 9 parameters, seeded
- Parameters and ranges in `docs/PHYSICS.md`. Log-uniform for
  scale parameters spanning factors (Kz 0.35–2.8, sediment
  0.5–2.0, …), uniform for offsets/exponents.
- SplitMix64 RNG implemented in-tree (zero crates, D15); LHS
  stratification; seed 42 default; same seed + member count =
  identical ensemble on any machine, any thread count (members
  collected by index). Members run in parallel via std threads.
- Outputs: p10/median/p90, hypoxic-member fraction, yearly bands,
  Spearman sensitivities (rank correlation chosen over Pearson:
  monotonic, robust to the shelf-O2 floor at zero).
- **Honesty decision:** ranges are judgement-based plausible
  ranges, not posteriors; bands are parameter uncertainty only.
  This caveat is printed in CLI docs, GUI and space, not buried.
- Identity uncertainty reproduces the deterministic model
  bit-for-bit (tested) — ensembles perturb forcing/parameters,
  never the code path.

### D15. Zero external crates; offline-first
- Everything (RNG, JSON, HTTP server, threading, CSV) is std-only.
- **Rationale:** The owner requirement was an offline Windows PC.
  Zero crates means `cargo build --offline` always works, no
  supply-chain surface, single static exe (~0.7 MB).
- **Consequences:** Hand-rolled JSON parsing in the GUI server
  (acceptable: our own client is the only caller; inputs clamped),
  no egui/eframe GUI (see D19), no serde.

### D16. Rust is the reference; JS port must match, not retune (superseded by D23)
- The web space runs a JavaScript port with parameters copied
  unretuned and the identical LHS/SplitMix64 sampler, so ensemble
  members match between space and Rust. Identity-parameter anchors
  verified equal (chemocline 132.5 m, bottom H2S 308, CIL
  7.47 °C at 72.5 m).
- **Consequence:** Any physics change lands in Rust first, is
  validated there, then ported. Numbers quoted from the two
  implementations are interchangeable; earlier web-prototype
  numbers (pre-upgrade) are not, and must not be mixed.

### D17. Layout stability in UIs
- Dynamic text (season notes, stats, progress) lives in
  reserved-height containers with tabular numerals, after a real
  bug where summer/winter wording shifted page content.
- Applied in the space and the GUI design; verified by measuring
  heading positions across seasons at desktop/mobile widths.

### D18. History matching is opt-in, never default
- **Owner decision (explicit):** do not constrain the ensemble
  against observed anchors by default; add the possibility.
- Implementation: implausibility metric with explicit
  structural-discrepancy sigmas, NROY retention (default cutoff
  I < 3), optional wave-2 refocusing inside the retained box.
- Verification run (64 members, seed 42): retained 62/64 at
  I < 3 — with these discrepancy allowances the anchors barely
  constrain parameters (only the 1988 shelf-O2 anchor rejected
  anyone); cutoff 2 retains 7/64. Reported as-is; tightening is a
  judgement call about discrepancy, so the knob belongs to the
  user. Retained ≠ probable; this is stated wherever it appears.

### D19. GUI = embedded localhost web interface in the exe
- `black-sea-gui.exe` serves the UI from 127.0.0.1 (free port by
  default, `--port`, `--no-open`) and opens the default browser.
- **Alternatives considered:** native Win32 via raw FFI (zero
  crates possible, but unverifiable in the build environment and
  Windows-only); egui/eframe (violates D15 offline/zero-crate).
- **Decision rationale:** identical, testable GUI on any OS;
  single self-contained exe; computation stays in Rust; localhost
  only, no network exposure. Closing the console stops it.
- **Consequence:** Requires a browser on the PC (universal on
  Windows); a console window remains open while running. The exe
  is cross-compiled (mingw, static CRT) and, as of v0.4.0, not yet
  run on a physical Windows machine — first-run feedback pending.

### D20. Validation discipline
- `black-sea validate`: 300-year modern spin-up against observed
  anchors (chemocline 132 m vs 130–170 observed; O2@150 m ~0;
  bottom H2S 308 vs 350–400 — model biased low, documented;
  deep 9.0 °C / S 22.38; anoxic 88% vs ~90%; CIL 7.4 °C at 68 m;
  Sep shelf O2 129).
- 9 tests: EOS/solubility check values, modern anchors,
  eutrophication response, Rim flushing, LHS stratification +
  seeding, percentile/Spearman known values, ensemble spread +
  reproducibility, history-matching implausibility (deterministic
  member must not be ruled out by its own anchors).
- Optimisations must be bit-identical or re-validated (D4, D6);
  a bridge-segment interpolation bug during optimisation was
  caught exactly because timeline output changed (2025 shelf O2
  88 → 67) and fixed before delivery.

### D21. Packaging and versioning
- Zip contains full source, docs, `build-windows.bat`, and both
  prebuilt static exes. Semantic-ish versions: 0.2.0 physics/Rust,
  0.3.0 ensembles, 0.4.0 GUI + history matching, 0.4.1 docs.
- MIT licence (Cargo.toml). Edition 2021.

## 5. Reference results (for regression checking)

Deterministic, September: compare futures shelf O2 2099 —
Recovery 170, Middle 15, Fossil 1 µmol/kg; chemocline 132/118/102 m;
Roman wreck ~97% on all paths (only extreme ventilation threatens
it — a story that changed honestly when the physics improved).

Ensembles (seed 42): Sep-2099 shelf O2 median [p10–p90], hypoxic
fraction — Recovery (48) 149 [23–231], 15%; Middle (64) 23
[1–127], 69%; Fossil (48) 1 [0–10], 96–98%. Sensitivities
(Middle): shelf O2 ← sediment -0.69, Kz +0.46, mixing +0.36,
Rim +0.34, nutrient -0.20; chemocline ← Kz +0.84, Martin b -0.47.

History matching (64, I < 3): retained 62/64; retained bands ≈
all-member bands on every path (D18).

Performance: ~1.5 s CPU per 150-year member after optimisation;
64-member ensemble ~25 s wall on 4 unthrottled cores (minutes on a
throttled VM — member counts in UIs are labelled accordingly).

## 6. Known limitations and open questions

- No 3-D circulation, coastal upwelling, or isopycnal ventilation
  pathways (D1); no zooplankton/fish (D10); Mn(III), S0 speciation
  and surface CaCO3 precipitation not explicit (D22).
- Current misfits are listed in PHYSICS.md. The deep H2S
  inventory equilibrates on millennial timescales, so timeline
  runs show direction, not equilibrium.
- Timeline forcing stylised (D13); ensemble ranges judgement-based
  (D14); history-matching discrepancy sigmas are judgement calls
  that dominate the result (D18).
- Surface-forcing mixed-layer quirk (D6).
- GUI exe not yet verified on physical Windows (D19).
- Warming-offset sensitivity signs in ensembles (slightly deeper
  chemocline with warmer offset) are a model result via
  stratification/nutrient-entrainment pathways, not yet scrutinised
  against literature.

## 7. How to extend without breaking the decisions

1. New physics: implement in Rust, add/adjust validation anchors,
   run `cargo test --release` + `black-sea validate`, then port
   to the space with parameters unretuned (D16).
2. New uncertain parameter: add to `Uncertain` + `RANGES` with a
   stated rationale; identity must reproduce current behaviour
   (D14); mirror in the space sampler.
3. New anchor: add to `history::ANCHORS` with obs + discrepancy
   sigmas justified in the commit/PR text; check the deterministic
   member is not ruled out (D18, D20).
4. Any optimisation: prove bit-identical output on timeline +
   validate, or re-validate and update §5 numbers (D20).
5. Record the decision here. If a decision above is reversed,
   amend its record rather than deleting it.


### D22. Mn/Fe shuttle and carbonate system as prognostic tracers
- **Context:** The two documented chemistry gaps (D10). The Mn
  shuttle is the literature mechanism maintaining the suboxic
  layer; DIC/TA/pH adds the acidification dimension and two more
  strong validation anchors (deep DIC/TA are measured precisely).
- **Decision:** Six new tracers threaded through diffusion,
  convection, Rim exchange and the Bosphorus plume. Metal reactions
  follow Oguz et al. (2001) / Yakushev et al. (2007) stoichiometry
  with first-order-in-substrate rates; oxides sink implicitly
  (150/500 m/yr). Alkalinity bookkeeping is explicit per reaction
  (nitrification -2, sulfate reduction +2/H2S, metal oxidation -2,
  oxide reduction +2, etc.). Carbonate solver includes sulfide and
  ammonium alkalinity (Hiscock & Millero 2006); atmospheric CO2 is
  a scenario parameter (timeline 310 -> 430/600/850 ppm by path).
- **Alternatives:** Diagnostic pH from fixed TA profile (rejected:
  misses eutrophication-acidification coupling); adding metal/CO2
  parameters to the ensemble (deferred: keeps 9-parameter LHS
  parity with the space until the space port lands).
- **Consequences:** Existing anchors unchanged (chemocline 132 m,
  shelf O2 futures identical); new anchors pass (surface pH 8.19,
  deep DIC 4029/TA 4399, deep Mn2+ 9.4, MnO2 peak 29 nmol/kg at
  132 m vs ~50 observed). Fossil-path surface pH falls to 8.02 by
  2100 vs 8.30 Recovery. Runtime per member rises modestly
  (13 tracers vs 7). S0 fate and Mn(III) remain implicit.


### D23. WASM instead of a JavaScript port (supersedes D16)
- **Context:** Every physics change cost a second implementation
  plus parity verification (D16). The Mn/Fe + carbonate expansion
  (D22) made the JS port the bottleneck.
- **Decision:** Compile the Rust library to wasm32-unknown-unknown
  as a cdylib with hand-written extern "C" exports filling a static
  f64 buffer — no wasm-bindgen, preserving the zero-crate rule
  (D15). A small dependency-free JS wrapper (web/black-sea.js)
  turns buffers into objects; a generated base64 embed allows
  single-file pages. Ensembles are chunked per member
  (bs_member) for progress/cancel; history matching remains
  opt-in (D18).
- **Consequences:** Browser numbers are Rust numbers bit-for-bit
  (verified in Node against `black-sea validate` and `compare`);
  parity maintenance is dead. Costs: ~190 KB wasm (~254 KB
  base64), single-threaded execution in the browser, and a buffer
  protocol that must be versioned with care (layouts documented in
  src/wasm.rs and docs/WASM.md). The JS physics engine in the
  space is deleted, not kept as fallback.


### D24. Paleo mode and long-run numerics
- **Context:** Deep H2S/DIC inventories equilibrate over millennia;
  the modern spin-up initialises them from observations rather than
  explaining them. The reconnection is also the basin's origin
  story and has a dated validation anchor (anoxia/sapropel onset
  ~7.5-7.8 ka BP).
- **Decision:** Stylised forcing tables by age BP (inflow, surface
  salinity, nutrient burst, climate, lake ventilation via kz_scale),
  lake initial state, gradual vs catastrophic variants, sapropel
  burial proxy (export x preservation). Sulfate reduction scales
  with salinity^2 (lake sulfate limitation) — without it the lake
  goes euxinic before reconnection, contradicting the record.
  Surface salinity became a Params field (default modern, so all
  existing modes are unchanged). CaCO3 precipitation above
  Omega_arag 3 added as the millennial alkalinity sink.
- **Numerics:** dt = 30 days for paleo; biogeochemistry subcycles
  at <=5 days in all modes (explicit nutrient caps are dt-sensitive;
  at dt = 15 days production collapsed). Modern anchors re-verified
  unchanged after subcycling.
- **Consequences:** Gradual onset ~7.3 ka BP vs observed
  7.5-7.8 ka; present-day paleo equilibrium is pre-industrial-like
  (chemocline 182 m, deep DIC 3598) rather than identical to the
  modern spin-up — documented, not tuned away. A paleo run is
  ~15-75 s depending on CPU; browser/GUI callers must show progress.


### D25. Third column, stochastic years, comb jellies
- **Coast:** ColumnKind enum (Basin/Shelf/Coast) replaces the
  shelf bool; exchange generalised with strength/volume-ratio.
  Coast exchange kept weak enough that modern anchors are
  unchanged (chemocline 132 m, shelf O2 129). The architecture now
  genuinely supports N columns.
- **Variability:** opt-in, seeded, amplitude 0 = bit-identical
  deterministic (regression safety). Year factors redrawn each
  January; ensemble members get independent weather.
- **Mnemiopsis:** export-fraction grazing release + anchovy index;
  timeline carries the invasion history, scenarios default to 0 so
  validation anchors are untouched. Parameters acknowledged mushy.


### D26. Observed data: composite profile, load-based forcing
- **Profile:** digitised composite from published Knorr 1988/2001
  and Yakushev values, explicitly not a single cast; sources and
  uncertainties in docs/OBSERVED.md. Model RMSE (300-yr spin-up):
  O2 18, H2S 31, T 1.2, S 1.5 umol/kg/degC/PSU. The overlay exposes
  a real model weakness: the halocline is too weak/deep (S 18.9 vs
  observed 21.3 at 100 m) even though O2 structure matches well.
  Recorded, not hidden; fixing it is future physics work.
- **Danube loads:** timeline nutrient index anchored to published
  emissions history (N 400->900, P 40->>100 kt/yr, post-1990
  collapse) instead of a stylised curve; peak index 1.85 (1988)
  vs 2.4 before. Compare Sep-2099 shelf O2 becomes 170/15/1.
  Gauged river-mouth series pre-1990 are patchy; this is an
  emissions-weighted index and is labelled as such.


### D27. Halocline repair
- **Problem (exposed by D26 overlay):** salinity RMSE 1.54, S at
  100 m 18.9 vs observed 21.3 — halocline too weak/deep, while O2
  matched. Three coupled causes: freshwater relaxation distributed
  over the whole winter mixed layer; plume salt flux too weak at
  100-200 m; no lateral O2 supply, so any sharper halocline
  starved the oxycline (chemocline shoaled to 98 m in trials).
- **Fix:** (1) salinity relaxation confined to upper half of mixed
  layer; (2) plume physical (T/S) relaxation 4x chemical rate —
  salt/heat conservative along plume path, O2/reduced species
  consumed en route; upper intrusion strengthened (0.003/yr at
  140 m); (3) peripheral ventilation: Rim-eddy lateral O2 intrusion
  into basin at 60-150 m (observed suboxic O2 intrusions, Glazer
  et al. 2006), rate 0.030/yr at 90 m scaled by Rim strength;
  (4) Kz N2 suppression strengthened (6e-5 -> 3e-5) with higher
  base; abyssal sediment H2S source 2.5 -> 4.0.
- **Result:** salinity RMSE 1.54 -> 0.68 (S100 20.9 vs obs 21.3),
  O2 RMSE 18 -> 21 (slightly worse, honest trade), chemocline
  138 m, 13/13 anchors pass, compare Sep-2099 shelf O2 167/14/1,
  chemocline 152/138/122. Deep H2S still ~308 vs obs ~390.


### D28. 2-D vertical section
- **Decision:** separate Section configuration (9 nodes: Danube
  shelf, NW shelf, Varna offshore, W slope, basin centre, S basin,
  Anatolian slope, Bosphorus approach/sill) reusing column physics;
  conservative lateral exchange at matching depths; Bosphorus plume
  applied basin-wide weakening northward. The 3-column Model is
  untouched, so no existing result can regress.
- **Rejected after testing:** prescribed Rim advection u(z) — a
  uniform velocity violates volume continuity where bathymetry
  shallows and piles tracers up at slope nodes (salinity hit 40,
  DIC 6000 in trials). Lateral exchange carries the coupling until
  a continuity-satisfying streamfunction is implemented.
- **Result (60 yr modern):** chemocline 108-128 m along section,
  shelf bottom O2 120-151, Varna offshore bottom O2 ~1 (120 m node
  sits in the chemocline), centre bottom H2S 304. Eutrophication
  (nutrient 2.3): Danube shelf O2 6, chemocline shoals to 92-108 m.


### D29. Lat-lon grid and ring configurations
- Grid2d: 10x7 columns, stylised bathymetry, conservative diffusive
  neighbour exchange (boundary-enhanced), dt 5 d. Hypoxic NW-shelf
  area metric (cells <=90 m, western half, bottom O2<60; cell
  ~6,400 km2 so the metric is coarse): modern ~6,400 km2, sustained
  eutrophication far above the observed 30,000 km2 peak — the grid
  shelf hypoxia is too spatially uniform. Circulation is
  prescribed/diffusive, not momentum-resolving (pretty-but-hollow
  risk accepted and labelled).
- Ring: 8 coastal nodes + centre, alongshore exchange; coastal
  heterogeneity emerges (Caucasus/Crimea hypoxic-prone, Bosphorus
  ventilated).

### D30. Sulfur speciation, methane, zooplankton/diatoms, sediment
- Tracers now 17/column: + S0 pool (partial sulfide oxidation,
  cryptic re-reduction), CH4 (sediment methanogenesis, aerobic +
  anaerobic oxidation), Si (diatom uptake, dissolution, Danube
  input), zooplankton (logistic seasonal growth, Mnemiopsis
  cropping; grazing lowers export, diatoms raise it).
- Deep H2S bias largely fixed: bottom H2S 374 umol/kg (obs
  350-400), chemocline 122 m, 13/13 anchors pass. Anchovy index
  now follows modelled zooplankton (modern 0.79, Mnemiopsis
  outbreak 0.01).
- Reactive sediment pools (sed_c/sed_p/sed_fes): deposition from
  export, decay, hypoxia-enhanced P release (internal loading),
  FeS burial; sapropel = sed_c accumulation under anoxia.

### D31. Bosphorus hydraulics
- Exchange factor = (width/700)*(sill/35)^1.5*sqrt(g'/g'_modern),
  maximal-exchange scaling; modern geometry = 1.0 exactly, so all
  prior results unchanged. Open/closed strait scenarios now change
  geometry, not just a multiplier. CLI --sill/--strait-width.

### D32. Data assimilation (nudging)
- Newtonian relaxation toward composite observed profile, tau
  configurable. 60 yr, tau=30 d: O2 RMSE 26.6 -> 14.1, salinity
  0.75 -> 0.18; mean |O2 increment| 42.7 umol/kg/yr is the
  model-bias diagnostic. No covariance/adjoint — workflow demo,
  not research-grade DA.


### D33. Paleo onset + long-run drift fix
- Bugs: lake constructors inherited modern CH4/S0; AOM lacked the
  sulfate (salinity) gate every other sulfate path has.
- Structural: winter mixed-layer depth now deepens strongly in the
  freshwater/brackish phase (4C density-maximum convection, no
  halocline cap), vanishing at modern surface salinity — modern
  results bit-identical in structure, anchors 13/13.
- Deep carbonate compensation (slow precipitation below 500 m
  when omega_arag > 1.15) + stronger MnCO3 cap: 10-kyr deep
  DIC/alk 3713/4305 (was clamped 6000/7000), deep pH 8.12 <
  surface 8.23, deep Mn2+ 10.2 (was 15.7).
- Result: gradual onset ~7,399 BP, catastrophic ~7,599 BP
  (observed ~7,500-7,800); present chemocline 188 m.


### D34. Science batch: burial, advection, grid plume, EnKF, coast
- Sediment internal P loading gated by salinity (marine Fe-P
  feedback); burial index preservation-weighted (anoxic fraction
  squared). Paleo burial: lake 0.39, sapropel peak 4.69 at
  ~7.0 ka, present ~0.9; onset unchanged 7,399 BP.
- Continuity-satisfying streamfunction advection in section
  (per-node zero depth-integral velocity) and grid (cyclonic gyre
  psi, depth-mean removed). No tracer pile-up; section chemocline
  98-118 m, grid hypoxic area modern 0, nutrient 1.6 -> 44,800,
  2.3 -> 64,000 km2 (still overshoots observed 30,000 peak).
- Grid Danube plume: per-cell nutrient factor decaying from delta.
- EnKF: stochastic, depth localisation 150 m, yearly cycles.
  24 members/20 yr: O2 RMSE 39.4 -> 22.6, sal 0.87 -> 0.27.
- Bulgarian coast: Kamchia spring + wastewater summer tourism
  peak + Varna Lake late-summer outflow seasonality.


### D35. Performance pass
- Carbonate bisection 50 -> 28 iterations; deep CaCO3 solve skipped
  when alkalinity too low for supersaturation; shared oxygen-
  inhibition exponentials in biogeochemistry (one exp/cell);
  Thomas solver scratch reuse (no per-field allocation).
- 300-yr modern run CPU 16.9 s -> 12.9 s on the throttled VM
  (~24% faster), anchors unchanged (chemocline 122 m, shelf
  Sep O2 92). dt 2 d -> 4 d tested and rejected: shelf O2
  92 -> 81 (explicit nutrient caps are dt-sensitive).
- WASM built with simd128.


### D36. Grid hypoxic-area metric + plume decay
- Observed dead zone: 3,500 km2 (1973), 30,000 (1978), ~40,000
  peak by 1990 (Zaitsev 1993) — earlier captions understated peak.
- Metric: NW-shelf cells only, fractional wet area for coastal
  cells. Danube plume nutrient decay anisotropic (1.9x faster
  southward; plume trapped on NW shelf by Rim front).
- Result at historical peak load (nutrient 1.85, 40 yr): hypoxic
  area 32,640 km2 vs observed ~40,000 peak; Bulgarian-coast cells
  bottom O2 189-220 (no longer hypoxic); modern 0 km2.


### D37. Varna Lake + Kamchia coupled boxes
- Varna Lake: brackish lagoon box (NO3/PO4/salinity/O2 state),
  wastewater summer tourism peak + spring agriculture input,
  canal exchange with coast strongest late summer, internal
  recycling/denitrification. Modern lake DIN 23, O2 206;
  eutrophication DIN 52, O2 187, coast bottom O2 31.
- Kamchia: catchment storage reservoir lagging/smoothing the
  spring flood pulse, DIN/DIP/silica to coast.
- Replaces seasonal coast load terms in biogeochemistry (small
  Burgas/diffuse base remains). Anchors 13/13, coast O2 182.


### D38. Shipwreck preservation explorer
- Wood decay O2-dependent (shipworm/microbes), H2S-inhibited,
  Q10 temperature; iron corrosion peaks suboxic (MIC).
- 8 wrecks (Sinop D/A, Ottoman, Sozopol, Varna Roman, Kiten
  Greek, WWII sub, deep trireme). Sinop D wood 98% at 325 m;
  shelf wrecks wood 0%. Preservation cliff 122-142 m (21% at
  128 m, 87% at 142 m for 1,500-yr wreck).
- CLI `wrecks`, GUI tab, WASM bs_wrecks + wrapper.


### D39. Emulator surrogate
- Quadratic ridge regression, 64 LHS training runs over nutrient/
  mixing/bosphorus/warming/rim box, 60-yr runs, parallel training.
- R2: chemocline 0.984, shelf O2 0.921 (threshold nonlinearity,
  RMSE 27), coast O2 0.997, bottom H2S 0.999, surface pH 0.996.
  log1p transform for O2 tested and rejected (R2 0.59).
- Coefficients in web/emulator.json, JS emulatorPredict() for
  instant sliders; extrapolation outside box flagged.


### D40. Parallel column stepping
- Grid cells (66) parallel per phase; paleo Model columns
  parallel at dt>=20 d; coupling sequential; bit-identical
  (hypoxic area 32,640 unchanged, anchors 13/13).
- Section (9 nodes, dt 2 d) stays sequential: thread-spawn
  overhead measured worse (sys 4.7 s). WASM sequential.
- Speedup scales with cores on desktop; this VM is 1.5 shared
  CPU so wall times here do not show it.


### D41. CI releases + tighter history matching
- GitHub Actions: ci.yml (test + validate on push/PR),
  release.yml (tag v*: Windows MSVC + Linux builds, WASM,
  packaged artifacts, GitHub release).
- History matching (still opt-in only): discrepancy sigmas
  tightened ~40%, anchors 9 -> 11 (added coast O2, surface pH).
  16-member check: retained set non-empty, ranges narrow
  (e.g. kz_scale median 0.68), Middle-road hypoxic 75% -> 89%
  retained. WASM buffer offsets updated for 11 anchors.


### D42. Parallelisation fix (audit correction)
- Main thread takes a share (was idle joining); strided block
  assignment balances deep/shallow grid cells (was 1.30x chunk
  imbalance capping grid ~6.2x); threads capped at 8.
- Paleo physics phases (diffusion+convection) parallel too,
  main thread on basin longest pole. Paleo ceiling still set
  by basin column share (~62% of cells).
- Bit-identical: anchors 13/13, chemocline 122, shelf Sep 92.


### D43. Realistic grid bathymetry
- Same 10x7 resolution, depths/coastline follow real sea:
  Crimea/Azov land NE, broad NW shelf, shelf break diagonal,
  western+eastern deep basins, narrow Anatolian shelf,
  steep Caucasus east, Bosphorus SW.
- Hypoxic-area caption re-measured under new bathymetry
  (40-yr grid runs, 2026-12-15): modern 0 km2, historical
  peak load (nutrient 1.85) 32,640 km2 — unchanged from D36.
  Bulgarian-coast (Coast-kind) cells at peak load: bottom O2
  210-225 umol/kg (was 189-220 under old bathymetry).


### D44. Place-based explorer
- 9 named real places (Danube delta, Odessa, Varna, Burgas,
  Bosphorus, Sevastopol/Crimea, Sinop, Batumi/Caucasus,
  central basin) with lat/lon/depth, mapped to nearest column
  kind + local nutrient factor; O2/H2S at place depth.
  CLI `places`, WASM bs_place. Mapping is approximate by
  design at column resolution, stated in UI.


### D45. Guided story mode
- 7 chapters lake->flood->anoxia->wrecks->eutrophication->
  recovery->futures, definitions in core (story.rs), CLI
  `story`, space tour steps panels/presets per chapter.


### D46. Game mode manage-the-sea
- 2025-2100, 5-yr turns, 10 policy points/turn across
  wastewater/fertiliser/fishing/Mnemiopsis control, exogenous
  warming +0.025 C/yr, seeded events, score from diagnostics
  (shelf/coast O2, anchovy, chemocline). Core game.rs,
  CLI `game` demo policy, WASM bs_game_new/turn stateful.


### D47. Virtual BGC-Argo float mode
- Deploy lon/lat, park/profile depth, 10-day cycles; prescribed
  cyclonic Rim-Current gyre + seeded eddy diffusion (land cells
  repel), profiles sample basin/shelf/coast column by grid kind.
- Reported T/S/O2/NO3/pH at Argo-like depths with optional seeded
  sensor noise (T 0.02, S 0.01, O2 3, NO3 0.5) and linear O2
  optode drift; chemocline estimated from reported O2 vs true;
  RMSE vs composite observed profile (basin cycles).
- Limits stated: prescribed drift, 3-column horizontal structure,
  noise/drift are assumptions. CLI `argo`, WASM bs_argo.

### D48. Paleo ensemble (unconstrained)
- LHS over the 9 uncertain parameters, applied RELATIVELY to
  time-varying paleo forcing (apply_relative) so the lake kz
  ramp survives; identity member = deterministic paleo exactly.
- Bands p10/p50/p90 for onset, present chemocline/H2S, burial
  max + timing; Spearman sensitivities. History matching NOT
  applied (opt-in only, standing rule); judgement ranges.
- Native parallel (strided, main thread works, cap 8); browser
  chunked per member bs_paleo_member with progress/cancel.
  CLI `paleo-ensemble`.


### D49. Report generator + scenario save/load
- One scenario format v1 (JSON + shareable URL query) in core
  scenario.rs, mirrored in web/black-sea.js; unknown fields
  ignored, values clamped to WASM ranges, defaults = modern.
- Report (core report.rs): self-contained HTML (inline SVG
  O2/H2S profile, diagnostics table vs observed references,
  embedded scenario JSON + query, caveats) and Markdown.
  CLI `report` / `scenario`; space: save/load/share-URL +
  download report from current sliders.
- 60-yr spin-up values differ from 300-yr validation anchors
  (e.g. bottom H2S 315 vs 362); spin-up stated in report.

## D50 — Bosphorus two-layer exchange dynamics (v0.25.0, 2026-12-21)

The strait itself is now modelled at daily resolution (`src/bosphorus.rs`,
CLI `bosphorus`, WASM `bs_bosphorus`, JS `bosphorus({...})`): maximal
two-layer exchange Q = 0.175 * W * sqrt(g') * H^1.5 (Farmer & Armi
scaling, g' from the Marmara-Black Sea salinity contrast) modulated by
barotropic forcing = sea-level-difference anomaly (seasonal + seeded
AR(1), mean +28 cm) + along-strait wind setup (seeded AR(1)). Positive
forcing chokes the lower layer (submaximal exchange, blocked at
~+38 cm equivalent, one-layer outflow); negative forcing chokes/reverses
the upper layer. Upper outflow carries exchange + seasonal freshwater
surplus. Modern calibration (10 yr, seed 42): upper 588, lower 311,
net 277 km3/yr vs published ~600/310/290 (Unluata et al. 1990);
interface ~25 m at sill; lower blocked ~4 days/yr, longest spell 6 d;
wind x2 -> 27 blocked days/yr, effective multiplier 0.94; sill 60 m +
width 1400 m -> lower 1398 km3/yr, multiplier 4.51. The run reports an
effective Params::bosphorus multiplier so strait states can drive the
basin model. Stylised: one sill section, prescribed stochastic sea
level/wind, no along-strait structure or Dardanelles coupling. Basin
physics unchanged; anchors unaffected.

## D51 — Dynamic Mnemiopsis-anchovy food web (v0.26.0, 2026-12-21)

Coupled zooplankton-anchovy-Mnemiopsis-Beroe ODEs (`src/foodweb.rs`,
CLI `foodweb`, WASM `bs_foodweb`, JS `foodweb({...})`), monthly RK4
1950-2100, replacing the prescribed Mnemiopsis index with dynamics:
nutrient-timeline food supply with spring bloom, historical fishing
mortality ramp, Mnemiopsis invasion (1982, crops zooplankton + anchovy
eggs), Beroe arrival (1997, specialist predator), winter-temperature
overwintering. Historical run: anchovy peak 1.05 -> trough 0.04
(crash ratio 0.04, 1988-2002), Mnemiopsis peak 0.95 in 1991, recent
anchovy 0.75 / Mnemiopsis 0.25 after Beroe. Counterfactuals: no
invasion crash ratio 0.63 (fishing alone); no Beroe recent Mnemiopsis
0.83 and anchovy stays crashed; no fishing crash ratio 0.25 and
recent anchovy 1.12. Reports effective Mnemiopsis index for the basin
model. Normalised biomasses; teaching model, not a stock assessment.
Basin physics unchanged; anchors unaffected.

## D52 — Sediment-core simulator (v0.27.0, 2026-12-21)

Paleo run -> synthetic deep-basin core (`src/sedcore.rs`, CLI `core`,
WASM `bs_core`, JS `core({...})`): depth-age from variable
sedimentation (faster in sapropel) + compaction, 1 cm layers,
bioturbation Gaussian smoothing suppressed by lamination (anoxic
sediment unmixed), proxy transfer functions TOC (burial x marine
factor), CaCO3 (E. huxleyi switch at surface sal ~11), pyrite
(bottom H2S), lamination (anoxic fraction), apparent 14C age with
reservoir offset (250 + anoxia/lake terms, ~900 yr modern).
Gradual default: 157 cm/10 kyr, Unit II onset 7,399 BP at 108 cm
(matches paleo anoxia onset), Unit I base 3,549 BP at 48 cm, TOC
max 6.5% vs modern 1.8%. Lake-phase TOC/unit require marine
salinity (paleo burial proxy runs high pre-reconnection; D48
caveat). Stylised transfer functions, not a fit to a named core.

## D53 — Storm / cold-air outbreak events (v0.28.0, 2026-12-21)

Episodic winter events (`src/events.rs`, CLI `events`, WASM
`bs_events`, JS `events({...})`; Model.events schedule, empty =
bit-identical baseline): Poisson outbreaks Nov-Mar, 3-10 d
triangular envelopes, surface cooling -4.5C x intensity and mixing
x(1+1.6 x intensity) at peak. Experiment: 40 yr spin-up, baseline
vs events September diagnostics. Default (6/yr, x1, seed 42,
realised 4.1/yr): chemocline +9.5 m, shelf Sep O2 +35, CIL -0.42C,
O2@100m +54 umol/kg, coldest winter SST 4.9C. Stormy (12/yr x1.6):
chemocline +36 m, shelf +101, CIL -1.51C. Episodic ventilation is a
first-order term the smooth seasonal cycle misses. Stylised event
statistics, seeded; not a reanalysis catalogue. Anchors 13/13
unchanged (events off by default everywhere else).

## D54 — Tipping points & hysteresis (v0.29.0, 2026-12-21)

Quasi-static ramp (`src/hysteresis.rs`, CLI `hysteresis`,
bs_hysteresis): nutrient 0.5->2.5->0.5, 11 steps x 8 yr holds,
September diagnostics. Result: shelf/coast O2 show almost no
hysteresis (loop width 2 umol/kg; hypoxia crossing up 1.20 vs
down 1.17) — shelf recovery retraces collapse — but chemocline
carries deep memory (loop 15.5 m; down-leg chemocline ~108-112 m
vs up-leg 112-132 m at same forcing, H2S inventory slow).
Warming ramp -1->+4->-1: no measurable hysteresis (0.5 m).
Loop width is hold-time dependent; stated in panel.

## D55 — Ventilation age tracers (v0.34.0 batch, 2026-12-21)
Passive CFC-12/SF6 diffusion tracer (src/agetracer.rs, CLI age,
bs_age): atmospheric histories, Kz profile with pycnocline
minimum. Default: CFC penetration 282 m, apparent age 28 yr at
100 m, >85 yr (unmeasurable) by 500 m — deep water centuries old,
consistent with published picture. Stylised Kz, not full TTD.

## D56 — Methane seeps & hydrate (v0.34.0 batch)
src/methane.rs, CLI methane, bs_methane. Hydrate stability top
625 m (observed seep/hydrate province ~700 m+); 800 m seep,
3 mm bubbles: 0.1% reaches atmosphere, 90% dissolved by 520 m;
200 m seep 4 mm: 14% reaches. Bubble dissolution model.

## D57 — Flood discrimination test (v0.34.0 batch)
src/floodtest.rs, CLI floodtest, bs_floodtest: gradual vs
catastrophic through sediment core; onset/TOC-width/14C-jump
discriminators vs bioturbation. Numbers in checkpoint.

## D58 — Danube plume dead-zone seasonality (v0.34.0 batch)
src/plume.rs, CLI plume, bs_plume: seasonal discharge pulse on
grid. Peak load (1.85, pulse 0.6): peak hypoxic 37,888 km2
(obs ~40,000 c.1990), mean 15,492, 5.4 months/yr above 10k.
Peak month early (May) vs observed late summer — stated caveat.

## D59 — Alkalinity enhancement (v0.34.0 batch)
src/alkalinity.rs, CLI alkalinity, bs_alkalinity: surface
dosing in full model. Dose 150 umol/kg/yr x30 yr at 600 ppm:
pH +0.035, omega +0.51, pCO2 -12 uatm, chemocline/shelf
unchanged. Default dose 120. Efficiency proxy crude.

## D60-D65 — Second six-item batch (v0.40.0, 2026-12-22)
Boyko: "Build them all, in order." D60 Azov/Kerch box (salinity
11.3 modern, 14.3 at Don 10, net Kerch out 26 km3/yr). D61 O2
budget audit (inventory drift = closure residual vs gross flux
proxies; proxies labelled, not term-by-term closure). D62
Noctiluca (mean 0.60 modern -> 0.76 peak load). D63 sea-level
strait feedback (dh +50cm: blocked 4.0->21.6 d/yr, lower
311->295). D64 particles (Varna source 71% beached, 48% BG
coast). D65 cold-event game (severity/freshwater, score /500).

## D66-D71 — Third batch (v0.46.0, 2026-12-22)
D66 interface regroup + guided tour (space). D67 sensitivity
tornado: nutrient/rim dominate chemocline (-5/+5 m per +20%),
mixing dominates shelf O2 (+20), CO2/mnemiopsis decoration for
these diagnostics. D68 fisheries quota game (quota .35 score
220, .8 score 196: overfishing loses). D69 carbon budget (DIC
delta -1.45 mol/m2/yr, pH 8.29). D70 Varna Lake detailed
(min bottom O2 203 modern, 155 at wastewater x2.5). D71
installer packaging; native Win32 GUI deliberately not a
separate implementation (drift risk), Inno Setup script in
installer/.

## D72 — Faster core (v0.47.0, 2026-12-23)
Depth shapes are tabulated once per grid and the carbonate solver uses
Newton steps.

## D73 — Bosphorus plume and mixing that conserve tracers (v0.47.0)
The old plume relaxed layers toward fixed values, which created and
destroyed salt, oxygen and carbon. It is now an entraining plume with
upwelling of the same volume. Convection merges unstable layers in one
pass. Hypsometry is tabulated. Paleo years are 12 whole months; they
used to add up to 10,678 years.

## D74 — Consistent redox bookkeeping (v0.47.0)
Oxygen, nitrogen, sulfur and alkalinity follow one stoichiometry, and P
quota varies with supply. Recalibrated against the same anchors: 13 of
13 pass. Known misfits are listed in PHYSICS.md; the
main one is a suboxic layer of 7 m against 20-40 m observed.

## D75 — Side models redone (v0.47.0)
Oxygen and carbon budgets sum every process and close to rounding
(D61, D69 used proxies). Particles follow a divergence-free gyre with
beaching (D64: Varna numbers there are obsolete). Sea level now raises
the inflow, 311 to 360 km3/yr at +50 cm; D63 had the sign wrong. The
plume year follows the calendar, so the dead zone peaks in August (D58
gave May). CFC/SF6 use real atmospheric histories (D55).

## D76 — Mnemiopsis, zooplankton, anchovy (v0.47.0)
Mnemiopsis mortality of 2.2 emptied the sea of zooplankton at any
level; it is 0.5 now, and zooplankton survives low production. The
anchovy index is normalised to the new values. Cold-event score counts
6 points per metre.

## D77 — Timelines settle first (v0.47.0)
Runs from 1950 began with a 175 m chemocline that fell to 145 m in a
few years, an artefact of the starting profile. They now settle for 30
years under 1950 forcing.

## D78 — Page rebuilt (v0.47.0)
Source split into web/src and assembled by build.py. Panels are grouped
in tabs, one at a time. The core runs in workers, so the page stays
responsive and every long run can be cancelled. All charts share one
toolkit: one unit per axis, legend, hover and keyboard values, data
table, light and dark theme.

## D79 — Local GUI serves the page (v0.47.0)
The GUI had its own older copy of eleven panels with stale text and
different forcing. It now serves web/index.html, and /tools holds the
four native-only tools (D18 still holds: history matching is opt-in).
The /api endpoints behind the removed panels are gone.

## D80 — Suboxic layer of observed thickness (v0.48.0)
Four causes made it 7 m: eddies added oxygen down to 140 m, a quarter of
anaerobic decay made sulfide even with nitrate present, MnO2 sank too
slowly, and elemental sulfur piled up and consumed oxygen. Fixing them
gives 22 m after 300 years, an oxycline within 15 umol/kg + 20% of the
composite, and an MnO2 peak of 40 instead of 300 nmol/kg. Oxides took up
phosphate below the sulfide onset, which pumped it upward; that is gone.
Nutrients start on the observed composite. The settings were chosen on
runs of 60 to 1,000 modern years and 5,000 preindustrial years, since a
fit to 300 years alone let the chemocline sink to 200 m later.

## D81 — No false uniform layer at 460-600 m (v0.48.0)
The deep plume limb began at 500 m at full strength and salinity, which
drove convection there. It now fades in over 300-800 m and is slightly
more diluted higher up. `validate` has three new checks: suboxic layer
14-40 m, MnO2 peak under 0.15 umol/kg, no uniform layer at 300-1500 m.
Timelines start from the modern structure with 5% less sulfide; the old
1950 profile left a trend that lasted past 2100. The paleo onset moves to
7,499 BP (observed 7,500-7,800), but the run ends with the chemocline at
201 m instead of 145 m. Gradual and catastrophic reconnection (D57) no
longer differ in the sharpness of the carbon rise, only in its peak.

## D82 — Checks on GitHub (v0.48.0)
Every push runs the tests, the paleo run, `validate`, the WebAssembly and
Windows builds, and a check that the generated page matches web/src.

## D83 — Deep stores that last 10,000 years (v0.49.0)
The paleo run ended with the chemocline at 201 m and a mean PO4 near 1
umol/kg. A budget showed two causes. Restoring PO4 alone moved the
chemocline by only 14 m, so both needed fixing.
- Carbon: the stronger pycnocline layer of D80 was normalised over the
  whole column and halved the flux to deep water, so sulfide and ammonium
  drained over millennia. It now takes its carbon from above 250 m only.
- Phosphate: supply was too small and burial too large. Oxides return
  97% (85%), the sulfidic bed 73% (about 25%), and iron-bound phosphate
  in the old lake mud (8 mol/m2) is released when sulfide reaches it.
The run now ends at 175 m with a mean PO4 of 3.6. The ignored paleo test
checks both. The modern state is retuned to keep the oxycline (particle
layer 106 m, eddy width 15 m); the cost is a thinner suboxic layer after
1,000 constant modern years (11 m instead of 17).
Making the plume sink sooner, to salt the deep water faster, was tried
and dropped: it put the chemocline at 220 m.

## D84 — One steady state for the modern and the 10,000-year run (v0.50.0)
With constant modern forcing the chemocline moved 158 -> 126 m between
years 300 and 1,000, while the paleo run ended at 175 m. Same causes:
phosphate piled up below the chemocline and leaked out of the basin, and
sulfide moved from 1,000 m up to 200-300 m. Settings were fitted to both
runs at once (modern years 60-2,000 and the present end of the paleo run).
- The deep mud's sulfide and methane no longer follow this year's river
  load. That coupling alone split the two runs' bottom H2S by 120 umol/kg.
- River particles supply phosphate independent of the nutrient slider.
- Oxides take up phosphate more slowly; nitrification is slower; Kz below
  the CIL is 2.5e-6 m2/s (1-4e-6 observed); more of the plume passes the
  halocline and its deep limb arrives without oxygen.
- Paleo surface salinity nears today's value at 4.1 ka (Mertens et al.
  2012), 900 years earlier. The core's Unit I now starts when the surface
  is as salty as today, not at 11, and lands at 3.4 ka (~3 ka observed).
Rejected: raising past river nutrients by half. It fitted slightly better
but put the preindustrial load above today's.
The 2-D section, map and ring lacked the eddy oxygen supply; they now
share it, and the section domes at 155 m instead of 90 m.

## D85 — Warm winters bring less oxygen down (v0.51.0)
At +3 C the chemocline moved by 1 m on warming alone and the oxygen stock
of the timeline stayed flat from 1955 to 2015, where measurements show a
fall of 44% (Capet et al. 2016). The eddy source below the CIL supplied
water at 245 umol/kg at a constant rate, however little cold water the
winters formed. The rate now follows the mean winter heat deficit against
8.35 C over winters that vary by 1.3 C (the spread the variable-weather
years already use); nothing changes at zero warming.
- A share of 30% is independent of winter, for the Rim Current eddies and
  slope exchange. Without it sulfide reaches 65-80 m within decades, which
  no source supports. The number is a judgement; see PHYSICS for its effect.
- Not done: tuning the response until it reproduces the full 1955-2015
  loss. That needs the open-basin eutrophication signal and the cold
  1985-1998 regime, which the smooth forcing does not contain.
- `mixing` still leaves this source alone, or the scenarios that lower
  mixing along with warming would count the same effect twice.
Also corrected: page figures left over from before v0.50 (plume areas,
base of Unit I, game score) and the Kz formula in PHYSICS.

## D86 — Measured winters and the oxygen loss of 1955-2015 (v0.52.0)
The timeline lost 3% of the basin's oxygen from 1955 to 2015; measurements
show 44%. Three causes, found by running each driver on its own:
- The warming was a smooth curve, without the cold winters of 1985-1998 or
  the mild ones since 2009. The timeline now takes the yearly cold content of
  Capet et al. (2020); winter mixing depth follows it as well.
- Oxygen below 50 m barely reacted, because particles used 3-13 umol/kg a
  year while the eddies renewed it within months. Dissolved organic carbon
  now adds the missing use (Konovalov et al. 2006), scaled with the river
  load. No separate exponent: the load index already triples like the
  measured production.
- After 30 years of settling the 1950 sea was still deepening by 14 m, which
  hid part of the later rise. It now settles for 100 years, in 5-day steps.
Result: 28.3 to 19.4 mol/m2 (-31%) and the 20 umol/kg limit from 141 to 110 m
(140 to 90 measured). The 30% winter-independent share of D85 is now 20%,
fitted instead of assumed.
- Not done: raising the oxygen use after 1990 to close the rest. The river
  load fell by 45% and nothing in the model or the sources used says by how
  much the open sea should have lagged behind it.
- Rejected: a 30 m depth scale for the dissolved carbon. It fits the record
  slightly better but the chemocline rises to 132 m in 1,000 years.
- Consequence: warming moves the chemocline much more than before (-26 m at
  +1 C after 60 years, was -7 m). The test bound for +3 C went from 95 to
  85 m, since the old one rested on the assumed share, not on data.
- The coastal ring lacked the eddy source on its deep nodes; added.

## D87 — Fit to the yearly oxygen record; no lag of the open sea (v0.53.0)
v0.52 was fitted to period means read off a figure. The yearly series behind
it is public (Copernicus Marine), so the fit now uses that, to 2021.
- Tested first: does the open sea feel the river load late? Its plankton
  and nitrogen (Mikaelyan et al. 2013) both imply about 9 years. With all
  settings fitted on 1955-1996 only, the lag halved the error of 2001-2021.
  But those early years hold almost no mild winters, so they cannot fix how
  much the sea depends on winter; the model without a lag failed for that
  reason. Fitted on all years, with the modern profile and the 1,000-year
  redoxcline as conditions, it beats the lag (misfit 317-347 against
  376-392; v0.52: 509). The lag is not used.
- Changed instead: the dissolved carbon reaches deeper (33 m), the eddy
  renewal is broader (58 +/- 31 m), and 8% instead of 20% of it goes on
  without cold winters. Loss 1955-2015: 38% (31% before, 44% measured).
- The 33 m depth scale was rejected in D86 because the chemocline then rose
  too far in 1,000 years. With the weaker, broader renewal it stays at 139 m.
- Several settings fit slightly better (304 against 344 here) but sit at the
  edge of the searched range and give the strongest warming response; a
  middle one was taken.
- Test bounds changed: chemocline at +3 C from 85 to 70 m, oxygen lost at
  +3 C from 12 to 13.5 mol/m2. Neither rests on a measurement. The settings
  that fit the record put the first at 68-82 m; those above 85 m fit worse.
- Consequence: 2099 chemoclines of 129, 83 and 63 m (138, 99 and 84 before).

## D88 — The sulfide jump of 2018-2020 is stated, not tuned away (v0.53.0)
The chemocline rises 18 m in two years. Part of it is the 5 umol/kg limit
crossing a flat stretch of the profile, part is the end of the nitrate
barrier. Cruises confirm the nitrate loss but find sulfide fixed to its
density surface, which itself rose; the model has no such rise.
- Not done: a new threshold. Any limit between 3 and 6 umol/kg jumps, only
  in another year.
- Not done: slower sulfate reduction in the suboxic layer. It softens the
  jump by about a third, hardly changes 2099, and needs two settings no
  measurement supports.
- Superseded by D89.
- Next step if this is taken up: let the halocline rise as observed, and
  correct the too weak H2S gradient at 120-200 m.

## D89 — Measured salinity, and density layers that rise (v0.54.0)
Asked to let the density layers rise as cruises observe. The casts of the
World Ocean Database showed a larger fault first: the salinity profile the
model was tuned to was wrong (21.3 at 100 m, measured 20.0), so sigma-t 16.2
lay at 77 m instead of 142 m.
- Refitted: diffusion, plume, dissolved carbon and eddy renewal, against cast
  means of T, S and O2 and the yearly oxygen record, with a 1,000-year hold as
  a condition. No test limit was loosened; the two for +3 C are tighter again.
- The rise is prescribed, not computed. Its cause (less fresh water, a
  saltier upper layer, winter mixing) is not settled, and with a fixed cause
  the model could not be checked against the sulfide.
- Vertical motion instead of a relaxed salinity: it carries every tracer, so
  sulfide and nitrate rise with their layer, as measured.
- After 2022 the depth is held. Extending the trend would be a guess with a
  large effect.
- Result: sulfide stays near its density (16.0-16.2) up to 2018, the jump of
  D88 is gone, the oxygen record fits as well as before. 2099 chemoclines
  are 114, 84 and 73 m (129, 83 and 63 before).
- History-matching anchors for 2025 follow the measurements: chemocline 125 m
  (was 150), CIL core 8.6 C (was 7.5).
- The plume's full-depth sinking now stops at a smaller density surplus;
  otherwise the 10,000-year run ends too fresh. Side effect: before the flood
  the sealed lake now keeps its oxygen (it held sulfide in 0.53), and anoxia
  starts at 7,200 BP, 400 years after the flood, slightly later than the
  7,500-7,800 BP in cores. The gradual run still gives 7,750 BP.
- The game's chemocline score is full at 130 m instead of 150 m, which can no
  longer be reached.
- Worse than before: the suboxic layer is thin (17 m), and the shelf-to-centre
  dome in the section is too flat (6 m).

## D90 — A suboxic layer checked on density layers (v0.55.0)

- Problem: 17 m of water with neither oxygen nor sulfide under constant
  conditions, against 20–40 m in the literature.
- Two causes. The composite oxygen profile was averaged at fixed depths,
  which smears the steep drop (63 umol/kg at 100 m; 32 along density layers),
  and the model was fitted to it. And bacteria used nitrate while plenty of
  oxygen was left, so nitrate ran out too early.
- Oxygen in `src/observed.rs` now comes from averages along density layers,
  with 8 umol/kg taken off bottles near the sulfide (docs/OBSERVED.md).
- The switch to nitrate and sulfate is at 0.2 umol/kg O2 (was 3). Sulfide
  oxidation by oxygen, anammox, nitrification and N2 fixation, the eddy
  renewal, dissolved carbon and the particle layer were refitted together to
  oxygen in nine periods, nitrate, layer thickness and the oxygen record.
- Result: 24 m under constant conditions. In the 1950–2100 runs the 1990s
  (24 m, was 18, measured 26) and 2010–2014 (34, was 29, measured 38) improve;
  the 1980s get worse (35, was 31, measured 27). Nitrate in 2017–2019 is 4.6
  (was 2.2, measured 5.7).
- The lake mud holds 14 mol P/m2 (was 12), because phosphate at the end of
  the 10,000-year run fell. It ends at 6.7 umol/kg (7.2 in v0.54, 7–8
  observed).
- Costs: the oxygen loss 1955–2015 is 32% (35% in v0.54, 44% measured).
- Tests: the suboxic layer must be 20–34 m under constant conditions, and a
  new test compares thickness and nitrate with the casts by period. No limit
  was loosened.

## D91 — The oxygen drop after 1996 is real; the open sea lags (v0.56.0)
The model missed more than half of the drop in 2001-2010. Checked first: is it
an artefact of few casts? No. A published series on density layers falls from
60-67 to 22 uM between 1994-95 and 2001, and temperature on the same layer, from
far more casts, rises by 0.48 degC in the same years (docs/OBSERVED.md).
- Changed: the eddies renew more than twice as much oxygen (15% a year at most, was
  6.3%), respiration of dissolved carbon is about twice as large, and that carbon follows
  the river load of nine years before, to the power 0.75. Oxygen therefore
  reacts to winters within a few years.
- This reverses D87, which rejected a lag. That fit used the total stock
  only. With oxygen on density layers in the fit, a free lag comes out at 8.7
  years, the 9 years of Mikaelyan et al. (2013) found independently; without a
  lag the misfit is a third larger (233 against 177; v0.55: 296).
- Rejected: eddies that carry heat as well as oxygen. Two fits set that
  term to almost nothing (0.9% and 0.1% a year). Refitting the diffusion as
  well was dropped too: it cost nitrate and the sulfide depth.
- Result: stock in 2001-2010 20.5 mol/m2 (was 21.6, measured 18.6), depth of
  the oxygen limit 96 m (was 111, measured 98), yearly error 2.2 mol/m2 (2.4).
  The suboxic layer of the 1980s is 25 m (was 35, measured 27). Anoxia starts
  7,750 years ago (was 7,650; 7,500-7,800 observed).
- Costs: nitrate in 2017-2019 is 3.5 (was 4.6, measured 5.7); 1985-1991 holds
  1 mol/m2 too much, with its oxygen limit 11 m too deep; the suboxic layer under
  constant conditions is 22 m (was 24); phosphate after 10,000 years is 6.6.
- The years 2001-2010 are now part of the test that had left them out. No
  limit was loosened.

## D92 — Mild winters still bring oxygen down (v0.57.0)
Nitrate in 2017-2019 was too low (3.5) and the sulfide started too high.
- Cause: oxygen. On the density layers where nitrate forms the model had
  far less oxygen than measured after 2015 (3 umol/kg on sigma-t
  15.6 against 12), so ammonium was no longer turned into nitrate and the
  sulfide moved up. The eddies nearly stopped in the mild winters after 2013.
- Changed: one number. The share of the renewal that goes on without cold
  water is 35% (was 15%) in winters milder than today's. Colder winters keep
  15%: with 35-40% there too, 1993-1996 lose more oxygen than the test allows.
- Why not more: above 38% the oxygen loss since 1955 falls outside its test.
- Result: nitrate 4.8 in 2017-2019, sulfide at sigma-t 16.04-16.09 (was
  15.93-16.05), oxygen on sigma-t 15.4 in 2015-2019 14 (was 8, measured 23).
- The target is less certain than thought: a float gives 5.7, cruises at most
  4. The test therefore asks for 4.85 +/- 0.9.
- Rejected: sulfur that is not reduced while nitrate is left (+0.3 at most,
  no better fit overall); respiration, mixing or eddies that move with the
  density layers (no gain, or oxygen of the 1960s far off).
- Costs: the oxygen stock since 2012 is 2.2 mol/m2 too high (was 1.9), the
  loss 1955-2015 is 30% (was 31%, measured 44%), the suboxic layer in
  2020-2024 is 33 m (was 31, measured 27).
- Large effect on the future: chemoclines in 2099 are 117, 103 and 92 m (108,
  86 and 78 before), at +3 degC 111 m (was 88). No measurement covers winters
  that warm, so this shows how uncertain those depths are.
- Tests tightened: nitrate in 2017-2019 within 0.9 (was 2.5), sulfide not above
  sigma-t 16.0 (was 15.93). No limit was loosened.

## D93 — Where the extra oxygen since 2001 sits (comparison only, no model change)
Asked for a layer-by-layer comparison with the casts (docs/OBSERVED.md).
- Finding: the oxygen-rich layer above sigma-t 14.4 is too thick. Respiration
  and the eddy renewal are not the main cause, so tuning them further would
  hide the fault.
- Tried in a scratch copy, nothing refitted:

  | | O2 on sigma-t 14.4, rms | Stock against casts, rms | Stock 2012-2021 against Copernicus |
  |---|---|---|---|
  | v0.57.0 | 41 | 2.9 | +2.2 |
  | Measured surface salinity | 15 | 3.0 | +2.4 |
  | and the rise reaching up to 20 m, full at 70 m | 16 | 2.7 | +1.8 |
  | and winter mixing 25 m instead of 35 m | 21 | 2.3 | +1.4 |

- The measured surface salinity alone repairs the density layers but not the
  stock, and the test of the oxygen loss then fails (31% against 39%, limit 8
  points). The changes need a joint refit.
- Next step: prescribe the measured surface salinity and the depth of the upper
  halocline, then refit mixing and the eddy renewal. The target for the stock
  after 2015 is uncertain by about 2 mol/m2.

## D94 — Measured surface salinity and halocline top, refitted (v0.58.0)
Follows D93.
- Changed: the timelines take the surface salinity from the casts and hold
  salinity 19.0 at its measured depth, besides 20.5. Both are inputs, like the
  rise of D89; the last values are kept after 2022.
- Refitted together against the targets of D90-D92 plus the depths of six
  salinities in 14 periods: winter mixing reaches 40 m (was 47), eddy renewal
  16% a year (15), its share without cold water 32% and 7% (35 and 15),
  dissolved carbon 2.2 mol/m2/yr (1.95) with load power 0.82 (0.75), plus small
  changes to mixing, nitrification and the particle layer.
- Result, rms against the casts of nine periods:

  | | v0.57 | v0.58 |
  |---|---|---|
  | O2 on sigma-t 14.4, umol/kg | 41 | 17 |
  | O2 on sigma-t 14.7 | 50 | 21 |
  | O2 on sigma-t 15.0 | 31 | 15 |
  | Depth of sigma-t 14.4, m | 18 | 8 |
  | Composite O2 profile, constant conditions | 14.7 | 8.6 |

- Not solved: the total. The stock in 2012-2021 is still 2.2 mol/m2 above the
  Copernicus series and the loss 1955-2015 still 30% (44% measured). No setting
  tried brought both down without spoiling the density layers or 1993-1996.
  Against the casts it is +2.0, +0.5 and +2.3 in 2010-14, 2015-19 and 2020-24,
  so part of the gap is disagreement between the two data sets.
- Costs: nitrate in 2017-2019 is 4.2 (was 4.8, measured 4-5.7) and in 1977-84
  5.4 (6.2, measured 7.3); 1993-1996 lacks 2.4 mol/m2 (was 1.9, limit 2.5);
  sigma-t 16.2 lies about 5 m too deep since 2015 (was 2); phosphate after 10,000 years is
  6.4 (6.6).
- The futures hardly move: chemoclines of 119, 104 and 94 m in 2099 (117, 103
  and 92), at +3 degC 113 m (111).
- Fitting note: winter mixing acts in steps of the 5 m grid, so a search by
  slopes does not see it. It has to be scanned.
- Tests: a new one checks the depth of salinity 19.0 (within 5 m) and oxygen on
  sigma-t 14.7 (rms 32); v0.57 fails it. No limit was loosened.

## D95 — Winters and layers become uncertain in the futures (v0.59.0)
Ensembles kept the share of the oxygen supply in mild winters fixed, ignored
their own warming offset when forming cold water, and held the halocline at its
depth of 2022. One run at a time, each moves the 2099 chemocline.
- Added two parameters, now eleven: the share without cold water, 0.15-0.50
  (0.32 in the model), and a change of the halocline depth, +/-15 m, reached in
  2050. The first nine keep their draws for a given seed.
- Range of the share: scanned against the targets of D94. At 0.15 the sulfide
  starts above sigma-t 16.0 and nitrate in 2017-2019 is 3.3 (measured 4-5.7);
  towards 0.5 too little oxygen is lost since 1955. The halocline rose 16 m in
  the 20 years to 2022; the range undoes that or repeats it once.
- The warming offset now changes the cold water of winters after 2019. Measured
  winters and depths are never changed, and the model without uncertainty is
  identical to v0.58.
- Alone, on the Middle road (104 m): share 93-114 m, halocline 90-113 m, warming
  offset 102-108 m. Interior Kz gives 89-164 m, but 95-159 m already in 2025.
- So the 2099 band hardly widens (84-140 m, was 88-141): it is mostly doubt about
  today. New output: the change since 2025. Its band is -22 to -1 m (was -19 to
  -4), median -13, and follows the halocline (rho +0.69 with 160 members), then
  the Bosphorus (-0.29) and the share (+0.26). The offset hardly shows.
- Not done: narrowing Kz to what fits today's sea. History matching does that
  only weakly (Middle road 84-131 m), because its chemocline anchor allows 19 m,
  and it stays opt-in.

## D96 — Interior mixing limited to what fits today's sea (v0.60.0)
Follows D95: the ensembles varied interior Kz by x0.35-2.8, whose ends put the
chemocline of 2025 at 159 and 95 m (measured 117-127).
- Alone, against the casts, the fit is best at the value in use and worsens both
  ways:

  | Kz | 0.5 | 0.65 | 0.8 | 1.0 | 1.25 | 1.6 | 2.0 | Measured |
  |---|---|---|---|---|---|---|---|---|
  | Suboxic layer 2010-2024, m | 63 | 52 | 44 | 34 | 26 | 18 | 12 | 33 |
  | Sulfide starts at sigma-t, 2022 | 16.24 | 16.19 | 16.13 | 16.05 | 15.95 | 15.81 | 15.69 | 16.1-16.2 |
  | Chemocline 2025, m | 145 | 136 | 128 | 120 | 112 | 104 | 99 | 117-127 |

- Other parameters could make up for it, so 192 runs varied all eleven. Kz still
  rules both measures (rank correlation -0.94 and -0.87 in the first 96). 45 runs
  keep the suboxic layer within 11 m on average and the sulfide of 2022 at
  sigma-t 15.95-16.25; 42 of them have Kz between 0.6 and 1.5, three less, none
  more. Stricter limits (6 or 8 m) give about the same ends.
- Changed: the range is 0.6-1.5. The paleo ensemble keeps 0.35-2.8, since casts
  since 1955 say nothing about earlier mixing; its results are identical. The
  model without uncertainty is unchanged.
- Result, chemocline in 2099 (p10-p90): Recovery 93-140 m (was 89-149), Middle
  road 87-123 (84-140), Fossil 79-121 (79-136). Medians 114, 99 and 90 (109, 99,
  92). Change since 2025 on the Middle road: -24 to -6 m (-22 to -1).
- Still wide in 2025: 96-138 m. The Rim Current (x0.5-1.8) now counts as much as
  Kz (+0.52 and -0.53) and has not been checked against the casts.
- The mode of D14 is kept: history matching stays opt-in. It no longer narrows
  the depth (87-124 m), since the range already covers what it could rule out.

## D97 — The casts do not narrow the Rim Current range (comparison only, no model change)
Follows D96: the same check for the Rim Current scale, x0.5-1.8.
- Alone it looks well fixed. Oxygen on the density layers and its stock fit best
  at 0.85-1.0; at 1.8 oxygen on sigma-t 15.6 is 1.5 to 5 times too high since
  1977, at 0.3 it is nearly gone. Chemocline in 2025: 102 m at 0.5, 134 at 1.8.
- With all eleven parameters varying (192 runs, seed 21, Kz x0.6-1.5) that no
  longer holds. 52 runs match the suboxic layer, the sulfide density of 2022 (as
  in D96) and oxygen on six layers in nine periods (rms misfit below 2, in units
  of 4 umol/kg + 20%). Their Rim Current runs from 0.50 to 1.74.
- Cause: a strong current brings more oxygen down, and more production,
  nutrients and mixing use it up again. In the matching runs the Rim Current goes
  with Kz (+0.51), nutrients (+0.49) and production (+0.36). In the 15 runs that
  pass much stricter limits it still spans 0.60-1.74.
- So the range stays 0.5-1.8. Narrowing it would claim a certainty the casts do
  not give.
- What the casts do fix is the combination. Middle road, p10-p90:

  | Runs | Chemocline 2025, m | 2099, m | Change, m |
  |---|---|---|---|
  | All 192 | 98-137 | 83-126 | -24 to -6 |
  | The 52 that match | 113-129 | 91-112 | -30 to -9 |

- Not done: history matching could use these measures. Its anchors hold neither
  oxygen on density layers nor the suboxic layer, which is why it does not narrow
  the depth (D96). It stays opt-in either way.

## D98 — History matching uses the casts (v0.61.0)
Follows D97: the casts fix combinations of parameters, not single ones, but the
anchors held neither oxygen on density layers nor the suboxic layer.
- Added three anchors: the density where sulfide starts in 2022, the suboxic
  layer in five periods and oxygen on six density layers in nine. At the default
  cutoff the limits are those of D96 and D97, set before the runs below.
- Checked with new draws (seeds 101 and 202, 384 runs, 88 kept). Middle road,
  p10-p90:

  | Runs | Chemocline 2025, m | 2099, m | Change, m |
  |---|---|---|---|
  | All 384 | 99-138 | 85-125 | -26 to -5 |
  | Kept by the anchors of v0.60 | 98-137 | 85-123 | -26 to -5 |
  | Kept now | 111-129 | 89-117 | -26 to -8 |

- So the 2099 range shrinks by about a third, not by half as D97 suggested from one
  draw. The change since 2025 stays as uncertain as it was.
- Part of this is by construction: the density layers follow measured depths, so
  the density of the sulfide nearly gives its depth. Without that anchor the
  kept runs span 99-127 m in 2025 and 84-114 m in 2099.
- Oxygen has some predictive value: runs that fit 1955-1999 miss 2010-2024 by
  0.9 error units (median), the others by 1.8. This says nothing about 2099.
- Stricter cutoffs keep the same middle and few runs (2.5: 53, 2: 30), so 3 stays.
- History matching stays opt-in (D18). Making it the default would show a
  certainty that rests on judged error allowances.
- Results without matching are identical to v0.60. The observation tools now
  offer 48, 96 or 192 members and warn when fewer than 15 are kept.

## D99 — The section domes as measured (v0.62.0)
Follows D89, which left the rise from shelf to centre at 6 m.
- Measured first (docs/OBSERVED.md): sigma-t 16.2 lies 35 m higher over the
  abyssal plain than over the slope.
- Finding: the section had no dome of its own. Nothing lifted the centre; the 6 m
  came from fresh water leaking off the shelf, which sank the halocline at the
  slopes further every decade (S 20.5 at the western slope 130 m after 10 years,
  169 m after 150). With the leak reduced and no lift, the centre lies 5 m
  deeper than the slopes.
- Changed, in `src/section.rs` only:
  - An overturning lifts the centre and lowers the slopes until the halocline has
    its measured tilt. It is the closed flow D28 asked for: water and tracers
    are conserved, and the mean depth is not prescribed. The tilt grows with the
    Rim Current, up to twice today's.
  - The shelf columns get their measured surface salinity (16.1 before,
    17.3-17.9 now).
  - The shelf edge exchanges water with the slope about once a year. The rate is
    assumed; 0.3 a year gives nearly the same.
  - The four deep columns get the full Bosphorus inflow per area (66% before).
- Result after 60 years:

  | | v0.61 | v0.62 | Measured |
  |---|---|---|---|
  | S 20.5, western slope below centre, m | 18 | 43 | 43 |
  | S 20.5, Anatolian slope below centre, m | 16 | 30 | 30 |
  | Chemocline centre / western / Anatolian slope, m | 143 / 148 / 150 | 138 / 155 / 148 | - |
  | S 100 m at the shelf edge off Varna | below 17.1 | 19.1 | 19.4 |

- The first two rows match by construction. The sulfide is the test, and it
  passes only in part: 17 m where the density layers suggest about 35.
- Not solved: oxygen supply and respiration are set by depth, so at the slope
  sulfide starts in lighter water. Tying them to density gave nothing in the
  column model (D92) and was not tried here.
- The halocline still sinks 5 m between years 60 and 150 (10 m before), and lies
  about 23 m deeper in the centre than measured.
- Off Varna the bed at 120 m still has almost no oxygen.
- Not done: the map and the ring have the same missing lift, and the shelf of the
  three-column model is as fresh as before (16.2). Changing that needs a refit.
- The three-column model is unchanged. No test limit was loosened; the section
  test now also checks the tilt, the sulfide dome and the shelf salinity.

## D100 — Oxygen supply and respiration follow density in the section (v0.63.0)
Follows D99, where the sulfide followed only about half of the halocline's tilt.
- Tried one at a time, 60 years, sigma-t at which sulfide passes 5 umol/kg:

  | Follows density | Western slope | Centre | Anatolian slope |
  |---|---|---|---|
  | Nothing (v0.62) | 15.80 | 16.09 | 15.81 |
  | Respiration of particles | 15.80 | 16.08 | 15.81 |
  | Respiration of dissolved carbon | 15.80 | 16.10 | 15.84 |
  | Oxygen supply by eddies | 16.17 | 16.06 | 16.17 |
  | All three | 16.15 | 16.07 | 16.17 |

- So the oxygen supply was the cause. Moving mixing, entrainment and the
  Bosphorus plume with the layers as well changes little (within 0.04); they
  stay at fixed depths.
- The supply is kept per area, like the respiration. With the same rate per
  litre, the thicker layers of the slopes got more oxygen than they use:
  45-73 umol/kg on sigma-t 15.4 against 52 in the centre. Now it is 40-41 in
  three columns and 21 at the western slope.
- That alone put the sulfide 60 m deeper at the western slope than in the centre.
  Below salinity 20.5 the model's layers spread apart, which the casts do not
  show. The overturning now keeps the measured tilt at salinity 20.95 too.
- Result after 60 years:

  | | v0.62 | v0.63 | Expected |
  |---|---|---|---|
  | Sulfide starts at sigma-t, range of the deep columns | 15.80-16.09 | 16.03-16.15 | 16.1-16.2 |
  | Sulfide, western slope below centre, m | 17 | 53 | about 43 |
  | Sulfide, Anatolian slope below centre, m | 10 | 41 | about 30 |
  | sigma-t 16.2, western slope below centre, m | 55 | 43 | about 43 |

- "Expected" is the measured tilt of salinity 20.5 west of 33 E; there are no
  sulfide casts in the archive.
- D92 found no gain from this in the column model. No contradiction: there it
  was judged on changes over time in one column, here on differences between
  columns.
- Costs: nitrate at the slopes peaks at 8-10 umol/kg (was 5-7; the basin
  has 4-7.3) and stays there after 150 years. Oxygen in the centre on sigma-t
  14.7 is 171 (was 198; measured over the basin 203 in 1985-1989).
- Not solved: at the western slope, oxygen on sigma-t 15.0 is half that of the
  centre. It borders the shelf edge off Varna, whose bed at 120 m has almost no
  oxygen. The halocline in the centre is still 23 m too deep. The deep columns
  hardly mix along their density layers, which may be why nitrate differs.
- The three-column model gives identical results. No test limit was loosened;
  the section test now asks for a sulfide dome of 30-65 m (was over 12) and
  sulfide between sigma-t 15.95 and 16.25 in every deep column.

## D101 — Eddies mix the deep columns along density layers (v0.64.0)
Follows D100, where nitrate and oxygen on one density layer differed too much
between the slopes and the centre.
- Finding: the deep columns hardly exchanged water. The exchange at matching
  depths amounts to about 1% a year at 100 m.
- Changed, in `src/section.rs` only: neighbouring deep columns now swap equal
  volumes of water of the same density. Tracers are conserved and the layers
  stay where they are. The rate grows with the Rim Current setting.
- The rate, 1000 m2/s, is assumed. Surface drifters in the Black Sea give
  1400-7500 m2/s (Ivanov & Chu 2019, Ocean Modelling 137, 114-131, Table 3,
  which includes the values of Poulain et al. 2005). Eddies weaken with depth,
  and no value was found for the halocline.
- Tried, 60 years:

  | Rate, m2/s | 0 | 100 | 300 | 1000 | 2000 | 4000 |
  |---|---|---|---|---|---|---|
  | Highest nitrate, range of the deep columns, umol/kg | 7.1-10.1 | 7.6-8.6 | 7.8-8.1 | 7.8-8.0 | 7.7-7.9 | 7.5-7.6 |
  | O2 on sigma-t 15.0, western slope / centre, umol/kg | 50 / 95 | 61 / 88 | 69 / 84 | 77 / 82 | 81 / 84 | 83 / 84 |
  | Sulfide starts at sigma-t | 16.03-16.15 | 16.05-16.09 | 16.06-16.07 | 16.04-16.05 | 16.02 | 15.98 |
  | Sulfide, western / Anatolian slope below centre, m | 53 / 41 | 44 / 31 | 42 / 30 | 41 / 28 | 41 / 29 | 41 / 29 |

- So anything from 300 to 2000 gives nearly the same section, and the sulfide
  dome now matches the measured tilt (43 / 30 m). It was not fitted to it.
- Not solved, and now clearly a matter of level, not of place: nitrate peaks at
  7.8-8.0 in all four columns (6.8-7.0 after 150 years), measured 5.3-7.3.
  Mixing spread the slopes' excess: the centre rose from 7.1 to 7.8. Oxygen is
  too low everywhere: 160 on sigma-t 14.7 and 77-87 on 15.0, measured 203 and
  130 in 1985-1989; the centre lost 12 and 13.
- Unchanged: the halocline in the centre is about 24 m too deep, and the bed off
  Varna at 120 m has almost no oxygen (5 umol/kg, was 2).
- At Rim Current 0.5 sulfide starts at sigma-t 15.88, at 1.8 at 16.09-16.10.
- The three-column model gives identical results. No test limit was loosened;
  the section test now asks for a sulfide dome of 30-55 m (was 30-65) and for
  nitrate peaks within 1 umol/kg of each other.

## D102 — The bed off Varna: a local fault, not the missing oxygen (v0.65.0)
Follows D101, which suspected the oxygen-poor bed at 120 m of draining the basin.
- Measured in the model first, below 60 m: the western slope receives 2.6 mol/m2
  of oxygen a year and uses about as much. The exchange with the column off Varna
  takes 0.03 of it, about 1%.
- Check: with the oxygen use of that bed switched off, oxygen on sigma-t 15.0
  rises from 79 to 92 umol/kg at the western slope and from 86 to 93 in the
  centre. That is the most the bed could explain.
- Correction to D100 and D101: the oxygen is not missing. The section runs with
  today's river load and winters, but was compared with casts of 1985-1989:

  | umol/kg | sigma-t 14.7 | 15.0 | 15.4 |
  |---|---|---|---|
  | Section, centre, yearly mean | 160 | 83 | 34 |
  | Three-column model, constant forcing (September) | 145 | 84 | 39 |
  | Casts 2010-2024, mean of three periods | 146 | 83 | 26 |
  | Casts 1985-1989 | 203 | 130 | 52 |

- The bed itself was wrong. Casts give 36-70 umol/kg at 120 m (1985-1996, when the
  sea held more oxygen), the model 10. On one density layer the casts show no
  difference between shelf edge and open sea; the model had 62 against 79-86.
- Cause: renewal once a year was too slow. Moorings at the Crimean shelf edge see
  oxygen change within hours to days (docs/OBSERVED.md).
- Changed, in `src/section.rs` only: renewal about once a month. Yearly means
  after 60 years:

  | Renewals a year | 0 | 1 | 3 | 6 | 12 | 30 |
  |---|---|---|---|---|---|---|
  | O2 at the bed off Varna, umol/kg | 2 | 10 | 21 | 27 | 32 | 35 |
  | O2 on sigma-t 15.0, off Varna / western slope | - / 98 | 62 / 79 | 73 / 76 | 74 / 75 | 75 / 75 | 74 / 74 |
  | O2 on sigma-t 15.0, centre | 100 | 86 | 84 | 84 | 83 | 82 |

- So anything from 6 to 30 gives nearly the same section. The bed now draws more
  oxygen from the slope, 0.10 mol/m2 a year, still under 5% of what it receives.
- Costs: the western slope holds 4 umol/kg less on sigma-t 15.0 and the centre 3.
- Rejected: less oxygen use by the bed. The model's 4 mmol/m2/day is already below
  the 7-15 measured at the Crimean shelf edge.
- Not solved: at Rim Current 0.5, or at 1.8 times today's nutrients, the bed is
  still nearly without oxygen (3). Nitrate peaks at 7.7-8.0 in the deep columns;
  against today's 4-5.7 that is the largest known fault of the section.
- The three-column model gives identical results. No test limit was loosened; the
  section test now also asks for 15-75 umol/kg at the bed off Varna.

## D103 — Nitrate: a time-step fault that destroyed nitrogen (v0.66.0)
Follows D102, which called nitrate the largest known fault of the section.
- Asked first: is it the section or the model? The model. The three-column model
  under constant conditions had the same excess (8.1 umol/kg after 60 years,
  section 7.7-8.0). On the timeline it gave 4.2 in 2017-2019.
- Found on the way: the peak depended on the time step, 8.8, 8.1 and 6.5 with
  steps of 1, 2 and 5 days.
- Cause: the inflow carries traces of oxygen into sulfidic water, where
  ammonium and sulfide both go for them. The model let ammonium go first in each
  step, though sulfide reacts far faster. The nitrate so made was at once used up
  by sulfide. That destroyed about 17 mmol N/m2 a year with 2-day steps and 60
  with 5-day steps; rivers bring 13.
- Changed, in `src/biogeochem.rs`:
  - Ammonium gets the share of that oxygen that its rate gives it.
  - Nitrification runs at half speed at 0.33 umol/kg O2 (was 1.2, fitted). This is
    the measured value: 0.33 +/- 0.13, Bristow et al. 2016, PNAS 113, 10601-10606
    (read as abstract).
  - N2 fixation at most 2 umol N/kg/yr (was 3). The two old values were fitted with
    the false loss in place; without a refit nitrate would be 5.6-8.7.
- Result:

  | Highest nitrate, umol/kg | v0.65 | v0.66 | Measured |
  |---|---|---|---|
  | 1977-1984 | 5.4 | 5.7 | 7.3 |
  | 1985-1989 | 5.6 | 5.8 | 5.4 |
  | 1993-1998 | 6.4 | 6.5 | 5.3 |
  | 2001-2003 | 6.2 | 6.2 | about 4 |
  | 2017-2019 | 4.2 | 4.0 | 4-5.7 |
  | Constant conditions, 60 years | 8.1 | 6.9 | - |
  | Section, deep columns, 60 years | 7.7-8.0 | 6.5-6.7 | 4-5.7 |
  | Section, deep columns, 150 years | 6.8-7.0 | 5.9-6.0 | 4-5.7 |

- What is left in the section is not a fault of its chemistry. It starts with
  twice the ammonium at sigma-t 16.2 that the timeline has in 2018, and it runs
  with normal winters, not the mild ones of recent years. Started from the
  timeline's nutrients it gives 5.7-5.9 after 60 years, with mild winters as
  well 3.4-3.8 (both tried with N2 fixation at 3).
- Not changed: the starting profile, which is the published composite.
- Also better: ammonium at 200 m in the timeline is 27 umol/kg in 2024 (was 22,
  observed 40), and oxygen on density layers fits as before.
- Costs: the oxygen loss since 1955-1964 is 31.2%, measured 39.2%; that is just
  inside the limit of the test (was 31.4%). Nitrate in 2017-2019 is at the low end.
  Mean phosphate at the end of the 10,000-year run is 6.2 (was 6.4, observed 7-8).
- By 2099 the chemocline lies at 120, 105 and 96 m (was 119, 104 and 94).
- New test: nitrate and ammonium must not depend on the time step. No test limit
  was loosened. The history-matching table in PHYSICS.md is still that of v0.61.

## D104 — The section can follow the real history (v0.67.0)
Follows D103: the section was compared with today's measurements although it
started from an average modern sea and ran with normal winters.
- New: `Section::timeline` (`black-sea section --year 2025`, `bs_section_year`,
  "Today" on the page, now its default). It takes over the three-column timeline
  in 1990, each density layer at its depth in the dome, and follows the same
  forcing.
- The mean depth of the halocline is held to the record, as in the main model.
  The record is a basin mean and the section's four columns lay up to 6 m from it
  in 1985-1999; that difference is kept.
- Checked: stripped of dome, eddies and exchange, the deep columns start sulfide at
  sigma-t 16.06-16.08 in 2018, the main model at 16.05. So the coupling is right.
- Checked: starting in 1985, 1990, 2000 or 2010 gives 2.8-4.2 nitrate in 2018; the
  first three agree within 0.05.
- Result, September 2018: nitrate peaks at 2.8-3.8 (constant conditions 6.5-6.7,
  main model 4.0, measured 4-5.7). So the excess of D102 and D103 came from the
  comparison; compared fairly the section is too low instead.
- Good: sigma-t 16.2 lies at 113 m in the centre and 150 m over the slopes, measured
  122 and 155 in 2010-2020, which the section was not fitted to.
- Faults it shows: sulfide starts at sigma-t 15.96 (main model 16.05, measured
  16.10-16.15), 10-15 m too high up; the suboxic layer is 20-22 m thick (34
  measured); the bed off Varna is nearly without oxygen from 2018 on (2-3 umol/kg;
  the casts used here end in 1996). Until 1997 the sulfide agrees with the main model
  (16.18 and 16.19). About half of the later shift remains without lateral exchange
  (16.00). Cause not found.
- Rejected: holding the section to the basin mean itself. Nitrate rises by only 0.1-0.3
  and the centre fits 2018 better (120 m), but the halocline of 1997, when the dome
  was measured, is then 5 m too deep.
- Results under constant settings are identical to v0.66. No test limit was loosened;
  a new test compares 2018 with the measurements of the 2010s.

## D105 — Lost inflow lifted the sulfide in the section (v0.68.0)
Follows D104, where the section's sulfide drifted upwards after 1997.
- Finding: the halocline of the section tends to sink, and `Section::heave`
  pulls it back to the record every step. That takes 1.6 m/yr on average in
  2014-2017, against 0.7 in the main model. The lift moves all water down to 400 m,
  so it hauls sulfide up through the density layers.
- The casts show it (docs/OBSERVED.md). Rise of each layer, m:

  | sigma-t | Casts, 1990s to 2015-19 | Main model, 1997 to 2017 | v0.67 | v0.68 |
  |---|---|---|---|---|
  | 16.4 | 11 | 12 | 20 | 18 |
  | 16.6 | 15 | 14 | 29 | 25 |
  | 16.8 | 16 | 15 | 38 | 29 |

- Switching processes off one at a time: the less lift, the denser the water where
  sulfide starts (1.6 m/yr 16.00, 1.3 16.02, 1.2 16.04, 1.0 16.06; main model
  0.7, 16.08).
- Two causes of the sinking, both faults:
  - Bosphorus water was given to three columns too shallow for it, and the
    slopes end above most of its deep part. Of 721 km of inflow only 521 spread.
  - The deep columns still mixed at equal depth. Their layers lie at different
    depths, so that mixes across the layers. D101 had added the mixing along them
    without taking this out.
- Changed, in `src/section.rs`: the deep columns get the inflow of all columns that
  reach the halocline (750 km, the main model's amount per area; not
  fitted), and mix along density layers only. The share of a column no longer
  changes how far the plume is diluted.
- Result:

  | | v0.67 | v0.68 | Measured |
  |---|---|---|---|
  | 2018: sulfide starts at sigma-t | 15.96-15.97 | 16.01-16.02 | 16.10-16.15 |
  | 2018: suboxic layer, m | 21-23 | 25-27 | 34 |
  | 2018: highest nitrate, umol/kg | 2.8-3.8 | 2.7-3.6 | 4-5.7 |
  | 2025: chemocline, centre / western slope, m | 90 / 133 | 94 / 138 | - |
  | Constant, 60 years: S 20.5 in the centre, m | 122 | 107 | 96 |
  | Constant, 60 to 150 years: chemocline in the centre, m | 137 to 144 | 125 to 126 | - |
  | Constant, 60 years: highest nitrate, umol/kg | 6.5-6.7 | 5.6-5.9 | 4-5.7 |

- So the halocline of the section no longer sinks for centuries, a fault known
  since D99, and most of its error in the centre is gone.
- Costs: the bed off Varna holds 17 umol/kg of oxygen under constant conditions
  (was 26, measured 36-70 in 1985-1996). With the history it stays nearly
  without oxygen (4 in 2018).
- Not solved: about half the gap to the main model. The lift is still 1.0 m/yr.
- The main model has a weaker form of the same fault: from 1994 to 2017 it needs
  about 0.75 m/yr, while the record rose 0.35. With 1.4 times the inflow from 1990
  its sulfide starts at 16.09 in 2018 instead of 16.06 (a trial, not checked
  further). Not changed, because the inflow is fitted together with mixing and
  the deep salinity.
- The three-column model gives identical results. No limit was loosened. The
  history test now asks for sulfide at sigma-t 16.0 or denser (was 15.9), the
  constant one for the halocline of the centre at 90-115 m.

## D106 — Mixing and the plume move with the density layers (v0.69.0)
Follows D105, which found that the main model holds its risen halocline by a false
upwelling and proposed to refit inflow, mixing and deep salinity.
- Cause: the strength of the mixing was not wrong, its place was. Mixing fell by a
  factor e every 49 m of depth, and the upper part of the Bosphorus plume spread
  below 178 m, whatever the density. A layer that rose 17 m thus met mixing 1.4 times
  stronger, about the factor by which the inflow had seemed too weak.
- Changed: both move with the recorded halocline, measured from 116.7 m, where it lay
  in the casts of 1985-1999 to which they were fitted. No new constant is fitted.
  Runs without a record (constant conditions, 10,000 years) do not move them.
- D100 had tried this in the section and seen little. It looked at differences
  between columns under constant conditions, not at the rise over time.
- Lift in the main model, m/yr: 0.39 in 2014-2017 (was 0.70), 0.31 in 1994-1997
  (0.51). The record rose 0.35 on average from 1994 to 2017. In the section 0.71 (1.05).
- Refit: scanning inflow, dilution, the plume's deep share, diffusion and the oxygen
  supply one at a time (3-12%) improved the total misfit by 2% at most, so they stay.
  Two constants for changed river load and winters were refitted, because the oxygen loss
  1955-2015 had slipped 0.6 points past its test limit: dissolved carbon follows the
  load to the power 0.88 (was 0.82), and in winters colder than today the oxygen
  supply is simply proportional to the cold (the constant 0.07 is gone).
- Result (total misfit to the casts and the oxygen record 212, was 226):

  | | v0.68 | v0.69 | Measured |
  |---|---|---|---|
  | Depth of six salinities in 14 periods, rms error, m | 3.6 | 2.4 | - |
  | Depth of sigma-t 16.6 / 16.8, main model 2017, m | 227 / 328 | 220 / 314 | 205 / 293 |
  | The same, mean of the section, m | 202 / 303 | 196 / 287 | 205 / 293 |
  | Sulfide starts at sigma-t, main model 2018 | 16.05 | 16.07 | 16.10-16.15 |
  | The same, 2025 | 16.07 | 16.10 | 16.10-16.15 |
  | The same, section 2018 | 16.01-16.02 | 16.02-16.03 | 16.10-16.15 |
  | Highest nitrate 2017-2019, umol/kg | 4.0 | 4.3 | 4-5.7 |

- Futures: the chemocline of 2099 is 8 m deeper on every path (127, 113 and 104 m;
  was 120, 105 and 96). That part of the projected rise was the false upwelling.
  On the Recovery path the chemocline now sinks by 5 m from 2025.
- Not solved: the sulfide of the section moved by 0.01 only. D105 took the lift for a
  main cause of its drift; halving the lift in the main model shows it is a small one.
- Costs: the suboxic layer is up to 8 m off (23 m in the 1990s, measured 26; 35 m in
  2020-2024, measured 27; mean miss 4.2 m, was 2.4). Nitrate in 1993-1998 is 7.0 (was 6.5,
  measured 5.3). From 1997 to 2017 sigma-t 16.4-16.8 rise by 9-10 m in the main model
  (was 12-15, casts 11-16), though they lie closer to their measured depth.
- Ensembles: with the scan of D96 repeated (192 runs, 53 kept), interior Kz starts at
  0.65 (was 0.6): alone, 0.6 puts the chemocline of 2025 at 141.5 m and misses the
  suboxic layer by 15 m (allowed 11). Five of the 53 kept runs lie below 0.65, none above 1.5.
- Constant conditions change by 0.2 umol/kg of oxygen at 100 m and nothing else worth
  noting; the 10,000-year test passes. `web/emulator.json` is retrained (192 runs).
- Tests: a new one limits the lift of 2014-2017 to 0.5 m/yr; v0.68 fails it. No limit was
  loosened.

## D107 — Splitting sulfur makes no electrons (v0.70.0)
Follows D106. Sulfide drifted to lighter water after 1997 and nitrate sank to the low end
of what is measured. The question was whether nitrate is used up too fast.
- Nitrogen budget below 60 m, mmol/m2/yr: 125 of nitrate are made; sulfide takes 55-70,
  anammox and the rest of denitrification 10-15. So it is the sulfide that uses up nitrate, and
  there was too much of it at the boundary.
- Cause: nitrate, manganese oxides and scarce oxygen turn sulfide mostly into elemental
  sulfur. In water without oxygen all of that sulfur came back as sulfide, with nothing paying
  for it. Some 380 mmol/m2/yr went round like this, 20 times the sulfate reduction above 400 m,
  and wasted the oxidant. Bacteria split sulfur into three sulfide and one sulfate
  (4 S0 + 4 H2O -> 3 H2S + SO4 + 2 H+; Neretin et al. 2003). Now 75% comes back.
- That alone moved the start of sulfide to sigma-t 16.25 in 2017 and made the suboxic layer
  56 m thick: the fault had hidden a second one, too little sulfide from below. Sulfate
  reduction above 400 m made 20 mmol/m2/yr; estimates for the water column are 80-540, and
  the flux up through sigma-t 16.2 is about 190 (Konovalov & Murray 2001, with Albert et al.
  1995). Sulfide and ammonium were both short at 175-300 m, in the ratio 1 : 0.28 that sinking
  matter gives (0.30). The particle layer at the pycnocline had been used to take most
  of the carbon before it got there.
- Refitted together to the casts, the oxygen record and the composite profile:

  | | v0.69 | v0.70 |
  |---|---|---|
  | Strength of the particle layer | 11 | 4.8 |
  | Its depth and width, m | 58, 32 | 48, 24 |
  | Dissolved carbon, mmol C/m2/yr | 2200 | 1945 |
  | Its top and reach, m | 74, 57 | 73, 63 |
  | Its power of the river load | 0.88 | 0.97 |
  | Eddy renewal, 1/yr | 0.16 | 0.133 |
  | Share of it in mild winters | 0.32 | 0.26 |
  | N2 fixation, umol N/kg/yr | 2.0 | 4.7 |

  Rates of nitrification, anammox and sulfide oxidation were tried and left alone: they
  hardly matter, because supply sets how much reacts.
- Result (total misfit 214, was 212: as good as before, without the two faults):

  | | v0.69 | v0.70 | Measured |
  |---|---|---|---|
  | Sulfide starts at sigma-t, main model 1997 / 2018 | 16.19 / 16.07 | 16.23 / 16.11 | 16.10-16.15 |
  | The same, 2025 | 16.10 | 16.14 | 16.10-16.15 |
  | The same, section 2018 | 16.02-16.03 | 16.07-16.09 | 16.10-16.15 |
  | The same, section 2025 | - | 16.10-16.12 | 16.10-16.15 |
  | Highest nitrate 1993-1998 / 2017-2019, umol/kg | 7.0 / 4.3 | 6.9 / 4.1 | 5.3 / 4-5.7 |
  | Suboxic layer, 1980s / 1990s / 2010-14 / 2015-19 / 2020-24, m | 22 / 23 / 36 / 37 / 35 | 28 / 30 / 39 / 39 / 37 | 27 / 26 / 38 / 34 / 27 |
  | Suboxic layer, constant conditions, m | 23 | 28 | 20-40 |

- Not solved: nitrate. The section has 2.9-3.6 in 2018 (4-5.7), and the fall since the 1990s is
  too steep in both models. The sulfide still becomes lighter by 0.12 from 1997 to 2018; it now
  starts from too dense instead of ending too light. Sulfate reduction above 400 m is about 50,
  still below the estimates.
- Costs: sulfide at 200 m under constant conditions is 30 umol/kg (was 37, measured 60; the 60
  was wrong, about 28 is right, see D108) and
  oxygen at 100 m 42 (was 37, measured 32). The layer without oxygen or sulfide is 10 m too thick in
  2020-2024 (was 8).
- Futures: chemocline of 2099 at 132, 115 and 103 m (was 127, 113 and 104).
- Ensembles: with the scan of D96 repeated (192 runs, 50 kept), interior Kz starts at 0.75 (was
  0.65). Alone, 0.7 puts the chemocline of 2025 at 143 m (at most 141 allowed) and misses the
  suboxic layer by 17 m (11). Nine of the 50 kept runs lie below 0.75, more than before: other
  parameters can make up for weak mixing. Three lie above 1.5.
- The 10,000-year test passes; phosphate ends closer to the sea (6.9 umol/kg, was 6.2, observed
  7-8). `web/emulator.json` is retrained (192 runs).
- Tests: one checks that splitting sulfur keeps its electrons. The section's sulfide
  must now start at sigma-t 16.05-16.2 (was 16.0-16.25); v0.69 fails that. No limit was loosened.

## D108 — The sulfide target was wrong, not the sulfide (v0.71.0)
Follows D107, which left sulfide at 200 m at half of the measured value and ammonium low
between 150 and 500 m. The question was what supply is missing there.
- Nothing is missing. The model's sulfide was right and the "measured" value was wrong. The
  composite profile was read by depth, mostly from casts in the centre of the sea,
  where every layer lies higher than in the mean. At 200 m it had 60 umol/kg of
  sulfide and 40 of ammonium. Three cruises of R/V Knorr (1988, 2001, 2003), read on the density
  that 200 m has in the mean profile, give 28 and 14.
- On density layers v0.70 already had the sulfide of all three cruises, mostly within 15%.
- Ammonium was not too low but too high: 26 umol/kg at sigma-t 16.5 where 13-15 are measured.
  Every run starts from the composite, and these layers turn over slowly, so the false ammonium
  was still there decades later.
- The sulfide budget holds too. The upper limb of the Bosphorus plume brings oxygen that takes
  about 190 mmol/m2/yr of sulfide between 175 and 500 m, against 40 made above 400 m.
  Konovalov & Murray (2001) and Konovalov et al. (2005) also find that more than half of the
  sulfide is oxidised inside the sulfidic layer. More sulfate reduction there would have been
  a mistake.
- Changed: sulfide and ammonium of the composite from 80 m down (docs/OBSERVED.md).
  That alone settles ammonium, but nitrate falls: 3.3 umol/kg in 2018 (v0.70: 4.2, measured
  4-5.7). The hope was that more ammonium from below would raise nitrate. In fact the false
  surplus had been feeding it.
- Refitted together to the casts, the oxygen record and the cruises:

  | | v0.70 | v0.71 |
  |---|---|---|
  | Nitrogen from rivers and rain to the open sea, mmol/m2/yr | 13 | 20.5 |
  | Nitrification, 1/yr | 0.75 | 1.4 |
  | N2 fixation, umol N/kg/yr | 4.7 | 4.9 |
  | Strength of the particle layer | 4.8 | 6.6 |
  | Its depth and width, m | 48, 24 | 54, 30 |
  | Dissolved carbon, mmol C/m2/yr | 1945 | 1700 |
  | Its reach, m | 63 | 70 |
  | Its power of the river load | 0.97 | 0.84 |
  | Eddy renewal, 1/yr | 0.133 | 0.112 |
  | Share of it in mild winters | 0.26 | 0.23 |

  The nitrogen input is the one that matters. Without it nitrate in 2018 stays at 3.2
  whatever else is fitted. What falls from the air alone is put at about 190 (for 2014, organic
  nitrogen included; read as a search excerpt only), so 20.5 is not high. Nitrogen in
  the dissolved matter was tried too and brought nothing.
- Result:

  | | v0.70 | v0.71 | Measured |
  |---|---|---|---|
  | NH4 on sigma-t 16.5, 1988, umol/kg | 26 | 14 | 13-15 |
  | H2S on sigma-t 16.5, 1988 / 2001 / 2003 | 32 / 29 / 30 | 30 / 27 / 27 | 28 / 27 / 30 |
  | H2S at 200 / 300 m, constant conditions | 30 / 87 | 29 / 86 | 28 / 81 |
  | Highest nitrate 1977-84 / 1985-89, umol/kg | 6.1 / 6.0 | 5.1 / 5.6 | 7.3 / 5.4 |
  | The same, 1993-98 / 2017-19 | 6.9 / 4.1 | 6.0 / 4.5 | 5.3 / 4-5.7 |
  | The same, 1955-69 | 6.6 | 4.4 | 2-3 (papers), up to 8 (casts) |
  | Oxygen stock, rms error, mol/m2 | 2.3 | 2.2 | - |
  | The same, mean error since 2001 | +2.3 | +1.9 | - |
  | O2 on sigma-t 14.7 / 15.4, 2015-19, umol/kg | 147 / 25 | 132 / 21 | 137 / 23 |
  | Suboxic layer, 1980s / 1990s / 2010-14 / 2015-19 / 2020-24, m | 28 / 30 / 39 / 39 / 37 | 27 / 28 / 40 / 42 / 39 | 27 / 26 / 38 / 34 / 27 |

- Futures: chemocline of 2099 at 131, 112 and 98 m (was 132, 115 and 103).
- Costs: nitrate around 1980 is 2 umol/kg too low (was 1). The section has less nitrate: 2.6-3.6
  in 2018 (was 2.9-3.6) and 2.2-3.1 in 2025. The suboxic layer of 2020-24 is 12 m too thick (was
  10). Oxygen before 1993 on sigma-t 14.7 is about 10 lower and was already too low.
- Not solved: phosphate and nitrate of the composite are still read by depth and have the same
  fault. Phosphate is now the largest misfit against it, and that misfit says as little as the
  sulfide one did. (Settled in D109: for phosphate the model was wrong as well.) Deep sulfide creeps up under constant conditions, to 412 at 2,000 m after 300 years
  (measured about 373).
- Ensembles: with the scan of D96 repeated (192 runs, 62 kept), interior Kz starts at 0.78 (was
  0.75). Alone, 0.75 puts the chemocline of 2025 at 141 m, just past the limit, and misses the
  suboxic layer by 17 m (allowed 11). At 0.78 it is 139 m and 15 m. Six of the 62 kept runs lie below 0.78,
  two above 1.5.
- The 10,000-year test passes; mean phosphate ends at 7.7 umol/kg (was 6.9, observed 7-8).
  `web/emulator.json` is retrained (192 runs).
- Tests: a new one compares sulfide and ammonium with the three cruises on six density layers.
  No limit was loosened.

## D109 — The oxides trap phosphate (v0.72.0)
Follows D108, which left phosphate and nitrate of the composite profile read by depth.
- Both are now medians of the same R/V Knorr cruises on density layers (docs/OBSERVED.md). The old
  profile had 3.0 umol/kg of phosphate at 120 m, where the cruises give 0.4, and 6.8 at 300 m (5.2).
- Unlike sulfide, the model was wrong too, and it hid behind the wrong target. It held 4-5 umol/kg
  between the surface layer and the sulfide. All three cruises have about 1 there, a dip to 0.4 at
  sigma-t 15.8, a rise to 6 at 16.2 and 4.9 at 16.5.
- Cause: the trap was in the code but far too weak. Sinking manganese and iron oxides take up phosphate
  above the sulfide and release it where they dissolve. The rate was 0.022 per year, chosen
  because a faster one piled phosphate up. It piled up because the release was spread over 70 m
  and nearly all of it stayed in that layer.
- Changed:

  | | v0.71 | v0.72 |
  |---|---|---|
  | Uptake by oxides, 1/yr | 0.022 | 0.7 |
  | Oxides at which it is half as fast, umol/kg | 0.002 | 0.004 |
  | Sulfide at which they dissolve, umol/kg | 3 | 0.3 |
  | Release fades over, m | 70 | 13 |
  | Share released there | 97% | 82% |
  | The rest | buried | to the bed, which returns 73% |
  | Nitrogen from rivers and rain to the open sea, mmol/m2/yr | 20.5 | 26 |

- The bed's 73% is the measured share already used for sinking matter, not a new constant. The first
  attempt buried all of the rest: the 10,000-year run then ended at a mean of 3.3 umol/kg
  instead of about 7. Releasing it in the bottom cell alone gave 12 at 2,000 m (8.3 measured), so it
  is released evenly through the sulfidic water, whose sides are bed at every depth.
- The nitrogen input goes up because less phosphate at the surface means less N2 fixation.
  Without it nitrate in 2018 would fall to about 3.8.
- On the shelf the oxides take up none. There the faster rate would have removed phosphate for
  good, and the bed is near enough to give it back.
- Result, umol/kg:

  | | v0.71 | v0.72 | Measured |
  |---|---|---|---|
  | PO4 on sigma-t 15.4, 1988 / 2001 / 2003 | 4.3 / 4.3 / 4.3 | 1.0 / 1.0 / 0.9 | 1.1 / 1.0 / 1.2 |
  | PO4 on 15.8 | 4.6 / 4.7 / 4.7 | 1.1 / 1.0 / 1.0 | 0.4 / 0.4 / 1.2 |
  | PO4 on 16.2 | 5.4 / 5.3 / 5.4 | 5.2 / 4.4 / 4.6 | 5.9 / 5.4 / 6.1 |
  | PO4 on 16.5 | 6.0 / 6.0 / 6.0 | 4.9 / 5.3 / 5.3 | 4.9 / 4.8 / 5.0 |
  | PO4 at the surface, May-July | 1.8 | 0.4 | below 0.1 |
  | Mean PO4 after 10,000 years | 7.7 | 8.2 | about 6.9 |
  | Highest nitrate 1977-84 / 1985-89 / 1993-98 / 2017-19 | 5.1 / 5.6 / 6.0 / 4.5 | 5.1 / 5.7 / 6.2 / 4.4 | 7.3 / 5.4 / 5.3 / 4-5.7 |

- The 10,000-year run starts from a lake, so it owes nothing to the composite. It ends with the same
  step: 1.0 on sigma-t 15.4 and 5.9 on 16.2.
- Oxygen, sulfide, ammonium and the shelf hardly change. Futures: chemocline of 2099 at 132, 113
  and 97 m (was 131, 112 and 98).
- Costs: the 10,000-year run now holds too much phosphate, 8.2 on average. Under constant conditions
  it creeps up further, to 9.3 after 5,000 years. Nitrate of 1993-98 is 0.2 higher and was already too high. In
  the section nitrate is 0.1 lower: 2.5-3.5 in 2018.
- Not solved: the rise of phosphate sits about 0.05 in sigma-t too deep, and the dip at 15.8 is
  missing. Manganese is the last field of the composite still read by depth.
- Tests: a new one compares phosphate with the three cruises on twelve density layers; v0.71 fails it.
  No older limit was loosened. `web/emulator.json` is retrained (192 runs).

## D110 — Deep manganese does not come from the deep bed (v0.73.0)
Follows D109, which left manganese as the last field of the composite read by depth. Its
oxides drive the new phosphate trap, so a wrong target could have bent that fit.
- The target was wrong in shape, not only in depth. It rose steadily to 9.5 umol/kg at
  2,200 m. Casts of 2015 have a maximum of 8-9 near sigma-t 16.4 and about 5 from 1,000 m down,
  and Spencer & Brewer (1971) describe the same shape (docs/OBSERVED.md).
- The model was right around the sulfide onset and wrong at the bottom: 9.2 at 2,000 m. The deep bed
  gave off manganese into the bottom cell without a measurement behind it, held back only by
  precipitation above 9. Water that is poorer near the bed than above cannot be fed from there.
- Removing that source is not enough: the deep water then drains, to 1.0 after 6,000 years.
- Tried and not used: shelf particles that dissolve at the sulfide onset, 3-10 mmol/m2/yr. They
  only raise the maximum, where the excess precipitates; the deep water drains as before.
- Changed:

  | | v0.72 | v0.73 |
  |---|---|---|
  | Manganese of the composite and of the start | by depth / 7 umol/kg in deep water | casts on density layers |
  | Release by the deep bed, umol/kg/yr in the bottom cell | 0.35 | none |
  | Supply to the sulfidic water by shelf particles, evenly over depth, mmol/m2/yr | - | 3 |

- The 3 is fitted to hold 5 umol/kg; 2 gives 3.7 after 6,000 years and 4 gives 6.5. Sinking
  particles of 2015, at the model's sinking speed of 550 m/yr, would carry some 3-25.
- Result, umol/kg:

  | | v0.72 | v0.73 | Measured |
  |---|---|---|---|
  | Mn at 1,000 / 1,500 / 2,000 m, 2015 | 6.7 / 7.3 / 9.2 | 4.9 / 5.0 / 5.1 | 4.6 / 5.0 / 5.1 |
  | Mn on sigma-t 16.5 / 17.0, 2015 | 8.8 / 6.5 | 8.7 / 5.5 | 8.0 / 5.8 |
  | Deep Mn after 1,000 / 6,000 years, constant conditions | 9.2 / - | 5.0 / 5.1 | 5.1 |
  | Misfit to the new composite (RMSE) | 1.58 | 0.73 | - |

- The phosphate trap of D109 stands: the oxides peak at 76 nmol/kg at 138 m as before, and
  phosphate does not move. Neither do oxygen, sulfide and the futures. Deep alkalinity rises by 8.
- Not solved: in 2015 manganese starts 0.07 in sigma-t too high up, and the maximum is about 1
  too high. The phosphate misfits of D109 remain; manganese is not their cause.
- Tests: a new one compares manganese with the casts of 2002 and 2015 and with the deep water; v0.72 fails
  it at the bottom. No older limit was loosened. `web/emulator.json` is not retrained: its outputs do not depend on
  manganese (a 64-run training gives the same skill before and after).

## D111 — The rivers bring less phosphate than nitrogen suggests (v0.74.0)
Follows D109, whose costs were a deep phosphate store that grows without end: a mean of 8.1 umol/kg after
the 10,000-year run, against about 6.9 in the sea, and 9.3 after 5,000 years at today's load.
- Measured budget (Dijkstra et al. 2014, PLoS ONE 9, e101139): the store grows by less than 5% in 1,000
  years. The deep basin buries some 1.1 mmol/m2/yr. Burial and growth together
  need a net supply of about 1.5. The model grew by 8.5% in 1,000 years.
- Where it came from: the model already buries more than measured (1.5), so burial is not too weak. Its
  net supply was too large, 2.8: 2.0 from rivers and rain and 0.8 by way of the shelf.
- Part of the creep was no fault. Today's load held for millennia has never happened. At 0.3 of it
  v0.73 was steady. The 10,000-year run uses the lower loads of the past and still ended too high.
- Changed:

  | | v0.73 | v0.74 |
  |---|---|---|
  | Nitrogen per phosphorus in the input from land | 20 | 41 |
  | Nitrogen from rivers and rain to the open sea, mmol/m2/yr | 26 | 30 |

- The 41 is the ratio in the rivers after Kocak et al. (2016), read as a search excerpt. The same
  source gives 13-14 for what falls from the air, so the true mix is lower; the phosphate released by river particles
  (0.6 mmol/m2/yr) comes on top and is not changed.
- The 30 is fitted: less phosphate means less N2 fixation, and nitrate in 2018 would have dropped to 4.2.
- Tried and not used: river particles that release 0.2 instead of 0.6. With the old nitrogen the
  10,000-year run then ends at 6.3, and nitrate falls further.
- Result, umol/kg:

  | | v0.73 | v0.74 | Measured |
  |---|---|---|---|
  | Growth of the store in 1,000 years, today's load | 8.5% | 4% | below 5% |
  | Same at 0.45 of the load, as before fertilisers | - | 0% | - |
  | Mean PO4 after 5,000 years at today's load | 9.3 | 8.0 | - |
  | Mean PO4 after the 10,000-year run | 8.1 | 6.8 | about 6.9 |
  | The same at 500 / 1,000 / 2,000 m | 7.4 / 8.7 / 9.9 | 6.1 / 7.3 / 8.4 | 6.1 / 7.7 / 8.3 |
  | PO4 at the surface, May-July | 0.4 | 0.15 | below 0.1 |
  | Highest nitrate 1977-84 / 1985-89 / 1993-98 / 2017-19 | 5.1 / 5.7 / 6.2 / 4.4 | 5.3 / 5.9 / 6.4 / 4.4 | 7.3 / 5.4 / 5.3 / 4-5.7 |

- Oxygen, sulfide, the suboxic layer and the futures move by 1 m or 2 umol/kg at most: chemocline of 2099 at 132, 113 and
  96 m (was 132, 113 and 97).
- Costs: nitrate of 1985-98 is 0.2 higher and was already too high. In the 10,000-year run phosphate just below
  the sulfide onset is now low, 4.6 on sigma-t 16.2 (5.4-6.1 measured).
- Not solved: the net supply is still about 2.0, above the 1.5 of the budget, and burial above the 1.1. The model also
  buries most of its phosphorus by way of the oxides; sediment work (Dijkstra et al. 2018, abstract only) finds
  mostly organic phosphorus. The amounts fit better than the path.
- Tests: a new one holds the growth in 1,000 years below 5% at today's load and near zero before
  fertilisers; v0.73 fails it. The 10,000-year test now wants a mean of 6.0-7.8 (was 5-9), which v0.73 fails too.
  No older limit was loosened. `web/emulator.json` is retrained (192 runs, same skill).

## D112 — Oxygen is used in the seasonal thermocline (v0.75.0)
Asked to work on the oxygen excess since 2001 (D93, D94, D108): 1.9 mol/m2 above the Copernicus series.
- Two of the numbers behind that excess were not what they seemed.
  - The test compared the model's Septembers with a record of yearly means. Septembers hold 0.8 less, so
    against that record the excess was really 2.7.
  - The record itself is low. 27 Black Sea floats with oxygen sensors, read for this (docs/OBSERVED.md),
    average 17.8 in 2012-2021; the record gives 16.2. Against the floats at the same dates
    v0.74 was 1.0 too high.
- Where that 1.0 sat: at 25-60 m, some 25-35 umol/kg too much. Oxygen ran out at about the right depth.
  From spring to autumn the floats lose 34 umol/kg at 20-50 m; the model lost 12.
- Cause: nothing used oxygen there. Sinking matter was respired below 50 m only and dissolved carbon
  below 73 m. The gap was not new in 2001: the casts of 1985-1999 show the same excess, 17-43 umol/kg at
  20-50 m.
- Changed:

  | | v0.74 | v0.75 |
  |---|---|---|
  | Dissolved carbon respired at 20-50 m, mmol C/m2/yr | 0 | 550 |
  | Top of its respiration further down, m | 73 | 76 |
  | Eddy renewal, 1/yr | 0.112 | 0.118 |

  The 550 is fitted to the float seasons and follows the river load like the rest. It is booked as before:
  carbon and oxygen only. The other two give back the oxygen that then no longer
  reaches 80-100 m; without them manganese and the oxygen of the section's western slope miss their tests.
- Tried and not used: a full refit of six constants. It gained another 10%, but put 1993-1996
  2.9 mol/m2 too low (limit 2.5). With that limit kept it gained 6% over the three constants
  above, too little to move more of them. Less oxygen in the
  water the eddies bring (250 instead of 290), and shallower winter mixing: both leave the upper water too rich.
- Result:

  | | v0.74 | v0.75 | Measured |
  |---|---|---|---|
  | O2 at 20-50 m by season, rms error, umol/kg | 23 | 9 | - |
  | Stock against floats, 2012-2022, mol/m2 | +1.0 | -0.1 | - |
  | Stock against Copernicus since 2001, yearly means, mol/m2 | +2.7 | +1.7 | - |
  | Yearly rms error against it, mol/m2 | 2.45 | 2.12 | - |
  | Oxygen lost 1955-2015 | 31% | 35% | 44% |

- Costs: 1993-1996 is 2.1 mol/m2 too low (was 1.6). Oxygen on sigma-t 14.7 is 4-17 umol/kg lower in every
  period: better in 2010-2014 (129, measured 118), worse before 2000 and in 2020-2024 (145, measured 184).
  Over all layers the misfit is the same (0.85, was 0.84). The suboxic layer of 2020-2024
  is 13 m too thick (was 12), at the limit of its test. The shelf bed holds 3 umol/kg less. Under
  constant conditions the misfit to the composite oxygen profile is 9.2 (was 8.4): better at 30-50 m, 7-12 lower at 60-70 m.
- Futures: chemocline of 2099 at 131, 111 and 93 m (was 132, 113 and 96), September shelf oxygen 143, 7 and 0
  (was 148, 9 and 0).
- Not solved: a third of the summer loss at 20-50 m. Which source is right for the stock is open;
  the floats are not corrected for place. At 80-100 m the model still
  holds 10-20 umol/kg less than the floats in depth, though not on density layers.
- Tests: the oxygen record is now compared as yearly means, with the same limits; v0.74 fails that. A new
  one compares oxygen at 20-50 m by season with the floats; v0.74 fails it too. No older limit was loosened.
  `web/emulator.json` is retrained (192 runs).

## D113 — Eddies bring cold and warmth down (v0.76.0)
Asked to work on the slow warming and the oxygen after the cold winters of 1985-1994. On sigma-t 15.4 the
model warmed by 0.02 degC from 1994 to 2001, against 0.48 measured.
- The fault was in 1994, not in 2001: 7.90 against 7.48, then 7.90 against 7.96. The layers had not cooled
  enough. Temperatures of about 30,000 casts on five layers (docs/OBSERVED.md) show it over the whole
  record: swings too small everywhere, too warm until 1994, too cold after 2015.
- Cause: the eddies brought down the oxygen of the cold layer but not its temperature. D91 had tried that
  and the fits turned it off. Repeated here with water as cold as the core, it cools the
  layers by 0.5 degC on average, so the fits were right to refuse it.
- The source was wrong, not the idea. No surface water is dense enough for these layers; what
  reaches them is a mix of core and deep water. In the casts the layers do lie on the straight line between the
  two in temperature and salinity, to 0.00-0.04 degC on average over 61 years.
- Changed:

  | | v0.75 | v0.76 |
  |---|---|---|
  | Temperature brought by the eddies | none | the mixing line from the cold core to 200 m, at the rate of the oxygen |
  | Sulfide at which the oxides release phosphate, umol/kg | 0.3 | 0.1 |

- The first has no constant of its own: 160 or 250 m instead of 200 gives the same. Salinity changes with the temperature so that
  the density stays. Refitting eight constants on top gained 1%, so none was moved.
- The second was needed because colder layers shift a little against the phosphate: on 16.1 in 2003 the miss
  went from 2.48 to 2.69, with a limit of 2.5. The limit stays. The constant was fitted in D109, whose known
  fault was a rise that sits too deep, and 0.1 repairs part of it.
- Tried and not used: oxygen on the same line, 290 umol/kg at the core and none in the deep water, or
  the core's own oxygen. It is the more consistent picture, but even refitted it is worse: a score of 478 and 372 against
  281, with the sulfide too high up or the upper water too poor.
- Result:

  | | v0.75 | v0.76 | Measured |
  |---|---|---|---|
  | Temperature on sigma-t 15.4, 1994 / 2001, degC | 7.90 / 7.89 | 7.53 / 7.76 | 7.48 / 7.96 |
  | rms error on 14.7 / 15.0 / 15.4 / 15.8 / 16.2, five-year means | 0.25 / 0.27 / 0.24 / 0.20 / 0.14 | 0.21 / 0.20 / 0.17 / 0.15 / 0.11 | - |
  | PO4 against three cruises, rms, umol/kg | 0.80 | 0.69 | - |

- Oxygen hardly moves, so this does not solve it. But the fault was misread: on 15.4 oxygen falls by 41 umol/kg from
  1994 to 2001 and the measured fall is 43. The level is about 25 too high in both years.
- Futures: chemocline of 2099 at 130, 110 and 93 m (was 131, 111 and 93), September shelf oxygen 142, 7 and 0 (was 143, 7 and 0).
- Costs: nitrate is about 0.1 higher in most periods and was already too high in 1985-2003. PO4 at the surface is 0.2 (was 0.15, measured below 0.1).
  1993-1996 is 2.3 mol/m2 too low in oxygen (was 2.1, limit 2.5).
- Not solved: half of the warming after 1994. After 2019 the layers are up to 0.4 degC too cold, because the record
  of the winters ends there and the model goes on with the mean of 2009-2019. The casts show that the
  winters since were milder.
- Tests: a new one compares temperature on five density layers with the casts and asks for warming from 1994 to
  2001; v0.75 fails it. No older limit was loosened. `web/emulator.json` is
  retrained (192 runs, same skill).

## D114 — Measured winters to 2026 (v0.77.0)
Asked to extend the record of the winters, which ended in 2019. After it the model used the mean of 2009-2019,
a third of today's cold water.
- Source: cold content from the casts and 1,147 new Argo profiles, by the definition of the published
  record. On the years they share the two agree (correlation 0.995 since 2003, slope 1.01; docs/OBSERVED.md).
- Finding: 0, 2, 28, 6, 0, 14 and 3 MJ/m2 for 2020-2026, against 60 assumed. Five of the seven winters formed next to nothing.
- Cold content stops at zero while the core still warms, from 8.34 degC in 2019 to 8.86 in 2024. Winters without cold
  water therefore get a negative value from the core temperature. It sets the surface
  temperature; for oxygen and mixing it counts as zero.
- This tests the share of the oxygen supply that goes on without cold water (D92), fitted before such
  winters were known. With the old share the model has 17 umol/kg on sigma-t 15.4 in 2020-2024 (measured 37)
  and sulfide from sigma-t 16.04 (16.10-16.15).
- Changed:

  | | v0.76 | v0.77 |
  |---|---|---|
  | Winters 2020-2026 | mean of 2009-2019 | measured |
  | Winters after the record, share of today's cold | 0.33 | 0.21 (mean of 2009-2026) |
  | Share of the oxygen supply without cold water | 0.23 | 0.30 |
  | Range of interior Kz in the ensembles | 0.78-1.5 | 0.78-1.45 |

- Why 0.30: the total misfit is flat up to there (288.6 at 0.23, 289.1 at 0.30) and grows after it (292.3 at 0.37,
  299.6 at 0.45), while oxygen of 2015-2024, nitrate of 2017-2019 and the sulfide depth all improve. The
  stock since 2012 pulls the other way. So the choice rests on the last ten years, not on the whole record.
- Range of Kz: the scan of D96 repeated (192 runs, 44 kept); 42 of the 44 lie at or below 1.45. At 1.5 alone the sulfide of 2025 is
  at 103.4 m, past the limit of 104 that its test sets.
- Result:

  | | v0.76 | v0.77 | Measured |
  |---|---|---|---|
  | Temperature on sigma-t 14.7 / 15.0 / 15.4, 2020-2024, degC | 8.55 / 8.50 / 8.47 | 8.81 / 8.64 / 8.52 | 8.80 / 8.71 / 8.76 |
  | Oxygen on 14.7 / 15.0 / 15.4, 2015-2019, umol/kg | 121 / 69 / 20 | 124 / 72 / 23 | 137 / 75 / 23 |
  | The same, 2020-2024 | 144 / 84 / 25 | 130 / 75 / 20 | 184 / 107 / 37 |
  | Highest nitrate, 2017-2019, umol/kg | 4.5 | 4.7 | 4-5.7 |
  | Chemocline 2025, m | 127 | 120 | 117-127 |

- Futures: chemocline of 2099 at 128, 116 and 102 m (was 130, 110 and 93), September shelf oxygen 141, 7 and 0. The new record
  alone gives 124, 110 and 93; the rest is the new share. The change since 2025 on the Middle road is now -6 m (-15 to -1; was
  -13, -24 to -7), partly because 2025 itself lies higher.
- Costs: oxygen in 2020-2024 was too low and is now lower. The old winters hid part of that miss. A share above 0.45 would be needed
  to repair it, which spoils the rest. Oxygen rose on every layer from 2015-2019 to 2020-2024
  in the casts, while the winters got milder; nothing in the model does that.
- Not solved: that rise, and the layers from 15.4 down, still 0.2-0.3 degC too cold.
- To know: the first winters after 2026 are colder than those just measured, since the mean from 2009 holds the cold ones of 2012
  and 2017. So the chemocline sinks by 4 m to 2036 before it rises.
- Tests: temperature on 14.7 and 15.0 in 2020-2024 must be within 0.15 degC (v0.76 misses it, by 0.2-0.3), and the winters of
  2020-2026 must form under 5% of today's cold water. Two tests that name the end of the record now name
  2026. No limit was loosened. `web/emulator.json` is retrained (192 runs, same skill).

## D115 — Salt, not cold, brought the oxygen after 2020 (v0.78.0)
Asked why oxygen rose on every density layer after 2020 while the winters formed almost no cold water, which D114 left open.
- A small part is a fault of the sensors. The salinity of two floats had drifted by up to 0.25, which puts oxygen-rich water on too
  dense a layer: 9 of the 184 umol/kg on sigma-t 14.7 (docs/OBSERVED.md). The table is corrected.
- The rest is real, and salt explains it best. The surface went from salinity 18.1 in 2010-2014 to 18.6 in 2020-2024 and 18.8 since.
  Salt weighs more than cold: winter water reached sigma-t 14.4 in 2022-2026 against 13.9-14.1 in most
  winters up to 2016, though it was warmer. Oxygen on 14.4 and 14.7 follows that density (correlation 0.97 and 0.86 over 14
  years), not the cold content (-0.2).
- The sea did not gain oxygen. The stock stayed at 15-20 mol/m2; the layers came up to where winter mixing reaches.
- The model could not show it: its eddy renewal followed the cold water alone.
- Changed:

  | | v0.77 | v0.78 |
  |---|---|---|
  | Eddy renewal, timelines | cold water | cold water, plus 3 x today's rate per unit of surface salinity above 18.1 |
  | Reach of the new part | - | down to sigma-t 14.4, then fading by e per 0.4 |
  | Share of the oxygen supply without cold water | 0.30 | 0.23, as before D114 |
  | Records of salinity and layer depths end in | 2020-2024 | 2025-2026 |
  | Range of interior Kz in the ensembles | 0.78-1.45 | 0.78-1.35 |

- The 0.30 of D114 was raised to make up for this gap; with the salt the total misfit prefers 0.23 again.
- The gain and the fade are fitted (total misfit 282.9; 287.3 without). A gain of 3 with a fade of 0.5 fits 2020-2024 better,
  but puts 36 umol/kg on 15.4 in the section, past its limit of 35.
- Check on years that say little about the fit: 1955-1999 improves on 14.7 (rms 31 to 28 umol/kg) but over all six layers gets slightly
  worse (1.52 to 1.57 in units of their scatter). So the old casts support the salt near the top and do not confirm it deeper down.
- Range of Kz: the layers of 2025 now lie 3 m higher, so 1.45 put the sulfide at 103 m, past the 104 of its test. In the repeated scan
  (192 runs, 44 kept) 40 of the 44 lie at or below 1.35.
- Result, umol/kg:

  | | v0.77 | v0.78 | Measured |
  |---|---|---|---|
  | Oxygen on 14.7 / 15.0 / 15.4, 2015-2019 | 124 / 72 / 23 | 131 / 77 / 24 | 137 / 75 / 23 |
  | The same, 2020-2024 | 130 / 75 / 20 | 151 / 91 / 26 | 175 / 101 / 34 |
  | Rise between the two | 6 / 3 / -3 | 20 / 14 / 2 | 38 / 26 / 11 |
  | Suboxic layer 2020-2024, m | 40 | 36 | 27 |
  | Chemocline 2025, m | 120 | 118 | 117-127 |

- Futures: chemocline of 2099 at 128, 115 and 102 m (was 128, 116 and 102), September shelf oxygen 148, 10 and 0 (was 141, 7 and 0). The
  change since 2025 on the Middle road is -3 m (-14 to +4; was -6, -15 to -1).
- Costs: the stock of 2017-2021 is 2.0 mol/m2 above the Copernicus record (was 1.4). Sulfide in 2022 starts at sigma-t 16.07 (16.10-16.15 measured; v0.77: 16.08).
- Not solved: half of the rise, most of it on 15.4 and deeper. Why the surface became saltier is not explained either: it is an
  input. The futures keep the salinity of 2025-2026, so they also keep its oxygen; if the surface freshens again, they are too optimistic.
- Tests: a new one asks for the rise on 14.7 and 15.0 from 2015-2019 to 2020-2024; v0.77 fails it. No limit was loosened.
  `web/emulator.json` is retrained (192 runs, same skill).

## D116 — Respiration moves with the layers, and salt fades as a bell curve (v0.79.0)
Follows D115, which left half of the rise after 2020 open, most of it on sigma-t 15.4 and deeper.
- Two faults hid it. Respiration stayed at fixed depths while the layers rose by some 20 m, so risen layers met more of it;
  mixing and the plume had moved since D106, respiration in the section since D100. And the effect of salt faded
  exponentially: too fast at 15.0-15.6, too slowly near 16, where sulfide starts.
- Changed. No constant is added; seven are refitted:

  | | v0.78 | v0.79 |
  |---|---|---|
  | Respiration of dissolved carbon and particles, timelines | fixed depths | on the layers of 1985-1999, same total per area |
  | Fade of the salt renewal below sigma-t 14.4 | exp(-x / 0.4) | exp(-(x / 0.75)^2) |
  | Salt renewal per unit of salinity | 3.0 | 3.7 |
  | Eddy rate, 1/yr | 0.118 | 0.122 |
  | Share of the supply without cold water | 0.23 | 0.28 |
  | Dissolved carbon, mmol C/m2/yr | 1700 | 1920 |
  | Its power of the river load | 0.84 | 0.70 |

- How sure is each part? The curve does most of the work. Each variant was refitted within the test limits; misfit to
  the float years 2013-2026, which were not fitted one by one but share casts with the five-year means that were:

  | | v0.78 | Curve only | Curve and respiration | Measured |
  |---|---|---|---|---|
  | Total misfit, 1955-2024 | 282.9 | 265.6 | 274.5 | - |
  | Float years, six-layer scatter units (squared) | 2.50 | 1.97 | 1.43 | - |
  | Rise on 15.4, 2013-19 to 2020-26, umol/kg | 2.6 | 8.0 | 12.6 | 18.8 |
  | The same on 15.6 | -1.7 | 1.2 | 5.4 | 8.2 |
  | Correlation of the years on 15.6 | 0.05 | 0.58 | 0.86 | - |

  The curve alone fits the whole record slightly better, both together fit the recent years clearly better. Respiration was kept for
  the second reason and because it then follows the same rule as mixing and plume. Moving respiration without
  the new curve makes things worse (292.9).
- Result, umol/kg:

  | | v0.78 | v0.79 | Measured |
  |---|---|---|---|
  | Oxygen on 14.7 / 15.0 / 15.4 / 15.6, 2015-2019 | 131 / 77 / 24 / 10 | 128 / 70 / 23 / 11 | 137 / 75 / 23 / 12 |
  | The same, 2020-2024 | 151 / 91 / 26 / 9 | 153 / 90 / 33 / 15 | 175 / 101 / 34 / 17 |
  | Rise between the two | 20 / 14 / 2 / -1 | 25 / 20 / 10 / 4 | 38 / 26 / 11 / 5 |
  | Suboxic layer 2020-2024, m | 36 | 34 | 27 |
  | Sulfide starts in 2022 at sigma-t | 16.07 | 16.09 | 16.10-16.15 |
  | Oxygen loss 1955-2015 | 35% | 37% | 44% |
  | Chemocline 2025, m | 118 | 120 | 117-127 |

- The bell curve is a choice of shape, not a measurement. Winter water of 2020-2026 was denser than 14.4 in 37% of the profiles,
  than 14.6 in 10% and than 14.8 in 1%, and never reached 15.0. What the model gives 15.0-15.6 must be carried on by eddies.
- Tried and not used: a second exchange with fresh winter water along the mixing line. It improves the temperature of
  the layers (rms 0.12 instead of 0.16 degC on 15.4) but needs three more constants, and none of its fits matched 2020-2024 better than this.
- Futures: chemocline of 2099 at 129, 116 and 104 m (was 128, 115 and 102), September shelf oxygen 151, 11 and 0.
- Range of Kz: unchanged. In the repeated scan 1.35 puts the sulfide of 2025 at 108 m and 0.78 at 130 m, inside the limits of its test.
- Costs: over 1955-1999 the layers fit as before (1.63 against 1.62 in units of their scatter). Nitrate is 6.5 in 1985-1989 (was 6.0,
  measured 5.4) and 4.3 in 2017-2019 (was 4.6; 4-5.7). The section's centre has 2.51 of nitrate, just above its limit of 2.5, and
  34.6 umol/kg on 15.4 in the south (limit 35, measured 23). The suboxic layer of 2010-2014 is 43 m (was 41, measured 38).
- Not solved: a third of the rise on 14.7 and a quarter on 15.0. The rise is sharper in single years than in the model (237 on 14.7 in
  2026, model about 182). Layers from 15.4 down are still 0.2-0.3 degC too cold in 2020-2024.
- Tests: the one for the rise now asks for 15.4 as well (at least +6); v0.78 fails it. No limit was loosened.
  `web/emulator.json` is retrained (192 runs, same skill).
