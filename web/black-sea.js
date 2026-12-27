// Black Sea simulator — WebAssembly wrapper around the Rust core.
// No dependencies. Usage:
//   import { initBlackSea } from './black-sea.js';
//   const bs = await initBlackSea('black_sea.wasm');        // or bytes
//   const r = bs.run({nutrient:1, mixing:1, bosphorus:1,
//                     warming:0, rim:1, co2:420, years:60});
//   r.diag.chemocline, r.profile.o2, ...
// For a single-file page, embed the wasm as base64 and pass the
// decoded Uint8Array. All results are September diagnostics.

const DIAG_KEYS = ['year','chemocline','suboxic','fish','anoxicPct',
  'bottomH2s','o2At100','o2At150','h2sAt200','cilTemp','cilDepth',
  'shelfO2','surfaceTemp','deepTemp','deepSal','surfacePh','deepPh',
  'surfacePco2','omegaArag','deepDic','deepAlk','deepMn2','mno2Peak',
  'mno2PeakDepth','deepFe2','romanWreck','greekWreck','coastO2','anchovyIndex','deepCh4','s0Peak','lakeNo3'];
export const PARAM_NAMES = ['nutrient','mixing','bosphorus','rim',
  'warmingOffset','kz','production','martinB','sediment',
  'winterlessShare','haloclineShift'];
const N_PARAMS = PARAM_NAMES.length;
export const PATHS = ['recovery','middle','fossil'];
export const SCENARIOS = ['modern','eutrophication','preindustrial',
  'warming3','open-strait','closed-strait'];

