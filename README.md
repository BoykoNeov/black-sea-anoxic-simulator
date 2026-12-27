# Black Sea Anoxic Simulator — Rust physics core

A structured, dependency-free Rust implementation of the Black Sea
anoxic-sea simulator: three coupled 1-D columns (NW shelf, Bulgarian
coast, 2,200 m deep basin) with seasonal forcing, density-dependent mixing, an explicit
nutrient cycle, redox chemistry, a Bosphorus inflow plume, sediment
fluxes, and Rim-Current exchange. See `docs/PHYSICS.md` for equations,
parameters, sources, and known limitations, and `docs/DECISIONS.md`
for the full project documentation and decision log (every design
decision, its rationale, alternatives and consequences).

**Zero external crates.** Once a Rust toolchain is installed, the
project builds and runs fully offline, and produces a single
self-contained executable.

## Try it in the browser

Live version (single-file WASM build, same Rust core):
<https://BoykoNeov.github.io/black-sea-anoxic-simulator/>
Source: <https://github.com/BoykoNeov/black-sea-anoxic-simulator>

## Run on Windows (offline)

1. Install Rust once from <https://rustup.rs> (needs internet for this
   one step only), or copy the prebuilt `black-sea.exe` /
   `black-sea-gui.exe` to the PC. Double-clicking `black-sea-gui.exe`
   opens the GUI in your browser (served from localhost by the exe
   itself — no installation, no internet).
2. Double-click `build-windows.bat`, or in a terminal:

```bat
cargo build --release
target\release\black-sea.exe validate
target\release\black-sea.exe compare
target\release\black-sea.exe ensemble --path middle --members 64 --out members.csv --bands bands.csv
target\release\black-sea.exe timeline --path recovery --out series.csv
target\release\black-sea.exe run --scenario eutrophication --years 60 --out profile.csv
```

No network access is needed after the toolchain is installed
(`cargo build --offline` also works; there are no dependencies to fetch).

## Commands

| Command | What it does |
|---|---|
| `run --scenario NAME --years N [--out profile.csv]` | Fixed-forcing scenario; prints diagnostics + wreck preservation |
| `timeline --path recovery\|middle\|fossil [--out series.csv]` | 1950–2100 with historical forcing |
| `compare [--rim X]` | All three futures side by side |
| `ensemble [--path P \| --scenario NAME] [--members N] [--seed S] [--out members.csv] [--bands bands.csv]` | Parameter-uncertainty ensemble: Latin hypercube over 11 uncertain parameters, p10/median/p90 bands + Spearman sensitivities |
| `validate` | 300-year modern spin-up checked against observed anchors |
| `history-match [--members N] [--waves 1\|2] [--cutoff I] [--out retained.csv]` | Optional: constrain the ensemble against observed anchors (implausibility / NROY) |
| `gui [--port N] [--no-open]` | Local GUI in your browser (same as `black-sea-gui.exe`) |
| `paleo [--catastrophic]` | Holocene reconnection 10,000 BP to present |
| `paleo-ensemble [--members N] [--seed S] [--catastrophic]` | Unconstrained paleo parameter ensemble: onset/burial bands + sensitivities (history matching NOT applied) |
| `argo [--lon X] [--lat Y] [--years N] [--seed S] [--o2-drift X]` | Virtual BGC-Argo float: gyre drift, 10-day profiles, sensor noise/drift, RMSE vs observed composite |
| `report [--scenario-file s.json] [--format html\|md] [--out f]` | Self-contained HTML/Markdown report: diagnostics, profile chart, embedded scenario |
| `scenario [overrides] [--out s.json]` | Save scenario JSON + shareable query (same format as space save/load) |
| `places` / `story` / `game` | Place explorer / guided story chapters / manage-the-sea demo policy |

Overrides on `run`: `--nutrient --mixing --bosphorus --warming --rim`
(multipliers, 1.0 = modern). Scenarios: `modern`, `eutrophication`,
`preindustrial`, `warming3`, `open-strait`, `closed-strait`.

## Project layout

