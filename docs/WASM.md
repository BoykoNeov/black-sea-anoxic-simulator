# WebAssembly build

The browser runs the **same Rust core** as the CLI/GUI — there is no
JavaScript port of the physics any more (decision D23, superseding
D16). Numbers in the browser are the Rust numbers, bit for bit.

## Build

```sh
./build-wasm.sh
```

This adds the `wasm32-unknown-unknown` target, builds the library
as a `cdylib`, and refreshes `web/`:

- `web/black_sea.wasm` — the module (zero imports; not in git)
- `web/black-sea.js` — dependency-free JS wrapper (typed results)
- `web/black-sea-base64.js` — generated base64 embed for
  single-file pages (no separate .wasm fetch needed)

- `web/index.html` and `index.html` — the finished single-file page,
  assembled by `web/src/build.py`

Page source is in `web/src/`: `index.html` (markup and text),
`style.css`, `charts.js` (chart toolkit) and `app.js` (page logic).
Edit those, never the assembled pages, then run
`python3 web/src/build.py`; the full script is needed only when the
Rust core changes. The core is embedded once and runs in background
workers, with separate workers for the game and the 10,000-year runs
because those keep state. Without worker support the page computes on
the main thread. The local GUI embeds the same page, so rebuild the
page before the executables.

No wasm-bindgen, no external crates: exports are plain
`extern "C"` functions that fill a static f64 buffer in linear
memory and return a pointer to it. The wrapper reads the buffer
into plain objects. Layouts are documented in `src/wasm.rs`.

## API (wrapper)

```js
import { initBlackSea } from './black-sea.js';
import { blackSeaWasmBytes } from './black-sea-base64.js';

const bs = await initBlackSea(blackSeaWasmBytes()); // or a URL
bs.run({nutrient, mixing, bosphorus, warming, rim, co2, years})
  // -> {diag, profile:{z,temp,sal,o2,h2s,no3,nh4,po4,mn2,mno2,
  //     fe2,feox,dic,alk,ph}, shelf:{z,o2,temp}}
bs.scenario('modern'|'eutrophication'|'preindustrial'|'warming3'|
            'open-strait'|'closed-strait', years)
bs.timeline('recovery'|'middle'|'fossil', rim)   // -> {diag, series[150]}
bs.compare(rim)                                  // -> 3 x {path, diag, series}
bs.member(path, {rim, members, seed, index})     // chunked ensembles
bs.ensemble(path, {rim, members, seed})          // bands + sensitivities
bs.history({members, seed, cutoff, waves})       // optional, D18
bs.validate()                                    // 300-yr spin-up
bs.section({years, nutrient, rim, warming, bosphorus})  // constant settings
bs.section({year: 2025, path, rim})              // after the real history, 1990-2099
```

`diag` fields: year, chemocline, suboxic, fish, anoxicPct,
bottomH2s, o2At100, o2At150, h2sAt200, cilTemp, cilDepth, shelfO2,
surfaceTemp, deepTemp, deepSal, surfacePh, deepPh, surfacePco2,
omegaArag, deepDic, deepAlk, deepMn2, mno2Peak, mno2PeakDepth,
deepFe2, romanWreck, greekWreck. All diagnostics are September
values.

## Performance notes

Single-threaded (wasm32-unknown-unknown has no threads here):
a 150-year timeline member is ~1.5 s CPU. For ensembles, loop
`bs.member(...)` with `await` yields between members so the page
can show progress and offer Cancel; `bs.ensemble(...)` and
`bs.history(...)` block until done and suit small member counts
or workers.

## Parity check (v0.70.0)

`bs.validate()` gives the numbers of `black-sea validate`: chemocline
150 m, Sep shelf O2 93, bottom H2S 407, surface pH 8.20, deep DIC 4129,
deep Mn2+ 9.7. `bs.compare(1)`: Sep-2099 shelf O2 151 / 10 / 0.

## v0.23.0 additions
- `bs_argo(lon,lat,years,seed,park,profile_depth,noise,o2_drift)`:
  header [n_cycles, rmse_o2, rmse_temp, rmse_sal, distance_km],
  per cycle 13 f64 + profile rows [z,temp,sal,o2,no3,ph].
  Wrapper: `argo({...})`.
- `bs_paleo_member(catastrophic,members,seed,index)`: headline
  outcomes + 11 sampled params + samples [bp,chemocline,
  bottom_h2s,burial,surface_sal]. Chunked per member for
  progress/cancel. Wrapper: `paleoMember({...})`.
  Unconstrained ensemble; history matching never applied.