export async function initBlackSea(source) {
  const bytes = typeof source === 'string'
    ? await (await fetch(source)).arrayBuffer() : source;
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const e = instance.exports;
  const mem = () => new Float64Array(e.memory.buffer);
  const slice = (ptr, n) => mem().slice(ptr / 8, ptr / 8 + n);
  const diag = (a, at = 0) => Object.fromEntries(
    DIAG_KEYS.map((k, i) => [k, a[at + i]]));

  function readRun(ptr) {
    const head = slice(ptr, 34);
    const n = head[32], ns = head[33];
    const a = slice(ptr, 34 + 15 * n + 3 * ns + 1 + 3 * 22);
    const names = ['z','temp','sal','o2','h2s','no3','nh4','po4','mn2',
                   'mno2','fe2','feox','dic','alk','ph'];
    const profile = {};
    names.forEach((name, i) =>
      profile[name] = a.slice(34 + i * n, 34 + (i + 1) * n));
    const sAt = 34 + 15 * n;
    return { diag: diag(a), profile,
             shelf: { z: a.slice(sAt, sAt + ns),
                      o2: a.slice(sAt + ns, sAt + 2 * ns),
                      temp: a.slice(sAt + 2 * ns, sAt + 3 * ns) },
             coast: (() => { const cAt = sAt + 3 * ns, nc = a[cAt];
               return { z: a.slice(cAt + 1, cAt + 1 + nc),
                        o2: a.slice(cAt + 1 + nc, cAt + 1 + 2 * nc),
                        temp: a.slice(cAt + 1 + 2 * nc, cAt + 1 + 3 * nc) };
             })() };
  }

  return {
    run: ({nutrient=1, mixing=1, bosphorus=1, warming=0, rim=1,
           co2=420, years=60, mnemiopsis=0, variability=0, seed=42} = {}) =>
      readRun(e.bs_run(nutrient, mixing, bosphorus, warming, rim, co2,
                       years, mnemiopsis, variability, seed)),
    scenario: (name, years=60) =>
      readRun(e.bs_scenario(Math.max(0, SCENARIOS.indexOf(name)), years)),
    validate: () => readRun(e.bs_validate()),

    ring({years=60, nutrient=1, rim=1} = {}) {
      const a = slice(e.bs_ring(years, nutrient, rim), 19);
      const names = ['Danube shelf','Varna','Burgas','Bosphorus',
        'Anatolian coast','Caucasus','Crimea','NW shelf','Basin centre'];
      return names.map((name, k) => ({name, bottomO2:a[1+k*2],
                                      bottomH2s:a[2+k*2]}));
    },

    // Lat-lon column grid (10x7). Slow: seconds to a minute.
    grid2d({years=40, nutrient=1, rim=1, warming=0} = {}) {
      const ptr = e.bs_grid2d(years, nutrient, rim, warming);
      const a = slice(ptr, 3 + 70 * 4);
      const cells = [];
      for (let k = 0; k < 70; k++) {
        const at = 3 + k * 4;
        cells.push({depth:a[at], chemocline:a[at+1],
                    bottomO2:a[at+2], bottomH2s:a[at+3]});
      }
      return {nx:a[0], ny:a[1], hypoxicAreaKm2:a[2], cells};
    },

    // x-z section NW shelf -> Bosphorus (9 coupled columns): after `years`
    // of constant settings, or, given `year` (1990-2099), after the real history.
    section({years=60, nutrient=1, rim=1, warming=0, bosphorus=1, year=0, path='middle'} = {}) {
      const ptr = year ? e.bs_section_year(PATHS.indexOf(path), rim, year)
        : e.bs_section(years, nutrient, rim, warming, bosphorus);
      const head = slice(ptr, 1 + 9 * 7);
      const names = ['Danube shelf','NW shelf','Varna offshore','W slope',
        'Basin centre','S basin','Anatolian slope','Bosphorus appr.',
        'Bosphorus sill'];
      const nodes = [];
      let total = 1 + 9 * 7;
      for (let i = 0; i < 9; i++) {
        const at = 1 + i * 7;
        nodes.push({name:names[i], depth:head[at], widthKm:head[at+1],
          chemocline:head[at+2], bottomO2:head[at+3],
          bottomH2s:head[at+4], surfaceSal:head[at+5], n:head[at+6],
          profile:{z:[],temp:[],sal:[],o2:[],h2s:[]}});
        total += head[at+6] * 5;
      }
      const a = slice(ptr, total);
      let at = 1 + 9 * 7;
      for (const node of nodes) {
        for (let i = 0; i < node.n; i++) {
          node.profile.z.push(a[at]); node.profile.temp.push(a[at+1]);
          node.profile.sal.push(a[at+2]); node.profile.o2.push(a[at+3]);
          node.profile.h2s.push(a[at+4]); at += 5;
        }
      }
      return nodes;
    },

    // Composite observed profile (Knorr/Yakushev) for overlay.
    observed() {
      const head = slice(e.bs_observed(), 1);
      const n = head[0];
      const a = slice(e.bs_observed(), 1 + n * 9);
      const names = ['z','temp','sal','o2','h2s','no3','nh4','po4','mn2'];
      const rows = [];
      for (let k = 0; k < n; k++) {
        const row = {};
        names.forEach((name, f) => row[name] = a[1 + k * 9 + f]);
        rows.push(row);
      }
      return rows;
    },

    // Holocene reconnection 10,000 BP -> present. Synchronous and
    // slow (seconds): call from a worker or behind a loading state.
    paleo({catastrophic=false, inflow=1} = {}) {
      const ptr = e.bs_paleo(catastrophic ? 1 : 0, inflow);
      const head = slice(ptr, 34);
      const n = head[0];
      const a = slice(ptr, 34 + n * 10);
      const series = [];
      for (let k = 0; k < n; k++) {
        const at = 34 + k * 10;
        series.push({bp:a[at], surfaceSal:a[at+1], deepSal:a[at+2],
          chemocline:a[at+3], bottomH2s:a[at+4], anoxicPct:a[at+5],
          deepO2:a[at+6], burialIndex:a[at+7], surfacePh:a[at+8],
          deepMn2:a[at+9]});
      }
      return { onsetBp: head[1], diag: diag(head, 2), series };
    },

    timeline(path='middle', rim=1) {
      const a = slice(e.bs_timeline(PATHS.indexOf(path), rim), 33 + 150 * 5);
      const series = [];
      for (let k = 0; k < 150; k++) {
        const at = 33 + k * 5;
        series.push({year:a[at], chemocline:a[at+1], shelfO2:a[at+2],
                     bottomH2s:a[at+3], surfacePh:a[at+4]});
      }
      return { diag: diag(a), series };
    },

    compare(rim=1) {
      const block = 32 + 150 * 4;
      const a = slice(e.bs_compare(rim), 3 * block);
      return PATHS.map((path, i) => {
        const series = [];
        for (let k = 0; k < 150; k++) {
          const at = i * block + 32 + k * 4;
          series.push({year:a[at], chemocline:a[at+1], shelfO2:a[at+2],
                       bottomH2s:a[at+3]});
        }
        return { path, diag: diag(a, i * block), series };
      });
    },

    // One ensemble member — call in a loop with progress/cancel.
    member(path='middle', {rim=1, members=24, seed=42, index=0} = {}) {
      const a = slice(e.bs_member(PATHS.indexOf(path), rim, members,
                                  seed, index), 97 + 150 * 4 + N_PARAMS);
      const series = [];
      for (let k = 0; k < 150; k++) {
        const at = 97 + k * 4;
        series.push({year:a[at], chemocline:a[at+1], shelfO2:a[at+2],
                     bottomH2s:a[at+3]});
      }
      return { diag: diag(a), diag1988: diag(a, 32), diag2025: diag(a, 64),
               series, params: Object.fromEntries(PARAM_NAMES.map(
                 (name, i) => [name, a[97 + 150 * 4 + i]])) };
    },

    ensemble(path='middle', {rim=1, members=24, seed=42} = {}) {
      const a = slice(e.bs_ensemble(PATHS.indexOf(path), rim, members, seed),
                      4 + 150 * 7 + 24 + 2 * N_PARAMS);
      const bands = [];
      for (let k = 0; k < 150; k++) {
        const at = 4 + k * 7;
        bands.push({year:a[at],
          shelfO2:[a[at+1],a[at+2],a[at+3]],
          chemocline:[a[at+4],a[at+5],a[at+6]]});
      }
      const quantities = ['shelfO2','chemocline','bottomH2s','fish',
        'anoxicPct','romanWreck','surfacePh','deepMn2'];
      const final = {};
      quantities.forEach((q, i) => {
        const at = 4 + 150 * 7 + i * 3;
        final[q] = [a[at], a[at+1], a[at+2]]; // p10, median, p90
      });
      const sAt = 4 + 150 * 7 + 24;
      return { members: a[0], hypoxicFrac: a[1],
        deterministic: {shelfO2:a[2], chemocline:a[3]},
        bands, final,
        sensitivities: PARAM_NAMES.map((name, i) => ({
          name, shelfO2: a[sAt + i * 2], chemocline: a[sAt + i * 2 + 1]})) };
    },

    // Optional history matching (never applied by default).
    history({members=32, seed=42, cutoff=3, waves=1} = {}) {
      const hAt = 6 + 14; // header, then one count per anchor (src/history.rs)
      const a = slice(e.bs_history(members, seed, cutoff, waves),
                      hAt + 5 * N_PARAMS + 24);
      const constraints = PARAM_NAMES.map((name, i) => {
        const at = hAt + i * 5;
        return {name, prior:[a[at],a[at+1]],
                retained:[a[at+2],a[at+3]], retainedMedian:a[at+4]};
      });
      const paths = PATHS.map((path, i) => {
        const at = hAt + 5 * N_PARAMS + i * 8;
        return {path, all:[a[at],a[at+1],a[at+2]],
                retained:[a[at+3],a[at+4],a[at+5]],
                hypoxicAll:a[at+6], hypoxicRetained:a[at+7]};
      });
      return { members:a[0], retained:a[1], cutoff:a[2],
        implausibility:{min:a[3], median:a[4], max:a[5]},
        anchorRejections: Array.from(a.slice(6, hAt)),
        constraints, paths };
    },

    // Virtual BGC-Argo mission (prescribed gyre drift).
    argo({lon=34, lat=43, years=3, seed=42, park=750,
          profileDepth=1000, noise=true, o2Drift=0} = {}) {
      const ptr = e.bs_argo(lon, lat, years, seed, park,
        profileDepth, noise ? 1 : 0, o2Drift);
      const head = slice(ptr, 5);
      const n = head[0];
      // Upper bound: per cycle 13 + 26*6.
      const a = slice(ptr, 5 + n * (13 + 26 * 6));
      const cycles = [];
      let at = 5;
      for (let k = 0; k < n; k++) {
        const c = {day:a[at], lon:a[at+1], lat:a[at+2],
          bottomDepth:a[at+3], kind:a[at+4],
          chemoclineEst:a[at+5], chemoclineTrue:a[at+6],
          surfaceTemp:a[at+7], surfaceSal:a[at+8], o2At100:a[at+9],
          nitrateMax:a[at+10], nitrateMaxDepth:a[at+11],
          profile:[]};
        const np = a[at+12];
        at += 13;
        for (let i = 0; i < np; i++) {
          c.profile.push({z:a[at], temp:a[at+1], sal:a[at+2],
            o2:a[at+3], no3:a[at+4], ph:a[at+5]});
          at += 6;
        }
        cycles.push(c);
      }
      return {cycles, rmseO2:head[1], rmseTemp:head[2],
        rmseSal:head[3], distanceKm:head[4]};
    },


    // Bosphorus two-layer exchange (daily core, weekly points).
    bosphorus({sill=35, width=700, freshwater=290, wind=1,
               deltaSal=20.4, years=10, seed=42} = {}) {
      const ptr = e.bs_bosphorus(sill, width, freshwater, wind,
        deltaSal, years, seed);
      const head = slice(ptr, 10);
      const n = head[9];
      const a = slice(ptr, 10 + n * 7);
      const points = [];
      for (let k = 0; k < n; k++) {
        const at = 10 + k * 7;
        points.push({day:a[at], dhCm:a[at+1], qUpper:a[at+2],
          qLower:a[at+3], interfaceM:a[at+4], uUpper:a[at+5],
          uLower:a[at+6]});
      }
      return {meanUpper:head[0], meanLower:head[1], meanNet:head[2],
        meanInterfaceM:head[3], blockedDaysPerYear:head[4],
        reversedDaysPerYear:head[5], longestBlockDays:head[6],
        saltImport:head[7], effectiveMultiplier:head[8], points};
    },


    // Dynamic Mnemiopsis-anchovy food web, 1950-endYear.
    foodweb({fishing=1, invasion=1982, beroe=1997, nutrient=1,
             warming=0, endYear=2025} = {}) {
      const ptr = e.bs_foodweb(fishing, invasion, beroe, nutrient,
        warming, endYear);
      const head = slice(ptr, 9);
      const n = head[8];
      const a = slice(ptr, 9 + n * 7);
      const years = [];
      for (let k = 0; k < n; k++) {
        const at = 9 + k * 7;
        years.push({year:a[at], zoo:a[at+1], anchovy:a[at+2],
          mnemiopsis:a[at+3], beroe:a[at+4], food:a[at+5],
          catch:a[at+6]});
      }
      return {anchovyPeak:head[0], anchovyTrough:head[1],
        crashRatio:head[2], mnemiopsisPeak:head[3],
        mnemiopsisPeakYear:head[4], anchovyRecent:head[5],
        mnemiopsisRecent:head[6], effectiveMnemiopsis:head[7],
        years};
    },


    // Sediment core from the paleo run (10 kyr integration;
    // cache the result, it blocks like the paleo panel).
    core({catastrophic=false, sedRate=16, bioturbation=4,
          compaction=1.2} = {}) {
      const ptr = e.bs_core(catastrophic ? 1 : 0, sedRate,
        bioturbation, compaction);
      const head = slice(ptr, 9);
      const n = head[8];
      const a = slice(ptr, 9 + n * 8);
      const layers = [];
      for (let k = 0; k < n; k++) {
        const at = 9 + k * 8;
        layers.push({depthCm:a[at], ageBp:a[at+1], age14cBp:a[at+2],
          tocPct:a[at+3], caco3Pct:a[at+4], pyritePct:a[at+5],
          lamination:a[at+6], unit:a[at+7]});
      }
      return {lengthCm:head[0], unit2OnsetBp:head[1],
        unit2OnsetCm:head[2], unit1BaseBp:head[3],
        unit1BaseCm:head[4], tocMaxPct:head[5],
        tocModernPct:head[6], boundarySmearYears:head[7], layers};
    },


    // Storm/cold-air outbreak experiment vs baseline.
    events({rate=6, intensity=1, years=10, seed=42} = {}) {
      const ptr = e.bs_events(rate, intensity, years, seed);
      const head = slice(ptr, 9);
      const ny = head[7], ne = head[8];
      const a = slice(ptr, 9 + ny * 9 + ne * 3);
      const yearsOut = [], events = [];
      for (let k = 0; k < ny; k++) {
        const at = 9 + k * 9;
        yearsOut.push({year:a[at],
          baseline:{chemocline:a[at+1], shelfO2:a[at+2],
            cilTemp:a[at+3], o2At100:a[at+4]},
          withEvents:{chemocline:a[at+5], shelfO2:a[at+6],
            cilTemp:a[at+7], o2At100:a[at+8]}});
      }
      for (let k = 0; k < ne; k++) {
        const at = 9 + ny * 9 + k * 3;
        events.push({start:a[at], durationDays:a[at+1],
          intensity:a[at+2]});
      }
      return {eventsPerYear:head[0], meanDegreeDays:head[1],
        dChemoclineM:head[2], dShelfO2:head[3], dCilTemp:head[4],
        dO2At100:head[5], minSurfaceTemp:head[6],
        years:yearsOut, events};
    },


    // Hysteresis ramp experiment (blocks; cache).
    hysteresis({driver='nutrient', low=0.5, high=2.5, steps=11,
                hold=8} = {}) {
      const ptr = e.bs_hysteresis(driver === 'warming' ? 1 : 0,
        low, high, steps, hold);
      const head = slice(ptr, 5);
      const n = head[4];
      const a = slice(ptr, 5 + 2 * n * 5);
      const leg = (off) => Array.from({length:n}, (_, k) => {
        const at = off + k * 5;
        return {forcing:a[at], chemocline:a[at+1], shelfO2:a[at+2],
          coastO2:a[at+3], bottomH2s:a[at+4]};
      });
      return {loopShelfO2:head[0], loopChemoclineM:head[1],
        hypoxiaForcingUp:head[2], hypoxiaForcingDown:head[3],
        up:leg(5), down:leg(5 + n * 5)};
    },


    age({kz=1} = {}) {
      const ptr = e.bs_age(kz);
      const head = slice(ptr, 5), n = head[4];
      const a = slice(ptr, 5 + n * 5), layers = [];
      for (let k = 0; k < n; k++) { const at = 5 + k * 5;
        layers.push({depthM:a[at], cfc12:a[at+1], sf6:a[at+2],
          ageCfc:a[at+3], ageSf6:a[at+4]}); }
      return {age100m:head[0], age500m:head[1], age1500m:head[2],
        cfcPenetrationM:head[3], layers};
    },
    methane({depth=800, bubble=3, warming=0} = {}) {
      const ptr = e.bs_methane(depth, bubble, warming);
      const head = slice(ptr, 6), n = head[5];
      const a = slice(ptr, 6 + n * 3), profile = [];
      for (let k = 0; k < n; k++) { const at = 6 + k * 3;
        profile.push({depthM:a[at], radiusMm:a[at+1],
          fraction:a[at+2]}); }
      return {hydrateTopM:head[0], hydrateTopWarmedM:head[1],
        fractionToAtmosphere:head[2], dissolutionDepthM:head[3],
        riseTimeHours:head[4], profile};
    },
    floodtest({bioturbation=4} = {}) {
      const a = slice(e.bs_floodtest(bioturbation), 11);
      return {gradualOnsetBp:a[0], catastrophicOnsetBp:a[1],
        dOnsetBp:a[2], gradualTocMax:a[3], catastrophicTocMax:a[4],
        tocWidthGradualCm:a[5], tocWidthCatastrophicCm:a[6],
        c14JumpGradual:a[7], c14JumpCatastrophic:a[8],
        gradualLengthCm:a[9], catastrophicLengthCm:a[10]};
    },
    plume({nutrient=1.85, pulse=0.6, years=5} = {}) {
      const ptr = e.bs_plume(nutrient, pulse, years);
      const head = slice(ptr, 5), n = head[4];
      const a = slice(ptr, 5 + n * 4), months = [];
      for (let k = 0; k < n; k++) { const at = 5 + k * 4;
        months.push({tYears:a[at], month:a[at+1],
          hypoxicKm2:a[at+2], nutrient:a[at+3]}); }
      return {peakKm2:head[0], peakMonth:head[1], meanKm2:head[2],
        monthsAbove10k:head[3], months};
    },
    alkalinity({dose=120, years=30, co2=600} = {}) {
      const ptr = e.bs_alkalinity(dose, years, co2);
      const head = slice(ptr, 5), n = head[4];
      const a = slice(ptr, 5 + n * 9), yearsOut = [];
      for (let k = 0; k < n; k++) { const at = 5 + k * 9;
        yearsOut.push({year:a[at], basePh:a[at+1], dosedPh:a[at+2],
          baseOmega:a[at+3], dosedOmega:a[at+4],
          baseChemocline:a[at+5], dosedChemocline:a[at+6],
          baseShelfO2:a[at+7], dosedShelfO2:a[at+8]}); }
      return {dPh:head[0], dOmega:head[1], dPco2:head[2],
        efficiency:head[3], years:yearsOut};
    },


    azov({don=28,warming=0}={}){const ptr=e.bs_azov(don,warming);const h=slice(ptr,5),n=h[4],a=slice(ptr,5+n*6),months=[];
      for(let k=0;k<n;k++){const at=5+k*6;months.push({t:a[at],salinity:a[at+1],temp:a[at+2],iceFrac:a[at+3],kerchOut:a[at+4],kerchIn:a[at+5]});}
      return{meanSalinity:h[0],meanIceFrac:h[1],netKerch:h[2],summerTemp:h[3],months};},
    // Basin column O2 budget over one year, mol/m2.
    o2budget(){const a=slice(e.bs_o2budget(),11);
      return{inventoryStart:a[0],inventoryEnd:a[1],delta:a[2],airSea:a[3],plume:a[4],lateral:a[5],
        mixing:a[6],biology:a[7],residual:a[8],chemocline:a[9],shelfO2:a[10]};},
    noctiluca({nutrient=1,warming=0}={}){const ptr=e.bs_noctiluca(nutrient,warming);const h=slice(ptr,4),n=h[3],a=slice(ptr,4+n*5),years=[];
      for(let k=0;k<n;k++){const at=4+k*5;years.push({year:a[at],zoo:a[at+1],noctiluca:a[at+2],mnemiopsis:a[at+3],bloomPeak:a[at+4]});}
      return{meanNoctiluca:h[0],bloomYearsFrac:h[1],meanMnemiopsis:h[2],years};},
    sealevel(){const ptr=e.bs_sealevel();const h=slice(ptr,1),n=h[0],a=slice(ptr,1+n*5),points=[];
      for(let k=0;k<n;k++){const at=1+k*5;points.push({deltaHCm:a[at],upperKm3:a[at+1],lowerKm3:a[at+2],blockedDays:a[at+3],multiplier:a[at+4]});}
      return{points};},
    particles({source=0,years=3}={}){const ptr=e.bs_particles(source,years);const h=slice(ptr,6),n=h[5],a=slice(ptr,6+n*3),ends=[];
      for(let k=0;k<n;k++){const at=6+k*3;ends.push({lon:a[at],lat:a[at+1],beached:a[at+2]===1,exited:a[at+2]===2});}
      return{beachedFrac:h[0],meanLon:h[1],meanLat:h[2],fracBulgarianCoast:h[3],fracBosphorusExit:h[4],ends};},
    coldevent({severity=1.6,freshwater=1}={}){const ptr=e.bs_coldevent(severity,freshwater);const h=slice(ptr,5),n=h[4],a=slice(ptr,5+n*4),years=[];
      for(let k=0;k<n;k++){const at=5+k*4;years.push({year:a[at],chemocline:a[at+1],shelfO2:a[at+2],cilTemp:a[at+3]});}
      return{baselineChemocline:h[0],finalChemocline:h[1],minCilTemp:h[2],score:h[3],years};},


    // Rows arrive sorted by |d chemocline|, each with its case index.
    sensitivity(){const names=['Nutrient load +20%','Winter mixing +20%','Bosphorus inflow +20%','Warming +1 °C','Rim Current +20%','Mnemiopsis +0.2','CO₂ +100 ppm'];
      const ptr=e.bs_sensitivity();const h=slice(ptr,1),n=h[0],a=slice(ptr,1+n*4),rows=[];
      for(let k=0;k<n;k++){const at=1+k*4;rows.push({name:names[a[at]]||('case '+a[at]),dChemocline:a[at+1],dShelfO2:a[at+2],dH2s:a[at+3]});}
      return{rows};},
    fisheries({quota=0.35,control=0.3}={}){const ptr=e.bs_fisheries(quota,control);const h=slice(ptr,5),n=h[4],a=slice(ptr,5+n*3),years=[];
      for(let k=0;k<n;k++){const at=5+k*3;years.push({year:a[at],anchovy:a[at+1],catch:a[at+2]});}
      return{totalCatch:h[0],finalAnchovy:h[1],minAnchovy:h[2],score:h[3],years};},
    // Basin column DIC budget over one year, mol/m2.
    carbon(){const a=slice(e.bs_carbon(),12);
      return{dicStart:a[0],dicEnd:a[1],delta:a[2],airSea:a[3],plume:a[4],lateral:a[5],mixing:a[6],
        biology:a[7],export:a[8],surfacePh:a[9],surfacePco2:a[10],omega:a[11]};},
    varna({wastewater=1,canal=1}={}){const ptr=e.bs_varna(wastewater,canal);const h=slice(ptr,4),n=h[3],a=slice(ptr,4+n*5),months=[];
      for(let k=0;k<n;k++){const at=4+k*5;months.push({t:a[at],surfaceO2:a[at+1],bottomO2:a[at+2],din:a[at+3],temp:a[at+4]});}
      return{minBottomO2:h[0],meanDin:h[1],anoxicMonthsFrac:h[2],months};},

    // One paleo-ensemble member; loop with progress/cancel.
    // Unconstrained: history matching is never applied.
    paleoMember({catastrophic=false, members=8, seed=42, index=0} = {}) {
      const ptr = e.bs_paleo_member(catastrophic ? 1 : 0, members,
        seed, index);
      const first = 6 + N_PARAMS;
      const head = slice(ptr, first);
      const n = head[5];
      const a = slice(ptr, first + n * 5);
      const series = [];
      for (let k = 0; k < n; k++) {
        const at = first + k * 5;
        series.push({bp:a[at], chemocline:a[at+1],
          bottomH2s:a[at+2], burialIndex:a[at+3],
          surfaceSal:a[at+4]});
      }
      return {onsetBp:head[0], presentChemocline:head[1],
        presentBottomH2s:head[2], burialMax:head[3],
        burialMaxBp:head[4], series,
        params:Object.fromEntries(PARAM_NAMES.map(
          (name, i) => [name, head[6 + i]]))};
    },

    gameNew(seed = 42) { e.bs_game_new(seed); },
    gameTurn(ww, fe, fi, mc) {
      const b = slice(e.bs_game_turn(ww, fe, fi, mc), 9);
      return { year: b[0], shelfO2: b[1], coastO2: b[2],
        chemoclineM: b[3], anchovy: b[4], score: b[5],
        budget: b[6], finished: b[7] > 0, eventCode: b[8] };
    },
    place(idx, p = {}) {
      const ptr = e.bs_place(idx, p.nutrient ?? 1, p.mixing ?? 1,
        p.bosphorus ?? 1, p.warming ?? 0, p.rim ?? 1);
      const b = slice(ptr, 9);
      return { lat: b[0], lon: b[1], depthM: b[2], bottomO2: b[3],
        bottomH2s: b[4], o2AtDepth: b[5], h2sAtDepth: b[6],
        chemoclineM: b[7], surfaceTemp: b[8] };
    },
    wrecks(years=60, p={}) {
      const a = slice(e.bs_wrecks(years, p.nutrient??1, p.mixing??1,
        p.bosphorus??1, p.warming??0, p.rim??1), 512);
      const n = a[0], out = [];
      for (let k = 0; k < n; k++) {
        const at = 1 + k * 6;
        out.push({name: WRECK_NAMES[k][0], era: WRECK_NAMES[k][1],
          depth: a[at], age: a[at+1], o2: a[at+2], h2s: a[at+3],
          wood: a[at+4], iron: a[at+5]});
      }
      const base = 1 + n * 6, m = a[base], profile = [];
      for (let k = 0; k < m; k++)
        profile.push([a[base+1+k*2], a[base+2+k*2]]);
      return {wrecks: out, profile};
    },
  };
}