```
src/
  main.rs         CLI (run / timeline / compare / ensemble / validate)
  lib.rs          library root — embed the physics in your own code
  config.rs       parameters, scenarios, seasonal forcing, timeline
  grid.rs         non-uniform vertical grids, hypsometry
  eos.rs          EOS-80 density, N2, Garcia & Gordon O2 solubility,
                  Wanninkhof gas transfer
  state.rs        column state + observed-style initial profiles
  physics.rs      Kz(N2) mixing, implicit diffusion, convective
                  adjustment, surface forcing, Bosphorus plume,
                  Rim-Current exchange
  biogeochem.rs   production, Martin-curve export, redox ladder,
                  sediment fluxes
  diagnostics.rs  chemocline, suboxic layer, CIL, inventories, wrecks
  ensemble.rs     Latin-hypercube parameter ensembles, percentile
                  bands, Spearman sensitivities (parallel, seeded)
  history.rs      optional history matching vs observed anchors
  gui.rs/gui.html local server for the page + observation tools
  bin/black-sea-gui.rs  double-clickable GUI executable
  io.rs           CSV output
tests/validation.rs   EOS/solubility check values + model anchors
docs/PHYSICS.md       equations, parameters, sources, limitations
docs/DECISIONS.md     project history + decision log (read before changing things)
docs/WASM.md          WebAssembly build: same Rust core in the browser
web/src/              page source: markup, style, charts, logic, build.py
web/, index.html      generated page, JS wrapper, base64 module
```

## Tests

```bat
cargo test --release
cargo test --release --test validation -- --ignored
```

The second line is the 10,000-year paleo run (about a minute). GitHub
runs both on every push, plus `validate`, the WebAssembly and Windows
builds, and a check that the generated page matches `web/src`.

## Using it as a library

```rust
use black_sea::{Model, Params, Diagnostics};

let mut m = Model::new(Params::default());
m.run_years(100.0);
Diagnostics::of(&m).print("modern:");
```

## Ensembles / uncertainty

`ensemble` samples eleven uncertain parameters (nutrient load, mixing,
Bosphorus inflow, Rim Current, warming offset, interior Kz, production,
Martin-curve b, sediment fluxes, how much oxygen still goes down in mild
winters, future halocline depth) by Latin hypercube over plausible
ranges, integrates every member (in parallel across cores), and
reports p10/median/p90 for the September diagnostics, the fraction of
members with a hypoxic shelf, and Spearman rank sensitivities — which
uncertainty actually moves which output. `--out` writes one row per
member (parameters + outputs); `--bands` writes the yearly percentile
bands for timeline mode. Same seed + member count = same ensemble, on
any machine. Ranges and caveats: `docs/PHYSICS.md`.

Example (Middle road, 64 members, seed 42): September 2099 shelf-bottom
O2 median 12 umol/kg, p10-p90 1-85, with 77% of members hypoxic;
chemocline median 104 m (89-129). Most of that range is there in 2025
already; the change from 2025 to 2099 is -10 m (-18 to -4). Shelf O2 is
most sensitive to sediment fluxes, chemocline depth to deep mixing and
the Rim Current, and its change to the future depth of the halocline.

## GUI

`black-sea-gui.exe` (or `black-sea gui`) starts a tiny server on
127.0.0.1 and opens the same page as the live version in your default
browser. "Observation tools" at the top leads to four tools only the
native program has, run on all processor cores: large ensembles,
optional history matching, nudging toward the observed profile, and an
ensemble Kalman filter. Closing the console window stops it. Localhost
only, fully offline.

## History matching (optional)

The ensemble is unconstrained by default. `history-match` additionally
scores members against observed anchors (September 1988/2025:
chemocline, bottom H2S, anoxic volume, CIL core, deep T/S, O2 at
150 m, shelf O2; and the casts of 1955-2024: oxygen on density layers,
suboxic layer, density where sulfide starts) using an implausibility metric with an explicit
structural-discrepancy allowance, keeps members not ruled out
(worst I < 3), and reports retained-vs-all bands per future plus what
the observations teach about each parameter. `--waves 2` refocuses a
second ensemble inside the retained region. Only one member in four or
five is kept, so use `--members 96` or more. Retained means "not
implausible", not "probable" — see `docs/PHYSICS.md`.