export const WRECK_NAMES = [
  ['Sinop D (Byzantine)','~5th-7th c.'],['Sinop A (Byzantine)','~8th c.'],
  ['Black Sea MAP Ottoman','~17th c.'],['Medieval wreck off Sozopol','~13th c.'],
  ['Roman wreck off Varna','~2nd c.'],['Greek wreck off Kiten','~4th c. BC'],
  ['WWII submarine (shelf)','1943'],['Hypothetical trireme, deep','~4th c. BC']];

// Emulator surrogate: quadratic ridge fit trained on 192 full-model
// runs (web/emulator.json). Instant prediction; shelf/coast O2 in
// linear space. Interpolation only inside the training box.
export const EMU_LO = [0.3, 0.4, 0.2, -1.0, 0.3];
export const EMU_HI = [2.6, 1.9, 2.4, 4.0, 2.2];
export function emulatorPredict(coef, x) {
  const u = x.map((v, i) => 2 * (v - EMU_LO[i]) / (EMU_HI[i] - EMU_LO[i]) - 1);
  const f = [1, ...u, ...u.map(v => v * v)];
  for (let i = 0; i < 5; i++)
    for (let j = i + 1; j < 5; j++) f.push(u[i] * u[j]);
  const raw = coef.map(c => c.reduce((s, v, i) => s + v * f[i], 0));
  const inside = x.every((v, i) => v >= EMU_LO[i] && v <= EMU_HI[i]);
  return { chemocline: raw[0],
           shelfO2: Math.max(0, raw[1]),
           coastO2: Math.max(0, raw[2]),
           bottomH2s: raw[3], surfacePh: raw[4], inside };
}

// Scenario save/load: same format v1 as the Rust core
// (src/scenario.rs). JSON file + shareable URL query.
export const SCENARIO_DEFAULTS = {name:'Modern', nutrient:1, mixing:1,
  bosphorus:1, warming:0, rim:1, co2:420, mnemiopsis:0,
  variability:0, seed:42, years:60};
export function scenarioClamp(s) {
  const d = {...SCENARIO_DEFAULTS, ...s};
  const cl = (v, lo, hi) => Math.min(hi, Math.max(lo, +v || 0));
  return {name:String(d.name || 'Scenario').slice(0, 80),
    nutrient:cl(d.nutrient,0,4), mixing:cl(d.mixing,0,4),
    bosphorus:cl(d.bosphorus,0,4), warming:cl(d.warming,-2,6),
    rim:cl(d.rim,0,4), co2:cl(d.co2,200,1200),
    mnemiopsis:cl(d.mnemiopsis,0,1), variability:cl(d.variability,0,2),
    seed:Math.max(0, Math.floor(+d.seed || 0)),
    years:cl(d.years,1,300)};
}
export function scenarioToJson(s) {
  return JSON.stringify({format:'black-sea-scenario', version:1,
    ...scenarioClamp(s)}, null, 2) + '\n';
}
export function scenarioFromJson(text) {
  const o = JSON.parse(text);
  if (o.format !== 'black-sea-scenario' && o.nutrient === undefined)
    throw new Error('not a black-sea scenario file');
  return scenarioClamp(o);
}
export function scenarioToQuery(s) {
  const c = scenarioClamp(s);
  return Object.entries(c).map(([k, v]) =>
    `${k}=${encodeURIComponent(v)}`).join('&');
}
export function scenarioFromQuery(q) {
  const o = {};
  for (const pair of String(q).replace(/^[?#]/, '').split('&')) {
    const i = pair.indexOf('=');
    if (i < 0) continue;
    const k = pair.slice(0, i), v = decodeURIComponent(pair.slice(i + 1));
    o[k] = k === 'name' ? v : parseFloat(v);
  }
  return scenarioClamp(o);
}
